//! Small files that only the owner of the computer reads.

use std::{
    fs,
    io::{self, Write},
    path::Path,
};

use sha2::{Digest, Sha256};

use crate::{backup::create_private_folder, device::DeviceId};

/// What names the files of an iPhone, so that its identifier is not on the disk.
pub fn fingerprint_of(device: &DeviceId) -> String {
    let hash = Sha256::digest(format!("griddo:{}", device.as_str()));
    hash.iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Writes a whole file in one step, so that a power cut leaves either the old or the new one.
pub fn replace_private_file(path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        create_private_folder(folder)?;
    }
    let new = path.with_extension("new");
    let mut file = fs::OpenOptions::new();
    file.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut file, 0o600);
    let mut file = file.open(&new)?;
    file.write_all(content)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&new, path)
}
