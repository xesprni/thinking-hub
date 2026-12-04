mod about;
mod auth;
mod categories;
mod config;
mod content;
mod guestbook;
mod http;
mod media;
mod posts;
mod public_pages;
mod rate_limit;
mod storage;

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use config::{Config, JOURNAL, paths, photos};
use serde_json::json;
use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::Semaphore;

#[derive(Clone)]
struct AppState {
    auth: Arc<auth::Auth>,
    db: storage::Db,
    origin: Arc<String>,
    secure: bool,
    media: PathBuf,
    image_slots: Arc<Semaphore>,
    guestbook_attempts: Arc<Mutex<rate_limit::Attempts>>,
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    message: String,
}
type ApiResult<T> = Result<T, ApiError>;
impl ApiError {
    fn new(status: StatusCode, message: &str) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }
    fn busy() -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, "服务繁忙，请稍后再试。")
    }
    fn bad(message: &str) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, message)
    }
    fn conflict(message: &str) -> Self {
        Self::new(StatusCode::CONFLICT, message)
    }
    fn missing() -> Self {
        Self::new(StatusCode::NOT_FOUND, "没有找到这篇文章。")
    }
    fn unauthorized() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "请使用通行密钥登录写作台。")
    }
    fn internal(err: impl std::fmt::Display) -> Self {
        eprintln!("服务错误：{err}");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "暂时无法完成操作，请稍后重试。",
        )
    }
}
impl From<rusqlite::Error> for ApiError {
    fn from(err: rusqlite::Error) -> Self {
        Self::internal(err)
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({"error":self.message}))).into_response()
    }
}
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cfg = Config::load()?;
    let listener = tokio::net::TcpListener::bind(cfg.bind).await?;
    let media = cfg.prepare_storage()?;
    let db = storage::Db::init(cfg.data.join(paths::DATABASE))?;
    let setup_access = if auth::is_initialized(&db)
        .await
        .map_err(|err| anyhow::anyhow!(err.message))?
    {
        None
    } else {
        Some(auth::SetupAccess::prepare(
            &cfg.data,
            &cfg.origin,
            auth::SetupNetwork::from_env()?,
        )?)
    };
    let state = AppState {
        db,
        auth: Arc::new(auth::Auth::new(&cfg.origin, setup_access)?),
        media,
        origin: Arc::new(cfg.origin.clone()),
        secure: cfg.secure,
        image_slots: Arc::new(Semaphore::new(photos::PARALLEL_JOBS)),
        guestbook_attempts: Default::default(),
    };
    println!("{}  {}", JOURNAL.site.title, cfg.origin);
    axum::serve(
        listener,
        http::app(state, Path::new(paths::DIST))
            .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
