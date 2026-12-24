//! Teams that follow a group of the identity provider (ACC-15): who may link one, and what whoever
//! does it is told. What the provider sends is tried in crates/server/tests/accounts.rs.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ::access::groups::{ProviderGroup, delete_group, put_group};
use ::access::sso::{User, put_user};
use files::store::Files;
use kernel::store::MemStore;
use kernel::*;
use serde_json::{Value, json};
use sim::world;
use std::sync::Arc;

struct Org {
    engine: Engine,
    owner: String,
}
impl Org {
    fn new() -> Self {
        let engine = app::engine(Arc::new(MemStore::default()), Files::memory());
        let owner = world::found(&engine, "r").owner;
        Org { engine, owner }
    }
    fn at(&self, who: &str, op: &str, input: Value) -> Result<Value, String> {
        match world::ask(&self.engine, "r", &Actor::member(who, "web"), op, input, None, 10) {
            Ok(r) => Ok(r.output),
            Err(Fault::Refused(r)) => Err(r.message),
            Err(other) => panic!("{op}: {other:?}"),
        }
    }
    fn ok(&self, who: &str, op: &str, input: Value) -> Value {
        self.at(who, op, input).unwrap_or_else(|why| panic!("{op}: {why}"))
    }
    fn no(&self, who: &str, op: &str, input: Value) -> String {
        self.at(who, op, input).expect_err(op)
    }
    fn agent(&self, name: &str, sponsor: &str) -> String {
        let input = json!({ "name": name, "kind": "agent", "sponsor": { "member": sponsor } });
        self.ok(&self.owner, "access.add_member", input)["id"].as_str().unwrap().into()
    }
    fn provider(&self, f: impl FnOnce(&mut Tx) -> Result<Value, Fault> + Send + 'static) -> Value {
        self.engine.system("r", "scim", 10, f).unwrap().output
    }
    fn user(&self, name: &str) -> String {
        let user = User {
            id: None,
            user_name: format!("{name}@corp.example"),
            external: None,
            email: None,
            name: name.into(),
            active: true,
        };
        self.provider(move |tx| Ok(put_user(tx, user, None)?.id.into())).as_str().unwrap().into()
    }
    fn group(&self, name: &str, members: &[&String]) -> String {
        let members = members.iter().map(|m| (*m).clone()).collect();
        let g = ProviderGroup { id: String::new(), name: name.into(), external: None, members };
        self.provider(move |tx| Ok(put_group(tx, g)?.id.into())).as_str().unwrap().into()
    }
    fn people(&self, team: &str) -> Vec<String> {
        serde_json::from_value(self.ok(&self.owner, "access.team", json!({ "team": team }))["members"].clone()).unwrap()
    }
}

#[test]
fn whoever_links_a_group_manages_the_team_and_sees_who_gains_and_loses() {
    let o = Org::new();
    let (ana, bo, cy) = (o.user("Ana"), o.user("Bo"), o.user("Cy"));
    for team in ["pay", "vault"] {
        o.ok(&o.owner, "access.create_team", json!({ "name": team, "handle": team, "visibility": "private" }));
        o.ok(&o.owner, "access.remove_from_team", json!({ "team": team, "member": o.owner }));
    }
    o.ok(&o.owner, "access.give", json!({ "place": "team:vault", "to": { "team": "pay" }, "level": "write" }));
    o.ok(&o.owner, "access.give", json!({ "place": "team:pay", "to": { "member": bo }, "level": "manage" }));
    o.ok(&o.owner, "access.add_to_team", json!({ "team": "pay", "member": cy }));
    let ada = o.agent("Ada", &ana);
    o.ok(&o.owner, "access.add_to_team", json!({ "team": "pay", "member": ada }));
    let payments = o.group("Payments", &[&ana]);
    let link = json!({ "team": "pay", "group": payments, "why": "Payroll keeps it" });

    // Someone in the team does not choose who else is, and does not learn of the groups.
    o.no(&cy, "access.groups", json!({ "team": "pay" }));
    o.no(&cy, "access.follow_group", link.clone());
    assert!(o.no(&ana, "access.follow_group", link.clone()).contains("no such team"));
    let groups = o.ok(&bo, "access.groups", json!({ "team": "pay" }));
    assert_eq!(groups, json!([{ "id": payments, "name": "Payments", "people": 1 }]));
    let wrong = json!({ "team": "pay", "group": "nothing" });
    assert!(o.no(&bo, "access.follow_group", wrong).contains("no such group"));

    // Bo manages the team, cannot see the vault, and is told that access there changes too.
    let said = o.ok(&bo, "access.follow_group", link.clone());
    assert_eq!((&said["joins"], &said["leaves"], &said["unseen"]), (&json!([ana]), &json!([cy]), &json!(1)));
    let change = said["changes"].as_array().unwrap().iter().find(|c| c["place"] == "team:pay").unwrap();
    // Ada had no more than Ana, who answers for it, and now both have it.
    let gain: Vec<&str> = change["gain"].as_array().unwrap().iter().map(|c| c["member"].as_str().unwrap()).collect();
    assert!(gain.contains(&ana.as_str()) && gain.contains(&ada.as_str()), "{gain:?}");
    assert_eq!(change["lose"], json!([{ "member": cy, "before": "write", "after": "none" }]));
    o.ok(&ana, "access.team", json!({ "team": "vault" }));
    o.no(&cy, "access.team", json!({ "team": "vault" }));
    // Whoever may give it back sees who lost it and why.
    let taken = o.ok(&o.owner, "access.place", json!({ "place": "team:pay" }))["taken"].clone();
    assert_eq!((&taken[0]["from"]["member"], &taken[0]["why"]), (&json!(cy), &json!("Payroll keeps it")));

    // People are changed at the provider, also by themselves. Agents are changed here.
    for (op, who) in [("access.add_to_team", &cy), ("access.remove_from_team", &ana)] {
        assert!(o.no(&o.owner, op, json!({ "team": "pay", "member": who })).contains("Change them there"));
    }
    assert!(
        o.no(&ana, "access.remove_from_team", json!({ "team": "pay", "member": ana })).contains("Change them there")
    );
    o.ok(&o.owner, "access.remove_from_team", json!({ "team": "pay", "member": ada }));
    o.ok(&o.owner, "access.add_to_team", json!({ "team": "pay", "member": ada }));

    // Someone new in the group is in the team, and someone who is not known here is not.
    let group = payments.clone();
    let (a, b) = (ana.clone(), cy.clone());
    o.provider(move |tx| {
        let g = ::access::groups::group(tx, &group)?;
        put_group(tx, ProviderGroup { members: [a, b, "nobody".into()].into(), ..g })?;
        Ok(Value::Null)
    });
    let mut all = vec![ana.clone(), cy.clone(), ada.clone()];
    all.sort();
    assert_eq!(o.people("pay"), all);

    // Decided here again, everyone stays until someone changes it.
    let said = o.ok(&bo, "access.follow_group", json!({ "team": "pay" }));
    assert_eq!((&said["joins"], &said["leaves"]), (&json!([]), &json!([])));
    assert_eq!(o.people("pay"), all);
    o.ok(&bo, "access.remove_from_team", json!({ "team": "pay", "member": cy }));
    o.ok(&bo, "access.follow_group", link);
    assert_eq!(o.people("pay"), all);
    let group = payments;
    o.provider(move |tx| delete_group(tx, &group).map(|()| Value::Null));
    assert_eq!(o.people("pay"), [ada]);
}

#[test]
fn an_agent_links_no_group_that_takes_a_team_from_the_person_who_manages_it() {
    let o = Org::new();
    let (ana, bo) = (o.user("Ana"), o.user("Bo"));
    for team in ["pay", "vault"] {
        o.ok(&o.owner, "access.create_team", json!({ "name": team, "handle": team }));
    }
    // Bo manages the vault only by being in the team, and the agent of the owner manages the team.
    o.ok(&o.owner, "access.add_to_team", json!({ "team": "pay", "member": bo }));
    o.ok(&o.owner, "access.give", json!({ "place": "team:vault", "to": { "team": "pay" }, "level": "manage" }));
    let agent = o.agent("Ada", &o.owner);
    o.ok(&o.owner, "access.give", json!({ "place": "team:pay", "to": { "member": agent }, "level": "manage" }));
    let group = o.group("Payments", &[&ana]);
    let link = json!({ "team": "pay", "group": group });
    assert!(o.no(&agent, "access.follow_group", link.clone()).contains("Say in `why`"));
    let mut link = link;
    link["why"] = "It keeps the list".into();
    assert!(o.no(&agent, "access.follow_group", link.clone()).contains("cannot take manage access away"));
    assert!(o.people("pay").contains(&bo));
    o.ok(&o.owner, "access.follow_group", link);
    assert_eq!(o.people("pay"), [ana]);
}
