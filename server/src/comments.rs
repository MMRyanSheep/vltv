use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, State},
    http::StatusCode,
    routing::{delete, get},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    ApiError, AppState,
    auth::{UserSession, text_body},
};

const PAGE_SIZE: usize = 20;

pub(super) fn routes() -> Router<AppState> {
    Router::new()
        .route("/comments/{kind}/{id}", get(list).post(create))
        .route("/comments/{id}", delete(remove))
        .layer(DefaultBodyLimit::max(16 * 1024))
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Series,
    Match,
    Player,
    Team,
}

impl Kind {
    fn target(self) -> (&'static str, &'static str) {
        match self {
            Self::Series => ("event_series", "series_id"),
            Self::Match => ("matches", "match_id"),
            Self::Player => ("players", "player_id"),
            Self::Team => ("event_teams", "team_id"),
        }
    }
}

#[derive(Serialize, sqlx::FromRow)]
struct Comment {
    comment_id: Uuid,
    author_id: Uuid,
    nickname: String,
    body: String,
    #[serde(serialize_with = "serialize_time")]
    created_at: DateTime<Utc>,
}

fn serialize_time<S: serde::Serializer>(
    time: &DateTime<Utc>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&time.to_rfc3339())
}

#[derive(Serialize)]
struct CommentPage {
    comments: Vec<Comment>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct PageQuery {
    before: Option<String>,
}

fn parse_cursor(cursor: &str) -> Option<(DateTime<Utc>, Uuid)> {
    let (time, id) = cursor.split_once('~')?;
    Some((time.parse().ok()?, id.parse().ok()?))
}

fn target_not_found() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "找不到评论对象".into())
}

async fn list(
    State(state): State<AppState>,
    Path((kind, id)): Path<(Kind, Uuid)>,
    Query(query): Query<PageQuery>,
) -> Result<Json<CommentPage>, ApiError> {
    let cursor = query
        .before
        .as_deref()
        .map(|before| {
            parse_cursor(before)
                .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "评论分页参数无效".into()))
        })
        .transpose()?;
    let (table, column) = kind.target();
    let exists: bool = sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM {table} WHERE {column} = $1)"
    ))
    .bind(id)
    .fetch_one(&state.db)
    .await?;
    if !exists {
        return Err(target_not_found());
    }
    let mut comments = sqlx::query_as::<_, Comment>(&format!(
        "SELECT c.comment_id, c.author_id, a.nickname, c.body, c.created_at
         FROM comments c JOIN accounts a ON a.account_id = c.author_id
         WHERE c.{column} = $1 AND ($2::timestamptz IS NULL OR (c.created_at, c.comment_id) < ($2, $3))
         ORDER BY c.created_at DESC, c.comment_id DESC LIMIT $4",
    ))
    .bind(id).bind(cursor.map(|(time, _)| time)).bind(cursor.map(|(_, id)| id)).bind(PAGE_SIZE as i64 + 1)
    .fetch_all(&state.db).await?;
    let next = (comments.len() > PAGE_SIZE).then(|| {
        let last = &comments[PAGE_SIZE - 1];
        format!("{}~{}", last.created_at.to_rfc3339(), last.comment_id)
    });
    comments.truncate(PAGE_SIZE);
    Ok(Json(CommentPage { comments, next }))
}

#[derive(Deserialize)]
struct NewComment {
    body: String,
}

async fn create(
    State(state): State<AppState>,
    session: UserSession,
    Path((kind, id)): Path<(Kind, Uuid)>,
    Json(input): Json<NewComment>,
) -> Result<StatusCode, ApiError> {
    let body = text_body(&input.body, 1, 1000, true)
        .ok_or_else(|| ApiError(StatusCode::BAD_REQUEST, "评论须为 1–1000 个字符".into()))?;
    let (_, column) = kind.target();
    sqlx::query(&format!(
        "INSERT INTO comments (author_id, {column}, body) VALUES ($1, $2, $3)"
    ))
    .bind(session.viewer.account_id)
    .bind(id)
    .bind(body)
    .execute(&state.db)
    .await
    .map_err(|error| {
        if error
            .as_database_error()
            .is_some_and(|e| e.is_foreign_key_violation())
        {
            target_not_found()
        } else {
            error.into()
        }
    })?;
    Ok(StatusCode::CREATED)
}

async fn remove(
    State(state): State<AppState>,
    session: UserSession,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let (denied, removed): (bool, bool) = sqlx::query_as(
        "WITH removed AS (DELETE FROM comments WHERE comment_id = $1 AND (author_id = $2 OR $3) RETURNING 1)
         SELECT EXISTS (SELECT 1 FROM comments WHERE comment_id = $1 AND author_id <> $2 AND NOT $3),
                EXISTS (SELECT 1 FROM removed)",
    )
    .bind(id).bind(session.viewer.account_id).bind(session.viewer.is_admin).fetch_one(&state.db).await?;
    if removed {
        Ok(StatusCode::NO_CONTENT)
    } else if denied {
        Err(ApiError(StatusCode::FORBIDDEN, "没有权限删除该评论".into()))
    } else {
        Err(ApiError(StatusCode::NOT_FOUND, "找不到该评论".into()))
    }
}
