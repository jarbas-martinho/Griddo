//! A file on the iPhone, read a piece at a time.

use griddo_core::{
    device::{DeviceSession, MediaFile},
    stop::Stop,
};

use crate::MediaError;

/// What tells about most photos is in this much of their start.
const HEAD: u32 = 64 * 1024;

/// The largest part of a file that is worth having in memory to learn about it.
pub(crate) const LARGEST_PART: u64 = 4 * 1024 * 1024;

pub(crate) struct Source<'a> {
    iphone: &'a dyn DeviceSession,
    stop: &'a Stop,
    pub(crate) file: MediaFile,
    pub(crate) head: Vec<u8>,
}

impl<'a> Source<'a> {
    pub(crate) async fn open(
        iphone: &'a dyn DeviceSession,
        stop: &'a Stop,
        path: &str,
    ) -> Result<Self, MediaError> {
        let file = stop.or(iphone.media_file(path)).await;
        let mut source = Self {
            iphone,
            stop,
            file: file.ok_or(MediaError::Stopped)??,
            head: Vec::new(),
        };
        source.head = source.read(0, HEAD.into()).await?;
        Ok(source)
    }

    /// A part of the file, or as much of it as there is.
    pub(crate) async fn read(&self, offset: u64, length: u64) -> Result<Vec<u8>, MediaError> {
        let end = offset.saturating_add(length.min(LARGEST_PART));
        let end = end.min(self.file.size);
        if offset >= end {
            return Ok(Vec::new());
        }
        let in_head = usize::try_from(offset).ok().zip(usize::try_from(end).ok());
        if let Some(part) = in_head.and_then(|(start, end)| self.head.get(start..end)) {
            return Ok(part.to_vec());
        }
        let length = u32::try_from(end - offset).unwrap_or(HEAD);
        let part = self.iphone.read_media(&self.file.path, offset, length);
        Ok(self.stop.or(part).await.ok_or(MediaError::Stopped)??)
    }
}
