//! What a file is, by what is in it. Its name says nothing that is worth trusting.

use serde::Serialize;
use time::PrimitiveDateTime;

use crate::{
    MediaError,
    exif::{self, Exif},
    movie,
    source::Source,
};

const PNG_END: &[u8] = b"IEND\xaeB`\x82";
const JPEG_END: &[u8] = b"\xff\xd9";
/// A photo may have other pictures or a few bytes after its end.
const AFTER_THE_END: u64 = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "MediaFormat"))]
pub enum Format {
    Jpeg,
    Png,
    Heic,
    Gif,
    Webp,
    /// DNG and the other ones that are made of the same parts.
    Raw,
    Mov,
    Mp4,
    /// What was changed in a photo, which iOS keeps apart from it.
    Adjustments,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, rename = "MediaKind"))]
pub enum Kind {
    Photo,
    Video,
    Adjustments,
    /// The content does not tell.
    Unknown,
}

impl Format {
    pub fn kind(self) -> Kind {
        match self {
            Self::Jpeg | Self::Png | Self::Heic | Self::Gif | Self::Webp | Self::Raw => Kind::Photo,
            Self::Mov | Self::Mp4 => Kind::Video,
            Self::Adjustments => Kind::Adjustments,
            Self::Other => Kind::Unknown,
        }
    }

    /// The name of the format for a browser, when every browser draws it.
    pub(crate) fn drawn_as(self) -> Option<&'static str> {
        match self {
            Self::Jpeg => Some("image/jpeg"),
            Self::Png => Some("image/png"),
            Self::Gif => Some("image/gif"),
            Self::Webp => Some("image/webp"),
            _ => None,
        }
    }
}

/// What a file tells about itself.
#[derive(Debug)]
pub(crate) struct Look {
    pub(crate) format: Format,
    pub(crate) taken: Option<PrimitiveDateTime>,
    pub(crate) seconds: Option<u32>,
    pub(crate) is_screenshot: bool,
    pub(crate) content: Option<String>,
    /// Where a small JPEG is in the file.
    pub(crate) thumbnail: Option<(u64, u64)>,
    pub(crate) is_whole: bool,
}

pub(crate) async fn look(source: &Source<'_>) -> Result<Look, MediaError> {
    let head = source.head.as_slice();
    let format = format_of(head);
    let mut look = Look {
        format,
        taken: None,
        seconds: None,
        is_screenshot: false,
        content: None,
        thumbnail: None,
        is_whole: !head.is_empty(),
    };
    let mut camera = |exif: Exif, start: Option<u64>| {
        look.taken = exif.taken;
        look.content = exif.content;
        look.is_screenshot = exif.is_screenshot;
        let place = exif.thumbnail.zip(start);
        look.thumbnail = place.and_then(|((from, size), start)| {
            Some((start + u64::try_from(from).ok()?, u64::try_from(size).ok()?))
        });
    };
    match format {
        Format::Jpeg => {
            if let Some((start, part)) = camera_part_of_jpeg(head) {
                camera(exif::read(part), Some(start));
            }
            look.is_whole = ends_with(source, JPEG_END).await?;
        }
        Format::Png => {
            let end = find(head, b"IDAT").unwrap_or(head.len());
            let part = find(&head[..end], b"eXIf").map(|at| &head[at + 4..end]);
            camera(part.map(exif::read).unwrap_or_default(), None);
            look.is_screenshot |= exif::has(&head[..end], b"Screenshot");
            look.is_whole = ends_with(source, PNG_END).await?;
        }
        Format::Heic => {
            let (part, is_whole) = movie::camera_part(source).await?;
            camera(part.map(|part| exif::read(&part)).unwrap_or_default(), None);
            look.is_whole = is_whole;
        }
        Format::Raw => camera(exif::read(head), Some(0)),
        Format::Mov | Format::Mp4 => {
            let movie = movie::read(source).await?;
            look.taken = movie.taken;
            look.seconds = movie.seconds;
            look.content = movie.content;
            look.is_whole = movie.is_whole;
        }
        Format::Gif | Format::Webp | Format::Adjustments | Format::Other => {}
    }
    Ok(look)
}

fn format_of(head: &[u8]) -> Format {
    match head {
        [0xff, 0xd8, 0xff, ..] => Format::Jpeg,
        [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => Format::Png,
        [b'G', b'I', b'F', b'8', ..] => Format::Gif,
        [b'I', b'I', 0x2a, 0, ..] | [b'M', b'M', 0, 0x2a, ..] => Format::Raw,
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Format::Webp,
        [_, _, _, _, b'f', b't', b'y', b'p', brand @ ..] => match brand.get(..4) {
            Some(b"qt  ") => Format::Mov,
            Some(b"heic" | b"heix" | b"hevc" | b"heim" | b"heis" | b"mif1" | b"msf1") => {
                Format::Heic
            }
            Some(_) => Format::Mp4,
            None => Format::Other,
        },
        // An older movie starts with one of its other parts.
        [_, _, _, _, b'm', b'o', b'o', b'v', ..] | [_, _, _, _, b'w', b'i', b'd', b'e', ..] => {
            Format::Mov
        }
        [b'b', b'p', b'l', b'i', b's', b't', ..] | [b'<', b'?', b'x', b'm', b'l', ..]
            if exif::has(head, b"adjustmentFormatIdentifier") =>
        {
            Format::Adjustments
        }
        _ => Format::Other,
    }
}

/// Where the camera wrote about a JPEG.
fn camera_part_of_jpeg(head: &[u8]) -> Option<(u64, &[u8])> {
    let mut at = 2;
    loop {
        let [0xff, marker, high, low] = *head.get(at..at + 4)? else {
            return None;
        };
        let length = usize::from(u16::from_be_bytes([high, low]));
        let part = head.get(at + 4..at + 2 + length)?;
        if marker == 0xe1
            && let Some(camera) = part.strip_prefix(b"Exif\0\0")
        {
            return Some((u64::try_from(at + 10).ok()?, camera));
        }
        // The picture starts here.
        if marker == 0xda {
            return None;
        }
        at += 2 + length;
    }
}

async fn ends_with(source: &Source<'_>, end: &[u8]) -> Result<bool, MediaError> {
    let start = source.file.size.saturating_sub(AFTER_THE_END);
    let last = source.read(start, AFTER_THE_END).await?;
    Ok(exif::has(&last, end))
}

fn find(bytes: &[u8], word: &[u8]) -> Option<usize> {
    bytes.windows(word.len()).position(|part| part == word)
}
