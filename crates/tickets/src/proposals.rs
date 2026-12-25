//! Breaking a goal into linked tickets (TKT-20). Someone asks, an agent writes a proposal, people
//! edit it, and only then are the tickets created.

use crate::bulk::{self, Applied, Change};
use crate::model::Ticket;
use crate::operation;
use crate::ops::Changed;
use crate::projects::Project;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    /// Someone asked, and nobody has written anything yet.
    Asked,
    /// It can be read, edited, and created.
    Written,
    Created,
    Dropped,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Proposal {
    pub id: String,
    pub team: String,
    pub goal: String,
    /// The ticket to break up. What is created becomes part of it.
    pub ticket: Option<String>,
    /// The project it is for. What is created belongs to it.
    #[serde(default)]
    pub project: Option<String>,
    pub state: ProposalState,
    pub asked_by: Author,
    pub asked_at: u64,
    /// Who should write it. Anyone can, if left out.
    pub writer: Option<String>,
    /// The run in which an agent writes it.
    #[serde(default)]
    pub run: Option<String>,
    /// Why the agent that was asked could not start.
    #[serde(default)]
    pub not_started: Option<String>,
    /// Who wrote or edited it last.
    pub written_by: Option<Author>,
    pub written_at: Option<u64>,
    /// What to know when judging it, such as what was left out and why.
    pub remarks: String,
    pub changes: Vec<Change>,
    /// The tickets it became.
    pub tickets: Vec<String>,
    pub origin: Origin,
}
impl Record for Proposal {
    const TABLE: &'static str = "ticket_proposal";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let over = matches!(self.state, ProposalState::Created | ProposalState::Dropped);
        let mut all = vec![
            index("team", (&self.team, over, u64::MAX - self.asked_at)),
            index("asker", (&self.asked_by.member, over, u64::MAX - self.asked_at)),
        ];
        all.extend(self.project.iter().map(|p| index("project", (p, over, u64::MAX - self.asked_at))));
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
crate::events! {
    ProposalAsked "proposal.asked" "Someone asked for a goal to be broken into tickets. A workflow can start an agent on this." { proposal: String, ticket: Option<String>, writer: Option<String> }
    ProposalWritten "proposal.written" "Tickets were proposed for a goal, or the proposal was edited." { proposal: String }
    ProposalCreated "proposal.created" "The tickets of a proposal were created." { proposal: String, tickets: Vec<String> }
    ProposalDropped "proposal.dropped" "A proposal for tickets was dropped." { proposal: String }
}
impl Proposal {
    pub fn subject(&self) -> String {
        format!("proposal:{}", self.id)
    }
    fn stamp(&mut self, tx: &Tx) -> Result<(), Fault> {
        let changes = serde_json::to_string(&self.changes)?;
        self.origin = tx.origin(&self.scope(), &[&self.goal, &self.remarks, &changes], Some(&self.origin))?;
        Ok(())
    }
}

operation!(Ask: AskIn => Proposal, "proposals.ask", "Break down a goal", "Asks for a goal to be broken into linked tickets. An agent proposes them, and nothing is created until someone accepts the proposal.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskIn {
    /// The team the tickets are for. Taken from `ticket` if left out.
    #[serde(default)]
    pub team: Option<String>,
    /// What should be true when all of it is done.
    pub goal: String,
    /// A ticket to break up.
    #[serde(default)]
    pub ticket: Option<String>,
    /// A project that has this goal. What is created belongs to it.
    #[serde(default)]
    pub project: Option<String>,
    /// The agent or person who should write it.
    #[serde(default)]
    pub writer: Option<String>,
}
impl Command for Ask {
    fn run(tx: &mut Tx, i: AskIn) -> Result<Proposal, Fault> {
        let ticket = match &i.ticket {
            Some(t) => Some(tx.get::<Ticket>(t)?.ok_or_else(|| Fault::not_found("such ticket"))?),
            None => None,
        };
        let team = i.team.or_else(|| ticket.as_ref().map(|t| t.team.clone()));
        let team = team.ok_or_else(|| Fault::invalid("Say which team the tickets are for."))?;
        let place = Scope::team(&team);
        tx.require(&place, Level::Write)?;
        if let Some(p) = &i.project {
            tx.get::<Project>(p)?.ok_or_else(|| Fault::not_found("such project"))?;
        }
        if i.goal.trim().is_empty() || i.goal.len() > 50_000 {
            return Err(Fault::invalid("Say what the goal is, in at most 50,000 bytes."));
        }
        if let Some(w) = &i.writer {
            crate::ops::check_member(tx, w, &team)?;
        }
        let p = Proposal {
            id: tx.new_id()[..8].to_owned(),
            origin: tx.origin(&place, &[&i.goal, "", "[]"], None)?,
            team,
            goal: i.goal,
            ticket: i.ticket,
            project: i.project,
            state: ProposalState::Asked,
            asked_by: tx.actor().author(),
            asked_at: tx.now(),
            writer: i.writer,
            run: None,
            not_started: None,
            written_by: None,
            written_at: None,
            remarks: String::new(),
            changes: vec![],
            tickets: vec![],
        };
        tx.put(&p)?;
        let e = ProposalAsked { proposal: p.id.clone(), ticket: p.ticket.clone(), writer: p.writer.clone() };
        tx.emit(&place, &p.subject(), &e)?;
        Ok(p)
    }
}
/// The agent that was asked began to write it, or could not.
pub fn began(tx: &mut Tx, mut p: Proposal, run: Result<String, String>) -> Result<(), Fault> {
    match run {
        Ok(run) => p.run = Some(run),
        Err(why) => p.not_started = Some(why),
    }
    tx.as_system("what came of asking an agent", |tx| tx.put(&p))
}
fn open(tx: &Tx, id: &str) -> Result<Proposal, Fault> {
    let p = tx.get::<Proposal>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such proposal"))?;
    tx.require(&p.scope(), Level::Write)?;
    match p.state {
        ProposalState::Created => {
            Err(Fault::conflict("The tickets of this proposal were already created.")
                .with(json!({ "tickets": p.tickets })))
        }
        ProposalState::Dropped => {
            Err(Fault::conflict("This proposal was dropped. Ask again if you want it after all."))
        }
        _ => Ok(p),
    }
}

operation!(Write: WriteIn => Proposal, "proposals.write", "Write proposal", "Proposes the tickets and links for a goal, or replaces what was proposed. Nothing is created yet. Give each ticket a name to link others to it, as $name.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WriteIn {
    pub proposal: String,
    pub changes: Vec<Change>,
    /// What to know when judging it, such as what you left out and why.
    #[serde(default)]
    pub remarks: Option<String>,
}
impl Command for Write {
    fn run(tx: &mut Tx, i: WriteIn) -> Result<Proposal, Fault> {
        let mut p = open(tx, &i.proposal)?;
        bulk::check(&i.changes)?;
        p.changes = i.changes;
        if let Some(r) = i.remarks {
            p.remarks = r;
        }
        p.stamp(tx)?;
        p.state = ProposalState::Written;
        p.written_by = Some(tx.actor().author());
        p.written_at = Some(tx.now());
        tx.put(&p)?;
        tx.emit(&p.scope(), &p.subject(), &ProposalWritten { proposal: p.id.clone() })?;
        Ok(p)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichProposal {
    pub proposal: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CreateProposedIn")]
pub struct CreateIn {
    pub proposal: String,
    /// The agent or person to whom every ticket is assigned that the proposal gives to nobody.
    #[serde(default)]
    pub give_to: Option<String>,
}
operation!(Create: CreateIn => Applied, "proposals.create", "New tickets from proposal", "Creates everything in a proposal in one step. If it was made for a ticket or a project, what is created becomes part of that. It can also give all of it to an agent, which starts on each ticket once nothing holds it up.");
impl Command for Create {
    fn run(tx: &mut Tx, i: CreateIn) -> Result<Applied, Fault> {
        let mut p = open(tx, &i.proposal)?;
        if p.state == ProposalState::Asked {
            return Err(Fault::conflict("Nothing has been proposed yet. Wait for it, or write it yourself."));
        }
        let mut changes = p.changes.clone();
        for c in &mut changes {
            if let Change::Create(new) = c
                && new.parent.is_none()
            {
                new.parent.clone_from(&p.ticket);
            }
            if let Change::Create(new) = c {
                if new.set.project.is_none() {
                    new.set.project.clone_from(&p.project);
                }
                if new.set.assignee.is_none() {
                    new.set.assignee.clone_from(&i.give_to);
                }
            }
        }
        // A person who creates them has read them.
        if !tx.is_trusted(&p.scope(), &p.origin)? && tx.allow(Action::AcceptUntrusted, &p.scope()).is_ok() {
            tx.accept(&p.scope(), &p.origin, kernel::trust::How::Directly)?;
        }
        let done = bulk::apply(tx, Some(&p.team), changes)?;
        p.state = ProposalState::Created;
        p.tickets = done.tickets.iter().map(|t| t.id.clone()).collect();
        tx.put(&p)?;
        let e = ProposalCreated { proposal: p.id.clone(), tickets: p.tickets.clone() };
        tx.emit(&p.scope(), &p.subject(), &e)?;
        Ok(done)
    }
}

operation!(Drop: WhichProposal => Changed, "proposals.drop", "Drop proposal", "Puts a proposal aside without creating anything. It can still be read.");
impl Command for Drop {
    fn run(tx: &mut Tx, i: WhichProposal) -> Result<Changed, Fault> {
        let mut p = open(tx, &i.proposal)?;
        p.state = ProposalState::Dropped;
        tx.put(&p)?;
        tx.emit(&p.scope(), &p.subject(), &ProposalDropped { proposal: p.id.clone() })?;
        Ok(Changed {})
    }
}

operation!(Get: WhichProposal => Proposal, "proposals.get", "Proposal", "What was proposed for a goal, and what became of it.");
impl Query for Get {
    fn run(v: &View, i: WhichProposal) -> Result<Proposal, Fault> {
        v.get::<Proposal>(&i.proposal)?.ok_or_else(|| Fault::not_found("such proposal"))
    }
}

operation!(List: ListIn => Page<Proposal>, "proposals.list", "Proposals", "Goals that were asked to be broken into tickets, latest first. Those still open, unless you ask for the others.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// The team that they are for. This or `project` is needed.
    #[serde(default)]
    pub team: Option<String>,
    /// Only those for this project.
    #[serde(default)]
    pub project: Option<String>,
    /// Those that were created or dropped, instead.
    #[serde(default)]
    pub over: bool,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Proposal>, Fault> {
        match (&i.team, &i.project) {
            (_, Some(p)) => {
                let mut all = v.by::<Proposal>("project", &(p, i.over), i.after.as_deref(), 50)?;
                all.items.retain(|x| i.team.as_ref().is_none_or(|t| *t == x.team));
                Ok(all)
            }
            (Some(team), None) => {
                v.require(&Scope::team(team), Level::Read)?;
                v.by::<Proposal>("team", &(team, i.over), i.after.as_deref(), 50)
            }
            (None, None) => Err(Fault::invalid("Say for which team or project.")),
        }
    }
}
