//! The home screen exactly as the iPhone sends it.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use plist::Value;

use crate::{error::CoreError, item::is_folder};

/// Home screen as read from the iPhone: the dock first, then one list per screen.
///
/// Items are kept as the property list values that arrived. Griddo only moves them, so
/// fields it does not know about go back to the iPhone untouched.
///
/// The one exception are fractions of a second in dates: an XML property list has no place for
/// them, and the iPhone is reported to ignore a write that carries them.
#[derive(Clone, Debug, PartialEq)]
pub struct RawIconState {
    lists: Vec<Vec<Value>>,
}

impl RawIconState {
    /// Checks that the value is a list of lists and keeps it as is.
    pub fn from_value(value: Value) -> Result<Self, CoreError> {
        let Value::Array(outer) = value else {
            return Err(CoreError::UnexpectedFormat(
                "expected a list with the dock and the screens".into(),
            ));
        };
        if outer.is_empty() {
            return Err(CoreError::UnexpectedFormat("the dock is missing".into()));
        }
        let lists = outer
            .into_iter()
            .enumerate()
            .map(|(index, list)| match list {
                Value::Array(mut items) => {
                    items.iter_mut().for_each(drop_fractions_of_seconds);
                    Ok(items)
                }
                _ => Err(CoreError::UnexpectedFormat(format!(
                    "entry {index} is not a list of icons"
                ))),
            })
            .collect::<Result<_, _>>()?;
        Ok(Self { lists })
    }

    /// Reads a property list file, either XML or binary.
    ///
    /// This is also the format of the `backup-telas.plist` written by the original script.
    pub fn from_plist_bytes(bytes: &[u8]) -> Result<Self, CoreError> {
        let value = plist::from_bytes::<Value>(bytes)
            .map_err(|error| CoreError::InvalidPlist(error.to_string()))?;
        Self::from_value(value)
    }

    /// Writes an XML property list.
    pub fn to_plist_bytes(&self) -> Result<Vec<u8>, CoreError> {
        let mut bytes = Vec::new();
        self.to_value()
            .to_writer_xml(&mut bytes)
            .map_err(|error| CoreError::InvalidPlist(error.to_string()))?;
        Ok(bytes)
    }

    /// The value to send to the iPhone.
    pub fn to_value(&self) -> Value {
        Value::Array(self.lists.iter().cloned().map(Value::Array).collect())
    }

    /// Items of the dock.
    pub fn dock(&self) -> &[Value] {
        self.lists.first().map_or(&[], Vec::as_slice)
    }

    /// Items of each screen, in order.
    pub fn pages(&self) -> &[Vec<Value>] {
        self.lists.get(1..).unwrap_or_default()
    }

    /// Everything on the screens, with the folders opened.
    pub(crate) fn loose_values(&self) -> impl Iterator<Item = &Value> {
        self.lists.iter().flatten().flat_map(|value| {
            let folder = value
                .as_dictionary()
                .filter(|_| is_folder(value))
                .and_then(|fields| fields.get("iconLists"))
                .and_then(Value::as_array);
            let inside = folder.into_iter().flatten().filter_map(Value::as_array);
            let alone = (!is_folder(value)).then_some(value);
            alone.into_iter().chain(inside.flatten())
        })
    }

    pub(crate) fn from_lists(dock: Vec<Value>, pages: Vec<Vec<Value>>) -> Self {
        let mut lists = Vec::with_capacity(pages.len() + 1);
        lists.push(dock);
        lists.extend(pages);
        Self { lists }
    }
}

fn drop_fractions_of_seconds(value: &mut Value) {
    match value {
        Value::Date(date) => *date = whole_seconds((*date).into()).into(),
        Value::Array(items) => items.iter_mut().for_each(drop_fractions_of_seconds),
        Value::Dictionary(fields) => fields
            .iter_mut()
            .for_each(|(_, value)| drop_fractions_of_seconds(value)),
        _ => {}
    }
}

fn whole_seconds(time: SystemTime) -> SystemTime {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => UNIX_EPOCH + Duration::from_secs(after.as_secs()),
        Err(before) => UNIX_EPOCH - Duration::from_secs(before.duration().as_secs()),
    }
}
