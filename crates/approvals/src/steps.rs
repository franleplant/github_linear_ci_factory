//! Kinds of steps that people think in, such as publishing a version, instead of the operations that
//! lead to them. A step is known by what happened, so it is the same whichever way an agent takes.

use kernel::{Event, Level};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What a rule writes before the name of a step, as in `step:publish`.
pub const STEP: &str = "step:";

/// Where someone needs which access to take a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Where {
    Team,
    Repo,
    Anywhere,
}
pub(crate) struct Kind {
    pub name: &'static str,
    pub title: &'static str,
    /// How it reads in a rule, after "It asks a person before it".
    pub before: &'static str,
    /// Any of these means that the step was taken.
    pub events: &'static [&'static str],
    /// With one of these an agent can take it.
    pub operations: &'static [&'static str],
    pub needs: (Where, Level),
}
pub(crate) const STEPS: [Kind; 8] = [
    Kind {
        name: "merge",
        title: "Merge changes",
        before: "merges a change",
        events: &["pull.merged", "pull.auto_merge", "queue.added"],
        operations: &["pulls.merge", "pulls.auto_merge", "queue.add"],
        needs: (Where::Repo, Level::Write),
    },
    Kind {
        name: "publish",
        title: "Publish versions",
        before: "publishes or deletes a version",
        events: &["release.published", "release.deleted"],
        operations: &["code.create_release", "code.edit_release", "code.delete_release"],
        needs: (Where::Repo, Level::Write),
    },
    Kind {
        name: "plan",
        title: "Change plans and dates",
        before: "changes a project or a goal",
        events: &["project.created", "project.changed", "project.ended", "initiative.created", "initiative.changed"],
        operations: &["projects.create", "projects.edit", "initiatives.create", "initiatives.edit"],
        needs: (Where::Team, Level::Write),
    },
    Kind {
        name: "ticket",
        title: "Add tickets",
        before: "adds a ticket",
        events: &["ticket.created"],
        operations: &["tickets.create"],
        needs: (Where::Team, Level::Write),
    },
    Kind {
        name: "document",
        title: "Change documents",
        before: "changes what a document says",
        events: &["document.changed", "document.renamed", "document.archived"],
        operations: &["documents.edit", "documents.type", "documents.restore", "documents.archive"],
        needs: (Where::Team, Level::Write),
    },
    Kind {
        name: "access",
        title: "Change who has access",
        before: "changes who has access",
        events: &[
            "access.given",
            "team.joined",
            "team.left",
            "team.placed",
            "team.taken_out",
            "invitation.sent",
            "member.role_changed",
            "member.removed",
            "repository.visibility_changed",
        ],
        operations: &["access.give", "access.invite", "access.add_to_team", "access.set_role", "code.set_visibility"],
        needs: (Where::Anywhere, Level::Manage),
    },
    Kind {
        name: "automate",
        title: "Change agents and workflows",
        before: "changes an agent or a workflow",
        events: &["agent.saved", "workflow.saved", "workflow.turned_on"],
        operations: &["agents.save", "workflows.save", "workflows.turn_on"],
        needs: (Where::Anywhere, Level::Write),
    },
    Kind {
        name: "delete",
        title: "Delete things",
        before: "deletes something",
        events: &[
            "repository.deleted",
            "workflow.removed",
            "customer.removed",
            "secret.removed",
            "target.removed",
            "ticket.schedule_removed",
        ],
        operations: &["code.delete", "workflows.remove", "customers.remove", "secrets.remove", "targets.remove"],
        needs: (Where::Anywhere, Level::Manage),
    },
];

pub(crate) fn named(entry: &str) -> Option<&'static Kind> {
    let name = entry.strip_prefix(STEP)?;
    STEPS.iter().find(|k| k.name == name)
}
impl Kind {
    pub fn is_in(&self, happened: &[Event]) -> bool {
        happened.iter().any(|e| self.events.contains(&e.kind.as_str()))
    }
}

/// A kind of step that a rule can name.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ApprovalStep")]
pub struct Step {
    /// What a rule names it by, such as `step:publish`.
    pub name: String,
    pub title: String,
}
pub(crate) fn all() -> Vec<Step> {
    STEPS.iter().map(|k| Step { name: format!("{STEP}{}", k.name), title: k.title.into() }).collect()
}
/// What each step is made of, for the test that all of it exists.
pub fn made_of() -> impl Iterator<Item = (&'static str, &'static [&'static str], &'static [&'static str])> {
    STEPS.iter().map(|k| (k.name, k.events, k.operations))
}
