//! What each level allows, as the product looks it up, against the table in PRODUCT.md.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kernel::access::{Place, Reason, TeamMember, Within};
use kernel::log::LogRecord;
use kernel::op::RefusalCode;
use kernel::store::{Decide, Heard, Look, MemStore, Pairs, Snapshot, Store, StoreError, Whether};
use kernel::*;
use proptest::prelude::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

fn place(name: &str) -> Scope {
    Scope::repo(name)
}

fn engine() -> Engine {
    let e = Engine::new(Registry::default(), Arc::new(MemStore::default()));
    e.system("r", "setup", 1, |tx| {
        for (name, visibility) in
            [("open", Visibility::Public), ("closed", Visibility::Private), ("sealed", Visibility::Sealed)]
        {
            tx.put(&Place { scope: place(name), name: name.into(), visibility })?;
        }
        let person = |id: &str, role| Member::new(id.into(), id.to_uppercase(), MemberKind::Person, role);
        for m in [
            person("owner", Role::Owner),
            person("outsider", Role::Outsider),
            person("reader", Role::Guest),
            person("writer", Role::Member),
            person("manager", Role::Member),
            person("member", Role::Member),
            person("guest", Role::Guest),
        ] {
            tx.put(&m)?;
        }
        for (id, level) in [("reader", Level::Read), ("writer", Level::Write), ("manager", Level::Manage)] {
            for p in ["open", "closed"] {
                tx.put(&Grant { scope: place(p), subject: Subject::Member(id.into()), level })?;
            }
        }
        for (id, sponsor) in [("ada", Subject::Member("reader".into())), ("bo", Subject::Team("ops".into()))] {
            let mut agent = Member::new(id.into(), id.into(), MemberKind::Agent, Role::Member);
            agent.sponsor = Some(sponsor);
            tx.put(&agent)?;
            tx.put(&Grant { scope: place("closed"), subject: Subject::Member(id.into()), level: Level::Manage })?;
        }
        tx.put(&Grant { scope: place("closed"), subject: Subject::Team("ops".into()), level: Level::Write })?;
        Ok(Value::Null)
    })
    .unwrap();
    e
}
fn allow(e: &Engine, actor: &Actor, action: Action, at: &str) -> Result<(), Refusal> {
    match e.look("r", actor.clone(), 1, |v| v.allow(action, &place(at))) {
        Ok(_) => Ok(()),
        Err(Fault::Refused(r)) => Err(r),
        Err(e) => panic!("{e:?}"),
    }
}

/// ACC-13: every cell of the table, read from PRODUCT.md, for a person who confirms and for a
/// program with the same level.
#[test]
fn every_cell_of_the_table_in_the_requirements() {
    let rows = [
        ("View code", Action::View),
        ("Comment, open a ticket", Action::Comment),
        ("View agent transcripts", Action::ViewTranscript),
        ("Push to unprotected", Action::Edit),
        ("Give an approval", Action::Approve),
        ("Start an agent", Action::StartWorkflow),
        ("Answer a decision", Action::AnswerDecision),
        ("Accept untrusted", Action::AcceptUntrusted),
        ("Turn on or change a workflow", Action::ChangeWorkflow),
        ("Store a secret", Action::ManageSecrets),
        ("Let a workflow use a secret", Action::AllowSecret),
        ("Open a terminal", Action::ControlRuns),
        ("Change access", Action::ChangeAccess),
        ("Change policy, critical markings", Action::ChangeRules),
        ("Close a flag", Action::CloseFlag),
        ("Accept a change to its own rules", Action::AcceptRuleChange),
    ];
    let text = std::fs::read_to_string("../../PRODUCT.md").unwrap();
    let table: Vec<Vec<&str>> = text
        .lines()
        .skip_while(|l| !l.trim_start().starts_with("| Action | Anyone, not signed in |"))
        .skip(2)
        .take_while(|l| l.trim_start().starts_with('|'))
        .map(|l| l.trim().trim_matches('|').split('|').map(str::trim).collect())
        .collect();
    assert_eq!(table.len(), rows.len(), "a row was added or removed");
    let e = engine();
    for (cells, (starts, action)) in table.iter().zip(rows) {
        assert!(cells[0].starts_with(starts), "{} is not {starts}", cells[0]);
        for (cell, who) in cells[1..].iter().zip(["", "outsider", "reader", "writer", "manager"]) {
            for in_person in [false, true] {
                let actor = Actor { in_person, ..Actor::member(who, "web") };
                let expected = match *cell {
                    "Yes" => true,
                    "Person" => in_person,
                    "" => false,
                    other => panic!("what does {other} mean?"),
                };
                assert_eq!(allow(&e, &actor, action, "open").is_ok(), expected, "{starts}, {who}, {in_person}");
                if ["", "outsider"].contains(&who) {
                    let r = allow(&e, &actor, action, "closed").unwrap_err();
                    let nowhere = allow(&e, &actor, action, "nowhere").unwrap_err();
                    assert_eq!((&r.code, &r.message), (&RefusalCode::NotFound, &nowhere.message));
                }
            }
        }
    }
}

/// ACC-7: a refusal says what is missing and who can give it, to those who may know.
#[test]
fn a_refusal_says_what_is_missing_and_who_can_give_it() {
    let e = engine();
    let say = |actor: Actor, action, at| allow(&e, &actor, action, at).unwrap_err().message;
    assert_eq!(
        say(Actor::member("writer", "web"), Action::ManageSecrets, "closed"),
        "This needs manage access to closed. MANAGER or OWNER can give it to you."
    );
    // A guest cannot see the members, so is not told their names.
    assert_eq!(
        say(Actor::member("reader", "web"), Action::Edit, "closed"),
        "This needs write access to closed. Someone who manages it can give it to you."
    );
    let limited = Actor { caps: vec![Caps::only(Level::Read)], ..Actor::member("manager", "api") };
    assert_eq!(
        say(limited, Action::Edit, "closed"),
        "This needs write access to closed. You have it, but this access token or run is limited to less."
    );
    assert_eq!(
        say(Actor::member("ada", "run"), Action::Edit, "closed"),
        "This needs write access to closed. This agent has it, but whoever answers for it does not."
    );
    assert_eq!(
        say(Actor::member("guest", "web"), Action::ViewTranscript, "open"),
        "This needs an invitation to open. Someone who manages it can give it to you."
    );
}

/// ACC-5: an agent stops when nobody is accountable for it, and goes on when somebody is.
#[test]
fn an_agent_has_no_more_than_a_sponsor_who_is_still_here() {
    let e = engine();
    let level = |who: &str| {
        let decide = |v: &View| v.explain(&Actor::member(who, "run"), &place("closed"));
        e.look("r", Actor::member(who, "run"), 1, decide).unwrap().0
    };
    assert_eq!(level("ada").standing.level, Level::Read);
    assert_eq!(level("ada").steps[1].reason, Reason::Sponsor);
    // A team sponsors only while there is a person in it.
    assert_eq!(level("bo").standing.level, Level::None);
    assert_eq!(level("bo").steps[1].reason, Reason::Paused);
    let join = |tx: &mut Tx| {
        tx.put(&TeamMember { team: "ops".into(), member: "writer".into() })?;
        Ok(Value::Null)
    };
    e.system("r", "join", 1, join).unwrap();
    assert_eq!(level("bo").standing.level, Level::Write);
    let leave = |tx: &mut Tx| {
        for id in ["writer", "reader"] {
            let mut m = tx.get::<Member>(&id.to_owned())?.unwrap();
            m.active = false;
            tx.put(&m)?;
        }
        Ok(Value::Null)
    };
    e.system("r", "leave", 1, leave).unwrap();
    for agent in ["ada", "bo"] {
        assert_eq!(level(agent).standing.level, Level::None);
        assert!(allow(&e, &Actor::member(agent, "run"), Action::View, "open").is_err());
    }
}

/// ACC-6: a token limited to some operations does no others.
#[test]
fn a_limit_on_operations_names_them_or_their_area() {
    let caps = |all: &[&str]| Caps {
        operations: Some(all.iter().map(|s| (*s).to_owned()).collect()),
        ..Caps::only(Level::Manage)
    };
    assert!(caps(&["tickets.*"]).allows("tickets.claim"));
    assert!(!caps(&["tickets.*"]).allows("ticketsandmore.claim"));
    assert!(caps(&["tickets.get"]).allows("tickets.get") && !caps(&["tickets.get"]).allows("tickets.claim"));
    assert!(!caps(&[]).allows("tickets.get") && Caps::only(Level::Read).allows("tickets.get"));
}

/// CHAT-8: an agent that answers in a place sees only what everyone who reads the answer may see.
#[test]
fn an_answer_holds_nothing_that_someone_who_reads_it_may_not_see() {
    let e = engine();
    e.system("r", "more places", 1, |tx| {
        for (name, visibility) in [
            ("all", Visibility::Organization),
            ("team", Visibility::Private),
            ("few", Visibility::Sealed),
            ("same few", Visibility::Sealed),
            ("one", Visibility::Sealed),
        ] {
            tx.put(&Place { scope: place(name), name: name.into(), visibility })?;
        }
        tx.put(&TeamMember { team: "ops".into(), member: "writer".into() })?;
        for (p, subject) in [
            ("team", Subject::Team("ops".into())),
            ("team", Subject::Member("manager".into())),
            ("few", Subject::Member("manager".into())),
            ("few", Subject::Team("ops".into())),
            ("same few", Subject::Member("manager".into())),
            ("same few", Subject::Member("writer".into())),
            ("same few", Subject::Member("guest".into())),
            ("all", Subject::Member("guest".into())),
            ("one", Subject::Member("writer".into())),
        ] {
            tx.put(&Grant { scope: place(p), subject, level: Level::Read })?;
        }
        Ok(Value::Null)
    })
    .unwrap();
    let mut places: Vec<Scope> =
        ["open", "closed", "sealed", "all", "team", "few", "same few", "one"].into_iter().map(place).collect();
    places.extend([Scope::org(), Scope::member("manager"), place("nowhere")]);
    let people = ["owner", "outsider", "reader", "writer", "manager", "member", "guest", ""];
    let level = |who: &str, audience: Option<&Scope>, at: &Scope| {
        let actor = Actor { audience: audience.cloned(), ..Actor::member(who, "run") };
        e.look("r", actor.clone(), 1, |v| v.explain(&actor, at)).unwrap().0.standing.level
    };
    let (mut hidden, mut seen) = (0, 0);
    for audience in &places {
        let readers: Vec<&str> = people.into_iter().filter(|p| level(p, None, audience) > Level::None).collect();
        for at in &places {
            // What a whole organization reads is never taken from a private place, even if everyone in
            // it was given that.
            let shared = |p: &Scope| [Scope::org(), place("all")].contains(p);
            let never = shared(audience) && !shared(at) && *at != place("open");
            let all = audience == at || !never && readers.iter().all(|p| level(p, None, at) > Level::None);
            for who in people.into_iter().chain(["ada", "bo"]) {
                let without = level(who, None, at);
                let expected = if all { without } else { Level::None };
                assert_eq!(level(who, Some(audience), at), expected, "{who} at {at:?}, answering in {audience:?}");
                if without > Level::None {
                    *(if all { &mut seen } else { &mut hidden }) += 1;
                }
            }
        }
    }
    assert!(hidden > 50 && seen > 50, "both happen often: {hidden}, {seen}");
}

#[test]
fn a_record_from_before_programs_were_shown_can_still_be_read() {
    let read = |v: Value| serde_json::from_value::<kernel::Author>(v).unwrap();
    assert_eq!(read(json!("ann")), Actor::member("ann", "web").author());
    let whole = kernel::Author { member: "ann".into(), client: Some("tool".into()), run: Some("7".into()) };
    assert_eq!(read(serde_json::to_value(&whole).unwrap()), whole);
}

/// Who is in which team, which team is inside another, and what was given to whom.
#[derive(Default)]
struct Known {
    of: BTreeSet<usize>,
    outer: BTreeMap<usize, usize>,
    given: BTreeMap<(usize, Option<usize>), Level>,
}
impl Known {
    fn level(&self, role: Role, visibility: Visibility, place: usize) -> Level {
        let mut teams = self.of.clone();
        while let Some(t) = teams.iter().find_map(|t| self.outer.get(t).filter(|o| !teams.contains(o))).copied() {
            teams.insert(t);
        }
        let to = teams.into_iter().map(Some).chain([None]);
        let given = to.filter_map(|to| self.given.get(&(place, to))).max().copied().unwrap_or(Level::None);
        rules::access::own_level(role, visibility, given)
    }
}
proptest! {
    /// ACC-13, ACC-15: someone has the most that they or any of their teams were given, in however many
    /// teams they are, and a change counts at once, also within the command that makes it.
    #[test]
    fn what_many_teams_were_given_counts(
        role in prop::sample::select(vec![Role::Owner, Role::Member, Role::Guest]),
        steps in prop::collection::vec((0..4_u8, 0..14_usize, 0..14_usize, 0..4_u8, any::<bool>()), 1..80),
    ) {
        const SEEN: [Visibility; 4] =
            [Visibility::Public, Visibility::Organization, Visibility::Private, Visibility::Sealed];
        let e = Engine::new(Registry::default(), Arc::new(MemStore::default()));
        let team = |t: usize| format!("t{t}");
        let done = e.system("r", "all", 1, move |tx| {
            tx.put(&Member::new("me".into(), "Me".into(), MemberKind::Person, role))?;
            for (p, visibility) in SEEN.into_iter().enumerate() {
                tx.put(&Place { scope: place(&p.to_string()), name: String::new(), visibility })?;
            }
            let mut known = Known::default();
            for (what, a, b, level, add) in steps {
                match what {
                    0 | 1 => {
                        let m = TeamMember { team: team(a), member: "me".into() };
                        if add || what == 0 { known.of.insert(a); tx.put(&m)?; } else { known.of.remove(&a); tx.remove(&m)?; }
                    }
                    2 if b < a => { known.outer.insert(a, b); tx.put(&Within { team: team(a), outer: team(b) })?; }
                    _ => {
                        let level = [Level::None, Level::Read, Level::Write, Level::Manage][usize::from(level)];
                        let to = add.then_some(a);
                        known.given.insert((b % 4, to), level);
                        let subject = to.map_or(Subject::Member("me".into()), |t| Subject::Team(team(t)));
                        tx.put(&Grant { scope: place(&(b % 4).to_string()), subject, level })?;
                    }
                }
                let me = Actor::member("me", "api");
                let could = tx.could(&me, &[])?;
                for (p, visibility) in SEEN.into_iter().enumerate() {
                    let at = place(&p.to_string());
                    let expected = known.level(role, visibility, p);
                    assert_eq!((tx.level_for(&me, &at)?, could.at(&at)), (expected, expected), "{what} {a} {b}");
                }
            }
            Ok(Value::Null)
        });
        prop_assert!(done.is_ok(), "{done:?}");
    }
}

/// Counts the trips to the database.
#[derive(Default)]
struct Trips {
    inner: MemStore,
    count: AtomicUsize,
}
struct Asked<'a>(&'a dyn Snapshot, &'a AtomicUsize);
impl Snapshot for Asked<'_> {
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, StoreError> {
        self.1.fetch_add(1, Ordering::SeqCst);
        self.0.get(key)
    }
    fn get_many(&self, keys: &[Vec<u8>]) -> Result<Pairs, StoreError> {
        self.1.fetch_add(1, Ordering::SeqCst);
        self.0.get_many(keys)
    }
    fn scan(&self, prefix: &[u8], after: Option<&[u8]>, limit: usize) -> Result<Pairs, StoreError> {
        self.1.fetch_add(1, Ordering::SeqCst);
        self.0.scan(prefix, after, limit)
    }
    fn log(&self, after: u64, limit: usize) -> Result<Vec<LogRecord>, StoreError> {
        self.0.log(after, limit)
    }
    fn version(&self) -> u64 {
        self.0.version()
    }
    fn written(&self, since: u64) -> Result<Option<Vec<Vec<u8>>>, StoreError> {
        self.0.written(since)
    }
}
impl Store for Trips {
    fn transact(&self, realm: &str, decide: &mut Decide) -> Result<(), StoreError> {
        self.inner.transact(realm, &mut |s| decide(&Asked(s, &self.count)))
    }
    fn read(&self, realm: &str, look: &mut Look) -> Result<(), StoreError> {
        self.inner.read(realm, &mut |s| look(&Asked(s, &self.count)))
    }
    fn erase(&self, realm: &str, whether: &mut Whether) -> Result<bool, StoreError> {
        self.inner.erase(realm, whether)
    }
    fn realms(&self) -> Result<Vec<String>, StoreError> {
        self.inner.realms()
    }
    fn listen(&self, heard: Heard) {
        self.inner.listen(heard);
    }
}
/// QUAL-1: everything that an administrator can do is found with few trips, because everyone else waits
/// meanwhile.
#[test]
fn what_an_administrator_could_do_is_found_at_once() {
    let store = Arc::new(Trips::default());
    let e = Engine::new(Registry::default(), store.clone());
    e.system("r", "setup", 1, |tx| {
        tx.put(&Member::new("me".into(), "Me".into(), MemberKind::Person, Role::Admin))?;
        tx.put(&Member::new("other".into(), "Other".into(), MemberKind::Person, Role::Member))?;
        for n in 0..1000 {
            let scope = Scope::team(&n.to_string());
            let visibility = if n < 200 { Visibility::Organization } else { Visibility::Private };
            tx.put(&Place { scope: scope.clone(), name: n.to_string(), visibility })?;
            if (150..300).contains(&n) {
                tx.put(&Grant { scope, subject: Subject::Member("other".into()), level: Level::Read })?;
            }
            tx.put(&TeamMember { team: n.to_string(), member: "me".into() })?;
        }
        Ok(Value::Null)
    })
    .unwrap();
    // A follower keeps much at once, and everyone waits for it.
    store.count.swap(0, Ordering::SeqCst);
    let all: Vec<TeamMember> = (0..500).map(|n| TeamMember { team: n.to_string(), member: "me".into() }).collect();
    e.system("r", "again", 1, move |tx| tx.put_all(all.iter()).map(|()| Value::Null)).unwrap();
    let trips = store.count.swap(0, Ordering::SeqCst);
    assert!(trips < 20, "{trips} trips to save 500");
    let could = |v: &View| v.could(&Actor::member("me", "api"), &[]);
    let all = e.look("r", Actor::nobody("test"), 1, could).unwrap().0;
    let trips = store.count.swap(0, Ordering::SeqCst);
    // The same for a list, also for someone who has only what they were given.
    for (who, sees) in [("me", 1000), ("other", 300)] {
        let page = |v: &View| v.list::<Place>(&(), None, 2000);
        let all = e.look("r", Actor::member(who, "api"), 1, page).unwrap().0;
        assert_eq!(all.items.len(), sees);
        let trips = store.count.swap(0, Ordering::SeqCst);
        assert!(trips < 60, "{trips} trips for a list");
    }
    assert_eq!(all.places.values().filter(|l| **l == Level::Manage).count(), 1002);
    assert!(trips < 60, "{trips} trips");
}

proptest! {
    /// Whoever goes through a list in pages of any size gets everything they can see, once and in
    /// order, however much between it they cannot.
    #[test]
    fn pages_hold_all_that_can_be_seen(
        seen in prop::collection::vec(any::<bool>(), 0..60),
        limit in 1..20_usize,
    ) {
        let e = Engine::new(Registry::default(), Arc::new(MemStore::default()));
        let all = seen.clone();
        e.system("r", "setup", 1, move |tx| {
            tx.put(&Member::new("me".into(), "Me".into(), MemberKind::Person, Role::Member))?;
            for (n, seen) in all.iter().enumerate() {
                let visibility = if *seen { Visibility::Organization } else { Visibility::Private };
                tx.put(&Place { scope: Scope::team(&format!("{n:02}")), name: n.to_string(), visibility })?;
            }
            Ok(Value::Null)
        }).unwrap();
        let (mut found, mut after) = (Vec::new(), None);
        loop {
            let look = |v: &View| v.list::<Place>(&(), after.as_deref(), limit);
            let page = e.look("r", Actor::member("me", "api"), 1, look).unwrap().0;
            prop_assert!(page.items.len() <= limit);
            prop_assert!(page.next.is_none() || page.items.len() == limit);
            found.extend(page.items.into_iter().map(|p| p.name));
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        let expected: Vec<_> = (0..seen.len()).filter(|n| seen[*n]).map(|n| n.to_string()).collect();
        prop_assert_eq!(found, expected);
    }
}
