//! What there is to set, for `admin::settings` (ADM-1). A test holds this list against the
//! operations of the product, so that no setting is missing.

use admin::settings::{At, From, Now, Of, Setting, Settings};
use kernel::*;
use workflows::model::Money;

type Found = Result<Option<Now>, Fault>;

fn count(n: usize, one: &str, many: &str, none: &str) -> String {
    match n {
        0 => none.to_owned(),
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}
fn yes(b: bool, yes: &str, no: &str) -> String {
    if b { yes } else { no }.to_owned()
}
/// Settings that only those who manage the place can read.
fn manages(v: &View, at: &At) -> Result<bool, Fault> {
    Ok(v.level(&at.scope)? >= Level::Manage)
}
fn some(n: usize, value: String) -> Found {
    Ok(Some(Now::own(n > 0, value)))
}
fn dollars(millionths: u64) -> String {
    format!("{}.{:02} dollars", millionths / 1_000_000, millionths / 10_000 % 100)
}

fn policy(v: &View, at: &At) -> Found {
    let holds = v.policy(&at.scope)?.from;
    let limits = |p: &policy::Policy| admin::policy::says(&p.allows).len();
    let own: usize = holds.iter().filter(|p| p.place == at.scope).map(limits).sum();
    let above: usize = holds.iter().filter(|p| p.place != at.scope).map(limits).sum();
    let from = match (above, own) {
        (0, 0) => From::Beginning,
        (0, _) => From::Here,
        (_, 0) => From::Organization,
        _ => From::Both,
    };
    let value = count(above + own, "limit", "limits", "Nothing is limited");
    Ok(Some(Now { value, from }))
}
fn budget(v: &View, at: &At) -> Found {
    let own = v.get::<Money>(&at.scope.0)?;
    if let Some(m) = &own {
        let every = m.period.map_or(String::new(), |p| format!(" every {} days", p / 86_400_000));
        return Ok(Some(Now::own(true, format!("{}{every}", dollars(m.limit)))));
    }
    // The organization's holds for everything in it.
    let above = v.get::<Money>(&Scope::org().0)?.is_some();
    let from = if above { From::Organization } else { From::Beginning };
    Ok(Some(Now { value: yes(above, "Within the organization's", "No limit"), from }))
}
fn secrets(v: &View, at: &At) -> Found {
    let all = |s: &Scope| {
        Ok::<_, Fault>(v.by::<workflows::secrets::Secret>("place", &(&s.0,), None, usize::MAX)?.items.len())
    };
    let own = all(&at.scope)?;
    let above = if at.scope == Scope::org() { 0 } else { all(&Scope::org())? };
    let from = match (above, own) {
        (0, 0) => From::Beginning,
        (0, _) => From::Here,
        (_, 0) => From::Organization,
        _ => From::Both,
    };
    Ok(Some(Now { value: count(above + own, "secret", "secrets", "None"), from }))
}
fn seen(v: &View, at: &At) -> Found {
    let set = v.get::<Place>(&at.scope.0)?.map(|p| p.visibility);
    let now = v.seen(&at.scope)?;
    let value = match now {
        Visibility::Public => "Anyone",
        Visibility::Organization => "Everyone in the organization",
        Visibility::Private | Visibility::Sealed => "Those who are invited",
    };
    // Policy keeps it from being public.
    let from = if set == Some(now) { From::Here } else { From::Organization };
    Ok(Some(Now { value: value.into(), from }))
}
fn rules(v: &View, at: &At) -> Found {
    let every = code::gate::for_every(v)?.len();
    let own = match at.scope.0.strip_prefix("repo:") {
        Some(id) => v.list::<code::model::Rule>(&(id,), None, usize::MAX)?.items.iter().filter(|r| !r.removed).count(),
        None => 0,
    };
    let from = match (at.scope == Scope::org(), every, own) {
        (_, 0, 0) => From::Beginning,
        (true, ..) | (_, 0, _) => From::Here,
        (_, _, 0) => From::Organization,
        _ => From::Both,
    };
    Ok(Some(Now { value: count(every + own, "rule", "rules", "Anyone with write access can push"), from }))
}
fn in_workflows(view: &str, at: &At) -> String {
    if at.scope == Scope::org() { format!("/workflows/{view}") } else { format!("/workflows/{view}?in={}", at.scope.0) }
}
fn repo(at: &At, page: &str) -> String {
    format!("/code/{}/{page}", at.name)
}
fn team(at: &At, page: &str) -> String {
    format!("/tickets/{}/{page}", at.name)
}
fn repo_id(at: &At) -> String {
    at.scope.0.strip_prefix("repo:").unwrap_or_default().to_owned()
}

/// Every setting. What it says is read by everyone, so it is in plain words.
#[allow(clippy::too_many_lines)]
pub fn settings() -> Settings {
    let s = |of, id, name, about, words, ops, now, address| Setting { of, id, name, about, words, ops, now, address };
    let policy_at = |at: &At| {
        if at.scope == Scope::org() { "/settings/policy".into() } else { format!("/settings/policy?in={}", at.scope.0) }
    };
    Settings(vec![
        s(
            Of::Organization,
            "name",
            "Name",
            "What the organization is called.",
            "rename company",
            &["access.change_organization"],
            |v, _| Ok(v.get::<Organization>(&())?.map(|o| Now::own(true, o.name))),
            |_| "/organization".into(),
        ),
        s(
            Of::Organization,
            "members",
            "Members",
            "Who is in the organization and in which role, and who was invited.",
            "invite people person add remove guest administrator owner leave invitation",
            &["access.invite", "access.set_role"],
            |v, _| {
                let all = v.list::<Member>(&(), None, usize::MAX)?.items;
                let n = all.iter().filter(|m| m.is_active_person()).count();
                Ok(Some(Now::own(true, count(n, "person", "people", "Nobody"))))
            },
            |_| "/members".into(),
        ),
        s(
            Of::Organization,
            "trust",
            "Whose content agents act on",
            "Whether agents rely on what any member writes, or only on those who can write where it is.",
            "trusted members injection",
            &["access.change_organization"],
            |v, _| {
                Ok(v.get::<Organization>(&())?.map(|o| {
                    Now::own(
                        o.trusts_members,
                        yes(o.trusts_members, "Any member's", "Of those who can write where it is"),
                    )
                }))
            },
            |_| "/organization".into(),
        ),
        s(
            Of::Organization,
            "access_reviews",
            "Access reviews",
            "How often everything that gives access is put to people to confirm, and whether what nobody confirms ends.",
            "audit recertify quarterly unused permissions",
            &["access.set_review_rules"],
            |v, at| {
                if !manages(v, at)? {
                    return Ok(None);
                }
                let r = v.get::<::access::reviews::Rules>(&())?.unwrap_or_default();
                Ok(Some(Now::own(
                    r.every_days > 0,
                    match (r.every_days, r.ends) {
                        (0, _) => "Only when an administrator starts one".into(),
                        (n, true) => format!("Every {n} days, and what nobody confirms ends"),
                        (n, false) => format!("Every {n} days, and what nobody confirms is listed"),
                    },
                )))
            },
            |_| "/organization/reviews".into(),
        ),
        s(
            Of::Organization,
            "sign_in",
            "Signing in",
            "Whether members use an identity provider, and whether it adds and removes them.",
            "single sign-on sso saml oidc scim okta entra google provider password",
            &["access.set_single_sign_on", "access.set_provisioning"],
            |v, at| {
                if !manages(v, at)? {
                    return Ok(None);
                }
                let s = ::access::sso::settings(v)?;
                let value = match (&s.provider, s.required) {
                    (None, _) => "With their own accounts",
                    (Some(_), false) => "With an identity provider, if they like",
                    (Some(_), true) => "Only with an identity provider",
                };
                Ok(Some(Now::own(s.provider.is_some(), value)))
            },
            |_| "/organization/signing-in".into(),
        ),
        s(
            Of::Organization,
            "policy",
            "Policy",
            "What is allowed at most everywhere: public places, agents, the network, merging and evidence.",
            "limit restrict security compliance egress hosts",
            &["policy.set"],
            policy,
            policy_at,
        ),
        s(
            Of::Organization,
            "rules",
            "Rules for branches everywhere",
            "What has to be true before a branch of any repository changes.",
            "protect branch approval review check merge",
            &["code.set_rule", "code.remove_rule"],
            rules,
            |_| "/settings/policy".into(),
        ),
        s(
            Of::Organization,
            "models",
            "Models",
            "The services whose models agents think with.",
            "provider claude anthropic key llm ai",
            &["providers.connect", "providers.disconnect"],
            |v, _| {
                let n = v.list::<agents::providers::Provider>(&(), None, usize::MAX)?.items.len();
                some(n, count(n, "provider", "providers", "None yet"))
            },
            |_| "/agents/models".into(),
        ),
        s(
            Of::Organization,
            "model-uses",
            "What models are used for",
            "Which parts of Plumbline may send content to a model.",
            "provider ai llm privacy drafts answers suggestions retellings descriptions train",
            &["providers.set_use"],
            |v, _| {
                let on = agents::uses::chosen(v)?;
                let usual = on.iter().eq([&agents::uses::ModelUse::Agents]);
                let value = if usual { "Agents only".into() } else { count(on.len(), "part", "parts", "Nothing") };
                Ok(Some(Now::own(!usual, value)))
            },
            |_| "/agents/models".into(),
        ),
        s(
            Of::Organization,
            "customer-senders",
            "Who writes to customers",
            "Which workflows may send messages to customers without a person looking at each.",
            "customer email crm feedback workflow",
            &["customers.let_send"],
            |v, _| {
                if v.level(&tickets::customers::place())? < Level::Read {
                    return Ok(None);
                }
                let n = v.list::<tickets::customers::MaySend>(&(), None, usize::MAX)?.items.len();
                some(n, count(n, "workflow", "workflows", "People only"))
            },
            |_| "/plans/customers".into(),
        ),
        s(
            Of::Organization,
            "connections",
            "Connected services",
            "Outside services whose tools agents and workflows can use.",
            "integration mcp sentry tool",
            &["connections.connect", "connections.allow", "connections.disconnect"],
            |v, _| {
                let n = v.list::<agents::connections::Connection>(&(), None, usize::MAX)?.items.len();
                some(n, count(n, "service", "services", "None yet"))
            },
            |_| "/agents/connections".into(),
        ),
        s(
            Of::Organization,
            "flags",
            "Odd behavior of agents",
            "What is flagged, and whether results wait until a person has looked.",
            "watch suspicious hold",
            &["flags.watch"],
            |v, _| {
                let p = agents::flags::policy(v)?;
                Ok(Some(Now::own(
                    p != agents::flags::FlagPolicy::default(),
                    yes(p.hold, "Flagged work waits for a person", "Flagged work goes on"),
                )))
            },
            |_| "/agents/flags/watched".into(),
        ),
        s(
            Of::Organization,
            "approvals",
            "Approvals",
            "What agents may do only after a person approved exactly that.",
            "approve confirm permission ask risk agent",
            &["approvals.set_policy"],
            |v, _| {
                let n: usize =
                    v.list::<approvals::Policy>(&(), None, usize::MAX)?.items.iter().map(|p| p.operations.len()).sum();
                some(n, count(n, "action", "actions", "Nothing needs one"))
            },
            |_| "/agents/approvals".into(),
        ),
        s(
            Of::Organization,
            "new-agents-ask",
            "What new agents ask first",
            "What an agent does only after a person approved it, from the day it is added.",
            "approve alone permission default start agent",
            &["approvals.set_for_new"],
            |v, _| {
                let n = approvals::for_new(v)?.len();
                some(n, count(n, "step", "steps", "New agents ask nobody first"))
            },
            |_| "/agents/alone".into(),
        ),
        s(
            Of::Organization,
            "agent-programs",
            "Agent programs",
            "Programs of your own that agents work with, in place of the built-in one.",
            "claude code codex cli coding agent image version",
            &["agent_programs.set", "agent_programs.remove"],
            |v, _| {
                let all = v.list::<agents::program::AgentProgram>(&(), None, usize::MAX)?.items;
                let n = all.iter().filter(|p| !p.removed).count();
                some(n, count(n, "program", "programs", "Only the built-in one"))
            },
            |_| "/agents/models".into(),
        ),
        s(
            Of::Organization,
            "own-agents",
            "Agents of one's own",
            "Whether each person may have an agent of their own, and what a new one may spend.",
            "assistant personal steward budget",
            &["assistant.set_policy"],
            |v, _| {
                let p = <assistants::Policy as Query>::run(v, assistants::AssistantPolicyIn {})?;
                let value = if p.allowed {
                    format!("Each may spend up to {} dollars in 30 days", p.dollars_a_month)
                } else {
                    "Nobody has one".into()
                };
                Ok(Some(Now::own(p.version > 0, value)))
            },
            |_| "/agents/mine".into(),
        ),
        s(
            Of::Organization,
            "spot-checks",
            "Spot checks",
            "How much of the work that no person looked at is drawn for one to look at afterwards.",
            "sample random audit review risk share percent",
            &["spotchecks.set_policy"],
            |v, _| {
                let s = v.get::<spotchecks::Policy>(&Scope::org().0)?.map(|p| p.shares).unwrap_or_default();
                let value = if s.high == 0 {
                    "Nothing is drawn".into()
                } else {
                    format!("{} percent if the risk is low, {} if medium, {} if high", s.low, s.medium, s.high)
                };
                Ok(Some(Now::own(s.high > 0, value)))
            },
            |_| "/agents/checks".into(),
        ),
        s(
            Of::Organization,
            "standing",
            "Standing answers",
            "Kinds of questions from agents that are answered yes in advance, within limits.",
            "decision approve ask automatic",
            &["decisions.set_standing", "decisions.end_standing"],
            |v, _| {
                let all = v.list::<chat::standing::StandingAnswer>(&(), None, usize::MAX)?.items;
                let n = all.iter().filter(|a| !a.removed && a.until > v.now()).count();
                some(n, count(n, "answer", "answers", "None"))
            },
            |_| "/chat/decisions?view=standing".into(),
        ),
        s(
            Of::Organization,
            "programs",
            "Allowed programs",
            "Which programs people may connect to their account here.",
            "oauth app mcp client",
            &["programs.set_rules"],
            |v, at| {
                if !manages(v, at)? {
                    return Ok(None);
                }
                let r = <connect::Rules as Query>::run(v, connect::RulesIn {})?;
                Ok(Some(Now::own(
                    r.hosts.is_some(),
                    r.hosts.map_or("Any".into(), |h| count(h.len(), "host", "hosts", "None")),
                )))
            },
            |_| "/programs".into(),
        ),
        s(
            Of::Organization,
            "retention",
            "How long messages are kept",
            "After how many days messages in channels and direct messages are removed for good.",
            "chat delete history retention",
            &["chat.set_retention"],
            |v, _| {
                let r = v.get::<chat::model::Retention>(&())?.unwrap_or_default();
                let set =
                    [("public channels", r.public), ("private channels", r.private), ("direct messages", r.direct)];
                let says: Vec<String> =
                    set.iter().filter_map(|(what, d)| d.map(|d| format!("{d} days in {what}"))).collect();
                Ok(Some(Now::own(!says.is_empty(), if says.is_empty() { "For good".into() } else { says.join(", ") })))
            },
            |_| "/chat/settings".into(),
        ),
        s(
            Of::Organization,
            "machines",
            "Machines",
            "Your own machines that run commands and agents.",
            "runner host pool",
            &["machines.add", "machines.remove"],
            |v, _| {
                let n = v.list::<workflows::runners::Machine>(&(), None, usize::MAX)?.items.len();
                some(n, count(n, "machine", "machines", "None yet"))
            },
            |_| "/workflows/machines".into(),
        ),
        s(
            Of::Organization,
            "secrets",
            "Secrets",
            "Keys that every workflow of the organization can ask for.",
            "password token credential key environment variable",
            &["secrets.set", "secrets.remove"],
            secrets,
            |at| in_workflows("secrets", at),
        ),
        s(
            Of::Organization,
            "budget",
            "Budget",
            "The most that all work may cost.",
            "money cost limit spend dollars",
            &["budgets.set"],
            budget,
            |at| in_workflows("budgets", at),
        ),
        s(
            Of::Organization,
            "outgoing",
            "Outgoing addresses",
            "Web addresses that are told what happens here.",
            "webhook event send",
            &["outgoing.create", "outgoing.edit", "outgoing.remove"],
            |v, at| {
                if !manages(v, at)? {
                    return Ok(None);
                }
                let n = v.list::<::outgoing::Address>(&(), None, usize::MAX)?.items.len();
                some(n, count(n, "address", "addresses", "None yet"))
            },
            |_| "/outgoing".into(),
        ),
        s(
            Of::Team,
            "visibility",
            "Who can find it",
            "Who can see the team and its tickets.",
            "public private open visibility",
            &["access.change_team"],
            seen,
            |at| format!("/members/t/{}", at.name),
        ),
        s(
            Of::Team,
            "group",
            "Group it follows",
            "Whether a group of the identity provider says who is in the team, or that is decided here.",
            "scim okta entra directory sync members",
            &["access.follow_group"],
            |v, at| {
                if !manages(v, at)? {
                    return Ok(None);
                }
                let group = match v.get::<::access::groups::Follows>(&at.name)? {
                    Some(f) => v.get::<::access::groups::ProviderGroup>(&f.group)?.map(|g| g.name),
                    None => None,
                };
                Ok(Some(Now::own(
                    group.is_some(),
                    group.unwrap_or_else(|| "None: who is in it is decided here".into()),
                )))
            },
            |at| format!("/members/t/{}", at.name),
        ),
        s(
            Of::Team,
            "workflow",
            "How tickets move",
            "Statuses, types, fields, reviews, cycles, and what happens when a pull request merges.",
            "status type field estimate cycle sprint triage intake form",
            &["teams.set_workflow"],
            |v, at| {
                let f = v.get::<tickets::flow::Flow>(&at.name)?;
                let set = f.is_some();
                let f = f.unwrap_or_default();
                Ok(Some(Now::own(set, f.statuses.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", "))))
            },
            |at| team(at, "workflow"),
        ),
        s(
            Of::Team,
            "reviews",
            "Who reviews",
            "How many members review each pull request that the team is asked about.",
            "share assign rotate reviewer",
            &["pulls.set_team_reviews"],
            |v, at| {
                let n = v.get::<::pulls::reviewers::Sharing>(&at.name)?.map_or(0, |s| s.each);
                some(n as usize, count(n as usize, "member for each", "members for each", "The team as a whole"))
            },
            |at| format!("/members/t/{}", at.name),
        ),
        s(
            Of::Team,
            "policy",
            "Policy",
            "What is allowed at most here. It can only be stricter than the organization's.",
            "limit restrict security agents network",
            &["policy.set"],
            policy,
            policy_at,
        ),
        s(
            Of::Team,
            "secrets",
            "Secrets",
            "Keys that workflows of this team can ask for.",
            "password token credential key environment variable",
            &["secrets.set", "secrets.remove"],
            secrets,
            |at| in_workflows("secrets", at),
        ),
        s(
            Of::Team,
            "budget",
            "Budget",
            "The most that work of this team may cost.",
            "money cost limit spend dollars",
            &["budgets.set"],
            budget,
            |at| in_workflows("budgets", at),
        ),
        s(
            Of::Repository,
            "visibility",
            "Who can see it",
            "Who can read the code and everything about it.",
            "public private open visibility",
            &["code.set_visibility"],
            seen,
            |at| repo(at, "settings"),
        ),
        s(
            Of::Repository,
            "about",
            "Name, description and default branch",
            "What it is called, and the branch that everything starts from.",
            "rename main master archive",
            &["code.edit_repository"],
            |v, at| {
                Ok(v.get::<code::Repo>(&repo_id(at))?
                    .map(|r| Now::own(true, format!("{}, {}", r.name, r.default_branch))))
            },
            |at| repo(at, "settings"),
        ),
        s(
            Of::Repository,
            "delete-merged",
            "Branches that merged",
            "Whether a branch is deleted by itself once all that is on it has merged.",
            "delete clean stale old branch automatic",
            &["code.edit_repository"],
            |v, at| {
                let gone = v.get::<code::Repo>(&repo_id(at))?.is_some_and(|r| r.delete_merged);
                Ok(Some(Now::own(gone, if gone { "Deleted by itself" } else { "Kept" })))
            },
            |at| repo(at, "settings"),
        ),
        s(
            Of::Repository,
            "rules",
            "Rules for branches",
            "What has to be true before a branch changes: who can push, checks, approvals, evidence.",
            "protect branch approval review check merge",
            &["code.set_rule", "code.remove_rule"],
            rules,
            |at| repo(at, "rules"),
        ),
        s(
            Of::Repository,
            "labels",
            "Labels",
            "Which labels are offered for tickets about this repository.",
            "tag ticket kind category",
            &["tickets.set_labels"],
            |v, at| {
                let own = v.get::<::tickets::labels::RepositoryLabels>(&repo_id(at))?;
                let n = own.as_ref().map_or(0, |l| l.labels.len());
                some(n, count(n, "label", "labels", "None"))
            },
            |at| repo(at, "settings"),
        ),
        s(
            Of::Repository,
            "questions",
            "Questions from everyone",
            "Whether anyone who is signed in can ask questions here, while the code is public.",
            "discussion forum community support ask",
            &["questions.set_place"],
            |v, at| {
                let place = v.get::<chat::questions::QuestionPlace>(&at.scope.0)?;
                let open = place.as_ref().is_some_and(|p| p.open);
                Ok(Some(Now::own(place.is_some(), if open { "Taken" } else { "Not taken" })))
            },
            |at| repo(at, "questions"),
        ),
        s(
            Of::Repository,
            "unattended",
            "Merging without a person",
            "Which changes merge by themselves, within which limits.",
            "automatic auto merge agent risk",
            &["pulls.set_unattended", "pulls.remove_unattended"],
            |v, at| {
                if !v.policy(&at.scope)?.rule().unattended.on {
                    return Ok(Some(Now { value: "Not allowed".into(), from: From::Organization }));
                }
                let all = v.list::<::pulls::unattended::Policy>(&(repo_id(at),), None, usize::MAX)?.items;
                let n = all.iter().filter(|p| !p.removed).count();
                some(n, count(n, "policy", "policies", "Never"))
            },
            |at| repo(at, "rules"),
        ),
        s(
            Of::Repository,
            "queue",
            "Merge queue",
            "How many changes are tested together, and how often a failure is tried again.",
            "batch retry speed",
            &["queue.set"],
            |v, at| {
                let id = repo_id(at);
                let Some(r) = v.get::<code::Repo>(&id)? else { return Ok(None) };
                let line = v.get::<::queue::model::Line>(&(id, r.default_branch))?;
                let set = line.as_ref().is_some_and(|l| l.settings != ::queue::model::Settings::default());
                let s = line.map(|l| l.settings).unwrap_or_default();
                Ok(Some(Now::own(set, format!("Up to {} together, {} tests at once", s.most, s.at_once))))
            },
            |at| format!("/queue/{}/settings", at.name),
        ),
        s(
            Of::Repository,
            "evidence",
            "Evidence",
            "Whose reports count, what has to be accepted, and how long evidence is kept.",
            "proof retry trust keep days",
            &["evidence.set_policy"],
            |v, at| {
                let id = repo_id(at);
                let (own, now) = (::evidence::model::Policy::of(v, &id)?, ::evidence::model::Policy::in_force(v, &id)?);
                let from = match (own.settings == now.settings, own.version) {
                    (true, 0) => From::Beginning,
                    (true, _) => From::Here,
                    (false, 0) => From::Organization,
                    (false, _) => From::Both,
                };
                let kept = now.settings.keep_days.map_or("kept for good".into(), |d| format!("kept for {d} days"));
                let retries =
                    yes(now.settings.retries_count, "A pass after a retry counts", "Only a first pass counts");
                Ok(Some(Now { value: format!("{retries}, {kept}"), from }))
            },
            |at| format!("/evidence/r/{}/settings", at.name),
        ),
        s(
            Of::Repository,
            "mirror",
            "Mirror",
            "Another Git host that this repository follows, or that follows it.",
            "github gitlab sync copy",
            &["code.set_mirror", "code.stop_mirror"],
            |v, at| {
                if !manages(v, at)? {
                    return Ok(None);
                }
                let n = v.list::<code::mirror::Mirror>(&(repo_id(at),), None, usize::MAX)?.items.len();
                some(n, count(n, "mirror", "mirrors", "None"))
            },
            |at| repo(at, "settings"),
        ),
        s(
            Of::Repository,
            "targets",
            "Where it is deployed",
            "Places that workflows deploy to, and who has to approve that.",
            "environment production staging release",
            &["targets.set"],
            |v, at| {
                let all = v.list::<workflows::deploy::Target>(&(), None, usize::MAX)?.items;
                let n = all.iter().filter(|t| t.place == at.scope).count();
                some(n, count(n, "target", "targets", "None"))
            },
            |at| in_workflows("targets", at),
        ),
        s(
            Of::Repository,
            "policy",
            "Policy",
            "What is allowed at most here. It can only be stricter than the organization's.",
            "limit restrict security agents network",
            &["policy.set"],
            policy,
            policy_at,
        ),
        s(
            Of::Repository,
            "secrets",
            "Secrets",
            "Keys that workflows of this repository can ask for.",
            "password token credential key environment variable",
            &["secrets.set", "secrets.remove"],
            secrets,
            |at| in_workflows("secrets", at),
        ),
        s(
            Of::Repository,
            "budget",
            "Budget",
            "The most that work in this repository may cost.",
            "money cost limit spend dollars",
            &["budgets.set"],
            budget,
            |at| in_workflows("budgets", at),
        ),
        s(
            Of::Person,
            "profile",
            "Name and picture",
            "How others see you.",
            "avatar pronouns time zone hours",
            &["access.set_profile"],
            |v, _| Ok(v.get::<Member>(&v.actor().member)?.map(|m| Now::own(true, m.name))),
            |at| format!("/members/m/{}", at.scope.0.strip_prefix("member:").unwrap_or_default()),
        ),
        s(
            Of::Person,
            "notifications",
            "What reaches you",
            "What comes to your inbox, your email and your devices, and when you get a summary.",
            "notification alert mail push mute quiet summary",
            &["inbox.choose"],
            |v, _| {
                let c = v.get::<::inbox::routes::Chosen>(&v.actor().member)?;
                let n = c.as_ref().map_or(0, |c| c.routes.len());
                Ok(Some(Now::own(
                    c.is_some(),
                    count(n, "choice of your own", "choices of your own", "As for everyone"),
                )))
            },
            |_| "/inbox/settings".into(),
        ),
        s(
            Of::Person,
            "programs",
            "Connected programs",
            "Programs that act for you, and what they may do.",
            "oauth app mcp client access token api key cli",
            &["programs.remove", "access.add_token", "access.revoke_token"],
            |v, _| {
                let n = v.by::<connect::Connection>("member", &(&v.actor().member,), None, usize::MAX)?.items.len();
                some(n, count(n, "program", "programs", "None"))
            },
            |_| "/programs".into(),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Operations that change how one thing is, such as a ticket or someone's role, and are found on
    /// its own page. Everything else that sets something is a setting.
    const OF_ONE_THING: &[&str] = &[
        "access.set_sponsor",
        "account.set_recovery_code",
        "agents.set_limit",
        "approvals.set_for_agent",
        "approvals.set_for_agents",
        "assistant.set_standing",
        "chat.set_quiet",
        "chat.set_shared_members",
        "chat.set_status",
        "corrections.set_right",
        "pulls.set_aside_review",
        "security.set_credit",
        "tests.set_aside",
        "tickets.set_status",
    ];

    /// ADM-1: whoever adds a setting puts it in the list, or says here why it is none.
    #[test]
    fn every_operation_that_sets_something_is_among_the_settings() {
        let registry = crate::registry();
        let all = settings().0;
        let mut ids = BTreeSet::new();
        for s in &all {
            assert!(ids.insert((format!("{:?}", s.of), s.id)), "{} is there twice", s.id);
            assert!(s.about.ends_with('.'), "{} says in a sentence what it decides", s.id);
            assert!(!s.ops.is_empty(), "nothing changes {}", s.id);
            for op in s.ops {
                assert!(registry.ops.contains_key(op), "{} is changed by {op}, which does not exist", s.id);
            }
        }
        let said: BTreeSet<&str> =
            all.iter().flat_map(|s| s.ops.iter().copied()).chain(OF_ONE_THING.iter().copied()).collect();
        let sets = registry
            .ops
            .keys()
            .copied()
            .filter(|o| o.split_once('.').is_some_and(|(_, n)| n.starts_with("set_") || n == "set"));
        let missing: Vec<&str> = sets.filter(|o| !said.contains(o)).collect();
        assert!(missing.is_empty(), "put these in the list of settings: {missing:?}");
    }
}
