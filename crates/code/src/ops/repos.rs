use super::browse::CommitView;
use super::{find, template};
use crate::checks::{CheckResult, ReportedResult, labelled};
use crate::gate;
use crate::model::*;
use crate::transfer::{MovedTo, moved};
use kernel::access::{Place, names::VisibilityName};
use kernel::op::RefusalCode;
use kernel::tx::Page;
use kernel::*;
use objects::names::is_ref_name;
use objects::{Oid, Source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A repository, and what you can do in it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RepoView {
    #[serde(flatten)]
    pub repo: Repo,
    pub visibility: VisibilityName,
    /// Your own level: `read`, `write` or `manage`.
    pub access: access::names::LevelName,
    /// Whether anything has been pushed yet.
    pub empty: bool,
    /// The repository this is a copy of, if you can read that.
    pub forked_from: Option<String>,
    /// The name of the repository that this is a private copy of, in which a vulnerability is fixed.
    /// What merges here merges there too, and is no longer private then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix_of: Option<String>,
    /// Where it is now, if another organization took it over.
    pub moved_to: Option<MovedTo>,
    /// How it is doing, if you asked for that in a list. Nothing while it is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<Doing>,
}
/// How a repository is doing, at the head of its default branch.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Doing {
    pub commit: Oid,
    /// The first line of the message of that commit.
    pub title: String,
    /// When the branch last moved, in milliseconds since 1970.
    pub changed_at: u64,
    /// The checks that failed on exactly these files, by name. Checks that did not run are not here.
    pub failing: Vec<String>,
    /// How many pull requests are open, counted up to 100.
    pub open_pulls: usize,
}
fn doing(v: &View, repo: &Repo) -> Result<Option<Doing>, Fault> {
    let Some(head) = crate::gate::current(v, repo, &format!("{HEADS}{}", repo.default_branch))? else {
        return Ok(None);
    };
    let commit = repo.reader(v)?.commit(head.target()).map_err(crate::packs::fault)?;
    let tree = (&repo.id, commit.tree.to_string());
    let ours = v.list::<CheckResult>(&tree, None, usize::MAX)?.items;
    let theirs = v.list::<ReportedResult>(&tree, None, usize::MAX)?.items;
    let mut failing: Vec<String> = ours.into_iter().filter(|r| !r.passed).map(|r| r.check).collect();
    failing.extend(theirs.into_iter().filter(|r| !r.passed).map(|r| labelled(&r.check)));
    failing.dedup();
    Ok(Some(Doing {
        commit: head.target(),
        title: CommitView::new(head.target(), commit).title,
        changed_at: head.moved_at,
        failing,
        open_pulls: (v.service::<Proposed>()?.0)(v, repo)?,
    }))
}
/// How many pull requests into a repository are open. The app fills it in, because pull requests
/// know repositories and not the other way around.
#[derive(Clone, Copy)]
pub struct Proposed(pub fn(&View, &Repo) -> Result<usize, Fault>);
impl Default for Proposed {
    fn default() -> Self {
        Proposed(|_, _| Ok(0))
    }
}
pub fn show(v: &View, repo: Repo) -> Result<RepoView, Fault> {
    let place = v.get::<Place>(&repo.scope().0)?.ok_or_else(|| Fault::not_found("such repository"))?;
    let original = match crate::life::copied_from(v, &repo.id)? {
        Some(f) => v.get::<Repo>(&f.of)?.filter(Repo::is_here).map(|r| r.name),
        None => None,
    };
    Ok(RepoView {
        fix_of: crate::fix::original(v, &repo.id)?.map(|o| o.name),
        forked_from: original,
        moved_to: moved(v, &repo)?,
        visibility: v.seen(&place.scope)?.into(),
        access: v.level(&repo.scope())?.into(),
        empty: gate::is_empty(v, &repo)?,
        repo,
        doing: None,
    })
}

/// Letters, digits, dots, dashes and underscores: a name goes into addresses and folder names.
fn named(name: &str) -> Result<String, Fault> {
    let fits = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    let ends = name.starts_with(['.', '-']) || name.to_lowercase().ends_with(".git") || name.ends_with('.');
    if name.is_empty() || name.len() > 100 || ends || !name.chars().all(fits) {
        return Err(Fault::invalid(
            "A repository name has 1 to 100 letters, digits, dots, dashes or underscores. It cannot start with a dot or dash, or end with a dot or .git.",
        ));
    }
    Ok(name.to_owned())
}
/// Gives a repository a name that nothing else has or had. The answer says no more than that,
/// because the other may be private.
pub(crate) fn give_name(tx: &mut Tx, repo: &str, name: &str) -> Result<String, Fault> {
    let name = named(name)?;
    let key = name.to_lowercase();
    let taken = || Fault::conflict("This name is not available. Choose another.");
    // An identifier is looked up like a name, so a name must not pass for one.
    if tx.is_taken::<Repo>(&key)? {
        return Err(taken());
    }
    match tx.as_system("names are shared by everyone", |tx| tx.get::<RepoName>(&key))? {
        Some(n) if n.repo == repo => {}
        Some(_) => return Err(taken()),
        None => tx.put(&RepoName { name: key, repo: repo.into() })?,
    }
    Ok(name)
}

/// Lets go of a name that was kept for a repository that did not come.
pub(crate) fn forget_name(tx: &mut Tx, repo: &str) -> Result<(), Fault> {
    tx.by::<RepoName>("repo", &(repo,), None, usize::MAX)?.items.iter().try_for_each(|n| tx.remove(n))
}

/// Refuses guests, people outside, and tokens that may only read. Any other member can start a
/// repository of their own.
pub(crate) fn may_start(tx: &Tx) -> Result<Member, Fault> {
    let id = &tx.actor().member;
    tx.require(&Scope::member(id), Level::Write)?;
    match tx.get::<Member>(id)? {
        Some(m) if m.role != Role::Guest && tx.level(&Scope::org())? >= Level::Read => Ok(m),
        _ => {
            Err(Fault::refuse(RefusalCode::Forbidden, "Guests cannot create repositories. Ask a member to create it."))
        }
    }
}

pub(crate) fn described(text: &str) -> Result<String, Fault> {
    if text.chars().count() > 500 {
        return Err(Fault::invalid("A description has at most 500 characters."));
    }
    Ok(text.trim().to_owned())
}

/// A new, empty repository that whoever asks for it manages.
pub(crate) fn start(
    tx: &mut Tx,
    me: &Member,
    name: &str,
    description: &str,
    visibility: VisibilityName,
    default_branch: &str,
) -> Result<Repo, Fault> {
    let id = tx.new_id();
    start_as(tx, &id, me, name, description, visibility, default_branch)
}
/// The same, where it was decided before what identifies it.
pub(crate) fn start_as(
    tx: &mut Tx,
    id: &str,
    me: &Member,
    name: &str,
    description: &str,
    visibility: VisibilityName,
    default_branch: &str,
) -> Result<Repo, Fault> {
    if !is_ref_name(default_branch) {
        return Err(Fault::invalid(format!("{default_branch} cannot be the name of a branch.")));
    }
    let description = described(description)?;
    let id = id.to_owned();
    let scope = Scope::repo(&id);
    tx.may_be(&scope, visibility.into())?;
    let r = tx.as_system("a new repository is managed by whoever created it", |tx| {
        let name = give_name(tx, &id, name)?;
        tx.put_new_place(&Place { scope: scope.clone(), name: name.clone(), visibility: visibility.into() })?;
        // An agent can do no more than its sponsor, so the sponsor manages it as well.
        // Nobody outside is given access to anything. What they have at their own copy is decided apart.
        let to = [Some(Subject::Member(me.id.clone())), me.sponsor.clone()];
        for subject in to.into_iter().flatten().filter(|_| me.role != Role::Outsider) {
            tx.put(&Grant { scope: scope.clone(), subject, level: Level::Manage })?;
        }
        let r = Repo {
            id: id.clone(),
            name,
            description,
            default_branch: default_branch.into(),
            state: RepoState::Active,
            created_by: tx.actor().author(),
            created_at: tx.now(),
            delete_merged: false,
        };
        tx.put(&r)?;
        Ok(r)
    })?;
    tx.emit(&scope, &r.subject(), &Created { repo: id })?;
    Ok(r)
}

operation!(Create: CreateIn => RepoView, "code.create", "New repository", "Creates a repository, with you managing it. It is empty, or begins with the files, rules, workflows and labels of a `template`, which `code.template` lists. Push to it with Git, or add files here.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateIn {
    /// Such as `payments`. Used in its address.
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Who can read it without being invited. `organization` if left out.
    #[serde(default)]
    pub visibility: Option<VisibilityName>,
    /// `main` if left out, or what it is called in the template.
    #[serde(default)]
    pub default_branch: Option<String>,
    /// A repository to begin with. This one gets its files, rules, workflows and labels, and not its
    /// history.
    #[serde(default)]
    pub template: Option<String>,
    /// Leave out the rules of the template. Only a person can bring them along.
    #[serde(default)]
    pub without_rules: bool,
}
impl Command for Create {
    fn run(tx: &mut Tx, i: CreateIn) -> Result<RepoView, Fault> {
        let visibility = i.visibility.unwrap_or(VisibilityName::Organization);
        if visibility == VisibilityName::Sealed {
            return Err(Fault::invalid("A repository is public, visible to the organization, or private."));
        }
        let me = may_start(tx)?;
        let rules = !i.without_rules;
        let from = i.template.map(|t| template::may_use(tx, &t, visibility.into(), rules)).transpose()?;
        let branch = i.default_branch.as_deref().or(from.as_ref().map(|(r, _)| r.default_branch.as_str()));
        let r = start(tx, &me, &i.name, &i.description, visibility, branch.unwrap_or("main"))?;
        if let Some(from) = from {
            template::fill(tx, from, &r, rules)?;
        }
        show(tx, r)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Which {
    /// Its name or identifier.
    pub repo: String,
}
operation!(Get: Which => RepoView, "code.repository", "Repository", "One repository: its settings, who can see it, and what you can do in it.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<RepoView, Fault> {
        let r = find(v, &i.repo)?;
        show(v, r)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    #[serde(default)]
    pub after: Option<String>,
    /// Also say how each is doing: its last change, which checks fail, and how many pull requests
    /// are open.
    #[serde(default)]
    pub doing: bool,
}
operation!(List: ListIn => Page<RepoView>, "code.repositories", "Repositories", "The repositories you can read, by name, and if you ask for it how each is doing.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<RepoView>, Fault> {
        let mut out = Vec::new();
        let page = v.list::<RepoName>(&(), i.after.as_deref(), 100)?;
        for n in page.items {
            // A former name leads to the repository but is not listed.
            let r = v.get::<Repo>(&n.repo)?.filter(Repo::is_here);
            if let Some(r) = r.filter(|r| r.name.to_lowercase() == n.name) {
                let doing = if i.doing { doing(v, &r)? } else { None };
                out.push(RepoView { doing, ..show(v, r)? });
            }
        }
        Ok(Page { items: out, next: page.next })
    }
}
