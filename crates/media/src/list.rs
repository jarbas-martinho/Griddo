//! The list of what was copied to a folder, kept there when the person says so.

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

use griddo_core::device::{DeviceId, MediaFile};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::library::hex;

pub(crate) const NAME: &str = ".griddo-export.json";
const VERSION: u32 = 1;

/// It has no name of the iPhone nor of a file on it: only a fingerprint of both together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    source: String,
    /// Where the copy is, from the folder with the list.
    pub(crate) file: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct List {
    version: u32,
    files: Vec<Entry>,
}

impl List {
    /// Reads the list of a folder. One that makes no sense is put aside, and never lost.
    pub(crate) fn open(folder: &Path) -> io::Result<Self> {
        let path = folder.join(NAME);
        let empty = Self {
            version: VERSION,
            files: Vec::new(),
        };
        let content = match fs::read(&path) {
            Ok(content) => content,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(empty),
            Err(error) => return Err(error),
        };
        match serde_json::from_slice::<Self>(&content) {
            Ok(list) if list.version == VERSION => Ok(list),
            _ => {
                let mut number = 1;
                let aside = loop {
                    let aside = folder.join(format!(".griddo-export.unread-{number}.json"));
                    if fs::symlink_metadata(&aside).is_err() {
                        break aside;
                    }
                    number += 1;
                };
                fs::rename(&path, aside)?;
                Ok(empty)
            }
        }
    }

    pub(crate) fn save(&self, folder: &Path) -> io::Result<()> {
        let path = folder.join(NAME);
        let new = folder.join(format!("{NAME}.new"));
        let content = serde_json::to_vec_pretty(self)?;
        fs::write(&new, content)?;
        fs::File::open(&new)?
            .sync_all()
            .or_else(only_where_it_can)?;
        fs::rename(new, path)
    }

    pub(crate) fn find(&self, source: &str) -> Option<&Entry> {
        let mut files = self.files.iter();
        files.find(|entry| entry.source == source)
    }

    pub(crate) fn add(&mut self, source: String, file: String, bytes: u64, sha256: String) {
        self.files.retain(|entry| entry.source != source);
        self.files.push(Entry {
            source,
            file,
            bytes,
            sha256,
        });
    }
}

/// Some systems do not sync a file that was opened to read. The content is checked anyway.
fn only_where_it_can(error: io::Error) -> io::Result<()> {
    match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::Unsupported => Ok(()),
        _ => Err(error),
    }
}

impl Entry {
    /// Where the copy is. The list may have been changed by anybody, so a way out of the folder is
    /// no good.
    pub(crate) fn path(&self, folder: &Path) -> Option<PathBuf> {
        let file = Path::new(&self.file);
        let is_inside = file
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        is_inside.then(|| folder.join(file))
    }
}

/// Tells a file of an iPhone from every other. Two iPhones may have the same names, and one may give
/// an old name to a new photo.
pub(crate) fn source_of(device: &DeviceId, file: &MediaFile) -> String {
    let mut hash = Sha256::new();
    for part in [
        "griddo-export",
        device.as_str(),
        &file.path,
        &file.size.to_string(),
        &file.modified.unwrap_or_default().to_string(),
    ] {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    hex(&hash.finalize())
}
