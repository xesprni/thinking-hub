use crate::{ApiError, ApiResult, config::JOURNAL};
use rusqlite::{Connection, OptionalExtension, params_from_iter};
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Clone, Copy)]
pub enum View {
    Public,
    Author,
}
// 列表只读取写入时生成的摘要。带富文本的长文章不会增加首页、归档或搜索的响应体积。
fn summary_row(row: &rusqlite::Row<'_>, view: View) -> rusqlite::Result<Value> {
    let raw: String = row.get(1)?;
    let mut data: Value = serde_json::from_str(&raw).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(err))
    })?;
    data["id"] = json!(row.get::<_, String>(0)?);
    data["publishedAt"] = json!(row.get::<_, Option<i64>>(2)?);
    data["featured"] = json!(row.get::<_, bool>(3)?);
    if matches!(view, View::Author) {
        data["updatedAt"] = json!(row.get::<_, i64>(4)?);
        data["version"] = json!(row.get::<_, i64>(5)?);
        data["published"] = json!(row.get::<_, bool>(6)?);
        data["hasChanges"] = json!(row.get::<_, bool>(7)?);
    }
    Ok(data)
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Browse {
    page: Option<i64>,
    limit: Option<i64>,
    q: Option<String>,
    category: Option<String>,
    include_featured: Option<bool>,
}

pub fn browse(conn: &mut Connection, input: Browse) -> ApiResult<Value> {
    let tx = conn.transaction()?;
    let limit = input
        .limit
        .unwrap_or(JOURNAL.limits.page_size)
        .clamp(1, JOURNAL.limits.max_page_size);
    let mut conditions = vec!["live_summary IS NOT NULL"];
    let mut values: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(category) = input.category.filter(|s| !s.is_empty()) {
        conditions.push("json_extract(live_summary,'$.category')=?");
        values.push(category.into());
    }
    if let Some(q) = input.q.filter(|s| !s.trim().is_empty()) {
        if q.chars().count() > JOURNAL.limits.search_chars {
            return Err(ApiError::bad("搜索词过长。"));
        }
        conditions.push("instr(lower(json_extract(live_summary,'$.title') || ' ' || json_extract(live_summary,'$.excerpt') || ' ' || json_extract(live_summary,'$.category')), lower(?))>0");
        values.push(q.trim().to_owned().into());
    }
    let filter = conditions.join(" AND ");
    let total: i64 = tx.query_row(
        &format!("SELECT count(*) FROM posts WHERE {filter}"),
        params_from_iter(&values),
        |r| r.get(0),
    )?;
    let pages = ((total + limit - 1) / limit).max(1);
    let page = input.page.unwrap_or(1).clamp(1, pages);
    let featured = if input.include_featured.unwrap_or(false) {
        tx.query_row("SELECT id,live_summary,published_at,featured FROM posts WHERE live_summary IS NOT NULL ORDER BY featured DESC,published_at DESC LIMIT 1",
            [], |r| summary_row(r,View::Public)).optional()?
    } else {
        None
    };
    values.push(limit.into());
    values.push(((page - 1) * limit).into());
    let mut stmt = tx.prepare(&format!("SELECT id,live_summary,published_at,featured FROM posts WHERE {filter} ORDER BY published_at DESC,id LIMIT ? OFFSET ?"))?;
    let posts = stmt
        .query_map(params_from_iter(&values), |r| summary_row(r, View::Public))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({ "posts":posts, "total":total, "page":page, "pages":pages, "featured":featured }))
}

pub fn detail(conn: &Connection, id: &str, view: View) -> ApiResult<Value> {
    let sql = if matches!(view, View::Author) {
        "SELECT draft,published_at,minutes,updated_at,version,live IS NOT NULL,has_changes,featured FROM posts WHERE id=?1"
    } else {
        "SELECT live,published_at,minutes,0,0,1,0,featured FROM posts WHERE id=?1 AND live IS NOT NULL"
    };
    let (raw, mut data) = conn.query_row(sql, [id], |r| {
        let mut data = json!({"id":id, "publishedAt": r.get::<_,Option<i64>>(1)?, "minutes":r.get::<_,i64>(2)?, "featured": r.get::<_,bool>(7)?});
        if matches!(view, View::Author) {
            data["updatedAt"] = json!(r.get::<_,i64>(3)?);
            data["version"] = json!(r.get::<_,i64>(4)?);
            data["published"] = json!(r.get::<_,bool>(5)?);
            data["hasChanges"] = json!(r.get::<_,bool>(6)?);
        }
        Ok((r.get::<_,String>(0)?, data))
    }).optional()?.ok_or_else(ApiError::missing)?;
    data["article"] = serde_json::from_str(&raw).map_err(ApiError::internal)?;
    Ok(data)
}

pub fn drafts(conn: &Connection) -> ApiResult<Value> {
    let mut stmt = conn.prepare("SELECT id,draft_summary,published_at,featured,updated_at,version,live_summary IS NOT NULL,has_changes FROM posts ORDER BY updated_at DESC,id")?;
    let rows = stmt
        .query_map([], |r| summary_row(r, View::Author))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!(rows))
}
