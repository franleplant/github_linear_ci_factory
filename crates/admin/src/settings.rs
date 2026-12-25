//! Every setting there is, in one place that can be searched (ADM-1). The areas keep their own
//! settings and the screens to change them. What the app says about each is what is shown here:
//! its value now, where that value comes from, and where it is changed.

use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "SettingsOf")]
pub enum Of {
    Organization,
    Team,
    Repository,
    /// Your own.
    Person,
}

/// A kind of setting.
#[derive(Clone, Copy)]
pub struct Setting {
    pub of: Of,
    /// Never changes, because links go to it.
    pub id: &'static str,
    pub name: &'static str,
    /// What it decides, in a sentence.
    pub about: &'static str,
    /// Other words that someone may look for.
    pub words: &'static str,
    /// The operations that change it.
    pub ops: &'static [&'static str],
    /// What holds now at a place. None if whoever asks may not know.
    pub now: fn(&View, &At) -> Result<Option<Now>, Fault>,
    pub address: fn(&At) -> String,
}
pub struct Settings(pub Vec<Setting>);

/// The place whose settings are read.
pub struct At {
    pub scope: Scope,
    /// What it is called in addresses: a repository's name, a team's handle.
    pub name: String,
}

/// What holds now, in plain words.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SettingNow")]
pub struct Now {
    pub value: String,
    pub from: From,
}
impl Now {
    /// What this place set itself, or else what everyone begins with.
    pub fn own(set: bool, value: impl Into<String>) -> Now {
        Now { value: value.into(), from: if set { From::Here } else { From::Beginning } }
    }
}
/// Where a value comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "SettingFrom")]
pub enum From {
    /// It was set here.
    Here,
    /// The organization set it, for this place too.
    Organization,
    /// Both the organization and this place ask for something.
    Both,
    /// Nobody set it. It is what everyone begins with.
    #[default]
    Beginning,
}

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<List>()
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SettingsIn {
    /// Such as `repo:site` or `team:core`. The organization's and your own, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
    /// Only settings that have all these words in their name, description or value. Without a
    /// place it looks through those of teams and repositories too, and says what each is for.
    #[serde(default)]
    pub words: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SettingsOut {
    pub groups: Vec<Group>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SettingsGroup")]
pub struct Group {
    pub of: Of,
    /// Left out where it is about any team or repository.
    pub place: Option<Scope>,
    pub settings: Vec<Shown>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SettingShown")]
pub struct Shown {
    pub id: String,
    pub name: String,
    pub about: String,
    /// Left out where no one team or repository is meant.
    pub now: Option<Now>,
    /// Where in Plumbline it is changed.
    pub address: Option<String>,
    /// The operations that change it.
    pub ops: Vec<String>,
}
operation!(List: SettingsIn => SettingsOut, "settings.list", "Settings", "Every setting of the organization, a team, a repository or yourself: what holds now, where that comes from, and how to change it. Can be searched.");
impl Query for List {
    fn run(v: &View, i: SettingsIn) -> Result<SettingsOut, Fault> {
        let all = &v.service::<Settings>()?.0;
        let words: Vec<String> = i.words.iter().flat_map(|w| w.split_whitespace()).map(str::to_lowercase).collect();
        // One and several of something are the same to whoever looks for it.
        let words: Vec<&str> = words
            .iter()
            .map(|w| w.strip_suffix("es").filter(|x| x.len() > 3).or(w.strip_suffix('s')).unwrap_or(w))
            .collect();
        let me = Scope::member(&v.actor().member);
        let places = match &i.place {
            Some(p) => vec![(of(p)?, Some(p.clone()))],
            None if words.is_empty() => vec![(Of::Organization, Some(Scope::org())), (Of::Person, Some(me))],
            None => vec![
                (Of::Organization, Some(Scope::org())),
                (Of::Team, None),
                (Of::Repository, None),
                (Of::Person, Some(me)),
            ],
        };
        // Without being asked for, what belongs to all members is not refused to a guest, but left out.
        let left_out = i.place.is_none() && v.level(&Scope::org())? < Level::Read;
        let mut groups = Vec::new();
        for (of, place) in places {
            if left_out && of == Of::Organization {
                continue;
            }
            let at = place.as_ref().map(|p| at(v, p)).transpose()?;
            let mut settings = Vec::new();
            for s in all.iter().filter(|s| s.of == of) {
                let now = match &at {
                    None => None,
                    // What someone may not know is left out rather than shown as empty.
                    Some(at) => match (s.now)(v, at)? {
                        None => continue,
                        now => now,
                    },
                };
                let value = now.as_ref().map(|n| n.value.as_str()).unwrap_or_default();
                let text = format!("{} {} {} {value}", s.name, s.about, s.words).to_lowercase();
                if words.iter().all(|w| text.contains(w)) {
                    settings.push(Shown {
                        id: s.id.into(),
                        name: s.name.into(),
                        about: s.about.into(),
                        now,
                        address: at.as_ref().map(s.address),
                        ops: s.ops.iter().map(|o| (*o).into()).collect(),
                    });
                }
            }
            if !settings.is_empty() {
                groups.push(Group { of, place, settings });
            }
        }
        Ok(SettingsOut { groups })
    }
}
fn of(p: &Scope) -> Result<Of, Fault> {
    match p.0.split_once(':') {
        None if *p == Scope::org() => Ok(Of::Organization),
        Some(("team", _)) => Ok(Of::Team),
        Some(("repo", _)) => Ok(Of::Repository),
        Some(("member", _)) => Ok(Of::Person),
        _ => Err(Fault::invalid("Name the organization, a team, a repository or yourself.")),
    }
}
fn at(v: &View, p: &Scope) -> Result<At, Fault> {
    // The same answer whether it is hidden or not there.
    let missing = || Fault::not_found("such team or repository");
    if v.level(p)? < Level::Read {
        return Err(if *p == Scope::org() {
            v.require(p, Level::Read).err().unwrap_or_else(missing)
        } else {
            missing()
        });
    }
    let name = match p.0.split_once(':') {
        Some(("team", handle)) => handle.to_owned(),
        Some(("repo", _)) => v.get::<Place>(&p.0)?.ok_or_else(missing)?.name,
        _ => String::new(),
    };
    Ok(At { scope: p.clone(), name })
}
