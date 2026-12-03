//! Shared by server and runner: agent files, prompt assembly, plan parsing.
#[macro_use]
pub mod i18n; // first, so tr! is visible below
pub mod agent;
pub mod plan;
pub mod protocol;
