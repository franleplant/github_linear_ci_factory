//! The one way anything in Plumbline is read or changed.
//!
//! An organization is one ordered log. A command runs alone against the state at position `n` and
//! commits its events, its changes and its repeat key together as position `n + 1`, or leaves no
//! trace. So a guarantee about Plumbline is an invariant of one sequential machine, whatever number of
//! servers, retries and crashes surround it.
//!
//! Area crates see only [`Tx`] and [`View`]. Both check access on every read and write, so an
//! area cannot forget to.

pub mod access;
mod added;
mod again;
pub mod closing;
pub mod engine;
pub mod event;
mod fields;
pub mod follow;
mod held;
pub mod hold;
pub mod key;
pub mod log;
mod lookout;
pub mod moderation;
pub mod op;
pub mod outbox;
mod parsed;
pub mod policy;
pub mod reads;
pub mod record;
pub mod service;
pub mod store;
#[cfg(feature = "stored")]
mod stored;
pub mod trust;
pub mod tx;
pub mod watch;

pub use access::{
    Actor, Author, Caps, Client, Grant, Member, MemberKind, Organization, Place, Scope, Subject, Taken, Token,
};
pub use engine::{Engine, Reply, Request};
pub use event::{Event, EventType};
pub use held::AgentHold;
pub use lookout::Looked;
pub use op::{Command, Fault, Later, Operation, Query, Refusal, Registry};
pub use record::Record;
pub use rules::access::{Action, Level, Role, Visibility};
pub use trust::Origin;
pub use tx::{Tx, View};
