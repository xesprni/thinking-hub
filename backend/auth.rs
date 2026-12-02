mod bootstrap;
mod credentials;
mod passkey;

pub(crate) use bootstrap::{SetupAccess, SetupNetwork};
pub(crate) use credentials::is_initialized;
pub(crate) use passkey::{login_options, login_verify, setup_options, setup_verify};

use crate::{
    ApiError, ApiResult, AppState,
    config::{JOURNAL, security::*},
};
use axum::{
    Json,
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use passkey::Ceremony;
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::HashMap, net::IpAddr, sync::Mutex, time::Instant};
use url::Url;
use uuid::Uuid;
use webauthn_rs::prelude::{Webauthn, WebauthnBuilder};

fn random_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

#[derive(Default)]
struct Attempts(HashMap<IpAddr, (Instant, u8)>);
impl Attempts {
    fn charge(&mut self, peer: IpAddr, limit: u8) -> ApiResult<()> {
        self.0.retain(|_, (at, _)| at.elapsed() < ATTEMPT_WINDOW);
        if self.0.len() >= MAX_PEERS && !self.0.contains_key(&peer) {
            return Err(ApiError::busy());
        }
        let (_, used) = self.0.entry(peer).or_insert((Instant::now(), 0));
        if *used >= limit {
            return Err(ApiError::new(
                StatusCode::TOO_MANY_REQUESTS,
                "尝试次数过多，请一分钟后再试。",
            ));
        }
        *used += 1;
        Ok(())
    }
}
#[derive(Default)]
struct Transient {
    sessions: HashMap<String, Instant>,
    challenges: HashMap<String, (Instant, Ceremony)>,
    setup_attempts: Attempts,
    login_attempts: Attempts,
    setup_access: Option<SetupAccess>,
}

pub struct Auth {
    webauthn: Webauthn,
    rp_id: String,
    secure: bool,
    state: Mutex<Transient>,
}

#[derive(Clone, Copy)]
enum Cookie {
    Session,
    Challenge,
}

impl Auth {
    pub fn new(origin: &str, setup_access: Option<SetupAccess>) -> anyhow::Result<Self> {
        let origin = Url::parse(origin)?;
        let rp_id = origin
            .domain()
            .ok_or_else(|| anyhow::anyhow!("Passkeys require a domain or localhost"))?
            .to_owned();
        let webauthn = WebauthnBuilder::new(&rp_id, &origin)?
            .rp_name(&JOURNAL.site.title)
            .timeout(CHALLENGE_TTL)
            .build()?;
        Ok(Self {
            webauthn,
            rp_id,
            secure: origin.scheme() == "https",
            state: Mutex::new(Transient {
                setup_access,
                ..Default::default()
            }),
        })
    }
    fn name(&self, kind: Cookie) -> &'static str {
        match (self.secure, kind) {
            (true, Cookie::Session) => "__Host-shanwai",
            (false, Cookie::Session) => "shanwai-local",
            (true, Cookie::Challenge) => "__Host-shanwai-flow",
            (false, Cookie::Challenge) => "shanwai-local-flow",
        }
    }
    fn token<'a>(&self, headers: &'a HeaderMap, kind: Cookie) -> Option<&'a str> {
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(';'))
            .filter_map(|s| s.trim().split_once('='))
            .find_map(|(k, v)| (k == self.name(kind)).then_some(v))
    }
    fn cookie(&self, kind: Cookie, value: &str, age: u64) -> HeaderValue {
        let secure = if self.secure { "; Secure" } else { "" };
        format!(
            "{}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={age}{secure}",
            self.name(kind)
        )
        .parse()
        .unwrap()
    }
    fn active(&self, headers: &HeaderMap) -> bool {
        self.token(headers, Cookie::Session).is_some_and(|token| {
            self.state
                .lock()
                .unwrap()
                .sessions
                .get(token)
                .is_some_and(|at| at.elapsed() < SESSION_TTL)
        })
    }
    fn authorize_setup(
        &self,
        peer: IpAddr,
        headers: &HeaderMap,
        ticket: Option<&str>,
    ) -> ApiResult<()> {
        let mut state = self.state.lock().unwrap();
        if let Err(error) = state
            .setup_access
            .as_ref()
            .ok_or_else(credentials::already_initialized)?
            .authorize(peer, headers, ticket)
        {
            state.setup_attempts.charge(peer, MAX_ATTEMPTS)?;
            if ticket.is_none() {
                eprintln!(
                    "写作台首次绑定来源未获准，连接地址 {peer}，代理报告的末跳 {:?}",
                    bootstrap::last_forwarded_ip(headers)
                );
            }
            return Err(error);
        }
        state.setup_attempts.0.remove(&peer);
        Ok(())
    }
    fn begin(
        &self,
        headers: &HeaderMap,
        ceremony: Ceremony,
        options: impl Serialize,
    ) -> ApiResult<Response> {
        let mut state = self.state.lock().unwrap();
        state
            .challenges
            .retain(|_, (at, _)| at.elapsed() < CHALLENGE_TTL);
        if let Some(old) = self.token(headers, Cookie::Challenge) {
            state.challenges.remove(old);
        }
        if state.challenges.len() >= MAX_CHALLENGES {
            return Err(ApiError::busy());
        }
        let flow = random_token();
        state
            .challenges
            .insert(flow.clone(), (Instant::now(), ceremony));
        Ok((
            [(
                header::SET_COOKIE,
                self.cookie(Cookie::Challenge, &flow, CHALLENGE_TTL.as_secs()),
            )],
            Json(options),
        )
            .into_response())
    }
    fn take(&self, headers: &HeaderMap) -> ApiResult<Ceremony> {
        // 浏览器仅持有随机 HttpOnly 流程标识。先消费服务端挑战，再验证签名，失败也不能重放。
        self.token(headers, Cookie::Challenge)
            .and_then(|id| self.state.lock().unwrap().challenges.remove(id))
            .filter(|(at, _)| at.elapsed() < CHALLENGE_TTL)
            .map(|(_, c)| c)
            .ok_or_else(expired)
    }
    fn sign_in(&self, headers: &HeaderMap) -> Response {
        let mut state = self.state.lock().unwrap();
        if let Some(old) = self.token(headers, Cookie::Session) {
            state.sessions.remove(old);
        }
        state.sessions.retain(|_, at| at.elapsed() < SESSION_TTL);
        if state.sessions.len() >= MAX_SESSIONS
            && let Some(oldest) = state
                .sessions
                .iter()
                .min_by_key(|(_, at)| **at)
                .map(|(key, _)| key.clone())
        {
            state.sessions.remove(&oldest);
        }
        let token = random_token();
        state.sessions.insert(token.clone(), Instant::now());
        let mut response = StatusCode::NO_CONTENT.into_response();
        response.headers_mut().append(
            header::SET_COOKIE,
            self.cookie(Cookie::Session, &token, SESSION_TTL.as_secs()),
        );
        response
            .headers_mut()
            .append(header::SET_COOKIE, self.cookie(Cookie::Challenge, "", 0));
        response
    }
}
fn expired() -> ApiError {
    ApiError::new(StatusCode::GONE, "验证请求已过期，请重新开始。")
}
fn invalid_credential() -> ApiError {
    ApiError::new(
        StatusCode::UNAUTHORIZED,
        "通行密钥验证失败，请使用已绑定的凭据重试。",
    )
}

pub async fn require_author(
    State(s): State<AppState>,
    req: Request,
    next: Next,
) -> ApiResult<Response> {
    if !s.auth.active(req.headers()) {
        return Err(ApiError::unauthorized());
    }
    Ok(next.run(req).await)
}
pub async fn require_origin(
    State(s): State<AppState>,
    req: Request,
    next: Next,
) -> ApiResult<Response> {
    if !matches!(req.method().as_str(), "GET" | "HEAD" | "OPTIONS")
        && req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
            != Some(s.origin.as_str())
    {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "请从本站的写作台执行此操作。",
        ));
    }
    Ok(next.run(req).await)
}
pub async fn session(State(s): State<AppState>, headers: HeaderMap) -> ApiResult<Json<Value>> {
    Ok(Json(
        json!({"authenticated":s.auth.active(&headers),"setupRequired":!is_initialized(&s.db).await?,"origin":s.origin.as_str()}),
    ))
}
pub async fn lock(State(s): State<AppState>, headers: HeaderMap) -> Response {
    let mut state = s.auth.state.lock().unwrap();
    if let Some(token) = s.auth.token(&headers, Cookie::Session) {
        state.sessions.remove(token);
    }
    if let Some(flow) = s.auth.token(&headers, Cookie::Challenge) {
        state.challenges.remove(flow);
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    for kind in [Cookie::Session, Cookie::Challenge] {
        response
            .headers_mut()
            .append(header::SET_COOKIE, s.auth.cookie(kind, "", 0));
    }
    response
}
