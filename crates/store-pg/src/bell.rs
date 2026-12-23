//! Tells every server that something was committed, through Postgres's own notifications.
//!
//! The notice is sent after the commit and not in it. Postgres makes commits that notify take turns
//! across the whole database, and organizations should not wait for each other. A notice can
//! therefore be lost, if a server dies in between, which [`Store::listen`] allows.
//!
//! [`Store::listen`]: kernel::store::Store::listen

use kernel::store::Heard;
use postgres::fallible_iterator::FallibleIterator;
use postgres::{Client, Config, Error, NoTls};
use std::collections::BTreeSet;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;
use std::time::Duration;

type Listeners = Mutex<Vec<Heard>>;

pub struct Bell {
    config: Config,
    listeners: Arc<Listeners>,
    /// To the thread that tells the other servers. It ends when this is gone.
    tell: Mutex<Sender<String>>,
}

/// How long to wait before connecting again.
const AGAIN: Duration = Duration::from_secs(1);

fn everyone(listeners: &Listeners, realm: Option<&str>) {
    let all = listeners.lock().unwrap_or_else(PoisonError::into_inner).clone();
    for heard in all {
        heard(realm);
    }
}

// These threads decide nothing. They only say when it is worth looking.
#[allow(clippy::disallowed_methods)]
impl Bell {
    pub fn new(config: &Config) -> Self {
        let (tell, told) = channel();
        let c = config.clone();
        thread::spawn(move || telling(&c, &told));
        Bell { config: config.clone(), listeners: Arc::default(), tell: Mutex::new(tell) }
    }
    pub fn ring(&self, realm: &str) {
        everyone(&self.listeners, Some(realm));
        // Fails only if that thread is gone, and the others then look by themselves.
        let _ = self.tell.lock().unwrap_or_else(PoisonError::into_inner).send(realm.to_owned());
    }
    pub fn listen(&self, heard: Heard) {
        let mut all = self.listeners.lock().unwrap_or_else(PoisonError::into_inner);
        if all.is_empty() {
            let (config, listeners) = (self.config.clone(), Arc::downgrade(&self.listeners));
            thread::spawn(move || {
                while listeners.strong_count() > 0 {
                    if let Err(e) = listening(&config, &listeners) {
                        eprintln!("listening for changes: {}", crate::why(&e));
                    }
                    thread::sleep(AGAIN);
                }
            });
        }
        all.push(heard);
    }
}

fn telling(config: &Config, told: &Receiver<String>) {
    let mut client: Option<Client> = None;
    while let Ok(first) = told.recv() {
        // What was committed while the last notice was on its way shares the next one.
        let realms: BTreeSet<String> = std::iter::once(first).chain(told.try_iter()).collect();
        let realms: Vec<String> = realms.into_iter().collect();
        // The connection may have been broken for long, so a new one gets a chance as well.
        for _ in 0..2 {
            let Some(mut c) = client.take().or_else(|| config.connect(NoTls).ok()) else { break };
            if c.execute("select pg_notify('committed', realm) from unnest($1::text[]) as r (realm)", &[&realms])
                .is_ok()
            {
                client = Some(c);
                break;
            }
        }
    }
}

/// Passes notices on until the connection breaks or nobody listens any more.
fn listening(config: &Config, listeners: &Weak<Listeners>) -> Result<(), Error> {
    let mut client = config.connect(NoTls)?;
    client.batch_execute("listen committed")?;
    // Anything may have happened before this connection was there.
    let mut missed = true;
    loop {
        let Some(all) = listeners.upgrade() else { return Ok(()) };
        if std::mem::take(&mut missed) {
            everyone(&all, None);
        }
        while let Some(n) = client.notifications().timeout_iter(AGAIN).next()? {
            everyone(&all, Some(n.payload()));
        }
        if client.is_closed() {
            // Says why.
            client.batch_execute("select 1")?;
        }
    }
}
