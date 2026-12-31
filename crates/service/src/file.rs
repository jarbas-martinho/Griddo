//! Files that the person chooses in the interface.

use std::fmt;

use base64::{DecodeError, Engine, prelude::BASE64_STANDARD};
use serde::Deserialize;

/// The content of a file, which travels as base64.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export, type = "string"))]
pub struct FileContent(Vec<u8>);

impl FileContent {
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

impl From<Vec<u8>> for FileContent {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl TryFrom<String> for FileContent {
    type Error = DecodeError;

    fn try_from(text: String) -> Result<Self, DecodeError> {
        BASE64_STANDARD.decode(text).map(Self)
    }
}

impl fmt::Debug for FileContent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "FileContent({} bytes)", self.0.len())
    }
}

/// A picture ready for the interface to show.
pub(crate) fn png_url(png: &[u8]) -> String {
    data_url("image/png", png)
}

pub(crate) fn data_url(format: &str, content: &[u8]) -> String {
    format!("data:{format};base64,{}", BASE64_STANDARD.encode(content))
}
