use files::store::Files;
use kernel::log::sha256_hex;
use kernel::{Engine, Fault};
use server::{http, now, upkeep};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use store_pg::PgStore;

const HELP: &str = "\
server init --org NAME --owner NAME   Create an organization and print the owner's first access token.
server serve [--listen ADDRESS] [--web DIR] [--files DIR]   Serve Plumbline. The address is 127.0.0.1:8080 if left out.

--files is where code, recordings and other files are kept: plumbline-files if left out. Several
servers can share one directory.

DATABASE_URL is the address of a Postgres 15 or later, such as postgres://plumbline@localhost/plumbline.";

fn engine(files: &str) -> Result<Arc<Engine>, String> {
    let url = std::env::var("DATABASE_URL").map_err(|_| format!("DATABASE_URL is not set.\n\n{HELP}"))?;
    let store = PgStore::open(&url).map_err(|e| format!("Cannot open the database: {e:?}"))?;
    let files = Files::directory(files.as_ref()).map_err(|e| format!("Cannot use {files} for files: {e}"))?;
    Ok(Arc::new(app::engine(Arc::new(store), files)))
}

fn init(org: &str, owner: &str, files: &str) -> Result<(), String> {
    let mut random = [0; 32];
    getrandom::fill(&mut random).map_err(|e| e.to_string())?;
    let secret: String = random.iter().map(|b| format!("{b:02x}")).collect();
    let (name, owner, hash) = (org.to_owned(), owner.to_owned(), sha256_hex(secret.as_bytes()));
    let found = move |tx: &mut kernel::Tx| {
        Ok(access::found(tx, &name, &owner, access::members::Founder::Token(hash))?.id.into())
    };
    engine(files)?.system(org, "org.found", now(), found).map_err(|e| match e {
        Fault::Refused(r) => r.message,
        other => format!("{other:?}"),
    })?;
    println!("{secret}");
    Ok(())
}

fn serve(listen: &str, web: Option<PathBuf>, files: &str) -> Result<(), String> {
    let engine = engine(files)?;
    upkeep::start(&engine);
    let app = http::router(engine, web.as_deref());
    let runtime = tokio::runtime::Runtime::new().map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let listener =
            tokio::net::TcpListener::bind(listen).await.map_err(|e| format!("Cannot listen on {listen}: {e}"))?;
        println!("Plumbline is at http://{listen}");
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
    let files = option("--files").unwrap_or("plumbline-files");
    let result = match (args.first().map(String::as_str), option("--org"), option("--owner")) {
        (Some("init"), Some(org), Some(owner)) => init(org, owner, files),
        (Some("serve"), ..) => {
            serve(option("--listen").unwrap_or("127.0.0.1:8080"), option("--web").map(Into::into), files)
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
