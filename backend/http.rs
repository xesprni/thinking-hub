use crate::{
    AppState, about, auth, categories,
    config::{JOURNAL, security},
    guestbook, media, posts,
};
use axum::{
    Extension,
    http::{HeaderName, StatusCode, Uri},
    response::{Html, IntoResponse, Redirect},
};
use axum::{
    Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderValue, header},
    middleware::{self, Next},
    response::Response,
    routing::{delete, get, post},
};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tower_http::services::ServeDir;
use uuid::Uuid;
async fn headers(State(s): State<AppState>, req: Request, next: Next) -> Response {
    let path = req.uri().path();
    let private = path.starts_with("/api/admin") || path.starts_with("/admin");
    let compressed = path.starts_with("/assets/");
    let immutable = compressed || path.starts_with("/media/");
    let mut response = next.run(req).await;
    let cache = if private {
        "no-store"
    } else if immutable && response.status().is_success() {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let h = response.headers_mut();
    if compressed {
        h.insert(header::VARY, HeaderValue::from_static("Accept-Encoding"));
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    h.entry(HeaderName::from_static("content-security-policy"))
        .or_insert(HeaderValue::from_static(security::CSP));
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert(
        "referrer-policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    h.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    if s.secure {
        h.insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    if private {
        h.insert(
            "x-robots-tag",
            HeaderValue::from_static("noindex, nofollow"),
        );
    }
    response
}

// 每份 HTML 都分配独立的样式 nonce，允许组件库管理弹窗滚动，同时保留严格的脚本策略。
async fn entry(Extension(index): Extension<PathBuf>) -> Response {
    page(&index, StatusCode::OK).await
}

async fn page(index: &Path, status: StatusCode) -> Response {
    let Ok(template) = tokio::fs::read_to_string(index).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "尚未构建前端，请运行 npm run build。",
        )
            .into_response();
    };
    let nonce = Uuid::new_v4().simple().to_string();
    let html = template.replace(security::NONCE_MARKER, &nonce);
    let policy = format!("{}; style-src-elem 'self' 'nonce-{nonce}'", security::CSP);
    (status, [("content-security-policy", policy)], Html(html)).into_response()
}

async fn missing_page(uri: Uri, index: Extension<PathBuf>) -> Response {
    let path = uri.path();
    if path
        .rsplit('/')
        .next()
        .is_some_and(|file| file.contains('.'))
        || matches!(
            path.split('/').nth(1),
            Some("api" | "assets" | "images" | "fonts" | "media")
        )
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    page(&index, StatusCode::NOT_FOUND).await
}

async fn post_page(
    State(s): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
    index: Extension<PathBuf>,
) -> Response {
    let exists =
        s.db.run(move |c| {
            Ok(c.query_row(
                "SELECT EXISTS(SELECT 1 FROM posts WHERE id=?1 AND live IS NOT NULL)",
                [id],
                |r| r.get::<_, bool>(0),
            )?)
        })
        .await;
    match exists {
        Ok(true) => entry(index).await,
        Ok(false) => page(&index, StatusCode::NOT_FOUND).await,
        Err(error) => error.into_response(),
    }
}

pub(crate) fn app(state: AppState, dist: &Path) -> Router {
    let author_origins: Arc<[String]> = Arc::from([state.origin.to_string()]);
    let mut guestbook_origins = author_origins.to_vec();
    // 本机开发入口也可以使用回环 IP。通行密钥继续绑定配置的唯一来源。
    if !state.secure
        && let Some(port) = state.origin.strip_prefix("http://localhost")
    {
        guestbook_origins.extend([
            format!("http://127.0.0.1{port}"),
            format!("http://[::1]{port}"),
        ]);
    }
    // 后台写接口先校验来源和会话，再读取或解码正文与图片。
    let editor = Router::new()
        .route("/about", get(about::draft).put(about::save))
        .route("/guestbook/{id}", delete(guestbook::remove))
        .route(
            "/categories",
            get(categories::admin).post(categories::create),
        )
        .route(
            "/categories/{id}",
            axum::routing::put(categories::rename).delete(categories::remove),
        )
        .route("/posts", get(posts::admin_list).post(posts::create_post))
        .route(
            "/posts/{id}",
            get(posts::admin_post)
                .put(posts::save_post)
                .delete(posts::delete_post),
        )
        .route("/posts/{id}/unpublish", post(posts::unpublish_post))
        .route("/posts/{id}/feature", post(posts::feature_post))
        .layer(DefaultBodyLimit::max(security::BODY_BYTES))
        .route(
            "/media",
            post(media::upload).layer(DefaultBodyLimit::max(JOURNAL.limits.image_bytes)),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_author,
        ));
    let admin = Router::new()
        .merge(editor)
        .route("/session", get(auth::session).delete(auth::lock))
        .route(
            "/passkey/setup/options",
            post(auth::setup_options).layer(DefaultBodyLimit::max(security::SETUP_REQUEST_BYTES)),
        )
        .route(
            "/passkey/setup/verify",
            post(auth::setup_verify).layer(DefaultBodyLimit::max(security::CREDENTIAL_BYTES)),
        )
        .route("/passkey/login/options", post(auth::login_options))
        .route(
            "/passkey/login/verify",
            post(auth::login_verify).layer(DefaultBodyLimit::max(security::CREDENTIAL_BYTES)),
        )
        .layer(middleware::from_fn_with_state(
            author_origins,
            auth::require_origin,
        ));
    let template = Extension(dist.join("index.html"));
    let index = get(entry).layer(template.clone());
    Router::new()
        .route("/api/about", get(about::public))
        .route("/api/categories", get(categories::public))
        .route(
            "/api/guestbook",
            get(guestbook::list)
                .post(guestbook::create)
                .layer(DefaultBodyLimit::max(guestbook::REQUEST_BYTES))
                .layer(middleware::from_fn_with_state(
                    Arc::<[String]>::from(guestbook_origins),
                    auth::require_origin,
                )),
        )
        .route("/api/posts", get(posts::public_list))
        .route("/api/posts/{id}", get(posts::public_post))
        .nest("/api/admin", admin)
        .nest_service("/media", ServeDir::new(&state.media))
        .route("/", index.clone())
        .route("/index.html", index.clone())
        .route("/archive", index.clone())
        .route("/guestbook", index.clone())
        .route("/about", index.clone())
        .route(
            "/images/credits.txt",
            get(|| async { Redirect::permanent("/about#photo-credits") }),
        )
        .route("/posts/{id}", get(post_page).layer(template.clone()))
        .route("/admin", index.clone())
        .route("/admin/about", index.clone())
        .route("/admin/categories", index.clone())
        .route("/admin/guestbook", index.clone())
        .route(crate::config::paths::SETUP_PAGE, index.clone())
        .route("/admin/write/{id}", index)
        .fallback_service(
            ServeDir::new(dist)
                .precompressed_br()
                .precompressed_gzip()
                .fallback(get(missing_page).layer(template)),
        )
        .layer(middleware::from_fn_with_state(state.clone(), headers))
        .with_state(state)
}
