use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, patch},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{ApiError, AppState, auth::AdminSession};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/accounts", get(accounts))
        .route("/admin/accounts/{id}", get(account))
        .route("/admin/accounts/{id}/role", patch(update_role))
        .route("/admin/accounts/{id}/player", patch(update_binding))
        .route("/admin/players", get(players))
        .route("/admin/players/{id}", patch(update_player))
        .route("/maps", get(maps))
        .route("/admin/maps", patch(update_map))
}

#[derive(Serialize, sqlx::FromRow)]
struct Account {
    account_id: Uuid,
    username: String,
    nickname: String,
    is_admin: bool,
    is_bootstrap: bool,
    player_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct AccountSearch {
    q: Option<String>,
    page: Option<u32>,
}

#[derive(Serialize)]
struct AccountPage {
    accounts: Vec<Account>,
    has_more: bool,
}

async fn accounts(
    State(state): State<AppState>,
    _: AdminSession,
    Query(search): Query<AccountSearch>,
) -> Result<Json<AccountPage>, ApiError> {
    const PAGE_SIZE: usize = 30;
    let query: String = search
        .q
        .as_deref()
        .unwrap_or_default()
        .trim()
        .chars()
        .take(80)
        .collect();
    let mut accounts = sqlx::query_as::<_, Account>(
        "SELECT account_id, username, nickname, is_admin, is_bootstrap, player_id FROM accounts
         WHERE strpos(lower(username), lower($1)) > 0 OR strpos(lower(nickname), lower($1)) > 0
         ORDER BY username_key, account_id LIMIT $2 OFFSET $3",
    )
    .bind(query)
    .bind(PAGE_SIZE as i64 + 1)
    .bind(i64::from(search.page.unwrap_or(1).saturating_sub(1)) * PAGE_SIZE as i64)
    .fetch_all(&state.db)
    .await?;
    let has_more = accounts.len() > PAGE_SIZE;
    accounts.truncate(PAGE_SIZE);
    Ok(Json(AccountPage { accounts, has_more }))
}

async fn account(
    State(state): State<AppState>,
    _: AdminSession,
    Path(id): Path<Uuid>,
) -> Result<Json<Account>, ApiError> {
    sqlx::query_as(
        "SELECT account_id, username, nickname, is_admin, is_bootstrap, player_id FROM accounts WHERE account_id = $1",
    )
    .bind(id).fetch_optional(&state.db).await?.map(Json).ok_or_else(account_not_found)
}

fn account_not_found() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "找不到该用户".into())
}

#[derive(Deserialize)]
struct Role {
    is_admin: bool,
}

async fn update_role(
    State(state): State<AppState>,
    _: AdminSession,
    Path(id): Path<Uuid>,
    Json(role): Json<Role>,
) -> Result<StatusCode, ApiError> {
    let updated = sqlx::query("UPDATE accounts SET is_admin = $2 WHERE account_id = $1")
        .bind(id)
        .bind(role.is_admin)
        .execute(&state.db)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|e| e.is_check_violation())
            {
                ApiError(StatusCode::CONFLICT, "初始管理员必须保留管理权限".into())
            } else {
                error.into()
            }
        })?;
    if updated.rows_affected() == 0 {
        return Err(account_not_found());
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Binding {
    #[serde(deserialize_with = "Deserialize::deserialize")]
    player_id: Option<Uuid>,
}

async fn update_binding(
    State(state): State<AppState>,
    _: AdminSession,
    Path(id): Path<Uuid>,
    Json(binding): Json<Binding>,
) -> Result<StatusCode, ApiError> {
    let updated = sqlx::query(
        "UPDATE accounts SET player_id = $2 WHERE account_id = $1
         AND ($2 IS NULL OR player_id IS NULL OR player_id = $2)",
    )
    .bind(id)
    .bind(binding.player_id)
    .execute(&state.db)
    .await
    .map_err(|error| match error.as_database_error() {
        Some(error) if error.is_unique_violation() => ApiError(
            StatusCode::CONFLICT,
            "该选手已绑定到其他账号，请先解绑".into(),
        ),
        Some(error) if error.is_foreign_key_violation() => {
            ApiError(StatusCode::NOT_FOUND, "找不到该选手".into())
        }
        _ => error.into(),
    })?;
    if updated.rows_affected() == 0 {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM accounts WHERE account_id = $1)")
                .bind(id)
                .fetch_one(&state.db)
                .await?;
        return Err(if exists {
            ApiError(StatusCode::CONFLICT, "该账号已绑定选手，请先解绑".into())
        } else {
            account_not_found()
        });
    }
    Ok(StatusCode::NO_CONTENT)
}

async fn players(
    State(state): State<AppState>,
    _: AdminSession,
) -> Result<Json<Vec<Value>>, ApiError> {
    let players = sqlx::query_scalar(
        r#"SELECT jsonb_build_object('player_id', p.player_id, 'display_name', p.display_name,
                                    'agent_id', latest.agent_id, 'avatar_version', p.avatar_version)
           FROM players p
           LEFT JOIN LATERAL (
               SELECT mp.agent_id FROM match_players mp JOIN matches m USING (match_id)
               WHERE mp.player_id = p.player_id
               ORDER BY COALESCE(m.played_at, m.imported_at) DESC, m.match_id LIMIT 1
           ) latest ON true
           ORDER BY p.display_name NULLS LAST, p.player_id"#,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(players))
}

async fn maps(State(state): State<AppState>) -> Result<Json<Vec<Value>>, ApiError> {
    let maps = sqlx::query_scalar(
        r#"SELECT jsonb_build_object('map_id', ids.map_id, 'display_name', n.display_name,
                                    'image_version', i.version)
           FROM (SELECT map_id FROM matches UNION SELECT map_id FROM map_names
                 UNION SELECT map_id FROM map_images) ids
           LEFT JOIN map_names n USING (map_id)
           LEFT JOIN map_images i USING (map_id) ORDER BY ids.map_id"#,
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(maps))
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

fn display_name(value: &str) -> Result<Option<&str>, ApiError> {
    let name = value.trim();
    if name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "名称须为 80 字以内的单行文字".into(),
        ));
    }
    Ok((!name.is_empty()).then_some(name))
}

async fn update_player(
    State(state): State<AppState>,
    _: AdminSession,
    Path(id): Path<Uuid>,
    Json(input): Json<Name>,
) -> Result<StatusCode, ApiError> {
    let result = sqlx::query("UPDATE players SET display_name = $2 WHERE player_id = $1")
        .bind(id)
        .bind(display_name(&input.name)?)
        .execute(&state.db)
        .await?;
    if result.rows_affected() == 0 {
        return Err(ApiError(StatusCode::NOT_FOUND, "找不到该选手".into()));
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct MapName {
    id: String,
    name: String,
}

async fn update_map(
    State(state): State<AppState>,
    _: AdminSession,
    Json(input): Json<MapName>,
) -> Result<StatusCode, ApiError> {
    if input.id.trim().is_empty() || input.id.chars().any(char::is_control) {
        return Err(ApiError(StatusCode::BAD_REQUEST, "地图编号无效".into()));
    }
    if let Some(name) = display_name(&input.name)? {
        sqlx::query(
            r#"INSERT INTO map_names (map_id, display_name) VALUES ($1, $2)
               ON CONFLICT (map_id) DO UPDATE SET display_name = EXCLUDED.display_name"#,
        )
        .bind(input.id)
        .bind(name)
        .execute(&state.db)
        .await?;
    } else {
        sqlx::query("DELETE FROM map_names WHERE map_id = $1")
            .bind(input.id)
            .execute(&state.db)
            .await?;
    }
    Ok(StatusCode::NO_CONTENT)
}
