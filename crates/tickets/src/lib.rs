//! Tickets and planning: the unit of work, what it waits on, who holds it, and the plans it is
//! part of (TKT, PLAN, LIFE-3).
//!
//! `model` holds what is stored. `life` moves tickets and `links` works out what they wait on, both
//! by the rules in `crates/rules`. `outside` is what other areas report. The rest are operations.

pub mod arrive;
pub mod before;
pub mod bulk;
pub mod cause;
pub mod compact;
pub mod context;
pub mod customers;
pub mod cycles;
pub mod dashboards;
pub mod dates;
pub mod direction;
pub mod documents;
pub mod first;
pub mod flow;
pub mod free;
pub mod given;
pub mod insights;
pub mod intake;
pub mod keeps_on;
pub mod labels;
pub mod late;
pub mod life;
pub mod links;
pub mod look_again;
pub mod memory;
pub mod model;
pub mod offline;
pub mod ops;
pub mod outcome;
pub mod outside;
pub mod overlap;
pub mod projects;
pub mod proposals;
pub mod recurring;
pub mod remarks;
pub mod sent_back;
pub mod shaken;
pub mod slip;
pub mod standing;
pub mod suits;
pub mod targets;
pub mod templates;
pub mod temporary;
pub mod triage;
pub mod trust;
pub mod versions;
pub mod views;
pub mod word;
pub mod wording;
pub mod work;

use kernel::Registry;

/// Declares an operation: its name, title and description, and what goes in and out.
#[macro_export]
#[doc(hidden)]
macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal) => {
        pub struct $name;
        impl kernel::Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            type In = $in;
            type Out = $out;
        }
    };
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal, NEEDS_PERSON) => {
        pub struct $name;
        impl kernel::Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            const NEEDS_PERSON: bool = true;
            type In = $in;
            type Out = $out;
        }
    };
}

pub fn register(r: Registry) -> Registry {
    let r = r
        .command::<ops::Create>()
        .query::<ops::Get>()
        .query::<ops::List>()
        .query::<ops::History>()
        .command::<ops::Update>()
        .command::<ops::Link>()
        .command::<ops::Unlink>()
        .command::<ops::PutOff>()
        .command::<ops::Move>()
        .command::<ops::Accept>()
        .command::<bulk::Apply>()
        .query::<context::Start>()
        .query::<context::Read>()
        .command::<compact::Summarize>()
        .query::<offline::Pull>()
        .command::<offline::Sync>()
        .query::<offline::List>()
        .command::<offline::Settle>()
        .query::<work::Ready>()
        .query::<work::Why>()
        .command::<work::Claim>()
        .command::<work::ClaimNext>()
        .command::<given::Give>()
        .command::<work::Renew>()
        .command::<work::Release>()
        .command::<work::TakeOver>()
        .command::<work::HandBack>()
        .command::<work::AddNote>()
        .query::<work::Notes>()
        .command::<work::Finish>()
        .command::<word::Confirm>()
        .command::<wording::Agree>()
        .query::<wording::Wordings>()
        .command::<work::Cancel>()
        .command::<work::Reopen>()
        .command::<work::SetStatus>()
        .query::<flow::GetFlow>()
        .command::<flow::SetFlow>()
        .command::<templates::Save>()
        .command::<templates::Keep>()
        .query::<templates::Get>()
        .query::<templates::List>()
        .command::<templates::Use>()
        .command::<templates::Remove>()
        .command::<proposals::Ask>()
        .command::<proposals::Write>()
        .command::<proposals::Create>()
        .command::<proposals::Drop>()
        .query::<proposals::Get>()
        .query::<proposals::List>()
        .command::<memory::Save>()
        .command::<memory::Correct>()
        .command::<memory::Confirm>()
        .command::<memory::Retire>()
        .command::<memory::Restore>()
        .command::<memory::Accept>()
        .query::<memory::Find>()
        .query::<memory::Get>()
        .query::<memory::Words>()
        .query::<views::Show>()
        .put_again::<model::Ticket>(model::BY_CATEGORY, Some("listed"))
        .put_again::<proposals::Proposal>("proposals by who asked", None)
        .put_again::<overlap::Overlap>(overlap::MEET, None)
        .put_again::<model::Ticket>(model::BY_WORD, Some("listed"))
        .query::<views::ShowGraph>()
        .command::<views::Save>()
        .query::<views::Get>()
        .query::<views::List>()
        .command::<views::PinView>()
        .command::<views::Remove>()
        .query::<targets::ListFlagged>()
        .query::<triage::Suggest>()
        .query::<triage::Like>()
        .command::<recurring::Save>()
        .query::<recurring::Get>()
        .query::<recurring::List>()
        .command::<recurring::Remove>()
        .query::<insights::Report>()
        .query::<insights::Behind>()
        .query::<intake::ShowForm>()
        .command::<intake::Submit>()
        .command::<intake::Receive>()
        .query::<intake::Status>()
        .command::<intake::Add>()
        .command::<intake::Tell>()
        .command::<documents::Create>()
        .query::<documents::Get>()
        .query::<documents::List>()
        .command::<documents::Type>()
        .query::<documents::Since>()
        .command::<documents::Edit>()
        .command::<documents::Archive>()
        .command::<documents::MakeTicket>()
        .query::<versions::History>()
        .query::<versions::Compare>()
        .command::<versions::Restore>()
        .command::<remarks::Comment>()
        .command::<remarks::Reply>()
        .command::<remarks::Resolve>()
        .command::<trust::MarkRead>()
        .command::<trust::Check>()
        .timer("tickets.target", targets::ring)
        .timer("tickets.recurring", recurring::ring)
        .timer("tickets.late", late::ring)
        .timer("tickets.look_again", look_again::ring)
        .effect(intake::MAIL, |_, _, _| Ok(()))
        .command::<dashboards::Save>()
        .query::<dashboards::Get>()
        .query::<dashboards::List>()
        .command::<dashboards::Remove>()
        .command::<customers::Save>()
        .command::<customers::Remove>()
        .command::<customers::Ask>()
        .command::<customers::CreateTicket>()
        .command::<customers::TakeBack>()
        .query::<customers::About>()
        .query::<customers::List>()
        .query::<customers::Get>()
        .command::<customers::Tell>()
        .query::<customers::Senders>()
        .command::<customers::LetSend>()
        .effect(customers::MAIL, |_, _, _| Ok(()))
        .query::<cycles::List>()
        .query::<cycles::Get>()
        .command::<projects::Create>()
        .command::<projects::Edit>()
        .command::<projects::Post>()
        .query::<projects::Get>()
        .query::<projects::List>()
        .query::<projects::TicketsOf>()
        .query::<slip::TryWithout>()
        .command::<slip::LeaveOut>()
        .command::<slip::TakeBack>()
        .command::<late::Keep>()
        .command::<look_again::Set>()
        .command::<projects::CreateInitiative>()
        .command::<projects::EditInitiative>()
        .query::<projects::GetInitiative>()
        .query::<projects::Roadmap>()
        .query::<free::Free>()
        .query::<before::Before>()
        .command::<given::GiveOut>()
        .command::<keeps_on::KeepOn>()
        .command::<keeps_on::Stop>()
        .command::<suits::SayCanDo>()
        .query::<suits::Abilities>()
        .query::<suits::WhoCan>()
        .query::<first::Get>()
        .command::<first::Put>()
        .command::<first::End>()
        .command::<direction::Propose>()
        .query::<direction::Get>()
        .query::<direction::List>()
        .query::<direction::Mine>()
        .command::<direction::Heard>()
        .command::<direction::Alter>()
        .command::<direction::Agree>()
        .command::<direction::Drop>()
        .query::<cause::MayHave>()
        .command::<cause::Name>()
        .query::<cause::BroughtBy>()
        .query::<overlap::List>()
        .command::<overlap::Settle>()
        .timer("tickets.cycle", cycles::ring)
        .timer("tickets.compact", compact::ring)
        .timer("tickets.hold", life::hold_may_end)
        .timer("tickets.date", links::date_came)
        .timer("tickets.temporary", temporary::over);
    let r = labels::register(r);
    let r =
        dashboards::register_events(customers::register_events(overlap::register_events(cause::register_events(r))));
    let r = look_again::register_events(late::register_events(first::register_events(keeps_on::register_events(
        suits::register_events(r),
    ))));
    let r = direction::register_events(documents::register_events(r));
    let r = targets::register_events(recurring::register_events(intake::register_events(r)));
    let r = projects::register_events(cycles::register_events(views::register_events(r)));
    let r = memory::register_events(proposals::register_events(templates::register_events(r)));
    flow::said::register_events(model::said::register_events(r))
}
