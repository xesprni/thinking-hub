mod commands;
pub(crate) mod queries;

use crate::{ApiResult, AppState};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use commands::{Action, Save};
use queries::{Browse, Detail, Page, View};
use serde::Deserialize;
use serde_json::Value;

// 路由处理器只适配 HTTP，查询和状态变更分别交给仓储模块。
pub async fn public_list(
    State(s): State<AppState>,
    Query(input): Query<Browse>,
) -> ApiResult<Json<Page>> {
    Ok(Json(s.db.run(move |c| queries::browse(c, input)).await?))
}
pub async fn admin_list(State(s): State<AppState>) -> ApiResult<Json<Vec<Value>>> {
    Ok(Json(s.db.run(|c| queries::drafts(c)).await?))
}
pub async fn public_post(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Detail>> {
    Ok(Json(
        s.db.run(move |c| queries::detail(c, id, View::Public))
            .await?,
    ))
}
pub async fn admin_post(
    State(s): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Detail>> {
    Ok(Json(
        s.db.run(move |c| queries::detail(c, id, View::Author))
            .await?,
    ))
}
pub async fn create_post(State(s): State<AppState>) -> ApiResult<(StatusCode, Json<Detail>)> {
    Ok((StatusCode::CREATED, Json(s.db.run(commands::create).await?)))
}
pub async fn save_post(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<Save>,
) -> ApiResult<Json<Value>> {
    Ok(Json(s.db.run(move |c| commands::save(c, id, input)).await?))
}

#[derive(Deserialize)]
pub struct Version {
    version: i64,
}
async fn change(s: AppState, id: String, input: Version, action: Action) -> ApiResult<StatusCode> {
    s.db.run(move |c| commands::apply(c, id, input.version, action))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
pub async fn unpublish_post(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<Version>,
) -> ApiResult<StatusCode> {
    change(s, id, input, Action::Unpublish).await
}
pub async fn feature_post(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<Version>,
) -> ApiResult<StatusCode> {
    change(s, id, input, Action::Feature).await
}
pub async fn delete_post(
    State(s): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<Version>,
) -> ApiResult<StatusCode> {
    change(s, id, input, Action::Delete).await
}
