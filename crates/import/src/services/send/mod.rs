//! Changing what is there, for an import that is kept in step (ADM-7). A change says only what
//! became different here, so that the rest stays as it is there.

mod github;
mod jira;
mod linear;

use super::{Out, Trouble};
use crate::item::{Batch, Stage, Verdict, What};
use crate::model::Service;

/// What to do about one thing.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    /// Nothing if it is not there yet.
    pub key: Option<String>,
    /// The team, project or repository where a new one goes.
    pub within: String,
    /// The same whenever this is tried again, and for nothing else.
    pub token: String,
    /// It was tried before, and nobody knows whether that worked.
    pub again: bool,
    pub change: Change,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Ticket(Box<TicketChange>),
    /// A new pull request.
    Open(Opening),
    Pull {
        title: Option<String>,
        description: Option<String>,
        /// To close it, or to open it again.
        open: Option<bool>,
    },
    Comment {
        on: String,
        under: Option<String>,
        text: String,
    },
    Review {
        on: String,
        verdict: Verdict,
        text: String,
        commit: String,
    },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    /// The key of the repository.
    pub repo: String,
    pub title: String,
    pub description: String,
    pub branch: String,
    pub into: String,
    pub draft: bool,
}
/// What to do about something that changed here.
#[derive(Clone, Debug, PartialEq)]
pub enum Telling {
    Nothing,
    /// Not yet, because something else has to be there first.
    Wait,
    Tell(Change),
}
/// What is not given stays as it is there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TicketChange {
    pub title: Option<String>,
    pub description: Option<String>,
    /// With what the status is called here.
    pub stage: Option<(Stage, Option<String>)>,
    pub priority: Option<u8>,
    /// The key of the person.
    pub assignee: Option<Option<String>>,
    pub labels: Option<Vec<String>>,
    pub estimate: Option<Option<u32>>,
    /// `2026-12-24`.
    pub due: Option<Option<String>>,
}
impl Order {
    /// What a comment or a review is about.
    pub fn on(&self) -> Option<&str> {
        match &self.change {
            Change::Comment { on, .. } | Change::Review { on, .. } => Some(on),
            _ => None,
        }
    }
}
impl Change {
    pub fn is_nothing(&self) -> bool {
        match self {
            Change::Ticket(t) => **t == TicketChange::default(),
            Change::Pull { title, description, open } => title.is_none() && description.is_none() && open.is_none(),
            _ => false,
        }
    }
}

pub fn can(from: Service) -> bool {
    matches!(from, Service::GitHub | Service::Linear | Service::Jira)
}
/// The key belongs to one person, so what others write goes there with their name on it.
pub fn signed(name: &str, text: &str) -> String {
    format!("**{}**{SIGNED}{text}", name.replace(['*', '\n'], ""))
}
/// Put into a name so that it calls nobody there.
pub const NOBODY: char = '\u{200b}';
const SIGNED: &str = " in Plumbline:\n\n";
/// Without what was added so that it could be sent there.
pub fn unsigned(text: &str) -> String {
    let plain = text.replace(&format!("@{NOBODY}"), "@");
    let mut text = plain.as_str();
    if let Some((before, mark)) = text.trim_end().rsplit_once("<!-- plumbline ")
        && mark.ends_with("-->")
        && !mark.trim_end_matches("-->").contains(['>', '\n'])
    {
        text = before.trim_end();
    }
    match text.split_once(SIGNED) {
        Some((name, rest)) if name.starts_with("**") && name.ends_with("**") && !name.contains('\n') => rest.into(),
        _ => text.to_owned(),
    }
}
/// Makes the change, and gives the key of what was changed or made.
pub fn send(from: Service, o: &Out, order: &Order) -> Result<String, Trouble> {
    let key = to(from, o, order)?;
    if order.key.is_none() && order.again {
        // What was made the time before may say what was so then.
        return to(from, o, &Order { key: Some(key), ..order.clone() });
    }
    Ok(key)
}
fn to(from: Service, o: &Out, order: &Order) -> Result<String, Trouble> {
    match from {
        Service::GitHub => github::send(o, order),
        Service::Linear => linear::send(o, order),
        Service::Jira => jira::send(o, order),
        _ => Err(Trouble::Never("Nothing can be changed there.".into())),
    }
}
/// One thing as it is there now, with everybody it names. Nothing if it is gone.
/// `on` is what a comment is about.
pub fn one(from: Service, o: &Out, what: What, key: &str, on: Option<&str>) -> Result<Batch, Trouble> {
    match from {
        Service::GitHub => super::github::one(o, what, key, on),
        Service::Linear => super::linear::one(o, what, key),
        Service::Jira => super::jira::one(o, what, key, on),
        _ => Ok(Batch::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_added_for_the_way_is_taken_off_again() {
        let there = format!("{}\n\n<!-- plumbline a/message:k3 -->", signed("Ada *L*", "Yes.\n\nOr no."));
        assert!(there.starts_with("**Ada L** in Plumbline:\n\n"), "{there}");
        assert_eq!(unsigned(&there), "Yes.\n\nOr no.");
        assert_eq!(unsigned(&format!("Ask @{NOBODY}ada")), "Ask @ada");
        for plain in ["**Ada**: hi", "", "a\n\n<!-- note -->", "Ada in Plumbline:\n\nx"] {
            assert_eq!(unsigned(plain), plain);
        }
    }
}
