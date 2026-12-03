use crate::{
    ApiError, ApiResult,
    config::{DATABASE_CONNECTIONS, DATABASE_TIMEOUT},
};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tokio::sync::Semaphore;
#[derive(Clone)]
pub struct Db(Arc<Connections>);
struct Connections {
    path: PathBuf,
    idle: Mutex<Vec<Connection>>,
    capacity: Arc<Semaphore>,
}

// 原始六篇示例的短名和已序列化正文的 SHA-256。导入或改写了同名文章的站点保留自己的内容。
const OLD_DEMOS: &[(&str, &str)] = &[
    (
        "into-the-mountains",
        "077cd0a5f90e3be765fe32fa63a9a59f4a130622378104d8193fc64d3bf842ef",
    ),
    (
        "afternoon-on-the-trail",
        "7a7baf40d5087c4bb8cf70694b0e688198499ce1693bca60077617c248cbbe56",
    ),
    (
        "a-smaller-workspace",
        "c4769b60431983645770e1730f0322059c1b5be63b768538a04c3d9048d0a1ea",
    ),
    (
        "morning-coffee",
        "fe15b65df5b890c25c189be65af8e5f27362ae72207d65e2b56f5d8113e7c422",
    ),
    (
        "along-the-coast",
        "55820cafbcf6f2bde7f391fd03f59054f3615ee5fe6931a21c7ee59a591b1495",
    ),
    (
        "working-notebook",
        "0881aea874466fb23411629fddd93fe86ca11b07be904ec632e82985021ff8e2",
    ),
];

fn remove_old_demos(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    for &(id, fingerprint) in OLD_DEMOS {
        let snapshot: Option<String> = tx
            .query_row(
                "SELECT draft FROM posts WHERE id=?1 AND version=1 AND draft=live",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(raw) = snapshot
            && format!("{:x}", Sha256::digest(raw.as_bytes())) == fingerprint
        {
            tx.execute("DELETE FROM posts WHERE id=?1", [id])?;
        }
    }
    Ok(())
}

impl Db {
    pub fn init(path: PathBuf) -> anyhow::Result<Self> {
        let db = Self(Arc::new(Connections {
            path,
            idle: Mutex::new(Vec::new()),
            capacity: Arc::new(Semaphore::new(DATABASE_CONNECTIONS)),
        }));
        let mut conn = db.open()?;
        conn.execute_batch("PRAGMA journal_mode=WAL;")?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i32 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        anyhow::ensure!(
            (0..=5).contains(&version),
            "Unsupported database version {version}"
        );
        if version == 0 {
            tx.execute_batch("CREATE TABLE posts (
                id TEXT PRIMARY KEY, draft_summary TEXT NOT NULL, live_summary TEXT, has_changes INTEGER NOT NULL DEFAULT 0,
                version INTEGER NOT NULL DEFAULT 1, updated_at INTEGER NOT NULL,
                published_at INTEGER, minutes INTEGER NOT NULL DEFAULT 1,
                featured INTEGER NOT NULL DEFAULT 0 CHECK (featured=0 OR live_summary IS NOT NULL), draft TEXT NOT NULL, live TEXT
            );
            CREATE UNIQUE INDEX one_feature ON posts(featured) WHERE featured=1;
            CREATE INDEX published_order ON posts(published_at DESC, id) WHERE live_summary IS NOT NULL;
            CREATE INDEX category_order ON posts(json_extract(live_summary,'$.category'),published_at DESC) WHERE live_summary IS NOT NULL;
            CREATE INDEX feature_order ON posts(featured DESC,published_at DESC) WHERE live_summary IS NOT NULL;
            PRAGMA user_version=1;")?;
        }
        if version < 2 {
            // 单作者绑定只有一行。旧部署在同一事务内新增凭据表，原有文章与草稿无需重写。
            tx.execute_batch(
                "CREATE TABLE author_passkey (
                owner INTEGER PRIMARY KEY CHECK(owner=1),
                user_handle TEXT NOT NULL,
                rp_id TEXT NOT NULL,
                passkey TEXT NOT NULL,
                last_counter INTEGER NOT NULL DEFAULT 0
            );
            PRAGMA user_version=2;",
            )?;
        }
        if version < 3 {
            crate::about::initialize(&tx)?;
        } else if version == 3 {
            crate::about::rebrand(&tx)?;
        }
        if version < 4 {
            if version > 0 {
                remove_old_demos(&tx)?;
            }
            crate::categories::initialize(&tx)?;
            tx.pragma_update(None, "user_version", 4)?;
        }
        if version < 5 {
            tx.execute_batch(
                "CREATE TABLE guestbook_messages (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    request_id TEXT NOT NULL UNIQUE,
                    nickname TEXT NOT NULL,
                    body TEXT NOT NULL,
                    created_at INTEGER NOT NULL
                );",
            )?;
            tx.pragma_update(None, "user_version", 5)?;
        }
        tx.commit()?;
        db.0.idle.lock().unwrap().push(conn);
        Ok(db)
    }

    fn open(&self) -> rusqlite::Result<Connection> {
        let connection = Connection::open(&self.0.path)?;
        connection.busy_timeout(DATABASE_TIMEOUT)?;
        Ok(connection)
    }

    // 限制同时打开的连接，复用空闲连接。阻塞查询离开异步线程，锁仅用于取还连接。
    pub async fn run<T, F>(&self, operation: F) -> ApiResult<T>
    where
        F: FnOnce(&mut Connection) -> ApiResult<T> + Send + 'static,
        T: Send + 'static,
    {
        let db = self.clone();
        let permit = self
            .0
            .capacity
            .clone()
            .try_acquire_owned()
            .map_err(|_| ApiError::busy())?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let idle = db.0.idle.lock().unwrap().pop();
            let mut connection = match idle {
                Some(conn) => conn,
                None => db.open()?,
            };
            let result = operation(&mut connection);
            if connection.is_autocommit() {
                db.0.idle.lock().unwrap().push(connection);
            }
            result
        })
        .await
        .map_err(ApiError::internal)?
    }
}
