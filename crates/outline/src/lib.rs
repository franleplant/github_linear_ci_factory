//! What the parts of a repository are, which of them use which, and what they say about
//! themselves (CODE-19).
//!
//! All of it is read from the files as they are, without running or compiling anything. A part is
//! a folder: that of a package, or one that people keep apart from the others at the top.

pub mod layout;
pub mod manifest;
pub mod words;

pub use layout::{Layout, Part};
