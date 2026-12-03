//! Authentication: password hashing, opaque session tokens, roles and the
//! extractor that turns `Authorization: Bearer <token>` into an [`AuthUser`].

use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::state::AppState;
use crate::storage::{self, Db};

pub mod invites;
pub mod password;
pub mod rate_limit;
pub mod tokens;

/// Sessions last 30 days.
pub const SESSION_DAYS: i64 = 30;

/// The setup code stays valid for 7 days (a restart replaces it anyway).
pub const SETUP_CODE_DAYS: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Viewer,
}

/// The signed-in user behind a request.
#[derive(Debug, Clone, Serialize)]
pub struct AuthUser {
    pub id: i64,
    pub username: String,
    pub role: Role,
    #[serde(skip)]
    pub session_id: i64,
    #[serde(skip)]
    pub session_expires_at: i64,
}

impl AuthUser {
    pub fn is_admin(&self) -> bool {
        self.role == Role::Admin
    }
}

/// Resolves a plaintext token to its user: hash it, look the hash up, check
/// expiry and that the user is not disabled.
pub async fn authenticate(db: &Db, token: &str) -> Result<Option<AuthUser>, AppError> {
    let found = storage::sessions::find_valid(db, &tokens::hash_token(token)).await?;
    Ok(found.map(|s| AuthUser {
        id: s.user_id,
        username: s.username,
        role: s.role,
        session_id: s.session_id,
        session_expires_at: s.expires_at,
    }))
}

/// `true` while the session still exists, is unexpired and its user enabled
/// (used by long-lived WebSocket connections).
pub async fn authenticate_session(db: &Db, session_id: i64) -> Result<bool, sqlx::Error> {
    let found: Option<i64> = sqlx::query_scalar(
        "SELECT s.id FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.id = ? AND s.expires_at > ? AND u.disabled_at IS NULL",
    )
    .bind(session_id)
    .bind(storage::now_s())
    .fetch_optional(db)
    .await?;
    Ok(found.is_some())
}

/// The token from an `Authorization: Bearer ...` header.
pub fn bearer_token(parts: &Parts) -> Option<&str> {
    let value = parts.headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    (scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty()).then(|| token.trim())
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        // Already resolved by the `require_session` middleware.
        if let Some(user) = parts.extensions.get::<AuthUser>() {
            return Ok(user.clone());
        }
        let token = bearer_token(parts).ok_or_else(AppError::unauthorized)?;
        authenticate(&state.db, token)
            .await?
            .ok_or_else(AppError::unauthorized)
    }
}

/// An [`AuthUser`] who must be an admin (`403` otherwise).
pub struct RequireAdmin(pub AuthUser);

impl FromRequestParts<AppState> for RequireAdmin {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let user = AuthUser::from_request_parts(parts, state).await?;
        if user.is_admin() {
            Ok(Self(user))
        } else {
            Err(AppError::forbidden())
        }
    }
}

/// When there are no users yet, issues a one-time admin setup code and
/// returns its plaintext (to print once). Only the hash is stored.
pub async fn ensure_setup_code(db: &Db) -> Result<Option<String>, sqlx::Error> {
    if storage::users::count(db).await? > 0 {
        // Clean up a code left from before the first account was created.
        storage::invites::delete_setup_codes(db).await?;
        return Ok(None);
    }
    let (shown, normalised) = invites::generate_code();
    storage::invites::replace_setup_code(
        db,
        &tokens::hash_token(&normalised),
        &invites::hint(&normalised),
        storage::now_s() + SETUP_CODE_DAYS * 86_400,
    )
    .await?;
    Ok(Some(shown))
}
