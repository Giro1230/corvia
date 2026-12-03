//! Runs on the user's PC: executes AI CLIs, scans what is installed.
#[macro_use]
extern crate corvia_core; // tr!
pub mod cli;
pub mod exec;
pub mod git;
pub mod local;
pub mod remote;
pub mod run;
pub mod scan;
pub mod service;
pub mod stream;
