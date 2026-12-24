//! People's accounts: how they sign in, their devices, and the organizations they are in (ACC-1,
//! ACC-2, ACC-9, ACC-10). They live in a log of their own, [`kernel::op::ACCOUNTS`], because a
//! person belongs to no one organization.

pub mod across;
pub mod model;
pub mod ops;
pub mod ways;

use kernel::Registry;

pub fn register(r: Registry) -> Registry {
    let r = r
        .query::<ops::Me>()
        .command::<ops::Edit>()
        .query::<ops::ListOrganizations>()
        .command::<ops::CreateOrganization>()
        .command::<ops::Join>()
        .command::<ops::RestoreOrganization>()
        .query::<ops::Devices>()
        .command::<ops::SignOut>()
        .command::<ops::RemovePasskey>()
        .command::<ops::RemovePassword>()
        .command::<ops::RemoveEmail>()
        .command::<ops::SetRecoveryCode>()
        .command::<ops::CancelRecovery>()
        .command::<ops::Delete>()
        .event::<model::AccountCreated>()
        .event::<model::SignedIn>()
        .event::<model::SignedOut>()
        .event::<model::WayInAdded>()
        .event::<model::WayInRemoved>()
        .event::<model::RecoveryStarted>()
        .event::<model::RecoveryStopped>()
        .event::<model::Recovered>()
        .event::<model::AccountDeleted>()
        // Nothing to do with the answer: a letter that cannot be sent is tried again.
        .effect(model::MAIL, |_, _, _| Ok(()));
    across::register(r)
}
