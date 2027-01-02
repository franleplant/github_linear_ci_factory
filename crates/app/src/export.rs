//! What an export has of each area (ADM-8). A new kind of record gets a line here: in `KINDS`, or
//! in `LEFT_OUT` with the reason that people read. A test makes sure of it.

use crate::objects::Product;
use ::access::model as access;
use ::agents as a;
use ::chat as c;
use ::code::{Repo, large, life, model as code, packs};
use ::evidence::model as e;
use ::inbox as i;
use ::pulls as p;
use ::queue::model as q;
use ::rulebook;
use ::tickets as t;
use ::workflows as w;
use admin::export::{Contents, Held, How, Kind, own};
use kernel::*;
use objects::Oid;
use rules::access::Action;

pub fn contents() -> Contents {
    Contents { kinds: kinds(), left_out: LEFT_OUT, hidden }
}

/// Fields that have the bare identifier of what they are called.
const NAMED_BY_FIELD: &[&str] =
    &["run", "decision", "project", "initiative", "cycle", "document", "proposal", "template", "pull"];

/// Whether this names something that the reader cannot see: `run:x9`, a ticket such as `k3f9a`, or
/// what the field is called. Members are never hidden, or nobody could tell who did what.
fn hidden(v: &View, field: &str, s: &str) -> Result<bool, Fault> {
    let name = s.split_once('#').map_or(s, |(name, _)| name);
    if name.is_empty() || name.len() > 200 || name.contains(char::is_whitespace) {
        return Ok(false);
    }
    if let Some((kind, _)) = name.split_once(':') {
        return if kind == "member" { Ok(false) } else { is_out_of_sight(v, name) };
    }
    if NAMED_BY_FIELD.contains(&field) && is_out_of_sight(v, &format!("{field}:{name}"))? {
        return Ok(true);
    }
    Ok(t::ops::is_short_id(name) && is_out_of_sight(v, &format!("ticket:{name}"))?)
}
type Finds = fn(&View, &str) -> Result<bool, Fault>;
fn is_out_of_sight(v: &View, object: &str) -> Result<bool, Fault> {
    // Its record says best where it is now. The log knows it even when the record is gone.
    let ways: [Finds; 3] = [
        |v, o| Ok(!o.starts_with("evidence:") && <Product as c::Objects>::place(v, o)?.is_some()),
        |v, o| Ok(v.get::<Place>(&o.to_owned())?.is_some()),
        |v, o| Ok(v.place_of(o)?.is_some()),
    ];
    for is_there in ways {
        if v.as_system("only whether there is such a thing", |v| is_there(v, object))? {
            return Ok(!is_there(v, object)?);
        }
    }
    Ok(false)
}

fn kinds() -> Vec<Kind> {
    let mut all = organization();
    for more in [holds(), work(), code_and_changes(), automation(), conversations(), personal()] {
        all.extend(more);
    }
    all
}

macro_rules! kinds {
    ($($name:literal $record:ty, $own:literal, $about:literal;)+) => {
        vec![$(Kind::new::<$record>($name, $about, own($own))),+]
    };
}

/// Only an announced export has these, because reading what a hold kept takes one (ADM-14).
fn holds() -> Vec<Kind> {
    fn only_if_announced<R>() -> How<R> {
        How { own: "", seen: Some(|_, _| Ok(false)), held: |_, _| Ok(Vec::new()) }
    }
    let [holds, content] = admin::export::OF_OWNERS;
    vec![
        Kind::new::<kernel::hold::Hold>(holds, "Legal holds, with who decided them and why.", only_if_announced()),
        Kind::new::<kernel::hold::Kept>(
            content,
            "What legal holds kept: records as they were before they were changed or deleted.",
            only_if_announced(),
        ),
    ]
}

fn organization() -> Vec<Kind> {
    kinds! {
        "organization" Organization, "", "The organization's name and settings.";
        "members" Member, "id", "People and agents, also those who left.";
        "profiles" access::Profile, "member", "What members say about themselves.";
        "teams-and-places" Place, "", "Teams, repositories and channels, and who can find them.";
        "access" Grant, "", "Who was given access to what.";
        "teams-in-teams" kernel::access::Within, "", "Which team is inside of which.";
        "provider-groups" ::access::groups::ProviderGroup, "", "Groups of the identity provider, and who is in them.";
        "teams-that-follow" ::access::groups::Follows, "", "Which team follows which of those groups.";
        "team-members" kernel::access::TeamMember, "member", "Who is in which team.";
        "decided-about-content" kernel::trust::Acceptance, "by", "Content from outside that someone accepted.";
        "let-in" kernel::access::LetIn, "member", "People from outside who were let into one private place, such as their own report.";
        "publishing" kernel::reads::Publishing, "by", "What was allowed to be made public.";
        "last-here" kernel::access::Here, "member", "When each member was last here.";
        "access-review-rules" ::access::reviews::Rules, "", "When access is reviewed, and what follows if nobody confirms it.";
        "access-reviews" ::access::reviews::Review, "", "Reviews of who and what has access.";
        "access-review-answers" ::access::reviews::Entry, "", "What each review asked about, and what was answered.";
        "programs" kernel::access::Client, "member", "Programs that are connected for someone.";
        "agent-pauses" kernel::AgentHold, "by", "Agents that are paused, and why.";
        "approvals" approvals::Approval, "by", "What agents asked to be approved, and what people answered.";
        "approval-rules" approvals::Policy, "", "What agents may do only with a person's approval.";
        "asks-first" approvals::AsksFirst, "", "What one agent does only with a person's approval.";
        "new-agents-ask-first" approvals::NewAskFirst, "", "What a new agent does only with a person's approval.";
        "stopped-by-rules" rulebook::Stop, "by", "What a rule stopped someone from doing, and how often.";
        "rules" rulebook::Rule, "", "Rules for how work is done.";
        "rule-proposals" rulebook::Proposal, "by", "Rules that were proposed.";
        "rule-questions" rulebook::Question, "by", "Questions about rules.";
        "outgoing" ::outgoing::Address, "authority", "Addresses that are told what happens here, without their keys.";
        "policy" kernel::policy::Policy, "", "What is allowed at most, in the organization and in places of it.";
        "policy-history" admin::policy::PolicyVersion, "", "Every version of that.";
        "blocked" kernel::moderation::Block, "", "Who may only read, and why.";
        "limited" kernel::moderation::InvitedOnly, "", "Where only some may take part for now.";
        "locked" kernel::moderation::Lock, "", "Conversations that are locked.";
        "reports" admin::moderation::Report, "by", "Content that someone reported.";
        "standing-answer-exceptions" c::standing::AskedAgain, "", "What a person asked again, so that no answer given in advance covers it.";
        "standing-answers" c::standing::StandingAnswer, "set_by", "Kinds of questions that someone answered in advance.";
        "wanted" ::find::wish::Wanted, "by", "Work that someone said should go on, although nobody asked for it.";
        "exports" admin::export::Export, "by", "Exports that were made.";
        "imports" ::import::model::Import, "by", "What was brought in from other services.";
        "imported" ::import::model::Arrived, "", "What each thing was in the other service, and what it became here.";
        "imported-people" ::import::model::Known, "", "Who someone in another service is here.";
        "not-imported" ::import::model::Line, "", "What was not brought in, and why.";
        "import-conflicts" ::import::model::Conflict, "", "What was changed both here and there.";
    }
}

fn work() -> Vec<Kind> {
    kinds! {
        "tickets" t::model::Ticket, "created_by", "Tickets.";
        "ticket-dependencies" t::model::Block, "", "Which ticket holds up which.";
        "ticket-relations" t::model::Relation, "", "Other links between tickets.";
        "ticket-causes" t::cause::NamedCause, "by", "Which pull request brought what a ticket is about.";
        "ticket-waits" t::model::Await, "", "What else a ticket waits for.";
        "ticket-links" t::model::Outside, "", "What a ticket links to elsewhere.";
        "ticket-pull-requests" t::model::Pull, "", "Which pull request is for which ticket.";
        "ticket-notes" t::model::Note, "author", "Notes that agents and people left while working.";
        "ticket-wordings" t::wording::Wording, "by", "What tickets asked for before someone changed that.";
        "ticket-asked-back" t::wording::AskedBack, "member", "Who still has to say whether what an agent made of their ticket is right.";
        "ticket-grounds" t::shaken::Ground, "", "Which finished tickets were built on one that was opened again since.";
        "ticket-sent-back" t::sent_back::SentBack, "by", "Why someone opened a ticket again that an agent had finished.";
        "ticket-can-do" t::suits::CanDo, "by", "What agents are said to be able to do.";
        "ticket-tried" t::suits::Tried, "", "How often agents did tickets that need a skill, and how often they gave up.";
        "ticket-keeps-on" t::keeps_on::KeepsOn, "by", "Which agents take the next ticket by themselves, until when, and what they took.";
        "ticket-given" t::given::Given, "by", "Which tickets were given to an agent, and the run that began.";
        "ticket-steps" t::model::Moved, "by", "When a ticket went from one state to another.";
        "ticket-conflicts" t::offline::Conflict, "by", "Changes made without a connection that did not fit.";
        "ticket-proposals" t::proposals::Proposal, "asked_by", "Plans of tickets that were proposed.";
        "ticket-rules" t::flow::Flow, "", "The states that a team's tickets go through.";
        "ticket-templates" t::templates::Template, "changed_by", "Templates for tickets.";
        "ticket-temporary-steps" t::temporary::StepDone, "", "Small steps of a ticket that were done.";
        "ticket-phrases" t::triage::Phrase, "", "Words by which new tickets are sorted.";
        "ticket-targets" t::targets::Watch, "", "Times by which tickets have to be answered.";
        "repository-labels" t::labels::RepositoryLabels, "by", "Labels that repositories offer for tickets.";
        "recurring-tickets" t::recurring::Recurring, "owner", "Tickets that are made again and again.";
        "submissions" t::intake::Submission, "", "What came in through forms.";
        "submission-messages" t::intake::Exchange, "by", "What was said to and by whoever sent a form.";
        "cycles" t::cycles::Cycle, "", "Cycles.";
        "target-dates" t::slip::TargetMoved, "by", "Changes of the date that a project or a goal aims for.";
        "cycle-plans" t::insights::Planned, "by", "What was planned for a cycle.";
        "directions" t::direction::Direction, "", "Changes of direction: goals that were changed, and work that was stopped or taken up again.";
        "direction-parts" t::direction::DirectionPart, "", "What each change of direction meant for each ticket.";
        "projects-look-again" t::look_again::LookAgain, "by", "When someone looks again whether the goal of a project is reached.";
        "projects-late" t::late::Watched, "", "Who was told that a project will miss its target, and who said that it stays.";
        "projects-first" t::first::PutFirst, "", "Projects that were put first, why, and until when.";
        "project-goals" t::direction::GoalVersion, "", "What the goal of each project was, and from when.";
        "projects" t::projects::Project, "created_by", "Projects.";
        "project-updates" t::projects::ProjectReport, "by", "How projects were said to go.";
        "initiatives" t::projects::Initiative, "owner", "Initiatives.";
        "customers" t::customers::Customer, "by", "Customers, and who is in touch with them.";
        "customer-requests" t::customers::CustomerRequest, "by", "What customers asked for.";
        "customer-messages" t::customers::CustomerNews, "", "Messages to customers that something is there, sent or not.";
        "customer-senders" t::customers::MaySend, "by", "Workflows that a person let write to customers.";
        "dashboards" t::dashboards::Dashboard, "by", "Pages of chosen numbers and lists.";
        "documents" t::documents::Doc, "created_by", "Documents as they are now.";
        "document-edits" t::documents::DocEdit, "by", "Changes of documents.";
        "document-comments" t::remarks::DocComment, "by", "Comments on documents.";
        "document-reads" t::trust::DocRead, "member", "Which version of a document each person read last.";
        "facts" t::memory::Fact, "by", "What was kept to be remembered.";
        "guidance" t::context::Guidance, "", "What agents are told about how to work.";
        "ticket-views" t::views::SavedView, "owner", "Lists of tickets that someone saved.";
        "tracked" ::work::Work, "by", "Long pieces of work, and how far they got.";
    }
}

fn code_and_changes() -> Vec<Kind> {
    let mut all = kinds! {
        "forks" life::Fork, "by", "Which repository began as a copy of which.";
        "branches" code::Ref, "moved_by", "Branches and tags, and who moved them last.";
        "branch-rules" code::Rule, "set_by", "Rules for branches.";
        "branch-rule-versions" code::RuleVersion, "set_by", "Rules for branches as they were before.";
        "accepted-changes" ::code::accept::Accepted, "by", "Changes to rules that a person accepted.";
        "check-results" ::code::checks::CheckResult, "", "What checks said about a commit.";
        "reported-results" ::code::checks::ReportedResult, "by", "What other services said about a commit.";
        "file-locks" large::FileLock, "member", "Files that someone locked.";
        "releases" ::code::releases::Release, "made_by", "Releases. What they offer to download is in `files`.";
        "signing-keys" ::code::signing::SigningKey, "member", "Public keys that commits are signed with.";
        "found-credentials" ::code::secrets::Credential, "", "Where a credential was seen in code. It is not repeated here.";
        "vulnerabilities" ::code::parts::Vulnerability, "", "Known weaknesses in the packages that are used.";
        "security-reports" ::security::model::Report, "by", "Reports of vulnerabilities, with who was let in. The words said about them are in `messages`.";
        "advisories" ::code::advice::Advice, "by", "Advisories about vulnerabilities that were made public here.";
        "moved-repositories" ::code::transfer::MovedTo, "", "Repositories that another organization has now.";
        "mirrors" ::code::mirror::Mirror, "set_by", "Repositories kept the same as one elsewhere, without the keys.";
        "pull-request-doubts" p::doubts::Doubt, "", "What the author of a pull request was unsure of, and what people said about it.";
        "pull-requests" p::Pull, "author", "Pull requests.";
        "pull-request-versions" p::model::Version, "by", "What each push to a pull request changed.";
        "pull-request-reviews" p::model::Review, "by", "Reviews.";
        "pull-request-threads" p::comments::Thread, "by", "Comments on lines. The words are in `messages`.";
        "pull-request-handovers" p::hand::Handoff, "by", "Pull requests that were given to someone else.";
        "review-sharing" p::reviewers::Sharing, "", "How teams share reviews.";
        "unattended-policies" p::unattended::Policy, "set_by", "What may merge without a person.";
        "unattended-policy-versions" p::unattended::PolicyVersion, "set_by", "The same as it was before.";
        "merge-queues" q::Line, "", "Merge queues.";
        "merge-queue-entries" q::Entry, "by", "What was in a merge queue.";
        "merge-queue-tests" q::Test, "", "What a merge queue tested together.";
        "claims" e::Claim, "by", "Claims about the code.";
        "claim-states" e::State, "", "How each claim stands.";
        "claim-history" e::Point, "", "How claims stood before.";
        "claim-evidence" e::Match, "by", "Which result speaks for which claim.";
        "claim-vouches" e::Vouch, "by", "Claims that a person vouched for.";
        "claims-not-shown" evidence::owed::NotShown, "by", "Claims that nothing shows, as someone said, and why.";
        "claim-objections" e::Against, "by", "Reports against claims.";
        "accepted-warnings" e::WarningAccepted, "by", "Warnings about evidence that someone accepted.";
        "critical-code" e::Pick, "by", "Code that is marked as critical.";
        "evidence-policies" e::Policy, "set_by", "Which evidence a change needs.";
    };
    all.push(Kind::new::<Repo>(
        "repository-settings",
        "Repositories with their settings. Their contents are in `repositories`, for Git.",
        How { held: repository, ..own("created_by") },
    ));
    all.push(Kind::new::<large::LargeFile>(
        "large-files",
        "Which large files a repository has. They are in its folder, where Git LFS looks for them.",
        How { held: large_file, ..own("added_by") },
    ));
    all.push(Kind::new::<e::Batch>(
        "evidence",
        "Reports of tests, proofs and measurements.",
        How { held: |_, b| Ok(vec![kept(format!("reports/{}", b.id), b.report())]), ..own("by") },
    ));
    all
}

fn automation() -> Vec<Kind> {
    let mut all = kinds! {
        "steering" ::fleet::steer::Steering, "by", "What paused, stopped or reprioritized the work of many agents.";
        "workflows" w::model::Workflow, "owner", "Workflows.";
        "workflow-versions" w::model::Version, "by", "What each version of a workflow does.";
        "workflows-in-code" w::in_code::InCode, "", "Workflows that a repository defines.";
        "workflows-on-branches" w::in_code::OnBranch, "by", "The same on other branches.";
        "workflow-starts" w::model::Considered, "", "Events that could have started a workflow, and whether they did.";
        "workflow-problems" w::trouble::Trouble, "", "What is wrong with a workflow.";
        "runs" w::model::Run, "asked_by", "Runs of workflows.";
        "run-steps" w::model::StepRun, "", "What each step of a run did.";
        "checks" w::model::Check, "", "Checks that runs report.";
        "budgets" w::model::Money, "", "Budgets, and what was spent.";
        "spending" w::spending::DayOf, "", "What was spent on each day, on what and for whom.";
        "spending-on-goals" w::spending::ForGoal, "", "What was spent on each goal on each day.";
        "usual-costs" w::jumps::Pace, "", "What each agent and workflow cost on the last days, and whether anyone looked at a jump.";
        "emergency-stops" w::model::Stop, "by", "When everything was stopped.";
        "run-files" w::kept::Artifact, "", "Which run made which file.";
        "file-origins" w::origin::Origin, "", "Signed statements of what a file was built from.";
        "test-results" w::results::Suite, "", "Results of tests.";
        "unreliable-tests" w::results::Unsteady, "owner", "Tests that sometimes fail for no reason.";
        "deployment-targets" w::deploy::Target, "", "Where things are deployed.";
        "deployments" w::deploy::Deployment, "asked_by", "What was deployed, when and where.";
        "terminals" w::doors::Door, "opened_by", "When someone opened a terminal in a run.";
        "machines" w::runners::Machine, "added_by", "Machines that run steps, without their keys.";
        "secrets" w::secrets::Secret, "set_by", "Names of secrets and who may use them, without their values.";
        "workbench-secrets" w::entrusted::Entrusted, "by", "Who may have which secret in their workbenches, without its value.";
        "connections" a::connections::Connection, "connected_by", "Connected services, without their keys.";
        "model-providers" a::providers::Provider, "connected_by", "Connected model providers, without their keys.";
        "model-outages" a::outage::Outage, "", "Models that do not answer now, while work waits for them.";
        "stopped-services" a::stopped::Stopped, "", "Connected services that agents cannot use now, while work waits for them.";
        "access-asked-for" a::lacks::AccessAsk, "", "Access that agents asked for, and what was refused.";
        "model-uses" a::uses::Uses, "", "Which parts of Plumbline may send content to a model.";
        "agents" a::ops::Agent, "", "How agents are set up.";
        "agent-versions" a::ops::AgentVersion, "by", "The same as it was before.";
        "agent-comparisons" a::compare::Comparison, "by", "Versions of agents that were compared.";
        "agent-flags" a::flags::Flag, "", "Odd behavior of agents.";
        "agent-flag-rules" a::flags::Policy, "", "What happens when an agent behaves oddly, now and before.";
        "agent-quality" a::quality::Change, "", "How the work of agents turned out.";
        "agent-memory" a::memory::Entry, "", "What agents remember.";
        "agent-programs" a::program::AgentProgram, "set_by", "Programs that agents work with, such as Claude Code.";
        "agent-program-versions" a::program::Version, "set_by", "The same as it was before.";
        "agent-corrections" corrections::Correction, "by", "What people told agents to do differently from then on.";
        "agent-corrections-given" corrections::Given, "", "Which run was told which correction.";
        "agent-corrections-told" corrections::Told, "", "Which agent was told a correction for its team, and when.";
        "agent-corrections-put-right" corrections::PutRight, "by", "What was put right because it took for granted what a correction says is wrong.";
        "agent-corrections-repaired" corrections::Repaired, "by", "Which work is done again because of a correction, and in which ticket.";
        "agent-trouble" trouble::Trouble, "", "Where agents got in each other's way.";
        "agent-freedom" freedom::Standing, "", "Which agents lost or got back what they may do without a person, and why.";
        "agent-outcomes" freedom::Outcome, "", "What became of the work of agents.";
        "spot-checks" spotchecks::Check, "", "Finished work that was drawn for a person to look at, and what they said.";
        "spot-check-shares" spotchecks::Policy, "set_by", "How much finished work is drawn.";
        "assistant-policy" assistants::AssistantPolicy, "", "Whether people may have an agent of their own.";
    };
    all.push(Kind::new::<w::logs::StepLog>(
        "logs",
        "Which logs there are. Their lines are in `log-lines`.",
        How { held: log_lines, ..own("") },
    ));
    all.push(Kind::new::<a::work::Session>(
        "agent-sessions",
        "What agents worked on.",
        How { seen: Some(|v, s| may_read_record(v, &s.run)), ..own("") },
    ));
    all.push(Kind::new::<a::work::Entry>(
        "agent-transcripts",
        "What agents were told, said and did, step by step.",
        How { seen: Some(|v, e| may_read_record(v, &e.run)), ..own("") },
    ));
    all
}

fn conversations() -> Vec<Kind> {
    let mut all = kinds! {
        "channels" c::model::Channel, "created_by", "Channels and direct conversations.";
        "channel-order" c::order::Order, "member", "How you arranged your channels.";
        "channel-members" c::model::Joined, "member", "Who is in which channel.";
        "channel-teams" c::channels::TeamJoined, "", "Teams that are in a channel.";
        "conversations" c::model::Conversation, "", "Threads, and discussions of tickets, pull requests and runs.";
        "messages" c::model::Message, "by", "Messages and comments.";
        "reactions" c::model::Reaction, "member", "Reactions to messages.";
        "decisions" c::model::Decision, "asked_by", "Decisions, with who chose what.";
        "public-questions" c::questions::Question, "by", "Questions and discussions about public repositories.";
        "question-places" c::questions::QuestionPlace, "", "Which repositories take questions.";
        "statuses" c::model::Presence, "member", "Statuses and working hours.";
        "groups" c::model::Group, "created_by", "Groups of members to mention.";
        "emoji" c::model::Emoji, "by", "The organization's own emoji.";
        "message-retention" c::model::Retention, "", "How long messages are kept.";
    };
    all.push(Kind::new::<files::File>(
        "file-list",
        "What was uploaded or made by runs. The contents are in `files`.",
        How { held: |_, f| Ok(vec![kept(format!("files/{}/{}", f.id, f.name), &f.hash)]), ..own("by") },
    ));
    all
}

/// Only in the export of the person they belong to.
fn personal() -> Vec<Kind> {
    kinds! {
        "drafts" c::model::Draft, "member", "What you have not sent yet.";
        "review-comments-not-sent" p::kept::Unsent, "member", "Comments you keep for reviews and have not sent.";
        "stand-ins" c::holding::StandIn, "member", "Who answers what you are asked, and until when.";
        "agents-handed-on" ::access::handing::HandedOn, "from", "Agents that went from one person to another together.";
        "decided-for-you" ::access::instead::Settled, "whose", "What others decided about your agents.";
        "inbox-saved" i::saved::Saved, "member", "What you saved for later, with your notes.";
        "scheduled-messages" c::model::Scheduled, "actor", "Messages that are to be sent later.";
        "read-positions" c::model::Reading, "member", "How far you read each conversation.";
        "mentions" c::model::Alert, "member", "Messages that were for you.";
        "inbox" i::model::Item, "member", "What you were told.";
        "inbox-settings" i::routes::Chosen, "member", "How you want to be told.";
        "following" i::model::Follow, "member", "What you follow and what you muted.";
        "questions" ::find::ask::Question, "member", "What you asked, with the answers.";
        "pinned-views" t::views::Pin, "member", "Lists of tickets that you pinned.";
        "own-agent" assistants::Assistant, "member", "Your own agent, and where you talk with it.";
        "own-agent-asked" assistants::Handed, "member", "What your own agent asked of others.";
        "own-agent-watches" assistants::Standing, "member", "What your own agent looks at for you.";
        "moved-work" moves::Move, "member", "Work that you moved between here and your own machine.";
    }
}

fn kept(path: String, hash: &str) -> Held {
    Held::Kept { path, hash: hash.into() }
}
/// The same right as for reading the record in the app (FAC-13).
fn may_read_record(v: &View, run: &str) -> Result<bool, Fault> {
    let Some(run) = v.get::<w::model::Run>(&run.to_owned())? else { return Ok(false) };
    Ok(v.allow(Action::ViewTranscript, &run.place).is_ok() && w::ops::may_know(v, &run.id).is_ok())
}
fn log_lines(v: &View, log: &w::logs::StepLog) -> Result<Vec<Held>, Fault> {
    let path = |n: usize| format!("log-lines/{}/{}-{}-{}/{:04}.log", log.run, log.at, log.item, log.attempt, n + 1);
    Ok(w::logs::contents(v, log)?.iter().enumerate().map(|(n, h)| kept(path(n), h)).collect())
}

/// The folder that a repository's name leads to. Two can have had the same name, if one is gone.
fn folder(r: &Repo) -> String {
    if r.is_here() { format!("repositories/{}.git", r.name) } else { format!("repositories/{}-{}.git", r.name, r.id) }
}
/// A bare repository as Git itself keeps it, so that it can be cloned from where it is.
fn repository(v: &View, r: &Repo) -> Result<Vec<Held>, Fault> {
    let at = folder(r);
    let made = |name: &str, text: String| Held::Made { path: format!("{at}/{name}"), text };
    let mut refs: Vec<(String, Oid)> = Vec::new();
    for x in v.list::<code::Ref>(&(&r.id,), None, usize::MAX)?.items {
        refs.push((x.name().to_owned(), x.target()));
    }
    refs.sort();
    let mut all = vec![
        made("HEAD", format!("ref: refs/heads/{}\n", r.default_branch)),
        made("config", "[core]\n\trepositoryformatversion = 0\n\tfilemode = true\n\tbare = true\n".into()),
        made("description", format!("{}\n", r.description.replace(['\n', '\r'], " "))),
        made("packed-refs", refs.iter().map(|(name, id)| format!("{id} {name}\n")).collect()),
        Held::Folder(format!("{at}/refs/heads")),
        Held::Folder(format!("{at}/objects/pack")),
    ];
    for (pack, index) in packs::kept(v, &r.id)? {
        let name = pack.get(..40).unwrap_or(&pack).to_owned();
        all.push(kept(format!("{at}/objects/pack/pack-{name}.pack"), &pack));
        all.push(kept(format!("{at}/objects/pack/pack-{name}.idx"), &index));
    }
    Ok(all)
}
fn large_file(v: &View, f: &large::LargeFile) -> Result<Vec<Held>, Fault> {
    let Some(r) = v.get::<Repo>(&f.repo)? else { return Ok(vec![]) };
    let (a, b) = (f.hash.get(..2).unwrap_or_default(), f.hash.get(2..4).unwrap_or_default());
    Ok(vec![kept(format!("{}/lfs/objects/{a}/{b}/{}", folder(&r), f.hash), &f.hash)])
}

const KEYS: &str = "Passwords, access tokens, keys, invitations, and values of secrets.";
const AGAIN: &str = "What Plumbline works out by itself from the rest or needs only for a while, such as search indexes, caches, counters and work that is waiting.";
const OTHERS: &str = "What connects this organization with another one: shared channels and offers of repositories. What was written in them is in `messages`.";
const SENT: &str = "What was sent to outgoing addresses.";
const RETOLD: &str = "What a model retold of what agents wrote to each other, which is in `messages`, `ticket-notes` and `agent-sessions`.";
const ADDED: &str =
    "What the agents that added or changed another agent could do at that time. Who did so is in `history`.";
const UNPUSHED: &str =
    "Work in a workbench that was not pushed. It is kept for some days, for whoever opened the workbench.";
/// Tables that are not in any export, each with the reason, which is in the archive too.
const LEFT_OUT: &[(&str, &str)] = &[
    ("agent_counts", ADDED),
    ("agent_change_failed", AGAIN),
    ("agent_thought", AGAIN),
    ("move_pushed", AGAIN),
    ("trouble_directs", AGAIN),
    ("trouble_failures", AGAIN),
    ("trouble_forbids", AGAIN),
    ("trouble_leaves", AGAIN),
    ("trouble_turns", AGAIN),
    ("trouble_waits", AGAIN),
    ("added_from_outside", AGAIN),
    ("advised", AGAIN),
    ("branch_rule_trial", AGAIN),
    ("evidence_overview", AGAIN),
    ("standing_answer_held", AGAIN),
    ("standing_answer_uses", AGAIN),
    ("evidence_position", AGAIN),
    ("workflow_authors", AGAIN),
    ("workflow_made", AGAIN),
    ("usual_code", AGAIN),
    ("evidence_pictures", AGAIN),
    ("exchange_line", AGAIN),
    ("exchange_retelling", RETOLD),
    ("exchange_talk", AGAIN),
    ("organization_closing", AGAIN),
    ("sample_project", AGAIN),
    ("agent_awaits", AGAIN),
    ("agent_draft", AGAIN),
    ("stored", AGAIN),
    ("storing", AGAIN),
    ("agent_flag_open", AGAIN),
    ("agent_refused", AGAIN),
    ("agent_rehearsal", AGAIN),
    ("chat_answering", AGAIN),
    ("chat_arrived", AGAIN),
    ("chat_cleared", AGAIN),
    ("chat_written_with", AGAIN),
    ("chat_expiry_armed", AGAIN),
    ("clearing", AGAIN),
    ("code_brought", AGAIN),
    ("code_index", AGAIN),
    ("code_index_asked", AGAIN),
    ("code_lock", AGAIN),
    ("code_asking", AGAIN),
    ("code_described", AGAIN),
    ("overlap", AGAIN),
    ("underway", AGAIN),
    ("code_looked", AGAIN),
    ("code_map", AGAIN),
    ("code_map_asked", AGAIN),
    ("code_naming", AGAIN),
    ("code_to_map", AGAIN),
    ("code_touch", AGAIN),
    ("code_to_index", AGAIN),
    ("code_to_tidy", AGAIN),
    ("conformance_found", AGAIN),
    ("conformance_landed", AGAIN),
    ("conformance_queue", AGAIN),
    ("conformance_reached", AGAIN),
    ("conformance_run", AGAIN),
    ("conformance_runs", AGAIN),
    ("conformance_ticket", AGAIN),
    ("connection_heard", AGAIN),
    ("deleted_repo", AGAIN),
    ("document_kept", AGAIN),
    ("effect", AGAIN),
    ("evidence_seen", AGAIN),
    ("evidence_unfinished", AGAIN),
    ("evidence_without", AGAIN),
    ("export_part", AGAIN),
    ("fix_copy", AGAIN),
    ("follow.behind", AGAIN),
    ("follow.reached", AGAIN),
    ("import_chunk", AGAIN),
    ("import_due", AGAIN),
    ("import_file", AGAIN),
    ("import_key", KEYS),
    ("import_name", AGAIN),
    ("import_seen", AGAIN),
    ("inbox_going", AGAIN),
    ("inbox_heard", AGAIN),
    ("inbox_out", AGAIN),
    ("inbox_sorted", AGAIN),
    ("manifest", AGAIN),
    ("own_copy", AGAIN),
    ("pack", AGAIN),
    ("pictured", AGAIN),
    ("pull_counter", AGAIN),
    ("pull_viewed", AGAIN),
    ("pushed", AGAIN),
    ("put_again", AGAIN),
    ("queue_allowance", AGAIN),
    ("queue_failure", AGAIN),
    ("queue_had", AGAIN),
    ("queue_let_go", AGAIN),
    ("queue_search", AGAIN),
    ("queue_stand_in", AGAIN),
    ("queue_takes_over", AGAIN),
    ("received", AGAIN),
    ("repo_name", AGAIN),
    ("reusable_step", AGAIN),
    ("run_desk", AGAIN),
    ("run_touched", AGAIN),
    ("split_step", AGAIN),
    ("step_cache", AGAIN),
    ("step_log_part", AGAIN),
    ("suggestion", AGAIN),
    ("visit", AGAIN),
    ("workflow_tried", AGAIN),
    ("workflow_usage", AGAIN),
    ("connection_key", KEYS),
    ("door_holder", KEYS),
    ("inbox_device", KEYS),
    ("invitation", KEYS),
    ("machine_key", KEYS),
    ("model_provider_key", KEYS),
    ("provisioned", KEYS),
    ("secret_value", KEYS),
    ("single_sign_on", KEYS),
    ("taken", KEYS),
    ("token", KEYS),
    ("channel_linked", OTHERS),
    ("channel_shared", OTHERS),
    ("repo_arrival", OTHERS),
    ("repo_offer", OTHERS),
    ("visitor", OTHERS),
    ("outgoing_delivery", SENT),
    ("workbench_unpushed", UNPUSHED),
];
