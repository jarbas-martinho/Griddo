//! The few things that Griddo reads from what a camera writes about a photo. Places are not among
//! them.

use time::{Date, Month, PrimitiveDateTime, Time};

/// Numbers of the fields, as in the EXIF standard.
const EXIF_PART: u16 = 0x8769;
const TAKEN: u16 = 0x9003;
const MAKER: u16 = 0x927c;
const COMMENT: u16 = 0x9286;
const THUMBNAIL: u16 = 0x0201;
const THUMBNAIL_SIZE: u16 = 0x0202;

const APPLE: &[u8] = b"Apple iOS\0";
/// The fields of Apple come after its name, a version and the order of the bytes.
const APPLE_FIELDS: usize = 14;
/// What the photo and the video of a Live Photo have in common.
const APPLE_CONTENT: u16 = 0x0011;

/// Far more than a camera writes in one list.
const MOST_FIELDS: usize = 512;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Exif {
    pub(crate) taken: Option<PrimitiveDateTime>,
    pub(crate) is_screenshot: bool,
    pub(crate) content: Option<String>,
    /// Where a small JPEG of the photo is, from the start of these bytes.
    pub(crate) thumbnail: Option<(usize, usize)>,
}

struct Tiff<'a> {
    bytes: &'a [u8],
    is_little: bool,
}

struct Field<'a> {
    number: u16,
    /// The field itself, for what is small enough to be in it.
    value: u32,
    bytes: &'a [u8],
}

impl<'a> Tiff<'a> {
    fn number<const N: usize>(&self, at: usize) -> Option<u32> {
        let bytes = self.bytes.get(at..at.checked_add(N)?)?;
        let one = |number: u32, byte: &u8| number << 8 | u32::from(*byte);
        Some(if self.is_little {
            bytes.iter().rev().fold(0, one)
        } else {
            bytes.iter().fold(0, one)
        })
    }

    /// The fields of a list, and where the next one is.
    fn fields(&self, at: usize) -> Option<(Vec<Field<'a>>, usize)> {
        let count = usize::try_from(self.number::<2>(at)?).ok()?;
        let fields = (0..count.min(MOST_FIELDS)).filter_map(|index| {
            let at = at.checked_add(2 + index * 12)?;
            let kind = self.number::<2>(at + 2)?;
            let each = match kind {
                1 | 2 | 7 => 1,
                3 => 2,
                4 | 9 => 4,
                _ => 8,
            };
            let length = usize::try_from(self.number::<4>(at + 4)?).ok()?;
            let length = length.checked_mul(each)?;
            let start = if length <= 4 {
                at + 8
            } else {
                usize::try_from(self.number::<4>(at + 8)?).ok()?
            };
            let bytes = self.bytes.get(start..start.checked_add(length)?)?;
            let value = match kind {
                3 => self.number::<2>(at + 8)?,
                _ => self.number::<4>(at + 8)?,
            };
            let number = u16::try_from(self.number::<2>(at)?).ok()?;
            Some(Field {
                number,
                value,
                bytes,
            })
        });
        let next = self.number::<4>(at.checked_add(2 + count * 12)?);
        let next = next.and_then(|next| usize::try_from(next).ok());
        Some((fields.collect(), next.unwrap_or(0)))
    }
}

/// Reads the part of a photo that starts with the order of the bytes, `II` or `MM`.
pub(crate) fn read(bytes: &[u8]) -> Exif {
    read_all(bytes).unwrap_or_default()
}

fn read_all(bytes: &[u8]) -> Option<Exif> {
    let is_little = match bytes.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let tiff = Tiff { bytes, is_little };
    let (first, second) = tiff.fields(usize::try_from(tiff.number::<4>(4)?).ok()?)?;
    let mut exif = Exif::default();
    if second > 0
        && let Some((fields, _)) = tiff.fields(second)
    {
        let find = |number| fields.iter().find(|field| field.number == number);
        let place = find(THUMBNAIL).zip(find(THUMBNAIL_SIZE));
        exif.thumbnail = place.and_then(|(start, size)| {
            let place = (
                usize::try_from(start.value).ok()?,
                usize::try_from(size.value).ok()?,
            );
            let thumbnail = bytes.get(place.0..place.0.checked_add(place.1)?)?;
            thumbnail.starts_with(b"\xff\xd8").then_some(place)
        });
    }
    let part = first.iter().find(|field| field.number == EXIF_PART);
    let part = part.and_then(|part| tiff.fields(usize::try_from(part.value).ok()?));
    for field in part.map(|(fields, _)| fields).unwrap_or_default() {
        match field.number {
            TAKEN => exif.taken = moment(field.bytes),
            COMMENT => exif.is_screenshot = has(field.bytes, b"Screenshot"),
            MAKER => exif.content = content_of_apple(field.bytes),
            _ => {}
        }
    }
    Some(exif)
}

fn content_of_apple(bytes: &[u8]) -> Option<String> {
    if !bytes.starts_with(APPLE) {
        return None;
    }
    let tiff = Tiff {
        bytes,
        is_little: bytes.get(12..14)? == b"II",
    };
    let (fields, _) = tiff.fields(APPLE_FIELDS)?;
    let content = fields.iter().find(|field| field.number == APPLE_CONTENT)?;
    text(content.bytes)
}

pub(crate) fn text(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?.trim_matches(['\0', ' ']);
    (!text.is_empty()).then(|| text.to_owned())
}

pub(crate) fn has(bytes: &[u8], word: &[u8]) -> bool {
    bytes.windows(word.len()).any(|part| part == word)
}

/// A moment like `2026:10:05 14:03:11` or `2026-10-05T14:03:11-0300`, as the clock of the iPhone
/// showed it.
pub(crate) fn moment(bytes: &[u8]) -> Option<PrimitiveDateTime> {
    let digits = |from: usize, length: usize| -> Option<u16> {
        let part = bytes.get(from..from + length)?;
        std::str::from_utf8(part).ok()?.parse().ok()
    };
    let small = |from| u8::try_from(digits(from, 2)?).ok();
    let year = digits(0, 4).filter(|year| *year > 0)?;
    let month = Month::try_from(small(5)?).ok()?;
    let date = Date::from_calendar_date(year.into(), month, small(8)?).ok()?;
    let time = Time::from_hms(small(11)?, small(14)?, small(17)?).ok()?;
    Some(PrimitiveDateTime::new(date, time))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_that_make_no_sense_say_nothing() {
        for bytes in [
            &b""[..],
            b"II",
            b"MM\0\x2a\xff\xff\xff\xff",
            b"II\x2a\0\x08\0\0\0\xff\xff",
            b"II\x2a\0\x08\0\0\0\x01\0\x69\x87\x04\0\x01\0\0\0\x08\0\0\0\0\0\0\0",
        ] {
            assert_eq!(read(bytes), Exif::default());
        }
    }

    #[test]
    fn a_date_that_a_camera_without_a_clock_writes_is_no_date() {
        assert_eq!(moment(b"0000:00:00 00:00:00"), None);
        assert_eq!(moment(b"    :  :     :  :  "), None);
        assert!(moment(b"2026:10:05 14:03:11\0").is_some());
        assert!(moment(b"2026-10-05T14:03:11-0300").is_some());
    }
}
