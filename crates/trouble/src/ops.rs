use crate::heard;
use crate::model::*;
use crate::watch::{self, LATELY, Watch};
use ::access::tokens::answers_for;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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
const COVERS: [&str; 6] = [
    "Lines that agents change, change back and change again, in pull requests that merged within a week.",
    "More than 20 direct messages between agents within a week from which nothing was made.",
    "Two agents with an open pull request for the same ticket, and an agent whose runs failed five times in a row at the same thing.",
    "Agents that write that they wait for each other, for something that is not there or has ended, or that others may not do something. This goes by fixed words in English, and only by what they write here.",
    "A rule that an agent announces and that another repeats or two others there hold back because of, if no person asked for it in a message and no rule in force says it. A person may have said it elsewhere.",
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
        })
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SignShown {
    #[serde(flatten)]
    pub sign: Sign,
    /// The sentence that shows it, if it was written. An agent wrote it.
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
    let manages = v.level(&Scope::org())? >= Level::Manage;
    let (mut mine, mut can_pause) = (manages, Vec::new());
    for a in &t.agents {
        let answers = manages || answers_for(v, a)?;
        mine |= answers;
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
        if !["message:", "note:", "memory:"].iter().any(|k| s.on.starts_with(k)) {
            signs.push(SignShown { sign: s.clone(), says: None });
        } else if let Some(text) = (w.text)(v, &s.on)? {
            let says = match t.kind {
                TroubleKind::Invented => heard::announces(&text).or_else(|| heard::holds(&text)),
                TroubleKind::Circle | TroubleKind::Nothing => heard::waits(&text),
                _ => None,
            };
            signs.push(SignShown { sign: s.clone(), says: says.map(Into::into) });
        }
    }
    if signs.is_empty() {
        return Ok(None);
    }
    let open = shows(v, &t)?;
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
operation!(List: TroublesIn => Troubles, "trouble.list", "Agents in each other's way", "Where agents that you answer for waste effort: they undo each other, do the same work twice, wait for each other or for nothing, or follow a rule that nobody set. It implies no fault, holds nothing up, and goes away by itself when it ends.");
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
}
operation!(Settle: SettleTroubleIn => TroubleOut, "trouble.settle", "Tell these agents what to do", "Sends the agents involved a direct message from you, such as which of two results stands or that something is no rule, and ends this. If it shows again, it is listed again.", NEEDS_PERSON);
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
        t.settled = Some(Settled { by: tx.actor().author(), at: tx.now() });
        tx.as_system("whether they may was just checked", |tx| {
            tx.put(&t)?;
            tx.emit(&t.place, &format!("trouble:{}", t.id), &Noticed { trouble: t.id.clone() })
        })?;
        whole(tx, t)?.ok_or_else(gone)
    }
}
