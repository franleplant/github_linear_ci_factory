//! The rules behind Plumbline's guarantees, and nothing else.
//!
//! Every function here is total, does no input or output, and depends on no other crate. That is
//! what lets one rule be proved in Lean, checked here by Kani, and called by the product without
//! a second copy. If a rule matters to a guarantee, it belongs here, not in an area crate.

pub mod access;
pub mod agents;
pub mod approval;
pub mod ask;
pub mod assist;
pub mod authors;
pub mod branch;
pub mod budget;
pub mod compare;
pub mod customers;
pub mod deploy;
pub mod direction;
pub mod evidence;
pub mod export;
pub mod flags;
pub mod fleet;
pub mod freedom;
pub mod graph;
pub mod hold;
pub mod home;
pub mod inbox;
pub mod lease;
pub mod machines;
pub mod moderation;
pub mod moves;
pub mod overlap;
pub mod pace;
pub mod plan;
pub mod policy;
pub mod proofs;
pub mod pulls;
pub mod queue;
pub mod reads;
pub mod refresh;
pub mod repeat;
pub mod reviews;
pub mod rulebook;
pub mod runs;
pub mod splice;
pub mod spot;
pub mod steering;
pub mod sync;
pub mod target;
pub mod teams;
pub mod tickets;
pub mod trouble;
pub mod trust;
pub mod unattended;
pub mod wish;
pub mod workbenches;

// What people say to each other, and what they decide.
pub mod chat;
pub mod decision;
