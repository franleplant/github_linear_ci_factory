use keel_kernel::record::index;
use keel_kernel::{EventType, Fault, Level, Record, Scope, View};
use keel_rules::graph::Links;
use keel_rules::lease::{self, Lease};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Backlog,
    NotStarted,
    InProgress,
    Done,
    Cancelled,
}
impl Status {
    pub fn is_finished(self) -> bool {
        matches!(self, Status::Done | Status::Cancelled)
    }
}

/// A time-limited hold on a ticket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Hold {
    pub holder: String,
    /// Quote this to act as the holder. It goes up each time the ticket is claimed.
    pub epoch: u64,
    /// Milliseconds since 1970. Absent when the hold does not run out.
    pub until: Option<u64>,
}
impl Hold {
    pub fn lease(&self) -> Lease<String> {
        Lease { holder: self.holder.clone(), epoch: self.epoch, until: self.until.unwrap_or(u64::MAX) }
    }
}
impl From<Lease<String>> for Hold {
    fn from(l: Lease<String>) -> Self {
        Hold { holder: l.holder, epoch: l.epoch, until: (l.until != u64::MAX).then_some(l.until) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Ticket {
    pub id: String,
    pub team: String,
    pub title: String,
    pub description: String,
    pub status: Status,
    /// 0 is urgent, 4 is lowest.
    pub priority: u8,
    pub created_by: String,
    pub created_at: u64,
    /// The log position it was created at, which orders tickets of the same priority.
    pub created_seq: u64,
    pub parent: Option<String>,
    pub hold: Option<Hold>,
    /// How many times it has been claimed.
    pub claims: u64,
}
impl Ticket {
    pub fn lease(&self) -> Option<Lease<String>> {
        self.hold.as_ref().map(Hold::lease)
    }
    /// The ticket as it is at `now`. A hold that ran out counts at once, without waiting for
    /// anything to notice (LIFE-3).
    pub fn at(mut self, now: u64) -> Self {
        if self.hold.is_some() && !lease::is_valid(&self.lease(), now) {
            self.hold = None;
            if self.status == Status::InProgress {
                self.status = Status::NotStarted;
            }
        }
        self
    }
    pub fn subject(&self) -> String {
        subject(&self.id)
    }
}
pub fn subject(id: &str) -> String {
    format!("ticket:{id}")
}
impl Record for Ticket {
    const TABLE: &'static str = "ticket";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let (priority, seq) = (u64::from(self.priority), self.created_seq);
        let mut all = vec![index("open", (&self.team, self.status.is_finished(), priority, seq))];
        // Ready work is found among `free` and holds that ran out, so that a swarm asking for
        // work does not read everything already being worked on (QUAL-3).
        match &self.hold {
            Some(h) => all.push(index("held", (&self.team, h.until.unwrap_or(u64::MAX)))),
            None if self.status == Status::NotStarted => all.push(index("free", (&self.team, priority, seq))),
            None => {}
        }
        if let Some(p) = &self.parent {
            all.push(index("parent", (p,)));
        }
        all
    }
}

/// `blocker` has to finish before `blocked` can start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Block {
    pub blocker: String,
    pub blocked: String,
    /// The team of the blocked ticket, whose link this is.
    pub team: String,
}
impl Record for Block {
    const TABLE: &'static str = "ticket_block";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.blocked.clone(), self.blocker.clone())
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("blocker", (&self.blocker,))]
    }
}

/// The links as stored. Use inside `as_system` when deciding readiness: a ticket waits on work
/// the reader cannot see too, and what is shown to them is filtered afterwards.
pub struct Stored<'a, 'b>(pub &'a View<'b>);
impl Links<String> for Stored<'_, '_> {
    type Error = Fault;
    fn blockers(&mut self, t: &String) -> Result<Vec<String>, Fault> {
        Ok(self.0.list::<Block>(&(t,), None, usize::MAX)?.items.into_iter().map(|b| b.blocker).collect())
    }
    fn parent(&mut self, t: &String) -> Result<Option<String>, Fault> {
        Ok(self.0.get::<Ticket>(t)?.and_then(|t| t.parent))
    }
    fn children(&mut self, t: &String) -> Result<Vec<String>, Fault> {
        Ok(self.0.by::<Ticket>("parent", &(t,), None, usize::MAX)?.items.into_iter().map(|t| t.id).collect())
    }
    fn duplicate_of(&mut self, _: &String) -> Result<Option<String>, Fault> {
        Ok(None)
    }
    fn is_finished(&mut self, t: &String) -> Result<bool, Fault> {
        Ok(self.0.get::<Ticket>(t)?.is_none_or(|t| t.status.is_finished()))
    }
}

macro_rules! events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {$(
        #[derive(Serialize, JsonSchema)]
        pub struct $name { $(pub $f: $t),* }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
        }
    )+};
}
events! {
    Created "ticket.created" "A ticket was created." { ticket: String }
    Linked "ticket.linked" "A ticket was made to wait on another, or was given a parent." { ticket: String, other: String }
    Unlinked "ticket.unlinked" "A link between two tickets was removed." { ticket: String, other: String }
    Claimed "ticket.claimed" "Someone claimed a ticket and holds it." { ticket: String, holder: String, epoch: u64 }
    Released "ticket.released" "The holder gave a ticket back." { ticket: String, holder: String }
    Closed "ticket.closed" "A ticket was finished or cancelled." { ticket: String, status: Status }
    Reopened "ticket.reopened" "A finished or cancelled ticket was opened again." { ticket: String }
}

pub const WRITE: Level = Level::Write;
