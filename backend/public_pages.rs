use crate::{
    ApiError, ApiResult, AppState,
    config::{JOURNAL, security},
    content::{Node, html},
    posts::queries::{self, Browse, View},
};
use axum::{
    Extension,
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path as FsPath, PathBuf},
    sync::LazyLock,
};
use url::Url;
use uuid::Uuid;

static GOOGLE_VERIFICATION: LazyLock<Option<String>> = LazyLock::new(|| {
    std::env::var("BLOG_GOOGLE_SITE_VERIFICATION")
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
});

struct PublicPage {
    title: String,
    description: String,
    body: String,
    canonical: Url,
}

#[derive(Deserialize)]
struct ReadingContent {
    title: String,
    #[serde(default)]
    excerpt: String,
    body: Node,
}

fn origin(state: &AppState) -> ApiResult<Url> {
    Url::parse(&state.origin).map_err(ApiError::internal)
}

fn post_url(origin: &Url, id: &str) -> Url {
    let mut url = origin.clone();
    url.path_segments_mut()
        .expect("BLOG_ORIGIN is an HTTP origin")
        .clear()
        .extend(["posts", id]);
    url
}

pub(crate) async fn robots(State(state): State<AppState>) -> String {
    format!(
        "User-agent: *\nAllow: /\n\nSitemap: {}/sitemap.xml\n",
        state.origin
    )
}

pub(crate) async fn sitemap(State(state): State<AppState>) -> ApiResult<impl IntoResponse> {
    let origin = origin(&state)?;
    let xml = state.db.run(move |conn| {
        let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
        let mut add = |url: &Url| {
            xml.push_str("<url><loc>");
            xml.push_str(&html::escape(url.as_str()));
            xml.push_str("</loc></url>\n");
        };
        add(&origin);
        let mut stmt = conn.prepare_cached("SELECT id FROM posts WHERE live_summary IS NOT NULL ORDER BY published_at DESC, id")?;
        for id in stmt.query_map([], |row| row.get::<_, String>(0))? {
            add(&post_url(&origin, &id?));
        }
        xml.push_str("</urlset>\n");
        Ok(xml)
    }).await?;
    Ok((
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        xml,
    ))
}

// 公开接口的同一份快照供 React 首次渲染，访客无需再等待一次请求。
fn initial_resource(url: &str, data: &impl Serialize) -> ApiResult<String> {
    let json = serde_json::to_string(data).map_err(ApiError::internal)?;
    let text = json.replace('&', "&amp;").replace('<', "&lt;");
    Ok(format!(
        "<template id=\"journal-data\" data-url=\"{}\">{text}</template>",
        html::escape(url)
    ))
}

pub(crate) async fn home(
    State(state): State<AppState>,
    Extension(index): Extension<PathBuf>,
) -> ApiResult<Response> {
    let canonical = origin(&state)?;
    let list = state
        .db
        .run(|conn| queries::browse(conn, Browse::home()))
        .await?;
    let site = &JOURNAL.site;
    let mut body = format!(
        "<main class=\"wrap document-page\"><h1>{}</h1><p>{}</p>",
        html::escape(&site.title),
        html::escape(&site.description)
    );
    if list.posts.is_empty() {
        body.push_str("<p>还没有已发布的手记。</p>");
    } else {
        body.push_str("<ul>");
        let recent = list.posts.iter().filter(|post| {
            !list
                .featured
                .as_ref()
                .is_some_and(|featured| featured["id"] == post["id"])
        });
        for post in list.featured.iter().chain(recent) {
            if let (Some(id), Some(title)) = (post["id"].as_str(), post["title"].as_str()) {
                let url = post_url(&canonical, id);
                body.push_str(&format!(
                    "<li><a href=\"{}\">{}</a></li>",
                    html::escape(url.path()),
                    html::escape(title)
                ));
            }
        }
        body.push_str("</ul>");
    }
    body.push_str(
        "<nav><a href=\"/archive\">文章归档</a> · <a href=\"/about\">关于本站</a></nav></main>",
    );
    let api_url = format!(
        "/api/posts?limit={}&includeFeatured=true",
        JOURNAL.limits.home_count
    );
    body.push_str(&initial_resource(&api_url, &list)?);
    let document = PublicPage {
        title: site.title.clone(),
        description: site.description.clone(),
        body,
        canonical,
    };
    Ok(page(&index, StatusCode::OK, Some(document)).await)
}

pub(crate) async fn post(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Extension(index): Extension<PathBuf>,
) -> ApiResult<Response> {
    let canonical = post_url(&origin(&state)?, &id);
    let detail = match state
        .db
        .run(move |conn| queries::detail(conn, id, View::Public))
        .await
    {
        Ok(detail) => detail,
        Err(error) if error.status == StatusCode::NOT_FOUND => {
            return Ok(shell(&index, StatusCode::NOT_FOUND).await);
        }
        Err(error) => return Err(error),
    };
    // 只读取公开页面所需的字段，旧快照可以缺少新版编辑器的字段。
    let Ok(article) = serde_json::from_str::<ReadingContent>(detail.article.get()) else {
        return Ok(shell(&index, StatusCode::OK).await);
    };
    let description = if article.excerpt.is_empty() {
        html::first_paragraph(&article.body).unwrap_or_else(|| article.title.clone())
    } else {
        article.excerpt.clone()
    };
    let title = format!("{} · {}", article.title, JOURNAL.site.title);
    let mut body = format!(
        "<article class=\"reader document-page\"><a class=\"back-link\" href=\"/\">首页</a><header class=\"reader-head\"><h1>{}</h1>",
        html::escape(&article.title)
    );
    if !article.excerpt.is_empty() {
        body.push_str(&format!("<p>{}</p>", html::escape(&article.excerpt)));
    }
    body.push_str("</header><div class=\"prose\">");
    body.push_str(&html::render(&article.body));
    body.push_str("</div></article>");
    body.push_str(&initial_resource(
        &format!("/api{}", canonical.path()),
        &detail,
    )?);
    let document = PublicPage {
        title,
        description,
        body,
        canonical,
    };
    Ok(page(&index, StatusCode::OK, Some(document)).await)
}

pub(crate) async fn shell(index: &FsPath, status: StatusCode) -> Response {
    page(index, status, None).await
}

async fn page(index: &FsPath, status: StatusCode, document: Option<PublicPage>) -> Response {
    let Ok(template) = tokio::fs::read_to_string(index).await else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "尚未构建前端，请运行 npm run build。",
        )
            .into_response();
    };
    let site = &JOURNAL.site;
    let (title, description, body) = match &document {
        Some(page) => (&page.title, &page.description, page.body.as_str()),
        None => (&site.title, &site.description, ""),
    };
    let mut head = format!(
        "<title>{}</title>\n    <meta name=\"description\" content=\"{}\">",
        html::escape(title),
        html::escape(description)
    );
    if let Some(token) = GOOGLE_VERIFICATION.as_deref() {
        head.push_str(&format!(
            "<meta name=\"google-site-verification\" content=\"{}\">",
            html::escape(token)
        ));
    }
    let nonce = Uuid::new_v4().simple().to_string();
    let html = template
        .replace(security::NONCE_MARKER, &nonce)
        .replace("<!--journal-head-->", &head)
        .replace("<!--journal-body-->", body);
    let policy = format!("{}; style-src-elem 'self' 'nonce-{nonce}'", security::CSP);
    let mut response = (status, [("content-security-policy", policy)], Html(html)).into_response();
    if let Some(page) = document {
        let link = format!("<{}>; rel=\"canonical\"", page.canonical);
        response.headers_mut().insert(
            header::LINK,
            HeaderValue::from_str(&link).expect("serialized URL is a valid header value"),
        );
    }
    response
}
