//! Lasting facts that people and agents keep about a team's or a repository's work (TKT-16).

use crate::operation;
use crate::ops::Changed;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What a fact said before it was corrected.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Earlier {
    pub text: String,
    pub by: Author,
    pub at: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Retired {
    pub by: Author,
    pub at: u64,
    /// Why it no longer holds.
    pub reason: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Fact {
    pub id: String,
    /// The team or repository it is about.
    pub place: Scope,
    pub text: String,
    /// The word that it explains, if it is what a word means here (FAC-29).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word: Option<String>,
    /// Where it was learned, such as `ticket:k3f9` or `run:12`.
    pub source: Option<String>,
    /// The places it was learned from, besides the one it is about. Only those who can read all of
    /// them see it, checked each time.
    #[serde(default)]
    pub came_from: BTreeSet<Scope>,
    pub by: Author,
    pub at: u64,
    /// When someone last said that it still holds, or corrected it.
    pub confirmed_at: u64,
    /// What it said before, latest first.
    pub earlier: Vec<Earlier>,
    pub retired: Option<Retired>,
    pub origin: Origin,
}
impl Record for Fact {
    const TABLE: &'static str = "memory";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let (place, over, latest) = (&self.place.0, self.retired.is_some(), u64::MAX - self.confirmed_at);
        let mut all = vec![index("place", (place, over, latest))];
        let said = words(&self.says());
        all.extend(said.into_iter().take(200).map(|w| index("word", (place, over, w, latest))));
        if let Some(w) = self.word.as_ref().filter(|_| !over) {
            all.push(index(EXPLAINS, (w.to_lowercase(), &self.id)));
        }
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
/// Every fact that explains a word and still holds, by the word.
const EXPLAINS: &str = "explains";

crate::events! {
    Saved "memory.saved" "A lasting fact was saved." { fact: String }
    Corrected "memory.corrected" "A saved fact was corrected." { fact: String }
    Confirmed "memory.confirmed" "Someone said that a saved fact still holds." { fact: String }
    RetiredFact "memory.retired" "A saved fact no longer holds." { fact: String }
    Restored "memory.restored" "A retired fact holds again." { fact: String }
    AcceptedFact "memory.accepted" "A person said that a fact from outside can be relied on." { fact: String }
}
impl Fact {
    pub fn subject(&self) -> String {
        format!("memory:{}", self.id)
    }
    /// In one sentence, also where nothing else says that it explains a word.
    pub fn says(&self) -> String {
        match &self.word {
            Some(w) => format!("“{w}” means: {}", self.text),
            None => self.text.clone(),
        }
    }
    /// Whether the reader can read everything it came from (TKT-16, FAC-18).
    pub fn readable(&self, v: &View) -> Result<bool, Fault> {
        for place in &self.came_from {
            if v.level(place)? < Level::Read {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

/// The words a text is found by: lower case, without endings that come and go, and without the
/// words every text has.
pub fn words(text: &str) -> BTreeSet<String> {
    const COMMON: [&str; 26] = [
        "a", "an", "and", "are", "as", "at", "be", "by", "for", "from", "has", "in", "is", "it", "of", "on", "or",
        "that", "the", "this", "to", "was", "when", "which", "with", "not",
    ];
    let lower = text.to_lowercase();
    let all = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !COMMON.contains(w));
    all.map(stem).collect()
}
/// `resetting` and `reset`, `databases` and `database`, or `tried` and `try` become one word. Two
/// different words may become one too, which finds a little more.
pub fn stem(word: &str) -> String {
    let long_enough = |s: &&str| s.chars().count() > 2;
    let cut = ["ing", "ed", "es", "s"].iter().find_map(|end| word.strip_suffix(end).filter(long_enough));
    let cut = cut.unwrap_or(word);
    let cut = cut.strip_suffix('e').filter(long_enough).unwrap_or(cut);
    let mut letters: Vec<char> = cut.chars().take(40).collect();
    match letters.as_slice() {
        [.., a, b] if a == b && a.is_alphabetic() && letters.len() > 3 => {
            letters.pop();
        }
        [.., _, 'y'] => {
            letters.pop();
            letters.push('i');
        }
        _ => {}
    }
    letters.into_iter().collect()
}

fn check(text: &str) -> Result<String, Fault> {
    let text = text.trim();
    if text.is_empty() || text.len() > 4000 {
        return Err(Fault::invalid(
            "A fact has 1 to 4,000 bytes. Put longer text in a document and save what it is about.",
        ));
    }
    Ok(text.into())
}
fn load(tx: &Tx, id: &str) -> Result<Fact, Fault> {
    let f = tx.get::<Fact>(&id.to_owned())?;
    let f = f.map(|f| Ok::<_, Fault>(f.readable(tx)?.then_some(f))).transpose()?.flatten();
    let f = f.ok_or_else(|| Fault::not_found("such saved fact"))?;
    tx.require(&f.place, Level::Write)?;
    Ok(f)
}

operation!(Save: SaveIn => Fact, "memory.save", "Remember", "Saves a lasting fact about a team's or repository's work, such as \"the test database must be reset by hand\". Search first, and correct what is there instead of saving it twice.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SaveIn {
    /// `team:…` or `repo:…`.
    pub place: Scope,
    pub text: String,
    /// The word that `text` explains, if you save what a word means here, such as `cold lane`. It is
    /// then shown to people wherever the word is used.
    #[serde(default)]
    pub word: Option<String>,
    /// Where you learned it, such as `ticket:k3f9`. The run is noted by itself.
    #[serde(default)]
    pub source: Option<String>,
    /// Every other place you learned it from, such as `team:…`, `repo:…` or `channel:…`. Only
    /// those who can read all of them will see it.
    #[serde(default)]
    pub came_from: BTreeSet<Scope>,
}
/// Whoever names a place has to see it. The place it is about says nothing new.
fn check_places(tx: &Tx, about: &Scope, mut from: BTreeSet<Scope>) -> Result<BTreeSet<Scope>, Fault> {
    from.remove(about);
    if from.len() > 20 {
        return Err(Fault::invalid("Name at most 20 places that it came from."));
    }
    for place in &from {
        tx.require(place, Level::Read)?;
    }
    Ok(from)
}
impl Command for Save {
    fn run(tx: &mut Tx, i: SaveIn) -> Result<Fact, Fault> {
        tx.require(&i.place, Level::Write)?;
        let text = check(&i.text)?;
        let word = i.word.map(|w| w.trim().to_owned()).filter(|w| !w.is_empty());
        if word.as_ref().is_some_and(|w| w.chars().count() > 60 || w.contains('\n')) {
            return Err(Fault::invalid("Give one word or a short name to explain, with at most 60 letters."));
        }
        let came_from = check_places(tx, &i.place, i.came_from)?;
        if let Some(w) = &word {
            for f in tx.by::<Fact>(EXPLAINS, &(w.to_lowercase(),), None, 100)?.items {
                if f.place == i.place && f.readable(tx)? {
                    return Err(Fault::conflict(
                        "This word is explained here already. Correct that explanation instead.",
                    )
                    .with(serde_json::json!({ "fact": f.id })));
                }
            }
        }
        for f in tx.by::<Fact>("place", &(&i.place.0, false), None, 1000)?.items {
            if f.word == word && f.text.to_lowercase() == text.to_lowercase() && f.readable(tx)? {
                return Err(Fault::conflict("This is already saved. Confirm that it still holds, or correct it.")
                    .with(serde_json::json!({ "fact": f.id })));
            }
        }
        let run = tx.actor().run.as_ref().map(|r| format!("run:{r}"));
        let f = Fact {
            id: tx.new_id()[..8].to_owned(),
            origin: tx.origin(&i.place, &[&text, word.as_deref().unwrap_or_default()], None)?,
            place: i.place,
            text,
            word,
            source: i.source.or(run),
            came_from,
            by: tx.actor().author(),
            at: tx.now(),
            confirmed_at: tx.now(),
            earlier: vec![],
            retired: None,
        };
        tx.put(&f)?;
        tx.emit(&f.place, &f.subject(), &Saved { fact: f.id.clone() })?;
        Ok(f)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichFact {
    pub fact: String,
}
operation!(Correct: CorrectIn => Fact, "memory.correct", "Correct fact", "Changes what a saved fact says. What it said before is kept with it.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CorrectIn {
    pub fact: String,
    pub text: String,
    #[serde(default)]
    pub source: Option<String>,
    /// Places the correction was learned from. They are added to those it came from before,
    /// because what it said before stays with it.
    #[serde(default)]
    pub came_from: BTreeSet<Scope>,
}
impl Command for Correct {
    fn run(tx: &mut Tx, i: CorrectIn) -> Result<Fact, Fault> {
        let mut f = load(tx, &i.fact)?;
        let text = check(&i.text)?;
        let more = check_places(tx, &f.place, i.came_from)?;
        f.came_from.extend(more);
        let who = f.earlier.first().map_or_else(|| (f.by.clone(), f.at), |_| (f.by.clone(), f.confirmed_at));
        f.origin = tx.origin(&f.place, &[&text], Some(&f.origin))?;
        let was = std::mem::replace(&mut f.text, text);
        f.earlier.insert(0, Earlier { text: was, by: who.0, at: who.1 });
        f.earlier.truncate(20);
        f.by = tx.actor().author();
        f.confirmed_at = tx.now();
        if i.source.is_some() {
            f.source = i.source;
        }
        tx.put(&f)?;
        tx.emit(&f.place, &f.subject(), &Corrected { fact: f.id.clone() })?;
        Ok(f)
    }
}
operation!(Confirm: WhichFact => Fact, "memory.confirm", "Still holds", "Says that a saved fact still holds, which makes it current again.");
impl Command for Confirm {
    fn run(tx: &mut Tx, i: WhichFact) -> Result<Fact, Fault> {
        let mut f = load(tx, &i.fact)?;
        f.confirmed_at = tx.now();
        tx.put(&f)?;
        tx.emit(&f.place, &f.subject(), &Confirmed { fact: f.id.clone() })?;
        Ok(f)
    }
}
operation!(Retire: RetireIn => Fact, "memory.retire", "Retire fact", "Says that a saved fact no longer holds. It is kept, and left out of searches and of what agents start with.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RetireIn {
    pub fact: String,
    pub reason: String,
}
impl Command for Retire {
    fn run(tx: &mut Tx, i: RetireIn) -> Result<Fact, Fault> {
        let mut f = load(tx, &i.fact)?;
        if i.reason.trim().is_empty() || i.reason.len() > 2000 {
            return Err(Fault::invalid("Say why it no longer holds, in at most 2,000 bytes."));
        }
        f.retired = Some(Retired { by: tx.actor().author(), at: tx.now(), reason: i.reason });
        tx.put(&f)?;
        tx.emit(&f.place, &f.subject(), &RetiredFact { fact: f.id.clone() })?;
        Ok(f)
    }
}
operation!(Restore: WhichFact => Fact, "memory.restore", "Restore fact", "Takes back that a fact was retired.");
impl Command for Restore {
    fn run(tx: &mut Tx, i: WhichFact) -> Result<Fact, Fault> {
        let mut f = load(tx, &i.fact)?;
        f.retired = None;
        f.confirmed_at = tx.now();
        tx.put(&f)?;
        tx.emit(&f.place, &f.subject(), &Restored { fact: f.id.clone() })?;
        Ok(f)
    }
}
operation!(Accept: WhichFact => Changed, "memory.accept", "Accept fact", "Says that a fact that came from outside can be relied on. Until a person does this, trusted runs do not get it.");
impl Command for Accept {
    fn run(tx: &mut Tx, i: WhichFact) -> Result<Changed, Fault> {
        let f = load(tx, &i.fact)?;
        if !tx.is_trusted(&f.place, &f.origin)? {
            tx.accept(&f.place, &f.origin, kernel::trust::How::Directly)?;
            tx.emit(&f.place, &f.subject(), &AcceptedFact { fact: f.id.clone() })?;
        }
        Ok(Changed {})
    }
}

/// What a word means at one place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Explained {
    pub word: String,
    pub meaning: String,
    /// The fact that keeps it. Pass it to `memory.correct` or `memory.retire`.
    pub fact: String,
    /// The team or repository where it means this.
    pub place: Scope,
    /// Whoever wrote or corrected it last.
    pub by: Author,
    /// That was a person, and not an agent.
    pub by_person: bool,
    pub at: u64,
    /// You may correct it.
    pub can_change: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WordsIn {
    /// Only what this word means.
    #[serde(default)]
    pub word: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WordsOut {
    /// By the word. What a person wrote comes before what an agent wrote about the same word.
    pub items: Vec<Explained>,
}
operation!(Words: WordsIn => WordsOut, "memory.words", "Words explained", "What words mean that people or agents here made up, as somebody explained them, for every place that you can read. Save an explanation with memory.save and `word`.");
impl Query for Words {
    fn run(v: &View, i: WordsIn) -> Result<WordsOut, Fault> {
        const MOST: usize = 500;
        let found = match i.word.as_deref().map(str::trim).filter(|w| !w.is_empty()) {
            Some(w) => v.by::<Fact>(EXPLAINS, &(w.to_lowercase(),), None, 100)?,
            None => v.by::<Fact>(EXPLAINS, &(), None, MOST)?,
        };
        let mut items = Vec::new();
        for f in found.items {
            // What came from outside explains nothing until somebody accepts it.
            let Some(word) = f.word.clone().filter(|_| f.retired.is_none()) else { continue };
            if !f.readable(v)? || !v.is_trusted(&f.place, &f.origin)? {
                continue;
            }
            items.push(Explained {
                by_person: !v.get::<Member>(&f.by.member)?.is_some_and(|m| m.is_agent()),
                can_change: v.level(&f.place)? >= Level::Write,
                word,
                meaning: f.text,
                fact: f.id,
                place: f.place,
                by: f.by,
                at: f.confirmed_at,
            });
        }
        items.sort_by_key(|x| (x.word.to_lowercase(), !x.by_person, u64::MAX - x.at));
        Ok(WordsOut { items })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Found {
    #[serde(flatten)]
    pub fact: Fact,
    /// It came from outside and nobody has accepted it.
    pub untrusted: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Search {
    /// The best match first, or the most recently confirmed first if no words were given.
    pub facts: Vec<Found>,
    /// Matches left out because they came from outside and nobody has accepted them. Reading them
    /// would make this run untrusted. Ask for them with `untrusted`.
    pub held_back: usize,
}
operation!(Get: WhichFact => Found, "memory.get", "Saved fact", "One saved fact: what it says, who saved it and when, what it said before, and whether it still holds.");
impl Query for Get {
    fn run(v: &View, i: WhichFact) -> Result<Found, Fault> {
        let f = v.get::<Fact>(&i.fact)?.map(|f| Ok::<_, Fault>(f.readable(v)?.then_some(f))).transpose()?.flatten();
        let fact = f.ok_or_else(|| Fault::not_found("such saved fact"))?;
        let untrusted = !v.is_trusted(&fact.place, &fact.origin)?;
        Ok(Found { fact, untrusted })
    }
}
operation!(Find: FindIn => Search, "memory.search", "Memory", "Searches the facts saved about a team or repository. Without words, the most recently confirmed ones.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FindIn {
    pub places: Vec<Scope>,
    #[serde(default)]
    pub text: String,
    /// Facts that no longer hold, instead.
    #[serde(default)]
    pub retired: bool,
    /// Also those from outside that nobody accepted. A run that reads them becomes untrusted.
    #[serde(default)]
    pub untrusted: bool,
    /// 20 if left out, 200 at most.
    #[serde(default)]
    pub limit: Option<usize>,
}
impl Query for Find {
    fn run(v: &View, i: FindIn) -> Result<Search, Fault> {
        for p in &i.places {
            v.require(p, Level::Read)?;
        }
        search(v, &i.places, &i.text, i.retired, i.untrusted, i.limit.unwrap_or(20).clamp(1, 200))
    }
}
/// The caller checked that the reader can see the places.
pub fn search(
    v: &View,
    places: &[Scope],
    text: &str,
    retired: bool,
    untrusted: bool,
    limit: usize,
) -> Result<Search, Fault> {
    /// Few enough to read, and recent ones first.
    const LOOK: usize = 500;
    let wanted = words(text);
    let guarded = v.actor().run.is_some() && !v.in_untrusted_run() && !untrusted;
    // Read without counting it as read, to know which ones a trusted run must not see.
    let mut found = BTreeMap::<String, (usize, Fact)>::new();
    v.as_system("a trusted run is told how many facts were held back, and not what they say", |v| {
        for p in places {
            let mut take = |facts: Vec<Fact>| {
                for f in facts {
                    found.entry(f.id.clone()).or_insert((0, f)).0 += 1;
                }
            };
            if wanted.is_empty() {
                take(v.by::<Fact>("place", &(&p.0, retired), None, LOOK)?.items);
            }
            for w in &wanted {
                take(v.by::<Fact>("word", &(&p.0, retired, w), None, LOOK)?.items);
            }
        }
        Ok(())
    })?;
    let mut all: Vec<(usize, Fact)> = found.into_values().collect();
    all.sort_by(|(a, x), (b, y)| (b, y.confirmed_at, &x.id).cmp(&(a, x.confirmed_at, &y.id)));
    let (mut facts, mut held_back) = (Vec::new(), 0);
    for (_, f) in all {
        if !f.readable(v)? {
            continue;
        }
        let trusted = v.is_trusted(&f.place, &f.origin)?;
        if guarded && !trusted {
            held_back += 1;
        } else if facts.len() < limit {
            // Read again as the actor, which marks the run if this is untrusted.
            facts.extend(v.get::<Fact>(&f.id)?.map(|fact| Found { fact, untrusted: !trusted }));
        }
    }
    Ok(Search { facts, held_back })
}
