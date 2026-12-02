use super::queries::{Detail, View, detail};
use crate::{ApiError, ApiResult, categories, content::Article, now_ms};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct Save {
    version: i64,
    publish: bool,
    article: Article,
}
pub enum Action {
    Unpublish,
    Feature,
    Delete,
}
pub fn create(c: &mut Connection) -> ApiResult<Detail> {
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let id = Uuid::new_v4().to_string();
    let blank = Article::blank(categories::default_name(&tx)?);
    let raw = serde_json::to_string(&blank).map_err(ApiError::internal)?;
    tx.execute(
        "INSERT INTO posts(id,draft,updated_at,draft_summary) VALUES(?1,?2,?3,?4)",
        params![id, raw, now_ms(), blank.summary(1).to_string()],
    )?;
    let draft = detail(&tx, id, View::Author)?;
    tx.commit()?;
    Ok(draft)
}
fn check_version(conn: &Connection, id: &str, version: i64) -> ApiResult<()> {
    let current: i64 = conn
        .query_row("SELECT version FROM posts WHERE id=?1", [id], |r| r.get(0))
        .optional()?
        .ok_or_else(ApiError::missing)?;
    if current != version {
        return Err(ApiError::conflict(
            "另一处已更新这篇文章，请复制当前修改后重新打开。",
        ));
    }
    Ok(())
}

pub fn save(c: &mut Connection, id: String, mut input: Save) -> ApiResult<Value> {
    let minutes = input.article.validate(input.publish)?;
    let summary = input.article.summary(minutes).to_string();
    let raw = serde_json::to_string(&input.article).map_err(ApiError::internal)?;
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    // 乐观锁与草稿、公开快照的替换在同一事务内，两个浏览器不会静默覆盖彼此。
    check_version(&tx, &id, input.version)?;
    categories::check_assignment(&tx, &input.article.category)?;
    if input.publish {
        tx.execute("UPDATE posts SET draft=?2,live=?2,version=version+1,updated_at=?3,published_at=COALESCE(published_at,?3),minutes=?4,draft_summary=?5,live_summary=?5,has_changes=0 WHERE id=?1", params![id,raw,now_ms(),minutes,summary])?;
    } else {
        tx.execute("UPDATE posts SET draft=?2,version=version+1,updated_at=?3,draft_summary=?4,has_changes=(live IS NOT NULL AND live!=?2) WHERE id=?1", params![id,raw,now_ms(),summary])?;
    }
    // 自动保存只返回新版本号和状态，避免回传整篇正文。
    let result = tx.query_row("SELECT version, updated_at, live_summary IS NOT NULL, has_changes FROM posts WHERE id=?1", [&id],
            |r| Ok(json!({"version":r.get::<_,i64>(0)?, "updatedAt":r.get::<_,i64>(1)?, "published":r.get::<_,bool>(2)?, "hasChanges":r.get::<_,bool>(3)?})))?;
    tx.commit()?;
    Ok(result)
}

pub fn apply(c: &mut Connection, id: String, version: i64, action: Action) -> ApiResult<()> {
    let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
    check_version(&tx, &id, version)?;
    match action {
        Action::Unpublish => {
            tx.execute("UPDATE posts SET live=NULL,live_summary=NULL,has_changes=0,published_at=NULL,featured=0,version=version+1,updated_at=?2 WHERE id=?1",params![id,now_ms()])?;
        }
        Action::Feature => {
            tx.execute("UPDATE posts SET featured=0 WHERE featured=1", [])?;
            if tx.execute(
                "UPDATE posts SET featured=1 WHERE id=?1 AND live_summary IS NOT NULL",
                [id],
            )? == 0
            {
                return Err(ApiError::bad("请先发布这篇文章。"));
            }
        }
        Action::Delete => {
            tx.execute("DELETE FROM posts WHERE id=?1", [id])?;
        }
    }
    tx.commit()?;
    Ok(())
}
