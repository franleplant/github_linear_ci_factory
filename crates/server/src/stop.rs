//! Stopping without cutting anyone off (ADM-10). A server that is asked to stop takes no new
//! connections and finishes what it is doing. Pages and agents that only listen for news are let
//! go at once, and connect to another server or to the next one.

use axum::body::{Body, HttpBody};
use axum::extract::{Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::middleware::Next;
use axum::response::Response;
use futures_util::StreamExt;
use std::time::Duration;
use tokio::sync::watch;

/// How long to go on with what was begun, such as a large push. Whoever is cut off after that
/// tries again, and nothing is half done, because every change is one commit.
pub const PATIENCE: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct Stop(watch::Sender<bool>);
impl Default for Stop {
    fn default() -> Self {
        Stop(watch::Sender::new(false))
    }
}
impl Stop {
    pub fn ask(&self) {
        self.0.send_replace(true);
    }
    /// Returns once this server was asked to stop.
    pub async fn asked(self) {
        // It cannot fail, because the sender is held here.
        let _ = self.0.subscribe().wait_for(|stop| *stop).await;
    }
}

/// Ends streams of news when the server stops. Without this they would hold it up.
pub async fn let_go(State(stop): State<Stop>, r: Request, next: Next) -> Response {
    let r = next.run(r).await;
    let news = r.headers().get(CONTENT_TYPE).is_some_and(|t| t.as_bytes().starts_with(b"text/event-stream"));
    if !news || r.body().is_end_stream() {
        return r;
    }
    let (head, body) = r.into_parts();
    Response::from_parts(head, Body::from_stream(body.into_data_stream().take_until(Box::pin(stop.asked()))))
}

/// When the operating system asks this program to stop: Ctrl-C, or what containers and services
/// are sent.
pub async fn signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let interrupt = tokio::signal::ctrl_c();
    let Ok(mut terminate) = signal(SignalKind::terminate()) else {
        let _ = interrupt.await;
        return;
    };
    tokio::select! {
        _ = interrupt => {}
        _ = terminate.recv() => {}
    }
}
