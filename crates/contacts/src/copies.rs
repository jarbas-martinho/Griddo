//! Copies of the cards as they were before a change, kept on the computer.
//!
//! A copy is a `.vcf` file that opens in other programs, with a small one beside it that tells if
//! it was changed or damaged. Nothing here replaces or deletes a copy.

use std::{
    ffi::OsStr,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use time::{OffsetDateTime, UtcOffset, macros::format_description};

use crate::card::{Card, CardFile};

const CARDS: &str = "vcf";
const DETAILS: &str = "json";

/// What there is to know about a copy without opening it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "ContactCopy"))]
pub struct Copy {
    /// Name of its files, among those of the same account.
    pub id: String,
    #[serde(with = "time::serde::rfc3339")]
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub created_at: OffsetDateTime,
    pub cards: usize,
    /// Fingerprint of the file with the cards.
    pub sha256: String,
}

#[derive(Debug, Error)]
pub enum CopyError {
    #[error("could not use {path}: {error}")]
    File { path: PathBuf, error: io::Error },
    #[error("there is no such copy")]
    NotFound,
    /// The file is not the one that was saved.
    #[error("the copy was changed or damaged")]
    Damaged,
}

impl CopyError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::File { .. } => "contactCopy.file",
            Self::NotFound => "contactCopy.notFound",
            Self::Damaged => "contactCopy.damaged",
        }
    }
}

/// The folder where the copies of every account are.
#[derive(Clone, Debug)]
pub struct CopyStore {
    root: PathBuf,
}

impl CopyStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Its name is a fingerprint, so that the e-mail of the person is not in a path.
    pub fn folder_of(&self, owner: &str) -> PathBuf {
        let fingerprint = sha256(format!("griddo:{owner}").as_bytes());
        self.root.join(&fingerprint[..16])
    }

    /// Saves the cards and reads them back to be sure.
    pub fn save(
        &self,
        owner: &str,
        cards: &[Card],
        now: OffsetDateTime,
    ) -> Result<Copy, CopyError> {
        let folder = self.folder_of(owner);
        create_private_folder(&folder).map_err(in_file(&folder))?;
        let text: String = cards.iter().map(Card::file_text).collect();
        let copy = Copy {
            id: self.save_cards(&folder, text.as_bytes(), now)?,
            created_at: now,
            cards: cards.len(),
            sha256: sha256(text.as_bytes()),
        };
        let path = file(&folder, &copy.id, DETAILS);
        let details = serde_json::to_vec_pretty(&copy).map_err(io::Error::from);
        details
            .and_then(|details| write_new(&path, &details))
            .map_err(in_file(&path))?;
        let saved = self.read(owner, &copy.id)?;
        let is_whole = saved.len() == cards.len()
            && saved
                .iter()
                .zip(cards)
                .all(|(saved, card)| saved.to_string() == card.file_text());
        if is_whole {
            Ok(copy)
        } else {
            Err(CopyError::Damaged)
        }
    }

    /// The copies of an account, the newest first. A file that is not what it should be stays out.
    pub fn list(&self, owner: &str) -> Result<Vec<Copy>, CopyError> {
        let folder = self.folder_of(owner);
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(in_file(&folder)(error)),
        };
        let mut copies = Vec::new();
        for entry in entries {
            let path = entry.map_err(in_file(&folder))?.path();
            if path.extension() == Some(OsStr::new(DETAILS)) {
                copies.extend(details(&folder, &path));
            }
        }
        copies.sort_by(|one, other| (other.created_at, &other.id).cmp(&(one.created_at, &one.id)));
        Ok(copies)
    }

    /// Reads the cards of a copy, refusing a file that is not the one that was saved.
    pub fn read(&self, owner: &str, id: &str) -> Result<Vec<Card>, CopyError> {
        // It comes from outside, and must not lead to another folder.
        let is_safe = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        if id.is_empty() || !id.bytes().all(is_safe) {
            return Err(CopyError::NotFound);
        }
        let folder = self.folder_of(owner);
        let path = file(&folder, id, DETAILS);
        if !path.exists() {
            return Err(CopyError::NotFound);
        }
        let copy = details(&folder, &path).ok_or(CopyError::Damaged)?;
        let path = file(&folder, id, CARDS);
        let bytes = fs::read(&path).map_err(in_file(&path))?;
        if sha256(&bytes) != copy.sha256 {
            return Err(CopyError::Damaged);
        }
        let text = String::from_utf8(bytes).map_err(|_| CopyError::Damaged)?;
        let read = CardFile::read(&text);
        if read.broken == 0 && read.cards.len() == copy.cards {
            Ok(read.cards)
        } else {
            Err(CopyError::Damaged)
        }
    }

    /// Writes the cards to a file named after the moment, adding a number when it is taken.
    fn save_cards(
        &self,
        folder: &Path,
        bytes: &[u8],
        now: OffsetDateTime,
    ) -> Result<String, CopyError> {
        let moment = now
            .to_offset(UtcOffset::UTC)
            .format(format_description!(
                "[year]-[month]-[day]T[hour]-[minute]-[second]Z"
            ))
            .map_err(|error| in_file(folder)(io::Error::other(error)))?;
        let mut number = 1;
        loop {
            let id = match number {
                1 => moment.clone(),
                number => format!("{moment}-{number}"),
            };
            let path = file(folder, &id, CARDS);
            match write_new(&path, bytes) {
                Ok(()) => return Ok(id),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
                Err(error) => return Err(in_file(&path)(error)),
            }
        }
    }
}

fn file(folder: &Path, id: &str, extension: &str) -> PathBuf {
    folder.join(format!("{id}.{extension}"))
}

fn details(folder: &Path, path: &Path) -> Option<Copy> {
    let copy: Copy = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    (file(folder, &copy.id, DETAILS) == path).then_some(copy)
}

fn in_file(path: &Path) -> impl Fn(io::Error) -> CopyError + use<> {
    let path = path.to_owned();
    move |error| CopyError::File {
        path: path.clone(),
        error,
    }
}

/// Creates a folder that only the owner can open, where the system has such a thing.
fn create_private_folder(path: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

/// Writes a file that does not exist yet, and waits until it is on the disk.
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}
