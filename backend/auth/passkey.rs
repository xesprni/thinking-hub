use super::{Cookie, credentials, expired, invalid_credential};
use crate::{
    ApiError, ApiResult, AppState,
    config::{
        JOURNAL,
        security::{AUTHOR_ACCOUNT, MAX_STARTS_PER_WINDOW},
    },
};
use axum::{
    Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use std::net::SocketAddr;
use uuid::Uuid;
use webauthn_rs::prelude::{
    PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential, RegisterPublicKeyCredential,
};
use webauthn_rs_proto::ResidentKeyRequirement;

pub(super) enum Ceremony {
    Registration {
        owner: Uuid,
        state: PasskeyRegistration,
    },
    Authentication {
        owner: Uuid,
        state: PasskeyAuthentication,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupRequest {
    ticket: Option<String>,
}

pub async fn setup_options(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<SetupRequest>,
) -> ApiResult<Response> {
    if credentials::is_initialized(&s.db).await? {
        return Err(credentials::already_initialized());
    }
    s.auth
        .authorize_setup(peer.ip(), &headers, input.ticket.as_deref())?;
    let owner = Uuid::new_v4();
    let (mut options, state) = s
        .auth
        .webauthn
        .start_passkey_registration(
            owner,
            AUTHOR_ACCOUNT,
            &format!("{}作者", JOURNAL.site.title),
            None,
        )
        .map_err(ApiError::internal)?;
    // 优先存入系统密码管理器。兼容具备用户验证能力的安全密钥；登录仍逐次校验签名和 UV。
    if let Some(selection) = options.public_key.authenticator_selection.as_mut() {
        selection.resident_key = Some(ResidentKeyRequirement::Preferred);
    }
    s.auth
        .begin(&headers, Ceremony::Registration { owner, state }, options)
}

pub async fn setup_verify(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(response): Json<RegisterPublicKeyCredential>,
) -> ApiResult<Response> {
    let Ceremony::Registration { owner, state } = s.auth.take(&headers)? else {
        return Err(expired());
    };
    let auth = s.auth.clone();
    let key = tokio::task::spawn_blocking(move || {
        auth.webauthn.finish_passkey_registration(&response, &state)
    })
    .await
    .map_err(ApiError::internal)?
    .map_err(|_| ApiError::bad("无法验证新通行密钥，请重新开始初始化。"))?;
    credentials::enroll(&s.db, s.auth.rp_id.clone(), owner, key).await?;
    let access = s.auth.state.lock().unwrap().setup_access.take();
    if let Some(access) = access {
        access.finish().await;
    }
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, s.auth.cookie(Cookie::Challenge, "", 0))],
    )
        .into_response())
}

pub async fn login_options(
    State(s): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    s.auth
        .state
        .lock()
        .unwrap()
        .login_attempts
        .charge(peer.ip(), MAX_STARTS_PER_WINDOW)?;
    let (owner, key) = credentials::registered_key(&s.db, s.auth.rp_id.clone()).await?;
    let (options, state) = s
        .auth
        .webauthn
        .start_passkey_authentication(&[key])
        .map_err(ApiError::internal)?;
    s.auth
        .begin(&headers, Ceremony::Authentication { owner, state }, options)
}

pub async fn login_verify(
    State(s): State<AppState>,
    headers: HeaderMap,
    Json(response): Json<PublicKeyCredential>,
) -> ApiResult<Response> {
    let Ceremony::Authentication { owner, state } = s.auth.take(&headers)? else {
        return Err(expired());
    };
    if response
        .response
        .user_handle
        .as_deref()
        .is_some_and(|id| id != owner.as_bytes())
    {
        return Err(invalid_credential());
    }
    let auth = s.auth.clone();
    let result = tokio::task::spawn_blocking(move || {
        auth.webauthn
            .finish_passkey_authentication(&response, &state)
    })
    .await
    .map_err(ApiError::internal)?
    .map_err(|_| invalid_credential())?;
    if !result.user_verified() {
        return Err(invalid_credential());
    }
    credentials::confirm_login(&s.db, owner, s.auth.rp_id.clone(), result).await?;
    Ok(s.auth.sign_in(&headers))
}
