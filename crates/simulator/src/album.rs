//! Photos and videos made up on the spot, with the parts that Griddo reads from the real ones.
//!
//! Only their start and their end exist. What is between them is filled in when somebody reads it,
//! so that a large video takes no memory.

use std::collections::BTreeMap;

use griddo_core::device::DeviceError;
use serde::Deserialize;

use crate::picture;

const DATA: &str = include_str!("../data/album.json");
const MEGABYTE: u64 = 1_000_000;

const PICTURES: &[&[u8]] = &[
    include_bytes!("../data/photos/1.jpg"),
    include_bytes!("../data/photos/2.jpg"),
    include_bytes!("../data/photos/3.jpg"),
    include_bytes!("../data/photos/4.jpg"),
    include_bytes!("../data/photos/5.jpg"),
    include_bytes!("../data/photos/6.jpg"),
];

const JPEG_END: &[u8] = &[0xff, 0xd9];
/// Seconds between the start of the time of the movies and the one of the computers.
const MOVIES_BEFORE_COMPUTERS: i64 = 2_082_844_800;

/// A file among the photos.
#[derive(Clone, Debug)]
pub struct SimulatedMedia {
    start: Vec<u8>,
    filling: u64,
    end: Vec<u8>,
    pub(crate) modified: i64,
}

/// What the camera writes about a photo or a video.
#[derive(Clone, Debug, Default)]
pub struct Shot {
    /// As the camera writes it, such as `2026:10:05 14:03:11`.
    pub taken: Option<String>,
    /// What the two parts of a Live Photo have in common.
    pub content: Option<String>,
    pub seconds: u32,
    /// Which of the pictures it shows, from 1.
    pub picture: usize,
}

impl SimulatedMedia {
    /// Any file, with nothing between its start and its end.
    pub fn of(content: &[u8]) -> Self {
        Self {
            start: content.to_vec(),
            filling: 0,
            end: Vec::new(),
            modified: 1_790_000_000_000_000_000,
        }
    }

    /// A JPEG that shows something, with the same picture, small, inside.
    pub fn jpeg(shot: &Shot) -> Self {
        let picture = PICTURES[shot.picture.saturating_sub(1) % PICTURES.len()];
        let mut camera = b"Exif\0\0".to_vec();
        camera.extend(camera_part(shot, false, Some(picture)));
        let mut start = vec![0xff, 0xd8, 0xff, 0xe1];
        start.extend(half(camera.len() + 2));
        start.extend(camera);
        start.extend(&picture[2..]);
        Self {
            end: JPEG_END.to_vec(),
            ..Self::of(&start)
        }
    }

    /// A HEIC with everything but a picture that can be drawn.
    pub fn heic(shot: &Shot) -> Self {
        let mut camera = vec![0; 4];
        camera.extend(camera_part(shot, false, None));
        let kind = part(b"ftyp", &[b"heic\0\0\0\0mif1heic"]);
        let entry = |id: u8, kind: &[u8]| part(b"infe", &[&[2, 0, 0, 0, 0, id, 0, 0], kind, &[0]]);
        let list = [entry(1, b"hvc1"), entry(2, b"Exif")].concat();
        let list = part(b"iinf", &[&[0, 0, 0, 0, 0, 2], &list]);
        let places = |start: usize| {
            let place = [
                &half(2)[..],
                &half(0),
                &half(1),
                &word(start),
                &word(camera.len()),
            ];
            let head = [0, 0, 0, 0, 0x44, 0, 0, 1];
            let places = part(b"iloc", &[&head, &place.concat()]);
            part(b"meta", &[&[0; 4], &list, &places])
        };
        let before = kind.len() + places(0).len() + 16;
        let mut start = [kind, places(before)].concat();
        start.extend(open_part(b"mdat", camera.len() as u64));
        start.extend(camera);
        Self::of(&start)
    }

    /// A MOV, which says a time as the clock showed it.
    pub fn mov(shot: &Shot) -> Self {
        let taken = shot.taken.as_ref().map(|taken| {
            let (date, time) = taken.split_once(' ').unwrap_or_default();
            format!("{}T{time}-0300", date.replace(':', "-"))
        });
        let names = [
            ("com.apple.quicktime.content.identifier", &shot.content),
            ("com.apple.quicktime.creationdate", &taken),
        ];
        let told: Vec<_> = names
            .into_iter()
            .filter_map(|(name, value)| Some((name, value.as_ref()?)))
            .collect();
        let keys = told
            .iter()
            .map(|(name, _)| part(b"mdta", &[name.as_bytes()]));
        let keys = keys.collect::<Vec<_>>().concat();
        let values = told.iter().enumerate().map(|(index, (_, value))| {
            let value = part(b"data", &[&word(1), &word(0), value.as_bytes()]);
            part(&word(index + 1), &[&value])
        });
        let values = values.collect::<Vec<_>>().concat();
        let about = [
            part(b"hdlr", &[&[0; 8], b"mdta", &[0; 14]]),
            part(b"keys", &[&word(0), &word(told.len()), &keys]),
            part(b"ilst", &[&values]),
        ];
        Self::movie(b"qt  ", shot.seconds, 0, &part(b"meta", &[&about.concat()]))
    }

    /// An MP4, which says the time of Greenwich.
    pub fn mp4(shot: &Shot) -> Self {
        let made = shot.taken.as_deref().and_then(seconds_of);
        let made = made.map_or(0, |made| made + MOVIES_BEFORE_COMPUTERS);
        Self::movie(b"isom", shot.seconds, made, &[])
    }

    fn movie(brand: &[u8], seconds: u32, made: i64, about: &[u8]) -> Self {
        let mut start = part(b"ftyp", &[brand, &[0; 4], brand]);
        start.extend(open_part(b"mdat", 0));
        let made = word(usize::try_from(made).unwrap_or(0));
        let length = (seconds * 600).to_be_bytes();
        let header = [&word(0)[..], &made, &made, &word(600), &length, &[0; 80]];
        let header = part(b"mvhd", &[&header.concat()]);
        Self {
            end: part(b"moov", &[&header, about]),
            ..Self::of(&start)
        }
    }

    /// A PNG of the screen, with what iOS writes in one.
    pub fn screenshot(shot: &Shot) -> Result<Self, DeviceError> {
        let mut png = picture::icon(shot.taken.as_deref().unwrap_or_default())?;
        let camera = camera_part(shot, true, None);
        let mut chunk = b"eXIf".to_vec();
        chunk.extend(&camera);
        let check = checksum(&chunk).to_be_bytes();
        let chunk = [&word(camera.len()), &chunk[..], &check].concat();
        // After the header, which always takes the same.
        png.splice(33..33, chunk);
        Ok(Self::of(&png))
    }

    /// What was changed in a photo.
    pub fn adjustments() -> Self {
        Self::of(
            br#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>adjustmentFormatIdentifier</key>
<string>com.apple.photo</string></dict></plist>
"#,
        )
    }

    /// Makes it take this much.
    pub fn with_size(mut self, bytes: u64) -> Self {
        let more = bytes.saturating_sub(self.size());
        self.filling += more;
        // The part with the picture grows with it.
        if let Some(at) = self.start.windows(4).position(|part| part == b"mdat") {
            let size = &mut self.start[at + 4..at + 12];
            let before = size
                .iter()
                .fold(0, |size, byte| size << 8 | u64::from(*byte));
            size.copy_from_slice(&(before + more).to_be_bytes());
        }
        self
    }

    /// Leaves out the last bytes, as in a file that did not finish arriving.
    pub fn without_its_end(mut self) -> Self {
        self.end.clear();
        self.start.truncate(self.start.len().saturating_sub(24));
        self
    }

    pub(crate) fn size(&self) -> u64 {
        self.start.len() as u64 + self.filling + self.end.len() as u64
    }

    pub(crate) fn read(&self, offset: u64, length: u32) -> Vec<u8> {
        let end = (offset + u64::from(length)).min(self.size());
        let start = self.start.len() as u64;
        (offset..end)
            .map(|at| match usize::try_from(at) {
                Ok(at) if at < self.start.len() => self.start[at],
                _ if at < start + self.filling => (at % 251) as u8,
                _ => self.end[(at - start - self.filling) as usize],
            })
            .collect()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Line {
    path: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    same_as: Option<String>,
    #[serde(default)]
    taken: Option<String>,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    seconds: u32,
    #[serde(default)]
    picture: usize,
    #[serde(default)]
    megabytes: u64,
}

pub(crate) type Album = BTreeMap<String, SimulatedMedia>;

/// The photos of the demonstration.
#[expect(
    clippy::expect_used,
    reason = "the file is part of the program and the tests read it"
)]
pub(crate) fn demo() -> Album {
    let lines: Vec<Line> = serde_json::from_str(DATA).expect("a valid album");
    let mut album = Album::new();
    for line in lines {
        let shot = Shot {
            taken: line.taken,
            content: line.content,
            seconds: line.seconds,
            picture: line.picture,
        };
        let media = match (&line.same_as, line.kind.as_str()) {
            (Some(other), _) => album[other].clone(),
            (_, "jpeg") => SimulatedMedia::jpeg(&shot),
            (_, "heic") => SimulatedMedia::heic(&shot),
            (_, "mov") => SimulatedMedia::mov(&shot),
            (_, "mp4") => SimulatedMedia::mp4(&shot),
            (_, "png") => SimulatedMedia::screenshot(&shot).expect("a picture"),
            _ => SimulatedMedia::adjustments(),
        };
        // Each one takes a little more than the last, as no two real ones take the same.
        let bytes = line.megabytes * MEGABYTE + album.len() as u64 * 1000;
        let grows = line.same_as.is_none() && line.megabytes > 0;
        let media = if grows { media.with_size(bytes) } else { media };
        album.insert(line.path, media);
    }
    album
}

fn half(number: usize) -> [u8; 2] {
    u16::try_from(number).unwrap_or(u16::MAX).to_be_bytes()
}

fn word(number: usize) -> [u8; 4] {
    u32::try_from(number).unwrap_or(u32::MAX).to_be_bytes()
}

/// One of the boxes of a movie.
fn part(kind: &[u8; 4], content: &[&[u8]]) -> Vec<u8> {
    let content = content.concat();
    [&word(content.len() + 8)[..], kind, &content].concat()
}

/// The start of one that may be large.
fn open_part(kind: &[u8; 4], content: u64) -> Vec<u8> {
    [&word(1)[..], kind, &(content + 16).to_be_bytes()].concat()
}

/// A field of what the camera writes: its number, its type, how many there are, and the bytes.
type Field<'a> = (u16, u16, usize, &'a [u8]);

/// A list of fields that starts at this place, and what they have.
fn list(at: usize, fields: &[Field<'_>], next: usize) -> Vec<u8> {
    let mut list = half(fields.len()).to_vec();
    let mut more: Vec<u8> = Vec::new();
    let after = at + 2 + fields.len() * 12 + 4;
    for (number, kind, count, bytes) in fields {
        list.extend(number.to_be_bytes());
        list.extend(kind.to_be_bytes());
        list.extend(word(*count));
        if bytes.len() <= 4 {
            let mut bytes = bytes.to_vec();
            bytes.resize(4, 0);
            list.extend(bytes);
        } else {
            list.extend(word(after + more.len()));
            more.extend(*bytes);
        }
    }
    list.extend(word(next));
    list.extend(more);
    list
}

fn camera_part(shot: &Shot, is_screenshot: bool, small: Option<&[u8]>) -> Vec<u8> {
    const TEXT: u16 = 2;
    const NUMBER: u16 = 4;
    const ANYTHING: u16 = 7;
    let taken = shot.taken.as_ref().map(|taken| format!("{taken}\0"));
    let content = shot.content.as_ref().map(|content| {
        let content = format!("{content}\0");
        let field: Field<'_> = (0x11, TEXT, content.len(), content.as_bytes());
        [&b"Apple iOS\0\0\x01MM"[..], &list(14, &[field], 0)].concat()
    });
    let mut fields: Vec<Field<'_>> = Vec::new();
    if let Some(taken) = &taken {
        fields.push((0x9003, TEXT, taken.len(), taken.as_bytes()));
    }
    if let Some(content) = &content {
        fields.push((0x927c, ANYTHING, content.len(), content));
    }
    let comment = b"ASCII\0\0\0Screenshot";
    if is_screenshot {
        fields.push((0x9286, ANYTHING, comment.len(), comment));
    }
    // The first list has one field, and the one of the camera comes after it.
    let camera_at = 8 + 18;
    let camera = list(camera_at, &fields, 0);
    let small_at = small.map_or(0, |_| camera_at + camera.len());
    let first = list(8, &[(0x8769, NUMBER, 1, &word(camera_at))], small_at);
    let mut all = [&b"MM\0\x2a"[..], &word(8), &first, &camera].concat();
    if let Some(small) = small {
        let start = small_at + 2 + 2 * 12 + 4;
        let (start, size) = (word(start), word(small.len()));
        let fields = [(0x0201, NUMBER, 1, &start[..]), (0x0202, NUMBER, 1, &size)];
        all.extend(list(small_at, &fields, 0));
        all.extend(small);
    }
    all
}

/// Seconds since the start of 1970, for a time in Greenwich.
fn seconds_of(taken: &str) -> Option<i64> {
    let parts: Option<Vec<i64>> = taken
        .split([':', ' '])
        .map(|part| part.parse().ok())
        .collect();
    let [year, month, day, hour, minute, second] = parts?[..] else {
        return None;
    };
    // Days of the civil calendar, with the years starting in March.
    let year = if month <= 2 { year - 1 } else { year };
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = year * 365 + year / 4 - year / 100 + year / 400 + day_of_year - 719_468;
    Some(((days * 24 + hour) * 60 + minute) * 60 + second)
}

/// CRC-32, which a PNG has after each part.
fn checksum(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            sum >> 1 ^ (0xedb8_8320 & (sum & 1).wrapping_neg())
        })
    })
}
