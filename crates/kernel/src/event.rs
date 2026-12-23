use crate::access::Scope;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Something that happened. Workflows can start from any of these (WF-2), the screen and MCP
/// clients follow them (MCP-11), and history is made of them (G13).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Event {
    /// Such as `ticket.claimed`.
    pub kind: String,
    /// The object it happened to, such as `ticket:k3f9`.
    pub subject: String,
    /// Who can see it: anyone who can read this place.
    pub scope: Scope,
    /// References and small fields only, never text people wrote.
    pub data: Value,
    /// Its cause is not to be relied on: someone who cannot write there, an outside service, or a
    /// run that had executed or read untrusted content (ACC-14).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub untrusted: bool,
    /// It belongs in the audit log (ACC-8).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub audited: bool,
}

/// A kind of event. Declared once by its area and listed in the registry, which is where the
/// workflow editor and the documentation get them from.
pub trait EventType: Serialize + JsonSchema {
    const KIND: &'static str;
    /// One plain sentence, shown in the trigger picker.
    const ABOUT: &'static str;
    /// Whether it matters for security or administration, and so belongs in the audit log (ACC-8):
    /// access, policy, secrets, bypasses, deletion and the like.
    /// Administrators then see it wherever it happened, private channels included, so it must not
    /// say anything that was written there.
    const AUDITED: bool = false;
}
