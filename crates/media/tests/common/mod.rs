//! What the tests of the photos have in common.
#![allow(clippy::unwrap_used, dead_code)]

use std::{fs, path::Path, sync::Arc};

use griddo_core::{
    device::{DeviceGateway, DeviceId, DeviceSession},
    raw::RawIconState,
};
use griddo_media::{Analysis, Library, Limits, Media, MediaError, Stop};
use griddo_simulator::{Shot, SimulatedGateway, SimulatedIphone, SimulatedMedia};
use plist::Value;

pub const LIMITS: Limits = Limits {
    piece: 1000,
    preview: 100_000,
};

pub fn iphone(files: &[(&str, SimulatedMedia)]) -> SimulatedIphone {
    let screens = Value::Array(vec![Value::Array(Vec::new())]);
    let iphone = SimulatedIphone::with_screens(RawIconState::from_value(screens).unwrap());
    for (path, media) in files {
        iphone.add_media(path, media.clone());
    }
    iphone
}

/// A connection that ends when the cable is pulled, as with a real one.
pub async fn connect(iphone: &SimulatedIphone) -> Arc<dyn DeviceSession> {
    let gateway = SimulatedGateway::new([Arc::new(iphone.clone())]);
    let id = gateway.devices().await.unwrap()[0].id.clone();
    gateway.connect(&id).await.unwrap()
}

pub fn id() -> DeviceId {
    DeviceId::new("SIMULATED-0000")
}

pub fn shot(taken: &str) -> Shot {
    Shot {
        taken: (!taken.is_empty()).then(|| taken.to_owned()),
        picture: 1,
        ..Shot::default()
    }
}

/// The photo or the video of a Live Photo.
pub fn live(content: &str) -> Shot {
    Shot {
        content: Some(content.to_owned()),
        seconds: 3,
        ..shot("2026:10:05 14:03:11")
    }
}

pub async fn try_analyze(iphone: &dyn DeviceSession) -> Result<Analysis, MediaError> {
    Library::analyze(iphone, "a", &Stop::default(), &|_| ()).await
}

pub async fn analyze(iphone: &dyn DeviceSession) -> Library {
    let analysis = try_analyze(iphone).await.unwrap();
    assert!(analysis.stopped_by.is_none());
    analysis.library
}

pub fn find<'a>(library: &'a Library, path: &str) -> &'a Media {
    let mut files = library.files().iter();
    files.find(|media| media.path() == path).unwrap()
}

/// The paths of every file in a folder, from there.
pub fn files_in(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let path = path.strip_prefix(folder).unwrap();
                found.push(path.to_str().unwrap().replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}
