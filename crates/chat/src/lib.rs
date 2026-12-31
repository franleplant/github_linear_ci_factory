//! Chat: channels, messages, threads, and the discussion of every object (CHAT).
//!
//! A conversation is an ordered list of messages with numbers that have no gaps, so everyone sees
//! the same order and can tell when something is missing (G12). A thread and a ticket's discussion
//! are conversations too, which is why a reply is the same message wherever it is read (CHAT-6).

pub mod alike;
pub mod answers;
pub mod arrive;
pub mod asking;
pub mod cards;
pub mod channels;
pub mod decisions;
pub mod hears;
pub mod holding;
pub mod messages;
pub mod model;
pub mod objects;
pub mod order;
pub mod people;
pub mod questions;
pub mod reading;
pub mod search;
pub mod sharing;
pub mod spot;
pub mod standing;
pub mod text;

use kernel::Registry;
pub use objects::{Card, CardAction, Objects, Serves, Tone};

/// Chat needs to know about the rest of the product, which is `O`.
pub fn register<O: Objects>(r: Registry) -> Registry {
    let r = r
        .event::<arrive::MessageImported>()
        .query::<reading::Overview<O>>()
        .query::<reading::AllUnread<O>>()
        .query::<reading::Alerts<O>>()
        .query::<reading::Read<O>>()
        .query::<reading::Get<O>>()
        .query::<hears::WhoHears<O>>()
        .query::<reading::Changes<O>>()
        .query::<reading::CatchUp<O>>()
        .query::<reading::Cards<O>>()
        .query::<search::Search<O>>()
        .query::<search::Linked<O>>()
        .command::<messages::Post<O>>()
        .command::<messages::Edit<O>>()
        .command::<messages::Delete<O>>()
        .command::<messages::React<O>>()
        .command::<messages::Pin<O>>()
        .query::<messages::Pinned<O>>()
        .command::<messages::MarkRead<O>>()
        .command::<messages::MarkUnread<O>>()
        .command::<messages::Follow<O>>()
        .command::<messages::ShowDiscussion<O>>()
        .command::<messages::MakeTicket<O>>()
        .command::<messages::MakeDocument<O>>()
        .query::<channels::Channels>()
        .query::<channels::GetChannel>()
        .command::<channels::CreateChannel>()
        .command::<channels::EditChannel>()
        .command::<channels::ArchiveChannel>()
        .command::<channels::JoinChannel>()
        .command::<channels::LeaveChannel>()
        .command::<channels::AddMembers>()
        .command::<channels::RemoveMember>()
        .command::<channels::OpenDirect>()
        .command::<channels::MuteChannel>()
        .command::<order::Arrange>()
        .command::<order::SaveSection>()
        .command::<order::DeleteSection>()
        .command::<order::MuteChannels>()
        .command::<order::LeaveChannels>()
        .command::<order::KeepChannels>()
        .command::<sharing::Share>()
        .command::<sharing::StopSharing>()
        .query::<sharing::ListShared>()
        .command::<sharing::Connect>()
        .command::<sharing::SetShared>()
        .command::<sharing::Disconnect>()
        .effect(sharing::CARRY, |_, _, _| Ok(()))
        .worker("shared channels", sharing::work::<O>)
        .reaction(sharing::on_change)
        .query::<people::Status>()
        .command::<people::SetStatus>()
        .command::<people::SetQuiet>()
        .query::<people::Drafts>()
        .command::<people::SaveDraft<O>>()
        .query::<people::ListScheduled>()
        .command::<people::Schedule<O>>()
        .command::<people::Unschedule>()
        .query::<people::Groups>()
        .command::<people::SaveGroup>()
        .command::<people::DeleteGroup>()
        .query::<people::ListEmoji>()
        .command::<people::AddEmoji>()
        .command::<people::RemoveEmoji>()
        .query::<people::GetRetention>()
        .command::<people::SetRetention>()
        .query::<decisions::Decisions<O>>()
        .query::<decisions::GetDecision<O>>()
        .command::<decisions::Ask<O>>()
        .command::<decisions::Answer<O>>()
        .command::<decisions::Change<O>>()
        .query::<decisions::Answers<O>>()
        .command::<decisions::HeardAnswers<O>>()
        .command::<alike::AnswerTogether<O>>()
        .command::<decisions::Withdraw<O>>()
        .query::<questions::GetPlace<O>>()
        .command::<questions::SetPlace<O>>()
        .query::<questions::Questions<O>>()
        .query::<questions::Get<O>>()
        .command::<questions::Ask<O>>()
        .command::<questions::Rename<O>>()
        .command::<questions::Mark<O>>()
        .command::<questions::Close<O>>()
        .command::<questions::Reopen<O>>()
        .command::<questions::ToTicket<O>>()
        .reaction(questions::on_message)
        .query::<asking::Count>()
        .put_again::<model::Decision>("decisions by who asked", None)
        .query::<standing::List<O>>()
        .command::<standing::Set<O>>()
        .command::<standing::End>()
        .guard(standing::holds::<O>)
        .reaction(standing::on_access)
        .timer(people::SEND, people::on_send::<O>)
        .timer(people::EXPIRE, people::on_expire)
        .timer(decisions::DEADLINE, decisions::on_deadline)
        .command::<holding::Take>()
        .command::<holding::GiveBack>()
        .command::<holding::HandOver>()
        .query::<holding::ShowStandIns>()
        .command::<holding::SetStandIn>()
        .timer(holding::MOVE_ON, holding::on_move)
        .reaction(holding::on_leaving)
        .reaction(channels::on_access);
    model::events(r)
}
