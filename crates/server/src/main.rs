use agents::reach::Mail;
use agents::talk::Minds;
use app::Ssh;
use code::mirror::Mirroring;
use files::store::Files;
use githost::Host;
use kernel::log::sha256_hex;
use kernel::op::ACCOUNTS;
use kernel::{Engine, Fault};
use models::Providers;
use network::{Internet, Reading, ToGit};
use server::advisories::{Advisories, Place};
use server::front::Front;
use server::mail::Post;
use server::mirror::{Mirrors, Sealed};
use server::ssh::{self, HostKey};
use server::{doors, git, http, lfs, now, s3, signing, upkeep};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use store_pg::PgStore;
use workflows::outside::Outside;
use workflows::vault::Vault;

const HELP: &str = "\
server init --org NAME --owner NAME   Create an organization and print the owner's first access token.
server serve [--listen ADDRESS] [--web DIR] [--files DIR] [--copies DIR]
             [--signing-key FILE] [--ssh ADDRESS] [--ssh-name NAME]
                                    Serve Plumbline. The address is 127.0.0.1:8080 if left out.

--files is where code, recordings and other files are kept: plumbline-files if left out. Several
servers can share one directory. --copies is where this server keeps working copies of repositories,
plumbline-copies if left out. It is this server's own, and can be deleted while it is stopped.
--signing-key is the private key that commits made on screen are signed with: signing-key in --files
if left out. It is made the first time. Servers for the same database need the same one. Keep a copy.

--ssh is the address for Git over SSH, such as 0.0.0.0:22. Without it there is only Git over HTTPS.
--ssh-name is what people connect to, such as code.example.com, or code.example.com:2222: the address
itself if left out. The server's key is ssh-host-key in --files, and is made the first time.

DATABASE_URL is the address of a Postgres 15 or later, such as postgres://plumbline@localhost/plumbline.

PUBLIC_URL is where people reach Plumbline, such as https://plumbline.example. It starts with https://,
except for localhost, because browsers only allow passkeys there. http://localhost:PORT if left out.

SMTP_URL and MAIL_FROM say how mail is sent, such as smtps://user:password@smtp.example and
plumbline@example.com. Without them mail is printed here, or written to the directory MAIL_DIR.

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
public registry of each kind of package, unless this is a directory. With off, neither is looked for.";

fn engine(files: &str, url: &str, key: Option<&str>, ssh: Ssh, post: Arc<Post>) -> Result<Arc<Engine>, String> {
    let database = std::env::var("DATABASE_URL").map_err(|_| format!("DATABASE_URL is not set.\n\n{HELP}"))?;
    let store = PgStore::open(&database).map_err(|e| format!("Cannot open the database: {e:?}"))?;
    let keys = secret_keys(files.as_ref())?;
    let front = Front::new(url, &keys)?;
    let vault = Vault::new(keys).ok_or("There is no key for secrets.")?;
    let minds = Minds(Arc::new(Providers::new(reach_inside())));
    let outside = Outside(Arc::new(Internet::new(reach_inside())));
    let mirroring = Mirroring { seals: Arc::new(Sealed(vault.clone())), local: url.starts_with("http://") };
    let signing = signing::open(&key.map_or_else(|| Path::new(files).join("signing-key"), PathBuf::from))?;
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    // Every name under localhost is this machine, so previews work there without being set up.
    let near = url.strip_prefix("http://localhost").map(|port| format!("http://{{}}.localhost{port}"));
    let doors = doors::Doors::new(set("PREVIEW_URL").or(near).as_deref(), set("PEER_URL"))?;
    let files = match s3::from_settings(set, &Path::new(files).join("s3"))? {
        Some(bucket) => Files::new(bucket),
        None => Files::directory(files.as_ref()).map_err(|e| format!("Cannot use {files} for files: {e}"))?,
    };
    Ok(Arc::new(
        app::engine(Arc::new(store), files)
            .with(front)
            .with(vault)
            .with(outside)
            .with(minds)
            .with(doors)
            .with(signing)
            .with(ssh)
            .with(mirroring)
            .with(Mail(post)),
    ))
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

fn init(org: &str, owner: &str, files: &str) -> Result<(), String> {
    let mut random = [0; 32];
    getrandom::fill(&mut random).map_err(|e| e.to_string())?;
    let secret: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let (name, owner, hash) = (org.to_owned(), owner.to_owned(), sha256_hex(secret.as_bytes()));
    let found = move |tx: &mut kernel::Tx| {
        Ok(access::found(tx, &name, &owner, access::members::Founder::Token(hash))?.id.into())
    };
    if !access::members::Handle::fits(org) || org == ACCOUNTS {
        return Err(
            "The name is used in addresses: lower-case letters, digits and dashes, starting with a letter.".into()
        );
    }
    engine(files, "http://localhost", None, Ssh(None), Arc::new(Post::Print))?
        .system(org, "org.found", now(), found)
        .map_err(|e| match e {
        Fault::Refused(r) => r.message,
        other => format!("{other:?}"),
    })?;
    println!("{secret}");
    Ok(())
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
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let port = listen.rsplit(':').next().unwrap_or("8080");
    let url = set("PUBLIC_URL").unwrap_or_else(|| format!("http://localhost:{port}"));
    let post = Post::new(set("SMTP_URL").as_deref(), set("MAIL_FROM").as_deref(), set("MAIL_DIR").as_deref())?;
    let post = Arc::new(post);
    let address: Arc<str> = url.trim_end_matches('/').into();
    let told = door.as_ref().map_or(Ssh(None), |(at, key)| key.told(s.ssh_name.unwrap_or(at)));
    let engine = engine(files, &url, s.signing_key, told, Arc::clone(&post))?;
    let host = Host::new(Arc::clone(&engine), copies.as_ref());
    let host = Arc::new(host.map_err(|e| format!("Cannot use {copies} for working copies: {e}"))?);
    let local = url.starts_with("http://");
    let mirrors = Mirrors::new(Arc::clone(&engine), Arc::clone(&host), ToGit::new(reach_inside(), local))?;
    // The names of organizations start with a letter, so this is in nobody's way.
    let kept = Path::new(copies).join(".advisories");
    let advisories = Advisories::new(Place::setting(set("ADVISORIES").as_deref()), kept, Reading::new(local));
    let advisories = advisories.map_err(|e| format!("Cannot use {copies} for working copies: {e}"))?;
    upkeep::start(&engine, post);
    upkeep::start_code(&engine, Arc::clone(&host), mirrors, Arc::new(advisories));
    let app = http::router(Arc::clone(&engine), web.as_deref())
        .merge(git::routes(Arc::clone(&engine), host.clone()))
        .merge(lfs::routes(lfs::Site { engine: Arc::clone(&engine), passes, address: address.clone() }));
    let app = server::limits::limited(app, Arc::new(now));
    let app = app.layer(axum::middleware::from_fn_with_state(Arc::clone(&engine), doors::before));
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let listener =
            tokio::net::TcpListener::bind(listen).await.map_err(|e| format!("Cannot listen on {listen}: {e}"))?;
        let by_ssh = async {
            let Some((at, key)) = door else { return std::future::pending().await };
            let listener = tokio::net::TcpListener::bind(at);
            let listener = listener.await.map_err(|e| format!("Cannot listen on {at} for SSH: {e}"))?;
            ssh::serve(listener, engine, host, address, key).await.map_err(|e| e.to_string())
        };
        println!("Plumbline is at {url}");
        let stop = async {
            let _ = tokio::signal::ctrl_c().await;
        };
        tokio::select! {
            r = axum::serve(listener, app) => r.map_err(|e| e.to_string()),
            r = by_ssh => r,
            () = stop => Ok(()),
        }
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options: BTreeMap<&str, &str> =
        args.iter().skip(1).zip(args.iter().skip(2)).step_by(2).map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let option = |name: &str| options.get(name).copied();
    let copies = option("--copies").unwrap_or("plumbline-copies");
    let files = option("--files").unwrap_or("plumbline-files");
    let result = match (args.first().map(String::as_str), option("--org"), option("--owner")) {
        (Some("init"), Some(org), Some(owner)) => init(org, owner, files),
        (Some("serve"), ..) => serve(Serve {
            listen: option("--listen").unwrap_or("127.0.0.1:8080"),
            web: option("--web").map(Into::into),
            files,
            signing_key: option("--signing-key"),
            copies,
            ssh: option("--ssh"),
            ssh_name: option("--ssh-name"),
        }),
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
