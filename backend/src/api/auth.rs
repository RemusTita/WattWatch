//! `/auth/*` routes: sign in, sign out, current user and password change.

use axum::Json;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::http::header::USER_AGENT;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::ClientIp;
use crate::auth::{self, AuthUser, Role, invites, password, tokens};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::storage::{self, now_s};

#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct UserView {
    pub id: i64,
    pub username: String,
    pub role: Role,
}

#[derive(Serialize)]
pub struct SessionResponse {
    pub token: String,
    pub expires_at: DateTime<Utc>,
    pub user: UserView,
}

fn ts(secs: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(secs, 0).unwrap_or_default()
}

/// Creates a session for `user_id` and returns the plaintext token once.
pub async fn start_session(
    state: &AppState,
    user: UserView,
    headers: &HeaderMap,
) -> AppResult<SessionResponse> {
    let token = tokens::new_token();
    let expires_at = now_s() + auth::SESSION_DAYS * 86_400;
    let user_agent = headers
        .get(USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|ua| ua.chars().take(200).collect::<String>());
    storage::sessions::create(
        &state.db,
        user.id,
        &tokens::hash_token(&token),
        expires_at,
        user_agent.as_deref(),
    )
    .await?;
    Ok(SessionResponse {
        token,
        expires_at: ts(expires_at),
        user,
    })
}

/// `POST /auth/login`. Wrong username and wrong password give the same error.
pub async fn login(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> AppResult<Json<SessionResponse>> {
    // Per address first, before the username is looked at: one address
    // cannot get round the limit by changing the username every request.
    state
        .login_ip_limiter
        .check(&ip)
        .map_err(AppError::rate_limited)?;
    // No account can have a longer username or password, so these fail
    // without a hash and never become (large) rate-limit keys.
    let username = req.username.trim().to_lowercase();
    if username.chars().count() > MAX_USERNAME_LEN
        || req.password.chars().count() > password::MAX_LEN
    {
        return Err(AppError::invalid_credentials());
    }
    state
        .login_limiter
        .check(&format!("{ip}|{username}"))
        .map_err(AppError::rate_limited)?;
    state
        .login_account_limiter
        .check(&username)
        .map_err(AppError::rate_limited)?;

    let user = storage::users::find_by_username(&state.db, &username)
        .await?
        .filter(|u| u.disabled_at.is_none());
    let ok =
        password::verify_async(req.password, user.as_ref().map(|u| u.password_hash.clone())).await;
    let user = match (ok, user) {
        (true, Some(user)) => user,
        _ => {
            tracing::info!(%ip, "failed sign-in");
            return Err(AppError::invalid_credentials());
        }
    };
    let view = UserView {
        id: user.id,
        username: user.username,
        role: user.role,
    };
    Ok(Json(start_session(&state, view, &headers).await?))
}

/// `POST /auth/logout` deletes this session only.
pub async fn logout(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<serde_json::Value>> {
    storage::sessions::delete(&state.db, user.session_id).await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

#[derive(Serialize)]
pub struct MeResponse {
    pub id: i64,
    pub username: String,
    pub role: Role,
    pub session_expires_at: DateTime<Utc>,
}

/// `GET /auth/me`
pub async fn me(user: AuthUser) -> Json<MeResponse> {
    Json(MeResponse {
        id: user.id,
        username: user.username,
        role: user.role,
        session_expires_at: ts(user.session_expires_at),
    })
}

#[derive(Deserialize)]
pub struct PasswordChange {
    pub current_password: String,
    pub new_password: String,
}

/// `POST /auth/password`. Signs out every other session of the user.
pub async fn change_password(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<PasswordChange>,
) -> AppResult<Json<serde_json::Value>> {
    state
        .login_limiter
        .check(&format!("password|{}", user.id))
        .map_err(AppError::rate_limited)?;
    password::validate(&req.new_password).map_err(AppError::bad_request)?;
    let stored = storage::users::find_by_id(&state.db, user.id)
        .await?
        .ok_or_else(AppError::unauthorized)?;
    if !password::verify_async(req.current_password, Some(stored.password_hash)).await {
        return Err(AppError::invalid_credentials());
    }
    let new_hash = password::hash_async(req.new_password)
        .await
        .map_err(AppError::internal)?;
    storage::users::set_password_hash(&state.db, user.id, &new_hash).await?;
    let signed_out = storage::sessions::delete_others(&state.db, user.id, user.session_id).await?;
    Ok(Json(
        serde_json::json!({ "ok": true, "other_sessions_signed_out": signed_out }),
    ))
}

#[derive(Serialize)]
pub struct AuthStatus {
    pub setup_required: bool,
}

/// `GET /auth/status`, public: only says whether first-run setup is needed.
pub async fn status(State(state): State<AppState>) -> AppResult<Json<AuthStatus>> {
    Ok(Json(AuthStatus {
        setup_required: storage::users::count(&state.db).await? == 0,
    }))
}

#[derive(Deserialize)]
pub struct CodeCheck {
    pub code: String,
}

#[derive(Serialize)]
pub struct CodeInfo {
    /// `"setup"` for the first-run code, `"invite"` otherwise.
    pub kind: &'static str,
    pub role: Role,
}

fn invalid_code() -> AppError {
    AppError::new(
        axum::http::StatusCode::BAD_REQUEST,
        "invalid_code",
        "This code is not valid, has been used or has expired",
    )
}

/// `POST /auth/code`, public and rate-limited: tells the register screen
/// which role a code gives before the form is submitted.
pub async fn check_code(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(req): Json<CodeCheck>,
) -> AppResult<Json<CodeInfo>> {
    state
        .register_limiter
        .check(&format!("code|{ip}"))
        .map_err(AppError::rate_limited)?;
    let hash = tokens::hash_token(&invites::normalise(&req.code));
    let invite = storage::invites::peek_usable(&state.db, &hash)
        .await?
        .ok_or_else(invalid_code)?;
    Ok(Json(CodeInfo {
        kind: if invite.is_setup { "setup" } else { "invite" },
        role: invite.role,
    }))
}

#[derive(Deserialize)]
pub struct RegisterRequest {
    pub code: String,
    pub username: String,
    pub password: String,
}

/// The longest username [`validate_username`] accepts.
pub const MAX_USERNAME_LEN: usize = 32;

/// Usernames: 3 to 32 letters, digits, `.`, `_` or `-`.
pub fn validate_username(username: &str) -> Result<(), String> {
    let ok_len = (3..=MAX_USERNAME_LEN).contains(&username.chars().count());
    let ok_chars = username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    if ok_len && ok_chars {
        Ok(())
    } else {
        Err("Username must be 3 to 32 letters, digits, dots, dashes or underscores".into())
    }
}

/// `POST /auth/register`: creates the account with the role stored on the
/// code (never one from the request), burns the code and signs the user in.
pub async fn register(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(req): Json<RegisterRequest>,
) -> AppResult<Json<SessionResponse>> {
    state
        .register_limiter
        .check(&format!("register|{ip}"))
        .map_err(AppError::rate_limited)?;
    let username = req.username.trim().to_owned();
    validate_username(&username).map_err(AppError::bad_request)?;
    password::validate(&req.password).map_err(AppError::bad_request)?;
    let code_hash = tokens::hash_token(&invites::normalise(&req.code));
    let password_hash = password::hash_async(req.password)
        .await
        .map_err(AppError::internal)?;

    // Look up the code, create the user and burn the code atomically.
    let mut tx = state.db.begin().await?;
    let invite = storage::invites::find_usable(&mut tx, &code_hash)
        .await?
        .ok_or_else(invalid_code)?;
    let user_id = sqlx::query(
        "INSERT INTO users (username, password_hash, role, created_at) VALUES (?, ?, ?, ?)",
    )
    .bind(&username)
    .bind(&password_hash)
    .bind(invite.role)
    .bind(now_s())
    .execute(&mut *tx)
    .await
    .map_err(|e| {
        if storage::users::is_unique_violation(&e) {
            AppError::new(
                axum::http::StatusCode::CONFLICT,
                "username_taken",
                "That username is taken",
            )
        } else {
            e.into()
        }
    })?
    .last_insert_rowid();
    if !storage::invites::mark_used(&mut tx, invite.id, user_id).await? {
        return Err(invalid_code());
    }
    tx.commit().await?;
    tracing::info!(%username, role = ?invite.role, setup = invite.is_setup, "account registered");

    let view = UserView {
        id: user_id,
        username,
        role: invite.role,
    };
    Ok(Json(start_session(&state, view, &headers).await?))
}

#[derive(Deserialize)]
pub struct DeleteAccount {
    pub password: String,
}

/// `DELETE /auth/account`: deletes the signed-in user's own account after
/// checking their password. The last admin cannot delete themselves,
/// otherwise nobody could manage the system.
pub async fn delete_account(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<DeleteAccount>,
) -> AppResult<Json<serde_json::Value>> {
    state
        .login_limiter
        .check(&format!("delete|{}", user.id))
        .map_err(AppError::rate_limited)?;
    let stored = storage::users::find_by_id(&state.db, user.id)
        .await?
        .ok_or_else(AppError::unauthorized)?;
    if !password::verify_async(req.password, Some(stored.password_hash)).await {
        return Err(AppError::invalid_credentials());
    }
    if user.is_admin() && storage::users::count_admins(&state.db).await? <= 1 {
        return Err(AppError::new(
            axum::http::StatusCode::CONFLICT,
            "last_admin",
            "You are the only admin, so this account cannot be deleted",
        ));
    }
    storage::users::delete(&state.db, user.id).await?;
    tracing::info!(username = %user.username, "account deleted");
    Ok(Json(serde_json::json!({ "ok": true })))
}
