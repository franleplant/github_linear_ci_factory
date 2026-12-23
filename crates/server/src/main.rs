use files::store::Files;
use githost::Host;
use kernel::log::sha256_hex;
use kernel::op::ACCOUNTS;
use kernel::{Engine, Fault};
use server::front::Front;
use server::mail::Post;
use server::{git, http, now, upkeep};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use store_pg::PgStore;

const HELP: &str = "\
server init --org NAME --owner NAME   Create an organization and print the owner's first access token.
server serve [--listen ADDRESS] [--web DIR] [--files DIR] [--copies DIR]   Serve Plumbline. The address is 127.0.0.1:8080 if left out.

--files is where code, recordings and other files are kept: plumbline-files if left out. Several
servers can share one directory. --copies is where this server keeps working copies of repositories,
plumbline-copies if left out. It is this server's own, and can be deleted while it is stopped.

DATABASE_URL is the address of a Postgres 15 or later, such as postgres://plumbline@localhost/plumbline.
PUBLIC_URL is where people reach Plumbline, such as https://plumbline.example. It starts with https://, except for
  localhost, because browsers only allow passkeys there. http://localhost:PORT if left out.
SECRET_KEY is any 32 characters or more that nobody can guess. It encrypts the secrets that Plumbline has to be able to
  read again. Passwords and single sign-on with a client secret need it. Keep it: without it they are lost.
SMTP_URL and MAIL_FROM say how mail is sent, such as smtps://user:password@smtp.example and plumbline@example.com. Without
  them mail is printed here, or written to the directory MAIL_DIR.";

fn engine(files: &str, front: Front) -> Result<Arc<Engine>, String> {
    let url = std::env::var("DATABASE_URL").map_err(|_| format!("DATABASE_URL is not set.\n\n{HELP}"))?;
    let store = PgStore::open(&url).map_err(|e| format!("Cannot open the database: {e:?}"))?;
    let files = Files::directory(files.as_ref()).map_err(|e| format!("Cannot use {files} for files: {e}"))?;
    Ok(Arc::new(app::engine(Arc::new(store), files).with(front)))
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
    let front = Front::new("http://localhost", None)?;
    engine(files, front)?.system(org, "org.found", now(), found).map_err(|e| match e {
        Fault::Refused(r) => r.message,
        other => format!("{other:?}"),
    })?;
    println!("{secret}");
    Ok(())
}

fn serve(listen: &str, web: Option<PathBuf>, files: &str, copies: &str) -> Result<(), String> {
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let port = listen.rsplit(':').next().unwrap_or("8080");
    let url = set("PUBLIC_URL").unwrap_or_else(|| format!("http://localhost:{port}"));
    let front = Front::new(&url, set("SECRET_KEY").as_deref())?;
    let post = Post::new(set("SMTP_URL").as_deref(), set("MAIL_FROM").as_deref(), set("MAIL_DIR").as_deref())?;
    let engine = engine(files, front)?;
    upkeep::start(&engine, post);
    let host = Host::new(Arc::clone(&engine), copies.as_ref());
    let host = host.map_err(|e| format!("Cannot use {copies} for working copies: {e}"))?;
    let app = http::router(Arc::clone(&engine), web.as_deref()).merge(git::routes(engine, host));
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let listener =
            tokio::net::TcpListener::bind(listen).await.map_err(|e| format!("Cannot listen on {listen}: {e}"))?;
        println!("Plumbline is at {url}");
        let stop = async {
            let _ = tokio::signal::ctrl_c().await;
        };
        tokio::select! {
            r = axum::serve(listener, app) => r.map_err(|e| e.to_string()),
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
        (Some("serve"), ..) => {
            serve(option("--listen").unwrap_or("127.0.0.1:8080"), option("--web").map(Into::into), files, copies)
        }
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
