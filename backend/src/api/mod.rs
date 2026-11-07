// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! HTTP routes. Everything lives under the versioned `/api/v1` prefix.

use std::convert::Infallible;
use std::net::SocketAddr;

use axum::Router;
use axum::extract::{ConnectInfo, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderValue, Method, header};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{delete, get, post};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::auth::AuthUser;
use crate::error::AppError;
use crate::state::AppState;

pub mod alerts;
pub mod auth;
pub mod carbon;
pub mod dev;
pub mod energy;
pub mod history;
pub mod invites;
pub mod live;
pub mod status;
pub mod tariff;
pub mod ws;

pub fn router(state: AppState) -> Router {
    // The only routes reachable without a token.
    let public = Router::new()
        .route("/health", get(status::health))
        .route("/auth/status", get(auth::status))
        .route("/auth/code", post(auth::check_code))
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        // Authenticated by its first message instead of a header.
        .route("/ws", get(ws::ws));

    // Everything else needs a valid session. The middleware runs before any
    // handler, so a route added here is protected by default. Admin-only
    // handlers additionally take `RequireAdmin`.
    let protected = Router::new()
        .route("/live", get(live::live))
        .route("/status", get(status::status))
        .route("/history", get(history::history))
        .route("/energy/daily", get(energy::daily))
        .route("/energy/summary", get(energy::summary))
        .route("/alerts", get(alerts::list))
        .route("/alerts/history", delete(alerts::clear_history))
        .route("/alerts/{id}/ack", post(alerts::acknowledge))
        .route(
            "/settings/alerts",
            get(alerts::get_settings).put(alerts::put_settings),
        )
        .route("/carbon/current", get(carbon::current))
        .route("/carbon/today", get(carbon::today))
        .route("/tariff", get(tariff::get_tariff))
        .route("/tariff/refresh", post(tariff::refresh))
        .route("/tariff/products", get(tariff::products))
        .route(
            "/settings/tariff",
            get(tariff::get_settings).put(tariff::put_settings),
        )
        .route(
            "/settings/carbon",
            get(carbon::get_settings).put(carbon::put_settings),
        )
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/auth/password", post(auth::change_password))
        .route("/auth/account", delete(auth::delete_account))
        .route("/invites", post(invites::create).get(invites::list))
        .route("/invites/{id}", delete(invites::revoke))
        .route("/dev/scenario", post(dev::switch_scenario))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            require_session,
        ));

    let cors = cors_layer(&state.config.server.cors_origins);
    Router::new()
        .nest("/api/v1", public.merge(protected))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// CORS for the web build of the app. Native apps do not need it.
fn cors_layer(origins: &[String]) -> CorsLayer {
    let allow = if origins.iter().any(|o| o == "*") {
        AllowOrigin::any()
    } else {
        AllowOrigin::list(origins.iter().filter_map(|o| HeaderValue::from_str(o).ok()))
    };
    CorsLayer::new()
        .allow_origin(allow)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers([header::AUTHORIZATION, header::CONTENT_TYPE, header::ACCEPT])
        .max_age(std::time::Duration::from_secs(3600))
}

/// The peer IP address, used as a rate-limit key. Falls back to `"unknown"`
/// when the server was not started with connect info (for example in tests
/// that call the router directly). Forwarded headers are ignored because a
/// client can set them to anything.
pub struct ClientIp(pub String);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Infallible> {
        Ok(Self(
            parts
                .extensions
                .get::<ConnectInfo<SocketAddr>>()
                .map_or_else(|| "unknown".to_owned(), |ci| ci.0.ip().to_string()),
        ))
    }
}

/// Rejects requests without a valid bearer token (`401`) and stores the
/// [`AuthUser`] in the request so handlers do not look it up again.
async fn require_session(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let (mut parts, body) = request.into_parts();
    let user = AuthUser::from_request_parts(&mut parts, &state).await?;
    parts.extensions.insert(user);
    Ok(next.run(Request::from_parts(parts, body)).await)
}
