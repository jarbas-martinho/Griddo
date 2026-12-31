//! What is among the photos, for as long as the iPhone is open.

use std::collections::{BTreeMap, HashMap, HashSet};

use griddo_core::{
    device::{DeviceError, DeviceSession, MediaFile},
    stop::Stop,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use time::PrimitiveDateTime;

use crate::{
    MediaError,
    look::{Format, look},
    source::{LARGEST_PART, Source},
};

/// Name of a file in one analysis. It leads nowhere outside of it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct MediaId(String);

/// How much to have in memory at a time.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Bytes of each piece of a file.
    pub piece: u32,
    /// The largest file to show whole, when it has no small picture inside.
    pub preview: u64,
}

/// One file among the photos.
#[derive(Clone)]
pub struct Media {
    pub id: MediaId,
    pub(crate) file: MediaFile,
    pub format: Format,
    /// The clock of the iPhone when it was taken.
    pub taken: Option<PrimitiveDateTime>,
    pub seconds: Option<u32>,
    pub is_screenshot: bool,
    pub(crate) content: Option<String>,
    pub(crate) thumbnail: Option<(u64, u64)>,
    /// Whether all of its parts are there. One that the iPhone is still saving is not whole.
    pub is_whole: bool,
    pub(crate) hash: Option<String>,
}

/// Neither the name nor what ties it to other files.
impl std::fmt::Debug for Media {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut media = formatter.debug_struct("Media");
        media.field("format", &self.format).finish_non_exhaustive()
    }
}

impl Media {
    pub fn path(&self) -> &str {
        &self.file.path
    }

    pub fn name(&self) -> &str {
        self.file.path.rsplit('/').next().unwrap_or_default()
    }

    pub fn bytes(&self) -> u64 {
        self.file.size
    }

    /// Whether there is something to show without a decoder.
    pub fn has_preview(&self, limits: Limits) -> bool {
        self.thumbnail.is_some()
            || (self.format.drawn_as().is_some() && self.is_whole && self.bytes() <= limits.preview)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum GroupKind {
    /// A photo and the moment around it.
    LivePhoto,
    /// A photo and what was changed in it.
    Edited,
}

/// Files that make one thing together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "MediaGroup"))]
pub struct Group {
    pub kind: GroupKind,
    pub members: Vec<MediaId>,
    /// Whether a part that should be there is not.
    pub incomplete: bool,
}

/// Files with the very same content.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Repeated {
    pub members: Vec<MediaId>,
    pub bytes: u64,
}

impl Repeated {
    /// What the copies take, without the first one.
    pub fn extra_bytes(&self) -> u64 {
        self.bytes * (self.members.len() as u64).saturating_sub(1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum AnalysisStep {
    Listing,
    Looking {
        number: usize,
        total: usize,
        /// What was found so far.
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        bytes: u64,
    },
    Comparing {
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        bytes: u64,
        #[cfg_attr(feature = "ts", ts(type = "number"))]
        total: u64,
    },
}

/// How an analysis ended.
#[derive(Debug)]
pub struct Analysis {
    pub library: Library,
    /// How many files could not be read.
    pub unreadable: usize,
    /// What made it end before the last file. What was seen until then is in the library.
    pub stopped_by: Option<MediaError>,
}

/// The files of one analysis.
#[derive(Clone, Debug, Default)]
pub struct Library {
    files: Vec<Media>,
    groups: Vec<Group>,
    /// `None` until somebody looks for them until the end.
    repeated: Option<Vec<Repeated>>,
}

impl Library {
    /// Looks at every file. The `name` goes into the ids, so that those of another analysis are no
    /// good here.
    pub async fn analyze(
        iphone: &dyn DeviceSession,
        name: &str,
        stop: &Stop,
        progress: &(dyn Fn(AnalysisStep) + Send + Sync),
    ) -> Result<Analysis, MediaError> {
        progress(AnalysisStep::Listing);
        let paths = stop.or(iphone.media()).await.ok_or(MediaError::Stopped)??;
        let total = paths.len();
        let mut files = Vec::with_capacity(total);
        let (mut bytes, mut unreadable, mut stopped_by) = (0, 0, None);
        for (index, path) in paths.iter().enumerate() {
            let number = index + 1;
            match describe(iphone, stop, path).await {
                Ok(mut media) => {
                    media.id = MediaId(format!("{name}-{number}"));
                    bytes += media.bytes();
                    files.push(media);
                }
                // It is gone, or it is not for anybody to read. The others may be fine.
                Err(MediaError::Device(
                    DeviceError::Refused(_) | DeviceError::UnexpectedReply(_),
                )) => unreadable += 1,
                Err(error) => {
                    stopped_by = Some(error);
                    break;
                }
            }
            progress(AnalysisStep::Looking {
                number,
                total,
                bytes,
            });
        }
        let groups = groups_of(&files);
        Ok(Analysis {
            library: Self {
                files,
                groups,
                repeated: None,
            },
            unreadable,
            stopped_by,
        })
    }

    pub fn files(&self) -> &[Media] {
        &self.files
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    /// Files with the same content, those that take the most first.
    pub fn repeated(&self) -> Option<&[Repeated]> {
        self.repeated.as_deref()
    }

    pub(crate) fn find(&self, id: &MediaId) -> Result<&Media, MediaError> {
        let mut files = self.files.iter();
        files
            .find(|media| media.id == *id)
            .ok_or(MediaError::UnknownMedia)
    }

    /// Finds the files with the same content. Only those with the same size are read, to the end.
    ///
    /// What was read stays when it stops, so that it can go on from there.
    pub async fn find_repeated(
        &mut self,
        iphone: &dyn DeviceSession,
        limits: Limits,
        stop: &Stop,
        progress: &(dyn Fn(AnalysisStep) + Send + Sync),
    ) -> Result<(), MediaError> {
        let mut sizes: HashMap<u64, usize> = HashMap::new();
        for media in &self.files {
            *sizes.entry(media.bytes()).or_default() += 1;
        }
        let is_candidate = |media: &Media| media.bytes() > 0 && sizes[&media.bytes()] > 1;
        let candidates = || self.files.iter().filter(|media| is_candidate(media));
        let total = candidates().map(Media::bytes).sum();
        let mut bytes = 0;
        for media in self.files.iter_mut().filter(|media| is_candidate(media)) {
            let before = bytes;
            if media.hash.is_none() {
                let tell = |read| {
                    let bytes = before + read;
                    progress(AnalysisStep::Comparing { bytes, total });
                };
                match hash_of(iphone, &media.file, limits.piece, stop, &tell).await {
                    Ok(hash) => media.hash = Some(hash),
                    // Without all of its content, it is not the same as any other.
                    Err(
                        MediaError::SourceChanged
                        | MediaError::Device(
                            DeviceError::Refused(_) | DeviceError::UnexpectedReply(_),
                        ),
                    ) => {}
                    Err(error) => return Err(error),
                }
            }
            bytes = before + media.bytes();
            progress(AnalysisStep::Comparing { bytes, total });
        }
        let mut same: BTreeMap<(u64, &str), Vec<MediaId>> = BTreeMap::new();
        for media in &self.files {
            if let Some(hash) = &media.hash {
                let same = same.entry((media.bytes(), hash)).or_default();
                same.push(media.id.clone());
            }
        }
        let same = same.into_iter().filter(|(_, members)| members.len() > 1);
        let mut repeated: Vec<Repeated> = same
            .map(|((bytes, _), members)| Repeated { members, bytes })
            .collect();
        repeated.sort_by_key(|repeated| std::cmp::Reverse(repeated.extra_bytes()));
        self.repeated = Some(repeated);
        Ok(())
    }

    /// Something to show for a file: the small picture inside it, or the whole of a small one. It
    /// comes with the name of its format, and is not to be kept.
    pub async fn preview(
        &self,
        iphone: &dyn DeviceSession,
        id: &MediaId,
        limits: Limits,
    ) -> Result<Option<(&'static str, Vec<u8>)>, MediaError> {
        let media = self.find(id)?;
        if !media.has_preview(limits) {
            return Ok(None);
        }
        let (format, start, size) = match media.thumbnail {
            Some((start, size)) if size <= LARGEST_PART => ("image/jpeg", start, size),
            _ => match media.format.drawn_as() {
                Some(format) => (format, 0, media.bytes()),
                None => return Ok(None),
            },
        };
        let mut content = Vec::new();
        while (content.len() as u64) < size {
            let at = content.len() as u64;
            let length = u64::from(limits.piece).min(size - at);
            let length = u32::try_from(length).unwrap_or(limits.piece);
            let piece = iphone.read_media(media.path(), start + at, length).await?;
            if piece.is_empty() {
                return Err(MediaError::SourceChanged);
            }
            content.extend(piece);
        }
        Ok(Some((format, content)))
    }

    /// The files that go together with these, and these, in the order of the analysis.
    pub(crate) fn sets(
        &self,
        ids: &[MediaId],
        with_the_rest: bool,
    ) -> Result<Vec<Vec<&Media>>, MediaError> {
        let files: HashMap<&MediaId, &Media> =
            self.files.iter().map(|media| (&media.id, media)).collect();
        let groups = self.groups.iter();
        let groups: HashMap<&MediaId, &Group> = groups
            .flat_map(|group| group.members.iter().map(move |id| (id, group)))
            .collect();
        let chosen: HashSet<&MediaId> = ids.iter().collect();
        if chosen.iter().any(|id| !files.contains_key(id)) {
            return Err(MediaError::UnknownMedia);
        }
        let mut sets: Vec<Vec<&Media>> = Vec::new();
        let mut taken: HashSet<&MediaId> = HashSet::new();
        for media in &self.files {
            if !chosen.contains(&media.id) || taken.contains(&media.id) {
                continue;
            }
            let set = match groups.get(&media.id) {
                Some(group) => {
                    let members = group.members.iter();
                    let members = members.filter(|id| with_the_rest || chosen.contains(id));
                    members.filter_map(|id| files.get(id).copied()).collect()
                }
                None => vec![media],
            };
            taken.extend(set.iter().map(|file| &file.id));
            sets.push(set);
        }
        Ok(sets)
    }

    pub fn group_of(&self, id: &MediaId) -> Option<&Group> {
        let mut groups = self.groups.iter();
        groups.find(|group| group.members.contains(id))
    }
}

async fn describe(
    iphone: &dyn DeviceSession,
    stop: &Stop,
    path: &str,
) -> Result<Media, MediaError> {
    let source = Source::open(iphone, stop, path).await?;
    let look = look(&source).await?;
    Ok(Media {
        id: MediaId(String::new()),
        format: look.format,
        taken: look.taken,
        seconds: look.seconds,
        is_screenshot: look.is_screenshot,
        content: look.content,
        thumbnail: look.thumbnail,
        is_whole: look.is_whole,
        hash: None,
        file: source.file,
    })
}

/// The fingerprint of the whole content, unless it changed while it was read.
async fn hash_of(
    iphone: &dyn DeviceSession,
    file: &MediaFile,
    piece: u32,
    stop: &Stop,
    progress: &(dyn Fn(u64) + Send + Sync),
) -> Result<String, MediaError> {
    let mut hash = Sha256::new();
    let mut read = 0;
    while read < file.size {
        let content = stop.or(iphone.read_media(&file.path, read, piece)).await;
        let content = content.ok_or(MediaError::Stopped)??;
        if content.is_empty() {
            return Err(MediaError::SourceChanged);
        }
        hash.update(&content);
        read += content.len() as u64;
        progress(read.min(file.size));
    }
    let now = stop.or(iphone.media_file(&file.path)).await;
    if read != file.size || now.ok_or(MediaError::Stopped)?? != *file {
        return Err(MediaError::SourceChanged);
    }
    Ok(hex(&hash.finalize()))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Ties the photo and the video of each Live Photo by what the camera wrote in both, and the changes
/// to their photo by the name, which is all that there is.
fn groups_of(files: &[Media]) -> Vec<Group> {
    let mut groups = Vec::new();
    let mut in_a_group: HashSet<&MediaId> = HashSet::new();
    let mut contents: BTreeMap<&str, Vec<&Media>> = BTreeMap::new();
    for media in files {
        if let Some(content) = &media.content {
            contents.entry(content).or_default().push(media);
        }
    }
    let mut changes: HashMap<(&str, &str), Vec<&Media>> = HashMap::new();
    for media in files.iter().filter(|media| is_change(media)) {
        if let Some(base) = base_of(media.path()) {
            changes.entry(base).or_default().push(media);
        }
    }
    for mut members in contents.into_values() {
        let has = |kind| members.iter().any(|media| media.format.kind() == kind);
        let incomplete = !(has(crate::Kind::Photo) && has(crate::Kind::Video));
        let names: HashSet<_> = members.iter().map(|media| base_of(media.path())).collect();
        let changes = names
            .into_iter()
            .flatten()
            .filter_map(|name| changes.get(&name));
        members.extend(changes.flatten());
        in_a_group.extend(members.iter().map(|media| &media.id));
        groups.push(Group {
            kind: GroupKind::LivePhoto,
            members: members.iter().map(|media| media.id.clone()).collect(),
            incomplete,
        });
    }
    let mut edited: BTreeMap<(&str, &str), Vec<&Media>> = BTreeMap::new();
    for media in files.iter().filter(|media| !in_a_group.contains(&media.id)) {
        if let Some(base) = base_of(media.path()) {
            edited.entry(base).or_default().push(media);
        }
    }
    for members in edited.into_values() {
        let changes = members.iter().filter(|media| is_change(media)).count();
        if changes == 0 {
            continue;
        }
        groups.push(Group {
            kind: GroupKind::Edited,
            members: members.iter().map(|media| media.id.clone()).collect(),
            incomplete: changes == members.len(),
        });
    }
    groups
}

fn is_change(media: &Media) -> bool {
    media.format == Format::Adjustments
}

/// The folder and the number of a name such as `IMG_0001.HEIC`, `IMG_E0001.JPG` or `IMG_O0001.AAE`,
/// which iOS gives to what belongs together.
fn base_of(path: &str) -> Option<(&str, &str)> {
    let (folder, name) = path.split_once('/')?;
    let number = name.split_once('.')?.0.strip_prefix("IMG_")?;
    let number = number.strip_prefix(['E', 'O']).unwrap_or(number);
    let is_number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    is_number.then_some((folder, number))
}
