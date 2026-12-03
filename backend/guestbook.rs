use crate::{ApiError, ApiResult, AppState, config::JOURNAL, now_ms};
use axum::{
    Json,
    extract::{ConnectInfo, Path, Query, State},
    http::StatusCode,
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use uuid::Uuid;

pub const REQUEST_BYTES: usize = 16 * 1024;
const SUBMISSIONS_PER_MINUTE: u8 = 20;

#[derive(Deserialize)]
pub struct Browse {
    page: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    id: i64,
    nickname: String,
    body: String,
    created_at: i64,
}

impl Message {
    fn from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            nickname: row.get(1)?,
            body: row.get(2)?,
            created_at: row.get(3)?,
        })
    }
}

#[derive(Serialize)]
pub struct Page {
    messages: Vec<Message>,
    total: i64,
    page: i64,
    pages: i64,
}

pub async fn list(State(s): State<AppState>, Query(query): Query<Browse>) -> ApiResult<Json<Page>> {
    let result =
        s.db.run(move |c| {
            let tx = c.transaction()?;
            let total: i64 =
                tx.query_row("SELECT count(*) FROM guestbook_messages", [], |r| r.get(0))?;
            let limit = JOURNAL.limits.page_size;
            let pages = ((total + limit - 1) / limit).max(1);
            let page = query.page.unwrap_or(1).clamp(1, pages);
            let mut stmt = tx.prepare_cached(
                "SELECT id, nickname, body, created_at FROM guestbook_messages
             ORDER BY id DESC LIMIT ?1 OFFSET ?2",
            )?;
            let messages = stmt
                .query_map([limit, (page - 1) * limit], Message::from_row)?
                .collect::<rusqlite::Result<_>>()?;
            Ok(Page {
                messages,
                total,
                page,
                pages,
            })
        })
        .await?;
    Ok(Json(result))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    #[serde(default)]
    nickname: String,
    body: String,
    request_id: Option<String>,
}

pub async fn create(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(input): Json<Submission>,
) -> ApiResult<(StatusCode, Json<Message>)> {
    let nickname = input.nickname.trim();
    if nickname.chars().count() > JOURNAL.limits.guest_name_chars
        || nickname.contains(char::is_control)
    {
        return Err(ApiError::bad(&format!(
            "昵称须为单行，最多 {} 个字。",
            JOURNAL.limits.guest_name_chars
        )));
    }
    let nickname = if nickname.is_empty() {
        "匿名访客"
    } else {
        nickname
    }
    .to_owned();
    let body = input.body.trim().replace("\r\n", "\n");
    if body.is_empty() || body.chars().count() > JOURNAL.limits.guest_message_chars {
        return Err(ApiError::bad(&format!(
            "请填写 1 至 {} 个字的留言。",
            JOURNAL.limits.guest_message_chars
        )));
    }
    if body
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        return Err(ApiError::bad("留言包含无法显示的字符。"));
    }
    let request_id = match input.request_id {
        Some(id) => Uuid::parse_str(&id).map_err(|_| ApiError::bad("留言提交编号无效。"))?,
        None => Uuid::new_v4(),
    }
    .to_string();
    s.guestbook_attempts
        .lock()
        .unwrap()
        .charge(peer.ip().to_canonical(), SUBMISSIONS_PER_MINUTE)?;
    s.db.run(move |c| {
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // 网络中断后，重试同一次提交会返回已保存的留言。
        let previous = tx
            .query_row(
                "SELECT id, nickname, body, created_at FROM guestbook_messages WHERE request_id=?1",
                [&request_id],
                Message::from_row,
            )
            .optional()?;
        if let Some(previous) = previous {
            if previous.nickname == nickname && previous.body == body {
                return Ok((StatusCode::OK, Json(previous)));
            }
            return Err(ApiError::conflict("这次提交已经用于另一条留言。"));
        }
        let created_at = now_ms();
        tx.execute(
            "INSERT INTO guestbook_messages (request_id, nickname, body, created_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![request_id, nickname, body, created_at],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        let message = Message {
            id,
            nickname,
            body,
            created_at,
        };
        Ok((StatusCode::CREATED, Json(message)))
    })
    .await
}

pub async fn remove(State(s): State<AppState>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    s.db.run(move |c| {
        c.execute("DELETE FROM guestbook_messages WHERE id=?1", [id])?;
        Ok(StatusCode::NO_CONTENT)
    })
    .await
}
