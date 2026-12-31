//! Names that the person gives to widgets, kept only on this computer.
//!
//! The iPhone does not name a widget, and two of the same app look alike in a list. What is saved
//! is the name and fingerprints that tell the widget again: nothing of what was chosen in it can be
//! read back from the file.

use std::{
    collections::BTreeMap,
    fs, io,
    path::PathBuf,
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    device::DeviceId,
    disk::{fingerprint_of, replace_private_file},
    item::content_hash,
    snapshot::Snapshot,
    widget::{self, Part, WidgetRef},
};

const LONGEST: usize = 40;

#[derive(Debug, Error)]
pub enum NicknameError {
    #[error("the name is empty or too long")]
    BadName,
    #[error("another widget has this name")]
    Taken,
    #[error("there is no such widget")]
    UnknownWidget,
    #[error("the names of the widgets could not be saved: {0}")]
    NotSaved(io::Error),
}

impl NicknameError {
    /// Stable identifier used to pick the translated text.
    pub fn code(&self) -> &'static str {
        match self {
            Self::BadName => "widget.badName",
            Self::Taken => "widget.nameTaken",
            Self::UnknownWidget => "widget.unknown",
            Self::NotSaved(_) => "widget.nameNotSaved",
        }
    }
}

/// What tells a widget that has a name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Clues {
    /// The instance: the place on the screens or in the stack that the iPhone gave a name to.
    instance: String,
    /// The app, the kind and the size.
    kind: String,
    choice: Option<String>,
}

/// The names of the widgets of one iPhone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Nicknames(BTreeMap<String, Clues>);

/// Whose name each one is, on one read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Named {
    pub sure: BTreeMap<WidgetRef, String>,
    /// Names whose widget may be one of these. Only the person can tell.
    pub doubts: Vec<Doubt>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Doubt {
    pub name: String,
    pub candidates: Vec<WidgetRef>,
}

impl Nicknames {
    /// Finds the widget of each name. It is only sure when nothing else could be it.
    pub fn on(&self, read: &Snapshot) -> Named {
        let widgets: Vec<(WidgetRef, Clues)> = clues(read);
        let mut named = Named::default();
        let mut open = Vec::new();
        for (name, old) in &self.0 {
            match find(old, &widgets) {
                Match::Sure(at) if !named.sure.contains_key(&at) => {
                    named.sure.insert(at, name.clone());
                }
                Match::Sure(at) => open.push((name, vec![at])),
                Match::Doubt(candidates) => open.push((name, candidates)),
                // It may come back, such as when the person puts the widget there again.
                Match::Away => {}
            }
        }
        for (name, mut candidates) in open {
            candidates.retain(|at| !named.sure.contains_key(at));
            if !candidates.is_empty() {
                let name = name.clone();
                named.doubts.push(Doubt { name, candidates });
            }
        }
        named
    }

    /// Gives a name to a widget, in place of the one that it had. It is also how the person answers
    /// a doubt.
    pub fn give(
        &mut self,
        at: &WidgetRef,
        name: &str,
        read: &Snapshot,
    ) -> Result<(), NicknameError> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() || name.chars().count() > LONGEST {
            return Err(NicknameError::BadName);
        }
        let mut widgets = clues(read).into_iter();
        let widget = widgets.find(|(other, _)| other == at);
        let (_, clues) = widget.ok_or(NicknameError::UnknownWidget)?;
        let named = self.on(read);
        let mut others = named.sure.iter().filter(|(other, _)| *other != at);
        if others.any(|(_, other)| *other == name) {
            return Err(NicknameError::Taken);
        }
        if let Some(old) = named.sure.get(at) {
            self.0.remove(old);
        }
        self.0.insert(name, clues);
        Ok(())
    }

    pub fn forget(&mut self, name: &str) {
        self.0.remove(name);
    }
}

enum Match {
    Sure(WidgetRef),
    Doubt(Vec<WidgetRef>),
    Away,
}

fn find(old: &Clues, widgets: &[(WidgetRef, Clues)]) -> Match {
    let alike = |test: &dyn Fn(&Clues) -> bool| -> Vec<WidgetRef> {
        let widgets = widgets.iter().filter(|(_, new)| new.kind == old.kind);
        let widgets = widgets.filter(|(_, new)| test(new));
        widgets.map(|(at, _)| at.clone()).collect()
    };
    let one_or_doubt = |mut found: Vec<WidgetRef>| match found.len() {
        0 => Match::Away,
        1 => Match::Sure(found.remove(0)),
        _ => Match::Doubt(found),
    };
    if old.choice.is_some() {
        let same = alike(&|new| new.choice == old.choice);
        if same.len() > 1 {
            let here = alike(&|new| new.choice == old.choice && new.instance == old.instance);
            return if here.len() == 1 {
                one_or_doubt(here)
            } else {
                Match::Doubt(same)
            };
        }
        if !same.is_empty() {
            return one_or_doubt(same);
        }
        // The place is the same and what it shows is not, or nobody can tell any more.
        let maybe = alike(&|new| new.instance == old.instance || new.choice.is_none());
        return if maybe.is_empty() {
            Match::Away
        } else {
            Match::Doubt(maybe)
        };
    }
    let here = alike(&|new| new.instance == old.instance);
    if !here.is_empty() {
        return one_or_doubt(here);
    }
    match alike(&|_| true) {
        maybe if maybe.is_empty() => Match::Away,
        maybe => Match::Doubt(maybe),
    }
}

fn clues(read: &Snapshot) -> Vec<(WidgetRef, Clues)> {
    let of = |at: &WidgetRef, part: &Part<'_>| {
        let item = read.item(&at.item).map(|item| item.own_id().to_string());
        let hash = |text: String| content_hash(&plist::Value::String(text));
        Clues {
            instance: hash(item.unwrap_or_default()),
            kind: hash(format!("{}/{}", part.kind(), part.size().as_str())),
            choice: part.choice().map(content_hash),
        }
    };
    let all = widget::all(read).into_iter();
    all.map(|(at, part)| {
        let clues = of(&at, &part);
        (at, clues)
    })
    .collect()
}

/// The folder with the names of the widgets of every iPhone.
#[derive(Clone, Debug)]
pub struct NicknameStore {
    root: PathBuf,
}

impl NicknameStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn file_of(&self, device: &DeviceId) -> PathBuf {
        self.root.join(format!("{}.json", fingerprint_of(device)))
    }

    /// The names of the widgets of an iPhone. A file that makes no sense counts as none, since a name
    /// is only a help.
    pub fn read(&self, device: &DeviceId) -> Nicknames {
        let content = fs::read(self.file_of(device)).ok();
        let names = content.and_then(|content| serde_json::from_slice(&content).ok());
        names.unwrap_or_default()
    }

    pub fn save(&self, device: &DeviceId, names: &Nicknames) -> Result<(), NicknameError> {
        let path = self.file_of(device);
        let result = if names.0.is_empty() {
            match fs::remove_file(&path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            }
        } else {
            let content = serde_json::to_vec_pretty(names).map_err(io::Error::from);
            content.and_then(|content| replace_private_file(&path, &content))
        };
        result.map_err(NicknameError::NotSaved)
    }
}
