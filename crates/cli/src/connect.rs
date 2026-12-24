//! Connects a program that speaks SSH, such as an editor, to a workbench (CI-20). SSH starts this
//! program and speaks through its input and output, so nothing has to listen anywhere.

use crate::PROGRAM;
use crate::config::Env;
use crate::run::{Failed, Result, base64, escaped, misused};
use crate::sign_in;
use network::lines::{Frame, Line, Refused, Way, connect};
use serde_json::json;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};

/// What a workbench is called for SSH: its identifier, and this after it.
const ENDING: &str = ".workbench";
/// How often it is looked whether the access token has to be replaced. The server looks as often.
const LOOK: Duration = Duration::from_secs(20);

/// The lines for the settings of SSH, for all workbenches there will ever be. Who the machine is was
/// checked already, because the line to it comes from the server.
pub fn setup() -> String {
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    format!(
        "\nHost *{ENDING}\n  User root\n  ProxyCommand {PROGRAM} connect %h\n  StrictHostKeyChecking no\n  \
         UserKnownHostsFile {nowhere}\n  LogLevel ERROR\n"
    )
}

/// The proxy that this machine's settings name for this address.
fn through(url: &str) -> Option<((String, u16), Option<String>)> {
    let p = ureq::Proxy::try_from_env()?;
    if url.parse().is_ok_and(|u| p.is_no_proxy(&u)) {
        return None;
    }
    let key = p.username().map(|u| format!("{u}:{}", p.password().unwrap_or_default()));
    Some(((p.host().to_owned(), p.port()), key.map(|k| format!("Basic {}", base64(k.as_bytes())))))
}

/// Carries what SSH says until either side ends.
pub fn carry(env: Env, which: &str) -> Result<()> {
    let wrong = |e: std::io::Error| misused(format!("This program cannot start: {e}"));
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(wrong)?;
    let done = runtime.block_on(async { carried(env, which, tokio::io::stdin(), tokio::io::stdout()).await });
    // Something may still wait for input that never comes.
    runtime.shutdown_background();
    done
}
async fn carried(env: Env<'_>, which: &str, from: impl AsyncRead, to: impl AsyncWrite) -> Result<()> {
    let client = sign_in::current(env)?;
    let id = which.strip_suffix(ENDING).unwrap_or(which);
    // Says in words why somebody does not get in, which a line cannot.
    let how = crate::command::How::default();
    let d = client.ask("previews.get", &json!({ "preview": id }), &how)?;
    let about = &d["output"];
    if about["kind"] != "workbench" {
        return Err(misused("Only a workbench lets an editor in. Open one with `plumbline workbenches open`."));
    }
    if about["state"] == "closed" {
        return Err(misused(format!(
            "This workbench is closed. Open it again on its page, or with `{PROGRAM} workbenches open`."
        )));
    }
    let shown = format!("Bearer {}", client.to.token);
    let way = Way {
        url: client.to.url.clone(),
        authorization: shown.clone(),
        ours: true,
        through: through(&client.to.url),
        ..Way::default()
    };
    let path = format!("/editor/{}/{}", escaped(&client.to.org), escaped(id));
    // A machine that is only just ready needs a moment.
    let line = connect(&way, &path).await.map_err(|e| match e {
        Refused::No => misused("The server does not let you in to this workbench. Only whoever opened it can use it, and only while it is open."),
        Refused::Away(why) => Failed::Unreachable(format!("{} cannot be reached: {why}", client.to.url)),
    })?;
    let again = line.send.clone();
    let renew = async {
        let mut shown = shown;
        loop {
            tokio::time::sleep(LOOK).await;
            // It may be that the server does not answer for a moment. It is asked again then.
            let Ok(c) = sign_in::current(env) else { continue };
            let next = format!("Bearer {}", c.to.token);
            if next != shown {
                let _ = again.send(Frame::Text(next.clone())).await;
                shown = next;
            }
        }
    };
    tokio::select! {
        () = both(line, from, to) => Ok(()),
        () = renew => Ok(()),
    }
}
async fn both(line: Line, from: impl AsyncRead, to: impl AsyncWrite) {
    let (from, to) = (std::pin::pin!(from), std::pin::pin!(to));
    line.carry(tokio::io::join(from, to)).await;
}
