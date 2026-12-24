//! The command line program (MCP-17). It asks the server what it can do and turns each operation
//! into a command, so it covers whatever the server covers, and newer servers need no new program.

// A client, not a part of the product that has to be repeatable.
#![allow(clippy::disallowed_methods)]

pub mod command;
pub mod config;
mod connect;
mod moving;
mod offline;
pub mod run;
pub mod show;
mod sign_in;

pub use run::{Io, let_in, run};

/// The name people type.
pub const PROGRAM: &str = "plumbline";
