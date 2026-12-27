use agents::reach::Mail;
use agents::talk::Minds;
use app::Ssh;
use code::mirror::Mirroring;
use files::store::Files;
use githost::Host;
use kernel::Engine;
use kernel::store::StoreError;
use models::Providers;
use network::{Internet, Reading, ToGit};
use server::advisories::{Advisories, Place};
use server::front::Front;
use server::health::Health;
use server::mail::Post;
use server::mirror::{Mirrors, Sealed};
use server::pictures::Camera;
use server::ssh::{self, HostKey};
use server::stop::{self, Stop};
use server::{auth, backup, doors, git, http, lfs, now, s3, signing, upkeep};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use store_pg::release::{self, Present};
use store_pg::{PgIndex, PgStore};
use workflows::outside::Outside;
use workflows::vault::Vault;

/// Hundreds of threads take and give back memory all the time. With the system's own allocator that
/// was a quarter of all the work of a server with a thousand open pages (docs/MEASUREMENTS.md).
#[cfg(target_os = "linux")]
#[global_allocator]
static MEMORY: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

const HELP: &str = "\
server serve [--listen ADDRESS] [--web DIR] [--files DIR] [--copies DIR]
             [--signing-key FILE] [--ssh ADDRESS] [--ssh-name NAME]
                                    Serve Plumbline. The address is 127.0.0.1:8080 if left out.
server backup --to DIR [--keep N] [--files DIR]
                                    Back up everything while servers go on working, and keep the newest N.
server restore --from DIR [--files DIR]
                                    Bring one backup into an empty database. DIR is the folder of that one.
server check [--files DIR]          Read everything back, and say whether anything was altered or is damaged.

To set up a new Plumbline, open it in a browser. You create your account and then your organization,
which you own.

--files is where code, recordings and other files are kept: plumbline-files if left out. Several
servers can share one directory. --copies is where this server keeps working copies of repositories,
plumbline-copies if left out. It is this server's own, and can be deleted while it is stopped.
--signing-key is the private key that commits made on screen are signed with: signing-key in --files
if left out. It is made the first time. Servers for the same database need the same one. Keep a copy.

--ssh is the address for Git over SSH, such as 0.0.0.0:22. Without it there is only Git over HTTPS.
--ssh-name is what people connect to, such as code.example.com, or code.example.com:2222: the address
itself if left out. The server's key is ssh-host-key in --files, and is made the first time.

DATABASE_URL is the address of a Postgres 15 or later, such as postgres://plumbline@localhost/plumbline.
With a second machine that takes over, name both, and ask for the one that can be written to:
postgres://plumbline@one,two/plumbline?target_session_attrs=read-write

Several servers can work with one database. When a newer release starts, it waits until every server of an
older one has stopped. A server that is told to stop finishes what it is doing first, for up to 30 seconds.
GET /health says how each part is, and answers 503 while this server should not be sent requests.

PUBLIC_URL is where people reach Plumbline, such as https://plumbline.example. It starts with https://,
except for localhost, because browsers only allow passkeys there. http://localhost:PORT if left out.

SMTP_URL and MAIL_FROM say how mail is sent, such as smtps://user:password@smtp.example and
plumbline@example.com. Without them mail is printed here, also the codes that people need to create an
account, or written to the directory MAIL_DIR.

SECRETS_KEY seals the secrets that Plumbline has to be able to read again, of workflows and of signing in:
64 hexadecimal digits, the same on every server. To change it, put the new one first and the old one after
a comma. If it is not set, a key is made and kept in the directory for files, as secrets.key. Without the
key, secrets have to be entered again, and people who use a password have to recover their account.

PREVIEW_URL is where previews of changes are shown, such as https://{}.previews.example. {} becomes the
name of a preview, so all names there have to lead to this server. Use a domain that is not part of
PUBLIC_URL's, because previews run code that nobody has reviewed. http://{}.localhost:PORT on one's own machine.

PEER_URL is where other servers of the same Plumbline reach this one, such as http://10.0.0.3:8080. It is
needed as soon as there are several, so that a visitor of a preview can come to any of them.

REACH_INSIDE lists host names in this server's own network, separated by commas. Workflows may call
them if they say so, repositories can be mirrored with them, and a model of your own can be served
there. Nothing else inside is reached.

Keys of model providers are not set here. Someone who manages the organization enters them under
Agents, Models.

S3_BUCKET is the name of a bucket of S3, or of a service that works like it, to keep files in instead of the
directory --files. It can have a path after a slash. AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY open it,
AWS_REGION says where it is, and S3_ENDPOINT is its address if it is not at AWS. This server's keys stay in
--files, together with up to S3_CACHE_GB gigabytes of what was read lately, 20 if left out.

ADVISORIES says where published vulnerabilities come from: the public place for them, run by the OSV
project, if it is not set. All of them are fetched, so nobody learns which packages are used here. It can be
another address, or a directory, with the same files. Licenses that lock files leave out are asked for at the
public registry of each kind of package, unless this is a directory. With off, neither is looked for.

FFMPEG is where the program ffmpeg is, which takes still pictures from recordings for agents. It is looked
for as usual if left out. With off, none are taken.";

fn setting(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}
fn database() -> Result<(PgStore, String), String> {
    let url = setting("DATABASE_URL").ok_or_else(|| format!("DATABASE_URL is not set.\n\n{HELP}"))?;
    let store = PgStore::open(&url).map_err(|e| format!("Cannot open the database: {e:?}"))?;
    Ok((store, url))
}
/// The database, for as long as no other release needs it.
fn enter() -> Result<((PgStore, String), Present), String> {
    let (store, url) = database()?;
    let waiting = |n| println!("Waiting for {n} of an older release to stop.");
    let replaced = |why| {
        eprintln!("{why}");
        std::process::exit(1);
    };
    let present = release::enter(&url, server::release(), waiting, replaced);
    let present = present.map_err(|e| match e {
        StoreError::Unavailable(why) | StoreError::Unknown(why) => why,
    })?;
    Ok(((store, url), present))
}
fn open_files(files: &str) -> Result<Files, String> {
    match s3::from_settings(setting, &Path::new(files).join("s3"))? {
        Some(bucket) => Ok(Files::new(bucket)),
        None => Files::directory(files.as_ref()).map_err(|e| format!("Cannot use {files} for files: {e}")),
    }
}

fn engine(
    store: PgStore,
    database: &str,
    files: &str,
    url: &str,
    key: Option<&str>,
    ssh: Ssh,
    post: Arc<Post>,
) -> Result<(Engine, Files), String> {
    let keys = secret_keys(files.as_ref())?;
    let mut front = Front::new(url, &keys)?;
    let alerts = server::push::Key::new(&keys)?;
    front.prints_mail = matches!(*post, Post::Print);
    let proofs = server::proofs::Keys::new(&keys, url).service();
    let vault = Vault::new(keys).ok_or("There is no key for secrets.")?;
    let minds = Minds::new(Arc::new(Providers::new(reach_inside())));
    let outside = Outside(Arc::new(Internet::new(reach_inside())));
    let mirroring = Mirroring { seals: Arc::new(Sealed(vault.clone())), local: url.starts_with("http://") };
    let signing = signing::open(&key.map_or_else(|| Path::new(files).join("signing-key"), PathBuf::from))?;
    // Every name under localhost is this machine, so previews work there without being set up.
    let near = url.strip_prefix("http://localhost").map(|port| format!("http://{{}}.localhost{port}"));
    let doors = doors::Doors::new(setting("PREVIEW_URL").or(near).as_deref(), setting("PEER_URL"))?;
    let files = open_files(files)?;
    let index = find::Indexed(Arc::new(PgIndex::new(
        PgStore::open(database).map_err(|e| format!("Cannot open the database: {e:?}"))?,
    )));
    let engine = app::engine(Arc::new(store), files.clone())
        .with(index)
        .with(front)
        .with(alerts.public())
        .with(alerts)
        .with(vault)
        .with(proofs)
        .with(outside)
        .with(minds)
        .with(doors)
        .with(signing)
        .with(ssh)
        .with(mirroring)
        .with(Mail(post));
    Ok((engine, files))
}

fn reach_inside() -> BTreeSet<String> {
    let names = std::env::var("REACH_INSIDE").unwrap_or_default();
    names.split(',').map(|h| h.trim().to_owned()).filter(|h| !h.is_empty()).collect()
}

fn secret_keys(files: &Path) -> Result<Vec<[u8; 32]>, String> {
    let text = match std::env::var("SECRETS_KEY") {
        Ok(t) => t,
        Err(_) => kept_key(&files.join("secrets.key")).map_err(|e| format!("Cannot keep a key for secrets: {e}"))?,
    };
    let key = |t: &str| {
        let t = t.trim();
        let byte = |i: usize| t.get(2 * i..2 * i + 2).and_then(|b| u8::from_str_radix(b, 16).ok());
        let all: Option<Vec<u8>> = (0..32).map(byte).collect();
        all.filter(|_| t.len() == 64).and_then(|a| <[u8; 32]>::try_from(a).ok())
    };
    let keys: Option<Vec<[u8; 32]>> = text.split(',').map(key).collect();
    keys.ok_or_else(|| "The key for secrets is not 64 hexadecimal digits.".into())
}
/// The key in this file, made now if there is none. Servers that start together agree on one.
fn kept_key(at: &Path) -> std::io::Result<String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::create_dir_all(at.parent().unwrap_or(at))?;
    if !at.exists() {
        let mut random = [0; 32];
        getrandom::fill(&mut random).map_err(|e| std::io::Error::other(e.to_string()))?;
        let mine = at.with_extension(format!("{}.new", std::process::id()));
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&mine)?;
        f.write_all(random.iter().map(|b| format!("{b:02x}")).collect::<String>().as_bytes())?;
        f.sync_all()?;
        // Fails if another server was first, whose key is then used.
        let first = std::fs::hard_link(&mine, at);
        std::fs::remove_file(&mine)?;
        if let Err(e) = first.as_ref().map_err(std::io::Error::kind)
            && e != std::io::ErrorKind::AlreadyExists
        {
            first?;
        }
    }
    std::fs::read_to_string(at)
}

fn back_up(to: &str, keep: Option<&str>, files: &str) -> Result<(), String> {
    let keep = keep.map(|n| n.parse().ok().filter(|n| *n > 0).ok_or("--keep is a number, 1 or more.")).transpose()?;
    let (folder, about, copied) = backup::make(&database()?.0, &open_files(files)?, to.as_ref(), now())?;
    let organizations = about.organizations.len();
    println!(
        "{} has {organizations} organizations. {} files are new, with {} bytes, and {} were there.",
        folder.display(),
        copied.new,
        copied.bytes,
        copied.kept
    );
    if let Some(keep) = keep {
        println!("Removed {} older backups.", backup::thin_out(to.as_ref(), keep)?);
    }
    Ok(())
}
fn restore(from: &str, files: &str) -> Result<(), String> {
    let ((store, _), _present) = enter()?;
    let about = backup::restore(&store, &open_files(files)?, from.as_ref())?;
    for o in about.organizations {
        println!("{} is back up to position {}.", o.name, o.position);
    }
    println!(
        "Now put back the keys that were kept apart: SECRETS_KEY, or secrets.key, signing-key and ssh-host-key in the directory for files."
    );
    Ok(())
}
fn check(files: &str) -> Result<(), String> {
    for o in database()?.0.verify().map_err(|e| format!("{e:?}"))? {
        println!("The history of {} is whole up to position {}.", o.realm, o.seq);
    }
    let files = open_files(files)?;
    let (mut sound, mut damaged) = (0, 0);
    let all = files.each(|h| {
        if files.is_sound(h)? {
            sound += 1;
        } else {
            damaged += 1;
            println!("The file {h} is damaged.");
        }
        Ok(())
    });
    all.map_err(|e| format!("{e:?}"))?;
    println!("{sound} files are as they were written.");
    if damaged > 0 { Err(format!("{damaged} files are damaged. Bring them back from a backup.")) } else { Ok(()) }
}

struct Serve<'a> {
    listen: &'a str,
    web: Option<PathBuf>,
    files: &'a str,
    signing_key: Option<&'a str>,
    copies: &'a str,
    ssh: Option<&'a str>,
    ssh_name: Option<&'a str>,
}
fn serve(s: Serve) -> Result<(), String> {
    let Serve { listen, web, files, copies, .. } = s;
    let door = match s.ssh {
        Some(at) => {
            std::fs::create_dir_all(files).map_err(|e| format!("Cannot use {files} for files: {e}"))?;
            Some((at, HostKey::open(&Path::new(files).join("ssh-host-key"))?))
        }
        None => None,
    };
    let passes = door.as_ref().map(|(_, key)| key.passes());
    let port = listen.rsplit(':').next().unwrap_or("8080");
    let url = setting("PUBLIC_URL").unwrap_or_else(|| format!("http://localhost:{port}"));
    let post =
        Post::new(setting("SMTP_URL").as_deref(), setting("MAIL_FROM").as_deref(), setting("MAIL_DIR").as_deref())?;
    let post = Arc::new(post);
    let address: Arc<str> = url.trim_end_matches('/').into();
    let told = door.as_ref().map_or(Ssh(None), |(at, key)| key.told(s.ssh_name.unwrap_or(at)));
    let ((store, database), _present) = enter()?;
    let (engine, kept) = engine(store, &database, files, &url, s.signing_key, told, Arc::clone(&post))?;
    let (health, stop) = (Health::default(), Stop::default());
    let engine = Arc::new(engine.with(health.clone()).with(health.told()));
    let is_new = auth::is_new(&engine).map_err(|e| format!("Cannot read the database: {e:?}"))?;
    let host = Host::new(Arc::clone(&engine), copies.as_ref()).map(|h| h.with_clock(now).with_address(&address));
    let host = Arc::new(host.map_err(|e| format!("Cannot use {copies} for working copies: {e}"))?);
    let local = url.starts_with("http://");
    let mirrors = Mirrors::new(Arc::clone(&engine), Arc::clone(&host), ToGit::new(reach_inside(), local))?;
    // The names of organizations start with a letter, so this is in nobody's way.
    let copy = Path::new(copies).join(".advisories");
    let advisories = Advisories::new(Place::setting(setting("ADVISORIES").as_deref()), copy, Reading::new(local));
    let advisories = advisories.map_err(|e| format!("Cannot use {copies} for working copies: {e}"))?;
    health.watch(&engine, kept);
    upkeep::start(&engine, post, Camera::new(setting("FFMPEG").as_deref()));
    upkeep::start_code(&engine, Arc::clone(&host), mirrors, Arc::new(advisories));
    let app = http::router(Arc::clone(&engine), web.as_deref())
        .merge(git::routes(Arc::clone(&engine), host.clone()))
        .merge(lfs::routes(lfs::Site { engine: Arc::clone(&engine), passes, address: address.clone() }));
    // How the server is stays outside the limits, for whoever watches over it.
    let known = Arc::clone(&engine);
    let known = move |org: &str, h: &axum::http::HeaderMap| server::who::is_known(&known, org, h);
    let app = server::limits::limited(app, Arc::new(now), Arc::new(known))
        .merge(health.routes())
        .layer(axum::middleware::from_fn_with_state(Arc::clone(&engine), doors::before))
        .layer(axum::middleware::from_fn_with_state(stop.clone(), stop::let_go));
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    let done = runtime.block_on(async {
        let listener =
            tokio::net::TcpListener::bind(listen).await.map_err(|e| format!("Cannot listen on {listen}: {e}"))?;
        let by_ssh = async {
            let Some((at, key)) = door else { return Ok(()) };
            let listener = tokio::net::TcpListener::bind(at);
            let listener = listener.await.map_err(|e| format!("Cannot listen on {at} for SSH: {e}"))?;
            ssh::serve(stop.clone().asked(), listener, engine, host, address, key).await.map_err(|e| e.to_string())
        };
        println!("Plumbline is at {url}");
        if is_new {
            println!("Nobody uses it yet. Open it to create your account and your organization.");
        }
        let by_web = async {
            let app = app.into_make_service_with_connect_info::<std::net::SocketAddr>();
            axum::serve(listener, app).with_graceful_shutdown(stop.clone().asked()).await.map_err(|e| e.to_string())
        };
        let asked = async {
            stop::signal().await;
            println!("Stopping when everything that was begun is done.");
            health.stopping();
            stop.ask();
            tokio::time::sleep(stop::PATIENCE).await;
            eprintln!("What was not done in {} seconds was cut off.", stop::PATIENCE.as_secs());
        };
        tokio::select! {
            r = async { tokio::try_join!(by_web, by_ssh) } => r.map(|_| ()),
            () = asked => Ok(()),
        }
    });
    // Otherwise it would wait for whatever was cut off.
    runtime.shutdown_background();
    done
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options: BTreeMap<&str, &str> =
        args.iter().skip(1).zip(args.iter().skip(2)).step_by(2).map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let option = |name: &str| options.get(name).copied();
    let copies = option("--copies").unwrap_or("plumbline-copies");
    let files = option("--files").unwrap_or("plumbline-files");
    let result = match args.first().map(String::as_str) {
        Some("serve") => serve(Serve {
            listen: option("--listen").unwrap_or("127.0.0.1:8080"),
            web: option("--web").map(Into::into),
            files,
            signing_key: option("--signing-key"),
            copies,
            ssh: option("--ssh"),
            ssh_name: option("--ssh-name"),
        }),
        Some("backup") => match option("--to") {
            Some(to) => back_up(to, option("--keep"), files),
            None => Err("Say where to with --to DIR.".into()),
        },
        Some("restore") => match option("--from") {
            Some(from) => restore(from, files),
            None => Err("Say which backup with --from DIR.".into()),
        },
        Some("check") => check(files),
        _ => Err(HELP.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
