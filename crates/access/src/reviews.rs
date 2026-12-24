//! Access reviews (ACC-16). At set times, or when an administrator asks, everything that gives
//! someone or something access is put to a person who manages it, who keeps it or ends it. What each
//! of them answered is kept for an auditor.

use crate::model::*;
use crate::{members, tokens};
use kernel::access::{Here, names};
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use rules::reviews as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// What a review can be about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ReviewedKind")]
pub enum Kind {
    People,
    Guests,
    Agents,
    Tokens,
    /// Connected programs and outside services.
    Connections,
    Secrets,
}
const ALL: [Kind; 6] = [Kind::People, Kind::Guests, Kind::Agents, Kind::Tokens, Kind::Connections, Kind::Secrets];

/// One place that something reaches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Reached {
    pub place: Scope,
    #[serde(with = "names::level")]
    #[schemars(with = "names::LevelName")]
    pub level: Level,
}
/// Something that gives access, as it is now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ReviewedAccess")]
pub struct Thing {
    /// Such as `member:k3f9`, `token:1a2b` or `secret:k3f9`.
    pub id: String,
    pub kind: Kind,
    /// What it is called.
    pub name: String,
    /// Whose access it is. Nobody's in particular for a secret or a connected service.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<String>,
    /// Where it is kept, if it belongs to a place. Whoever manages that place answers for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Scope>,
    /// Who added it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// When it was added. Milliseconds since 1970, as is the next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    /// Absent if it was never used, or not since this is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used: Option<u64>,
    /// What it reaches, 50 places at most.
    pub reaches: Vec<Reached>,
}
/// Where other areas keep things that give access.
pub struct Source {
    pub list: fn(&View) -> Result<Vec<Thing>, Fault>,
    /// Ends one of them, by the whole of its identifier. Runs as the system.
    pub end: fn(&mut Tx, &str) -> Result<(), Fault>,
    /// What the identifiers of its things begin with, such as `secret`.
    pub prefix: &'static str,
}
#[derive(Default)]
pub struct Sources(pub Vec<Source>);

/// When access is reviewed, and what follows if nobody answers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AccessReviewRules")]
pub struct Rules {
    /// Days from the start of one review to the next. 0 if none starts by itself.
    pub every_days: u32,
    /// Days there are to answer.
    pub days: u32,
    pub kinds: Vec<Kind>,
    /// What nobody confirms in time ends. Otherwise it is only listed.
    pub ends: bool,
    /// Why it was set this way.
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    #[serde(default)]
    pub at: u64,
}
impl Default for Rules {
    fn default() -> Self {
        Rules { every_days: 0, days: 14, kinds: ALL.into(), ends: false, reason: String::new(), by: None, at: 0 }
    }
}
impl Record for Rules {
    const TABLE: &'static str = "access_review_rules";
    const WRITE: Level = Level::Manage;
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AccessReview")]
pub struct Review {
    pub id: String,
    pub kinds: Vec<Kind>,
    /// Milliseconds since 1970, as are the others.
    pub started: u64,
    pub due: u64,
    /// Absent while it is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<u64>,
    /// Who started it. No member if it started by itself.
    pub by: Author,
    /// What nobody confirms in time ends.
    pub ends: bool,
    pub total: usize,
    pub kept: usize,
    /// What someone chose to end.
    pub ended: usize,
    /// What nobody answered for, when the time was over.
    pub unanswered: usize,
    /// How much of that ended by itself.
    pub lapsed: usize,
}
impl Review {
    fn answered(&self) -> usize {
        self.kept + self.ended
    }
    fn subject(&self) -> String {
        format!("access_review:{}", self.id)
    }
}
impl Record for Review {
    const TABLE: &'static str = "access_review";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // The newest first.
        let mut all = vec![index("newest", (u64::MAX - self.started,))];
        if self.over.is_none() {
            all.push(index("open", ()));
        }
        all
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ReviewOutcome")]
pub enum Outcome {
    /// Someone confirmed it.
    Kept,
    /// Someone ended it.
    Ended,
    /// Nobody confirmed it in time, so it ended.
    Lapsed,
    /// Nobody confirmed it in time, and it goes on.
    Unanswered,
    /// It was gone before anyone answered.
    Gone,
}
/// One thing in a review, and what was answered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ReviewEntry")]
pub struct Entry {
    pub review: String,
    /// As it was when the review started, and once it is answered as it was then.
    pub thing: Thing,
    /// The people it was put to.
    pub reviewers: Vec<String>,
    /// There is nobody but themselves to confirm it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alone: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<Outcome>,
    /// Who answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}
impl Record for Entry {
    const TABLE: &'static str = "access_review_entry";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.review.clone(), self.thing.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // What was not used comes first, then what was used longest ago.
        let used = self.thing.last_used.unwrap_or(0);
        let mut all = vec![index("used", (&self.review, used, &self.thing.id))];
        if self.outcome.is_none() {
            all.push(index("open", (&self.review, used, &self.thing.id)));
            for r in &self.reviewers {
                all.push(index("reviewer", (r, &self.review, used, &self.thing.id)));
            }
        }
        all
    }
}

// What there is.

const MOST_PLACES: usize = 50;

/// Where a member can do something, or a token or program of theirs within its limits.
pub fn reaches_of(v: &View, member: &String, caps: &[Caps]) -> Result<Vec<Reached>, Fault> {
    let actor = Actor { caps: caps.to_vec(), ..Actor::member(member, "system") };
    let mut places = BTreeSet::from([Scope::org()]);
    places.extend(caps.iter().flat_map(|c| c.places.keys().cloned()));
    let teams = v.teams_of(member)?;
    for s in teams.iter().map(|t| ("team", t)).chain([("member", member)]) {
        places.extend(v.by::<Grant>("subject", &s, None, usize::MAX)?.items.into_iter().map(|g| g.scope));
    }
    let mut all = Vec::new();
    for place in places {
        let level = v.level_for(&actor, &place)?;
        if level > Level::None {
            all.push(Reached { place, level });
        }
    }
    all.sort_by_key(|r| std::cmp::Reverse(r.level));
    all.truncate(MOST_PLACES);
    Ok(all)
}
fn of_member(v: &View, m: Member) -> Result<Thing, Fault> {
    let kind = match (m.is_agent(), m.role) {
        (true, _) => Kind::Agents,
        (_, Role::Guest) => Kind::Guests,
        _ => Kind::People,
    };
    let last_used = v.get::<Here>(&m.id)?.map(|h| h.at);
    let reaches = reaches_of(v, &m.id, &[])?;
    let (id, of) = (subject(&m.id), Some(m.id));
    Ok(Thing { id, kind, name: m.name, of, place: None, from: m.created_by, since: None, last_used, reaches })
}
fn of_token(v: &View, t: Token) -> Result<Thing, Fault> {
    let reaches = reaches_of(v, &t.member, &t.caps)?;
    Ok(Thing {
        id: format!("token:{}", t.client()),
        kind: Kind::Tokens,
        name: t.name,
        from: Some(t.member.clone()),
        of: Some(t.member),
        place: None,
        since: (t.created > 0).then_some(t.created),
        last_used: t.last_used,
        reaches,
    })
}
fn things(v: &View, kinds: &[Kind]) -> Result<Vec<Thing>, Fault> {
    let mut all = Vec::new();
    for m in v.list::<Member>(&(), None, usize::MAX)?.items {
        if m.active && m.role != Role::Outsider {
            all.push(of_member(v, m)?);
        }
    }
    if kinds.contains(&Kind::Tokens) {
        let now = v.now();
        for t in v.list::<Token>(&(), None, usize::MAX)?.items {
            let is_good = t.expires.is_none_or(|e| now < e);
            if is_good && t.for_run.is_none() && t.connection.is_none() {
                all.push(of_token(v, t)?);
            }
        }
    }
    for s in &v.service::<Sources>()?.0 {
        all.extend((s.list)(v)?);
    }
    all.retain(|t| kinds.contains(&t.kind));
    Ok(all)
}
/// It as it is now, or nothing if it is gone.
fn now_of(v: &View, id: &str) -> Result<Option<Thing>, Fault> {
    let (prefix, rest) = id.split_once(':').unwrap_or_default();
    match prefix {
        "member" => {
            let m = v.get::<Member>(&rest.to_owned())?.filter(|m| m.active && m.role != Role::Outsider);
            m.map(|m| of_member(v, m)).transpose()
        }
        "token" => v.by::<Token>("client", &(rest,), None, 1)?.items.pop().map(|t| of_token(v, t)).transpose(),
        _ => match v.service::<Sources>()?.0.iter().find(|s| s.prefix == prefix) {
            Some(s) => Ok((s.list)(v)?.into_iter().find(|t| t.id == id)),
            None => Ok(None),
        },
    }
}
/// Ends it, as the system.
fn end(tx: &mut Tx, id: &str, why: Option<String>) -> Result<(), Fault> {
    let (prefix, rest) = id.split_once(':').unwrap_or_default();
    match prefix {
        "member" => match tx.get::<Member>(&rest.to_owned())?.filter(|m| m.active) {
            Some(m) => members::remove(tx, m, why).map(|_| ()),
            None => Ok(()),
        },
        "token" => tokens::revoke(tx, rest),
        _ => {
            let source = tx.service::<Sources>()?.0.iter().find(|s| s.prefix == prefix).map(|s| s.end);
            source.map_or(Ok(()), |end| end(tx, id))
        }
    }
}

// Who answers.

/// The people who could answer for something, seen as the system, and whether that is only the one
/// whose own access it is.
fn could_answer(v: &View, t: &Thing) -> Result<(BTreeSet<String>, bool), Fault> {
    let mut all = BTreeSet::new();
    // For an agent and what is its, whoever sponsors it.
    let whose = t.of.as_ref().map(|m| v.get::<Member>(m)).transpose()?.flatten();
    match whose.as_ref().filter(|m| m.is_agent()).and_then(|m| m.sponsor.clone()) {
        Some(Subject::Member(m)) => drop(all.insert(m)),
        Some(Subject::Team(team)) => all.extend(v.everyone_in(&team)?),
        None => {}
    }
    if let Some(place) = &t.place {
        for g in v.list::<Grant>(&(&place.0,), None, usize::MAX)?.items {
            match g.subject {
                _ if g.level < Level::Manage => {}
                Subject::Member(m) => drop(all.insert(m)),
                Subject::Team(team) => all.extend(v.everyone_in(&team)?),
            }
        }
    }
    let own = whose.filter(|m| !m.is_agent()).map(|m| m.id);
    let is_person = |id: &String| Ok::<_, Fault>(v.get::<Member>(id)?.is_some_and(|m| m.is_active_person()));
    let mut people = BTreeSet::new();
    for id in all {
        if Some(&id) != own.as_ref() && is_person(&id)? {
            people.insert(id);
        }
    }
    if people.is_empty() {
        for role in [Role::Owner, Role::Admin] {
            let key = (u64::from(u8::MAX - rules::access::rank(role)), false);
            people.extend(v.by::<Member>("role", &key, None, usize::MAX)?.items.into_iter().map(|m| m.id));
        }
        let alone = people.len() == 1 && own.as_ref().is_some_and(|o| people.contains(o));
        if !alone && let Some(o) = &own {
            people.remove(o);
        }
        return Ok((people, alone));
    }
    Ok((people, false))
}
/// Whether the actor manages what something is about: the organization, the place it is kept in, or
/// the agent whose it is.
fn manages(v: &View, t: &Thing) -> Result<bool, Fault> {
    if v.level(&Scope::org())? >= Level::Manage {
        return Ok(true);
    }
    if let Some(p) = &t.place {
        return Ok(v.level(p)? >= Level::Manage);
    }
    match &t.of {
        Some(m) if *m != v.actor().member => tokens::answers_for(v, m),
        _ => Ok(false),
    }
}
fn may_answer(v: &View, t: &Thing) -> Result<Result<(), rule::NotTheirs>, Fault> {
    let me = v.actor().member.clone();
    let own = t.of.as_ref() == Some(&me);
    let others = own && v.as_system("only whether there is someone else", |v| Ok(!could_answer(v, t)?.1))?;
    let is_person = me_is_person(v)?;
    Ok(rule::may_answer(rule::Answering { in_person: is_person, manages: manages(v, t)?, own, others }))
}
fn me_is_person(v: &View) -> Result<bool, Fault> {
    Ok(me(v)?.is_some_and(|m| m.is_active_person()))
}

/// Everyone who has something left to answer in a review. For notices.
pub fn waits_for(v: &View, review: &str) -> Result<BTreeSet<String>, Fault> {
    let open = v.by::<Entry>("open", &(review,), None, usize::MAX)?.items;
    Ok(open.into_iter().flat_map(|e| e.reviewers).collect())
}

// The rules for it.

operation!(GetRules: Nothing => Rules, "access.review_rules", "When access is reviewed", "How often access is reviewed, what is reviewed, and what happens to what nobody confirms.");
impl Query for GetRules {
    fn run(v: &View, _: Nothing) -> Result<Rules, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        Ok(v.get::<Rules>(&())?.unwrap_or_default())
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetReviewRulesIn {
    /// Days from one review to the next, up to 730. 0 for none that start by themselves.
    pub every_days: u32,
    /// Days there are to answer, from 1 to 90. 14 if left out.
    #[serde(default)]
    pub days: Option<u32>,
    /// What is reviewed. Everything, if left out.
    #[serde(default)]
    pub kinds: Option<Vec<Kind>>,
    /// Whether what nobody confirms in time ends. If not, administrators see it listed.
    #[serde(default)]
    pub ends: bool,
    /// Why. It is shown with the rule.
    pub reason: String,
}
operation!(SetRules: SetReviewRulesIn => Rules, "access.set_review_rules", "Set when access is reviewed", "Decides how often access is reviewed, what is reviewed, and whether what nobody confirms in time ends. The last owner never loses access that way.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for SetRules {
    fn run(tx: &mut Tx, i: SetReviewRulesIn) -> Result<Rules, Fault> {
        tx.allow(Action::ChangeRules, &Scope::org())?;
        let days = i.days.unwrap_or(14);
        if !(1..=90).contains(&days) {
            return Err(Fault::invalid("Give people from 1 to 90 days to answer."));
        }
        if i.every_days > 730 || (i.every_days > 0 && i.every_days <= days) {
            return Err(Fault::invalid(
                "The next review has to start after the time to answer this one is over, and within 730 days.",
            ));
        }
        let kinds = chosen(i.kinds)?;
        let reason = i.reason.trim().to_owned();
        if reason.is_empty() || reason.chars().count() > 500 {
            return Err(Fault::invalid("Say why, in 500 characters or fewer. It is shown with the rule."));
        }
        let (by, at) = (Some(tx.actor().author()), tx.now());
        let r = Rules { every_days: i.every_days, days, kinds, ends: i.ends, reason, by, at };
        tx.put(&r)?;
        if r.every_days > 0 {
            tx.at(START, &Scope::org(), json!({ "set": at }), at)?;
        }
        tx.emit(&Scope::org(), "organization", &ReviewRulesChanged { every_days: r.every_days, ends: r.ends })?;
        Ok(r)
    }
}
fn chosen(kinds: Option<Vec<Kind>>) -> Result<Vec<Kind>, Fault> {
    let kinds: BTreeSet<Kind> = kinds.unwrap_or_else(|| ALL.into()).into_iter().collect();
    if kinds.is_empty() {
        return Err(Fault::invalid("Choose at least one kind of access to review."));
    }
    Ok(kinds.into_iter().collect())
}

// Starting and ending one.

pub const START: &str = "access.review_start";
pub const DUE: &str = "access.review_due";
const DAY: u64 = 86_400_000;

/// The time for the next review has come.
pub fn on_start(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let Some(r) = tx.get::<Rules>(&())?.filter(|r| r.every_days > 0 && payload["set"] == r.at) else { return Ok(()) };
    let next = tx.now() + u64::from(r.every_days) * DAY;
    tx.at(START, &Scope::org(), payload.clone(), next)?;
    // One that someone started by hand is still open. The next one will come.
    if tx.by::<Review>("open", &(), None, 1)?.items.is_empty() {
        start(tx, r.kinds, r.days, r.ends)?;
    }
    Ok(())
}
fn start(tx: &mut Tx, kinds: Vec<Kind>, days: u32, ends: bool) -> Result<Review, Fault> {
    tx.as_system("everything that gives access is looked through", |tx| {
        let all = things(tx, &kinds)?;
        let r = Review {
            id: tx.new_id(),
            kinds,
            started: tx.now(),
            due: tx.now() + u64::from(days) * DAY,
            over: None,
            by: tx.actor().author(),
            ends,
            total: all.len(),
            kept: 0,
            ended: 0,
            unanswered: 0,
            lapsed: 0,
        };
        for thing in all {
            let (people, alone) = could_answer(tx, &thing)?;
            let reviewers = people.into_iter().collect();
            let review = r.id.clone();
            tx.put(&Entry { review, thing, reviewers, alone, outcome: None, by: None, at: None, why: None })?;
        }
        tx.put(&r)?;
        tx.at(DUE, &Scope::org(), json!({ "review": r.id }), r.due)?;
        tx.emit(&Scope::org(), &r.subject(), &ReviewStarted { review: r.id.clone() })?;
        Ok(r)
    })
}
/// The time to answer is over.
pub fn on_due(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["review"].as_str().unwrap_or_default().to_owned();
    let Some(mut r) = tx.get::<Review>(&id)?.filter(|r| r.over.is_none()) else { return Ok(()) };
    for e in tx.by::<Entry>("open", &(&id,), None, usize::MAX)?.items {
        let last_owner = match e.thing.id.strip_prefix("member:") {
            Some(m) => tx.get::<Member>(&m.to_owned())?.is_some_and(|m| members::is_needed_owner(tx, &m)),
            None => false,
        };
        let gone = now_of(tx, &e.thing.id)?.is_none();
        let outcome = match rule::at_the_end(gone, r.ends, last_owner) {
            rule::AtTheEnd::Answered => Outcome::Gone,
            rule::AtTheEnd::Listed => Outcome::Unanswered,
            rule::AtTheEnd::Ends => {
                end(tx, &e.thing.id, Some("Nobody confirmed it in the access review.".into()))?;
                Outcome::Lapsed
            }
        };
        r.unanswered += usize::from(outcome != Outcome::Gone);
        r.lapsed += usize::from(outcome == Outcome::Lapsed);
        tx.put(&Entry { outcome: Some(outcome), at: Some(tx.now()), ..e })?;
    }
    over(tx, r)
}
fn over(tx: &mut Tx, mut r: Review) -> Result<(), Fault> {
    r.over = Some(tx.now());
    tx.put(&r)?;
    let e = ReviewOver { review: r.id.clone(), unanswered: r.unanswered as u64, lapsed: r.lapsed as u64 };
    tx.emit(&Scope::org(), &r.subject(), &e)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StartReviewIn {
    /// What is reviewed. What the rules say, if left out.
    #[serde(default)]
    pub kinds: Option<Vec<Kind>>,
    /// Days there are to answer, from 1 to 90. What the rules say, if left out.
    #[serde(default)]
    pub days: Option<u32>,
}
operation!(StartReview: StartReviewIn => Review, "access.start_review", "Review access now", "Puts everything that gives access to the people who manage it, to keep or to end. For administrators. What happens to what nobody confirms is said by the rules for reviews.");
impl Command for StartReview {
    fn run(tx: &mut Tx, i: StartReviewIn) -> Result<Review, Fault> {
        tx.allow(Action::ChangeAccess, &Scope::org())?;
        let r = tx.get::<Rules>(&())?.unwrap_or_default();
        let days = i.days.unwrap_or(r.days);
        if !(1..=90).contains(&days) {
            return Err(Fault::invalid("Give people from 1 to 90 days to answer."));
        }
        if !tx.by::<Review>("open", &(), None, 1)?.items.is_empty() {
            return Err(Fault::conflict("A review is open. Finish it first, or wait until its time is over."));
        }
        start(tx, chosen(i.kinds.or(Some(r.kinds)))?, days, r.ends)
    }
}

// Seeing and answering.

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AccessReviewOut")]
pub struct ReviewOut {
    pub review: Review,
    /// How much of it waits for you.
    pub yours: usize,
}
operation!(Reviews: Paging => Page<ReviewOut>, "access.reviews", "Access reviews", "Reviews of who and what has access, newest first: all of them for administrators, and for others those that wait for them.");
impl Query for Reviews {
    fn run(v: &View, i: Paging) -> Result<Page<ReviewOut>, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let admin = v.level(&Scope::org())? >= Level::Manage;
        let me = v.actor().member.clone();
        v.as_system("only counts, and those of others only for administrators", |v| {
            let page = v.by::<Review>("newest", &(), i.after.as_deref(), 50)?;
            let mut items = Vec::new();
            for review in page.items {
                let yours = match review.over {
                    None => v.by::<Entry>("reviewer", &(&me, &review.id), None, usize::MAX)?.items.len(),
                    Some(_) => 0,
                };
                if admin || yours > 0 {
                    items.push(ReviewOut { review, yours });
                }
            }
            Ok(Page { items, next: page.next })
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ReviewShow")]
pub enum Show {
    /// What waits for you.
    #[default]
    Yours,
    /// Everything nobody answered yet. For administrators.
    Open,
    /// Everything, with what was answered. For administrators, and to export for an auditor.
    All,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichReview {
    pub review: String,
    #[serde(default)]
    pub show: Show,
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReviewPage {
    pub review: Review,
    /// What was never used comes first, then what was used longest ago.
    pub entries: Vec<Entry>,
    pub next: Option<String>,
    pub can_manage: bool,
}
operation!(GetReview: WhichReview => ReviewPage, "access.review", "Access review", "One review: what is reviewed, who added it, when it was last used, what it reaches, and what was answered. What is not used comes first. Follow `next` to export all of it.");
impl Query for GetReview {
    fn run(v: &View, i: WhichReview) -> Result<ReviewPage, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let can_manage = v.level(&Scope::org())? >= Level::Manage;
        if i.show != Show::Yours {
            v.require(&Scope::org(), Level::Manage)?;
        }
        let me = v.actor().member.clone();
        let (review, mut page) = v.as_system("what was put to them, or all of it for administrators", |v| {
            let review = v.get::<Review>(&i.review)?.ok_or_else(|| Fault::not_found("such review"))?;
            let after = i.after.as_deref();
            let page = match i.show {
                Show::Yours => v.by::<Entry>("reviewer", &(&me, &i.review), after, 100)?,
                Show::Open => v.by::<Entry>("open", &(&i.review,), after, 100)?,
                Show::All => v.by::<Entry>("used", &(&i.review,), after, 100)?,
            };
            Ok((review, page))
        })?;
        if !can_manage && page.items.is_empty() {
            return Err(Fault::not_found("such review"));
        }
        // Someone who answers for one agent does not learn from it where else things are.
        for e in &mut page.items {
            let mut seen = Vec::new();
            for r in std::mem::take(&mut e.thing.reaches) {
                if r.place == Scope::org() || can_manage || v.level(&r.place)? >= Level::Read {
                    seen.push(r);
                }
            }
            e.thing.reaches = seen;
        }
        Ok(ReviewPage { review, entries: page.items, next: page.next, can_manage })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AnswerReviewIn {
    pub review: String,
    /// The `thing.id` of each entry, 100 at most.
    pub things: Vec<String>,
    /// Whether they keep their access. If not, it ends at once.
    pub keep: bool,
    /// Why. It is kept with the answer, and shown to whoever loses access.
    #[serde(default)]
    pub why: Option<String>,
}
operation!(AnswerReview: AnswerReviewIn => Review, "access.answer_review", "Answer access review", "Confirms that someone or something keeps its access, or ends it at once. Nobody confirms their own access, unless there is no one else.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for AnswerReview {
    fn run(tx: &mut Tx, i: AnswerReviewIn) -> Result<Review, Fault> {
        let why = crate::teams::reason(tx, i.why.as_deref(), false)?;
        let things: BTreeSet<String> = i.things.into_iter().collect();
        if things.is_empty() || things.len() > 100 {
            return Err(Fault::invalid("Answer for 1 to 100 things at once."));
        }
        let find = |tx: &View| {
            tx.as_system("whether they may is decided for each", |v| {
                let r = v.get::<Review>(&i.review)?;
                let mut all = Vec::new();
                for t in &things {
                    all.push(v.get::<Entry>(&(i.review.clone(), t.clone()))?);
                }
                Ok((r, all.into_iter().collect::<Option<Vec<_>>>()))
            })
        };
        let (Some(mut r), Some(entries)) = find(tx)? else { return Err(Fault::not_found("such review")) };
        for e in entries {
            match may_answer(tx, &e.thing)? {
                Ok(()) => {}
                Err(rule::NotTheirs::NeedsManage) => return Err(Fault::not_found("such review")),
                Err(rule::NotTheirs::NeedsPerson) => return Err(Fault::needs_person()),
                Err(rule::NotTheirs::Own) => {
                    return Err(forbidden("Nobody confirms their own access. Someone else who manages it has to."));
                }
            }
            if r.over.is_some() {
                return Err(Fault::conflict("The time for this review is over. Change the access itself instead."));
            }
            if e.outcome.is_some() {
                return Err(Fault::conflict(format!("Someone has answered for {} already.", e.thing.name)));
            }
            let id = e.thing.id.clone();
            if let (false, Some(m)) = (i.keep, id.strip_prefix("member:")) {
                // Ending someone's membership takes what it takes elsewhere.
                members::may_remove(tx, m)?;
            }
            let (by, at) = (tx.actor().author(), tx.now());
            let answered = tx.as_system("decided above", |tx| {
                let now = now_of(tx, &id)?;
                let outcome = match (&now, i.keep) {
                    (None, _) => Outcome::Gone,
                    (Some(_), true) => Outcome::Kept,
                    (Some(_), false) => {
                        end(tx, &id, why.clone())?;
                        Outcome::Ended
                    }
                };
                let thing = now.unwrap_or(e.thing);
                let (outcome, by, at) = (Some(outcome), Some(by), Some(at));
                let e = Entry { thing, outcome, by, at, why: why.clone(), ..e };
                tx.put(&e)?;
                Ok(e)
            })?;
            r.kept += usize::from(matches!(answered.outcome, Some(Outcome::Kept | Outcome::Gone)));
            r.ended += usize::from(answered.outcome == Some(Outcome::Ended));
            // Only those who may know of the thing may read which it was.
            let place = answered.thing.place.or(answered.thing.of.map(|m| Scope::member(&m)));
            let said = ReviewAnswered { review: r.id.clone(), thing: id, kept: i.keep };
            tx.emit(&place.unwrap_or_else(Scope::org), &r.subject(), &said)?;
        }
        tx.as_system("part of an answer that was allowed", |tx| {
            if r.answered() == r.total {
                over(tx, r.clone())
            } else {
                tx.put(&r)
            }
        })?;
        tx.as_system("the review they answered", |v| v.get::<Review>(&i.review))?.ok_or_else(|| Fault::not_found("such review"))
    }
}
