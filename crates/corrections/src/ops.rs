use crate::against::{against, same};
use crate::belief;
use crate::model::*;
use crate::told;
use ::access::tokens::answers_for;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, JsonSchema)]
pub struct CorrectionChanged {
    pub correction: String,
}
impl EventType for CorrectionChanged {
    const KIND: &'static str = "correction.changed";
    const ABOUT: &'static str = "A correction of an agent was proposed, kept, changed or retired.";
}

pub(crate) const WHY: &str = "each is shown only to those who can read what it is about";
/// The longest one can be, in bytes. An agent reads all of them before every task.
const LONGEST: usize = 1_000;
/// How many corrections of one agent, and runs that got one, are looked at.
const MOST: usize = 300;

/// Runs that began, and what they were told.
pub(crate) fn wants(_: &View, e: &Event) -> Result<bool, Fault> {
    Ok(e.kind == "agent.worked")
}
pub(crate) fn hear(tx: &mut Tx, h: &kernel::tx::Happened) -> Result<(), Fault> {
    let Some(s) = (tx.service::<Places>()?.start)(tx, &h.event)? else { return Ok(()) };
    for c in tx.by::<Correction>("latest", &(), None, usize::MAX)?.items {
        // Guidance and rules reach others than the one who was corrected.
        if c.kept.is_some() && c.ended.is_none() && s.told.contains(&c.text) {
            tx.put(&Given { run: s.run.clone(), correction: c.id.clone(), at: h.at })?;
            if c.is_for_many() && !told::heard(tx, &c, &s.agent)? {
                told::note(tx, &c, &s.agent)?;
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CorrectionState {
    /// Nobody agreed to it yet, so no agent gets it.
    Proposed,
    /// It waits for its pull request to merge, or for its rule to be agreed to.
    Waits,
    Holds,
    /// It was taken out where it was kept.
    Gone,
    /// A person ended it, or declined it.
    Retired,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Before {
    pub correction: String,
    /// The run that was corrected had been given it. None if it is not known which run that was.
    pub given: Option<bool>,
}
/// Whom a correction for many reached, and whether it helped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Reach {
    /// The agents it is for that were told, and those that were not yet. They are with their next task
    /// or the next thing they do here.
    pub told: BTreeSet<String>,
    pub waiting: BTreeSet<String>,
}
/// How often agents did what was corrected. For a pull request, how often people
/// asked for it in reviews, since then only those of agents that had heard it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Helped {
    /// In the week before a person agreed.
    pub before: usize,
    /// Since then, for a week at most.
    pub since: usize,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CorrectionOut {
    #[serde(flatten)]
    pub correction: Correction,
    pub state: CorrectionState,
    /// Where it can be kept, the narrowest place first, and which agents it would reach there.
    pub choices: Vec<Choice>,
    /// Someone said much the same before, so that did not work.
    pub before: Option<Before>,
    /// Others that hold or are proposed for the same agent and seem to say the opposite.
    pub against: Vec<String>,
    /// How many runs began with it, and the latest of them that you can read.
    pub given: usize,
    pub runs: Vec<String>,
    /// If it is kept for a team or for everyone.
    pub reach: Option<Reach>,
    /// If Plumbline watches for what was corrected, such as odd behavior, or people asked for it in reviews or when they opened a ticket again.
    pub helped: Option<Helped>,
    /// How often people had to say much the same again since.
    pub again_since: usize,
}
pub(crate) fn state(v: &View, c: &Correction) -> Result<CorrectionState, Fault> {
    Ok(match (&c.ended, &c.kept) {
        (Some(_), _) => CorrectionState::Retired,
        (None, None) => CorrectionState::Proposed,
        (None, Some(k)) => {
            let stands = v.service::<Places>()?.stands;
            match v.as_system("only whether it is still there", |v| stands(v, c, k))? {
                Standing::Waits => CorrectionState::Waits,
                Standing::Holds => CorrectionState::Holds,
                Standing::Gone => CorrectionState::Gone,
            }
        }
    })
}
/// Others about the same agent that count, or would.
pub(crate) fn others(v: &View, agent: &str, besides: Option<&str>) -> Result<Vec<Correction>, Fault> {
    let mut all = v.as_system(WHY, |v| v.by::<Correction>("agent", &(agent,), None, MOST))?.items;
    all.extend(told::for_agent(v, agent)?.into_iter().filter(|o| o.agent != agent));
    Ok(all.into_iter().filter(|o| Some(o.id.as_str()) != besides && o.ended.is_none()).collect())
}
/// Others that seem to say the opposite to an agent that gets this one, or would.
fn opposed(v: &View, c: &Correction, reaches: &BTreeSet<String>) -> Result<Vec<String>, Fault> {
    let mut all = others(v, &c.agent, Some(&c.id))?;
    let latest = v.as_system(WHY, |v| v.by::<Correction>("latest", &(), None, MOST))?.items;
    for o in latest.into_iter().filter(|o| o.id != c.id && o.ended.is_none() && o.agent != c.agent) {
        // One for another agent of the team counts, and so does one for a part of those it reaches.
        if against(&o.text, &c.text) && !all.iter().any(|a| a.id == o.id) {
            let (at, team) = match &o.kept {
                Some(k) if o.is_for_many() => (&k.at, k.team.as_deref()),
                _ => (&KeptAt::Memory, None),
            };
            let its = if o.is_for_many() { told::agents_of(v, at, team)? } else { BTreeSet::from([o.agent.clone()]) };
            if !its.is_disjoint(reaches) {
                all.push(o);
            }
        }
    }
    let mut out = Vec::new();
    for o in all {
        if against(&o.text, &c.text) && v.level(&o.place)? >= Level::Read {
            out.push(o.id);
        }
    }
    Ok(out)
}
fn out(v: &View, c: Correction) -> Result<CorrectionOut, Fault> {
    let places = v.service::<Places>()?;
    let given = v.as_system("counted. Each run is shown only to those who can read it", |v| {
        Ok(v.by::<Given>("correction", &(&c.id,), None, MOST)?.items)
    })?;
    let mut runs = Vec::new();
    for g in given.iter().take(20) {
        if (places.work)(v, &format!("run:{}", g.run))?.is_some() {
            runs.push(g.run.clone());
        }
    }
    let before = match &c.again {
        Some(b) => {
            let was = c.run.as_ref().map(|r| {
                v.as_system("only whether the corrected run had it", |v| {
                    Ok(v.get::<Given>(&(r.clone(), b.clone()))?.is_some())
                })
            });
            Some(Before { correction: b.clone(), given: was.transpose()? })
        }
        None => None,
    };
    let since = c.kept.as_ref().filter(|_| c.ended.is_none()).map(|k| k.when);
    let (mut reach, mut helped, mut again_since) = (None, None, 0);
    if let (Some(k), Some(since)) = (&c.kept, since) {
        let agents = told::agents_of(v, &k.at, k.team.as_deref())?;
        if c.is_for_many() {
            let (mut told, mut waiting) = (BTreeSet::new(), BTreeSet::new());
            for a in &agents {
                if told::heard(v, &c, a)? { &mut told } else { &mut waiting }.insert(a.clone());
            }
            reach = Some(Reach { told, waiting });
        }
        let who = if c.is_for_many() { agents } else { BTreeSet::from([c.agent.clone()]) };
        const WEEK: u64 = 7 * 24 * 3_600_000;
        helped =
            v.as_system("counted, for those who may read the correction", |v| (places.like)(v, &c, &who))?.map(|all| {
                let within = |from: u64, to: u64| all.iter().filter(|at| **at >= from && **at < to).count();
                Helped { before: within(since.saturating_sub(WEEK), since), since: within(since, since + WEEK) }
            });
        let latest = v.as_system("counted", |v| v.by::<Correction>("latest", &(), None, MOST))?.items;
        again_since = latest.iter().filter(|o| o.again.as_ref() == Some(&c.id) && o.at >= since).count();
    }
    let choices = if c.kept.is_none() && c.ended.is_none() { (places.choices)(v, &c)? } else { vec![] };
    let mut reaches = BTreeSet::from([c.agent.clone()]);
    reaches.extend(choices.iter().filter(|x| x.may && x.at == KeptAt::Team).flat_map(|x| x.reaches.iter().cloned()));
    reaches.extend(reach.iter().flat_map(|r| r.told.iter().chain(&r.waiting).cloned()));
    let against = if c.ended.is_none() { opposed(v, &c, &reaches)? } else { vec![] };
    Ok(CorrectionOut {
        reach,
        helped,
        again_since,
        state: state(v, &c)?,
        choices,
        before,
        against,
        given: given.len(),
        runs,
        correction: c,
    })
}
pub(crate) fn find(v: &View, id: &str) -> Result<Correction, Fault> {
    let c = v
        .as_system(WHY, |v| v.get::<Correction>(&id.to_owned()))?
        .ok_or_else(|| Fault::not_found("such correction"))?;
    if v.level(&c.place)? < Level::Read {
        return Err(Fault::not_found("such correction"));
    }
    Ok(c)
}
pub(crate) fn is_person(v: &View) -> Result<bool, Fault> {
    Ok(v.actor().run.is_none() && v.get::<Member>(&v.actor().member)?.is_some_and(|m| m.is_active_person()))
}
pub(crate) fn text(t: &str) -> Result<String, Fault> {
    let t = t.trim();
    if t.is_empty() || t.len() > LONGEST {
        return Err(Fault::invalid(
            "Say in up to 1,000 characters what should hold from now on, as you would tell the agent.",
        ));
    }
    Ok(t.to_owned())
}
pub(crate) fn save(tx: &mut Tx, c: Correction) -> Result<CorrectionOut, Fault> {
    tx.as_system("whether they may was just checked", |tx| {
        tx.put(&c)?;
        tx.emit(&c.place, &c.subject(), &CorrectionChanged { correction: c.id.clone() })
    })?;
    out(tx, c)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CorrectionsIn {
    /// Only those of this agent.
    #[serde(default)]
    pub agent: Option<String>,
    /// Only those about this, such as `pull:12`.
    #[serde(default)]
    pub about: Option<String>,
    /// Only those that this run began with.
    #[serde(default)]
    pub run: Option<String>,
    /// Those that a person ended, instead of the others.
    #[serde(default)]
    pub ended: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Corrections {
    /// The latest first.
    pub items: Vec<CorrectionOut>,
    /// There are more than these.
    pub cut: bool,
}
operation!(List: CorrectionsIn => Corrections, "corrections.list", "Corrections", "What people said that agents should do from now on: what is proposed, what is kept and where, and which runs were given it. Can be narrowed to an agent, to what was corrected, or to a run.");
impl Query for List {
    fn run(v: &View, i: CorrectionsIn) -> Result<Corrections, Fault> {
        const SHOWN: usize = 100;
        v.require(&Scope::org(), Level::Read)?;
        let (all, cut) = v.as_system(WHY, |v| {
            Ok(match (&i.run, &i.about, &i.agent) {
                (Some(r), ..) => {
                    let mut all = Vec::new();
                    for g in v.list::<Given>(&(r,), None, MOST)?.items {
                        all.extend(v.get::<Correction>(&g.correction)?);
                    }
                    (all, false)
                }
                (_, Some(a), _) => page(v.by("about", &(a,), None, MOST)?),
                (_, _, Some(a)) => page(v.by("agent", &(a,), None, MOST)?),
                _ => page(v.by("latest", &(), None, MOST)?),
            })
        })?;
        let mut items = Vec::new();
        for c in all {
            let fits =
                i.agent.as_ref().is_none_or(|a| *a == c.agent) && (i.run.is_some() || c.ended.is_some() == i.ended);
            if fits && items.len() <= SHOWN && v.level(&c.place)? >= Level::Read {
                items.push(out(v, c)?);
            }
        }
        let cut = cut || items.len() > SHOWN;
        items.truncate(SHOWN);
        Ok(Corrections { items, cut })
    }
}
fn page(p: kernel::tx::Page<Correction>) -> (Vec<Correction>, bool) {
    (p.items, p.next.is_some())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichCorrection {
    pub correction: String,
}
operation!(Get: WhichCorrection => CorrectionOut, "corrections.get", "Correction", "One correction: its exact text, where it can be kept and which agents it would reach there, or where it is kept and which runs were given it.");
impl Query for Get {
    fn run(v: &View, i: WhichCorrection) -> Result<CorrectionOut, Fault> {
        out(v, find(v, &i.correction)?)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ProposeCorrectionIn {
    /// The work that you correct, such as `pull:12`, `run:k3f9` or `message:k3f9`, or odd behavior, such as
    /// `flag:k3f9` or `trouble:k3f9`. `agent:k3f9` is the agent itself, whatever it did.
    pub about: String,
    /// What should hold from now on, exactly as the agent should read it.
    pub text: String,
}
operation!(Propose: ProposeCorrectionIn => CorrectionOut, "corrections.propose", "Correct an agent for good", "Says what an agent should do from now on, because of something it did. Answers with where that can be kept and which agents it would reach there. Nothing changes until someone who may change that place agrees with corrections.keep.");
impl Command for Propose {
    fn run(tx: &mut Tx, i: ProposeCorrectionIn) -> Result<CorrectionOut, Fault> {
        let text = text(&i.text)?;
        if !is_person(tx)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person can correct an agent for good. An agent keeps what it learns with memory.save, or proposes a rule with rules.propose.",
            ));
        }
        let id = tx.new_id();
        let c = propose(tx, id, i.about, text, None)?;
        save(tx, c)
    }
}

/// What a person says about the work of an agent, before it is written down.
pub(crate) fn propose(
    tx: &View,
    id: String,
    about: String,
    text: String,
    guess: Option<String>,
) -> Result<Correction, Fault> {
    let work = (tx.service::<Places>()?.work)(tx, &about)?;
    let w = work.ok_or_else(|| {
        Fault::not_found(
            "work of an agent with that name. Give a pull request, a ticket that an agent finished, a run, a message or odd behavior of an agent, such as pull:12",
        )
    })?;
    let untrusted = tx.level(&w.place)? < Level::Write && !answers_for(tx, &w.agent)?;
    let mut c = Correction {
        id,
        agent: w.agent,
        about,
        place: w.place,
        run: w.run,
        text,
        by: tx.actor().author(),
        at: tx.now(),
        untrusted,
        again: None,
        guess,
        kept: None,
        ended: None,
    };
    for o in others(tx, &c.agent, None)? {
        let is_seen = tx.level(&o.place)? >= Level::Read;
        if is_seen && same(&o.text, &c.text) && !against(&o.text, &c.text) && state(tx, &o)? == CorrectionState::Holds {
            c.again = Some(o.id);
            break;
        }
    }
    Ok(c)
}

/// Tells those it is for in the tasks that they are at. The others hear it when they begin.
fn tell(tx: &mut Tx, c: &Correction, news: &str) -> Result<(), Fault> {
    let Some(k) = &c.kept else { return Ok(()) };
    let who = match k.at {
        KeptAt::Team | KeptAt::Everyone => told::agents_of(tx, &k.at, k.team.as_deref())?,
        KeptAt::Memory | KeptAt::Instructions => BTreeSet::from([c.agent.clone()]),
        // That holds when its pull request merges, or once the rule is agreed to.
        KeptAt::Guidance { .. } | KeptAt::Rule { .. } => return Ok(()),
    };
    let tell = tx.service::<Places>()?.tell;
    for a in &who {
        if tell(tx, a, news)? && c.is_for_many() {
            told::note(tx, c, a)?;
        }
    }
    Ok(())
}

/// Puts it there, and tells those at work.
pub(crate) fn keep(tx: &mut Tx, c: &mut Correction, at: KeptAt, team: Option<String>) -> Result<(), Fault> {
    let through = (tx.service::<Places>()?.keep)(tx, c, &at, team.as_deref())?;
    let team = team.filter(|_| at == KeptAt::Team);
    c.kept = Some(Kept { at, team, by: tx.actor().author(), when: tx.now(), through });
    tell(tx, c, &format!("This holds from now on, also for what you are doing: {}", c.text))?;
    Ok(())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeepCorrectionIn {
    pub correction: String,
    /// One of its `choices`.
    pub at: KeptAt,
    /// The team of that choice, if it is for one.
    #[serde(default)]
    pub team: Option<String>,
    /// The text that you agree to. Refused if it says something else by now.
    pub text: String,
}
operation!(Keep: KeepCorrectionIn => CorrectionOut, "corrections.keep", "Keep a correction", "Agrees to exactly this text and puts it where you say: what the agent remembers, its instructions, for every agent of a team or of the organization, or the guidance of a repository, which opens a pull request. Needs the right to change that place.", NEEDS_PERSON);
impl Command for Keep {
    fn run(tx: &mut Tx, i: KeepCorrectionIn) -> Result<CorrectionOut, Fault> {
        let mut c = find(tx, &i.correction)?;
        if c.kept.is_some() || c.ended.is_some() {
            return Err(Fault::conflict("This was decided already. Change it, or propose another."));
        }
        if c.text != i.text.trim() {
            return Err(Fault::conflict("Its text changed since you read it. Read it again."));
        }
        keep(tx, &mut c, i.at, i.team)?;
        save(tx, c)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChangeCorrectionIn {
    pub correction: String,
    pub text: String,
}
operation!(Change: ChangeCorrectionIn => CorrectionOut, "corrections.change", "Change a correction", "Gives a correction another text, also where it is kept and in what was put right because of it. In the guidance of a repository that is another pull request. Needs the right to change that place, or to have proposed it if nobody agreed yet.", NEEDS_PERSON);
impl Command for Change {
    fn run(tx: &mut Tx, i: ChangeCorrectionIn) -> Result<CorrectionOut, Fault> {
        let mut c = find(tx, &i.correction)?;
        let new = text(&i.text)?;
        if c.ended.is_some() {
            return Err(Fault::conflict("This was retired. Propose another."));
        }
        match c.kept.clone() {
            Some(mut k) => {
                if let Some(pull) = (tx.service::<Places>()?.change)(tx, &c, &k, Some(&new))? {
                    k.through = Some(pull);
                }
                (k.by, k.when) = (tx.actor().author(), tx.now());
                c.kept = Some(k);
                let news = format!("This changed. Before: {} From now on, also for what you are doing: {new}", c.text);
                tell(tx, &c, &news)?;
            }
            None => may_decide(tx, &c)?,
        }
        belief::reword(tx, &c, &new)?;
        c.text = new;
        save(tx, c)
    }
}
/// Before anybody agreed: whoever said it, and whoever could agree to it somewhere.
fn may_decide(tx: &Tx, c: &Correction) -> Result<(), Fault> {
    if c.by.member == tx.actor().member || (tx.service::<Places>()?.choices)(tx, c)?.iter().any(|x| x.may) {
        return Ok(());
    }
    Err(Fault::refuse(
        RefusalCode::Forbidden,
        "Only whoever proposed this, answers for the agent, or can change the repository can do this.",
    ))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RetireCorrectionIn {
    pub correction: String,
    pub why: String,
}
operation!(Retire: RetireCorrectionIn => CorrectionOut, "corrections.retire", "Retire a correction", "Ends a correction, with a reason, and takes it out where it is kept. In the guidance of a repository that is a pull request. Also declines one that nobody agreed to yet. It stays on record.", NEEDS_PERSON);
impl Command for Retire {
    fn run(tx: &mut Tx, i: RetireCorrectionIn) -> Result<CorrectionOut, Fault> {
        let mut c = find(tx, &i.correction)?;
        if c.ended.is_some() {
            return Err(Fault::conflict("This was retired already."));
        }
        if i.why.trim().is_empty() {
            return Err(Fault::invalid("Say why, for whoever wonders later."));
        }
        match c.kept.clone() {
            Some(mut k) => {
                if let Some(pull) = (tx.service::<Places>()?.change)(tx, &c, &k, None)? {
                    k.through = Some(pull);
                    c.kept = Some(k);
                }
                tell(tx, &c, &format!("This no longer holds: {}", c.text))?;
            }
            None => may_decide(tx, &c)?,
        }
        c.ended = Some(Ended { by: tx.actor().author(), at: tx.now(), why: i.why.trim().to_owned() });
        save(tx, c)
    }
}
