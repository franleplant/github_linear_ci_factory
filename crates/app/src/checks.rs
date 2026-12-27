//! Connects code with workflows: the workflows that a repository keeps, whether its code can be
//! relied on, and the results of checks about it.

use ::pulls::Pull;
use ::pulls::model::{Tried, Version};
use ::pulls::unattended::Risk;
use code::model::{BranchDeleted, BranchMoved, Changed, HEADS, Ref, Repo, RepoState};
use code::packs::Reader;
use kernel::access::Copy;
use kernel::{Event, EventType, Fault, Scope, Tx, View};
use objects::object::Mode;
use objects::{Oid, Source, walk};
use tickets::model::Ticket;
use workflows::expr::fits;
use workflows::in_code::{self, Brought, Code, CodeFile, FOLDER, Touched};
use workflows::model::{Check, CheckEnded, CheckReceived, CheckState, Contents, FailedCase};

/// The most files, and bytes in one, that are looked at.
const FILES: usize = 200;
const LARGEST: usize = 256 << 10;
/// Beyond this many files, results are not used again.
const ENTRIES: usize = 200_000;

/// Before workflows look at the same event, so that what a push brings is in force for that push.
pub fn on_branch(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let deleted = e.kind == BranchDeleted::KIND;
    if !deleted && e.kind != BranchMoved::KIND {
        return Ok(());
    }
    let (Some(repo), Some(branch)) = (e.data["repo"].as_str(), e.data["branch"].as_str()) else { return Ok(()) };
    let why = "the repository's own workflows follow its branches";
    let Some((repo, files)) = tx.as_system(why, |tx| {
        let Some(repo) = tx.get::<Repo>(&repo.to_owned())? else { return Ok(None) };
        if is_outside(tx, &repo)? {
            return Ok(None);
        }
        if deleted {
            workflows::doors::branch_gone(tx, &repo.id, branch)?;
            workflows::trouble::branch_gone(tx, &repo.id, branch)?;
        }
        let at = |k: &str| e.data[k].as_str().and_then(|t| t.parse::<Oid>().ok());
        // What was accepted only counts where it takes effect.
        let from = at("from").filter(|_| branch == repo.default_branch);
        let files = at("to").map(|to| read(tx, &repo, from, to)).transpose()?.unwrap_or_default();
        Ok(Some((repo, files)))
    })?
    else {
        return Ok(());
    };
    if branch != repo.default_branch {
        in_code::on_branch(tx, &repo.id, branch, &files)
    } else if deleted {
        Ok(())
    } else {
        in_code::settle(tx, &repo.id, &files)
    }
}
/// Another branch may be the default one now, and what it has is then in force.
pub fn on_repository(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let Some(id) = e.data["repo"].as_str().filter(|_| e.kind == Changed::KIND) else { return Ok(()) };
    let id = id.to_owned();
    let found = tx.as_system("the repository's own workflows follow its default branch", |tx| {
        let Some(repo) = tx.get::<Repo>(&id)?.filter(|r| r.state == RepoState::Active) else { return Ok(None) };
        let head = code::gate::current(tx, &repo, &format!("{HEADS}{}", repo.default_branch))?;
        match head {
            Some(head) if !is_outside(tx, &repo)? => read(tx, &repo, None, head.target()).map(Some),
            _ => Ok(None),
        }
    })?;
    found.map_or(Ok(()), |files| in_code::settle(tx, &id, &files))
}
/// Whether it is the copy of someone who is no member. Nothing runs for them on the organization's
/// machines.
fn is_outside(v: &View, repo: &Repo) -> Result<bool, Fault> {
    Ok(v.get::<Copy>(&repo.scope().0)?.is_some())
}
/// The last contents of each pull request that lands with this move of the default branch. What lands can
/// differ from what its authors wrote.
fn landing(v: &View, repo: &Repo, code: &Reader, from: Oid, to: Oid) -> Result<Vec<Oid>, Fault> {
    let mut all = Vec::new();
    for c in Trust.between(v, &repo.id, Some(&from.to_string()), &to.to_string())? {
        for p in v.by::<Pull>("landed", &(&repo.id, &c), None, usize::MAX)?.items {
            all.push(code.commit(p.head).map_err(code::packs::fault)?.tree);
        }
    }
    Ok(all)
}
/// The workflows on the default branch.
pub(crate) fn on_default(v: &View, repo: &Repo) -> Result<Vec<CodeFile>, Fault> {
    match code::gate::current(v, repo, &format!("{HEADS}{}", repo.default_branch))? {
        Some(r) => read(v, repo, None, r.target()),
        None => Ok(Vec::new()),
    }
}
/// The workflows at a commit, and who accepted what changed in them since `from`.
fn read(v: &View, repo: &Repo, from: Option<Oid>, commit: Oid) -> Result<Vec<CodeFile>, Fault> {
    let code = repo.reader(v)?;
    let damaged = |e| code::packs::fault(e);
    let tree = code.commit(commit).map_err(damaged)?.tree;
    let before = from.map(|c| Ok::<_, Fault>(code.commit(c).map_err(damaged)?.tree)).transpose()?;
    let Some(folder) = walk::at_path(&code, tree, FOLDER).map_err(damaged)? else { return Ok(Vec::new()) };
    if folder.mode != Mode::Folder {
        return Ok(Vec::new());
    }
    let landing = from.map(|from| landing(v, repo, &code, from, commit)).transpose()?.unwrap_or_default();
    let text = |id: Oid| -> Result<String, Fault> {
        let bytes = code.blob(id).map_err(damaged)?;
        // Cut short it cannot be read, which its page then says.
        Ok(String::from_utf8_lossy(&bytes[..bytes.len().min(LARGEST)]).into_owned())
    };
    let original = code::fix::original(v, &repo.id)?;
    let mut files = Vec::new();
    for e in code.tree(folder.id).map_err(damaged)?.into_iter().take(FILES) {
        let Ok(name) = String::from_utf8(e.name) else { continue };
        if !name.ends_with(".toml") || !matches!(e.mode, Mode::File | Mode::Executable) {
            continue;
        }
        let path = format!("{FOLDER}/{name}");
        let old = before.map(|t| walk::at_path(&code, t, &path).map_err(damaged)).transpose()?.flatten();
        let old = old.map(|o| o.id);
        let (mut accepted_by, mut written) = (Vec::new(), Vec::new());
        if old != Some(e.id) {
            accepted_by.extend(code::accept::accepted(v, repo, &path, old, Some(e.id))?.map(|a| a.by.member));
            for tree in &landing {
                let theirs = walk::at_path(&code, *tree, &path).map_err(damaged)?.map(|f| f.id);
                if let Some(id) = theirs.filter(|id| *id != e.id && Some(*id) != old) {
                    written.push(text(id)?);
                }
            }
        }
        let text = text(e.id)?;
        if let Some(of) = &original {
            accepted_by.extend(in_code::vouched(v, &of.id, &path, &text)?);
        }
        files.push(CodeFile { path, text, accepted_by, written });
    }
    Ok(files)
}

/// A check has a result: tell the rules for branches, which go by exact contents (G1).
pub fn on_check(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != CheckEnded::KIND {
        return Ok(());
    }
    let text = |name: &str| e.data[name].as_str().unwrap_or_default().to_owned();
    let (repo, commit, name) = (text("repo"), text("commit"), text("name"));
    tx.as_system("the run reports, and not a member", |tx| {
        let Some(c) = tx.get::<Check>(&(repo.clone(), commit.clone(), name.clone()))? else { return Ok(()) };
        let (Some(r), Ok(id)) = (tx.get::<Repo>(&repo)?, commit.parse::<Oid>()) else { return Ok(()) };
        // Another attempt may still follow, or the result may be of a run that was overtaken.
        let passed = match c.state {
            CheckState::Passed => true,
            CheckState::Failed => false,
            _ => return Ok(()),
        };
        // Whoever started it by hand can name any commit.
        let code = r.reader(tx)?;
        if code.kind(id)? != Some(objects::object::Kind::Commit) {
            return Ok(());
        }
        let tree = code.commit(id).map_err(code::packs::fault)?.tree;
        // The queue counts tries, and says itself what passed on a version it made. And what passed
        // on exactly these contents stays that way (MQ-5).
        let known = tx.get::<code::checks::CheckResult>(&(r.id.clone(), tree.to_string(), name.clone()))?;
        let known = known.is_some_and(|r| r.passed);
        if queue::line::is_ours(tx, &repo, &commit)? || (known && !passed) {
            return Ok(());
        }
        code::checks::report(tx, &r, tree, &name, passed, c.run.as_deref().unwrap_or_default())
    })
}

/// Whether a rule for branches asks for a check of this name, in this repository or in any.
pub fn is_required(v: &View, repo: Option<&str>, name: &str) -> Result<bool, Fault> {
    let rules = match repo {
        Some(r) => v.list::<code::model::Rule>(&(r,), None, usize::MAX)?,
        None => v.list::<code::model::Rule>(&(), None, usize::MAX)?,
    };
    Ok(rules.items.iter().any(|r| !r.removed && !r.rule.report_only && r.rule.checks.iter().any(|c| c == name)))
}

/// Another service has said how its check went (CI-19).
pub fn on_reported(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let (Some(passed), true) = (e.data["passed"].as_bool(), e.kind == CheckReceived::KIND) else { return Ok(()) };
    let text = |name: &str| e.data[name].as_str().unwrap_or_default().to_owned();
    let (Some(r), Ok(id)) = (tx.get::<Repo>(&text("repo"))?, text("commit").parse::<Oid>()) else { return Ok(()) };
    let tree = r.reader(tx)?.commit(id).map_err(code::packs::fault)?.tree;
    code::checks::reported(tx, &r, tree, &text("name"), passed)
}

/// How workflows know whether code can be relied on.
pub struct Trust;
impl Code for Trust {
    fn brought(&self, v: &View, repo: &str, commits: &[String]) -> Result<Vec<Brought>, Fault> {
        let mut all = Vec::new();
        for c in commits {
            for p in v.by::<Pull>("landed", &(repo, c), None, usize::MAX)?.items {
                let (mut tickets, mut wanted) = (Vec::new(), 0);
                for id in &p.closes {
                    if let Some(t) = v.get::<Ticket>(id)? {
                        tickets.push(t.subject());
                        wanted += u64::from(t.wanted);
                    }
                }
                let weight = v.get::<Version>(&(p.id, p.versions))?.and_then(|x| x.weight);
                let because = weight.as_ref().map(|w| w.because.clone()).unwrap_or_default();
                all.push(Brought {
                    pull: p.subject(),
                    tickets,
                    is_risky: weight.is_some_and(|w| w.risk == Risk::High),
                    because: because.into_iter().map(|b| Touched { path: b.path, reason: b.reason }).collect(),
                    wanted,
                    title: p.title,
                    by: Some(p.author),
                });
            }
        }
        // What needs a look first comes first.
        all.sort_by_key(|b| !b.is_risky);
        Ok(all)
    }
    fn is_held(&self, v: &View, repo: &str, commits: &[String]) -> Result<bool, Fault> {
        let mut pulls = Vec::new();
        for c in commits {
            pulls.extend(v.by::<Pull>("landed", &(repo, c), None, usize::MAX)?.items);
        }
        // What was taken back again is not in it any more.
        let gone: Vec<u64> = pulls.iter().filter_map(|p| p.reverts).collect();
        for p in pulls.iter().filter(|p| !gone.contains(&p.id)) {
            if !crate::pulls::flagged(v, p)?.is_empty() {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn files(&self, v: &View, repo: &str, commit: &str) -> Result<Vec<String>, Fault> {
        let (Some(r), Ok(id)) = (v.get::<Repo>(&repo.to_owned())?, commit.parse::<Oid>()) else {
            return Ok(Vec::new());
        };
        let code = r.reader(v)?;
        if code.kind(id)? != Some(objects::object::Kind::Commit) {
            return Err(Fault::not_found("such commit"));
        }
        let mut open =
            std::collections::VecDeque::from([(String::new(), code.commit(id).map_err(code::packs::fault)?.tree)]);
        let mut found = Vec::new();
        while let Some((folder, tree)) = open.pop_front() {
            for e in code.tree(tree).map_err(code::packs::fault)? {
                let path = format!("{folder}{}", String::from_utf8_lossy(&e.name));
                match e.mode {
                    Mode::Folder => open.push_back((format!("{path}/"), e.id)),
                    Mode::File | Mode::Executable => found.push(path),
                    _ => {}
                }
            }
            if found.len() > ENTRIES / 4 {
                break;
            }
        }
        Ok(found)
    }
    fn text(&self, v: &View, repo: &str, commit: &str, path: &str) -> Result<Option<String>, Fault> {
        let (Some(r), Ok(id)) = (v.get::<Repo>(&repo.to_owned())?, commit.parse::<Oid>()) else { return Ok(None) };
        let code = r.reader(v)?;
        let damaged = |e| code::packs::fault(e);
        let tree = code.commit(id).map_err(damaged)?.tree;
        let Some(e) = walk::at_path(&code, tree, path).map_err(damaged)? else { return Ok(None) };
        if !matches!(e.mode, Mode::File | Mode::Executable) {
            return Ok(None);
        }
        let bytes = code.blob(e.id).map_err(damaged)?;
        Ok((bytes.len() <= LARGEST).then(|| String::from_utf8_lossy(&bytes).into_owned()))
    }
    fn agreed(&self, v: &View, repo: &str, commit: &str) -> Result<Vec<CodeFile>, Fault> {
        v.as_system("what the queue tests follows the changes that were accepted", |v| {
            let all = v.by::<queue::model::Test>("commit", &(repo, commit), None, usize::MAX)?.items;
            let Some(t) = all.into_iter().rfind(|t| !t.redefined.is_empty()) else { return Ok(Vec::new()) };
            let Some(r) = v.get::<Repo>(&t.repo)? else { return Ok(Vec::new()) };
            if is_outside(v, &r)? {
                return Ok(Vec::new());
            }
            let tip = ::pulls::change::tip(v, &r, &t.branch)?;
            let mut files = read(v, &r, tip, t.commit)?;
            files.retain(|f| t.redefined.contains(&f.path));
            Ok(files)
        })
    }
    fn cases(&self, v: &View, workflow: &str, contents: &Contents) -> Result<Vec<FailedCase>, Fault> {
        crate::queue::cases(v, workflow, contents)
    }
    fn fingerprint(&self, v: &View, repo: &str, commit: &str, patterns: &[String]) -> Result<Option<String>, Fault> {
        v.as_system("only whether files changed is learned from it", |v| {
            let (Some(r), Ok(id)) = (v.get::<Repo>(&repo.to_owned())?, commit.parse::<Oid>()) else { return Ok(None) };
            let code = r.reader(v)?;
            if code.kind(id)? != Some(objects::object::Kind::Commit) {
                return Ok(None);
            }
            let mut open = vec![(String::new(), code.commit(id).map_err(code::packs::fault)?.tree)];
            let (mut seen, mut found) = (0, Vec::new());
            while let Some((folder, tree)) = open.pop() {
                for e in code.tree(tree).map_err(code::packs::fault)? {
                    seen += 1;
                    if seen > ENTRIES {
                        return Ok(None);
                    }
                    let path = format!("{folder}{}", String::from_utf8_lossy(&e.name));
                    if e.mode == Mode::Folder {
                        open.push((format!("{path}/"), e.id));
                    } else if patterns.iter().any(|p| fits(p, &path)) {
                        found.push(format!("{path}\0{:?}\0{}", e.mode, e.id));
                    }
                }
            }
            found.sort();
            Ok(Some(kernel::log::sha256_hex(found.join("\n").as_bytes())))
        })
    }
    fn is_on(&self, v: &View, repo: &str, commit: &str, branches: &[String]) -> Result<bool, Fault> {
        v.as_system("only whether a version is on a branch is learned from it", |v| {
            let (Some(r), Ok(id)) = (v.get::<Repo>(&repo.to_owned())?, commit.parse::<Oid>()) else { return Ok(false) };
            let code = r.reader(v)?;
            if code.kind(id)? != Some(objects::object::Kind::Commit) {
                return Ok(false);
            }
            for f in v.list::<Ref>(&(repo,), None, usize::MAX)?.items {
                let Some(name) = f.name().strip_prefix(HEADS) else { continue };
                if branches.iter().any(|b| workflows::expr::matches(b, name))
                    && walk::is_ancestor(&code, id, f.target()).map_err(code::packs::fault)?
                {
                    return Ok(true);
                }
            }
            Ok(false)
        })
    }
    fn newest(&self, v: &View, repo: &str) -> Result<Option<String>, Fault> {
        let Some(r) = v.get::<Repo>(&repo.to_owned())? else { return Ok(None) };
        let head = v.get::<Ref>(&(r.id.clone(), format!("{HEADS}{}", r.default_branch)))?;
        Ok(head.map(|h| h.target().to_string()))
    }
    fn tip(&self, v: &View, repo: &str, branch: &str) -> Result<Option<String>, Fault> {
        let head = v.get::<Ref>(&(repo.to_owned(), format!("{HEADS}{branch}")))?;
        Ok(head.map(|h| h.target().to_string()))
    }
    fn branch(&self, v: &View, repo: &str, name: Option<&str>) -> Result<(String, Option<String>), Fault> {
        let r = v.get::<Repo>(&repo.to_owned())?.ok_or_else(|| Fault::not_found("such repository"))?;
        let name = name.map_or(r.default_branch, str::to_owned);
        let at = v.get::<Ref>(&(r.id, format!("{HEADS}{name}")))?;
        Ok((name, at.and_then(|b| b.id().map(str::to_owned))))
    }
    fn between(&self, v: &View, repo: &str, old: Option<&str>, commit: &str) -> Result<Vec<String>, Fault> {
        let (Some(r), Ok(id)) = (v.get::<Repo>(&repo.to_owned())?, commit.parse::<Oid>()) else {
            return Ok(Vec::new());
        };
        let code = r.reader(v)?;
        let old: Vec<Oid> = old.and_then(|o| o.parse().ok()).into_iter().collect();
        for c in old.iter().chain([&id]) {
            if code.kind(*c)? != Some(objects::object::Kind::Commit) {
                return Ok(Vec::new());
            }
        }
        // Without an earlier version, all of history would be new.
        let most = if old.is_empty() { 1 } else { 300 };
        let all = walk::log(&code, &[id], &old, 0, most).map_err(code::packs::fault)?;
        Ok(all.into_iter().map(|(id, _)| id.to_string()).collect())
    }
    fn changed(&self, v: &View, repo: &str, base: Option<&str>, commit: &str) -> Result<Vec<String>, Fault> {
        let (Some(r), Ok(id)) = (v.get::<Repo>(&repo.to_owned())?, commit.parse::<Oid>()) else {
            return Ok(Vec::new());
        };
        let code = r.reader(v)?;
        let damaged = |e| code::packs::fault(e);
        let base = base.and_then(|b| b.parse::<Oid>().ok());
        for c in [Some(id), base].into_iter().flatten() {
            if code.kind(c)? != Some(objects::object::Kind::Commit) {
                return Ok(Vec::new());
            }
        }
        let new = code.commit(id).map_err(damaged)?;
        let old = match base.or_else(|| new.parents.first().copied()) {
            Some(old) => Some(code.commit(old).map_err(damaged)?.tree),
            None => None,
        };
        let all = objects::diff::trees(&code, old, Some(new.tree)).map_err(damaged)?;
        Ok(all.into_iter().map(|c| c.path).collect())
    }
    fn is_at_rest(&self, v: &View, place: &Scope) -> Result<bool, Fault> {
        let Some(id) = place.0.strip_prefix("repo:") else { return Ok(false) };
        v.as_system("only whether something starts is learned from it", |v| {
            Ok(v.get::<Repo>(&id.to_owned())?.is_some_and(|r| r.state != RepoState::Active))
        })
    }
    fn is_kept_out(&self, v: &View, place: &Scope, event: &serde_json::Value, checks: bool) -> Result<bool, Fault> {
        if self.private_copy_of(v, place)?.is_some() && !checks {
            return Ok(true);
        }
        code::fix::is_echo(v, place, event["kind"].as_str().unwrap_or_default(), &event["data"])
    }
    fn private_copy_of(&self, v: &View, place: &Scope) -> Result<Option<Scope>, Fault> {
        let Some(repo) = place.0.strip_prefix("repo:") else { return Ok(None) };
        Ok(code::fix::original(v, repo)?.map(|o| o.scope()))
    }
    fn private_copies(&self, v: &View, place: &Scope) -> Result<Vec<Scope>, Fault> {
        let Some(repo) = place.0.strip_prefix("repo:") else { return Ok(Vec::new()) };
        Ok(code::fix::copies(v, repo)?.iter().map(|c| Scope::repo(c)).collect())
    }
    fn was_accepted(&self, v: &View, event: &serde_json::Value) -> Result<bool, Fault> {
        // It says which pull request and which commits, and nothing that anyone wrote.
        if event["kind"] != Tried::KIND {
            return Ok(false);
        }
        v.as_system("whether a run may be given secrets depends on it", |v| {
            let Some(id) = event["data"]["pull"].as_u64() else { return Ok(false) };
            let Some(p) = v.get::<Pull>(&id)? else { return Ok(false) };
            Ok(event["data"]["head"] == p.head.to_string() && v.is_trusted(&Scope::repo(&p.repo), &p.content)?)
        })
    }
    fn is_trusted(&self, v: &View, repo: &str, commit: &str) -> Result<bool, Fault> {
        v.as_system("whether a run may be given secrets depends on it", |v| {
            let (Some(r), Ok(id)) = (v.get::<Repo>(&repo.to_owned())?, commit.parse::<Oid>()) else { return Ok(false) };
            let scope = Scope::repo(repo);
            let refs = v.list::<Ref>(&(repo,), None, usize::MAX)?.items;
            let mut good = Vec::new();
            for f in refs {
                // What a pull request would leave on its target branch is as good as its commits,
                // whoever or whatever put them together.
                let pull = f.name().strip_prefix("refs/pull/");
                let pull = pull.and_then(|n| n.strip_suffix("/merge").or_else(|| n.strip_suffix("/without")));
                let pull = pull.filter(|_| f.target() == id).and_then(|n| n.parse::<u64>().ok());
                let pull = pull.map(|n| v.get::<Pull>(&n)).transpose()?.flatten();
                let origin = pull.as_ref().map_or(f.origin(), |p| &p.content);
                if v.is_trusted(&scope, origin)? {
                    if f.target() == id {
                        return Ok(true);
                    }
                    if f.name().strip_prefix(HEADS) == Some(r.default_branch.as_str()) {
                        good.push(f.target());
                    }
                }
            }
            // An older version of the default branch can be relied on as much as when it was new.
            let code = r.reader(v)?;
            if code.kind(id)? != Some(objects::object::Kind::Commit) {
                return Ok(false);
            }
            good.into_iter().try_fold(false, |found, tip| {
                Ok(found || walk::is_ancestor(&code, id, tip).map_err(code::packs::fault)?)
            })
        })
    }
}
