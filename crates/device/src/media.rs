//! The photos and videos of the iPhone, read in pieces. Nothing here can change one.

use std::collections::HashMap;

use griddo_core::device::{DeviceError, MediaFile};
use idevice::{
    IdeviceError,
    afc::{
        AfcClient,
        opcode::{AfcFopenMode, AfcOpcode},
    },
};

use crate::photos::{PHOTOS, is_plain};

/// How much to ask for at a time. The iPhone takes no more in one answer.
const PIECE: u64 = 1024 * 1024;

/// From where a place in a file is counted: its start.
const FROM_THE_START: u64 = 0;

/// Every file in the folders of the photos, without what is hidden.
pub(crate) async fn paths(files: &mut AfcClient) -> Result<Vec<String>, IdeviceError> {
    let mut paths = Vec::new();
    for folder in files.list_dir(PHOTOS).await? {
        if !is_folder(&folder) {
            continue;
        }
        let inside = files.list_dir(format!("{PHOTOS}/{folder}")).await?;
        let inside = inside.into_iter().filter(|name| is_file(name));
        paths.extend(inside.map(|name| format!("{folder}/{name}")));
    }
    paths.sort_unstable();
    Ok(paths)
}

/// The whole path of a file. One that [`paths`] would not give is refused.
pub(crate) fn path_of(path: &str) -> Result<String, DeviceError> {
    match path.split_once('/') {
        Some((folder, file)) if is_folder(folder) && is_file(file) => {
            Ok(format!("{PHOTOS}/{path}"))
        }
        _ => Err(DeviceError::Refused("this is not a photo".into())),
    }
}

fn is_folder(name: &str) -> bool {
    is_plain(name) && !name.contains('.')
}

fn is_file(name: &str) -> bool {
    is_plain(name) && name.contains('.')
}

pub(crate) fn describe(
    path: &str,
    about: &HashMap<String, String>,
) -> Result<MediaFile, DeviceError> {
    // A link may lead anywhere on the iPhone.
    if about.get("st_ifmt").is_some_and(|kind| kind != "S_IFREG") {
        return Err(DeviceError::Refused("this is not a file".into()));
    }
    let size = about.get("st_size").and_then(|size| size.parse().ok());
    let size = size.ok_or_else(|| DeviceError::UnexpectedReply("a file without a size".into()))?;
    Ok(MediaFile {
        path: path.to_owned(),
        size,
        modified: about.get("st_mtime").and_then(|time| time.parse().ok()),
    })
}

/// Reads a part of a file. The way of the library to read cannot be interrupted, as with the
/// screenshots.
pub(crate) async fn read(
    files: &mut AfcClient,
    path: String,
    offset: u64,
    length: u32,
) -> Result<Vec<u8>, IdeviceError> {
    let mut asked = (AfcFopenMode::RdOnly as u64).to_le_bytes().to_vec();
    asked.extend(path.into_bytes());
    let opened = files.send_op(AfcOpcode::FileOpen, asked, Vec::new());
    let file = opened.await?.header_payload;

    if offset > 0 {
        let mut asked = file.clone();
        asked.extend(FROM_THE_START.to_le_bytes());
        asked.extend(offset.to_le_bytes());
        files
            .send_op(AfcOpcode::FileSeek, asked, Vec::new())
            .await?;
    }
    let mut content = Vec::new();
    while (content.len() as u64) < u64::from(length) {
        let left = u64::from(length) - content.len() as u64;
        let mut asked = file.clone();
        asked.extend(PIECE.min(left).to_le_bytes());
        let piece = files.send_op(AfcOpcode::Read, asked, Vec::new()).await?;
        if piece.payload.is_empty() {
            break;
        }
        content.extend(piece.payload);
    }
    let closed = files.send_op(AfcOpcode::FileClose, file, Vec::new());
    closed.await?;
    Ok(content)
}
