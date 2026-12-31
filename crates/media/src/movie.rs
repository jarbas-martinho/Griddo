//! The boxes that HEIC, MOV and MP4 are made of.

use time::{Duration, PrimitiveDateTime, macros::datetime};

use crate::{MediaError, exif, source::Source};

/// Movies count the time from here.
const START_OF_TIME: PrimitiveDateTime = datetime!(1904-01-01 0:00);

/// Far more than a movie has at one level.
const MOST_BOXES: usize = 256;

const CONTENT: &[u8] = b"com.apple.quicktime.content.identifier";
const TAKEN: &[u8] = b"com.apple.quicktime.creationdate";

#[derive(Clone, Copy, Debug)]
struct Part {
    kind: [u8; 4],
    /// Where its content starts and ends in the file.
    start: u64,
    end: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Movie {
    pub(crate) taken: Option<PrimitiveDateTime>,
    pub(crate) seconds: Option<u32>,
    pub(crate) content: Option<String>,
    pub(crate) is_whole: bool,
}

/// The boxes of a part of the file, and whether the last one ends where it says.
async fn parts(source: &Source<'_>, start: u64, end: u64) -> Result<(Vec<Part>, bool), MediaError> {
    let mut parts = Vec::new();
    let mut at = start;
    while at < end && parts.len() < MOST_BOXES {
        let header = source.read(at, 16).await?;
        let Some((kind, size, length)) = header_of(&header, end - at) else {
            return Ok((parts, false));
        };
        let after = at.saturating_add(size);
        parts.push(Part {
            kind,
            start: at + length,
            end: after.min(end),
        });
        if after > end {
            return Ok((parts, false));
        }
        at = after;
    }
    Ok((parts, true))
}

/// The kind, the size and the length of the header.
fn header_of(header: &[u8], left: u64) -> Option<([u8; 4], u64, u64)> {
    let size = u64::from(word(header, 0)?);
    let kind = header.get(4..8)?.try_into().ok()?;
    let (size, length) = match size {
        // Until the end of the file.
        0 => (left, 8),
        1 => (long(header, 8)?, 16),
        size => (size, 8),
    };
    (size >= length).then_some((kind, size, length))
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}

fn half(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes(bytes.try_into().ok()?).into())
}

fn long(bytes: &[u8], at: usize) -> Option<u64> {
    let bytes = bytes.get(at..at.checked_add(8)?)?;
    Some(u64::from_be_bytes(bytes.try_into().ok()?))
}

/// The same boxes, in bytes that are here already.
fn inside(bytes: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut parts = Vec::new();
    let mut at = 0;
    while at < bytes.len() && parts.len() < MOST_BOXES {
        let left = &bytes[at..];
        let Some((kind, size, length)) = header_of(left, left.len() as u64) else {
            break;
        };
        let size = usize::try_from(size).unwrap_or(usize::MAX).min(left.len());
        let length = usize::try_from(length).unwrap_or(size).min(size);
        parts.push((kind, &left[length..size]));
        at += size;
    }
    parts
}

fn find<'a>(bytes: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    let mut parts = inside(bytes).into_iter();
    parts.find(|(other, _)| other == kind).map(|(_, part)| part)
}

pub(crate) async fn read(source: &Source<'_>) -> Result<Movie, MediaError> {
    let (top, is_whole) = parts(source, 0, source.file.size).await?;
    let Some(about) = top.iter().find(|part| &part.kind == b"moov") else {
        return Ok(Movie::default());
    };
    let mut movie = Movie {
        is_whole,
        ..Movie::default()
    };
    let mut utc = None;
    for part in parts(source, about.start, about.end).await?.0 {
        let content = match &part.kind {
            b"mvhd" | b"meta" => source.read(part.start, part.end - part.start).await?,
            _ => continue,
        };
        if &part.kind == b"mvhd" {
            (utc, movie.seconds) = header(&content).unwrap_or_default();
        } else {
            let told = |name| exif::text(value(&content, name)?);
            movie.content = told(CONTENT);
            movie.taken = told(TAKEN).and_then(|text| exif::moment(text.as_bytes()));
        }
    }
    // It is the time of Greenwich, and better than none.
    movie.taken = movie.taken.or(utc);
    Ok(movie)
}

type Header = (Option<PrimitiveDateTime>, Option<u32>);

fn header(bytes: &[u8]) -> Option<Header> {
    let (made, scale, length) = if *bytes.first()? == 1 {
        (long(bytes, 4)?, word(bytes, 20)?, long(bytes, 24)?)
    } else {
        let (made, length) = (word(bytes, 4)?, word(bytes, 16)?);
        (made.into(), word(bytes, 12)?, length.into())
    };
    let made = i64::try_from(made).ok().filter(|made| *made > 0);
    let made = made.and_then(|made| START_OF_TIME.checked_add(Duration::seconds(made)));
    let seconds = length.checked_div(scale.into());
    Some((made, seconds.and_then(|seconds| seconds.try_into().ok())))
}

/// What a movie tells under a name. The names are in one box and the values in another.
fn value<'a>(meta: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    // MP4 has a version before the first box, and MOV does not.
    let meta = match meta.get(4..8)? {
        b"hdlr" => meta,
        _ => meta.get(4..)?,
    };
    let keys = find(meta, b"keys")?.get(8..)?;
    let mut keys = inside(keys).into_iter();
    let index = keys.position(|(_, key)| key == name)? + 1;
    let index = u32::try_from(index).ok()?.to_be_bytes();
    find(find(meta, b"ilst")?, &index)
        .and_then(|item| find(item, b"data"))?
        .get(8..)
}

/// Where a HEIC keeps what the camera wrote, and whether all of its parts are there.
pub(crate) async fn camera_part(
    source: &Source<'_>,
) -> Result<(Option<Vec<u8>>, bool), MediaError> {
    let (top, is_whole) = parts(source, 0, source.file.size).await?;
    let Some(meta) = top.iter().find(|part| &part.kind == b"meta") else {
        return Ok((None, false));
    };
    let meta = source.read(meta.start, meta.end - meta.start).await?;
    let place = meta.get(4..).and_then(place_of_exif);
    let Some((start, length)) = place else {
        return Ok((None, is_whole));
    };
    let is_there = start
        .checked_add(length)
        .is_some_and(|end| end <= source.file.size);
    let part = source.read(start, length).await?;
    // It says first how far its own start is.
    let skipped = word(&part, 0).and_then(|skipped| usize::try_from(skipped).ok());
    let start = skipped.and_then(|skipped| skipped.checked_add(4));
    let part = start
        .and_then(|start| part.get(start..))
        .map(<[u8]>::to_vec);
    Ok((part, is_whole && is_there))
}

fn place_of_exif(meta: &[u8]) -> Option<(u64, u64)> {
    let list = find(meta, b"iinf")?;
    let entries = if *list.first()? == 0 { 6 } else { 8 };
    let mut entries = inside(list.get(entries..)?).into_iter();
    let id = entries.find_map(|(_, entry)| {
        let (id, kind) = match entry.first()? {
            2 => (half(entry, 4)?, entry.get(8..12)?),
            3 => (word(entry, 4)?, entry.get(10..14)?),
            _ => return None,
        };
        (kind == b"Exif").then_some(id)
    })?;
    place_of(find(meta, b"iloc")?, id)
}

fn place_of(places: &[u8], wanted: u32) -> Option<(u64, u64)> {
    let version = *places.first()?;
    let sizes = [*places.get(4)?, *places.get(5)?];
    let [offset, length, base, index] =
        [sizes[0] >> 4, sizes[0] & 15, sizes[1] >> 4, sizes[1] & 15].map(usize::from);
    let index = if version == 0 { 0 } else { index };
    let mut at = 6;
    let mut next = |size: usize| -> Option<u64> {
        let bytes = places.get(at..at + size)?;
        at += size;
        Some(
            bytes
                .iter()
                .fold(0, |number, byte| number << 8 | u64::from(*byte)),
        )
    };
    let count = next(if version < 2 { 2 } else { 4 })?;
    for _ in 0..count {
        let id = next(if version < 2 { 2 } else { 4 })?;
        // Other ways to say a place are not used for this part.
        let is_in_the_file = version == 0 || next(2)? & 15 == 0;
        next(2)?;
        let base = next(base)?;
        let mut first = None;
        for _ in 0..next(2)? {
            next(index)?;
            let place = (base.checked_add(next(offset)?)?, next(length)?);
            first = first.or(Some(place));
        }
        if id == u64::from(wanted) {
            return first.filter(|_| is_in_the_file);
        }
    }
    None
}
