//! The screenshots among the photos of the iPhone. It only reads.

use griddo_core::device::DeviceError;
use idevice::{
    IdeviceError,
    afc::{
        AfcClient,
        errors::AfcError,
        opcode::{AfcFopenMode, AfcOpcode},
    },
};

/// Where the iPhone keeps photos, in folders such as `100APPLE`.
pub(crate) const PHOTOS: &str = "/DCIM";

/// How much of a file to ask for at a time.
const PIECE: usize = 1024 * 1024;

/// Far more than the screen of any iPhone takes, to not fill the memory with something else.
const LARGEST: usize = 64 * 1024 * 1024;

const PNG_START: &[u8] = b"\x89PNG\r\n\x1a\n";
/// The last part of a PNG, after its size: its name and its sum, which are always the same.
const PNG_END: &[u8] = b"IEND\xaeB`\x82";

/// Names of the screenshots with their folders, from the oldest to the newest.
///
/// The camera never saves PNG, so its photos stay out.
pub(crate) async fn names(files: &mut AfcClient) -> Result<Vec<String>, IdeviceError> {
    let mut names = Vec::new();
    for folder in files.list_dir(PHOTOS).await? {
        if !is_plain(&folder) || folder.contains('.') {
            continue;
        }
        let inside = files.list_dir(format!("{PHOTOS}/{folder}")).await?;
        let pictures = inside.into_iter().filter(|name| is_screenshot(name));
        names.extend(pictures.map(|name| format!("{folder}/{name}")));
    }
    names.sort_unstable();
    Ok(names)
}

/// Where a screenshot is. A name that [`names`] would not give is refused.
pub(crate) fn path_of(name: &str) -> Result<String, DeviceError> {
    match name.split_once('/') {
        Some((folder, file)) if is_plain(folder) && is_screenshot(file) => {
            Ok(format!("{PHOTOS}/{name}"))
        }
        _ => Err(DeviceError::Refused("this is not a screenshot".into())),
    }
}

/// Reads a screenshot, or gives `None` while the iPhone is still saving it.
///
/// The library has its own way to read a file, but it cannot be interrupted: it stops the program,
/// or writes the name of the file on the terminal.
pub(crate) async fn read(
    files: &mut AfcClient,
    path: String,
) -> Result<Option<Vec<u8>>, IdeviceError> {
    let about = files.get_file_info_raw(path.as_str()).await?;
    let size = about.get("st_size").and_then(|size| size.parse().ok());
    let size: usize = size.ok_or(AfcError::MissingAttribute)?;
    if size > LARGEST {
        return Err(AfcError::TooMuchData.into());
    }
    let mut asked = (AfcFopenMode::RdOnly as u64).to_le_bytes().to_vec();
    asked.extend(path.into_bytes());
    let opened = files.send_op(AfcOpcode::FileOpen, asked, Vec::new());
    let file = opened.await?.header_payload;

    let mut png = Vec::with_capacity(size);
    while png.len() < size {
        let mut asked = file.clone();
        asked.extend((PIECE.min(size - png.len()) as u64).to_le_bytes());
        let piece = files.send_op(AfcOpcode::Read, asked, Vec::new()).await?;
        if piece.payload.is_empty() {
            break;
        }
        png.extend(piece.payload);
    }
    let closed = files.send_op(AfcOpcode::FileClose, file, Vec::new());
    closed.await?;
    let is_whole = png.starts_with(PNG_START) && png.ends_with(PNG_END);
    Ok(is_whole.then_some(png))
}

/// Whether a whole PNG is of the screen, which the iPhone writes before what the picture shows.
/// Other pictures that end up among the photos may be PNG too.
pub(crate) fn is_of_the_screen(png: &[u8]) -> bool {
    let find = |bytes: &[u8], word: &[u8]| bytes.windows(word.len()).position(|part| part == word);
    let about = &png[..find(png, b"IDAT").unwrap_or(png.len())];
    find(about, b"Screenshot").is_some()
}

fn is_screenshot(file: &str) -> bool {
    let kind = file.rsplit_once('.').map(|(_, kind)| kind);
    is_plain(file) && kind.is_some_and(|kind| kind.eq_ignore_ascii_case("png"))
}

/// Neither hidden nor a way to somewhere else.
pub(crate) fn is_plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\0'])
}
