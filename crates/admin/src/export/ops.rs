use super::OF_OWNERS;
use super::archive::Archive;
use super::make::{self, NOTICE};
use super::model::*;
use ::files::store::Files;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub(super) fn register(r: Registry) -> Registry {
    r.command::<Start>().query::<List>().query::<Get>().command::<Delete>()
}

pub(super) fn may_export_all(v: &View) -> Result<(), Fault> {
    if v.level(&Scope::org())? >= Level::Manage {
        return Ok(());
    }
    let why = "Only administrators can export the whole organization. You can export what is your own.";
    Err(Fault::refuse(RefusalCode::Forbidden, why))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StartExport {
    pub of: Of,
    /// With private channels, direct messages and private work of agents that you are not part of.
    /// Everyone in the organization is told first, and it begins a day later.
    #[serde(default)]
    pub private: bool,
    /// What it is for. Everyone reads it if private conversations are in it, which need a reason.
    #[serde(default)]
    pub reason: String,
}
operation!(Start: StartExport => Export, "exports.start", "Export", "Puts all data of the organization, or all that is your own, into one archive in open formats, to download. For the organization you have to be an administrator.", NEEDS_PERSON);
impl Command for Start {
    fn run(tx: &mut Tx, i: StartExport) -> Result<Export, Fault> {
        let by = tx.actor().author();
        match i.of {
            Of::Organization => may_export_all(tx)?,
            Of::Mine => tx.require(&Scope::member(&by.member), Level::Write)?,
        }
        let reason = i.reason.trim().to_owned();
        if i.private && i.of == Of::Mine {
            return Err(Fault::invalid("Private conversations you are in are part of your own export already."));
        }
        if i.private && reason.is_empty() {
            return Err(Fault::invalid("Say what it is for. Everyone in the organization is shown the reason."));
        }
        if reason.len() > 500 {
            return Err(Fault::invalid("A reason has at most 500 bytes."));
        }
        let mut e = Export {
            id: tx.new_id(),
            of: i.of,
            private: i.private,
            reason,
            by,
            asked_at: tx.now(),
            made_at: None,
            state: State::Making,
            position: 0,
            records: Default::default(),
            files: 0,
            size: 0,
            missing: 0,
            parts: 0,
        };
        let going = |v: &View| Ok::<_, Fault>(v.list::<Export>(&(), None, usize::MAX)?.items);
        if going(tx)?.iter().any(|x| x.by.member == e.by.member && x.of == e.of && x.state.is_under_way()) {
            return Err(Fault::conflict("An export like this is being made already. Wait for it, or stop it first."));
        }
        tx.as_system("whoever may export may have one made", |tx| {
            if !e.private {
                return make::start(tx, &mut e);
            }
            let begins_at = tx.now() + NOTICE;
            e.state = State::Announced { begins_at };
            tx.put(&e)?;
            tx.at(make::BEGIN, &e.place(), json!({ "export": e.id }), begins_at)?;
            tx.emit(&e.place(), &e.subject(), &Announced::from(&e))
        })?;
        Ok(e)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ExportsNothing")]
pub struct Nothing {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Exports {
    /// Newest first.
    pub exports: Vec<Export>,
    /// You can export the whole organization.
    pub can_export_all: bool,
}
operation!(List: Nothing => Exports, "exports.list", "Exports", "Exports of the organization, and your own. One that has private conversations is shown to everyone, with who asked for it and why.");
impl Query for List {
    fn run(v: &View, _: Nothing) -> Result<Exports, Fault> {
        let me = v.actor().member.clone();
        let mut exports = v.list::<Export>(&(), None, usize::MAX)?.items;
        let can_export_all = v.level(&Scope::org())? >= Level::Manage;
        exports.retain(|e| shown(e, &me, can_export_all));
        for e in announced(v)? {
            if !exports.iter().any(|x| x.id == e.id) {
                exports.push(e);
            }
        }
        for e in &mut exports {
            without_holds(v, e)?;
        }
        exports.sort_by(|a, b| b.asked_at.cmp(&a.asked_at).then_with(|| a.id.cmp(&b.id)));
        Ok(Exports { exports, can_export_all })
    }
}
fn shown(e: &Export, me: &str, admin: bool) -> bool {
    admin || e.private || e.by.member == me
}
/// Everyone sees an announced export, but only owners learn that there are legal holds.
fn without_holds(v: &View, e: &mut Export) -> Result<(), Fault> {
    if v.level(&Scope::owners())? < Level::Read {
        for name in OF_OWNERS {
            e.records.remove(name);
        }
    }
    Ok(())
}
/// Guests are told as well, though they cannot see the organization's other settings.
fn announced(v: &View) -> Result<Vec<Export>, Fault> {
    let me = v.actor().member.clone();
    if me.is_empty() || v.level(&Scope::member(&me))? < Level::Read {
        return Ok(Vec::new());
    }
    let all = v.as_system("announced to everyone", |v| v.list::<Export>(&(), None, usize::MAX))?.items;
    Ok(all.into_iter().filter(|e| e.private).collect())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichExport {
    pub export: String,
}
operation!(Get: WhichExport => Export, "exports.get", "Export", "How far an export is, and what is in it. Whoever asked for it downloads it from `GET /exports/{organization}/{export}` once it is ready.");
impl Query for Get {
    fn run(v: &View, i: WhichExport) -> Result<Export, Fault> {
        let mut e = find(v, &i.export)?;
        without_holds(v, &mut e)?;
        Ok(e)
    }
}
fn find(v: &View, id: &str) -> Result<Export, Fault> {
    let me = v.actor().member.clone();
    let admin = v.level(&Scope::org())? >= Level::Manage;
    if let Some(e) = v.get::<Export>(&id.to_owned())?.filter(|e| shown(e, &me, admin)) {
        return Ok(e);
    }
    announced(v)?.into_iter().find(|e| e.id == id).ok_or_else(|| Fault::not_found("such export"))
}

operation!(Delete: WhichExport => Export, "exports.delete", "Stop or delete export", "Stops an export that is being made, or deletes one that is ready. That it was asked for stays on record. For whoever asked for it, and administrators.", DESTRUCTIVE);
impl Command for Delete {
    fn run(tx: &mut Tx, i: WhichExport) -> Result<Export, Fault> {
        let mut e = find(tx, &i.export)?;
        let by = tx.actor().author();
        if e.by.member == by.member {
            tx.require(&Scope::member(&by.member), Level::Write)?;
        } else {
            tx.require(&Scope::org(), Level::Manage)?;
        }
        if !e.state.is_under_way() && !matches!(e.state, State::Ready { .. }) {
            return Err(Fault::conflict("There is nothing left of this export to delete."));
        }
        e.state = State::Stopped { by };
        tx.as_system("whoever asked, or an administrator, stops it", |tx| {
            make::drop_parts(tx, &mut e)?;
            tx.put(&e)?;
            tx.emit(&e.place(), &e.subject(), &Stopped::from(&e))
        })?;
        Ok(e)
    }
}

/// The archive, for whoever asked for it, as long as they may still have it.
pub fn download(v: &View, id: &str) -> Result<(Export, Archive), Fault> {
    let e = find(v, id)?;
    if e.by.member != v.actor().member {
        let why = "Only whoever asked for an export can download it. Ask for one of your own.";
        return Err(Fault::refuse(RefusalCode::Forbidden, why));
    }
    match e.of {
        Of::Organization => may_export_all(v)?,
        Of::Mine => v.require(&Scope::member(&e.by.member), Level::Read)?,
    }
    v.may_do(v.actor(), Get::NAME)?;
    if !matches!(e.state, State::Ready { .. }) {
        return Err(Fault::conflict(
            "This export cannot be downloaded: it is not ready, or not there any more. See among the exports how far it is, or ask for a new one.",
        ));
    }
    let parts = v.list::<Part>(&(id,), None, usize::MAX)?.items;
    let files = v.service::<Files>()?.clone();
    let archive = Archive::new(files, parts.into_iter().flat_map(|p| p.entries), e.made_at.unwrap_or(0));
    Ok((e, archive))
}
