use crate::{ApiError, ApiResult, config::JOURNAL};
use rusqlite::{Connection, OptionalExtension, params_from_iter};
use serde::{Deserialize, Serialize};
use serde_json::{Value, value::RawValue};

#[derive(Clone, Copy)]
pub enum View {
    Public,
    Author,
}

// 列表只读取写入时生成的摘要。带富文本的长文章不会增加首页、归档或搜索的响应体积。
fn summary_row(row: &rusqlite::Row<'_>, view: View) -> rusqlite::Result<Value> {
    let raw = row.get_ref(1)?.as_str()?;
    let mut data: Value = serde_json::from_str(raw).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(err))
    })?;
    data["id"] = row.get::<_, String>(0)?.into();
    data["publishedAt"] = row.get::<_, Option<i64>>(2)?.into();
    data["featured"] = row.get::<_, bool>(3)?.into();
    if matches!(view, View::Author) {
        data["updatedAt"] = row.get::<_, i64>(4)?.into();
        data["version"] = row.get::<_, i64>(5)?.into();
        data["published"] = row.get::<_, bool>(6)?.into();
        data["hasChanges"] = row.get::<_, bool>(7)?.into();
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

impl Browse {
    pub(crate) fn home() -> Self {
        Self {
            limit: Some(JOURNAL.limits.home_count),
            include_featured: Some(true),
            ..Self::default()
        }
    }
}

#[derive(Serialize)]
pub struct Page {
    pub(crate) posts: Vec<Value>,
    total: i64,
    page: i64,
    pages: i64,
    pub(crate) featured: Option<Value>,
}

pub fn browse(conn: &mut Connection, input: Browse) -> ApiResult<Page> {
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
    let tx = conn.transaction()?;
    let total: i64 = tx
        .prepare_cached(&format!("SELECT count(*) FROM posts WHERE {filter}"))?
        .query_row(params_from_iter(&values), |r| r.get(0))?;
    let pages = ((total + limit - 1) / limit).max(1);
    let page = input.page.unwrap_or(1).clamp(1, pages);
    let featured = if input.include_featured.unwrap_or(false) {
        tx.prepare_cached(
            "SELECT id,live_summary,published_at,featured FROM posts
             WHERE live_summary IS NOT NULL ORDER BY featured DESC,published_at DESC LIMIT 1",
        )?
        .query_row([], |r| summary_row(r, View::Public))
        .optional()?
    } else {
        None
    };
    values.push(limit.into());
    values.push(((page - 1) * limit).into());
    let mut stmt = tx.prepare_cached(&format!(
        "SELECT id,live_summary,published_at,featured FROM posts
         WHERE {filter} ORDER BY published_at DESC,id LIMIT ? OFFSET ?"
    ))?;
    let posts = stmt
        .query_map(params_from_iter(&values), |r| summary_row(r, View::Public))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Page {
        posts,
        total,
        page,
        pages,
        featured,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    id: String,
    published_at: Option<i64>,
    minutes: i64,
    featured: bool,
    pub(crate) article: Box<RawValue>,
    #[serde(flatten)]
    author: Option<AuthorMetadata>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AuthorMetadata {
    updated_at: i64,
    version: i64,
    published: bool,
    has_changes: bool,
}

pub fn detail(conn: &Connection, id: String, view: View) -> ApiResult<Detail> {
    let sql = match view {
        View::Public => {
            "SELECT live,published_at,minutes,featured FROM posts WHERE id=?1 AND live IS NOT NULL"
        }
        View::Author => {
            "SELECT draft,published_at,minutes,featured,updated_at,version,live IS NOT NULL,has_changes
             FROM posts WHERE id=?1"
        }
    };
    let mut stmt = conn.prepare_cached(sql)?;
    let mut rows = stmt.query([&id])?;
    let row = rows.next()?.ok_or_else(ApiError::missing)?;
    let author = match view {
        View::Public => None,
        View::Author => Some(AuthorMetadata {
            updated_at: row.get(4)?,
            version: row.get(5)?,
            published: row.get(6)?,
            has_changes: row.get(7)?,
        }),
    };
    Ok(Detail {
        id,
        published_at: row.get(1)?,
        minutes: row.get(2)?,
        featured: row.get(3)?,
        // 校验快照的 JSON 后直接嵌入响应，避免为每个富文本节点分配内存。
        article: RawValue::from_string(row.get(0)?).map_err(ApiError::internal)?,
        author,
    })
}

pub fn drafts(conn: &Connection) -> ApiResult<Vec<Value>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id,draft_summary,published_at,featured,updated_at,version,live_summary IS NOT NULL,has_changes
         FROM posts ORDER BY updated_at DESC,id",
    )?;
    let rows = stmt
        .query_map([], |r| summary_row(r, View::Author))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}
