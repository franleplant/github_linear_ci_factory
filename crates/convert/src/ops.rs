use crate::{Converted, Note, convert, is_pipeline};
use kernel::*;
use rules::access::Level;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use workflows::definition;
use workflows::in_code::Repositories;

pub fn register(r: Registry) -> Registry {
    r.query::<Convert>()
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConvertPipelinesIn")]
pub struct ConvertIn {
    pub repo: String,
    /// The version to read. The newest of the default branch if left out.
    #[serde(default)]
    pub commit: Option<String>,
}
/// A file with a pipeline of another service, and what it becomes.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PipelineFile")]
pub struct PipelineFile {
    pub path: String,
    pub workflows: Vec<Converted>,
    /// Why nothing could be made of it.
    pub problem: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConvertedPipelines")]
pub struct Pipelines {
    /// The version they were read from. None while the repository is empty.
    pub commit: Option<String>,
    pub files: Vec<PipelineFile>,
}

pub struct Convert;
impl Operation for Convert {
    const NAME: &'static str = "workflows.convert";
    const TITLE: &'static str = "Convert pipelines";
    const ABOUT: &'static str = "Writes the GitHub Actions and CircleCI pipelines of a repository as workflows, and lists each part that needs a person, with the reason and what to do. Nothing is saved: put the text you want in .forge/workflows with `code.edit`, or save it with `workflows.save`.";
    type In = ConvertIn;
    type Out = Pipelines;
}
impl Query for Convert {
    fn run(v: &View, i: ConvertIn) -> Result<Pipelines, Fault> {
        v.require(&Scope::repo(&i.repo), Level::Read)?;
        let commit = match i.commit {
            Some(c) => Some(c),
            None => Repositories::newest(v, &i.repo)?.map(|c| c.commit),
        };
        let Some(at) = commit.clone() else { return Ok(Pipelines { commit, files: vec![] }) };
        let code = &v.service::<Repositories>()?.0;
        let mut files = Vec::new();
        for path in code.files(v, &i.repo, &at)?.into_iter().filter(|p| is_pipeline(p)) {
            let made = match code.text(v, &i.repo, &at, &path)? {
                Some(text) => convert(&path, &text),
                None => Err("It is too long, or not text.".into()),
            };
            let (mut workflows, problem) = match made {
                Ok(w) => (w, None),
                Err(why) => (vec![], Some(why)),
            };
            for w in &mut workflows {
                checked(v, w);
            }
            files.push(PipelineFile { path, workflows, problem });
        }
        Ok(Pipelines { commit, files })
    }
}
/// What would keep it from being saved is said as well.
fn checked(v: &View, w: &mut Converted) {
    let Ok(d) = definition::read(&w.text) else { return };
    for p in workflows::ops::problems(v, &d) {
        let step = p.step.and_then(|s| d.steps.get(s)).map(|s| format!("{}: ", s.id)).unwrap_or_default();
        let part = format!("{step}{}", p.field);
        w.notes.push(Note {
            line: 0,
            part,
            why: p.message,
            instead: "Correct it before you save this workflow.".into(),
        });
    }
}
