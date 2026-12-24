use crate::model::*;
use crate::policy::shares;
use kernel::log::sha256_hex;
use kernel::op::RefusalCode;
use kernel::*;
use rules::spot as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

event!(Picked "spot_check.picked" "Work that no person had looked at was picked for one to look at.");
event!(LookedAt "spot_check.looked" "A person said whether they would have accepted work that nobody had looked at.");

/// The most that is counted. More than that is said in the answer.
const MOST: usize = 2_000;
/// With fewer looked at than this, nothing is said about how good the rest is.
const ENOUGH: usize = 20;

pub(crate) fn wants(v: &View, e: &Event) -> Result<bool, Fault> {
    (v.service::<Sources>()?.wants)(v, e)
}
pub(crate) fn hear(tx: &mut Tx, h: &kernel::tx::Happened) -> Result<(), Fault> {
    let (ended, sign) = {
        let s = tx.service::<Sources>()?;
        (s.ended, s.sign)
    };
    let Some(w) = ended(tx, &h.event)? else { return Ok(()) };
    let share = rule::Shares::from(shares(tx, &w.place)?).of(w.risk.into());
    if share == 0 || tx.get::<Check>(&(w.subject.clone(), w.version.clone()))?.is_some() {
        return Ok(());
    }
    let text = format!("spot check of {}@{} in {}", w.subject, w.version, tx.realm());
    let (key, signature) = sign(tx, text.as_bytes())?;
    let hash = sha256_hex(&signature);
    let byte = |i: usize| u8::from_str_radix(&hash[2 * i..2 * i + 2], 16).unwrap_or_default();
    let draw = rule::draw([byte(0), byte(1), byte(2), byte(3)]);
    let mut c = Check {
        subject: w.subject,
        version: w.version,
        place: w.place,
        risk: w.risk,
        agents: w.agents,
        at: h.at,
        share,
        draw,
        picked: rule::is_picked(draw, share),
        key,
        signature: signature.iter().map(|b| format!("{b:02x}")).collect(),
        text,
        asked: None,
        seen: None,
    };
    if c.picked {
        // One is asked, so that nobody waits for another to do it. Anyone who may can look.
        let mut could = lookers(tx, &c)?;
        could.retain(|(_, l)| l.is_apart());
        if could.is_empty() {
            could = lookers(tx, &c)?;
        }
        let writes: Vec<String> = who(tx, &could, &c.place, Level::Write)?;
        let all = if writes.is_empty() { who(tx, &could, &c.place, Level::Read)? } else { writes };
        if !all.is_empty() {
            let n = usize::from(byte(4)) << 8 | usize::from(byte(5));
            c.asked = Some(all[n % all.len()].clone());
        }
    }
    tx.put(&c)?;
    if c.picked {
        tx.emit(&c.place, &c.subject, &Picked { subject: c.subject.clone() })?;
    }
    Ok(())
}
fn who(v: &View, all: &[(String, rule::Looker)], place: &Scope, level: Level) -> Result<Vec<String>, Fault> {
    let mut found = Vec::new();
    for (id, _) in all {
        if v.level_for(&Actor::member(id, "web"), place)? >= level {
            found.push(id.clone());
        }
    }
    Ok(found)
}
/// Everyone who can read it and is a person, with whether they took part. Call it as the system.
fn lookers(v: &View, c: &Check) -> Result<Vec<(String, rule::Looker)>, Fault> {
    let mut part = (v.service::<Sources>()?.part)(v, &c.subject)?;
    for a in &c.agents {
        match v.get::<Member>(a)?.and_then(|m| m.sponsor) {
            Some(Subject::Member(s)) => drop(part.insert(s)),
            Some(Subject::Team(t)) => {
                part.extend(v.list::<access::TeamMember>(&(t,), None, usize::MAX)?.items.into_iter().map(|m| m.member));
            }
            None => {}
        }
    }
    let mut all = Vec::new();
    for m in v.list::<Member>(&(), None, usize::MAX)?.items {
        if m.is_active_person() && v.level_for(&Actor::member(&m.id, "web"), &c.place)? >= Level::Read {
            let took_part = part.contains(&m.id);
            all.push((m.id, rule::Looker { person: true, reads: true, took_part }));
        }
    }
    Ok(all)
}
/// Whether the actor may look, and whether they took part.
fn may(v: &View, c: &Check) -> Result<Option<bool>, Fault> {
    let me = v.actor().member.clone();
    if v.actor().run.is_some() || c.seen.is_some() || !c.picked {
        return Ok(None);
    }
    let all = v.as_system("whether someone else could look, and never who", |v| lookers(v, c))?;
    let apart = all.iter().any(|(_, l)| l.is_apart());
    let mine = all.into_iter().find(|(id, _)| *id == me).map(|(_, l)| l);
    Ok(mine.filter(|l| rule::may_look(*l, apart)).map(|l| l.took_part))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SpotChecksWhich {
    /// Picked, and nobody has looked yet.
    #[default]
    Open,
    Done,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SpotChecksIn {
    #[serde(default)]
    pub which: SpotChecksWhich,
    /// Only work of this agent.
    #[serde(default)]
    pub agent: Option<String>,
    /// Only this piece of work, such as `pull:12`, whether someone has looked or not.
    #[serde(default)]
    pub subject: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SpotCheckOut {
    #[serde(flatten)]
    pub check: Check,
    /// You may say what you think of it.
    pub may: bool,
    /// You worked on it or answer for an agent that did. You may only because nobody else can look.
    pub took_part: bool,
}
/// What was looked at, out of how much.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SpotCheckCounts {
    /// Work that ended without a person having looked at it, since shares were set.
    pub unseen: usize,
    pub picked: usize,
    pub looked: usize,
    /// Those who looked would have accepted it.
    pub accepted: usize,
    /// So few were looked at that this says nothing about the rest.
    pub too_few: bool,
    /// There is more than was counted.
    pub cut: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SpotChecks {
    /// The latest first.
    pub items: Vec<SpotCheckOut>,
    pub counts: SpotCheckCounts,
}
fn counts<'a>(all: impl Iterator<Item = &'a Check>, cut: bool) -> SpotCheckCounts {
    let mut n = SpotCheckCounts { cut, ..SpotCheckCounts::default() };
    for c in all {
        n.unseen += 1;
        n.picked += usize::from(c.picked);
        n.looked += usize::from(c.seen.is_some());
        n.accepted += usize::from(c.seen.as_ref().is_some_and(|s| s.accept));
    }
    n.too_few = n.looked < ENOUGH;
    n
}
operation!(List: SpotChecksIn => SpotChecks, "spotchecks.list", "Spot checks", "Work that ended without a person having looked at it and was picked for one, and how those who looked found it, out of how much. Only work in places you can read.");
impl Query for List {
    fn run(v: &View, i: SpotChecksIn) -> Result<SpotChecks, Fault> {
        const SHOWN: usize = 100;
        v.require(&Scope::org(), Level::Read)?;
        let all = v.as_system("each is shown and counted only for those who can read it", |v| {
            match (&i.subject, &i.agent) {
                (Some(s), _) => v.list::<Check>(&(s,), None, MOST),
                (None, Some(a)) => v.by::<Check>("agent", &(a,), None, MOST),
                (None, None) => v.by::<Check>("latest", &(), None, MOST),
            }
        })?;
        let fits = |c: &Check| i.subject.is_none() || i.agent.as_ref().is_none_or(|a| c.agents.contains(a));
        let mut mine = Vec::new();
        for c in all.items {
            if fits(&c) && v.level(&c.place)? >= Level::Read {
                mine.push(c);
            }
        }
        if i.subject.is_some() {
            mine.sort_by_key(|c| std::cmp::Reverse(c.at));
        }
        let counts = counts(mine.iter(), all.next.is_some());
        let done = i.which == SpotChecksWhich::Done;
        let mut items = Vec::new();
        for c in mine.into_iter().filter(|c| c.picked && (i.subject.is_some() || c.seen.is_some() == done)).take(SHOWN)
        {
            items.push(out(v, c)?);
        }
        Ok(SpotChecks { items, counts })
    }
}
fn out(v: &View, check: Check) -> Result<SpotCheckOut, Fault> {
    let may = may(v, &check)?;
    Ok(SpotCheckOut { check, may: may.is_some(), took_part: may == Some(true) })
}
/// Those that someone was asked to look at and may, the latest first.
pub fn asked(v: &View, member: &str, most: usize) -> Result<Vec<Check>, Fault> {
    let mut all = v.by::<Check>("asked", &(member,), None, most)?.items;
    let mut mine = Vec::new();
    for c in all.drain(..) {
        if may(v, &c)?.is_some() {
            mine.push(c);
        }
    }
    Ok(mine)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichSpotCheck {
    /// What was picked, such as `pull:12`.
    pub subject: String,
    /// Which end of it, if it ended more than once. The latest if left out.
    #[serde(default)]
    pub version: Option<String>,
}
fn find(v: &View, i: &WhichSpotCheck) -> Result<Check, Fault> {
    let missing = || Fault::not_found("spot check of this work");
    let all = v.as_system("whoever asks has to be able to read it, which is checked next", |v| {
        v.list::<Check>(&(&i.subject,), None, usize::MAX)
    })?;
    let fits = |c: &Check| i.version.as_ref().is_none_or(|n| *n == c.version);
    let found = all.items.into_iter().filter(fits).max_by_key(|c| c.at).ok_or_else(missing)?;
    if v.level(&found.place)? < Level::Read {
        return Err(missing());
    }
    Ok(found)
}
operation!(Get: WhichSpotCheck => SpotCheckOut, "spotchecks.get", "Spot check", "One piece of work that no person had looked at: whether it was picked, how that can be verified, and what whoever looked thinks of it.");
impl Query for Get {
    fn run(v: &View, i: WhichSpotCheck) -> Result<SpotCheckOut, Fault> {
        out(v, find(v, &i)?)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LookSpotCheckIn {
    pub subject: String,
    /// Which end of it you looked at.
    pub version: String,
    /// Whether you would have accepted it.
    pub accept: bool,
    /// Needed if you would not have.
    #[serde(default)]
    pub why: String,
}
operation!(Look: LookSpotCheckIn => SpotCheckOut, "spotchecks.look", "Say what you think of it", "Says whether you would have accepted work that was picked for a spot check, and why if not. It changes nothing about the work. To take it back, revert it. To have the agent do it differently, correct it for good.", NEEDS_PERSON);
impl Command for Look {
    fn run(tx: &mut Tx, i: LookSpotCheckIn) -> Result<SpotCheckOut, Fault> {
        let mut c = find(tx, &WhichSpotCheck { subject: i.subject, version: Some(i.version) })?;
        if c.seen.is_some() {
            return Err(Fault::conflict("Someone looked at this already."));
        }
        let Some(took_part) = may(tx, &c)? else {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "You worked on this or answer for an agent that did, and someone else can look at it. Or it was not picked.",
            ));
        };
        let why = i.why.trim();
        if (!i.accept && why.is_empty()) || why.len() > 2_000 {
            return Err(Fault::invalid("Say in up to 2,000 characters why you would not have accepted it."));
        }
        c.seen = Some(Seen { by: tx.actor().author(), at: tx.now(), accept: i.accept, why: why.to_owned(), took_part });
        tx.as_system("whether they may was just checked", |tx| {
            tx.put(&c)?;
            tx.emit(&c.place, &c.subject, &LookedAt { subject: c.subject.clone() })
        })?;
        out(tx, c)
    }
}
