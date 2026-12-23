use super::find;
use crate::gate;
use crate::model::*;
use kernel::tx::Page;
use kernel::*;
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RefsIn {
    pub repo: String,
    /// Only names that start with this.
    #[serde(default)]
    pub starting: String,
    #[serde(default)]
    pub after: Option<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Branch {
    pub name: String,
    pub commit: Oid,
    /// It is where people start, and where pull requests go if nobody says otherwise.
    pub default: bool,
    /// Rules decide what can go into it.
    pub protected: bool,
    pub moved_by: String,
    /// Milliseconds since 1970.
    pub moved_at: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TagView {
    pub name: String,
    /// A commit, or a tag object that says more about one.
    pub target: Oid,
    pub moved_by: String,
    /// Milliseconds since 1970.
    pub moved_at: u64,
}

/// One page of the names under `kind`. Names Plumbline keeps for itself come between branches and
/// tags, so pages are cut by hand.
fn page(v: &View, repo: &Repo, kind: &str, i: &RefsIn) -> Result<Page<Ref>, Fault> {
    const MANY: usize = 100;
    let start = format!("{kind}{}", i.starting);
    let mut items = Vec::new();
    let mut after = None;
    loop {
        let page = v.list::<Ref>(&(&repo.id,), after.as_deref(), 1000)?;
        for r in page.items {
            if r.name.starts_with(&start) && i.after.as_ref().is_none_or(|a| r.name[kind.len()..] > **a) {
                if items.len() == MANY {
                    let last: Option<&Ref> = items.last();
                    let next = last.map(|r| r.name[kind.len()..].to_owned());
                    return Ok(Page { items, next });
                }
                items.push(r);
            }
        }
        match page.next {
            Some(n) => after = Some(n),
            None => return Ok(Page { items, next: None }),
        }
    }
}

operation!(Branches: RefsIn => Page<Branch>, "code.branches", "Branches", "A repository's branches, by name, with the commit each is at.");
impl Query for Branches {
    fn run(v: &View, i: RefsIn) -> Result<Page<Branch>, Fault> {
        let repo = find(v, &i.repo)?;
        let page = page(v, &repo, HEADS, &i)?;
        let mut items = Vec::new();
        for r in page.items {
            let name = r.branch().unwrap_or_default().to_owned();
            items.push(Branch {
                protected: gate::is_protected(&gate::rules_for(v, &repo, &name)?),
                default: name == repo.default_branch,
                name,
                commit: r.target,
                moved_by: r.moved_by,
                moved_at: r.moved_at,
            });
        }
        Ok(Page { items, next: page.next })
    }
}

operation!(Tags: RefsIn => Page<TagView>, "code.tags", "Tags", "A repository's tags, by name.");
impl Query for Tags {
    fn run(v: &View, i: RefsIn) -> Result<Page<TagView>, Fault> {
        let repo = find(v, &i.repo)?;
        let page = page(v, &repo, TAGS, &i)?;
        let tag = |r: Ref| TagView {
            name: r.tag().unwrap_or_default().into(),
            target: r.target,
            moved_by: r.moved_by,
            moved_at: r.moved_at,
        };
        Ok(Page { items: page.items.into_iter().map(tag).collect(), next: page.next })
    }
}
