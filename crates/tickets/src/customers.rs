//! What customers ask for: who asked, how much it matters to them and where they said it, linked to
//! tickets and goals (PLAN-17).
//!
//! Customers are kept in a place of their own, so who may see their names is set apart from who may
//! see a ticket. A ticket shows only how many want it. When the work is done, whoever is in touch
//! with a customer gets a draft, and nothing goes out until a person sends it, or a workflow that a
//! person allowed to.

use crate::model::*;
use crate::operation;
use crate::ops::Changed;
use crate::projects::{Project, ProjectState};
use kernel::access::Place;
use kernel::record::index;
use kernel::*;
use rules::customers as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// The effect that sends a message to a customer by email. A worker of the server carries it out.
pub const MAIL: &str = "customers.mail";

pub fn place() -> Scope {
    Scope("customers".into())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Customer {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    /// The member who is in touch with them, and gets the drafts.
    pub contact: String,
    /// What to know about them.
    pub note: String,
    pub by: Author,
    pub at: u64,
    pub origin: Origin,
}
impl Record for Customer {
    const TABLE: &'static str = "customer";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        place()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("name", (self.name.to_lowercase(),))];
        all.extend(self.email.iter().map(|e| index("email", (e,))));
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
impl Customer {
    pub fn subject(&self) -> String {
        format!("customer:{}", self.id)
    }
}

/// How much it matters to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Matters {
    NiceToHave,
    Important,
    /// They cannot go on without it.
    Blocking,
}
/// Where they said it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SaidIn {
    Chat,
    Email,
    /// The public form of a team.
    Form,
    /// A connected service, such as a help desk.
    Service,
    /// A call, a visit, or anywhere else.
    Elsewhere,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CustomerRequest {
    pub id: String,
    pub customer: String,
    /// What they asked for, in their words.
    pub text: String,
    pub matters: Matters,
    pub said_in: SaidIn,
    /// The message or the address where it can be read, such as `message:…` or `https://…`.
    pub link: Option<String>,
    /// The tickets and goals it is about, such as `ticket:k3f9` or `project:p4x2`.
    pub about: Vec<String>,
    pub by: Author,
    pub at: u64,
    pub origin: Origin,
}
impl Record for CustomerRequest {
    const TABLE: &'static str = "customer_request";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        place()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("customer", (&self.customer, u64::MAX - self.at))];
        all.extend(self.about.iter().map(|s| index("about", (s, u64::MAX - self.at))));
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NewsState {
    /// Nothing was sent.
    Draft,
    Sent,
    /// Nobody will send it, or the work is not done after all.
    Dropped,
}
/// A message to a customer that what they asked for is there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CustomerNews {
    pub id: String,
    pub customer: String,
    /// What was done, such as `ticket:k3f9`.
    pub about: String,
    /// The requests it answers.
    pub requests: Vec<String>,
    pub text: String,
    pub state: NewsState,
    pub at: u64,
    pub ended_by: Option<Author>,
    pub ended_at: Option<u64>,
    /// Plumbline sent it by email. Otherwise a person said that they told them.
    pub emailed: bool,
    pub origin: Origin,
}
impl Record for CustomerNews {
    const TABLE: &'static str = "customer_news";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        place()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![
            index("customer", (&self.customer, u64::MAX - self.at)),
            index("open", (self.state == NewsState::Draft, u64::MAX - self.at)),
        ]
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
/// A workflow whose runs may send messages to customers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MaySend {
    pub workflow: String,
    pub by: Author,
    pub at: u64,
}
impl Record for MaySend {
    const TABLE: &'static str = "customer_sender";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.workflow.clone()
    }
    fn scope(&self) -> Scope {
        place()
    }
}
/// Which workflow a run belongs to. Filled in by `crates/app`.
#[derive(Clone, Copy)]
pub struct WorkflowOf(pub fn(&View, &str) -> Result<Option<String>, Fault>);

/// Whether what closed a ticket has reached the people who depend on it: false while it is merged and
/// what runs in production does not have it. Filled in by `crates/app`.
#[derive(Clone, Copy)]
pub struct Shipped(pub fn(&View, &Ticket) -> Result<bool, Fault>);

crate::events! {
    CustomerSaved "customer.saved" "A customer was added or edited." { customer: String }
    CustomerRemoved "customer.removed" "A customer was removed, with everything they asked for." { customer: String }
    Asked "customer.asked" "Something that a customer asks for was recorded or edited." { customer: String, request: String }
    AskTaken "customer.request_removed" "A request of a customer was removed." { customer: String, request: String }
    Drafted "customer.news_drafted" "What a customer asked for is done, and a message to them waits to be sent." { customer: String, news: String, contact: String }
    NewsEnded "customer.news_ended" "A message to a customer was sent, or will not be." { customer: String, news: String, state: NewsState }
    SenderSet "customer.sender_changed" "A person said whether a workflow may send messages to customers." { workflow: String, allowed: bool }
}

const OPEN: &str = "whoever sees customers may know which of their requests are done, as the messages to them say it";
const WHY: &str = "how many customers want something may be known where that is, and their names not";

fn customer(v: &View, id: &str) -> Result<Customer, Fault> {
    v.get::<Customer>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such customer"))
}
fn check_email(email: Option<String>) -> Result<Option<String>, Fault> {
    let email = email.map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty());
    if email.as_ref().is_some_and(|e| !crate::intake::is_address(e)) {
        return Err(Fault::invalid("This does not look like an email address. Correct it or leave it out."));
    }
    Ok(email)
}
/// The place is there from the first customer on. Only administrators see it until they let others in.
fn open_place(tx: &mut Tx) -> Result<(), Fault> {
    let there = tx.as_system("whether there is a place for customers", |tx| tx.get::<Place>(&place().0))?;
    if there.is_some() {
        return tx.require(&place(), Level::Write);
    }
    tx.require(&Scope::org(), Level::Manage)?;
    tx.as_system("an administrator adds the first customer", |tx| {
        tx.put(&Place { scope: place(), name: "Customers".into(), visibility: Visibility::Private })
    })
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CustomerSaveIn")]
pub struct SaveIn {
    /// Which one to edit. Leave it out to add one.
    #[serde(default)]
    pub customer: Option<String>,
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
    /// The member who is in touch with them. You, if left out.
    #[serde(default)]
    pub contact: Option<String>,
    #[serde(default)]
    pub note: String,
}
operation!(Save: SaveIn => Customer, "customers.save", "Save customer", "Adds a customer, or edits one: their name, how to write to them, and who is in touch with them. Only those who were let in see customers. An administrator lets them in, with `access.give` for the place `customers`.");
impl Command for Save {
    fn run(tx: &mut Tx, i: SaveIn) -> Result<Customer, Fault> {
        open_place(tx)?;
        let name = i.name.trim().to_owned();
        if name.is_empty() || name.len() > 200 || i.note.len() > 10_000 {
            return Err(Fault::invalid("Give a name of up to 200 characters, and a note of up to 10,000."));
        }
        let old = i.customer.as_deref().map(|id| customer(tx, id)).transpose()?;
        let email = check_email(i.email)?;
        let same = |c: &Customer| old.as_ref().is_none_or(|o| o.id != c.id);
        if let Some(e) = &email
            && tx.by::<Customer>("email", &(e,), None, 2)?.items.iter().any(same)
        {
            return Err(Fault::conflict(
                "Another customer has this email address already. Use that customer, or give another address.",
            ));
        }
        let contact = match (i.contact, &old) {
            (Some(c), _) => c,
            (None, Some(o)) => o.contact.clone(),
            (None, None) => tx.actor().member.clone(),
        };
        if tx.level_for(&Actor::member(&contact, "system"), &place())? < Level::Read {
            let why = "Whoever is in touch with a customer has to be able to see customers. Let them in first.";
            return Err(Fault::invalid(why));
        }
        let origin = tx.origin(&place(), &[&name, &i.note], old.as_ref().map(|o| &o.origin))?;
        let c = Customer {
            id: old.as_ref().map_or_else(|| tx.new_id()[..8].to_owned(), |o| o.id.clone()),
            name,
            email,
            contact,
            note: i.note,
            by: old.as_ref().map_or_else(|| tx.actor().author(), |o| o.by.clone()),
            at: old.as_ref().map_or(tx.now(), |o| o.at),
            origin,
        };
        tx.put(&c)?;
        tx.emit(&place(), &c.subject(), &CustomerSaved { customer: c.id.clone() })?;
        Ok(c)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WhichCustomer")]
pub struct Which {
    pub customer: String,
}
pub struct Remove;
impl Operation for Remove {
    const NAME: &'static str = "customers.remove";
    const TITLE: &'static str = "Remove customer";
    const ABOUT: &'static str = "Removes a customer with everything they asked for and every message to them. Tickets stay, and count one customer less.";
    const DESTRUCTIVE: bool = true;
    type In = Which;
    type Out = Changed;
}
impl Command for Remove {
    fn run(tx: &mut Tx, i: Which) -> Result<Changed, Fault> {
        let c = customer(tx, &i.customer)?;
        tx.require(&place(), Level::Manage)?;
        for r in tx.by::<CustomerRequest>("customer", &(&c.id,), None, usize::MAX)?.items {
            tx.remove(&r)?;
            count(tx, &r.about)?;
        }
        for n in tx.by::<CustomerNews>("customer", &(&c.id,), None, usize::MAX)?.items {
            tx.remove(&n)?;
        }
        tx.remove(&c)?;
        tx.emit(&place(), &c.subject(), &CustomerRemoved { customer: c.id.clone() })?;
        Ok(Changed {})
    }
}

/// Keeps on each ticket and goal how many customers want it.
fn count(tx: &mut Tx, about: &[String]) -> Result<(), Fault> {
    tx.as_system(WHY, |tx| {
        for s in about {
            let all = tx.by::<CustomerRequest>("about", &(s,), None, usize::MAX)?.items;
            let who: BTreeSet<&String> = all.iter().map(|r| &r.customer).collect();
            let n = u32::try_from(who.len()).unwrap_or(u32::MAX);
            match s.split_once(':') {
                Some(("ticket", id)) => {
                    if let Some(t) = tx.get::<Ticket>(&id.to_owned())?.filter(|t| t.wanted != n) {
                        tx.put(&Ticket { wanted: n, ..t })?;
                    }
                }
                Some((_, id)) => {
                    if let Some(p) = tx.get::<Project>(&id.to_owned())?.filter(|p| p.wanted != n) {
                        tx.put(&Project { wanted: n, ..p })?;
                    }
                }
                None => {}
            }
        }
        Ok(())
    })
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CustomerAskIn")]
pub struct AskIn {
    /// Which request to edit. Leave it out to record one.
    #[serde(default)]
    pub request: Option<String>,
    pub customer: String,
    /// What they ask for, in their words.
    pub text: String,
    pub matters: Matters,
    pub said_in: SaidIn,
    /// Where it can be read, such as `message:…` or a web address.
    #[serde(default)]
    pub link: Option<String>,
    /// The tickets and goals it is about, such as `ticket:k3f9` or `project:p4x2`.
    #[serde(default)]
    pub about: Vec<String>,
}
operation!(Ask: AskIn => CustomerRequest, "customers.ask", "Record a request", "Records what a customer asks for, how much it matters to them and where they said it, and links it to tickets and goals. Those show how many customers want them.");
impl Command for Ask {
    fn run(tx: &mut Tx, i: AskIn) -> Result<CustomerRequest, Fault> {
        tx.require(&place(), Level::Write)?;
        let c = customer(tx, &i.customer)?;
        let old = match &i.request {
            Some(id) => Some(request(tx, id)?),
            None => None,
        };
        if old.as_ref().is_some_and(|o| o.customer != c.id) {
            return Err(Fault::invalid("This request is from another customer. Record a new one."));
        }
        let mut about: Vec<String> = Vec::new();
        for s in i.about {
            let there = match s.split_once(':') {
                Some(("ticket", id)) => tx.get::<Ticket>(&id.to_owned())?.is_some(),
                Some(("project", id)) => tx.get::<Project>(&id.to_owned())?.is_some(),
                _ => return Err(Fault::invalid("Link a request to tickets and projects, such as `ticket:k3f9`.")),
            };
            if !there {
                return Err(Fault::not_found("such ticket or project"));
            }
            if !about.contains(&s) {
                about.push(s);
            }
        }
        // Those they cannot see stay linked.
        for s in old.iter().flat_map(|o| &o.about) {
            if tx.place_of(s)?.is_none() && !about.contains(s) {
                about.push(s.clone());
            }
        }
        record(tx, &c, old, Said { text: i.text, matters: i.matters, said_in: i.said_in, link: i.link, about })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CustomerTicketIn")]
pub struct TicketIn {
    /// The request that the ticket is for.
    pub request: String,
    pub team: String,
    pub title: String,
    /// Everyone in the team reads it. Leave out who the customer is.
    #[serde(default)]
    pub description: String,
}
operation!(CreateTicket: TicketIn => Ticket, "customers.create_ticket", "New ticket for a request", "Creates a ticket for what a customer asks for, and links the request to it, so whoever is in touch with them hears when it is done. In a team where you cannot write it waits in triage.");
impl Command for CreateTicket {
    fn run(tx: &mut Tx, i: TicketIn) -> Result<Ticket, Fault> {
        tx.require(&place(), Level::Write)?;
        let old = request(tx, &i.request)?;
        let c = customer(tx, &old.customer)?;
        let new = serde_json::json!({
            "team": i.team, "title": i.title, "description": i.description, "unrelated": true,
        });
        let new = serde_json::from_value(new).map_err(|e| Fault::invalid(e.to_string()))?;
        let t = <crate::ops::Create as Command>::run(tx, new)?;
        let CustomerRequest { text, matters, said_in, link, mut about, .. } = old.clone();
        about.push(t.subject());
        record(tx, &c, Some(old), Said { text, matters, said_in, link, about })?;
        Ok(t)
    }
}
struct Said {
    text: String,
    matters: Matters,
    said_in: SaidIn,
    link: Option<String>,
    about: Vec<String>,
}
fn request(v: &View, id: &str) -> Result<CustomerRequest, Fault> {
    v.get::<CustomerRequest>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such request"))
}
fn record(tx: &mut Tx, c: &Customer, old: Option<CustomerRequest>, s: Said) -> Result<CustomerRequest, Fault> {
    let text = s.text.trim().to_owned();
    if text.is_empty() || text.len() > 20_000 || s.about.len() > 50 {
        return Err(Fault::invalid("Say what they ask for, in up to 20,000 characters, for up to 50 tickets."));
    }
    let link = s.link.map(|l| l.trim().to_owned()).filter(|l| !l.is_empty());
    if link
        .as_ref()
        .is_some_and(|l| l.len() > 2000 || !["https://", "http://", "message:"].iter().any(|b| l.starts_with(b)))
    {
        return Err(Fault::invalid("Give a web address, or a message such as `message:…`."));
    }
    let was = old.as_ref().map_or(Vec::new(), |o| o.about.clone());
    let mut touched = s.about.clone();
    touched.extend(old.iter().flat_map(|o| o.about.clone()));
    let r = CustomerRequest {
        id: old.as_ref().map_or_else(|| tx.new_id()[..10].to_owned(), |o| o.id.clone()),
        customer: c.id.clone(),
        origin: tx.origin(&place(), &[&text], old.as_ref().map(|o| &o.origin))?,
        text,
        matters: s.matters,
        said_in: s.said_in,
        link,
        about: s.about,
        by: old.as_ref().map_or_else(|| tx.actor().author(), |o| o.by.clone()),
        at: old.as_ref().map_or(tx.now(), |o| o.at),
    };
    tx.put(&r)?;
    count(tx, &touched)?;
    tx.emit(&place(), &c.subject(), &Asked { customer: c.id.clone(), request: r.id.clone() })?;
    if r.about != was {
        linked(tx, &r, &was)?;
    }
    Ok(r)
}
/// What they ask for may be there already, or no longer be all that they wait for.
fn linked(tx: &mut Tx, r: &CustomerRequest, was: &[String]) -> Result<(), Fault> {
    tx.as_system("whoever is in touch with a customer hears of it, also if it was done before", |tx| {
        let old = tx.by::<CustomerNews>("customer", &(&r.customer,), None, usize::MAX)?.items;
        let mut told = old.into_iter().filter(|n| n.requests.contains(&r.id)).peekable();
        if !is_there(tx, r)? {
            for n in told.filter(|n| n.state == NewsState::Draft) {
                end(tx, n, NewsState::Dropped, false)?;
            }
            return Ok(());
        }
        match r.about.iter().find(|s| !was.contains(s)) {
            Some(new) if told.peek().is_none() => draft(tx, new, &r.customer, vec![r.clone()]),
            _ => Ok(()),
        }
    })
}
/// Someone whose address is known wrote to a team by email or through its form. Called as the system.
pub(crate) fn wrote(tx: &mut Tx, t: &Ticket, email: &str, said_in: SaidIn) -> Result<(), Fault> {
    let Some(c) = tx.by::<Customer>("email", &(email,), None, 1)?.items.pop() else { return Ok(()) };
    let text = format!("{}\n\n{}", t.title, t.description);
    let s = Said { text, matters: Matters::Important, said_in, link: None, about: vec![t.subject()] };
    tx.from_outside(|tx| record(tx, &c, None, s)).map(|_| ())
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WhichCustomerRequest")]
pub struct WhichRequest {
    pub request: String,
}
pub struct TakeBack;
impl Operation for TakeBack {
    const NAME: &'static str = "customers.remove_request";
    const TITLE: &'static str = "Remove request";
    const ABOUT: &'static str = "Removes something that a customer asked for, such as one that was recorded twice.";
    const DESTRUCTIVE: bool = true;
    type In = WhichRequest;
    type Out = Changed;
}
impl Command for TakeBack {
    fn run(tx: &mut Tx, i: WhichRequest) -> Result<Changed, Fault> {
        tx.require(&place(), Level::Write)?;
        let r = request(tx, &i.request)?;
        for n in tx.by::<CustomerNews>("customer", &(&r.customer,), None, usize::MAX)?.items {
            if n.state == NewsState::Draft && n.requests == [r.id.clone()] {
                end(tx, n, NewsState::Dropped, false)?;
            }
        }
        tx.remove(&r)?;
        count(tx, &r.about)?;
        let e = AskTaken { customer: r.customer.clone(), request: r.id };
        tx.emit(&place(), &format!("customer:{}", r.customer), &e)?;
        Ok(Changed {})
    }
}

/// A request with what the reader may see of what it is about.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RequestShown {
    pub request: CustomerRequest,
    pub customer: String,
}
#[derive(Default, Serialize, Deserialize, JsonSchema)]
pub struct RequestsAbout {
    /// How many customers want it.
    pub customers: u32,
    /// Absent if the reader may not see customers.
    pub requests: Option<Vec<RequestShown>>,
    /// The reader can record requests.
    pub can_ask: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RequestsAboutIn")]
pub struct AboutIn {
    /// A ticket or a goal, such as `ticket:k3f9` or `project:p4x2`.
    pub about: String,
}
operation!(About: AboutIn => RequestsAbout, "customers.wanting", "Who wants it", "How many customers want a ticket or a goal. Those who may see customers also see who, how much it matters to them, and what they said.");
impl Query for About {
    fn run(v: &View, i: AboutIn) -> Result<RequestsAbout, Fault> {
        v.place_of(&i.about)?.ok_or_else(|| Fault::not_found("such ticket or project"))?;
        let all = v.as_system(WHY, |v| v.by::<CustomerRequest>("about", &(&i.about,), None, usize::MAX))?.items;
        let who: BTreeSet<&String> = all.iter().map(|r| &r.customer).collect();
        let customers = u32::try_from(who.len()).unwrap_or(u32::MAX);
        let level = v.level(&place())?;
        let mut requests = None;
        if level >= Level::Read {
            let mut shown = Vec::new();
            for r in v.by::<CustomerRequest>("about", &(&i.about,), None, 200)?.items {
                let name = customer(v, &r.customer)?.name;
                shown.push(RequestShown { request: seen(v, r)?, customer: name });
            }
            shown.sort_by_key(|s| std::cmp::Reverse((s.request.matters, s.request.at)));
            requests = Some(shown);
        }
        Ok(RequestsAbout { customers, requests, can_ask: level >= Level::Write })
    }
}
/// Without the tickets and goals that the reader cannot see.
fn seen(v: &View, mut r: CustomerRequest) -> Result<CustomerRequest, Fault> {
    let mut about = Vec::new();
    for s in r.about {
        if v.place_of(&s)?.is_some() {
            about.push(s);
        }
    }
    r.about = about;
    Ok(r)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CustomerRow {
    pub customer: Customer,
    pub requests: u32,
    /// Those that are not done yet.
    pub open: u32,
    /// Those that are not done yet and that they cannot go on without.
    pub blocking: u32,
    /// Messages that wait to be sent.
    pub drafts: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CustomersIn")]
pub struct ListIn {
    /// Only those with this in their name.
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub after: Option<String>,
}
operation!(List: ListIn => tx::Page<CustomerRow>, "customers.list", "Customers", "Customers by name, with how much each has asked for, what of it is still open and what they cannot go on without, and whether a message to them waits.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<tx::Page<CustomerRow>, Fault> {
        // Whoever can add the first customer sees that there are none yet.
        if v.get::<Place>(&place().0)?.is_none() && v.level(&Scope::org())? >= Level::Manage {
            return Ok(tx::Page { items: vec![], next: None });
        }
        v.require(&place(), Level::Read)?;
        let text = i.text.trim().to_lowercase();
        let page = v.by::<Customer>("name", &(), i.after.as_deref(), 100)?;
        let mut items = Vec::new();
        for c in page.items.into_iter().filter(|c| c.name.to_lowercase().contains(&text)) {
            let size = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
            let news = v.by::<CustomerNews>("customer", &(&c.id,), None, usize::MAX)?.items;
            let requests = v.by::<CustomerRequest>("customer", &(&c.id,), None, usize::MAX)?.items;
            // A message says that something is there wherever that was done, and so does this.
            let mut open = Vec::new();
            for r in &requests {
                if !v.as_system(OPEN, |v| is_there(v, r))? {
                    open.push(r.matters);
                }
            }
            items.push(CustomerRow {
                requests: size(requests.len()),
                open: size(open.len()),
                blocking: size(open.iter().filter(|m| **m == Matters::Blocking).count()),
                drafts: size(news.iter().filter(|n| n.state == NewsState::Draft).count()),
                customer: c,
            });
        }
        Ok(tx::Page { items, next: page.next })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CustomerDetail {
    pub customer: Customer,
    /// The latest first.
    pub requests: Vec<CustomerRequest>,
    pub news: Vec<CustomerNews>,
    pub can_edit: bool,
    pub can_remove: bool,
}
operation!(Get: Which => CustomerDetail, "customers.get", "Customer", "Everything a customer asked for, what it is about, and the messages to them.");
impl Query for Get {
    fn run(v: &View, i: Which) -> Result<CustomerDetail, Fault> {
        let c = customer(v, &i.customer)?;
        let all = v.by::<CustomerRequest>("customer", &(&c.id,), None, 200)?.items;
        let requests = all.into_iter().map(|r| seen(v, r)).collect::<Result<_, _>>()?;
        let mut news = v.by::<CustomerNews>("customer", &(&c.id,), None, 200)?.items;
        for n in &mut news {
            if v.place_of(&n.about)?.is_none() {
                n.about = String::new();
            }
        }
        let level = v.level(&place())?;
        Ok(CustomerDetail {
            customer: c,
            requests,
            news,
            can_edit: level >= Level::Write,
            can_remove: level >= Level::Manage,
        })
    }
}

/// Work was closed, or taken up again, or what it made reached production or left it. Whoever is in touch with a customer that wants it gets a draft
/// once all of what they asked for is over and some of it was done. Called with what it is about, such
/// as `ticket:k3f9`.
pub(crate) fn moved(tx: &mut Tx, about: &str, is_over: bool) -> Result<(), Fault> {
    tx.as_system("whoever is in touch with a customer hears of it, whoever did the work", |tx| {
        let mut by: BTreeMap<String, Vec<CustomerRequest>> = BTreeMap::new();
        for r in tx.by::<CustomerRequest>("about", &(about,), None, usize::MAX)?.items {
            by.entry(r.customer.clone()).or_default().push(r);
        }
        for (id, mut requests) in by {
            let old = tx.by::<CustomerNews>("customer", &(&id,), None, usize::MAX)?.items;
            if !is_over {
                let asked = |n: &CustomerNews| requests.iter().any(|r| n.requests.contains(&r.id));
                for n in old.into_iter().filter(|n| n.state == NewsState::Draft && asked(n)) {
                    end(tx, n, NewsState::Dropped, false)?;
                }
                continue;
            }
            // One that was told before is not told again, and one whose draft waits needs no second.
            requests.retain(|r| !old.iter().any(|n| n.state != NewsState::Dropped && n.requests.contains(&r.id)));
            let mut ready = Vec::new();
            for r in requests {
                if is_there(tx, &r)? {
                    ready.push(r);
                }
            }
            if !ready.is_empty() {
                draft(tx, about, &id, ready)?;
            }
        }
        Ok(())
    })
}
fn draft(tx: &mut Tx, about: &str, id: &str, requests: Vec<CustomerRequest>) -> Result<(), Fault> {
    let c = customer(tx, id)?;
    let words: Vec<String> = requests.iter().map(|r| format!("> {}", first_line(&r.text))).collect();
    let ticket = about.strip_prefix("ticket:").map(|t| tx.get::<Ticket>(&t.to_owned())).transpose()?.flatten();
    // Nobody asks for a fault. They told of it.
    let (asked, now) = match ticket.is_some_and(|t| t.kind == "bug") {
        true => ("you told us about this", "It is fixed now."),
        false => ("you asked us for this", "It is there now."),
    };
    let text = format!("Hello {},\n\n{asked}:\n\n{}\n\n{now}", c.name, words.join("\n"));
    let origin = match requests.iter().any(|r| r.origin.untrusted.is_some()) {
        true => tx.from_outside(|tx| tx.origin(&place(), &[&text], None))?,
        false => tx.origin(&place(), &[&text], None)?,
    };
    let n = CustomerNews {
        id: tx.new_id()[..10].to_owned(),
        customer: c.id.clone(),
        about: about.into(),
        requests: requests.into_iter().map(|r| r.id).collect(),
        text,
        state: NewsState::Draft,
        at: tx.now(),
        ended_by: None,
        ended_at: None,
        emailed: false,
        origin,
    };
    tx.put(&n)?;
    let e = Drafted { customer: c.id.clone(), news: n.id, contact: c.contact.clone() };
    tx.emit(&place(), &c.subject(), &e)
}
/// What closed this ticket reached production, or was taken back from there. Called by `crates/app`.
pub fn shipped(tx: &mut Tx, ticket: &str) -> Result<(), Fault> {
    let Some(t) = tx.get::<Ticket>(&ticket.to_owned())?.filter(|t| t.category.is_closed()) else { return Ok(()) };
    let is_out = has_shipped(tx, &t)?;
    moved(tx, &t.subject(), is_out)
}
fn has_shipped(v: &View, t: &Ticket) -> Result<bool, Fault> {
    v.service::<Shipped>().map_or(Ok(true), |s| (s.0)(v, t))
}
/// All of what it is about is over, some of it was done and not cancelled, and all that was done is out.
fn is_there(v: &View, r: &CustomerRequest) -> Result<bool, Fault> {
    let mut done = false;
    for s in &r.about {
        let (over, well) = match s.split_once(':') {
            Some(("ticket", id)) => match v.get::<Ticket>(&id.to_owned())? {
                Some(t) if t.category == Category::Done => (has_shipped(v, &t)?, true),
                Some(t) => (t.category.is_closed(), false),
                None => (true, false),
            },
            Some((_, id)) => match v.get::<Project>(&id.to_owned())? {
                Some(p) => (p.state.over(), p.state == ProjectState::Done),
                None => (true, false),
            },
            None => (true, false),
        };
        if !over {
            return Ok(false);
        }
        done |= well;
    }
    Ok(done)
}
fn first_line(text: &str) -> String {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or_default().trim();
    if line.chars().count() > 300 { line.chars().take(299).chain(['…']).collect() } else { line.into() }
}
fn end(tx: &mut Tx, mut n: CustomerNews, to: NewsState, emailed: bool) -> Result<CustomerNews, Fault> {
    n.state = to;
    n.emailed = emailed;
    n.ended_by = Some(tx.actor().author());
    n.ended_at = Some(tx.now());
    tx.put(&n)?;
    let e = NewsEnded { customer: n.customer.clone(), news: n.id.clone(), state: to };
    tx.emit(&place(), &format!("customer:{}", n.customer), &e)?;
    Ok(n)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HowTold {
    /// Plumbline sends it to their email address.
    Email,
    /// You told them yourself.
    Yourself,
    /// Nobody tells them.
    NotAtAll,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CustomerTellIn")]
pub struct TellIn {
    pub news: String,
    pub how: HowTold,
    /// What the message says. The draft as it is, if left out.
    #[serde(default)]
    pub text: Option<String>,
}
operation!(Tell: TellIn => CustomerNews, "customers.tell", "Tell customer", "Sends the message that what a customer asked for is there, or notes that you told them yourself, or that nobody will. Only a person can, or a workflow that a person allowed to.");
impl Command for Tell {
    fn run(tx: &mut Tx, i: TellIn) -> Result<CustomerNews, Fault> {
        tx.require(&place(), Level::Write)?;
        let mut n = tx.get::<CustomerNews>(&i.news)?.ok_or_else(|| Fault::not_found("such message"))?;
        let c = customer(tx, &n.customer)?;
        let sending = rule::Sending {
            in_person: tx.actor().in_person,
            allowed_workflow: is_allowed(tx)?,
            is_draft: n.state == NewsState::Draft,
        };
        match rule::send(sending) {
            rule::Send::Now => {}
            rule::Send::NeedsPerson => return Err(Fault::needs_person()),
            rule::Send::Over => return Err(Fault::conflict("This message was sent or dropped already.")),
        }
        if let Some(text) = i.text {
            if text.trim().is_empty() || text.len() > 20_000 {
                return Err(Fault::invalid("Write a message of up to 20,000 characters."));
            }
            n.origin = tx.origin(&place(), &[&text], Some(&n.origin))?;
            n.text = text;
        }
        match i.how {
            HowTold::Email => {
                if c.email.is_none() {
                    return Err(Fault::invalid(
                        "There is no email address for this customer. Add one, or tell them yourself.",
                    ));
                }
                let now = tx.now();
                tx.effect(MAIL, &place(), json!({ "news": n.id }), now)?;
                end(tx, n, NewsState::Sent, true)
            }
            HowTold::Yourself => end(tx, n, NewsState::Sent, false),
            HowTold::NotAtAll => end(tx, n, NewsState::Dropped, false),
        }
    }
}
/// Whether this is a run of a workflow that a person let send messages.
fn is_allowed(tx: &View) -> Result<bool, Fault> {
    let Some(run) = tx.actor().run.clone() else { return Ok(false) };
    let of = *tx.service::<WorkflowOf>()?;
    tx.as_system("which workflow this is a run of", |v| match (of.0)(v, &run)? {
        Some(w) => Ok(v.get::<MaySend>(&w)?.is_some()),
        None => Ok(false),
    })
}
pub struct CustomerLetter {
    pub to: String,
    /// The name of the organization.
    pub from: String,
    pub text: String,
}
/// What an email to a customer says. None if there is nothing to send any more.
pub fn letter(v: &View, asked: &serde_json::Value) -> Result<Option<CustomerLetter>, Fault> {
    let id = asked["news"].as_str().unwrap_or_default().to_owned();
    v.as_system("it goes to the customer it is for", |v| {
        let Some(n) = v.get::<CustomerNews>(&id)?.filter(|n| n.state == NewsState::Sent && n.emailed) else {
            return Ok(None);
        };
        let Some(to) = v.get::<Customer>(&n.customer)?.and_then(|c| c.email) else { return Ok(None) };
        let from = v.get::<Place>(&Scope::org().0)?.map(|p| p.name).unwrap_or_default();
        Ok(Some(CustomerLetter { to, from, text: n.text }))
    })
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CustomerSendersIn")]
pub struct SendersIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CustomerSenders {
    pub workflows: Vec<MaySend>,
    pub can_change: bool,
}
operation!(Senders: SendersIn => CustomerSenders, "customers.senders", "Workflows that write to customers", "Which workflows may send messages to customers without a person looking at each.");
impl Query for Senders {
    fn run(v: &View, _: SendersIn) -> Result<CustomerSenders, Fault> {
        v.require(&place(), Level::Read)?;
        let workflows = v.list::<MaySend>(&(), None, usize::MAX)?.items;
        Ok(CustomerSenders { workflows, can_change: v.level(&place())? >= Level::Manage })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CustomerSenderIn")]
pub struct LetIn {
    pub workflow: String,
    pub allowed: bool,
}
operation!(LetSend: LetIn => CustomerSenders, "customers.let_send", "Let a workflow write to customers", "Allows a workflow to send messages to customers without a person looking at each, or no longer. Everything it sends is on the customer's page.", NEEDS_PERSON);
impl Command for LetSend {
    fn run(tx: &mut Tx, i: LetIn) -> Result<CustomerSenders, Fault> {
        tx.require(&place(), Level::Manage)?;
        if tx.place_of(&format!("workflow:{}", i.workflow))?.is_none() {
            return Err(Fault::not_found("such workflow"));
        }
        match tx.get::<MaySend>(&i.workflow)? {
            Some(old) if !i.allowed => tx.remove(&old)?,
            None if i.allowed => {
                tx.put(&MaySend { workflow: i.workflow.clone(), by: tx.actor().author(), at: tx.now() })?;
            }
            _ => {}
        }
        let e = SenderSet { workflow: i.workflow.clone(), allowed: i.allowed };
        tx.emit(&place(), &place().0, &e)?;
        Senders::run(tx, SendersIn {})
    }
}
/// Drafts that wait for this reader, who is in touch with the customer.
pub fn drafts_for(v: &View, me: &str) -> Result<Vec<(Customer, CustomerNews)>, Fault> {
    if v.level(&place())? < Level::Write {
        return Ok(vec![]);
    }
    let mut all = Vec::new();
    for n in v.by::<CustomerNews>("open", &(true,), None, 500)?.items {
        let c = customer(v, &n.customer)?;
        if c.contact == me {
            all.push((c, n));
        }
    }
    Ok(all)
}
