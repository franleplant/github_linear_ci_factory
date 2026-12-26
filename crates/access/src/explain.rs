use crate::model::*;
use kernel::access::{Reason, Step, names};
use kernel::*;
use rules::access::{Missing, allowed};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ExplainIn {
    pub member: String,
    /// A place such as `repo:web`, or an object in one such as `ticket:k3f9`.
    pub object: String,
    /// What they would do there. `view` if left out.
    #[serde(default)]
    pub action: Option<names::ActionName>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Explanation {
    pub allowed: bool,
    /// The answer in one sentence, with the rule that decided it.
    pub because: String,
    pub place: Scope,
    pub level: names::LevelName,
    /// Who took it away and why, if someone did and it was not given back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken: Option<Taken>,
    /// What gives them access, and then everything that limits it.
    pub steps: Vec<Step>,
}
operation!(Explain: ExplainIn => Explanation, "access.explain", "Why can they do this?", "Says whether a member can do something to an object, and which rule decides it. For yourself, or for anyone where you have manage access.");
impl Query for Explain {
    fn run(view: &View, i: ExplainIn) -> Result<Explanation, Fault> {
        let place = if view.get::<kernel::Place>(&i.object)?.is_some() || i.object == "org" {
            Scope(i.object)
        } else {
            view.place_of(&i.object)?.ok_or_else(|| Fault::not_found("such object"))?
        };
        if i.member != view.actor().member {
            view.require(&place, Level::Manage)?;
        }
        let who = view.as_system("whoever manages a place may ask about anyone", |v| v.get::<Member>(&i.member))?;
        let who = who.ok_or_else(|| Fault::not_found("such member"))?;
        // Asked about themselves, their own limits count too. Whoever they are, a person could
        // confirm it, and an agent could not.
        let actor = if who.id == view.actor().member { view.actor().clone() } else { Actor::member(&who.id, "web") };
        let decided = view.explain(&actor, &place)?;
        let action: Action = i.action.unwrap_or(names::ActionName::View).into();
        let answer = allowed(action, decided.standing, true, !who.is_agent());
        let name = |v: &View, s: &Option<Subject>| {
            v.as_system("names in the explanation of access they manage", |v| {
                Ok::<_, Fault>(match s {
                    Some(Subject::Member(m)) => v.get::<Member>(m)?.map_or("someone who left".into(), |m| m.name),
                    Some(Subject::Team(t)) => format!("the {t} team"),
                    None => "nobody".into(),
                })
            })
        };
        // What decided it: for a yes, what gives access. For a no, the tightest step.
        let tightest = decided.steps.iter().min_by_key(|s| s.level);
        let step = if answer.is_ok() { decided.steps.first() } else { tightest };
        let rule = match step {
            None => String::new(),
            Some(s) => {
                let level = serde_json::to_value(names::LevelName::from(s.level))?;
                let level = level.as_str().unwrap_or_default();
                let through = name(view, &s.through)?;
                match s.reason {
                    Reason::Role => "owners and administrators manage every place that is not a private channel".into(),
                    Reason::Visibility => "the place can be read without an invitation".into(),
                    Reason::Given => format!("they were given {level} access"),
                    Reason::Team => format!("{through} was given {level} access"),
                    Reason::Own => "it is their own".into(),
                    Reason::NotMember => "they are not in the organization".into(),
                    Reason::Nothing => "nobody gave them access".into(),
                    Reason::Sponsor => {
                        format!("an agent has no more than whoever answers for it, and {through} has {level} access")
                    }
                    Reason::Paused => "the agent is paused".into(),
                    Reason::AddedBy => {
                        format!(
                            "an agent has no more than whoever added or changed it, and {through} has {level} access"
                        )
                    }
                    Reason::AskedBy => format!("{through}, who asked, has {level} access"),
                    Reason::Closing => "the organization is being deleted".into(),
                    Reason::Audience => match &s.through {
                        None => "more people could read the answer than may see this".into(),
                        Some(_) => format!("{through} would read the answer, and may not see this"),
                    },
                    Reason::Helps => format!("{through}, who gets this help, has {level} access"),
                    Reason::Owner => format!("{through}, who answers for the workflow, has {level} access"),
                    Reason::Blocked => "someone who manages the place blocked them".into(),
                    Reason::Policy => format!("policy gives every agent {level} access there at most"),
                    Reason::Limit => format!("the access token or run is limited to {level} access"),
                }
            }
        };
        let because = match answer {
            Ok(()) => format!("{} can do this, because {rule}.", who.name),
            Err(Missing::Person) => {
                format!("{} cannot do this, because it needs a person with this level to confirm it.", who.name)
            }
            Err(Missing::Invitation) => {
                format!(
                    "{} cannot do this, because they see the place only as anyone can. They need an invitation.",
                    who.name
                )
            }
            Err(Missing::Level(l)) => {
                let needs = serde_json::to_value(names::LevelName::from(l))?;
                let needs = needs.as_str().unwrap_or_default().to_owned();
                format!("{} cannot do this. It needs {needs} access, and {rule}.", who.name)
            }
            Err(Missing::Hidden | Missing::SignIn) => format!("{} cannot do this, because {rule}.", who.name),
        };
        let taken = match answer {
            Err(Missing::Level(l)) => view.taken_from(&who.id, &place, l)?,
            Err(Missing::Hidden | Missing::Invitation) => view.taken_from(&who.id, &place, Level::Read)?,
            _ => None,
        };
        Ok(Explanation {
            taken,
            allowed: answer.is_ok(),
            because,
            place,
            level: decided.standing.level.into(),
            steps: decided.steps,
        })
    }
}
