//! By which way what someone is told reaches them: the app, the browser, an email, or a daily
//! summary (NAV-4). What they chose, and what waits to go out.
//!
//! What is dealt with or cleared before it goes out does not go out any more.

use crate::away::{AwayIn, AwayOut, Since};
use crate::model::*;
use jiff::Timestamp;
use jiff::civil::{Time, Weekday};
use jiff::tz::TimeZone;
use kernel::*;
use rules::inbox as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Sends what is due by email. An effect, whose payload is a [`Letter`].
pub const MAIL: &str = "inbox.mail";
/// Rings when something has to go out for a member.
pub const GO: &str = "inbox.go";

/// How long an email waits for more to put in it, and for its reader to see it in the app first.
const GATHER: u64 = 3 * 60_000;
/// How long a browser that was not connected still catches up.
const FRESH: u64 = 10 * 60_000;
/// The most that one email lists. It says how many more there are.
const LISTED: usize = 100;
/// The same for a summary, which says of many that the same happened to them in one line.
const SUMMED: usize = 500;
const DAY: u64 = 24 * 60 * 60_000;
const KINDS: [Kind; 5] = [Kind::Decision, Kind::Request, Kind::Mention, Kind::Outcome, Kind::News];
const SOURCES: [Source; 3] = [Source::Person, Source::Agent, Source::Plumbline];

/// By which ways one sort of thing reaches someone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NoticeRoutes")]
pub struct Routes {
    /// The inbox.
    pub app: bool,
    /// A notification of the browser: of one where Plumbline is open, and of those in `inbox.devices`
    /// also while it is closed.
    pub browser: bool,
    /// An email, a few minutes later unless it was dealt with by then.
    pub email: bool,
    /// The email that sums up each day.
    pub summary: bool,
}
impl From<rule::Routes> for Routes {
    fn from(r: rule::Routes) -> Self {
        Routes { app: r.app, browser: r.browser, email: r.email, summary: r.summary }
    }
}

/// How everything of one kind from one source reaches someone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NoticeRoute")]
pub struct Choice {
    pub kind: Kind,
    pub source: Source,
    pub routes: Routes,
}
/// When the summary goes out, and what is in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SummaryTime {
    /// The hour of the day, from 0 to 23.
    pub hour: u8,
    /// The time zone, such as `America/Argentina/Buenos_Aires`.
    pub zone: String,
    /// Once a week, on Mondays, instead of every day.
    #[serde(default)]
    pub weekly: bool,
    /// It begins with what happened since the one before, as `home.away` shows it. It then goes out
    /// even if nothing else is in it.
    #[serde(default)]
    pub away: bool,
}
impl Default for SummaryTime {
    fn default() -> Self {
        SummaryTime { hour: 8, zone: "UTC".into(), weekly: false, away: false }
    }
}
impl SummaryTime {
    /// The first time after `now`. An hour that the clock skips counts just after the gap.
    fn next(&self, now: u64) -> Option<u64> {
        let zone = TimeZone::get(&self.zone).ok()?;
        let now = Timestamp::from_millisecond(i64::try_from(now).ok()?).ok()?;
        let hour = Time::new(i8::try_from(self.hour).ok()?, 0, 0, 0).ok()?;
        let mut day = zone.to_datetime(now).date();
        // A clock can be moved past midnight, so today and tomorrow may both be over. A Monday is
        // among the days after them.
        for _ in 0..10 {
            let at = zone.to_ambiguous_timestamp(day.to_datetime(hour)).compatible().ok()?;
            if at > now && (!self.weekly || day.weekday() == Weekday::Monday) {
                return u64::try_from(at.as_millisecond()).ok();
            }
            day = day.tomorrow().ok()?;
        }
        None
    }
}

/// What someone chose. Whoever has none chose nothing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Chosen {
    pub member: String,
    /// Only what differs from what it is for everyone to begin with.
    pub routes: Vec<Choice>,
    /// Taking part in something does not follow it.
    pub only_by_hand: bool,
    pub summary: SummaryTime,
}
impl Record for Chosen {
    const TABLE: &'static str = "inbox_chosen";
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}
impl Chosen {
    fn new(member: &str) -> Self {
        Chosen { member: member.into(), routes: vec![], only_by_hand: false, summary: SummaryTime::default() }
    }
    fn of(&self, kind: Kind, source: Source) -> Routes {
        let own = self.routes.iter().find(|c| (c.kind, c.source) == (kind, source));
        own.map_or_else(|| rule::default_routes(kind.into(), source.into()).into(), |c| c.routes)
    }
}
pub(crate) fn chosen(v: &View, member: &str) -> Result<Chosen, Fault> {
    Ok(v.get::<Chosen>(&member.to_owned())?.unwrap_or_else(|| Chosen::new(member)))
}

/// Something that goes out by another way than the inbox.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Out {
    pub member: String,
    pub about: String,
    pub line: Line,
    pub source: Source,
    /// It is in the inbox too, so whoever clears it there has seen it.
    pub app: bool,
    /// The ways it still has to go.
    pub browser: bool,
    pub email: bool,
    pub summary: bool,
    /// They do not want to be disturbed before this time, so no email goes out earlier.
    #[serde(default)]
    pub quiet_until: u64,
}
impl Record for Out {
    const TABLE: &'static str = "inbox_out";
    type Key = (String, u64, String, String);
    fn key(&self) -> Self::Key {
        (self.member.clone(), self.line.seq, self.about.clone(), self.line.what.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![record::index("about", (&self.about, &self.member))]
    }
}
impl Out {
    fn save(&self, tx: &mut Tx) -> Result<(), Fault> {
        if self.browser || self.email || self.summary { tx.put(self) } else { tx.remove(self) }
    }
}

/// When a timer rings for a member. Each is set once and rings for all that came until then.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Going {
    pub member: String,
    pub email: Option<u64>,
    pub summary: Option<u64>,
    /// When what no browser fetched is too old.
    pub stale: Option<u64>,
    /// When the last summary went out.
    #[serde(default)]
    pub last: Option<u64>,
}
impl Record for Going {
    const TABLE: &'static str = "inbox_going";
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
}
fn going(v: &View, member: &str) -> Result<Going, Fault> {
    let none = || Going { member: member.into(), email: None, summary: None, stale: None, last: None };
    Ok(v.get::<Going>(&member.to_owned())?.unwrap_or_else(none))
}
fn timer(tx: &mut Tx, member: &str, due: u64) -> Result<u64, Fault> {
    tx.at(GO, &Scope::member(member), json!({ "member": member }), due)?;
    Ok(due)
}

/// Puts a line on its way, and says by which routes it goes. In someone's quiet time it goes to
/// their inbox, and nothing calls them to it: an email waits, and the browser is left out.
pub(crate) fn send(
    tx: &mut Tx,
    member: &str,
    about: &str,
    line: &Line,
    source: Source,
    quiet_until: u64,
) -> Result<Routes, Fault> {
    let mut by = chosen(tx, member)?.of(line.kind, source);
    by.browser &= quiet_until <= tx.now();
    // They were called to this question once, and one answer is enough for all who ask it. Their inbox
    // has each of them.
    if line.kind == Kind::Decision && by.app && crate::ops::asked_already(tx, member, about)? {
        by = Routes { app: true, browser: false, email: false, summary: false };
    }
    let Routes { app, browser, email, summary } = by;
    // An agent has no browser and no mailbox.
    let is_person = tx.get::<Member>(&member.to_owned())?.is_some_and(|m| m.is_active_person());
    if !(is_person && (browser || email || summary)) {
        return Ok(by);
    }
    // Someone may be told the same twice, as one of a team and by name.
    let (line, to) = (line.clone(), member.to_owned());
    let out = Out { member: to, about: about.into(), line, source, app, browser, email, summary, quiet_until };
    // One thing makes a phone ring once, however many reasons there are to tell of it.
    let again = tx.get::<Out>(&out.key())?.is_some();
    tx.put(&out)?;
    let (now, old) = (tx.now(), going(tx, member)?);
    let mut g = old.clone();
    let due = now.saturating_add(GATHER).max(quiet_until);
    if email && g.email.is_none_or(|at| at > due) {
        g.email = Some(timer(tx, member, due)?);
    }
    if browser && !again {
        crate::device::alert(tx, &out)?;
    }
    if browser && g.stale.is_none() {
        g.stale = Some(timer(tx, member, now.saturating_add(FRESH))?);
    }
    if summary && g.summary.is_none() {
        g.summary = chosen(tx, member)?.summary.next(now).map(|at| timer(tx, member, at)).transpose()?;
    }
    if g != old {
        tx.put(&g)?;
    }
    Ok(by)
}

/// Whether something of one event is on its way to someone already.
pub(crate) fn is_sent(v: &View, member: &str, about: &str, seq: u64) -> Result<bool, Fault> {
    Ok(!v.list::<Out>(&(member, seq, about), None, 1)?.items.is_empty())
}

/// Takes back what is on its way about an object, for one member or everyone.
pub(crate) fn take_back(
    tx: &mut Tx,
    about: &str,
    who: Option<&str>,
    which: impl Fn(&Out) -> bool,
) -> Result<(), Fault> {
    let all = match who {
        Some(m) => tx.by::<Out>("about", &(about, m), None, usize::MAX)?.items,
        None => tx.by::<Out>("about", &(about,), None, usize::MAX)?.items,
    };
    all.iter().filter(|o| which(o)).try_for_each(|o| tx.remove(o))
}

/// What an email is made from. No text that people wrote, so titles are read when it is written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Letter {
    pub member: String,
    /// The daily summary. Otherwise it is about what just happened.
    pub summary: bool,
    /// Newest first.
    pub lines: Vec<(String, Line)>,
    /// How many there are besides these.
    pub more: usize,
    /// It covers a week instead of a day.
    #[serde(default)]
    pub weekly: bool,
    /// It begins with what happened after this time.
    #[serde(default)]
    pub since: Option<u64>,
}

/// Sends what is due for a member.
pub fn go(tx: &mut Tx, which: &Value) -> Result<(), Fault> {
    let member = which["member"].as_str().unwrap_or_default().to_owned();
    let (now, mut g) = (tx.now(), going(tx, &member)?);
    let is_due = |at: &mut Option<u64>| at.is_some_and(|t| t <= now) && at.take().is_some();
    let (email, summary, stale) = (is_due(&mut g.email), is_due(&mut g.summary), is_due(&mut g.stale));
    if !(email || summary || stale) {
        return Ok(());
    }
    let c = chosen(tx, &member)?;
    let all = tx.list::<Out>(&(&member,), None, usize::MAX)?.items;
    let period = if c.summary.weekly { 7 * DAY } else { DAY };
    // Two days more than a period can be, for whoever just changed when it comes.
    let last = g.last.filter(|l| now.saturating_sub(*l) <= period + 2 * DAY);
    let since = (summary && c.summary.away).then(|| last.unwrap_or(now.saturating_sub(period)));
    for (is_summary, due) in [(false, email), (true, summary)] {
        let mut lines: Vec<_> = all
            .iter()
            .filter(|o| due && if is_summary { o.summary } else { o.email && o.quiet_until <= now })
            // They may have chosen otherwise since.
            .filter(|o| {
                let now = c.of(o.line.kind, o.source);
                if is_summary { now.summary } else { now.email }
            })
            .map(|o| (o.about.clone(), o.line.clone()))
            .rev()
            .collect();
        let since = since.filter(|_| is_summary);
        if !lines.is_empty() || since.is_some() {
            let most = if is_summary { SUMMED } else { LISTED };
            let more = lines.len().saturating_sub(most);
            lines.truncate(most);
            let letter = Letter {
                member: member.clone(),
                summary: is_summary,
                lines,
                more,
                weekly: is_summary && c.summary.weekly,
                since,
            };
            tx.effect(MAIL, &Scope::member(&member), serde_json::to_value(letter)?, now)?;
        }
    }
    let (mut next, mut later): (Option<u64>, Option<u64>) = (None, None);
    for mut o in all {
        let before = o.clone();
        if o.email && email {
            o.email = o.quiet_until > now;
            later = if o.email { Some(later.map_or(o.quiet_until, |l| l.min(o.quiet_until))) } else { later };
        }
        o.summary &= !summary;
        if o.browser && stale {
            let until = o.line.at.saturating_add(FRESH);
            o.browser = until > now;
            next = if o.browser { Some(next.map_or(until, |n| n.min(until))) } else { next };
        }
        if o != before {
            o.save(tx)?;
        }
    }
    if let Some(at) = later {
        g.email = Some(timer(tx, &member, at)?);
    }
    if let Some(at) = next {
        g.stale = Some(timer(tx, &member, at)?);
    }
    if summary {
        g.last = Some(now);
        let is_person = tx.get::<Member>(&member)?.is_some_and(|m| m.is_active_person());
        if c.summary.away && is_person {
            g.summary = c.summary.next(now).map(|at| timer(tx, &member, at)).transpose()?;
        }
    }
    tx.put(&g)
}

/// One object in an email, and what happened to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Paragraph {
    pub about: String,
    pub title: Option<String>,
    /// Newest first: what happened, and how often.
    pub what: Vec<(String, u64)>,
    /// It waits for them to do something.
    pub waits: bool,
    /// They are told because it is theirs or because they were meant, and not only because they follow it.
    pub theirs: bool,
    /// So many more questions in their inbox ask the same.
    pub same: usize,
}
/// What an email says, for the account it goes to.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    /// Nobody can be written to without one.
    pub account: Option<String>,
    pub summary: bool,
    pub about: Vec<Paragraph>,
    pub more: usize,
    pub weekly: bool,
    /// What happened without them, if they want that and anything did.
    pub away: Option<AwayOut>,
    /// What everyone who is named in `away` is called.
    pub names: BTreeMap<String, String>,
    /// How many things in their inbox wait for them, in this email or not.
    pub waiting: usize,
}
/// Writes an email with what its reader can read now. Nothing if there is nothing left to say
/// (G8).
pub fn write(engine: &Engine, realm: &str, letter: &Value, now: u64) -> Result<Option<Written>, Fault> {
    let letter: Letter = serde_json::from_value(letter.clone())?;
    let reader = Actor::member(&letter.member, "system");
    let (written, _) = engine.look(realm, reader, now, |v| {
        let member = v.get::<Member>(&letter.member)?.filter(Member::is_active_person);
        let Some(member) = member else { return Ok(None) };
        let mut about: Vec<Paragraph> = Vec::new();
        for (object, line) in &letter.lines {
            if v.level(&line.place)? < Level::Read {
                continue;
            }
            let known = match about.iter().position(|p| p.about == *object) {
                Some(i) => i,
                None => {
                    let title = (v.service::<crate::Sources>()?.title)(v, object)?;
                    let same = match line.kind {
                        Kind::Decision => crate::ops::same_open(v, &letter.member, object)?,
                        _ => 0,
                    };
                    let (about_it, what) = (object.clone(), vec![]);
                    about.push(Paragraph { about: about_it, title, what, waits: false, theirs: false, same });
                    about.len() - 1
                }
            };
            about[known].waits |= line.waits_for.is_some();
            about[known].theirs |= !matches!(line.why, Why::Follows(_));
            let what = &mut about[known].what;
            match what.iter_mut().find(|(w, _)| *w == line.what) {
                Some((_, times)) => *times += 1,
                None => what.push((line.what.clone(), 1)),
            }
        }
        let away = letter.since.map(|since| <Since as Query>::run(v, AwayIn { since: Some(since), whole: None }));
        let away = away.transpose()?.filter(|a| !a.is_empty());
        let mut names = BTreeMap::new();
        for a in away.iter().flat_map(AwayOut::authors) {
            if let Some(m) = v.get::<Member>(&a.member)? {
                names.insert(m.id, m.name);
            }
        }
        Ok((!about.is_empty() || away.is_some()).then_some(Written {
            account: member.account,
            summary: letter.summary,
            about,
            more: letter.more,
            weekly: letter.weekly,
            away,
            names,
            waiting: <crate::ops::Count as Query>::run(v, crate::ops::Nothing {})?.waiting_rows,
        }))
    })?;
    Ok(written)
}

fn me(v: &View) -> Result<String, Fault> {
    let me = v.actor().member.clone();
    if me.is_empty() { Err(Fault::refuse(kernel::op::RefusalCode::SignIn, "Sign in to do this.")) } else { Ok(me) }
}

/// One row of what someone can choose.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RouteShown {
    pub kind: Kind,
    pub source: Source,
    pub routes: Routes,
    /// You chose it. Otherwise it is as it is for everyone to begin with.
    pub chosen: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct InboxSettings {
    /// One for each kind and source.
    pub routes: Vec<RouteShown>,
    /// Taking part in something follows it.
    pub follow_by_taking_part: bool,
    pub summary: SummaryTime,
    /// When the next summary goes out, in milliseconds since 1970. Absent if there is nothing in it yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_summary: Option<u64>,
}
fn settings(v: &View, member: &str) -> Result<InboxSettings, Fault> {
    let c = chosen(v, member)?;
    let all = KINDS.iter().flat_map(|k| SOURCES.iter().map(move |s| (*k, *s)));
    let routes = all.map(|(kind, source)| RouteShown {
        kind,
        source,
        routes: c.of(kind, source),
        chosen: c.routes.iter().any(|c| (c.kind, c.source) == (kind, source)),
    });
    Ok(InboxSettings {
        routes: routes.collect(),
        follow_by_taking_part: !c.only_by_hand,
        next_summary: going(v, member)?.summary,
        summary: c.summary,
    })
}

operation!(Get: crate::ops::Nothing => InboxSettings, "inbox.settings", "Notification settings", "What reaches you in the app, in the browser, by email and in the daily summary, for each kind of thing and whoever caused it.");
impl Query for Get {
    fn run(v: &View, _: crate::ops::Nothing) -> Result<InboxSettings, Fault> {
        settings(v, &me(v)?)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ChooseIn {
    /// The ways to change. Those left out stay as they are.
    #[serde(default)]
    pub routes: Vec<Choice>,
    /// Forget every way chosen before, and then change `routes`.
    #[serde(default)]
    pub reset: bool,
    /// Whether taking part in something follows it from now on.
    #[serde(default)]
    pub follow_by_taking_part: Option<bool>,
    /// When the summary goes out, and what is in it.
    #[serde(default)]
    pub summary: Option<SummaryTime>,
}
operation!(Choose: ChooseIn => InboxSettings, "inbox.choose", "Change notification settings", "Chooses what reaches you in the app, in the browser, by email and in the summary, when that summary is sent and whether it begins with what happened while you were away, and whether taking part in something follows it.");
impl Command for Choose {
    fn run(tx: &mut Tx, i: ChooseIn) -> Result<InboxSettings, Fault> {
        let me = me(tx)?;
        let mut c = chosen(tx, &me)?;
        if i.reset {
            c.routes.clear();
        }
        for new in i.routes {
            c.routes.retain(|c| (c.kind, c.source) != (new.kind, new.source));
            if c.of(new.kind, new.source) != new.routes {
                c.routes.push(new);
            }
        }
        if let Some(on) = i.follow_by_taking_part {
            c.only_by_hand = !on;
        }
        if let Some(at) = i.summary.filter(|s| *s != c.summary) {
            if at.hour > 23 {
                return Err(Fault::invalid("Choose an hour from 0 to 23."));
            }
            let Some(next) = at.next(tx.now()) else {
                return Err(Fault::invalid("There is no time zone with this name. Give one such as Europe/Madrid."));
            };
            // What is waiting already goes out at the new time.
            let waits = tx.list::<Out>(&(&me,), None, usize::MAX)?.items.iter().any(|o| o.summary);
            let mut g = going(tx, &me)?;
            // The time was set only for what happened without them, which they no longer want.
            let only_away = c.summary.away && !waits;
            let goes = at.away || (g.summary.is_some() && !only_away);
            g.summary = if goes { Some(timer(tx, &me, next)?) } else { None };
            tx.put(&g)?;
            c.summary = at;
        }
        tx.put(&c)?;
        tx.emit(&Scope::member(&me), &subject(&me), &SettingsChanged { member: me.clone() })?;
        settings(tx, &me)
    }
}

/// Something new for a notification of the browser.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "InboxArrival")]
pub struct Arrival {
    /// The object, such as `pull:12`.
    pub about: String,
    /// What the object is called now.
    pub title: Option<String>,
    /// What happened, in one sentence.
    pub what: String,
    pub kind: Kind,
    /// Whoever did it. Absent if Plumbline did it by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    /// The position of the log at which it happened.
    pub seq: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ArrivedIn {
    /// `seen` from the last time. Left out at first, which returns nothing but `seen`.
    #[serde(default)]
    pub after: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Arrived {
    /// Oldest first, from the last ten minutes at most.
    pub items: Vec<Arrival>,
    pub seen: u64,
}
operation!(Fetch: ArrivedIn => Arrived, "inbox.arrived", "What just arrived", "What arrived since the last time that you chose to be shown by your browser. For a program that shows it at once.");
impl Query for Fetch {
    fn run(v: &View, i: ArrivedIn) -> Result<Arrived, Fault> {
        let me = me(v)?;
        let seen = crate::ops::seen(v)?;
        let mut items = Vec::new();
        if let Some(after) = i.after {
            let oldest = v.now().saturating_sub(FRESH);
            for o in v.list::<Out>(&(&me,), None, usize::MAX)?.items {
                let new = o.browser && o.line.seq > after && o.line.at >= oldest;
                if !new || v.level(&o.line.place)? < Level::Read {
                    continue;
                }
                let title = (v.service::<crate::Sources>()?.title)(v, &o.about)?;
                let Line { what, kind, by, seq, .. } = o.line;
                items.push(Arrival { about: o.about, title, what, kind, by, seq });
            }
        }
        Ok(Arrived { items, seen })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn at(text: &str) -> u64 {
        u64::try_from(text.parse::<Timestamp>().unwrap().as_millisecond()).unwrap()
    }

    /// The hour is that of the clock on the wall, also when the clocks change.
    #[test]
    fn a_summary_goes_out_at_the_same_hour_every_day() {
        let s = |hour, zone: &str| SummaryTime { hour, zone: zone.into(), ..SummaryTime::default() };
        let baires = s(8, "America/Argentina/Buenos_Aires");
        assert_eq!(baires.next(at("2026-12-23T10:59:59Z")), Some(at("2026-12-23T11:00:00Z")));
        assert_eq!(baires.next(at("2026-12-23T11:00:00Z")), Some(at("2026-12-24T11:00:00Z")));
        let berlin = s(8, "Europe/Berlin");
        assert_eq!(berlin.next(at("2026-03-28T07:00:00Z")), Some(at("2026-03-29T06:00:00Z")));
        // 02:00 is skipped that night.
        assert_eq!(s(2, "Europe/Berlin").next(at("2026-03-28T12:00:00Z")), Some(at("2026-03-29T01:00:00Z")));
        assert_eq!(s(8, "Nowhere/Else").next(0), None);
    }
}
