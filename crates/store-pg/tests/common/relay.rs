//! Stands between a server and Postgres, so that a test can break the connection at a bad moment.

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Fault {
    None,
    /// The next commit gets to Postgres, and nobody learns that it did.
    LoseAnswer,
    /// The next commit gets lost on the way.
    LoseCommit,
    /// Postgres cannot be reached at all.
    Down,
}

pub struct Relay {
    /// To use instead of the address of Postgres.
    pub url: String,
    fault: AtomicU8,
    pub happened: AtomicUsize,
    open: Mutex<Vec<TcpStream>>,
}
impl Relay {
    pub fn new(url: &str) -> Arc<Self> {
        let (rest, name) = url.rsplit_once('/').unwrap();
        let (user, to) = rest.rsplit_once('@').unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let relay = Arc::new(Relay {
            url: format!("{user}@127.0.0.1:{port}/{name}"),
            fault: AtomicU8::new(0),
            happened: AtomicUsize::new(0),
            open: Mutex::default(),
        });
        let (me, to) = (relay.clone(), to.to_owned());
        std::thread::spawn(move || {
            for client in listener.incoming() {
                let client = client.unwrap();
                if me.is(Fault::Down) {
                    continue;
                }
                let server = TcpStream::connect(&to).unwrap();
                me.open.lock().unwrap().extend([client.try_clone().unwrap(), server.try_clone().unwrap()]);
                for one in [&client, &server] {
                    one.set_nodelay(true).unwrap();
                }
                let (c, s) = (client.try_clone().unwrap(), server.try_clone().unwrap());
                let (relay, quiet) = (me.clone(), Arc::new(AtomicBool::new(false)));
                let (q, (kept, done)) = (quiet.clone(), channel());
                std::thread::spawn(move || relay.carry(client, server, &q, &done));
                std::thread::spawn(move || copy(s, c, &quiet, &kept));
            }
        });
        relay
    }
    fn is(&self, fault: Fault) -> bool {
        self.fault.load(Ordering::SeqCst) == fault as u8
    }
    pub fn set(&self, fault: Fault) {
        self.fault.store(fault as u8, Ordering::SeqCst);
        if fault == Fault::Down {
            self.open.lock().unwrap().drain(..).for_each(|s| drop(s.shutdown(Shutdown::Both)));
        }
    }
    /// What the client says, watching for the end of a transaction.
    fn carry(&self, mut from: TcpStream, mut to: TcpStream, quiet: &AtomicBool, done: &Receiver<()>) {
        let mut some = [0; 1 << 16];
        while let Ok(n @ 1..) = from.read(&mut some) {
            // How the protocol asks for a plain statement: Q, the length, and the text.
            if some[..n].ends_with(b"Q\0\0\0\x0bcommit\0") {
                let take = |f: Fault| {
                    let (now, none) = (f as u8, Fault::None as u8);
                    self.fault.compare_exchange(now, none, Ordering::SeqCst, Ordering::SeqCst).is_ok()
                };
                let (answer, commit) = (take(Fault::LoseAnswer), take(Fault::LoseCommit));
                if answer {
                    quiet.store(true, Ordering::SeqCst);
                    to.write_all(&some[..n]).unwrap();
                    // Postgres answers once it is done with it, however long that takes, and the client
                    // must not go on before.
                    done.recv_timeout(Duration::from_secs(30)).expect("Postgres answers a commit");
                }
                if answer || commit {
                    self.happened.fetch_add(1, Ordering::SeqCst);
                    break;
                }
            }
            if to.write_all(&some[..n]).is_err() {
                break;
            }
        }
        let _ = from.shutdown(Shutdown::Both);
        let _ = to.shutdown(Shutdown::Both);
    }
}
/// What Postgres says. While `quiet`, the client is not told, and `kept` is that there was an answer.
fn copy(mut from: TcpStream, mut to: TcpStream, quiet: &AtomicBool, kept: &Sender<()>) {
    let mut some = [0; 1 << 16];
    while let Ok(n @ 1..) = from.read(&mut some) {
        if quiet.load(Ordering::SeqCst) {
            let _ = kept.send(());
        } else if to.write_all(&some[..n]).is_err() {
            break;
        }
    }
    let _ = to.shutdown(Shutdown::Both);
}
