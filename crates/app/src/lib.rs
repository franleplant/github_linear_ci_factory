//! The whole product as one registry. Adding an area is one line here and one in `Cargo.toml`.

mod approve;
mod ask;
mod asks;
mod assistant;
mod at_limit;
mod away;
mod beliefs;
mod bridges;
mod built_on;
mod by_agents;
mod causes;
mod checks;
mod circles;
mod corrections;
mod costs;
mod dashboards;
mod direction;
mod evidence;
mod exchanges;
pub mod export;
mod file_rules;
mod find;
mod fleet;
mod freedom;
mod guidance;
mod guides;
mod holds;
mod home;
mod import;
mod inbox;
mod keys_end;
mod lacks;
mod last_words;
mod left_behind;
mod left_over;
mod merged_before;
mod moderation;
mod moves;
mod outage;
mod overlap;
mod pulls;
mod queue;
mod reach;
mod reviews;
mod running_out;
pub mod sample;
mod sent_back;
mod services;
mod settings;
mod short;
mod sizes;
mod spotchecks;
mod steering;
mod subjects;
mod take_back;
mod template;
mod trace;
mod trouble;
mod unreliable;
mod weakened;
pub use evidence::links;
mod waits;
mod wish;

use agents::hands::Library;
pub use code::signing::{Signing, Ssh, SshAddress, sign_in_with_key};
use files::store::Files;
use kernel::Engine;
pub use kernel::Registry;
use kernel::store::Store;
use std::sync::Arc;
use workflows::in_code::Repositories;

/// The product on top of its storage: the log and state in one, large bytes in the other.
/// Search finds only what this process read, until it is given an index that servers share. Commits
/// it makes are not signed until it is given a [`Signing`] with a key.
pub fn engine(store: Arc<dyn Store>, files: Files) -> Engine {
    over(registry(), store, files)
}
/// The same with another registry, such as one with parts that are broken on purpose.
pub fn over(registry: Registry, store: Arc<dyn Store>, files: Files) -> Engine {
    Engine::new(registry, store)
        .with(code::packs::Packs::new(files.clone()))
        .with(files)
        .with(Signing::none())
        .with(Ssh(None))
        .with(pulls::merged())
        .with(pulls::around())
        .with(pulls::proposed())
        .with(template::along())
        .with(Repositories(Arc::new(checks::Trust)))
        .with(workflows::results::Reads(evidence::cases))
        .with(workflows::person::Required(checks::is_required))
        .with(workflows::authors::AgentLimits(agents::ops::limits))
        .with(workflows::triggers::Subjects(Arc::new(subjects::Subjects)))
        .with(Library(Arc::new(guides::InCode)))
        .with(links())
        .with(agents::owed::Owes(evidence::owed))
        .with(agents::people::Wrote(bridges::wrote))
        .with(pulls::others())
        .with(queue::others())
        .with(moves::ways())
        .with(code::gate::Guard { may_push: pulls::may_push, stays_clean: workflows::workbenches::stays_clean })
        .with(inbox::sources())
        .with(rulebook::Kinds(vec![
            code::ops::rules::RULES,
            ::pulls::unattended::RULES,
            ::evidence::policy::RULES,
            ::queue::ops::RULES,
            file_rules::OWNERS_OF_CODE,
            file_rules::CRITICAL_CODE,
            agents::flags::RULES,
            approvals::RULES,
            approvals::RULES_FOR_AGENTS,
            approvals::RULES_FOR_NEW,
            ::spotchecks::RULES,
            ::assistants::RULES,
            admin::policy::RULES,
            chat::standing::rules::<objects::Product>(),
        ]))
        .with(approvals::Ways { tools: approve::tools, changes: freedom::changes, same_since: freedom::same_since })
        .with(exchanges::areas())
        .with(weakened::watch())
        .with(::access::instead::Instead { by: chat::holding::for_agents, whom: chat::holding::agents_of })
        .with(agents::flags::Versions(pulls::versions))
        .with(trouble::watch())
        .with(corrections::places())
        .with(agents::hands::ForTeams(corrections::for_teams))
        .with(agents::hands::Settled(trouble::settled))
        .with(assistant::ways())
        .with(freedom::ways())
        .with(spotchecks::sources())
        .with(home::desk())
        .with(direction::workers())
        .with(reviews::sources())
        .with(away::away())
        .with(tickets::dashboards::Others(dashboards::numbers))
        .with(pulls::beyond())
        .with(tickets::customers::WorkflowOf(workflow_of))
        .with(tickets::customers::Shipped(reach::shipped))
        .with(causes::causes())
        .with(reach::merged())
        .with(import::targets())
        .with(find::sources())
        .with(export::contents())
        .with(sizes::sizes())
        .with(settings::settings())
        .with(moderation::contents())
        .with(sample::look())
        .with(fleet::areas())
        .with(take_back::undoing())
        .with(steering::areas())
        .with(::tickets::life::Pauses(steering::ticket_paused))
        .with(::tickets::standing::ByAgents(by_agents::for_goals))
        .with(::tickets::standing::HeardFrom(home::heard_from))
        .with(::tickets::standing::SaidOn(home::said_on))
        .with(::tickets::standing::ForYou(home::waits_for_me))
        .with(::tickets::word::LastOf(last_words::of))
        .with(::tickets::look_again::Found(last_words::found))
        .with(::tickets::free::Idle(home::idle))
        .with(::tickets::free::WhyLeft(home::why_stopped))
        .with(::tickets::before::LeftBy(trouble::left_by))
        .with(::agents::short::InLine(short::in_line))
        .with(::tickets::suits::Uses(home::uses))
        .with(workflows::spending::GoalOf(costs::goal_of))
        .with(admin::usage::Goals(costs::goal))
        .with(workflows::engine::Pauses(steering::run_paused))
        .with(trace::links())
        .with(::activity::Whole(part_of))
        .with(wish::wishes())
        .with(ask::thinker())
        .with(ask::ready())
        .with(::find::Indexed(Arc::new(::find::index::InMemory::default())))
}

/// Which workflow a run belongs to, for what only runs of some workflows may do.
fn workflow_of(v: &kernel::View, run: &str) -> Result<Option<String>, kernel::Fault> {
    Ok(v.get::<workflows::model::Run>(&run.to_owned())?.map(|r| r.workflow))
}

/// The one piece of work that a pull request or a question belongs to, if it is one.
fn part_of(v: &kernel::View, subject: &str) -> Result<Option<String>, kernel::Fault> {
    let Some((kind, id)) = subject.split_once(':') else { return Ok(None) };
    let about = match kind {
        "pull" => {
            let pull = id.parse::<u64>().ok().map(|n| v.get::<::pulls::Pull>(&n)).transpose()?.flatten();
            pull.map_or(vec![], |p| p.closes.iter().map(|t| format!("ticket:{t}")).collect())
        }
        "decision" => v.get::<::chat::model::Decision>(&id.to_owned())?.map_or(vec![], |d| d.about),
        _ => return Ok(None),
    };
    let mut of: Vec<String> =
        about.into_iter().filter(|a| a.starts_with("ticket:") || a.starts_with("pull:")).collect();
    let Some(one) = of.pop().filter(|_| of.is_empty()) else { return Ok(None) };
    if let Some(t) = one.strip_prefix("ticket:") {
        return Ok(v.get::<tickets::model::Ticket>(&t.to_owned())?.map(|_| one));
    }
    // A question about a pull request is part of what that is part of.
    let whole = part_of(v, &one)?;
    let pull = one.strip_prefix("pull:").and_then(|n| n.parse::<u64>().ok());
    let is_there = pull.map(|n| v.get::<::pulls::Pull>(&n)).transpose()?.flatten().is_some();
    Ok(whole.or_else(|| is_there.then_some(one)))
}

// Each area has a line of its own, the last one too, so that two can be added at once: see .gitattributes.
#[allow(clippy::let_and_return)]
pub fn registry() -> Registry {
    let r = Registry::default();
    let r = docs::register(r);
    let r = activity::register(r);
    let r = work::register(r);
    let r = outgoing::register(r);
    let r = connect::register(r);
    let r = access::register(r);
    let r = chat::register::<objects::Product>(r);
    let r = rulebook::register(r);
    let r = approvals::register(r).reaction(approve::on_event);
    let r = files::register(r);
    let r = tickets::register(r);
    let r = code::register(r);
    let r = pulls::connect(::pulls::register(r));
    let r = r
        .reaction(checks::on_branch)
        .reaction(checks::on_repository)
        .reaction(checks::on_check)
        .reaction(checks::on_reported)
        .reaction(unreliable::on_unreliable);
    let r = evidence::connect(::evidence::register(r)).timer(evidence::TRY, evidence::try_now);
    // Before the queue hears that a run ended and starts it again.
    let r = queue::connect(r);
    let r = ::queue::register(r);
    let r = security::register(r);
    let r = workflows::register(r)
        .reaction(reach::on_deployment)
        .reaction(reach::on_release)
        .reaction(bridges::on_event)
        .timer(bridges::MENTIONED, bridges::begin)
        .timer(bridges::WRITTEN, bridges::hear);
    let r = convert::register(r);
    let r = r.timer(bridges::WANTED, bridges::supply).timer(bridges::ASKED, bridges::settle);
    let r = r.timer(bridges::ELSEWHERE, bridges::is_silent);
    let r = r
        .timer(bridges::GIVEN, bridges::take_up)
        .timer(bridges::TO_PLAN, bridges::plan)
        .timer(bridges::TO_LOOK, bridges::look)
        .timer(bridges::NEXT, bridges::next);
    let r = r
        .reaction(waits::on_run)
        .reaction(waits::on_waiting)
        .reaction(waits::on_must_wait)
        .reaction(waits::on_work)
        .reaction(last_words::on_end)
        .reaction(last_words::on_done)
        .reaction(waits::on_over)
        .reaction(waits::on_decision)
        .reaction(waits::on_message)
        .reaction(guidance::on_code);
    let r = ::inbox::register(r);
    let r = ::find::register(r);
    let r = admin::register(r);
    let r = r.worker("sample", sample::work);
    let r = ::import::register(r);
    let r = agents::register(r);
    let r = ::exchanges::register(r);
    let r = conformance::register(r);
    let r = ::trouble::register(r);
    let r = ::corrections::register(r);
    let r = ::spotchecks::register(r);
    let r = ::assistants::register(r);
    let r = ::moves::register(r);
    let r = file_rules::connect(r);
    let r = freedom::connect(::freedom::register(r));
    let r = ::fleet::register(r).reaction(fleet::on_leaving);
    let r = r.reaction(asks::on_event).worker(code::map::DESCRIBE, words::work);
    let r = r.reaction(overlap::on_event).timer(overlap::COMPARE, overlap::compare);
    r
}

pub mod objects;
pub mod words;

#[cfg(test)]
mod tests {
    /// Whatever works by itself has words for the people who wait for it (ADM-12).
    #[test]
    fn every_worker_is_a_part_of_the_service_that_people_know() {
        let workers = crate::registry().workers;
        let others = ["database", "files", "mail", "sending mail", "timers", "tidying", "mirrors", "pictures"];
        for w in workers.keys().copied().chain(others).chain(["advisories", "licenses", "outgoing web requests"]) {
            assert!(admin::status::is_known(w), "say in crates/admin/src/status.rs what {w} is to people");
        }
    }
    /// Workflows know the names, and the evidence area reads what they stand for.
    #[test]
    fn every_format_that_a_step_can_name_is_read() {
        for f in workflows::definition::FORMATS {
            assert!(evidence::format::named(f).is_some(), "nothing reads {f}");
        }
        let all = serde_json::from_str::<evidence::format::Format>("\"none\"").err().map(|e| e.to_string());
        let all = all.unwrap_or_default();
        assert!(all.contains("lean"), "{all}");
        for f in all.split('`').skip(3).step_by(2) {
            assert!(workflows::definition::FORMATS.contains(&f), "a step cannot name {f}");
        }
    }

    #[test]
    fn every_name_is_used_once_and_says_what_it_does() {
        let r = super::registry();
        assert!(r.duplicates.is_empty(), "registered twice: {:?}", r.duplicates);
        for op in r.ops.values() {
            assert!(op.name.split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()), "{}", op.name);
            assert!(op.about.ends_with('.'), "{} needs a sentence about it", op.name);
        }
    }

    /// Merging keeps the lines of both sides in this file, so a line that both touched can end up
    /// here twice, and a reaction would then happen twice. Areas are covered by the names above.
    #[test]
    fn no_reaction_and_no_part_is_put_in_twice() {
        let text = include_str!("lib.rs").split("#[cfg(test)]").next().unwrap_or_default();
        for call in [".reaction(", ".with("] {
            let mut put: Vec<&str> = text.split(call).skip(1).filter_map(|x| x.split([')', '(', ';']).next()).collect();
            assert!(put.len() > 3, "{call} is written in another way now");
            put.sort_unstable();
            let twice: Vec<_> = put.windows(2).filter(|w| w[0] == w[1]).map(|w| w[0]).collect();
            assert!(twice.is_empty(), "{call}{twice:?} is there twice");
        }
    }
}
