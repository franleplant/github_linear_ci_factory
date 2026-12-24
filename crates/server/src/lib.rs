//! Plumbline over HTTP. Everything here is generated from the registry or carries bytes: a rule about
//! the product does not belong in this crate.

// The one place that knows the real time and real randomness.
#![allow(clippy::disallowed_methods)]

pub mod advisories;
pub mod auth;
pub mod backup;
pub mod catalog;
pub mod clear;
pub mod describe;
pub mod doors;
pub mod files;
pub mod follow;
pub mod front;
pub mod git;
pub mod health;
pub mod http;
pub mod lfs;
pub mod limits;
pub(crate) mod live;
pub mod machines;
pub mod mail;
pub mod mcp;
pub mod mirror;
mod notices;
pub mod oauth;
pub mod outgoing;
pub mod outside;
pub mod pages;
pub mod pictures;
pub mod promise;
pub mod proofs;
pub mod push;
pub mod s3;
pub mod scim;
pub mod signing;
pub mod ssh;
pub mod sso;
pub mod stop;
pub mod upkeep;
pub mod who;

/// Where the server gets the time from. Tests give it their own.
pub type Clock = std::sync::Arc<dyn Fn() -> u64 + Send + Sync>;

/// Milliseconds since 1970.
pub fn now() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
    #[cfg(feature = "moved-clock")]
    let now = moved(now);
    now
}

/// For the test day of QUAL-15, which has hours of work in minutes: the milliseconds in the file that
/// `DAY_CLOCK` names are added. No release is built with this.
#[cfg(feature = "moved-clock")]
fn moved(now: u64) -> u64 {
    use std::sync::atomic::{AtomicI64, Ordering};
    static BY: AtomicI64 = AtomicI64::new(0);
    let file = std::env::var("DAY_CLOCK").unwrap_or_default();
    if let Some(by) = std::fs::read_to_string(file).ok().and_then(|s| s.trim().parse().ok()) {
        BY.store(by, Ordering::Relaxed);
    }
    now.saturating_add_signed(BY.load(Ordering::Relaxed))
}

/// Which release this is, as written in `Cargo.toml`.
pub fn release() -> store_pg::release::Release {
    store_pg::release::read(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}
