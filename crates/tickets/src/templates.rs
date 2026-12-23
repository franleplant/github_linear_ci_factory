//! Groups of linked tickets that are created again and again, such as a release (TKT-18).

use crate::bulk::{self, Applied, Change, NewTicket};
use crate::model::*;
use crate::operation;
use crate::ops::{Fields, LinkIn, LinkKind};
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Something to fill in when the template is used. Texts have it as `{{name}}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Parameter {
    pub name: String,
    #[serde(default)]
    pub about: String,
    /// Used when nothing is given. Without one, it has to be given.
    #[serde(default)]
    pub default: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Template {
    pub id: String,
    pub team: String,
    pub name: String,
    pub about: String,
    pub parameters: Vec<Parameter>,
    pub changes: Vec<Change>,
    pub changed_by: String,
    pub changed_at: u64,
    pub origin: Origin,
}
impl Record for Template {
    const TABLE: &'static str = "ticket_template";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("team", (&self.team, self.name.to_lowercase()))]
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
crate::events! {
    TemplateSaved "template.saved" "A ticket template was saved." { template: String }
    TemplateUsed "template.used" "Tickets were created from a template." { template: String, tickets: Vec<String> }
    TemplateRemoved "template.removed" "A ticket template was removed." { template: String }
}
fn subject(id: &str) -> String {
    format!("template:{id}")
}

/// Every `{{name}}` in the texts of a value, handed to `f`, which says what to put there.
fn fill(v: &mut Value, f: &mut impl FnMut(&str) -> Option<String>) {
    match v {
        Value::String(s) => {
            let mut out = String::new();
            let mut rest = s.as_str();
            while let Some((before, after)) = rest.split_once("{{") {
                let Some((name, end)) = after.split_once("}}") else { break };
                out.push_str(before);
                match f(name.trim()) {
                    Some(text) => out.push_str(&text),
                    None => out.push_str(&format!("{{{{{name}}}}}")),
                }
                rest = end;
            }
            out.push_str(rest);
            *s = out;
        }
        Value::Array(a) => a.iter_mut().for_each(|x| fill(x, f)),
        Value::Object(o) => o.values_mut().for_each(|x| fill(x, f)),
        _ => {}
    }
}

operation!(Save: SaveIn => Template, "templates.save", "Save template", "Saves a group of linked tickets to create again later. Write {{name}} in a text for what differs each time, and list it as a parameter.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SaveIn {
    /// Changes this one. Leave it out for a new template.
    #[serde(default)]
    pub template: Option<String>,
    pub team: String,
    pub name: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub parameters: Vec<Parameter>,
    /// Only new tickets and links between them.
    pub changes: Vec<Change>,
}
impl Command for Save {
    fn run(tx: &mut Tx, i: SaveIn) -> Result<Template, Fault> {
        save(tx, i)
    }
}
fn save(tx: &mut Tx, i: SaveIn) -> Result<Template, Fault> {
    let place = Scope::team(&i.team);
    tx.require(&place, Level::Write)?;
    bulk::check(&i.changes)?;
    if i.name.trim().is_empty() || i.name.chars().count() > 200 {
        return Err(Fault::invalid("A template has a name of up to 200 characters."));
    }
    let own = |c: &Change| match c {
        Change::Create(_) => true,
        Change::Link(l) => l.ticket.starts_with('$') && l.other.starts_with('$'),
        _ => false,
    };
    if !i.changes.iter().all(own) {
        return Err(Fault::invalid(
            "A template can create tickets and link the ones it creates, and nothing else. Name them, and link them as $name.",
        ));
    }
    let mut unknown = Vec::new();
    let mut texts = serde_json::to_value(&i.changes)?;
    fill(&mut texts, &mut |name| {
        if !i.parameters.iter().any(|p| p.name == name) {
            unknown.push(name.to_owned());
        }
        None
    });
    if let Some(name) = unknown.first() {
        return Err(Fault::invalid(format!(
            "A text has {{{{{name}}}}}, which is not a parameter. Add it, or correct it."
        )));
    }
    let old = match &i.template {
        Some(id) => Some(load(tx, id)?),
        None => None,
    };
    let words = texts.to_string();
    let origin = tx.origin(&place, &[&i.name, &i.about, &words], old.as_ref().map(|o| &o.origin))?;
    let t = Template {
        id: old.map_or_else(|| tx.new_id()[..8].to_owned(), |o| o.id),
        team: i.team,
        name: i.name.trim().into(),
        about: i.about,
        parameters: i.parameters,
        changes: i.changes,
        changed_by: tx.actor().member.clone(),
        changed_at: tx.now(),
        origin,
    };
    tx.put(&t)?;
    tx.emit(&place, &subject(&t.id), &TemplateSaved { template: t.id.clone() })?;
    Ok(t)
}
fn load(v: &View, id: &str) -> Result<Template, Fault> {
    v.get::<Template>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such template"))
}

operation!(Keep: KeepIn => Template, "templates.save_ticket", "Save as template", "Saves a ticket, all its parts, and the links among them as a template. Edit it afterwards to say what differs each time.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeepIn {
    pub ticket: String,
    pub name: String,
    #[serde(default)]
    pub about: String,
}
impl Command for Keep {
    fn run(tx: &mut Tx, i: KeepIn) -> Result<Template, Fault> {
        let top = tx.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?;
        let mut all = vec![top.clone()];
        let mut at = 0;
        while at < all.len() {
            let parts = tx.by::<Ticket>("parent", &(&all[at].id,), None, 500)?.items;
            all.extend(parts.into_iter().filter(|t| t.temporary_until.is_none()));
            at += 1;
        }
        let names: BTreeMap<String, String> =
            all.iter().enumerate().map(|(n, t)| (t.id.clone(), format!("t{}", n + 1))).collect();
        let named = |id: &String| names.get(id).map(|n| format!("${n}"));
        let mut changes = Vec::new();
        for t in &all {
            let set = Fields {
                description: Some(t.description.clone()),
                kind: Some(t.kind.clone()),
                priority: Some(t.priority),
                labels: Some(t.labels.clone()),
                estimate: t.estimate,
                repositories: Some(t.repositories.clone()),
                needs: Some(t.needs.clone()),
                fields: Some(t.fields.clone()),
                criteria: Some(t.criteria.iter().map(|c| c.text.clone()).collect()),
                proof: Some(t.proof),
                ..Fields::default()
            };
            changes.push(Change::Create(Box::new(NewTicket {
                name: names.get(&t.id).cloned(),
                title: t.title.clone(),
                set,
                parent: if t.id == top.id { None } else { t.parent.as_ref().and_then(named) },
                ..NewTicket::default()
            })));
        }
        for t in &all {
            let link = |kind, other: &String| {
                let (ticket, other) = (named(&t.id)?, named(other)?);
                Some(Change::Link(LinkIn { ticket, kind, other, epoch: None }))
            };
            let blocks = tx.list::<Block>(&(&t.id,), None, 500)?.items;
            changes.extend(blocks.iter().filter_map(|b| link(LinkKind::BlockedBy, &b.blocker)));
            let others = tx.list::<Relation>(&(&t.id,), None, 500)?.items;
            let related = others.iter().filter(|r| r.kind == RelationKind::RelatedTo);
            changes.extend(related.filter_map(|r| link(LinkKind::RelatedTo, &r.other)));
        }
        let new = SaveIn { template: None, team: top.team, name: i.name, about: i.about, parameters: vec![], changes };
        save(tx, new)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichTemplate {
    pub template: String,
}
/// A template, and the version to quote when changing it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TemplateNow {
    #[serde(flatten)]
    pub template: Template,
    pub version: u64,
}
operation!(Get: WhichTemplate => TemplateNow, "templates.get", "Template", "A ticket template: what it asks for and what it creates.");
impl Query for Get {
    fn run(v: &View, i: WhichTemplate) -> Result<TemplateNow, Fault> {
        let template = load(v, &i.template)?;
        Ok(TemplateNow { version: v.version(&subject(&template.id))?, template })
    }
}

operation!(List: ListIn => Page<Template>, "templates.list", "Templates", "The ticket templates of a team, by name.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    pub team: String,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Template>, Fault> {
        v.require(&Scope::team(&i.team), Level::Read)?;
        v.by::<Template>("team", &(&i.team,), i.after.as_deref(), 100)
    }
}

operation!(Use: UseIn => Applied, "templates.use", "Create from template", "Creates every ticket and link of a template in one step.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UseIn {
    pub template: String,
    /// What to fill in, by the name of the parameter.
    #[serde(default)]
    pub values: BTreeMap<String, String>,
    /// Makes everything in it part of this ticket.
    #[serde(default)]
    pub parent: Option<String>,
}
impl Command for Use {
    fn run(tx: &mut Tx, i: UseIn) -> Result<Applied, Fault> {
        let t = load(tx, &i.template)?;
        if let Some(name) = i.values.keys().find(|k| !t.parameters.iter().any(|p| p.name == **k)) {
            return Err(Fault::invalid(format!("This template has no parameter called {name}."))
                .with(json!({ "parameters": t.parameters })));
        }
        let mut values = BTreeMap::new();
        for p in &t.parameters {
            let v = i.values.get(&p.name).cloned().or_else(|| p.default.clone());
            let v = v.ok_or_else(|| {
                Fault::invalid(format!("Say what {} is.", p.name)).with(json!({ "parameters": t.parameters }))
            })?;
            values.insert(p.name.clone(), v);
        }
        let mut changes = serde_json::to_value(&t.changes)?;
        fill(&mut changes, &mut |name| values.get(name).cloned());
        let mut changes: Vec<Change> = serde_json::from_value(changes)
            .map_err(|e| Fault::invalid(format!("Filled in like this, the template does not make sense: {e}.")))?;
        if i.parent.is_some() {
            for c in &mut changes {
                if let Change::Create(new) = c
                    && new.parent.is_none()
                {
                    new.parent.clone_from(&i.parent);
                }
            }
        }
        let done = bulk::apply(tx, Some(&t.team), changes)?;
        let tickets = done.tickets.iter().map(|t| t.id.clone()).collect();
        tx.emit(&t.scope(), &subject(&t.id), &TemplateUsed { template: t.id.clone(), tickets })?;
        Ok(done)
    }
}

pub struct Remove;
impl Operation for Remove {
    const NAME: &'static str = "templates.remove";
    const TITLE: &'static str = "Remove template";
    const ABOUT: &'static str = "Removes a template. Tickets created from it stay.";
    const DESTRUCTIVE: bool = true;
    type In = WhichTemplate;
    type Out = crate::ops::Changed;
}
impl Command for Remove {
    fn run(tx: &mut Tx, i: WhichTemplate) -> Result<crate::ops::Changed, Fault> {
        let t = load(tx, &i.template)?;
        tx.remove(&t)?;
        tx.emit(&t.scope(), &subject(&t.id), &TemplateRemoved { template: t.id.clone() })?;
        Ok(crate::ops::Changed {})
    }
}
