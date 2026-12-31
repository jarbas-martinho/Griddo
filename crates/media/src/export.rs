//! Copies the chosen files to a folder of the computer, and makes sure of each one.

use std::{
    fmt,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use griddo_core::{
    device::{DeviceError, DeviceId, DeviceSession},
    stop::Stop,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{
    MediaError,
    library::{Library, Limits, Media, MediaId, hex},
    list::{List, source_of},
};

/// How many files to copy between two saves of the list.
const BETWEEN_SAVES: usize = 20;

/// Names that Windows keeps for itself, whatever comes after a dot.
const TAKEN_BY_WINDOWS: &[&str] = &["AUX", "CON", "NUL", "PRN"];
const LONGEST_NAME: usize = 200;

/// Where the bytes go. Tests have one that gets full.
pub trait Drive: fmt::Debug + Send + Sync {
    /// Makes a file that does not exist yet.
    fn create(&self, path: &Path) -> io::Result<Box<dyn Output>>;
}

pub trait Output: Write + Send {
    /// Waits until everything is on the disk.
    fn finish(&mut self) -> io::Result<()>;
}

/// The disk of the computer.
#[derive(Clone, Copy, Debug)]
pub struct OwnDrive;

impl Drive for OwnDrive {
    fn create(&self, path: &Path) -> io::Result<Box<dyn Output>> {
        let file = File::options().write(true).create_new(true).open(path)?;
        Ok(Box::new(file))
    }
}

impl Output for File {
    fn finish(&mut self) -> io::Result<()> {
        self.sync_all()
    }
}

#[derive(Clone, Debug)]
pub struct ExportOptions<'a> {
    /// Where the files come from.
    pub device: &'a DeviceId,
    pub drive: &'a dyn Drive,
    pub folder: &'a Path,
    /// Name of the folder for what has no date.
    pub no_date: &'a str,
    /// Whether what goes together with a chosen file goes along.
    pub with_the_rest: bool,
    /// Whether to leave a list in the folder, to not copy the same again.
    pub keep_list: bool,
    pub limits: Limits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ExportProgress {
    /// The file of the moment.
    pub number: usize,
    pub total: usize,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub bytes: u64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub total_bytes: u64,
}

/// A copy that was read back and is the same as the original.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Exported {
    pub id: MediaId,
    /// Where it is, from the folder that the person chose.
    pub file: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub bytes: u64,
}

impl fmt::Debug for Exported {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut exported = formatter.debug_struct("Exported");
        exported.field("bytes", &self.bytes).finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ExportFailure {
    pub id: MediaId,
    /// Code of the text for the person.
    pub code: String,
}

/// What came out of an export.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportReport {
    pub exported: Vec<Exported>,
    /// What was in the folder already, with the same content.
    pub there: Vec<MediaId>,
    pub failed: Vec<ExportFailure>,
    /// What there was no time for.
    pub left: Vec<MediaId>,
    /// Code of what made it end before the last file.
    pub stopped_by: Option<&'static str>,
    /// Whether the list could not be saved, although the copies are there.
    pub list_failed: bool,
}

impl ExportReport {
    pub fn bytes(&self) -> u64 {
        self.exported.iter().map(|file| file.bytes).sum()
    }
}

/// Why one file was not copied.
enum Trouble {
    /// The next ones may be fine.
    Here(&'static str),
    /// The next ones would fail too.
    All(&'static str),
}

impl From<MediaError> for Trouble {
    fn from(error: MediaError) -> Self {
        match &error {
            MediaError::Device(DeviceError::Refused(_) | DeviceError::UnexpectedReply(_))
            | MediaError::SourceChanged
            | MediaError::UnknownMedia => Self::Here(error.code()),
            MediaError::Device(_) | MediaError::Stopped => Self::All(error.code()),
        }
    }
}

impl From<io::Error> for Trouble {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => {
                Self::All("export.noSpace")
            }
            io::ErrorKind::NotFound | io::ErrorKind::ReadOnlyFilesystem => {
                Self::All("export.noFolder")
            }
            io::ErrorKind::PermissionDenied => Self::All("export.notAllowed"),
            _ => Self::Here("export.disk"),
        }
    }
}

/// A copy that is not finished. It leaves the disk unless it gets its name.
struct Unfinished {
    path: PathBuf,
    sha256: String,
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        // It was made here, and has a name that nothing else has.
        drop(fs::remove_file(&self.path));
    }
}

struct Export<'a> {
    iphone: &'a dyn DeviceSession,
    options: ExportOptions<'a>,
    stop: &'a Stop,
    progress: &'a (dyn Fn(ExportProgress) + Send + Sync),
    now: ExportProgress,
    /// For names that no other export uses.
    mark: String,
    parts: usize,
}

/// Copies the files, one set of files that go together at a time.
pub async fn export(
    iphone: &dyn DeviceSession,
    library: &Library,
    ids: &[MediaId],
    options: ExportOptions<'_>,
    stop: &Stop,
    progress: &(dyn Fn(ExportProgress) + Send + Sync),
) -> Result<ExportReport, MediaError> {
    let sets = library.sets(ids, options.with_the_rest)?;
    let files = || sets.iter().flatten();
    let mut report = ExportReport::default();
    let now = ExportProgress {
        number: 0,
        total: files().count(),
        bytes: 0,
        total_bytes: files().map(|media| media.bytes()).sum(),
    };
    let folder = options.folder;
    let keep_list = options.keep_list;
    let mut export = Export {
        iphone,
        stop,
        progress,
        now,
        mark: format!("{}-{:x}", std::process::id(), moment()),
        parts: 0,
        options,
    };
    let mut list = match keep_list.then(|| List::open(folder)).transpose() {
        Ok(list) => list,
        Err(_) => {
            report.list_failed = true;
            None
        }
    };
    let mut unsaved = 0;
    for set in &sets {
        if report.stopped_by.is_some() {
            report.left.extend(set.iter().map(|media| media.id.clone()));
            continue;
        }
        unsaved += export.copy_set(set, list.as_mut(), &mut report).await;
        if unsaved >= BETWEEN_SAVES {
            report.list_failed |= save(list.as_ref(), folder);
            unsaved = 0;
        }
    }
    if unsaved > 0 {
        report.list_failed |= save(list.as_ref(), folder);
    }
    Ok(report)
}

/// Saves the list, and says whether it failed.
fn save(list: Option<&List>, folder: &Path) -> bool {
    list.is_some_and(|list| list.save(folder).is_err())
}

impl Export<'_> {
    /// Copies files that go together, so that they get the same name. Returns how many were done.
    async fn copy_set(
        &mut self,
        set: &[&Media],
        mut list: Option<&mut List>,
        report: &mut ExportReport,
    ) -> usize {
        let folder = self.options.folder;
        let mut copies: Vec<(&Media, Unfinished)> = Vec::new();
        for media in set {
            let before = self.now.bytes;
            self.now.number += 1;
            (self.progress)(self.now);
            if report.stopped_by.is_some() {
                report.left.push(media.id.clone());
                continue;
            }
            let source = source_of(self.options.device, &media.file);
            let known = list.as_ref().and_then(|list| list.find(&source));
            let known = known.filter(|entry| entry.bytes == media.bytes());
            let is_there = match known.and_then(|entry| Some((entry, entry.path(folder)?))) {
                Some((entry, path)) => is_copy(&path, entry.bytes, &entry.sha256, self.stop).await,
                None => Ok(false),
            };
            let copied = match is_there {
                Ok(true) => Ok(None),
                Ok(false) => self.bring(media).await.map(Some),
                Err(stopped) => Err(stopped.into()),
            };
            self.now.bytes = before + media.bytes();
            (self.progress)(self.now);
            match copied {
                Ok(None) => report.there.push(media.id.clone()),
                Ok(Some(copy)) => copies.push((media, copy)),
                Err(trouble) => fail(report, media, trouble),
            }
        }
        // What came before a cable that went out is good, and gets its name too.
        let taken = set.iter().find_map(|media| media.taken);
        let mut done = 0;
        if copies.is_empty() {
            return done;
        }
        match self.places(taken, &copies).await {
            Ok(places) => {
                for ((media, copy), (file, is_there)) in copies.into_iter().zip(places) {
                    let path = self.options.folder.join(&file);
                    let placed = if is_there {
                        Ok(())
                    } else {
                        place(&copy, &path)
                    };
                    if let Err(error) = placed {
                        fail(report, media, error.into());
                        continue;
                    }
                    done += 1;
                    let id = media.id.clone();
                    let bytes = media.bytes();
                    if let Some(list) = list.as_mut() {
                        let source = source_of(self.options.device, &media.file);
                        list.add(source, file.clone(), bytes, copy.sha256.clone());
                    }
                    if is_there {
                        report.there.push(id);
                    } else {
                        report.exported.push(Exported { id, file, bytes });
                    }
                }
            }
            Err(trouble) => {
                let (code, stops) = match trouble {
                    Trouble::Here(code) => (code, false),
                    Trouble::All(code) => (code, true),
                };
                for (media, _) in &copies {
                    fail(report, media, Trouble::Here(code));
                }
                if stops {
                    report.stopped_by.get_or_insert(code);
                }
            }
        }
        done
    }

    /// Brings a file to the disk, under a name of its own, and reads it back.
    async fn bring(&mut self, media: &Media) -> Result<Unfinished, Trouble> {
        if !is_good_name(media.name()) {
            return Err(Trouble::Here("export.badName"));
        }
        let folder = self.options.folder;
        self.parts += 1;
        let path = folder.join(format!(".griddo-part-{}-{}", self.mark, self.parts));
        let mut output = self.options.drive.create(&path)?;
        let mut copy = Unfinished {
            path,
            sha256: String::new(),
        };
        self.check_source(media).await?;
        let mut hash = Sha256::new();
        let (mut read, start) = (0, self.now.bytes);
        while read < media.bytes() {
            let length = self.options.limits.piece;
            let piece = self.iphone.read_media(media.path(), read, length);
            let piece = self.stop.or(piece).await.ok_or(MediaError::Stopped)?;
            let piece = piece.map_err(MediaError::from)?;
            if piece.is_empty() {
                return Err(MediaError::SourceChanged.into());
            }
            hash.update(&piece);
            output.write_all(&piece)?;
            read += piece.len() as u64;
            self.now.bytes = start + read.min(media.bytes());
            (self.progress)(self.now);
        }
        output.finish()?;
        drop(output);
        self.check_source(media).await?;
        copy.sha256 = hex(&hash.finalize());
        if read == media.bytes() && is_copy(&copy.path, read, &copy.sha256, self.stop).await? {
            Ok(copy)
        } else {
            Err(Trouble::Here("export.notTheSame"))
        }
    }

    /// Fails when the file is not the one that was analysed.
    async fn check_source(&self, media: &Media) -> Result<(), MediaError> {
        let now = self.stop.or(self.iphone.media_file(media.path())).await;
        if now.ok_or(MediaError::Stopped)?? == media.file {
            Ok(())
        } else {
            Err(MediaError::SourceChanged)
        }
    }

    /// Where each copy goes, and whether the same is there already. All of them get the same number
    /// when a name is taken by something else.
    async fn places(
        &self,
        taken: Option<time::PrimitiveDateTime>,
        copies: &[(&Media, Unfinished)],
    ) -> Result<Vec<(String, bool)>, Trouble> {
        let folder = match taken {
            Some(taken) => format!(
                "{0:04}/{0:04}-{1:02}",
                taken.year(),
                u8::from(taken.month())
            ),
            None => self.options.no_date.to_owned(),
        };
        make_folders(self.options.folder, &folder)?;
        let mut number = 1;
        loop {
            let mut places = Vec::new();
            for (media, copy) in copies {
                let file = format!("{folder}/{}", numbered(media.name(), number));
                let path = self.options.folder.join(&file);
                match fs::symlink_metadata(&path) {
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        places.push((file, false));
                    }
                    Err(error) => return Err(error.into()),
                    Ok(_) if is_copy(&path, media.bytes(), &copy.sha256, self.stop).await? => {
                        places.push((file, true));
                    }
                    Ok(_) => break,
                }
            }
            if places.len() == copies.len() {
                return Ok(places);
            }
            number += 1;
        }
    }
}

fn fail(report: &mut ExportReport, media: &Media, trouble: Trouble) {
    let code = match trouble {
        Trouble::Here(code) => code,
        Trouble::All(code) => {
            report.stopped_by.get_or_insert(code);
            report.left.push(media.id.clone());
            return;
        }
    };
    report.failed.push(ExportFailure {
        id: media.id.clone(),
        code: code.to_owned(),
    });
}

/// Gives a copy its name, which nothing has yet. Not every disk can do both in one step, so the name
/// is taken first.
fn place(copy: &Unfinished, path: &Path) -> io::Result<()> {
    drop(File::options().write(true).create_new(true).open(path)?);
    fs::rename(&copy.path, path).inspect_err(|_| {
        // It is the empty one that was made right above.
        drop(fs::remove_file(path));
    })
}

/// Makes the folders inside the chosen one. A link in the way could lead somewhere else.
fn make_folders(root: &Path, inside: &str) -> io::Result<()> {
    let mut path = root.to_owned();
    if !fs::metadata(&path)?.is_dir() {
        return Err(io::ErrorKind::NotFound.into());
    }
    for name in inside.split('/') {
        path.push(name);
        match fs::create_dir(&path) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if !fs::symlink_metadata(&path)?.is_dir() {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
            }
            result => result?,
        }
    }
    Ok(())
}

/// Whether a file of the computer has this content. It takes a while with a large one, so the
/// person can ask to stop.
async fn is_copy(path: &Path, bytes: u64, sha256: &str, stop: &Stop) -> Result<bool, MediaError> {
    let is_file =
        fs::symlink_metadata(path).is_ok_and(|about| about.is_file() && about.len() == bytes);
    let file = File::open(path).ok().filter(|_| is_file);
    let Some(mut file) = file else {
        return Ok(false);
    };
    let mut hash = Sha256::new();
    let mut piece = vec![0; 256 * 1024];
    loop {
        match file.read(&mut piece) {
            Ok(0) => return Ok(hex(&hash.finalize()) == sha256),
            Ok(length) => hash.update(&piece[..length]),
            Err(_) => return Ok(false),
        }
        // Lets the others go on, such as who asks to stop.
        tokio::task::yield_now().await;
        if stop.is_asked() {
            return Err(MediaError::Stopped);
        }
    }
}

/// `IMG_0001.HEIC` or, when that name is taken, `IMG_0001 (2).HEIC`.
fn numbered(name: &str, number: u32) -> String {
    match (number, name.rsplit_once('.')) {
        (1, _) => name.to_owned(),
        (_, Some((start, kind))) => format!("{start} ({number}).{kind}"),
        (_, None) => format!("{name} ({number})"),
    }
}

/// Whether every system takes the name. The iPhone never gives another, but an app may.
fn is_good_name(name: &str) -> bool {
    let start = name.split('.').next().unwrap_or_default().to_uppercase();
    let is_port = |start: &str| {
        let number = start.strip_prefix("COM").or(start.strip_prefix("LPT"));
        number.is_some_and(|number| number.len() == 1)
    };
    let is_bad = |letter: char| letter.is_control() || r#"<>:"/\|?*"#.contains(letter);
    !name.is_empty()
        && !name.contains(is_bad)
        && !name.starts_with('.')
        && !name.ends_with(['.', ' '])
        && name.len() <= LONGEST_NAME
        && !TAKEN_BY_WINDOWS.contains(&start.trim())
        && !is_port(start.trim())
}

fn moment() -> u128 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map(|time| time.as_nanos()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_some_system_does_not_take_are_refused() {
        for name in ["IMG_0001.HEIC", "Férias 2026.jpg", "a (2).MOV", "CONTA.png"] {
            assert!(is_good_name(name), "{name}");
        }
        for name in [
            "",
            "..",
            ".hidden.jpg",
            "CON.jpg",
            "com1.png",
            "a:b.jpg",
            "a\\b.jpg",
            "a.jpg.",
            "a\n.jpg",
        ] {
            assert!(!is_good_name(name), "{name}");
        }
    }
}
