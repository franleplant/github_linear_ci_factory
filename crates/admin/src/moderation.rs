//! Keeping order in public repositories, forms and shared channels (ADM-13). What each decision
//! means is in [`kernel::moderation`], which holds it everywhere. Here is how people make them, and
//! how anyone reports what should not be there.

use kernel::access::Member;
use kernel::moderation::{Block, Hidden, HiddenAs, InvitedOnly, Lock};
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const HOUR: u64 = 3_600_000;
const DAY: u64 = 24 * HOUR;
const OVER: &str = "moderation.over";
/// Reports by people who are not signed in, in an hour, for the whole organization.
const UNSIGNED: usize = 60;

type HideOrShow = fn(&mut Tx, subject: &str, Option<Hidden>) -> Result<Option<()>, Fault>;
/// What the app knows about content that can be reported, hidden or locked.
pub struct Contents {
    /// Where it is. None if there is no such thing, or whoever asks cannot see it.
    pub place: fn(&View, subject: &str) -> Result<Option<Scope>, Fault>,
    /// Hides it, or shows it again. The app checks nothing. None if this kind of thing cannot be.
    pub hide: HideOrShow,
}
fn place_of(v: &View, on: &str) -> Result<Scope, Fault> {
    (v.service::<Contents>()?.place)(v, on)?.ok_or_else(|| Fault::not_found("such thing"))
}

/// Something that someone says should not be there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Report {
    pub id: String,
    /// What it is about, such as `message:k3f9`.
    pub on: String,
    pub place: Scope,
    pub why: HiddenAs,
    /// In their own words.
    pub text: String,
    pub origin: Origin,
    /// Empty if they were not signed in.
    pub by: Author,
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settled: Option<Settled>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ReportSettled")]
pub struct Settled {
    pub by: Author,
    pub at: u64,
    /// Something was done about it. If not, it was found to be fine.
    pub acted: bool,
}
impl Record for Report {
    const TABLE: &'static str = "report";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let newest = u64::MAX - self.at;
        let mut all = vec![
            index("all", (self.settled.is_some(), newest)),
            index("place", (&self.place.0, self.settled.is_some(), newest)),
        ];
        if self.settled.is_none() {
            all.push(index("on", (&self.on, &self.by.member)));
        }
        if self.by.member.is_empty() {
            all.push(index("unsigned", (newest,)));
        }
        all
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {
        $(#[derive(Serialize, JsonSchema)]
        pub struct $name { $(pub $f: $t),* }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
        })+
        fn all_events(r: Registry) -> Registry {
            r$(.event::<$name>())+
        }
    };
}
events! {
    ModerationBlocked "moderation.blocked" "Someone may only read at a place, or in the whole organization." { place: Scope }
    ModerationUnblocked "moderation.unblocked" "Someone may take part again." { place: Scope }
    ModerationLimited "moderation.limited" "Only some may take part at a place for a while, or everyone may again." { place: Scope, until: Option<u64> }
    ModerationLocked "moderation.locked" "A conversation was locked, or opened again." { on: String, locked: bool }
    ModerationHidden "moderation.hidden" "Content was hidden, or is shown again." { on: String, hidden: bool }
    ModerationReported "moderation.reported" "Someone reported content." { report: String, on: String }
    ModerationSettled "moderation.settled" "Someone looked at a report and closed it." { report: String, acted: bool }
}
pub(crate) fn register(r: Registry) -> Registry {
    all_events(r)
        .query::<Get>()
        .query::<Reports>()
        .command::<BlockThem>()
        .command::<Unblock>()
        .command::<Restrict>()
        .command::<EndRestriction>()
        .command::<LockIt>()
        .command::<Unlock>()
        .command::<Hide>()
        .command::<Show>()
        .command::<ReportIt>()
        .command::<Settle>()
        .timer(OVER, over)
}
/// Ends what was only for a while. If someone made it longer since, that has a timer of its own.
fn over(tx: &mut Tx, p: &Value) -> Result<(), Fault> {
    let place = Scope(p["place"].as_str().unwrap_or_default().to_owned());
    match p["whom"].as_str() {
        Some(whom) => match tx.get::<Block>(&(place.0, whom.to_owned()))? {
            Some(b) if b.until.is_some_and(|u| u <= tx.now()) => lift(tx, &b),
            _ => Ok(()),
        },
        None => match tx.get::<InvitedOnly>(&place.0)? {
            Some(l) if l.until <= tx.now() => open(tx, &l),
            _ => Ok(()),
        },
    }
}
fn lift(tx: &mut Tx, b: &Block) -> Result<(), Fault> {
    tx.remove(b)?;
    tx.emit(&b.place, &about(&b.place), &ModerationUnblocked { place: b.place.clone() })
}
fn open(tx: &mut Tx, l: &InvitedOnly) -> Result<(), Fault> {
    tx.remove(l)?;
    tx.emit(&l.place, &about(&l.place), &ModerationLimited { place: l.place.clone(), until: None })
}
fn about(place: &Scope) -> String {
    format!("moderation:{}", place.0)
}
fn manages(v: &View, place: &Scope) -> Result<(), Fault> {
    v.allow(Action::ChangeAccess, place)
}
fn reason(text: &str) -> Result<String, Fault> {
    let text = text.trim();
    if text.is_empty() || text.len() > 2000 {
        return Err(Fault::invalid("Say why, in up to 2,000 characters, for others who manage this place."));
    }
    Ok(text.to_owned())
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModerationIn")]
pub struct GetIn {
    /// Such as `repo:site`, `team:core` or `channel:k3f9`. The whole organization, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
    /// One thing there, such as `pull:12`, to learn whether its conversation is locked.
    #[serde(default)]
    pub on: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModerationNow")]
pub struct GetOut {
    /// For now not everyone may take part here.
    pub limited: Option<InvitedOnly>,
    pub locked: Option<Lock>,
    /// Who may only read here. Only for those who manage the place.
    pub blocked: Vec<Block>,
    /// How many reports nobody has looked at yet. Only for those who manage the place.
    pub reports: usize,
    /// Whether you can change these things.
    pub yours: bool,
}
operation!(Get: GetIn => GetOut, "moderation.get", "Who may take part", "Whether a place is limited or a conversation in it is locked, and, for those who manage it, who is blocked.");
impl Query for Get {
    fn run(v: &View, i: GetIn) -> Result<GetOut, Fault> {
        let place = match (&i.on, i.place) {
            (Some(on), None) => place_of(v, on)?,
            (_, place) => place.unwrap_or_else(Scope::org),
        };
        v.require(&place, Level::Read)?;
        let yours = v.level(&place)? >= Level::Manage;
        let org = Scope::org();
        // What was decided for the whole organization holds here too, and whoever it holds back
        // may know, in the organization or not.
        let limited = v.as_system("whoever is held back may know until when", |v| {
            Ok(v.get::<InvitedOnly>(&org.0)?.or(v.get::<InvitedOnly>(&place.0)?))
        })?;
        let locked = i.on.map(|on| v.get::<Lock>(&on)).transpose()?.flatten().filter(|l| l.place == place);
        let (mut blocked, mut reports) = (vec![], 0);
        if yours {
            blocked = v.list::<Block>(&(&place.0,), None, usize::MAX)?.items;
            if place != org {
                blocked.extend(v.list::<Block>(&(&org.0,), None, usize::MAX)?.items);
            }
            reports = v.by::<Report>("place", &(&place.0, false), None, 1000)?.items.len();
        }
        let limited = limited.map(|l| if yours { l } else { InvitedOnly { reason: String::new(), ..l } });
        let locked = locked.map(|l| if yours { l } else { Lock { reason: String::new(), ..l } });
        Ok(GetOut { limited, locked, blocked, reports, yours })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BlockIn {
    /// Such as `repo:site`, `team:core` or `channel:k3f9`. The whole organization, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
    /// A member's identifier, or `email:` and an address that wrote to a team's form.
    pub whom: String,
    /// For how many days. Until someone lifts it, if left out.
    #[serde(default)]
    pub days: Option<u32>,
    /// For others who manage the place. Whoever is blocked does not see it.
    pub reason: String,
}
operation!(BlockThem: BlockIn => Block, "moderation.block", "Block", "Lets someone only read at a place, or in the whole organization. They can no longer comment, open anything or push, and neither can their agents. For those who manage the place. Nobody can block someone who manages it too.");
impl Command for BlockThem {
    fn run(tx: &mut Tx, i: BlockIn) -> Result<Block, Fault> {
        let place = i.place.unwrap_or_else(Scope::org);
        manages(tx, &place)?;
        let reason = reason(&i.reason)?;
        if i.days.is_some_and(|d| d == 0 || d > 3650) {
            return Err(Fault::invalid("Block someone for 1 to 3,650 days, or leave the days out."));
        }
        let whom = match i.whom.strip_prefix("email:") {
            Some(address) => {
                let address = address.trim().to_lowercase();
                if !address.contains('@') || address.len() > 254 {
                    return Err(Fault::invalid("Write email: and the address, such as email:someone@example.com."));
                }
                format!("email:{address}")
            }
            None => {
                let m = tx.as_system("someone who took part here may be known to nobody else", |tx| {
                    tx.get::<Member>(&i.whom)
                })?;
                let m = m.ok_or_else(|| Fault::not_found("such member"))?;
                if !rules::moderation::may_block(tx.level(&place)?, tx.unblocked(&m.id, &place)?) {
                    return Err(Fault::refuse(
                        RefusalCode::Forbidden,
                        "They manage this place too, so nobody can block them here. An owner can change their role first.",
                    ));
                }
                m.id
            }
        };
        let until = i.days.map(|d| tx.now() + u64::from(d) * DAY);
        let b = Block { place, whom, by: tx.actor().author(), at: tx.now(), until, reason };
        tx.put(&b)?;
        if let Some(until) = until {
            tx.at(OVER, &b.place, json!({ "place": b.place, "whom": b.whom }), until)?;
        }
        tx.emit(&b.place, &about(&b.place), &ModerationBlocked { place: b.place.clone() })?;
        Ok(b)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UnblockIn {
    #[serde(default)]
    pub place: Option<Scope>,
    pub whom: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModerationDone")]
pub struct Done {}
operation!(Unblock: UnblockIn => Done, "moderation.unblock", "Unblock", "Lets someone take part again.");
impl Command for Unblock {
    fn run(tx: &mut Tx, i: UnblockIn) -> Result<Done, Fault> {
        let place = i.place.unwrap_or_else(Scope::org);
        manages(tx, &place)?;
        let b = tx.get::<Block>(&(place.0, i.whom))?.ok_or_else(|| Fault::not_found("such block"))?;
        lift(tx, &b)?;
        Ok(Done {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RestrictIn {
    /// Such as `repo:site` or `channel:k3f9`. The whole organization, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
    /// For how many hours, up to 720.
    pub hours: u32,
    /// Guests cannot take part either, and with them those from another organization who share a
    /// channel. If not, it only holds those who see the place because it is public.
    #[serde(default)]
    pub only_members: bool,
    pub reason: String,
}
operation!(Restrict: RestrictIn => InvitedOnly, "moderation.limit", "Limit who can take part", "For some hours, lets only those who are invited to a place take part, or only members. Everyone else can still read. For those who manage it.");
impl Command for Restrict {
    fn run(tx: &mut Tx, i: RestrictIn) -> Result<InvitedOnly, Fault> {
        let place = i.place.unwrap_or_else(Scope::org);
        manages(tx, &place)?;
        if i.hours == 0 || i.hours > 720 {
            return Err(Fault::invalid("Limit a place for 1 to 720 hours, which is 30 days."));
        }
        let until = tx.now() + u64::from(i.hours) * HOUR;
        let (by, at, only_members) = (tx.actor().author(), tx.now(), i.only_members);
        let l = InvitedOnly { place, by, at, until, only_members, reason: reason(&i.reason)? };
        tx.put(&l)?;
        tx.at(OVER, &l.place, json!({ "place": l.place }), until)?;
        tx.emit(&l.place, &about(&l.place), &ModerationLimited { place: l.place.clone(), until: Some(until) })?;
        Ok(l)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModerationPlaceIn")]
pub struct WhichPlace {
    #[serde(default)]
    pub place: Option<Scope>,
}
operation!(EndRestriction: WhichPlace => Done, "moderation.end_limit", "Let everyone take part again", "Ends a limit on who can take part before its time.");
impl Command for EndRestriction {
    fn run(tx: &mut Tx, i: WhichPlace) -> Result<Done, Fault> {
        let place = i.place.unwrap_or_else(Scope::org);
        manages(tx, &place)?;
        let l = tx.get::<InvitedOnly>(&place.0)?.ok_or_else(|| Fault::not_found("such limit"))?;
        open(tx, &l)?;
        Ok(Done {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LockIn {
    /// What the conversation is about, such as `pull:12`, `ticket:k3f9`, or `thread:` and the
    /// identifier of the message it began with.
    pub on: String,
    pub reason: String,
}
operation!(LockIt: LockIn => Lock, "moderation.lock", "Lock conversation", "Lets only those who can write at the place go on with a conversation. Everyone else can still read it. For those who manage the place.");
impl Command for LockIt {
    fn run(tx: &mut Tx, i: LockIn) -> Result<Lock, Fault> {
        let place = place_of(tx, &i.on)?;
        manages(tx, &place)?;
        let l = Lock { place, on: i.on, by: tx.actor().author(), at: tx.now(), reason: reason(&i.reason)? };
        tx.put(&l)?;
        tx.emit(&l.place, &l.on, &ModerationLocked { on: l.on.clone(), locked: true })?;
        Ok(l)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModerationOnIn")]
pub struct Which {
    /// Such as `pull:12` or `message:k3f9`.
    pub on: String,
}
operation!(Unlock: Which => Done, "moderation.unlock", "Unlock conversation", "Lets everyone who can see a conversation go on with it.");
impl Command for Unlock {
    fn run(tx: &mut Tx, i: Which) -> Result<Done, Fault> {
        let l = tx.get::<Lock>(&i.on)?.ok_or_else(|| Fault::not_found("such lock"))?;
        manages(tx, &l.place)?;
        tx.remove(&l)?;
        tx.emit(&l.place, &l.on, &ModerationLocked { on: l.on.clone(), locked: false })?;
        Ok(Done {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HideIn {
    /// A message, comment, ticket or pull request, such as `message:k3f9`.
    pub on: String,
    pub why: HiddenAs,
}
operation!(Hide: HideIn => Done, "moderation.hide", "Hide", "Takes what a message, ticket or pull request says out of sight for everyone but whoever wrote it and those who manage the place. It can be shown again. To remove a message for good, use chat.delete.");
impl Command for Hide {
    fn run(tx: &mut Tx, i: HideIn) -> Result<Done, Fault> {
        let h = Hidden { by: tx.actor().author(), at: tx.now(), why: i.why };
        hide(tx, &i.on, Some(h))
    }
}
operation!(Show: Which => Done, "moderation.show", "Show again", "Shows content again that was hidden.");
impl Command for Show {
    fn run(tx: &mut Tx, i: Which) -> Result<Done, Fault> {
        hide(tx, &i.on, None)
    }
}
fn hide(tx: &mut Tx, on: &str, h: Option<Hidden>) -> Result<Done, Fault> {
    let place = place_of(tx, on)?;
    manages(tx, &place)?;
    let hidden = h.is_some();
    let done = (tx.service::<Contents>()?.hide)(tx, on, h)?;
    if done.is_none() {
        return Err(Fault::invalid("Only messages, comments, tickets and pull requests can be hidden."));
    }
    tx.emit(&place, on, &ModerationHidden { on: on.to_owned(), hidden })?;
    Ok(Done {})
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReportIn {
    /// Such as `message:k3f9`, `ticket:k3f9` or `pull:12`.
    pub on: String,
    pub why: HiddenAs,
    /// What is wrong with it, in your own words.
    #[serde(default)]
    pub text: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Reported {
    /// How many reports about this nobody has looked at yet, with yours.
    pub reports: usize,
}
operation!(ReportIt: ReportIn => Reported, "moderation.report", "Report", "Tells those who manage a place that something there should not be. Anyone who can see it can report it, without signing in too. Whoever wrote it is not told.");
impl Command for ReportIt {
    fn run(tx: &mut Tx, i: ReportIn) -> Result<Reported, Fault> {
        let place = place_of(tx, &i.on)?;
        let text = i.text.trim().to_owned();
        if text.len() > 2000 {
            return Err(Fault::invalid("Say it in up to 2,000 characters."));
        }
        let by = tx.actor().author();
        // Whoever is not signed in is not counted one by one, so all of them are together.
        tx.as_system("anyone may report what they can see", |tx| {
            if by.member.is_empty() {
                let since = u64::MAX - tx.now();
                let lately = tx.by::<Report>("unsigned", &(), None, UNSIGNED)?.items;
                if lately.len() == UNSIGNED && lately.last().is_some_and(|r| u64::MAX - r.at <= since + HOUR) {
                    return Err(Fault::conflict(
                        "There were very many reports in the past hour. Sign in to send yours, or try later.",
                    ));
                }
            } else if let Some(mut mine) = tx.by::<Report>("on", &(&i.on, &by.member), None, 1)?.items.pop() {
                // Saying it again changes what they said, and does not add to the pile.
                mine.origin = tx.origin(&place, &[&text], Some(&mine.origin))?;
                (mine.why, mine.text) = (i.why, text);
                tx.put(&mine)?;
                return Ok(());
            }
            let r = Report {
                id: tx.new_id(),
                on: i.on.clone(),
                origin: tx.origin(&place, &[&text], None)?,
                place: place.clone(),
                why: i.why,
                text,
                by,
                at: tx.now(),
                settled: None,
            };
            tx.put(&r)?;
            tx.emit(&place, &format!("report:{}", r.id), &ModerationReported { report: r.id.clone(), on: i.on.clone() })
        })?;
        let reports = tx.as_system("only how many", |tx| tx.by::<Report>("on", &(&i.on,), None, 1000))?.items.len();
        Ok(Reported { reports })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReportsIn {
    /// Only about this place. Everything you manage, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
    /// Those that someone already looked at.
    #[serde(default)]
    pub settled: bool,
    #[serde(default)]
    pub after: Option<String>,
}
operation!(Reports: ReportsIn => Page<Report>, "moderation.reports", "Reports", "What people reported at the places you manage, the latest first.");
impl Query for Reports {
    fn run(v: &View, i: ReportsIn) -> Result<Page<Report>, Fault> {
        const EACH: usize = 50;
        let mut page = match &i.place {
            Some(p) => {
                v.require(p, Level::Manage)?;
                v.by::<Report>("place", &(&p.0, i.settled), i.after.as_deref(), EACH)?
            }
            None => v.by::<Report>("all", &(i.settled,), i.after.as_deref(), EACH)?,
        };
        let mut mine = Vec::new();
        for r in page.items {
            if v.level(&r.place)? >= Level::Manage {
                mine.push(r);
            }
        }
        page.items = mine;
        Ok(page)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SettleIn {
    pub report: String,
    /// Something was done about it. If not, it was found to be fine.
    pub acted: bool,
}
operation!(Settle: SettleIn => Report, "moderation.settle", "Close report", "Says that a report was looked at, and whether something was done. All open reports about the same thing are closed together.");
impl Command for Settle {
    fn run(tx: &mut Tx, i: SettleIn) -> Result<Report, Fault> {
        let r = tx.get::<Report>(&i.report)?.ok_or_else(|| Fault::not_found("such report"))?;
        tx.require(&r.place, Level::Manage)?;
        if r.settled.is_some() {
            return Ok(r);
        }
        let settled = Some(Settled { by: tx.actor().author(), at: tx.now(), acted: i.acted });
        let mut answer = Report { settled: settled.clone(), ..r.clone() };
        for mut o in tx.by::<Report>("on", &(&r.on,), None, usize::MAX)?.items {
            o.settled.clone_from(&settled);
            tx.put(&o)?;
            let e = ModerationSettled { report: o.id.clone(), acted: i.acted };
            tx.emit(&o.place, &format!("report:{}", o.id), &e)?;
            if o.id == r.id {
                answer = o;
            }
        }
        Ok(answer)
    }
}
