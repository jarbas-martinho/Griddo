//! What the interface gets to show about the contacts.

use std::{collections::BTreeMap, fmt};

use griddo_ai::Tokens;
use griddo_contacts::{
    Fields, Kind,
    copies::Copy,
    repeated::Common,
    suggest::{NewCompany, Reason},
    write::Fate,
};
use serde::{Deserialize, Serialize};

/// What there is to enter the account with.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ContactsDoor {
    /// The e-mail of the password that is kept in this computer.
    pub kept: Option<String>,
    /// Whether the system has where to keep a password.
    pub can_keep: bool,
}

/// The open account.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ContactsView {
    /// The e-mail of the account.
    pub account: String,
    /// In the order of their names.
    pub contacts: Vec<ContactView>,
    pub repeated: Vec<RepeatedView>,
    /// Cards that Griddo does not understand, and leaves alone.
    pub unreadable: usize,
    /// Phones that miss an area code that nobody told yet.
    pub without_area_code: usize,
    /// The names of things that Griddo knows how to write, in the order to offer them.
    pub labels: BTreeMap<Kind, Vec<String>>,
    pub copies: usize,
    /// Who changed in the account, which took away what the person had filled in.
    pub lost_edits: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ContactView {
    pub id: String,
    /// What to call it, which is never empty while there is something to show.
    pub name: String,
    /// As it is in the account.
    pub now: Fields,
    /// As it would be written. `None` when nothing changes.
    pub after: Option<Fields>,
    /// Whether the person filled it in, which takes the place of the suggestions.
    pub is_edited: bool,
    /// Whether what the person filled in is to be written.
    pub is_picked: bool,
    pub tips: Vec<TipView>,
    pub lists: Vec<String>,
    pub has_photo: bool,
}

/// A suggestion about one contact.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TipView {
    pub id: String,
    pub reason: Reason,
    pub before: String,
    pub after: String,
    pub company: Option<NewCompany>,
    pub is_guess: bool,
    pub is_on: bool,
}

/// Contacts that may be the same person.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RepeatedView {
    pub contacts: Vec<String>,
    pub common: Vec<Common>,
}

/// One yes or no of the person.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TipPick {
    pub contact: String,
    /// The suggestion, or nothing for what the person filled in.
    pub tip: Option<String>,
}

/// What will be written if the person says yes.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ContactsPlan {
    /// Goes back with the yes, to say what it is about.
    pub fingerprint: String,
    pub contacts: Vec<PlannedContact>,
    /// Contacts of the copy that are not in the account any more. They are not created again.
    pub gone: usize,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PlannedContact {
    pub id: String,
    pub name: String,
    pub before: Fields,
    pub after: Fields,
}

/// What happened to each contact of the plan.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ContactsWritten {
    /// In the order of the plan.
    pub fates: Vec<Fate>,
    /// The contacts as they were.
    pub copy: Option<Copy>,
    /// Code of what made it stop before the end.
    pub stopped_by: Option<String>,
    /// How the account is now, or `None` when it did not say.
    pub now: Option<ContactsView>,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ContactCopies {
    pub folder: String,
    /// The newest first.
    pub copies: Vec<ContactCopyView>,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ContactCopyView {
    pub copy: Copy,
    /// Who is in it. Empty when the file is damaged.
    pub names: Vec<String>,
    /// How many contacts of the account are not like in this copy.
    pub different: usize,
    pub is_damaged: bool,
}

/// Everything that would go to the AI to look for companies.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CompanyQuestion {
    /// `None` for the provider that the person describes.
    pub provider: Option<String>,
    pub address: String,
    pub model: Option<String>,
    pub instructions: String,
    pub text: String,
    /// One line for each contact, as it is sent.
    pub names: Vec<String>,
}

/// What the AI found.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CompanyAnswer {
    /// Who got a suggestion.
    pub contacts: Vec<ContactView>,
    pub tokens: Tokens,
}

/// Shows only the name: these have the data of people.
macro_rules! private {
    ($($view:ident),+ $(,)?) => {$(
        impl fmt::Debug for $view {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(concat!(stringify!($view), "(…)"))
            }
        }
    )+};
}

private!(
    ContactsDoor,
    ContactsView,
    ContactView,
    TipView,
    RepeatedView,
    TipPick,
    ContactsPlan,
    PlannedContact,
    ContactsWritten,
    ContactCopies,
    ContactCopyView,
    CompanyQuestion,
    CompanyAnswer,
);
