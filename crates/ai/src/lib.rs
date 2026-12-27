//! Help from an AI, with the key of each person.
//!
//! The AI only suggests. What it answers goes through the rules of [`griddo_core`] and then to
//! the person, who decides. It never sees the identifier or the name of the iPhone, and it
//! cannot write to it or remove anything.

mod assistant;
mod claude;
mod companies;
mod compatible;
mod organize;
mod provider;
mod usage;

pub use assistant::{AiError, Answer, ApiKey, Assistant, ModelChoice, Picture, Question, Tokens};
pub use companies::{CompaniesFound, PersonName, find_companies, question as companies_question};
pub use organize::{OrganizeError, Request, Suggestion, organize, question as organize_question};
pub use provider::{AiSettings, Effort, Protocol, Provider, connect, provider, providers};
pub use usage::{UsageReading, UsedApp, question as usage_question, read_usage};
