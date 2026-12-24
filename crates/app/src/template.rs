//! What a new repository gets of its template besides the files (CODE-21). Each area sets its own part,
//! as whoever creates the repository, so nobody gets more this way than by doing it one by one.

use code::Repo;
use code::ops::template::{Along, Beside, TemplateRule, TemplateWorkflow};
use kernel::*;
use tickets::labels;
use workflows::model::{Status, Workflow};
use workflows::{definition, engine, in_code};

pub fn along() -> Along {
    Along { look, bring }
}

/// Those that people wrote on screen. The others are files, or belong to an agent.
fn kept(v: &View, repo: &Repo) -> Result<Vec<(Workflow, String)>, Fault> {
    let mut out = Vec::new();
    for w in v.by::<Workflow>("place", &(&repo.scope().0,), None, usize::MAX)?.items {
        if w.path.is_none() && w.of_agent.is_none() && w.status != Status::Removed && w.latest > 0 {
            let text = engine::version(v, &w.id, w.latest)?.text;
            out.push((w, text));
        }
    }
    Ok(out)
}

fn look(v: &View, repo: &Repo) -> Result<Beside, Fault> {
    let rules = rulebook::to_copy(v, &repo.scope(), &repo.id)?.into_iter();
    let mut workflows = Vec::new();
    for f in crate::checks::on_default(v, repo)? {
        let (name, waits_for) = match definition::read(&f.text) {
            Ok(d) => (d.name.clone(), in_code::widens(None, &d, &repo.scope())),
            Err(p) => (f.path.clone(), vec![format!("It has a mistake: {}", p.message)]),
        };
        workflows.push(TemplateWorkflow { name, path: Some(f.path), waits_for });
    }
    for (w, _) in kept(v, repo)? {
        let waits_for = vec!["It is kept outside of the code, so someone has to turn it on.".into()];
        workflows.push(TemplateWorkflow { name: w.name, path: None, waits_for });
    }
    Ok(Beside {
        rules: rules.map(|r| TemplateRule { title: r.reads.title, says: r.reads.says }).collect(),
        workflows,
        labels: labels::of(v, &repo.id)?.into_iter().map(|l| l.name).collect(),
    })
}

fn bring(tx: &mut Tx, from: &Repo, to: &Repo, rules: bool) -> Result<(), Fault> {
    let offered = labels::of(tx, &from.id)?;
    if !offered.is_empty() {
        labels::Set::run(tx, labels::SetIn { repo: to.id.clone(), labels: offered })?;
    }
    for (_, text) in kept(tx, from)? {
        // What it does in its own repository it does in the new one.
        let text = text.replace(&from.scope().0, &to.scope().0);
        let new = workflows::ops::SaveIn { workflow: None, place: Some(to.scope()), text, on: false };
        workflows::ops::Save::run(tx, new)?;
    }
    if rules {
        for r in rulebook::to_copy(tx, &from.scope(), &to.id)? {
            r.set(tx)?;
        }
    }
    Ok(())
}
