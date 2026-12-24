//! The proofs with which a step shows other services who it is (CI-21). Each is in a file, and lasts
//! for minutes, so new ones take their place while the step runs.

use crate::client::{Server, call};
use crate::log::Written;
use crate::{Result, Trouble, While, folder};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use workflows::runners::{ValuesOut, Work};

pub struct Proofs {
    now: Mutex<Now>,
    /// The step's own user, who alone may read them.
    owner: Option<u32>,
    /// How often there are new ones.
    every: Duration,
}
struct Now {
    /// By the environment variable that says where each is.
    all: BTreeMap<String, String>,
    /// Where the files are, once the step has its folder.
    at: Option<PathBuf>,
}
impl Proofs {
    pub fn new(all: BTreeMap<String, String>, owner: Option<u32>, every: Duration) -> Self {
        Proofs { now: Mutex::new(Now { all, at: None }), owner, every }
    }
    fn now(&self) -> std::sync::MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// What must not be seen of a proof. Its end by itself too, which is the part that nobody can guess.
    pub fn hidden(proof: &str) -> impl Iterator<Item = String> {
        [Some(proof), proof.rsplit_once('.').map(|(_, end)| end)].into_iter().flatten().map(str::to_owned)
    }

    /// Writes them into a folder that the step can read and not change, so that it cannot lead this
    /// program to write somewhere else. Gives what to add to the step's environment.
    /// `seen_at` is where the step finds the folder.
    pub fn put(&self, folder: &Path, seen_at: &str) -> Result<Vec<(String, String)>> {
        let mut now = self.now();
        now.at = Some(folder.to_owned());
        self.write(&now)?;
        Ok(now.all.keys().map(|k| (k.clone(), format!("{seen_at}/{k}"))).collect())
    }
    fn write(&self, now: &Now) -> Result<()> {
        let doing = "Writing the proofs of who the step is";
        let Some(at) = &now.at else { return Ok(()) };
        for (name, proof) in &now.all {
            // In one move, so that a program never reads half of one.
            let new = at.join(".new");
            let mut f =
                folder::careful(fs::OpenOptions::new().write(true).create_new(true), 0o400).open(&new).while_(doing)?;
            f.write_all(proof.as_bytes()).while_(doing)?;
            drop(f);
            folder::own(&new, self.owner).while_(doing)?;
            fs::rename(&new, at.join(name)).while_(doing)?;
        }
        Ok(())
    }

    /// Replaces them again and again until the step is over.
    pub fn renew(
        &self,
        s: &dyn Server,
        w: &Work,
        over: &AtomicBool,
        go_on: &dyn Fn() -> bool,
        hide: &Mutex<Vec<String>>,
        log: &Sender<Written>,
    ) {
        let wanted = || !over.load(Ordering::Relaxed) && go_on();
        loop {
            std::thread::park_timeout(self.every);
            if !wanted() {
                return;
            }
            let new = call::<ValuesOut>(s, "machines.secrets", &json!({ "attempt": w.attempt, "renew": true }), wanted);
            let done = new.and_then(|new| {
                // Hidden before the step can read them.
                let values: Vec<String> = new.proofs.values().flat_map(|p| Self::hidden(p)).collect();
                let _ = log.send(Written::Hide(values.clone()));
                hide.lock().unwrap_or_else(PoisonError::into_inner).extend(values);
                let mut now = self.now();
                now.all = new.proofs;
                self.write(&now)
            });
            match done {
                Ok(()) => {}
                Err(Trouble::Stopped) => return,
                // What it has stays valid for its time, and the step may not need another.
                Err(Trouble::Failed(why) | Trouble::Command(why)) => {
                    let text =
                        format!("It gets no new proof of who it is, and the last one ends within minutes. {why}");
                    let _ = log.send(Written::Note(text));
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::Unanswered;
    use serde_json::Value;
    use std::sync::atomic::AtomicU64;
    use workflows::engine::Attempt;

    /// Gives a new proof each time, and none after the third.
    struct Counts(AtomicU64);
    impl Server for Counts {
        fn call(&self, _: &str, _: Value) -> std::result::Result<Value, Unanswered> {
            match self.0.fetch_add(1, Ordering::Relaxed) {
                n @ 0..3 => Ok(json!({ "values": {}, "proofs": { "A": format!("head.body.signature-{n}") } })),
                _ => Err(Unanswered::Refused("It reached outside.".into())),
            }
        }
        fn send(&self, _: &Attempt, _: &[(&str, &str)], _: &Path) -> std::result::Result<(), Unanswered> {
            Ok(())
        }
        fn fetch(&self, _: &Attempt, _: &str, _: &Path) -> std::result::Result<(), Unanswered> {
            Ok(())
        }
    }

    #[test]
    fn proofs_stay_fresh_until_there_are_none() {
        let at = std::env::temp_dir().join(format!("runner-fresh-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(&at).unwrap();
        let w: Work = serde_json::from_value(json!({
            "attempt": { "run": "r", "at": 0, "item": 0, "attempt": 1 }, "workflow": "w", "name": "a",
            "kind": "command", "env": {}, "size": "small", "services": [], "keep": [], "take": {}, "cache": [],
            "secrets": [], "reach": [], "until": 0, "hold_until": 0,
        }))
        .unwrap();
        let p = Proofs::new(BTreeMap::new(), None, Duration::from_millis(1));
        p.put(&at, "/there").unwrap();
        let (log, said) = std::sync::mpsc::channel();
        let hide = Mutex::new(Vec::new());
        p.renew(&Counts(AtomicU64::new(0)), &w, &AtomicBool::new(false), &|| true, &hide, &log);
        drop(log);
        assert_eq!(fs::read_to_string(at.join("A")).unwrap(), "head.body.signature-2");
        assert!(hide.lock().unwrap().contains(&"signature-1".to_owned()));
        let said: Vec<Written> = said.iter().collect();
        assert!(matches!(&said[0], Written::Hide(v) if v[0] == "head.body.signature-0"));
        assert!(matches!(&said[3], Written::Note(n) if n.contains("It reached outside")) && said.len() == 4);
        // Once the step is over, nothing is asked for.
        let s = Counts(AtomicU64::new(0));
        p.renew(&s, &w, &AtomicBool::new(true), &|| true, &hide, &std::sync::mpsc::channel().0);
        assert_eq!(s.0.load(Ordering::Relaxed), 0);
        fs::remove_dir_all(&at).unwrap();
    }

    #[test]
    fn a_new_proof_takes_the_place_of_the_old_one() {
        let at = std::env::temp_dir().join(format!("runner-proofs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&at);
        fs::create_dir_all(&at).unwrap();
        let p = Proofs::new(BTreeMap::from([("A".into(), "one".into())]), None, Duration::ZERO);
        assert_eq!(p.put(&at, "/there").unwrap(), [("A".to_owned(), "/there/A".to_owned())]);
        p.now().all.insert("A".into(), "two".into());
        p.write(&p.now()).unwrap();
        assert_eq!(fs::read_to_string(at.join("A")).unwrap(), "two");
        assert_eq!(fs::read_dir(&at).unwrap().count(), 1);
        let hidden: Vec<String> = Proofs::hidden("a.b.c").collect();
        assert_eq!(hidden, ["a.b.c", "c"]);
        fs::remove_dir_all(&at).unwrap();
    }
}
