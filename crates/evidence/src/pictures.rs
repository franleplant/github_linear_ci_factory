//! Pictures from a recording, one for each thing that happens in it, for agents and others who
//! cannot play a video (MCP-13). They are taken outside this crate, by whoever does [`TAKE`].

use crate::format::{Kind, Recording};
use crate::model::*;
use crate::ops::one;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use files::File;
use files::store::Files;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Asks for the pictures of a recording. The payload has its `hash` and `media`, and `moments`:
/// where to look, in milliseconds, each with a second try in case the video ends before.
/// The answer has `taken`, with a [`Taken`] for each, or `problem`.
pub const TAKE: &str = "evidence.pictures";
/// How many are taken of one recording. A longer one has them further apart.
const MOST: usize = 60;
/// Without captions and length, one is taken each time this has passed.
const APART: u64 = 5_000;
/// How long before the next thing happens it can be seen what the one before led to.
const BEFORE: u64 = 100;
/// How many are answered at once.
const PAGE: usize = 6;

/// One picture that was taken.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Taken {
    /// When it is from.
    pub at: u64,
    pub hash: String,
    pub media: String,
    pub size: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pictures {
    /// The file of the recording.
    pub of: String,
    pub repo: String,
    pub by: Author,
    /// They are still being taken.
    pub taking: bool,
    pub problem: Option<String>,
    /// When each is from, and its file, in order.
    pub taken: Vec<(u64, String)>,
}
impl Record for Pictures {
    const TABLE: &'static str = "evidence_pictures";
    type Key = String;
    fn key(&self) -> String {
        self.of.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// What happens in a recording, in order: when it begins, the time to look at, and what it is.
fn steps(r: &Recording) -> Vec<(u64, u64, String)> {
    let told = if r.captions.is_empty() { &r.chapters } else { &r.captions };
    let mut told: Vec<(u64, String)> = told.iter().map(|m| (m.at, m.text.clone())).collect();
    told.sort_by_key(|m| m.0);
    if told.is_empty() {
        let apart = r.length.map_or(APART, |l| (l / MOST as u64).max(APART));
        let many = r.length.map_or(MOST as u64, |l| (l / apart + 1).min(MOST as u64));
        told = (0..many).map(|n| (n * apart, String::new())).collect();
        return told.into_iter().map(|(at, text)| (at, at, text)).collect();
    }
    let ends = told.iter().skip(1).map(|m| Some(m.0)).chain([r.length]).collect::<Vec<_>>();
    let look = |at: u64, end: Option<u64>| end.map_or(at, |e| e.saturating_sub(BEFORE)).max(at);
    told.into_iter().zip(ends).map(|((at, text), end)| (at, look(at, end), text)).collect()
}

/// Asks for pictures of a recording that has just come in.
pub(crate) fn wanted(tx: &mut Tx, b: &Batch, r: &Recording) -> Result<(), Fault> {
    let Some(f) = r.file.as_ref().map(|f| tx.get::<File>(f)).transpose()?.flatten() else { return Ok(()) };
    if !f.media.starts_with("video/") {
        return Ok(());
    }
    let steps = steps(r);
    let moments: Vec<_> = steps.iter().step_by(steps.len().div_ceil(MOST).max(1)).map(|s| (s.1, s.0)).collect();
    let work = json!({ "of": f.id, "hash": f.hash, "media": f.media, "moments": moments });
    let (of, repo, by) = (f.id, b.repo.clone(), f.by);
    tx.put(&Pictures { of, repo, by, taking: true, problem: None, taken: vec![] })?;
    tx.effect(TAKE, &b.scope(), work, tx.now())?;
    Ok(())
}
pub(crate) fn taken(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let of = payload["of"].as_str().unwrap_or_default().to_owned();
    // It may have been removed while they were taken.
    let Some(mut p) = tx.get::<Pictures>(&of)? else { return Ok(()) };
    p.taking = false;
    p.problem = result["problem"].as_str().map(Into::into);
    let all: Vec<Taken> = serde_json::from_value(result["taken"].clone()).unwrap_or_default();
    for t in all {
        let name = format!("{}.{:03}.jpg", t.at / 1000, t.at % 1000);
        let (id, by, at) = (tx.new_id(), p.by.clone(), tx.now());
        tx.put(&File { id: id.clone(), place: p.scope(), name, media: t.media, size: t.size, hash: t.hash, by, at })?;
        p.taken.push((t.at, id));
    }
    p.taken.sort();
    tx.put(&p)
}
/// Removes them together with their recording.
pub(crate) fn forget(tx: &mut Tx, file: &str) -> Result<(), Fault> {
    let Some(p) = tx.get::<Pictures>(&file.to_owned())? else { return Ok(()) };
    for (_, id) in &p.taken {
        files::remove(tx, id)?;
    }
    tx.remove(&p)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PicturesIn {
    /// The recording or screenshot, such as `k3f9a.0`.
    pub evidence: String,
    /// The step to begin with, counted from 0.
    #[serde(default)]
    pub from: u32,
}
/// Something that happens in a recording, and what it looked like.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SeenStep {
    /// Milliseconds from the start.
    pub at: u64,
    /// What happens.
    pub text: String,
    /// The part of the recording it belongs to.
    pub chapter: Option<String>,
    pub picture: Option<Picture>,
}
/// A still picture.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "StillPicture")]
pub struct Picture {
    pub file: String,
    /// The moment it shows, at the end of the step. Milliseconds from the start.
    pub at: u64,
    pub media: String,
    /// The picture itself, in base64. Left out over MCP, where it comes as a picture, and if it is over 2 MB.
    pub base64: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PicturesOut {
    pub name: String,
    /// All of it in words.
    pub account: String,
    pub steps: Vec<SeenStep>,
    /// The step to go on with.
    pub next: Option<u32>,
    /// Why there are no pictures, if there are none.
    pub missing: Option<String>,
}
fn picture(v: &View, id: &str, at: u64) -> Result<Option<Picture>, Fault> {
    let Some(f) = v.get::<File>(&id.to_owned())? else { return Ok(None) };
    let bytes = if f.size <= files::INLINE { Some(v.service::<Files>()?.read(&f.hash)?) } else { None };
    Ok(Some(Picture { file: f.id, at, media: f.media, base64: bytes.map(|b| STANDARD.encode(b)) }))
}

operation!(Show: PicturesIn => PicturesOut, "evidence.pictures", "Pictures of a recording", "What happens in a recording, step by step, with a still picture of each. For whoever cannot play a video. A screenshot is shown as it is.");
impl Query for Show {
    fn run(v: &View, i: PicturesIn) -> Result<PicturesOut, Fault> {
        let (_, item, _) = one(v, &i.evidence)?;
        let none = || {
            let why = "This is not a recording or a screenshot. evidence.get has all there is to it.";
            Fault::invalid(why)
        };
        let r = item.recording.filter(|_| item.kind != Kind::Output).ok_or_else(none)?;
        let mut out =
            PicturesOut { name: item.name, account: r.account.clone(), steps: vec![], next: None, missing: None };
        let file = r.file.clone().unwrap_or_default();
        if item.kind == Kind::Screenshot {
            let picture = picture(v, &file, 0)?;
            if picture.is_none() {
                out.missing = Some("The picture is gone.".into());
            }
            out.steps.push(SeenStep { at: 0, text: r.scene, chapter: None, picture });
            return Ok(out);
        }
        let found = v.get::<Pictures>(&file)?;
        out.missing = match &found {
            None => Some("No pictures were taken of this recording.".into()),
            Some(p) if p.taking => Some("The pictures are being taken. Ask again in a moment.".into()),
            Some(p) => p.problem.clone(),
        };
        let taken = found.map(|p| p.taken).unwrap_or_default();
        let mut all = steps(&r);
        if out.missing.is_none() && r.captions.is_empty() && r.chapters.is_empty() {
            // Nobody said what happens or how long it is, so there are as many steps as pictures.
            all.truncate(taken.len());
        }
        let from = (i.from as usize).min(all.len());
        out.next = (from + PAGE < all.len()).then_some((from + PAGE) as u32);
        for (n, (at, look, text)) in all.iter().enumerate().skip(from).take(PAGE) {
            let end = all.get(n + 1).map_or(u64::MAX, |s| s.0);
            let of = taken.iter().rev().find(|t| t.0 >= *at && (t.0 < end || t.0 == *look));
            let picture = of.map(|(at, id)| picture(v, id, *at)).transpose()?.flatten();
            let chapter = r.chapters.iter().filter(|c| c.at <= *at).max_by_key(|c| c.at).map(|c| c.text.clone());
            out.steps.push(SeenStep { at: *at, text: text.clone(), chapter, picture });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::Moment;

    fn recording(captions: &[u64], length: Option<u64>) -> Recording {
        let captions = captions.iter().map(|at| Moment { at: *at, text: format!("at {at}") }).collect();
        let (scene, account) = (String::new(), String::new());
        let (side, file, text, script) = (None, None, None, None);
        Recording { scene, side, file, text, chapters: vec![], captions, length, account, script }
    }
    fn looks(r: &Recording) -> Vec<(u64, u64)> {
        steps(r).into_iter().map(|s| (s.0, s.1)).collect()
    }

    #[test]
    fn each_step_is_looked_at_just_before_the_next_and_never_before_it_begins() {
        let r = recording(&[3000, 1000, 3050], Some(9000));
        assert_eq!(looks(&r), [(1000, 2900), (3000, 3000), (3050, 8900)]);
        assert_eq!(looks(&recording(&[1000], None)), [(1000, 1000)]);
        assert_eq!(looks(&recording(&[], Some(12_000))), [(0, 0), (5000, 5000), (10_000, 10_000)]);
        assert_eq!(looks(&recording(&[], None)).len(), MOST);
        assert_eq!(looks(&recording(&[], Some(3_600_000))).len(), MOST);
    }
}
