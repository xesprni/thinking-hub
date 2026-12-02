use crate::{ApiError, ApiResult, AppState, config::JOURNAL, now_ms};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};

pub fn initialize(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE categories (
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
            tone TEXT NOT NULL DEFAULT 'forest', is_default INTEGER NOT NULL DEFAULT 0
         );
         CREATE UNIQUE INDEX category_name ON categories(name);",
    )?;
    for category in &JOURNAL.categories {
        tx.execute(
            "INSERT INTO categories(name,tone,is_default) VALUES(?1,?2,?3)",
            params![
                category.name,
                category.tone,
                category.name == JOURNAL.defaults.category
            ],
        )?;
    }
    // 升级时还原旧配置曾经使用过的分类，包括只存在于草稿或公开版本中的名称。
    tx.execute(
        "INSERT OR IGNORE INTO categories(name) SELECT name FROM (
            SELECT json_extract(draft_summary,'$.category') AS name FROM posts UNION
            SELECT json_extract(live_summary,'$.category') FROM posts
         ) WHERE name IS NOT NULL AND name!='' AND name!=?1 ORDER BY name",
        [&JOURNAL.defaults.uncategorized],
    )?;
    Ok(())
}

pub fn default_name(c: &Connection) -> rusqlite::Result<String> {
    Ok(
        c.query_row("SELECT name FROM categories WHERE is_default=1", [], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or_else(|| JOURNAL.defaults.uncategorized.clone()),
    )
}

pub fn check_assignment(c: &Connection, name: &str) -> ApiResult<()> {
    if name == JOURNAL.defaults.uncategorized
        || c.query_row(
            "SELECT EXISTS(SELECT 1 FROM categories WHERE name=?1)",
            [name],
            |r| r.get::<_, bool>(0),
        )?
    {
        Ok(())
    } else {
        Err(ApiError::bad("这个分类已不存在，请重新选择。"))
    }
}

fn list(c: &Connection, usage: bool) -> ApiResult<Vec<Value>> {
    let sql = if usage {
        "WITH uses(post_id,name) AS (
             SELECT id,json_extract(draft_summary,'$.category') FROM posts UNION
             SELECT id,json_extract(live_summary,'$.category') FROM posts WHERE live_summary IS NOT NULL
         ) SELECT c.id,c.name,c.tone,count(u.post_id) FROM categories c
         LEFT JOIN uses u ON u.name=c.name GROUP BY c.id ORDER BY c.id"
    } else {
        "SELECT id,name,tone FROM categories ORDER BY id"
    };
    let mut stmt = c.prepare(sql)?;
    let rows = stmt.query_map([], |r| {
        let mut item = json!({"id":r.get::<_,i64>(0)?, "name":r.get::<_,String>(1)?, "tone":r.get::<_,String>(2)?});
        if usage {
            item["postCount"] = json!(r.get::<_,i64>(3)?);
        }
        Ok(item)
    })?;
    let mut items = rows.collect::<Result<Vec<_>, _>>()?;
    if !usage {
        items.push(json!({"id":0, "name":JOURNAL.defaults.uncategorized, "tone":"slate"}));
    }
    Ok(items)
}

pub async fn public(State(s): State<AppState>) -> ApiResult<Json<Vec<Value>>> {
    Ok(Json(s.db.run(|c| list(c, false)).await?))
}
pub async fn admin(State(s): State<AppState>) -> ApiResult<Json<Vec<Value>>> {
    Ok(Json(s.db.run(|c| list(c, true)).await?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewCategory {
    name: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rename {
    expected_name: String,
    name: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Remove {
    expected_name: String,
    replacement: Option<String>,
}

fn available_name<'a>(tx: &Transaction<'_>, raw: &'a str, except_id: i64) -> ApiResult<&'a str> {
    let name = raw.trim();
    let limit = JOURNAL.limits.category_chars;
    if name.is_empty() || name.chars().any(char::is_control) || name.chars().count() > limit {
        return Err(ApiError::bad(&format!(
            "分类名称需要 1 至 {limit} 个字符。"
        )));
    }
    if name == JOURNAL.defaults.uncategorized || name == "全部" {
        return Err(ApiError::bad("这个名称用于系统分类，请换一个名称。"));
    }
    if tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM categories WHERE name=?1 COLLATE NOCASE AND id!=?2)",
        params![name, except_id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(ApiError::conflict("这个分类名称已存在。"));
    }
    Ok(name)
}

fn check_current(tx: &Transaction<'_>, id: i64, expected: &str) -> ApiResult<()> {
    let current: Option<String> = tx
        .query_row("SELECT name FROM categories WHERE id=?1", [id], |r| {
            r.get(0)
        })
        .optional()?;
    if current.as_deref() != Some(expected) {
        return Err(ApiError::conflict("分类已在别处更改，请刷新后重试。"));
    }
    Ok(())
}

// 草稿和公开版本可以属于不同分类，各自更新匹配的一侧，同时让打开的旧编辑器收到版本冲突。
fn move_articles(tx: &Transaction<'_>, from: &str, to: &str) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE posts SET
         draft=CASE WHEN json_extract(draft_summary,'$.category')=?1 THEN json_set(draft,'$.category',?2) ELSE draft END,
         draft_summary=CASE WHEN json_extract(draft_summary,'$.category')=?1 THEN json_set(draft_summary,'$.category',?2) ELSE draft_summary END,
         live=CASE WHEN json_extract(live_summary,'$.category')=?1 THEN json_set(live,'$.category',?2) ELSE live END,
         live_summary=CASE WHEN json_extract(live_summary,'$.category')=?1 THEN json_set(live_summary,'$.category',?2) ELSE live_summary END,
         version=version+1, updated_at=?3
         WHERE json_extract(draft_summary,'$.category')=?1 OR json_extract(live_summary,'$.category')=?1",
        params![from,to,now_ms()],
    )?;
    tx.execute(
        "UPDATE posts SET has_changes=0 WHERE has_changes=1 AND draft=live AND json_extract(live_summary,'$.category')=?1", [to],
    )?;
    Ok(())
}

pub async fn create(
    State(s): State<AppState>,
    Json(input): Json<NewCategory>,
) -> ApiResult<StatusCode> {
    s.db.run(move |c| {
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let name = available_name(&tx, &input.name, 0)?;
        tx.execute("INSERT INTO categories(name) VALUES(?1)", [name])?;
        tx.commit()?;
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn rename(
    State(s): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<Rename>,
) -> ApiResult<StatusCode> {
    s.db.run(move |c| {
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        check_current(&tx, id, &input.expected_name)?;
        let name = available_name(&tx, &input.name, id)?;
        if name != input.expected_name {
            tx.execute(
                "UPDATE categories SET name=?1 WHERE id=?2",
                params![name, id],
            )?;
            move_articles(&tx, &input.expected_name, name)?;
        }
        tx.commit()?;
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(
    State(s): State<AppState>,
    Path(id): Path<i64>,
    Json(input): Json<Remove>,
) -> ApiResult<StatusCode> {
    s.db.run(move |c| {
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let name = &input.expected_name;
        check_current(&tx, id, name)?;
        if let Some(replacement) = &input.replacement {
            if replacement == name {
                return Err(ApiError::bad("请选择另一个接收文章的分类。"));
            }
            check_assignment(&tx, replacement)?;
            move_articles(&tx, name, replacement)?;
        } else if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM posts WHERE json_extract(draft_summary,'$.category')=?1
             OR json_extract(live_summary,'$.category')=?1)",
            [name],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(ApiError::conflict("仍有文章使用这个分类，请选择迁移目标。"));
        }
        tx.execute("DELETE FROM categories WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(())
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
