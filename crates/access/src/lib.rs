//! Members, teams, access, tokens, trust and the audit log (ACC). What decides access is in
//! `kernel::access` and `rules::access`. This is how people and agents see and change it.

pub mod account;
pub mod audit;
pub mod closing;
pub mod explain;
pub mod groups;
pub mod handing;
pub mod held_up;
pub mod instead;
pub mod invitations;
pub mod members;
pub mod model;
pub mod nested;
pub mod reviews;
pub mod sso;
pub mod teams;
pub mod tokens;

pub use members::found;

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    account::register(r)
        .query::<members::Me>()
        .query::<members::Members>()
        .query::<members::Get>()
        .query::<members::Who>()
        .query::<members::Picture>()
        .query::<members::Pictures>()
        .command::<members::AddMember>()
        .command::<members::SetProfile>()
        .command::<members::SetRole>()
        .command::<members::RemoveMember>()
        .command::<members::HandOver>()
        .query::<handing::Before>()
        .command::<members::SetSponsor>()
        .query::<members::GetOrganization>()
        .command::<members::ChangeOrganization>()
        .query::<teams::Teams>()
        .query::<teams::GetTeam>()
        .command::<teams::CreateTeam>()
        .command::<teams::ChangeTeam>()
        .command::<teams::AddToTeam>()
        .command::<nested::PlaceTeam>()
        .query::<groups::Groups>()
        .command::<groups::FollowGroup>()
        .reaction(groups::on_member)
        .command::<teams::RemoveFromTeam>()
        .query::<teams::WhoHasAccess>()
        .command::<teams::GiveAccess>()
        .query::<invitations::Invitations>()
        .command::<invitations::Invite>()
        .command::<invitations::Withdraw>()
        .query::<tokens::Tokens>()
        .command::<tokens::AddToken>()
        .command::<tokens::KeepTokens>()
        .command::<tokens::LetTokensEnd>()
        .command::<tokens::RevokeToken>()
        .query::<explain::Explain>()
        .query::<audit::Audit>()
        .query::<held_up::HeldUp>()
        .query::<reviews::GetRules>()
        .command::<reviews::SetRules>()
        .command::<reviews::StartReview>()
        .query::<reviews::Reviews>()
        .query::<reviews::GetReview>()
        .command::<reviews::AnswerReview>()
        .timer(reviews::START, reviews::on_start)
        .timer(reviews::DUE, reviews::on_due)
        .query::<sso::GetSingleSignOn>()
        .command::<sso::SetSingleSignOn>()
        .command::<sso::SetProvisioning>()
        .event::<model::SingleSignOnChanged>()
        .event::<model::ProvisioningChanged>()
        .event::<model::MemberAdded>()
        .event::<model::MemberChanged>()
        .event::<model::MemberRemoved>()
        .event::<model::RoleChanged>()
        .event::<model::SponsorChanged>()
        .event::<model::AgentsHandedOver>()
        .event::<model::OrganizationChanged>()
        .event::<model::OrganizationClosed>()
        .event::<model::OrganizationRestored>()
        .command::<closing::DeleteOrganization>()
        .event::<model::TeamCreated>()
        .event::<model::TeamChanged>()
        .event::<model::TeamJoined>()
        .event::<model::TeamLeft>()
        .event::<model::TeamPlaced>()
        .event::<model::TeamFollowsGroup>()
        .event::<model::TeamTakenOut>()
        .event::<model::AccessGiven>()
        .event::<model::Invited>()
        .event::<model::InvitationWithdrawn>()
        .event::<model::InvitationAccepted>()
        .event::<model::TokenAdded>()
        .event::<model::TokenKept>()
        .event::<model::TokenMayEnd>()
        .event::<model::TokenRevoked>()
        .event::<model::ReviewRulesChanged>()
        .event::<model::ReviewStarted>()
        .event::<model::ReviewAnswered>()
        .event::<model::ReviewOver>()
}
