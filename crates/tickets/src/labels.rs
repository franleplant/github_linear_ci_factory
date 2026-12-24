//! The labels that a repository offers for tickets about it (TKT-1, CODE-21), with what each is for.
//! A ticket can have any other label too.

use crate::operation;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<List>().command::<Set>().event::<LabelsChanged>()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Label {
    pub name: String,
    /// When to use it.
    #[serde(default)]
    pub about: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RepositoryLabels {
    pub repo: String,
    pub labels: Vec<Label>,
    pub by: Author,
    pub origin: Origin,
}
impl Record for RepositoryLabels {
    const TABLE: &'static str = "repository_labels";
    type Key = String;
    fn key(&self) -> String {
        self.repo.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
/// The labels of a repository were changed.
#[derive(Serialize, JsonSchema)]
pub struct LabelsChanged {
    pub repo: String,
}
impl EventType for LabelsChanged {
    const KIND: &'static str = "labels.changed";
    const ABOUT: &'static str = "The labels that a repository offers for tickets were changed.";
}

pub fn of(v: &View, repo: &str) -> Result<Vec<Label>, Fault> {
    Ok(v.get::<RepositoryLabels>(&repo.to_owned())?.map(|l| l.labels).unwrap_or_default())
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "LabelsIn")]
pub struct ListIn {
    /// The identifier of a repository. All that you can read, if left out.
    #[serde(default)]
    pub repo: Option<String>,
}
operation!(List: ListIn => Vec<Label>, "tickets.labels", "Labels", "The labels that repositories offer for tickets, with what each is for. Tickets can have others as well.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Vec<Label>, Fault> {
        if let Some(repo) = i.repo {
            v.require(&Scope::repo(&repo), Level::Read)?;
            return of(v, &repo);
        }
        let mut all: Vec<Label> = Vec::new();
        for l in v.list::<RepositoryLabels>(&(), None, usize::MAX)?.items.into_iter().flat_map(|r| r.labels) {
            if !all.iter().any(|a| a.name == l.name) {
                all.push(l);
            }
        }
        all.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(all)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SetLabelsIn")]
pub struct SetIn {
    /// The identifier of the repository.
    pub repo: String,
    /// All of its labels.
    pub labels: Vec<Label>,
}
operation!(Set: SetIn => Vec<Label>, "tickets.set_labels", "Set labels of a repository", "Says which labels a repository offers for tickets about it, and what each is for. A new repository created from this one gets the same.");
impl Command for Set {
    fn run(tx: &mut Tx, i: SetIn) -> Result<Vec<Label>, Fault> {
        let scope = Scope::repo(&i.repo);
        tx.require(&scope, Level::Write)?;
        let mut labels: Vec<Label> = Vec::new();
        for l in i.labels {
            // Written as they are on tickets.
            let Some(name) = crate::ops::tidy(&[l.name]).pop() else { continue };
            let about = l.about.trim().to_owned();
            if about.chars().count() > 200 {
                return Err(Fault::invalid("Say what a label is for in at most 200 characters."));
            }
            if labels.iter().any(|x| x.name == name) {
                return Err(Fault::invalid(format!("The label {name} is there twice. Leave one out.")));
            }
            labels.push(Label { name, about });
        }
        if labels.len() > 100 {
            return Err(Fault::invalid("A repository has at most 100 labels."));
        }
        let texts: Vec<&str> = labels.iter().flat_map(|l| [l.name.as_str(), l.about.as_str()]).collect();
        let old = tx.get::<RepositoryLabels>(&i.repo)?;
        let origin = tx.origin(&scope, &texts, old.as_ref().map(|o| &o.origin))?;
        let kept = RepositoryLabels { repo: i.repo.clone(), labels, by: tx.actor().author(), origin };
        tx.put(&kept)?;
        tx.emit(&scope, &format!("repo:{}", i.repo), &LabelsChanged { repo: i.repo })?;
        Ok(kept.labels)
    }
}
