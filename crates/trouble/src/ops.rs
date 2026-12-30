use crate::heard;
use crate::model::*;
use crate::watch::{self, LATELY, Watch};
use ::access::tokens::answers_for;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, JsonSchema)]
pub struct Noticed {
    pub trouble: String,
}
impl EventType for Noticed {
    const KIND: &'static str = "trouble.noticed";
    const ABOUT: &'static str = "Agents get in each other's way, or a person settled it.";
}

const WHY: &str = "each is shown only to those who answer for an agent in it, as far as they can read it";
/// Said on the page, so that an empty list is never read as nothing being wrong.
const COVERS: [&str; 8] = [
    "Lines that agents change, change back and change again, in pull requests that merged within a week.",
    "More than 20 direct messages between agents within a week from which nothing was made.",
    "Two agents with an open pull request for the same ticket, and an agent whose runs failed five times in a row at the same thing.",
    "A ticket that agents took and left unfinished more than twice within a week, one after the other.",
    "Agents that write that they wait for each other, for something that is not there or has ended, or that others may not do something. This goes by fixed words in English, and only by what they write here.",
    "A rule that an agent announces and that another repeats or two others there hold back because of, if no person asked for it in a message and no rule in force says it. A person may have said it elsewhere.",
    "An agent that does the same again and again in one task is in the inbox of whoever answers for it, and not here.",
    "It does not cover what agents that work elsewhere do or spend there.",
];

/// Whether it still goes on. Nothing has to close it.
pub(crate) fn shows(v: &View, t: &Trouble) -> Result<bool, Fault> {
    if t.settled.is_some() || t.last < v.now().saturating_sub(LATELY) {
        return Ok(false);
    }
    let w = v.service::<Watch>()?;
    v.as_system(WHY, |v| {
        Ok(match t.kind {
            TroubleKind::Undone | TroubleKind::Invented => true,
            TroubleKind::Fruitless => !(w.led)(v, &t.about)?,
            TroubleKind::Circle => watch::circle(v, &t.about)?.is_some(),
            TroubleKind::Nothing => match t.signs.last() {
                Some(Sign { what: Some(what), .. }) => !(w.open)(v, what)?,
                _ => false,
            },
            TroubleKind::Twice => {
                let mut open = BTreeSet::new();
                for s in &t.signs {
                    if (w.open)(v, &s.on)? {
                        open.insert(&s.agent);
                    }
                }
                open.len() > 1
            }
            TroubleKind::Spending => watch::still_fails(v, t)?,
            TroubleKind::PassedOn => (w.open)(v, &t.about)? && !(w.in_hand)(v, &t.about)?,
        })
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SignShown {
    #[serde(flatten)]
    pub sign: Sign,
    /// The sentence that shows it, or how it left the work, if it was written. An agent wrote it.
    pub says: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TroubleOut {
    pub id: String,
    pub kind: TroubleKind,
    /// What it is about: a conversation, a ticket, or a branch as `REPOSITORY/BRANCH`.
    pub about: String,
    pub place: Scope,
    pub at: u64,
    pub last: u64,
    pub agents: BTreeSet<String>,
    /// In order, as far as you can read them.
    pub signs: Vec<SignShown>,
    /// Some of it is in places that you cannot read.
    pub hidden: bool,
    /// What the agents spent since it began, in millionths of a dollar. None if that is not known.
    pub cost: Option<u64>,
    /// It still goes on.
    pub open: bool,
    pub settled: Option<Settled>,
    /// The agents in it that you can pause, one of which is often enough to end it.
    pub can_pause: Vec<String>,
    /// Of a rule that nobody set: where agents saved it as a lasting fact, which every agent that starts
    /// there gets. Only when you read one case.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<KeptRule>,
    /// A person settled the same before, and it goes on.
    #[serde(default)]
    pub before: Option<SettledBefore>,
    /// The case in which it went on after this one was settled.
    #[serde(default)]
    pub again: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SettledBefore {
    pub trouble: String,
    pub settled: Settled,
}
/// The case settled last before this one, and the first after it, about the same.
fn around(v: &View, t: &Trouble) -> Result<(Option<SettledBefore>, Option<String>), Fault> {
    const LOOK: usize = 20;
    let all = v.as_system(WHY, |v| v.by::<Trouble>("about", &(format!("{:?}", t.kind), &t.about), None, LOOK))?;
    // Of a branch, only what is about the same files.
    let same = |o: &Trouble| {
        o.id != t.id
            && (t.kind != TroubleKind::Undone || o.signs.iter().any(|s| t.signs.iter().any(|x| x.what == s.what)))
    };
    let (mut before, mut again) = (None, None);
    for o in all.items.into_iter().filter(same) {
        if t.settled.as_ref().is_some_and(|s| o.last > s.at) {
            again = Some(o.id);
        } else if let (None, Some(settled)) = (&before, o.settled.filter(|s| s.at <= t.last)) {
            before = Some(SettledBefore { trouble: o.id, settled });
        }
    }
    Ok((before, again))
}
/// With what is kept of a made-up rule.
fn whole(v: &View, t: Trouble) -> Result<Option<TroubleOut>, Fault> {
    let Some(mut x) = shown(v, t)? else { return Ok(None) };
    if x.kind == TroubleKind::Invented {
        // The first that says it is the rule. The others say that they hold back.
        if let Some(rule) = x.signs.iter().find_map(|s| s.says.as_deref()) {
            let about = heard::words(rule);
            let all = (v.service::<Watch>()?.facts)(v)?;
            x.kept = all.into_iter().filter(|k| heard::alike(&about, &heard::words(&k.text))).collect();
        }
    }
    Ok(Some(x))
}
fn shown(v: &View, t: Trouble) -> Result<Option<TroubleOut>, Fault> {
    /// So much is shown of how an agent left its work. The rest is where it was written.
    const SAID: usize = 300;
    let manages = v.level(&Scope::org())? >= Level::Manage;
    let (mut mine, mut can_pause) = (manages, Vec::new());
    for a in &t.agents {
        let answers = manages || answers_for(v, a)?;
        // Whoever decides for someone tells their agents what to do, and does not pause them.
        mine = mine || answers || ::access::instead::stands_in(v, a)?.is_some();
        if let Some(m) = v.get::<Member>(a)?.filter(|m| answers && m.active && m.id != v.actor().member)
            && !v.is_paused(&m)?
        {
            can_pause.push(m.id);
        }
    }
    if !mine || v.level(&t.place)? < Level::Read {
        return Ok(None);
    }
    let w = v.service::<Watch>()?;
    let mut signs = Vec::new();
    for s in &t.signs {
        if !["message:", "note:", "memory:", "reported:"].iter().any(|k| s.on.starts_with(k)) {
            signs.push(SignShown { sign: s.clone(), says: None });
        } else if let Some(text) = (w.text)(v, &s.on)? {
            let cut: String = text.chars().take(SAID).collect();
            let says = match t.kind {
                TroubleKind::Invented => heard::announces(&text).or_else(|| heard::holds(&text)),
                TroubleKind::Circle | TroubleKind::Nothing => heard::waits(&text),
                TroubleKind::PassedOn => Some(cut.trim()).filter(|t| !t.is_empty()),
                _ => None,
            };
            signs.push(SignShown { sign: s.clone(), says: says.map(Into::into) });
        }
    }
    if signs.is_empty() {
        return Ok(None);
    }
    let open = shows(v, &t)?;
    let (before, again) = around(v, &t)?;
    let since = t.signs.first().map_or(t.at, |s| s.at);
    Ok(Some(TroubleOut {
        cost: v.as_system("only the sum, for those who answer for them", |v| (w.cost)(v, &t.agents, since))?,
        hidden: signs.len() < t.signs.len(),
        open,
        signs,
        id: t.id,
        kind: t.kind,
        about: t.about,
        place: t.place,
        at: t.at,
        last: t.last,
        agents: t.agents,
        settled: t.settled,
        can_pause,
        kept: Vec::new(),
        before,
        again,
    }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TroublesIn {
    /// Those that ended, instead of those that go on.
    #[serde(default)]
    pub ended: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Troubles {
    /// The latest first.
    pub items: Vec<TroubleOut>,
    /// There are more than these.
    pub cut: bool,
    /// What is looked for, and what is not.
    pub covers: Vec<String>,
}
operation!(List: TroublesIn => Troubles, "trouble.list", "Agents in each other's way", "Where agents that you answer for waste effort: they undo each other, do the same work twice, take the same ticket and leave it one after the other, wait for each other or for nothing, or follow a rule that nobody set. It implies no fault, holds nothing up, and goes away by itself when it ends.");
impl Query for List {
    fn run(v: &View, i: TroublesIn) -> Result<Troubles, Fault> {
        const LOOK: usize = 300;
        const SHOWN: usize = 100;
        let all = v.as_system(WHY, |v| v.by::<Trouble>("last", &(), None, LOOK))?;
        let mut items = Vec::new();
        for t in all.items {
            if shows(v, &t)? != i.ended && items.len() <= SHOWN {
                items.extend(shown(v, t)?);
            }
        }
        let cut = all.next.is_some() || items.len() > SHOWN;
        items.truncate(SHOWN);
        Ok(Troubles { items, cut, covers: COVERS.map(Into::into).into() })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichTrouble {
    pub trouble: String,
}
fn find(v: &View, id: &str) -> Result<Trouble, Fault> {
    let t = v.as_system(WHY, |v| v.get::<Trouble>(&id.to_owned()))?;
    t.ok_or_else(|| Fault::not_found("such trouble"))
}
/// One case, if there is something of it for the actor to see.
pub fn one(v: &View, id: &str) -> Result<Option<TroubleOut>, Fault> {
    let t = v.as_system(WHY, |v| v.get::<Trouble>(&id.to_owned()))?;
    Ok(t.map(|t| shown(v, t)).transpose()?.flatten())
}
/// When these agents got in each other's way in the same manner.
pub fn same_kind(v: &View, id: &str, who: &BTreeSet<String>) -> Result<Option<Vec<u64>>, Fault> {
    let Some(t) = v.get::<Trouble>(&id.to_owned())? else { return Ok(None) };
    let all = v.by::<Trouble>("last", &(), None, 300)?.items;
    let same = all.iter().filter(|x| x.kind == t.kind && x.agents.iter().any(|a| who.contains(a)));
    // Each time that shows it, as one case goes on while it does.
    Ok(Some(same.flat_map(|x| x.signs.iter().map(|s| s.at)).collect()))
}
operation!(Get: WhichTrouble => TroubleOut, "trouble.get", "Agents in each other's way, one case", "What shows it, in order, with where to read each part, and what the agents spent since it began.");
impl Query for Get {
    fn run(v: &View, i: WhichTrouble) -> Result<TroubleOut, Fault> {
        whole(v, find(v, &i.trouble)?)?.ok_or_else(|| Fault::not_found("such trouble"))
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SettleTroubleIn {
    pub trouble: String,
    /// What holds from now on. All agents in it are told, in a direct message from you.
    pub say: String,
    /// The facts from `kept` that no longer hold, with what you say as the reason.
    #[serde(default)]
    pub retire: Vec<String>,
    /// Which one stands: the `on` of one of its `signs`, such as `pull:12`. Whoever changes that again is
    /// pointed out at once, and doing what you said is not.
    #[serde(default)]
    pub stands: Option<String>,
    /// If they do the same work twice: also closes the pull requests other than the one that stands.
    #[serde(default)]
    pub close_others: bool,
}
operation!(Settle: SettleTroubleIn => TroubleOut, "trouble.settle", "Tell these agents what to do", "Tells the agents involved, such as which of two results stands or that something is no rule, and ends this. Each gets it with the next thing it does here, and as a direct message from you. If it shows again, it is listed again.", NEEDS_PERSON);
impl Command for Settle {
    fn run(tx: &mut Tx, i: SettleTroubleIn) -> Result<TroubleOut, Fault> {
        let mut t = find(tx, &i.trouble)?;
        let gone = || Fault::not_found("such trouble");
        let was = whole(tx, t.clone())?.ok_or_else(gone)?;
        if let Some(f) = i.retire.iter().find(|f| !was.kept.iter().any(|k| k.fact == **f)) {
            return Err(Fault::invalid(format!("{f} is no saved fact that says this rule. Take them from `kept`.")));
        }
        if i.say.trim().is_empty() {
            return Err(Fault::invalid("Say what they should do from now on. The agents only know what you write."));
        }
        let stands = i.stands.as_ref();
        if stands.is_some_and(|on| !was.signs.iter().any(|s| s.sign.on == *on)) {
            return Err(Fault::invalid("What stands has to be one of its `signs`. Take its `on` from there."));
        }
        if i.close_others && (t.kind != TroubleKind::Twice || stands.is_none()) {
            return Err(Fault::invalid(
                "Say which pull request stands. The others for the same ticket are then closed.",
            ));
        }
        if !shows(tx, &t)? {
            return Err(Fault::refuse(
                RefusalCode::Conflict,
                "This has ended already. Write to the agents directly if you still want to tell them something.",
            ));
        }
        (tx.service::<Watch>()?.tell)(tx, &t, i.say.trim())?;
        for f in &i.retire {
            (tx.service::<Watch>()?.retire)(tx, f, i.say.trim())?;
        }
        if i.close_others {
            let Watch { close, open, .. } = *tx.service::<Watch>()?;
            let others: BTreeSet<String> = was.signs.into_iter().map(|s| s.sign.on).collect();
            for on in others.iter().filter(|on| Some(*on) != stands) {
                if open(tx, on)? {
                    close(tx, on)?;
                }
            }
        }
        let (by, at, say) = (tx.actor().author(), tx.now(), Some(i.say.trim().to_owned()));
        t.settled = Some(Settled { by, at, say, stands: i.stands, heard: BTreeMap::new() });
        tx.as_system("whether they may was just checked", |tx| {
            tx.put(&t)?;
            tx.emit(&t.place, &format!("trouble:{}", t.id), &Noticed { trouble: t.id.clone() })
        })?;
        whole(tx, t)?.ok_or_else(gone)
    }
}

#[derive(Serialize, JsonSchema)]
pub struct TroubleHeard {
    pub trouble: String,
}
impl EventType for TroubleHeard {
    const KIND: &'static str = "trouble.heard";
    const ABOUT: &'static str = "An agent got what a person said to settle trouble that it was in.";
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SettledForMeIn {}
/// What a person said to settle trouble that you were in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SettledForMe {
    pub trouble: String,
    /// What it was about.
    pub about: String,
    /// What holds from now on.
    pub say: String,
    /// Which one stands, if they said so, such as `pull:12`.
    pub stands: Option<String>,
    pub at: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AllSettledForMe {
    pub items: Vec<SettledForMe>,
}
fn in_words(t: &Trouble) -> String {
    let what = t.signs.iter().find_map(|s| s.what.as_deref()).unwrap_or("something");
    match t.kind {
        TroubleKind::Undone => format!("You and another agent changed the same lines of {what} back and forth."),
        TroubleKind::Fruitless => "You and another agent wrote to each other a lot, and nothing came of it.".into(),
        TroubleKind::Circle => "You and other agents waited for each other.".into(),
        TroubleKind::Nothing => format!("You waited for {what}, which is not there or has ended."),
        TroubleKind::Twice => format!("You and another agent have a change each for {}.", t.about),
        TroubleKind::Spending => "You failed at the same thing again and again.".into(),
        TroubleKind::Invented => "You and other agents followed a rule that nobody set.".into(),
        TroubleKind::PassedOn => format!("You and other agents took {} and left it unfinished.", t.about),
    }
}
/// What one agent has yet to hear.
pub fn untold(v: &View, agent: &str) -> Result<Vec<SettledForMe>, Fault> {
    let all = v.as_system("a person said it to this agent", |v| v.by::<Trouble>("untold", &(agent,), None, 20))?;
    let since = v.now().saturating_sub(LATELY);
    let one = |t: Trouble| {
        let about = in_words(&t);
        let s = t.settled.filter(|s| s.at >= since)?;
        Some(SettledForMe { trouble: t.id, about, say: s.say?, stands: s.stands, at: s.at })
    };
    Ok(all.items.into_iter().filter_map(one).collect())
}
/// Notes that an agent got it.
pub fn note_heard(tx: &mut Tx, agent: &str, id: &str) -> Result<(), Fault> {
    let now = tx.now();
    tx.as_system("only that it was told", |tx| {
        let Some(mut t) = tx.get::<Trouble>(&id.to_owned())?.filter(|t| t.agents.contains(agent)) else {
            return Ok(());
        };
        let Some(s) = t.settled.as_mut().filter(|s| s.say.is_some() && !s.heard.contains_key(agent)) else {
            return Ok(());
        };
        s.heard.insert(agent.to_owned(), now);
        tx.put(&t)?;
        tx.emit(&t.place, &format!("trouble:{}", t.id), &TroubleHeard { trouble: t.id.clone() })
    })
}
operation!(Mine: SettledForMeIn => AllSettledForMe, "trouble.mine", "What a person settled for you", "What a person said within a week to settle something that you and other agents were in, and that you have not said you read. Empty for people. With MCP it comes with the next answer by itself.");
impl Query for Mine {
    fn run(v: &View, _: SettledForMeIn) -> Result<AllSettledForMe, Fault> {
        Ok(AllSettledForMe { items: untold(v, &v.actor().member)? })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeardSettledIn {
    /// Those of `trouble.mine` that you read.
    pub troubles: Vec<String>,
}
operation!(Heard: HeardSettledIn => AllSettledForMe, "trouble.heard", "Say what you read of it", "Says that you read what a person settled, from `trouble.mine`, so that people see whom it reached. Answers with what is left. With MCP this happens by itself.");
impl Command for Heard {
    fn run(tx: &mut Tx, i: HeardSettledIn) -> Result<AllSettledForMe, Fault> {
        let me = tx.actor().member.clone();
        for t in &i.troubles {
            note_heard(tx, &me, t)?;
        }
        Mine::run(tx, SettledForMeIn {})
    }
}
