//! What software is made of (CODE-14): the packages that lock files name, how versions compare in
//! each ecosystem, and which published advisories are about which versions.
//!
//! Nothing here asks anyone anything. It reads bytes that are given to it.

pub mod advisory;
pub mod licenses;
pub mod locks;
pub mod version;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Where packages with the same kind of name and version come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub enum Ecosystem {
    #[serde(rename = "crates.io")]
    Cargo,
    #[serde(rename = "npm")]
    Npm,
    Go,
    PyPI,
    RubyGems,
    Packagist,
    NuGet,
    Maven,
}
impl Ecosystem {
    pub const ALL: [Ecosystem; 8] = [
        Ecosystem::Cargo,
        Ecosystem::Npm,
        Ecosystem::Go,
        Ecosystem::PyPI,
        Ecosystem::RubyGems,
        Ecosystem::Packagist,
        Ecosystem::NuGet,
        Ecosystem::Maven,
    ];
    /// Its name in the OSV format, which published advisories come in.
    pub fn name(self) -> &'static str {
        match self {
            Ecosystem::Cargo => "crates.io",
            Ecosystem::Npm => "npm",
            Ecosystem::Go => "Go",
            Ecosystem::PyPI => "PyPI",
            Ecosystem::RubyGems => "RubyGems",
            Ecosystem::Packagist => "Packagist",
            Ecosystem::NuGet => "NuGet",
            Ecosystem::Maven => "Maven",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.name() == name)
    }
    /// The one way to write a name, for ecosystems where several mean the same.
    pub fn same_name(self, name: &str) -> String {
        match self {
            Ecosystem::PyPI => {
                let lower = name.to_lowercase();
                lower.split(['-', '_', '.']).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
            }
            Ecosystem::NuGet | Ecosystem::Packagist => name.to_lowercase(),
            _ => name.to_owned(),
        }
    }
}
