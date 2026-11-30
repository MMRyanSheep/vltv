use std::{
    collections::HashMap,
    env,
    num::NonZeroU32,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use anyhow::{Context, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, FromRequestParts, Path, State},
    http::{StatusCode, header::AUTHORIZATION, request::Parts},
    routing::get,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::{
    digest, pbkdf2,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tokio::sync::Semaphore;
use uuid::Uuid;

use crate::{ApiError, AppState};

const SESSION_SECONDS: i32 = 8 * 60 * 60;
const PASSWORD_ITERATIONS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();
const ATTEMPT_WINDOW: Duration = Duration::from_secs(60);

pub struct Auth {
    attempts: Mutex<HashMap<String, (Instant, u8)>>,
    password_slots: Arc<Semaphore>,
}

impl Default for Auth {
    fn default() -> Self {
        Self {
            attempts: Mutex::default(),
            password_slots: Arc::new(Semaphore::new(4)),
        }
    }
}

impl Auth {
    fn attempt(&self, key: &str) -> Result<(), ApiError> {
        let mut attempts = self.attempts.lock().map_err(ApiError::internal)?;
        let now = Instant::now();
        attempts.retain(|_, (start, _)| now.duration_since(*start) < ATTEMPT_WINDOW);
        if attempts.len() >= 4096 && !attempts.contains_key(key) {
            return Err(too_many_attempts());
        }
        let (_, count) = attempts.entry(key.into()).or_insert((now, 0));
        if *count >= 5 {
            return Err(too_many_attempts());
        }
        *count += 1;
        Ok(())
    }

    async fn password_work<T: Send + 'static>(
        &self,
        operation: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, ApiError> {
        let slot = self
            .password_slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| too_many_attempts())?;
        tokio::task::spawn_blocking(move || {
            let _slot = slot;
            operation()
        })
        .await
        .map_err(ApiError::internal)
    }
}

#[derive(Serialize, sqlx::FromRow)]
struct Profile {
    account_id: Uuid,
    nickname: String,
    bio: String,
    player_id: Option<Uuid>,
    player_name: Option<String>,
}

#[derive(sqlx::FromRow, Serialize)]
pub(super) struct Viewer {
    pub account_id: Uuid,
    username: String,
    nickname: String,
    bio: String,
    pub is_admin: bool,
}

pub(super) struct UserSession {
    pub viewer: Viewer,
    token_hash: Vec<u8>,
}

impl FromRequestParts<AppState> for UserSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let hash = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .filter(|token| token.len() == 43)
            .map(token_hash)
            .ok_or_else(unauthorized)?;
        let viewer = sqlx::query_as::<_, Viewer>(
            "SELECT a.account_id, a.username, a.nickname, a.bio, a.is_admin
             FROM account_sessions s JOIN accounts a USING (account_id)
             WHERE s.token_hash = $1 AND s.expires_at > now()",
        )
        .bind(&hash)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(unauthorized)?;
        Ok(Self {
            viewer,
            token_hash: hash,
        })
    }
}

pub(super) struct AdminSession(UserSession);

impl FromRequestParts<AppState> for AdminSession {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let session = UserSession::from_request_parts(parts, state).await?;
        if !session.viewer.is_admin {
            return Err(forbidden());
        }
        Ok(Self(session))
    }
}

#[derive(Deserialize)]
struct Credentials {
    username: String,
    password: String,
}

#[derive(Serialize)]
struct SessionToken {
    token: String,
    max_age: i32,
}

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/session", get(current).post(login).delete(logout))
        .route("/auth/register", axum::routing::post(register))
        .route(
            "/admin/session",
            get(check_admin).post(legacy_login).delete(legacy_logout),
        )
        .route("/users/{id}", get(profile))
        .route("/account", axum::routing::patch(update_profile))
        .layer(DefaultBodyLimit::max(16 * 1024))
}

pub(super) async fn bootstrap(db: &PgPool) -> anyhow::Result<()> {
    let username = env::var_os("VLTV_ADMIN_USER");
    let password = env::var_os("VLTV_ADMIN_PASSWORD");
    if username.is_none() && password.is_none() {
        return Ok(());
    }
    let username = env::var("VLTV_ADMIN_USER").context("Set VLTV_ADMIN_USER")?;
    let password = env::var("VLTV_ADMIN_PASSWORD").context("Set VLTV_ADMIN_PASSWORD")?;
    let username = username.trim();
    ensure!(!username.is_empty(), "VLTV_ADMIN_USER must not be empty");
    ensure!(
        !password.trim().is_empty(),
        "VLTV_ADMIN_PASSWORD must not be empty"
    );

    let mut tx = db.begin().await?;
    sqlx::query("LOCK TABLE accounts IN SHARE ROW EXCLUSIVE MODE")
        .execute(&mut *tx)
        .await?;
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM accounts WHERE is_bootstrap)")
            .fetch_one(&mut *tx)
            .await?;
    if !exists {
        let (salt, hash) = tokio::task::spawn_blocking(move || hash_password(&password))
            .await?
            .map_err(|_| anyhow::anyhow!("Could not generate administrator password salt"))?;
        let created = sqlx::query(
            "INSERT INTO accounts (username, username_key, nickname, password_salt, password_hash, is_admin, is_bootstrap)
             VALUES ($1, $2, $1, $3, $4, true, true) ON CONFLICT (username_key) DO NOTHING",
        )
        .bind(username).bind(username_key(username)).bind(&salt[..]).bind(&hash[..])
        .execute(&mut *tx).await?;
        ensure!(
            created.rows_affected() == 1,
            "VLTV_ADMIN_USER is already registered. Choose a different bootstrap username."
        );
    }
    tx.commit().await?;
    Ok(())
}

fn username_key(username: &str) -> String {
    username.trim().to_lowercase()
}

fn hash_password(password: &str) -> Result<([u8; 16], [u8; 32]), ring::error::Unspecified> {
    let mut salt = [0; 16];
    SystemRandom::new().fill(&mut salt)?;
    let mut hash = [0; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        PASSWORD_ITERATIONS,
        &salt,
        password.as_bytes(),
        &mut hash,
    );
    Ok((salt, hash))
}

fn token_hash(token: &str) -> Vec<u8> {
    digest::digest(&digest::SHA256, token.as_bytes())
        .as_ref()
        .to_vec()
}

fn too_many_attempts() -> ApiError {
    ApiError(
        StatusCode::TOO_MANY_REQUESTS,
        "尝试次数过多，请稍后重试".into(),
    )
}

fn unauthorized() -> ApiError {
    ApiError(StatusCode::UNAUTHORIZED, "请重新登录".into())
}

fn forbidden() -> ApiError {
    ApiError(StatusCode::FORBIDDEN, "需要管理员权限".into())
}

async fn issue_session(
    db: impl sqlx::PgExecutor<'_>,
    account_id: Uuid,
) -> Result<Json<SessionToken>, ApiError> {
    let mut bytes = [0; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(ApiError::internal)?;
    let token = URL_SAFE_NO_PAD.encode(bytes);
    sqlx::query(
        "WITH expired AS (DELETE FROM account_sessions WHERE expires_at <= now())
         INSERT INTO account_sessions (token_hash, account_id, expires_at)
         VALUES ($1, $2, now() + make_interval(secs => $3::double precision))",
    )
    .bind(token_hash(&token))
    .bind(account_id)
    .bind(f64::from(SESSION_SECONDS))
    .execute(db)
    .await?;
    Ok(Json(SessionToken {
        token,
        max_age: SESSION_SECONDS,
    }))
}

async fn register(
    State(state): State<AppState>,
    Json(input): Json<Credentials>,
) -> Result<(StatusCode, Json<SessionToken>), ApiError> {
    let username = input.username.trim();
    if !(3..=32).contains(&username.chars().count())
        || !username
            .chars()
            .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-'))
    {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "用户名须为 3–32 个文字、数字、下划线或连字符".into(),
        ));
    }
    if !(8..=128).contains(&input.password.chars().count()) || input.password.trim().is_empty() {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "密码须为 8–128 个字符".into(),
        ));
    }
    let key = username_key(username);
    let (salt, hash) = state
        .auth
        .password_work(move || hash_password(&input.password))
        .await?
        .map_err(ApiError::internal)?;
    let mut tx = state.db.begin().await?;
    let account_id = sqlx::query_scalar(
        "INSERT INTO accounts (username, username_key, nickname, password_salt, password_hash)
         VALUES ($1, $2, $1, $3, $4) ON CONFLICT (username_key) DO NOTHING RETURNING account_id",
    )
    .bind(username)
    .bind(key)
    .bind(&salt[..])
    .bind(&hash[..])
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| ApiError(StatusCode::CONFLICT, "用户名已被使用".into()))?;
    let session = issue_session(&mut *tx, account_id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, session))
}

async fn login(
    State(state): State<AppState>,
    Json(input): Json<Credentials>,
) -> Result<Json<SessionToken>, ApiError> {
    authenticate(&state, input, false).await
}

async fn legacy_login(
    State(state): State<AppState>,
    Json(input): Json<Credentials>,
) -> Result<Json<SessionToken>, ApiError> {
    authenticate(&state, input, true).await
}

async fn authenticate(
    state: &AppState,
    input: Credentials,
    admin_only: bool,
) -> Result<Json<SessionToken>, ApiError> {
    let invalid = || ApiError(StatusCode::UNAUTHORIZED, "用户名或密码错误".into());
    let key = username_key(&input.username);
    state.auth.attempt(&key)?;
    let credentials: Option<(Uuid, Vec<u8>, Vec<u8>, bool)> = sqlx::query_as(
        "SELECT account_id, password_salt, password_hash, is_admin FROM accounts WHERE username_key = $1",
    )
    .bind(&key).fetch_optional(&state.db).await?;
    let password = input.password;
    let account = state
        .auth
        .password_work(move || {
            let (salt, hash) = credentials
                .as_ref()
                .map(|(_, salt, hash, _)| (salt.as_slice(), hash.as_slice()))
                .unwrap_or((&[0; 16], &[0; 32]));
            pbkdf2::verify(
                pbkdf2::PBKDF2_HMAC_SHA256,
                PASSWORD_ITERATIONS,
                salt,
                password.as_bytes(),
                hash,
            )
            .ok()
            .and(credentials)
            .map(|(id, _, _, admin)| (id, admin))
        })
        .await?
        .ok_or_else(invalid)?;
    state
        .auth
        .attempts
        .lock()
        .map_err(ApiError::internal)?
        .remove(&key);
    if admin_only && !account.1 {
        return Err(forbidden());
    }
    issue_session(&state.db, account.0).await
}

async fn current(session: UserSession) -> Json<Viewer> {
    Json(session.viewer)
}

async fn check_admin(_: AdminSession) -> StatusCode {
    StatusCode::NO_CONTENT
}

async fn legacy_logout(
    State(state): State<AppState>,
    AdminSession(session): AdminSession,
) -> Result<StatusCode, ApiError> {
    logout(State(state), session).await
}

async fn logout(
    State(state): State<AppState>,
    session: UserSession,
) -> Result<StatusCode, ApiError> {
    sqlx::query("DELETE FROM account_sessions WHERE token_hash = $1")
        .bind(session.token_hash)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn profile(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Profile>, ApiError> {
    sqlx::query_as(
        "SELECT a.account_id, a.nickname, a.bio, a.player_id, p.display_name AS player_name
         FROM accounts a LEFT JOIN players p USING (player_id) WHERE a.account_id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .map(Json)
    .ok_or_else(|| ApiError(StatusCode::NOT_FOUND, "找不到该用户".into()))
}

#[derive(Deserialize)]
struct ProfileUpdate {
    nickname: String,
    bio: String,
}

pub(super) fn text_body(value: &str, min: usize, max: usize, multiline: bool) -> Option<&str> {
    let value = value.trim();
    ((min..=max).contains(&value.chars().count())
        && !value
            .chars()
            .any(|ch| ch.is_control() && !(multiline && matches!(ch, '\n' | '\r' | '\t'))))
    .then_some(value)
}

async fn update_profile(
    State(state): State<AppState>,
    session: UserSession,
    Json(input): Json<ProfileUpdate>,
) -> Result<StatusCode, ApiError> {
    let nickname = text_body(&input.nickname, 1, 40, false).ok_or_else(|| {
        ApiError(
            StatusCode::BAD_REQUEST,
            "昵称须为 1–40 个字符的单行文字".into(),
        )
    })?;
    let bio = text_body(&input.bio, 0, 300, true)
        .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "简介不能超过 300 个字符".into()))?;
    sqlx::query("UPDATE accounts SET nickname = $2, bio = $3 WHERE account_id = $1")
        .bind(session.viewer.account_id)
        .bind(nickname)
        .bind(bio)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
