use super::find;
use crate::model::*;
use kernel::access::{Place, names::VisibilityName};
use kernel::op::RefusalCode;
use kernel::tx::Page;
use kernel::*;
use objects::names::is_ref_name;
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
}
pub fn show(v: &View, repo: Repo) -> Result<RepoView, Fault> {
    let place = v.get::<Place>(&repo.scope().0)?.ok_or_else(|| Fault::not_found("such repository"))?;
    Ok(RepoView {
        visibility: place.visibility.into(),
        access: v.level(&repo.scope())?.into(),
        empty: v.list::<Ref>(&(&repo.id,), None, 1)?.items.is_empty(),
        repo,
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

/// A new, empty repository that whoever asks for it manages.
pub(crate) fn start(
    tx: &mut Tx,
    name: &str,
    description: &str,
    visibility: VisibilityName,
    default_branch: &str,
) -> Result<Repo, Fault> {
    let me = may_start(tx)?;
    if !is_ref_name(default_branch) {
        return Err(Fault::invalid(format!("{default_branch} cannot be the name of a branch.")));
    }
    if description.chars().count() > 500 {
        return Err(Fault::invalid("A description has at most 500 characters."));
    }
    let id = tx.new_id();
    let scope = Scope::repo(&id);
    let r = tx.as_system("a new repository is managed by whoever created it", |tx| {
        let name = give_name(tx, &id, name)?;
        tx.put(&Place { scope: scope.clone(), name: name.clone(), visibility: visibility.into() })?;
        // An agent can do no more than its sponsor, so the sponsor manages it as well.
        for who in [Some(me.id.clone()), me.sponsor.clone()].into_iter().flatten() {
            tx.put(&Grant { scope: scope.clone(), subject: Subject::Member(who), level: Level::Manage })?;
        }
        let r = Repo {
            id: id.clone(),
            name,
            description: description.trim().into(),
            default_branch: default_branch.into(),
            state: RepoState::Active,
            created_by: me.id,
            created_at: tx.now(),
        };
        tx.put(&r)?;
        Ok(r)
    })?;
    tx.emit(&scope, &r.subject(), &Created { repo: id })?;
    Ok(r)
}

operation!(Create: CreateIn => RepoView, "code.create", "New repository", "Creates an empty repository, with you managing it. Push to it with Git, or add files here.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateIn {
    /// Such as `payments`. Used in its address.
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Who can read it without being invited. `organization` if left out.
    #[serde(default)]
    pub visibility: Option<VisibilityName>,
    /// `main` if left out.
    #[serde(default)]
    pub default_branch: Option<String>,
}
impl Command for Create {
    fn run(tx: &mut Tx, i: CreateIn) -> Result<RepoView, Fault> {
        let visibility = i.visibility.unwrap_or(VisibilityName::Organization);
        if visibility == VisibilityName::Sealed {
            return Err(Fault::invalid("A repository is public, visible to the organization, or private."));
        }
        let branch = i.default_branch.as_deref().unwrap_or("main");
        let r = start(tx, &i.name, &i.description, visibility, branch)?;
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
}
operation!(List: ListIn => Page<RepoView>, "code.repositories", "Repositories", "The repositories you can read, by name.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<RepoView>, Fault> {
        let mut out = Vec::new();
        let page = v.list::<RepoName>(&(), i.after.as_deref(), 100)?;
        for n in page.items {
            // A former name leads to the repository but is not listed.
            let r = v.get::<Repo>(&n.repo)?.filter(|r| r.state != RepoState::Deleted);
            if let Some(r) = r.filter(|r| r.name.to_lowercase() == n.name) {
                out.push(show(v, r)?);
            }
        }
        Ok(Page { items: out, next: page.next })
    }
}
