//! Members, teams and access changed at random by people, agents and programs with limited
//! tokens, while the store fails. A model written separately from the product says what each may
//! change and what everyone can then do.

use crate::faults::FaultyStore;
use crate::rng::Rng;
use crate::world::{self, insist};
use kernel::op::RefusalCode;
use kernel::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const LEVELS: [&str; 4] = ["none", "read", "write", "manage"];
const ROLES: [&str; 5] = ["none", "guest", "member", "admin", "owner"];
/// Teams, which are also places. The visibility of each: 0 private, 1 organization, 2 public.
const TEAMS: [(&str, &str, usize); 3] = [("core", "organization", 1), ("ops", "private", 0), ("open", "public", 2)];

#[derive(Clone, Debug)]
struct M {
    /// An index into `ROLES`. 0 when not in the organization.
    role: usize,
    agent: bool,
    maker: Option<String>,
    /// `m…` for a member, `t…` for a team.
    sponsor: Option<String>,
    active: bool,
}
#[derive(Clone, Default)]
struct Model {
    members: BTreeMap<String, M>,
    /// Team and member.
    within: BTreeSet<(String, String)>,
    /// A team, and the one it is inside of.
    outer: BTreeMap<String, String>,
    /// Place, `m…` or `t…`, and an index into `LEVELS`.
    given: BTreeMap<(String, String), usize>,
}
impl Model {
    /// A team and those it is inside of.
    fn around(&self, team: &str) -> Vec<String> {
        let next = |t: &String| self.outer.get(t).cloned();
        std::iter::successors(Some(team.to_owned()), next).collect()
    }
    /// Whether they are in a team or in one inside it.
    fn is_in(&self, team: &str, id: &str) -> bool {
        self.within.iter().any(|(t, x)| x == id && self.around(t).iter().any(|t| t == team))
    }
    fn person(&self, id: &str) -> bool {
        self.members.get(id).is_some_and(|m| m.active && !m.agent)
    }
    fn paused(&self, id: &str) -> bool {
        let m = &self.members[id];
        m.agent
            && match m.sponsor.as_deref() {
                None => true,
                Some(s) if s.starts_with('m') => !self.person(&s[1..]),
                Some(s) => !self.members.keys().any(|x| self.is_in(&s[1..], x) && self.person(x)),
            }
    }
    /// Without anyone's limits.
    fn alone(&self, role: usize, holders: &[String], place: &str) -> usize {
        let seen = TEAMS.iter().find(|t| t.0 == place).unwrap().2;
        if role >= 3 {
            return 3;
        }
        let open = usize::from(seen == 2 || (seen == 1 && role == 2));
        let given = holders.iter().filter_map(|h| self.given.get(&(place.to_owned(), h.clone()))).max();
        let most = [0, 2, 3][role];
        open.max(given.copied().unwrap_or(0).min(most))
    }
    fn level(&self, id: &str, place: &str) -> usize {
        let m = &self.members[id];
        let own = |id: &str| {
            let m = &self.members[id];
            let mut holders = vec![format!("m{id}")];
            holders.extend(TEAMS.iter().filter(|t| self.is_in(t.0, id)).map(|t| format!("t{}", t.0)));
            self.alone(if m.active { m.role } else { 0 }, &holders, place)
        };
        if self.paused(id) {
            return 0;
        }
        own(id).min(match m.sponsor.as_deref() {
            Some(s) if s.starts_with('m') => own(&s[1..]),
            Some(s) => {
                let all: Vec<String> = self.around(&s[1..]).iter().map(|t| format!("t{t}")).collect();
                self.alone(2, &all, place)
            }
            None => 3,
        })
    }
    /// Whether they manage the organization's members.
    fn runs(&self, id: &str) -> bool {
        let high = |id: &str| self.members[id].active && self.members[id].role >= 3;
        !self.paused(id)
            && high(id)
            && self.members[id].sponsor.as_deref().is_none_or(|s| s.starts_with('m') && high(&s[1..]))
    }
    /// The agent itself, or one it made.
    fn own(&self, by: &str, id: &str) -> bool {
        by == id || (self.members[id].agent && self.members[id].maker.as_deref() == Some(by))
    }
    fn only_owner(&self, id: &str) -> bool {
        self.person(id)
            && self.members[id].role == 4
            && self.members.iter().filter(|(k, m)| m.role == 4 && self.person(k)).count() == 1
    }
    /// What people manage, among the organization and its teams.
    fn managers(&self) -> BTreeSet<(String, String)> {
        let mut all = BTreeSet::new();
        for id in self.members.keys().filter(|id| self.person(id)) {
            if self.runs(id) {
                all.insert((id.clone(), "org".into()));
            }
            all.extend(TEAMS.iter().filter(|t| self.level(id, t.0) == 3).map(|t| (id.clone(), t.0.to_owned())));
        }
        all
    }
    fn role_may_change(&self, by: &str, id: &str, to: usize) -> bool {
        let (b, m) = (&self.members[by], &self.members[id]);
        self.runs(by) && (b.role == 4 || (m.role < 3 && to < 3)) && !(b.agent && self.own(by, id) && to > m.role)
    }
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Tally {
    pub changed: usize,
    pub refused: usize,
    pub agent_stopped_from_raising: usize,
    pub agent_stopped_from_taking: usize,
    pub paused: usize,
    pub taken_over: usize,
    pub kept_the_last_owner: usize,
    pub placed: usize,
    pub circles: usize,
}

const REALM: &str = "access";
/// Agents have to give a reason when they take access away.
const WHY: &str = "Moved to another team";

pub fn run(seed: u64, steps: usize) -> Tally {
    let mut rng = Rng(seed);
    let store = Arc::new(FaultyStore::new(seed ^ 0x3131, [0, 4][rng.below(2)]));
    let servers = [Engine::new(app::registry(), store.clone()), Engine::new(app::registry(), store)];
    let owner = world::found(&servers[0], REALM).owner;
    let boss = Actor::member(&owner, "web");
    let mut m = Model::default();
    let new = |role, agent| M {
        role,
        agent,
        maker: Some(owner.clone()),
        sponsor: agent.then(|| format!("m{owner}")),
        active: true,
    };
    m.members.insert(owner.clone(), M { maker: None, ..new(4, false) });
    let mut tally = Tally::default();
    for (team, visibility, _) in &TEAMS {
        if *team != "core" {
            let input = json!({ "name": team, "handle": team, "visibility": visibility });
            insist(&servers[0], REALM, &boss, "access.create_team", input, team, 1).unwrap();
        }
        m.within.insert(((*team).into(), owner.clone()));
        m.given.insert(((*team).into(), format!("m{owner}")), 3);
        m.given.insert(((*team).into(), format!("t{team}")), 2);
    }
    for (i, (kind, role)) in
        [("person", 4), ("person", 3), ("person", 2), ("person", 1), ("agent", 3), ("agent", 2), ("agent", 2)]
            .into_iter()
            .enumerate()
    {
        let input = json!({ "name": format!("M{i}"), "kind": kind, "role": ROLES[role] });
        let r = insist(&servers[0], REALM, &boss, "access.add_member", input, &format!("m{i}"), 1).unwrap();
        m.members.insert(r.output["id"].as_str().unwrap().into(), new(role, kind == "agent"));
    }

    for step in 0..steps {
        let at = || format!("seed {seed}, step {step}");
        let ids: Vec<String> = m.members.keys().cloned().collect();
        let pick = |rng: &mut Rng| ids[rng.below(ids.len())].clone();
        let (mut by, mut who, other) = (pick(&mut rng), pick(&mut rng), pick(&mut rng));
        let mut what = rng.below(14);
        // Go looking for the rare cases.
        if rng.one_in(3)
            && let Some(p) = ids.iter().find(|id| m.members[*id].active && m.paused(id))
        {
            what = 9;
            who.clone_from(p);
        } else if (7..=8).contains(&what)
            && rng.one_in(4)
            && let Some(o) = ids.iter().find(|id| m.only_owner(id))
        {
            (by, who) = (o.clone(), o.clone());
        } else if rng.one_in(8)
            && let Some(agent) = ids.iter().find(|id| m.members[*id].agent && m.runs(id))
            && let Some((person, _)) = m.managers().iter().nth(rng.below(4))
        {
            (by, who) = (agent.clone(), person.clone());
            what = [0, 7][rng.below(2)];
        }
        let team = TEAMS[rng.below(3)].0.to_owned();
        let place = TEAMS[rng.below(3)].0.to_owned();
        let before = m.clone();
        let (by_agent, own) = (m.members[&by].agent, m.own(&by, &who));
        // Someone who left has no way in, and a paused agent cannot act.
        let can_act = m.members[&by].active && !m.paused(&by);
        let manages = m.level(&by, &team) == 3;
        let there = m.members[&who].active;
        // Whether they can name the other in the members list, which some operations need.
        let sees = m.members[&by].role >= 2 && {
            let s = m.members[&by].sponsor.as_deref();
            s.is_none_or(|s| s.starts_with('t') || m.members[&s[1..]].role >= 2)
        };
        let is_in = |t: &str, x: &str, m: &Model| m.within.contains(&(t.to_owned(), x.to_owned()));
        let mut raising = false;
        let (op, input, fits): (&str, Value, bool) = match what {
            0..=3 => {
                let level = rng.below(4);
                let to_team = rng.one_in(3);
                let to = if to_team { format!("t{place}") } else { format!("m{who}") };
                let itself = if to_team { ids.iter().any(|x| m.is_in(&place, x) && m.own(&by, x)) } else { own };
                let key = (team.clone(), to.clone());
                let guest = !to_team && m.members[&who].role == 1 && level == 3;
                raising = by_agent && itself && !guest && level > m.given.get(&key).copied().unwrap_or(0);
                // A team can be given access only by someone who can see it.
                let known = if to_team { m.level(&by, &place) > 0 } else { there };
                let fits = manages && known && !guest && !raising;
                raising &= manages && known;
                if fits {
                    m.given.insert(key, level);
                }
                let to = if to_team { json!({ "team": place }) } else { json!({ "member": who }) };
                (
                    "access.give",
                    json!({ "place": format!("team:{team}"), "to": to, "level": LEVELS[level], "why": WHY }),
                    fits,
                )
            }
            4 | 5 => {
                raising = by_agent && own && manages && there;
                let fits = manages && there && !(by_agent && own);
                if fits {
                    m.within.insert((team.clone(), who.clone()));
                }
                ("access.add_to_team", json!({ "team": team, "member": who }), fits)
            }
            6 => {
                let fits = is_in(&team, &who, &m) && (manages || (by == who && m.level(&by, &team) > 0));
                if fits {
                    m.within.remove(&(team.clone(), who.clone()));
                }
                ("access.remove_from_team", json!({ "team": team, "member": who, "why": WHY }), fits)
            }
            7 | 8 => {
                let to = 1 + rng.below(4);
                raising = by_agent && own && there && m.runs(&by) && to > m.members[&who].role;
                let last = to != 4 && m.only_owner(&who);
                let fits = sees && there && m.role_may_change(&by, &who, to) && !last;
                tally.kept_the_last_owner += usize::from(last && m.runs(&by));
                if fits {
                    m.members.get_mut(&who).unwrap().role = to;
                }
                ("access.set_role", json!({ "member": who, "role": ROLES[to], "why": WHY }), fits)
            }
            9 | 10 => {
                let agent = m.members[&who].agent;
                let to_team = rng.one_in(2);
                // Mostly taking it on, which is what most may do.
                let new = if to_team {
                    format!("t{team}")
                } else if rng.one_in(3) {
                    format!("m{other}")
                } else {
                    format!("m{by}")
                };
                let mine = |s: &str, m: &Model| s[1..] == by || (s.starts_with('t') && m.is_in(&s[1..], &by));
                let old = m.members[&who].sponsor.clone();
                let is_sponsor = old.as_deref().is_some_and(|s| mine(s, &m));
                let may = if by_agent {
                    !own && m.runs(&by)
                } else {
                    m.runs(&by) || (m.members[&by].role >= 2 && mine(&new, &m) && (m.paused(&who) || is_sponsor))
                };
                let paused = m.paused(&who);
                let mut after = m.clone();
                after.members.get_mut(&who).unwrap().sponsor = Some(new.clone());
                let fits = sees && there && agent && may && !after.paused(&who);
                if fits {
                    m = after;
                    tally.taken_over += usize::from(paused);
                }
                let s = if to_team { json!({ "team": team }) } else { json!({ "member": new[1..] }) };
                ("access.set_sponsor", json!({ "agent": who, "sponsor": s }), fits)
            }
            11 | 12 => {
                let into = (!rng.one_in(4)).then(|| place.clone());
                let old = m.outer.get(&team).cloned();
                let itself = ids.iter().any(|x| m.is_in(&team, x) && m.own(&by, x));
                let sees = m.level(&by, &team) > 0;
                let may_enter = into.as_ref().is_none_or(|t| m.level(&by, t) == 3);
                raising = by_agent && itself && into.is_some() && into != old && sees && may_enter;
                let stays_out = old.is_none() && into.is_some();
                let may_leave = stays_out || manages || old.as_ref().is_some_and(|t| m.level(&by, t) == 3);
                let circle = into.as_ref().is_some_and(|t| m.around(t).contains(&team));
                let may = sees && may_enter && may_leave && !raising;
                let fits = may && !circle;
                tally.circles += usize::from(may && can_act && circle);
                tally.placed += usize::from(fits && can_act && into.is_some() && into != old);
                if fits {
                    match &into {
                        Some(t) => drop(m.outer.insert(team.clone(), t.clone())),
                        None => drop(m.outer.remove(&team)),
                    }
                }
                ("access.place_team", json!({ "team": team, "inside": into, "why": WHY }), fits)
            }
            // Rarely, or nobody is left to act.
            _ if rng.one_in(3) => {
                let last = m.only_owner(&who);
                let may = by == who || m.role_may_change(&by, &who, 0);
                let fits = there && may && !last;
                tally.kept_the_last_owner += usize::from(there && may && last);
                if fits {
                    let gone = m.members.get_mut(&who).unwrap();
                    gone.active = false;
                    m.within.retain(|(_, x)| *x != who);
                    m.given.retain(|(_, s), _| *s != format!("m{who}"));
                }
                ("access.remove_member", json!({ "member": who, "why": WHY }), fits)
            }
            _ => continue,
        };
        // An agent never takes manage access from a person, whichever way it tries.
        let takes = by_agent && fits && can_act && !before.managers().is_subset(&m.managers());
        tally.agent_stopped_from_taking += usize::from(takes);
        let fits = fits && can_act && !takes;
        if !fits {
            m = before.clone();
        }
        let actor = Actor::member(&by, "mcp");
        let answer = insist(&servers[rng.below(2)], REALM, &actor, op, input.clone(), &format!("{step}"), 2);
        match answer {
            Ok(r) => {
                assert!(fits, "{}: {op} {input} by {:?} was allowed: {}", at(), before.members[&by], r.output);
                tally.changed += 1;
            }
            Err(Fault::Refused(r)) => {
                assert!(!fits, "{}: {op} {input} by {:?} was refused: {}", at(), before.members[&by], r.message);
                // Only what no one may ask for at all: nobody to answer for an agent, or a guest who manages.
                let guest = op == "access.give" && input["level"] == "manage" && before.members[&who].role == 1;
                assert!(
                    !matches!(r.code, RefusalCode::Invalid) || op == "access.set_sponsor" || guest,
                    "{}: {r:?}",
                    at()
                );
                tally.refused += 1;
                tally.agent_stopped_from_raising += usize::from(raising && can_act);
            }
            Err(e) => panic!("{}: {op} {input}: {e:?}", at()),
        }

        // Everyone can now do what the model says, and no agent gained from its own change.
        let look = |v: &View| {
            let mut all = Vec::new();
            for id in &ids {
                for (place, ..) in &TEAMS {
                    let l = v.explain(&Actor::member(id, "api"), &Scope::team(place))?.standing.level;
                    all.push((id.clone(), *place, l as usize));
                }
            }
            Ok(all)
        };
        let peek = |v: &View| v.as_system("checking against the model", look);
        for (id, place, level) in servers[0].look(REALM, boss.clone(), 2, peek).unwrap().0 {
            assert_eq!(level, m.level(&id, place), "{}: {id} at {place} after {op} {input}", at());
            if by_agent && before.own(&by, &id) {
                assert!(level <= before.level(&id, place), "{}: {id} raised itself at {place}", at());
            }
        }
        assert!(m.members.iter().any(|(id, x)| x.role == 4 && m.person(id)), "{}: nobody owns it", at());
        tally.paused += ids.iter().filter(|id| m.members[*id].active && m.paused(id)).count();
    }
    tally
}
