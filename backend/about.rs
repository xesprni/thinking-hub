use crate::{
    ApiError, ApiResult, AppState,
    config::JOURNAL,
    content::{Node, validate_document},
    now_ms,
};
use axum::{Json, extract::State};
use rusqlite::{OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AboutDocument {
    title: String,
    excerpt: String,
    cover: String,
    body: Node,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Save {
    version: i64,
    publish: bool,
    article: AboutDocument,
}

fn default_document() -> anyhow::Result<AboutDocument> {
    let paragraphs: Vec<_> = JOURNAL
        .site
        .about
        .iter()
        .map(|text| json!({"type":"paragraph","content":[{"type":"text","text":text}]}))
        .collect();
    Ok(AboutDocument {
        title: format!("关于 {}", JOURNAL.site.title),
        excerpt: JOURNAL.site.description.clone(),
        cover: JOURNAL.defaults.cover.clone(),
        body: serde_json::from_value(json!({"type":"doc","content":paragraphs}))?,
    })
}

pub fn initialize(tx: &Transaction<'_>) -> anyhow::Result<()> {
    tx.execute_batch(
        "CREATE TABLE about_page (
        singleton INTEGER PRIMARY KEY CHECK(singleton=1),
        draft TEXT NOT NULL, live TEXT NOT NULL,
        version INTEGER NOT NULL DEFAULT 1, updated_at INTEGER NOT NULL
    )",
    )?;
    tx.execute(
        "INSERT INTO about_page(singleton,draft,live,updated_at) VALUES(1,?1,?1,?2)",
        params![serde_json::to_string(&default_document()?)?, now_ms()],
    )?;
    Ok(())
}

pub fn rebrand(tx: &Transaction<'_>) -> anyhow::Result<()> {
    const OLD_TITLE: &str = "关于山外手记";
    const OLD_DEFAULT_HASH: &str =
        "66c5fd6d2bd2d2efe5cbe09e1da27f7ca3ddda0097b356c061e2851d764fe62e";
    let default = default_document()?;
    let snapshots = tx.query_row(
        "SELECT draft,live FROM about_page WHERE singleton=1",
        [],
        |r| Ok([r.get::<_, String>(0)?, r.get::<_, String>(1)?]),
    )?;
    // 旧配置可能已由部署者定制，即使是初始版本也只替换完全匹配的出厂快照。
    let original = snapshots
        .iter()
        .find(|doc| format!("{:x}", Sha256::digest(doc.as_bytes())) == OLD_DEFAULT_HASH);
    tx.execute(
        "UPDATE about_page SET
         draft=CASE WHEN draft=?5 THEN ?1
                    WHEN json_extract(draft,'$.title')=?2 THEN json_set(draft,'$.title',?3) ELSE draft END,
         live=CASE WHEN live=?5 THEN ?1
                   WHEN json_extract(live,'$.title')=?2 THEN json_set(live,'$.title',?3) ELSE live END,
         version=version+1, updated_at=?4
         WHERE json_extract(draft,'$.title')=?2 OR json_extract(live,'$.title')=?2",
        params![serde_json::to_string(&default)?, OLD_TITLE, default.title, now_ms(), original],
    )?;
    Ok(())
}

pub async fn public(State(s): State<AppState>) -> ApiResult<Json<AboutDocument>> {
    let document =
        s.db.run(|c| {
            let live: String =
                c.query_row("SELECT live FROM about_page WHERE singleton=1", [], |r| {
                    r.get(0)
                })?;
            serde_json::from_str(&live).map_err(ApiError::internal)
        })
        .await?;
    Ok(Json(document))
}

pub async fn draft(State(s): State<AppState>) -> ApiResult<Json<Value>> {
    let draft = s.db.run(|c| {
        let (raw, version, updated, changes): (String, i64, i64, bool) = c.query_row(
            "SELECT draft, version, updated_at, draft != live FROM about_page WHERE singleton=1", [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        )?;
        let document: AboutDocument = serde_json::from_str(&raw).map_err(ApiError::internal)?;
        Ok(json!({"article": document, "version": version, "updatedAt": updated, "published": true, "hasChanges": changes}))
    }).await?;
    Ok(Json(draft))
}

pub async fn save(
    State(s): State<AppState>,
    Json(mut input): Json<Save>,
) -> ApiResult<Json<Value>> {
    let state =
        s.db.run(move |c| {
            let doc = &mut input.article;
            validate_document(
                &mut doc.title,
                &mut doc.excerpt,
                &doc.cover,
                &mut doc.body,
                input.publish,
            )?;
            let raw = serde_json::to_string(doc).map_err(ApiError::internal)?;
            // 在一条语句内判断版本、保存草稿并按需替换公开快照，过期编辑不会覆盖其他窗口。
            c.query_row(
                "UPDATE about_page SET draft=?1, live=CASE WHEN ?2 THEN ?1 ELSE live END,
             updated_at=?3, version=version+1 WHERE singleton=1 AND version=?4
             RETURNING version, updated_at, draft != live",
                params![raw, input.publish, now_ms(), input.version],
                |r| {
                    Ok(
                        json!({"version":r.get::<_,i64>(0)?, "updatedAt":r.get::<_,i64>(1)?,
                "published":true, "hasChanges":r.get::<_,bool>(2)?}),
                    )
                },
            )
            .optional()?
            .ok_or_else(|| ApiError::conflict("另一处已更新关于页面，请保留当前修改后重新打开。"))
        })
        .await?;
    Ok(Json(state))
}
