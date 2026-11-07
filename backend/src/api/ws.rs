// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! `WS /api/v1/ws`: the live stream (section 4.3).
//!
//! The first client message must be `{"type":"auth","token":"..."}` within
//! the auth timeout (5 s), because browsers cannot set headers on a
//! WebSocket and a token in the URL would leak into logs. After that the
//! server pushes a snapshot about once a second, answers JSON pings, sends
//! protocol pings every 20 s and re-checks the session every minute.
//! Based on the axum WebSocket example:
//! <https://github.com/tokio-rs/axum/tree/main/examples/websockets>.

use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use serde::{Deserialize, Serialize};
use tokio::time::{Instant, MissedTickBehavior, interval_at, timeout};

use super::live::current_snapshot;
use crate::auth::{self, AuthUser, Role};
use crate::state::AppState;

/// Close code for a missing or invalid token (private range 4000-4999).
pub const CLOSE_UNAUTHORIZED: u16 = 4401;
/// Close code when no auth message arrives in time.
pub const CLOSE_AUTH_TIMEOUT: u16 = 4408;

const PING_EVERY: Duration = Duration::from_secs(20);
const RECHECK_SESSION_EVERY: Duration = Duration::from_secs(60);
/// No frame at all from the client for this long means it is gone.
const IDLE_LIMIT: Duration = Duration::from_secs(60);

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientMessage {
    Auth {
        token: String,
    },
    Ping,
    #[serde(other)]
    Unknown,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ServerMessage<'a> {
    AuthOk { username: &'a str, role: Role },
    Pong,
}

/// `GET /api/v1/ws` upgrade.
pub async fn ws(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| session(socket, state))
}

async fn close(mut socket: WebSocket, code: u16, reason: &'static str) {
    let _ = socket
        .send(Message::Close(Some(CloseFrame {
            code,
            reason: reason.into(),
        })))
        .await;
}

fn text(value: &impl Serialize) -> Message {
    Message::Text(
        serde_json::to_string(value)
            .expect("message serialises")
            .into(),
    )
}

/// Waits for the auth message and resolves the token.
async fn authenticate(
    socket: &mut WebSocket,
    state: &AppState,
) -> Result<AuthUser, (u16, &'static str)> {
    let wait = Duration::from_millis(state.config.server.ws_auth_timeout_ms);
    let first = timeout(wait, socket.recv())
        .await
        .map_err(|_| (CLOSE_AUTH_TIMEOUT, "auth message expected within 5 s"))?;
    let token = match first {
        Some(Ok(Message::Text(t))) => match serde_json::from_str(t.as_str()) {
            Ok(ClientMessage::Auth { token }) => token,
            _ => return Err((CLOSE_UNAUTHORIZED, "first message must be auth")),
        },
        _ => return Err((CLOSE_UNAUTHORIZED, "first message must be auth")),
    };
    match auth::authenticate(&state.db, &token).await {
        Ok(Some(user)) => Ok(user),
        _ => Err((CLOSE_UNAUTHORIZED, "invalid or expired token")),
    }
}

async fn session(mut socket: WebSocket, state: AppState) {
    let user = match authenticate(&mut socket, &state).await {
        Ok(user) => user,
        Err((code, reason)) => return close(socket, code, reason).await,
    };
    if socket
        .send(text(&ServerMessage::AuthOk {
            username: &user.username,
            role: user.role,
        }))
        .await
        .is_err()
    {
        return;
    }
    tracing::debug!(user = %user.username, "websocket client connected");

    let snapshot_every = Duration::from_millis(state.config.server.ws_snapshot_ms.max(50));
    let mut snapshots = tokio::time::interval(snapshot_every);
    snapshots.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut pings = interval_at(Instant::now() + PING_EVERY, PING_EVERY);
    let mut recheck = interval_at(
        Instant::now() + RECHECK_SESSION_EVERY,
        RECHECK_SESSION_EVERY,
    );
    let mut last_seen = Instant::now();
    let mut alerts = state.alerts.subscribe();

    loop {
        let outgoing = tokio::select! {
            _ = snapshots.tick() => text(&current_snapshot(&state)),
            // Alerts are pushed the moment the engine raises or clears them.
            event = alerts.recv() => match event {
                Ok(e) => text(&e),
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            },
            _ = pings.tick() => {
                if last_seen.elapsed() > IDLE_LIMIT {
                    break;
                }
                Message::Ping(Vec::new().into())
            }
            _ = recheck.tick() => {
                if !matches!(auth::authenticate_session(&state.db, user.session_id).await, Ok(true)) {
                    return close(socket, CLOSE_UNAUTHORIZED, "session ended").await;
                }
                continue;
            }
            incoming = socket.recv() => {
                last_seen = Instant::now();
                match incoming {
                    Some(Ok(Message::Text(t))) => match serde_json::from_str(t.as_str()) {
                        Ok(ClientMessage::Ping) => text(&ServerMessage::Pong),
                        _ => continue,
                    },
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    // Protocol pings are answered by axum; pongs just mark activity.
                    Some(Ok(_)) => continue,
                }
            }
        };
        if socket.send(outgoing).await.is_err() {
            break;
        }
    }
    tracing::debug!(user = %user.username, "websocket client disconnected");
}
