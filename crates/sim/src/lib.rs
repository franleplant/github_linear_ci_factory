//! Deterministic simulation: the shipped kernel and areas, with time, storage failures, crashes
//! and the order of events all chosen by one seed, so any failure can be replayed exactly.

// This crate is a test tool: stopping loudly is what it is for.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

/// Input for any operation, made from its description.
pub mod inputs;

pub mod access;
pub mod accounts;
pub mod added;
pub mod approvals;
pub mod code;
pub mod contract;
pub mod deployments;
pub mod doors;
pub mod every;
pub mod evidence;
pub mod exchanges;
pub mod faults;
pub mod find;
pub mod inbox;
pub mod index_contract;
pub mod lab;
pub mod leaks;
pub mod memories;
pub mod mind;
pub mod pulls;
pub mod queue;
pub mod rng;
pub mod rulebook;
pub mod runs;
pub mod runs_model;
pub mod script;
pub mod tickets;
pub mod trust;
pub mod world;

pub mod chat;
