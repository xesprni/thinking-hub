use super::*;
use axum::{
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::{Method, Request, header},
    response::Response,
};
use serde_json::Value;
use tower::ServiceExt;
use uuid::Uuid;
use webauthn_authenticator_rs::{prelude::*, softpasskey::SoftPasskey};

const SETUP_OPTIONS: &str = "/api/admin/passkey/setup/options";
const SETUP_VERIFY: &str = "/api/admin/passkey/setup/verify";
const LOGIN_OPTIONS: &str = "/api/admin/passkey/login/options";
const LOGIN_VERIFY: &str = "/api/admin/passkey/login/verify";
const STATUS: &str = "/api/admin/session";

const TEST_ORIGIN: &str = "https://journal.test";

struct TestSite {
    dir: PathBuf,
    ticket: String,
    router: axum::Router,
}
impl TestSite {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("shanwai-test-{}", Uuid::new_v4()));
        let media = dir.join("media");
        std::fs::create_dir_all(&media).unwrap();
        let access = auth::SetupAccess::prepare(&dir, TEST_ORIGIN, None).unwrap();
        let link = std::fs::read_to_string(dir.join(paths::SETUP_LINK)).unwrap();
        let url = url::Url::parse(link.trim()).unwrap();
        let ticket = url.fragment().unwrap().to_owned();
        let router = Self::router_at(&dir, Some(access));
        Self {
            dir,
            ticket,
            router,
        }
    }
    fn router_at(dir: &Path, bootstrap: Option<auth::SetupAccess>) -> axum::Router {
        Self::router_for_origin(dir, bootstrap, TEST_ORIGIN)
    }
    fn router_for_origin(
        dir: &Path,
        bootstrap: Option<auth::SetupAccess>,
        origin: &str,
    ) -> axum::Router {
        let media = dir.join("media");
        let app = AppState {
            db: storage::Db::init(dir.join("db")).unwrap(),
            auth: Arc::new(auth::Auth::new(origin, bootstrap).unwrap()),
            secure: origin.starts_with("https://"),
            origin: Arc::new(origin.to_owned()),
            media,
            image_slots: Arc::new(Semaphore::new(1)),
            guestbook_attempts: Default::default(),
        };
        // 使用隔离的模板和数据库，测试无需预先构建前端，也不会触碰用户草稿。
        std::fs::write(
            dir.join("index.html"),
            include_str!("../frontend/index.html"),
        )
        .unwrap();
        http::app(app, dir)
    }
    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Body,
        origin: Option<&str>,
        cookie: Option<&str>,
    ) -> Response {
        let mut req = Request::builder()
            .method(method)
            .uri(path)
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(value) = origin {
            req = req.header(header::ORIGIN, value)
        }
        if let Some(value) = cookie {
            req = req.header(header::COOKIE, value)
        }
        let request = req
            .extension(ConnectInfo::<SocketAddr>("127.0.0.1:6543".parse().unwrap()))
            .body(body)
            .unwrap();
        self.router.clone().oneshot(request).await.unwrap()
    }
    async fn json(
        &self,
        method: Method,
        path: &str,
        value: Value,
        cookie: Option<&str>,
    ) -> Response {
        self.send(
            method,
            path,
            Body::from(value.to_string()),
            Some(TEST_ORIGIN),
            cookie,
        )
        .await
    }
    async fn registration(&self, device: &mut SoftPasskey) -> (String, Value) {
        let res = self
            .json(
                Method::POST,
                SETUP_OPTIONS,
                json!({"ticket":self.ticket}),
                None,
            )
            .await;
        let flow = cookie_from(&res, "__Host-shanwai-flow");
        let options = serde_json::from_value(value(res).await).unwrap();
        let reply = device
            .do_registration(TEST_ORIGIN.parse().unwrap(), options)
            .unwrap();
        (flow, serde_json::to_value(reply).unwrap())
    }
    async fn assertion(&self, device: &mut SoftPasskey) -> (String, Value) {
        let res = self
            .json(Method::POST, LOGIN_OPTIONS, Value::Null, None)
            .await;
        let flow = cookie_from(&res, "__Host-shanwai-flow");
        let options = serde_json::from_value(value(res).await).unwrap();
        let reply = device
            .do_authentication(TEST_ORIGIN.parse().unwrap(), options)
            .unwrap();
        (flow, serde_json::to_value(reply).unwrap())
    }
    async fn cookie(&self) -> String {
        // 软件认证器仅用于临时测试站，按正式路由创建公钥并对每个挑战签名。
        let mut device = SoftPasskey::new(true);
        let (flow, registration) = self.registration(&mut device).await;
        assert_eq!(
            self.json(Method::POST, SETUP_VERIFY, registration, Some(&flow))
                .await
                .status(),
            StatusCode::NO_CONTENT
        );
        let (flow, assertion) = self.assertion(&mut device).await;
        let res = self
            .json(Method::POST, LOGIN_VERIFY, assertion, Some(&flow))
            .await;
        assert_eq!(res.status(), StatusCode::NO_CONTENT);
        cookie_from(&res, "__Host-shanwai")
    }
}
impl Drop for TestSite {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
fn cookie_from(response: &Response, name: &str) -> String {
    let prefix = format!("{name}=");
    let header = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|v| v.starts_with(&prefix))
        .expect("expected cookie");
    for expected in ["Secure", "HttpOnly", "SameSite=Strict", "Path=/"] {
        assert!(header.contains(expected));
    }
    header.split(';').next().unwrap().to_owned()
}

async fn value(res: Response) -> Value {
    assert!(
        res.status().is_success(),
        "unexpected status {}",
        res.status()
    );
    serde_json::from_slice(&to_bytes(res.into_body(), 1024 * 1024).await.unwrap()).unwrap()
}

async fn text(res: Response) -> String {
    String::from_utf8(
        to_bytes(res.into_body(), 1024 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap()
}

#[tokio::test]
async fn guestbook_persists_public_messages_and_only_the_author_can_remove_them() {
    const BOARD: &str = "/api/guestbook";
    let mut site = TestSite::new();
    let request_id = Uuid::new_v4().to_string();
    let input = json!({"requestId":request_id, "body":"  第一行\n第二行 🍃  "});
    let post = || site.json(Method::POST, BOARD, input.clone(), None);
    let (first, retry) = tokio::join!(post(), post());
    assert!(matches!(
        (first.status(), retry.status()),
        (StatusCode::CREATED, StatusCode::OK) | (StatusCode::OK, StatusCode::CREATED)
    ));
    let message = value(first).await;
    assert_eq!(message, value(retry).await);
    assert_eq!(message["nickname"], "匿名访客");
    assert_eq!(message["body"], "第一行\n第二行 🍃");
    assert!(message.get("requestId").is_none());
    assert_eq!(
        site.json(
            Method::POST,
            BOARD,
            json!({"requestId":request_id, "body":"新的内容"}),
            None
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );

    let named = value(
        site.json(
            Method::POST,
            BOARD,
            json!({"nickname":"  阿青 ", "body":"你好！"}),
            None,
        )
        .await,
    )
    .await;
    assert_eq!(named["nickname"], "阿青");
    let url = format!("/api/admin/guestbook/{}", message["id"]);
    assert_eq!(
        site.json(Method::DELETE, &url, Value::Null, None)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let author = site.cookie().await;
    assert_eq!(
        site.send(Method::DELETE, &url, Body::empty(), None, Some(&author))
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    for _ in 0..2 {
        assert_eq!(
            site.json(Method::DELETE, &url, Value::Null, Some(&author))
                .await
                .status(),
            StatusCode::NO_CONTENT
        );
    }
    site.router = TestSite::router_at(&site.dir, None);
    let public = value(
        site.send(Method::GET, BOARD, Body::empty(), None, None)
            .await,
    )
    .await;
    assert_eq!(public["total"], 1);
    assert_eq!(public["messages"], json!([named]));
}

#[tokio::test]
async fn local_guestbook_accepts_the_dev_servers_loopback_address() {
    let mut site = TestSite::new();
    site.router = TestSite::router_for_origin(&site.dir, None, "http://localhost:5174");
    let send = |path, origin| {
        site.send(
            Method::POST,
            path,
            Body::from(r#"{"body":"本机留言"}"#),
            Some(origin),
            None,
        )
    };
    assert_eq!(
        send("/api/guestbook", "http://127.0.0.1:5174")
            .await
            .status(),
        StatusCode::CREATED
    );
    assert_eq!(
        send("/api/guestbook", "http://127.0.0.1:8000")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        send("/api/admin/posts", "http://127.0.0.1:5174")
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn guestbook_validates_input_and_pages_messages_newest_first() {
    const BOARD: &str = "/api/guestbook";
    let site = TestSite::new();
    let submit = |input| site.json(Method::POST, BOARD, input, None);
    let limits = &JOURNAL.limits;
    for input in [
        json!({"body":" \n "}),
        json!({"body":"字".repeat(limits.guest_message_chars + 1)}),
        json!({"nickname":"长".repeat(limits.guest_name_chars + 1), "body":"你好"}),
    ] {
        assert_eq!(
            submit(input).await.status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    let size = guestbook::REQUEST_BYTES;
    assert_eq!(
        submit(json!({"body":"x".repeat(size)})).await.status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let valid = json!({"body":"一条留言"});
    assert_eq!(
        site.send(
            Method::POST,
            BOARD,
            Body::from(valid.to_string()),
            Some("https://elsewhere.test"),
            None
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let oldest = value(submit(json!({"body":"🍃".repeat(limits.guest_message_chars)})).await).await;
    for n in 1..=limits.page_size {
        assert_eq!(
            submit(json!({"body":n.to_string()})).await.status(),
            StatusCode::CREATED
        );
    }
    let latest = value(site.json(Method::GET, BOARD, Value::Null, None).await).await;
    assert_eq!(latest["total"], limits.page_size + 1);
    assert_eq!(latest["pages"], 2);
    assert_eq!(
        latest["messages"].as_array().unwrap().len(),
        limits.page_size as usize
    );
    assert_eq!(latest["messages"][0]["body"], limits.page_size.to_string());
    let last = value(
        site.json(Method::GET, "/api/guestbook?page=999", Value::Null, None)
            .await,
    )
    .await;
    assert_eq!(last["page"], 2);
    assert_eq!(last["messages"], json!([oldest]));
}

#[tokio::test]
async fn author_session_origin_and_logout() {
    let site = TestSite::new();
    let res = site
        .json(Method::GET, "/api/admin/posts", Value::Null, None)
        .await;
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(res.headers()["cache-control"], "no-store");
    let cookie = site.cookie().await;
    let res = site
        .send(
            Method::POST,
            "/api/admin/posts",
            Body::empty(),
            None,
            Some(&cookie),
        )
        .await;
    assert_eq!(res.status(), StatusCode::FORBIDDEN);
    site.json(
        Method::DELETE,
        "/api/admin/session",
        Value::Null,
        Some(&cookie),
    )
    .await;
    assert_eq!(
        site.json(Method::GET, "/api/admin/posts", Value::Null, Some(&cookie))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn public_enrollment_requires_the_operator_link_and_limits_attempts() {
    let site = TestSite::new();
    for _ in 0..config::security::MAX_ATTEMPTS {
        assert_eq!(
            site.json(Method::POST, SETUP_OPTIONS, json!({}), None)
                .await
                .status(),
            StatusCode::FORBIDDEN
        );
    }
    assert_eq!(
        site.json(Method::POST, SETUP_OPTIONS, json!({}), None)
            .await
            .status(),
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[tokio::test]
async fn setup_from_the_configured_network_needs_no_ticket() {
    let mut site = TestSite::new();
    let client: std::net::IpAddr = [192, 0, 2, 40].into();
    let proxy: std::net::IpAddr = [192, 0, 2, 10].into();
    let access = auth::SetupAccess::prepare(
        &site.dir,
        TEST_ORIGIN,
        Some(auth::SetupNetwork {
            client,
            proxy: Some(proxy),
        }),
    )
    .unwrap();
    assert!(!site.dir.join(paths::SETUP_LINK).exists());
    site.router = TestSite::router_at(&site.dir, Some(access));
    let options = |peer, forwarded: &[&str]| {
        let mut req = Request::post(SETUP_OPTIONS)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::ORIGIN, TEST_ORIGIN)
            .extension(ConnectInfo(SocketAddr::new(peer, 1234)));
        for value in forwarded {
            req = req.header("x-forwarded-for", *value);
        }
        site.router
            .clone()
            .oneshot(req.body(Body::from("{}")).unwrap())
    };
    for (peer, chain) in [
        (client, vec!["192.0.2.40"]),
        (proxy, vec!["192.0.2.40, 192.0.2.99"]),
        (proxy, vec!["192.0.2.99", "192.0.2.40"]),
        (proxy, vec![]),
    ] {
        assert_eq!(
            options(peer, &chain).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );
    }
    let response = options(proxy, &["192.0.2.40"]).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let flow = cookie_from(&response, "__Host-shanwai-flow");
    let mut device = SoftPasskey::new(true);
    let registration = device
        .do_registration(
            TEST_ORIGIN.parse().unwrap(),
            serde_json::from_value(value(response).await).unwrap(),
        )
        .unwrap();
    assert_eq!(
        site.json(
            Method::POST,
            SETUP_VERIFY,
            serde_json::to_value(registration).unwrap(),
            Some(&flow)
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        options(proxy, &["192.0.2.40"]).await.unwrap().status(),
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn draft_publish_conflict_withdraw_and_delete() {
    let site = TestSite::new();
    let cookie = site.cookie().await;
    let auth = Some(cookie.as_str());
    let first = value(
        site.json(Method::POST, "/api/admin/posts", Value::Null, auth)
            .await,
    )
    .await;
    let id = first["id"].as_str().unwrap();
    let admin = format!("/api/admin/posts/{id}");
    let public = format!("/api/posts/{id}");
    let page = format!("/posts/{id}");
    let mut article = first["article"].clone();
    article["title"] = json!("第一版");
    article["body"] = json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"第一段 <示例> & 结尾","marks":[{"type":"bold"}]}]}]});
    let save = |v: i64, p: bool, a: &Value| json!({"version":v,"publish":p,"article":a});
    let receipt = value(
        site.json(Method::PUT, &admin, save(1, false, &article), auth)
            .await,
    )
    .await;
    assert_eq!(receipt["version"], 2);
    assert!(receipt.get("article").is_none());
    let get = |path| site.json(Method::GET, path, Value::Null, None);
    assert!(!text(get("/sitemap.xml").await).await.contains(id));
    assert!(!text(get("/").await).await.contains(id));
    assert_eq!(get(&page).await.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        site.json(Method::GET, &public, Value::Null, None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    value(
        site.json(Method::PUT, &admin, save(2, true, &article), auth)
            .await,
    )
    .await;
    article["title"] = json!("草稿第二版");
    value(
        site.json(Method::PUT, &admin, save(3, false, &article), auth)
            .await,
    )
    .await;
    assert_eq!(
        site.json(Method::PUT, &admin, save(3, true, &article), auth)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let live = value(site.json(Method::GET, &public, Value::Null, None).await).await;
    assert_eq!(live["article"]["title"], "第一版");
    assert!(live.get("version").is_none());
    let response = get(&page).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::LINK],
        format!("<{TEST_ORIGIN}{page}>; rel=\"canonical\"")
    );
    assert!(!response.headers().contains_key("x-robots-tag"));
    let html = text(response).await;
    assert!(html.contains("<title>第一版 · ThinkingHub</title>"));
    assert!(html.contains("<h1>第一版</h1>"));
    assert!(html.contains("<strong>第一段 &lt;示例&gt; &amp; 结尾</strong>"));
    assert!(html.contains("name=\"description\" content=\"第一段 &lt;示例&gt; &amp; 结尾\""));
    assert!(html.contains(&format!("data-url=\"{public}\"")));
    assert!(!html.contains("草稿第二版"));
    assert!(!html.contains("<示例>"));
    let home = text(get("/").await).await;
    assert_eq!(home.matches(&format!("href=\"{page}\"")).count(), 1);
    assert!(!home.contains("草稿第二版"));
    let sitemap = get("/sitemap.xml").await;
    assert_eq!(
        sitemap.headers()[header::CONTENT_TYPE],
        "application/xml; charset=utf-8"
    );
    let xml = text(sitemap).await;
    assert!(xml.contains(&format!("<loc>{TEST_ORIGIN}/</loc>")));
    assert!(xml.contains(&format!("<loc>{TEST_ORIGIN}{page}</loc>")));
    assert!(!xml.contains("/api/") && !xml.contains("/admin"));
    let robots = get("/robots.txt").await;
    assert_eq!(robots.status(), StatusCode::OK);
    assert!(
        text(robots)
            .await
            .contains(&format!("Sitemap: {TEST_ORIGIN}/sitemap.xml"))
    );
    let drafts = value(
        site.json(Method::GET, "/api/admin/posts", Value::Null, auth)
            .await,
    )
    .await;
    assert_eq!(drafts.as_array().unwrap().len(), 1);
    assert_eq!(drafts[0]["title"], "草稿第二版");
    assert_eq!(drafts[0]["version"], 4);
    assert_eq!(drafts[0]["published"], true);
    assert_eq!(drafts[0]["hasChanges"], true);
    let listing = value(
        site.json(
            Method::GET,
            "/api/posts?includeFeatured=true&limit=1&q=%E7%AC%AC",
            Value::Null,
            None,
        )
        .await,
    )
    .await;
    assert_eq!(listing["total"], 1);
    assert_eq!(listing["featured"]["id"], id);
    assert!(listing["posts"][0].get("body").is_none());
    assert_eq!(
        site.json(
            Method::POST,
            &format!("{admin}/feature"),
            json!({"version":4}),
            auth
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        site.json(
            Method::POST,
            &format!("{admin}/unpublish"),
            json!({"version":4}),
            auth
        )
        .await
        .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        site.json(Method::GET, &public, Value::Null, None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let draft = value(site.json(Method::GET, &admin, Value::Null, auth).await).await;
    assert_eq!(get(&page).await.status(), StatusCode::NOT_FOUND);
    assert!(!text(get("/").await).await.contains(id));
    assert!(!text(get("/sitemap.xml").await).await.contains(id));
    assert_eq!(draft["article"]["title"], "草稿第二版");
    assert_eq!(draft["featured"], false);
    assert_eq!(
        site.json(Method::DELETE, &admin, json!({"version":5}), auth)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        site.json(Method::GET, &admin, Value::Null, auth)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn article_ai_percentage_is_optional_and_published_with_the_article() {
    let site = TestSite::new();
    let cookie = site.cookie().await;
    let auth = Some(cookie.as_str());
    let create = || site.json(Method::POST, "/api/admin/posts", Value::Null, auth);
    let post = value(create().await).await;
    let id = post["id"].as_str().unwrap();
    let admin = format!("/api/admin/posts/{id}");
    let public = format!("/api/posts/{id}");
    let read = || site.json(Method::GET, &public, Value::Null, None);
    let save = |version: i64, publish: bool, article: &Value| {
        site.json(
            Method::PUT,
            &admin,
            json!({"version":version, "publish":publish, "article":article}),
            auth,
        )
    };

    let mut article = post["article"].clone();
    assert!(article.get("aiPercentage").is_none());
    article["title"] = json!("写作手记");
    article["body"] = json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"正文"}]}]});
    for invalid in [json!(-1), json!(101), json!(12.5), json!("50")] {
        article["aiPercentage"] = invalid;
        assert_eq!(
            save(1, false, &article).await.status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }

    article["aiPercentage"] = json!(0);
    value(save(1, true, &article).await).await;
    article["aiPercentage"] = json!(100);
    let receipt = value(save(2, false, &article).await).await;
    assert_eq!(receipt["hasChanges"], true);
    let draft = value(site.json(Method::GET, &admin, Value::Null, auth).await).await;
    assert_eq!(draft["article"]["aiPercentage"], 100);
    assert_eq!(value(read().await).await["article"]["aiPercentage"], 0);

    value(save(3, true, &article).await).await;
    assert_eq!(value(read().await).await["article"]["aiPercentage"], 100);
    assert!(
        value(create().await).await["article"]
            .get("aiPercentage")
            .is_none()
    );
    article.as_object_mut().unwrap().remove("aiPercentage");
    value(save(4, true, &article).await).await;
    assert!(
        value(read().await).await["article"]
            .get("aiPercentage")
            .is_none()
    );
}

#[tokio::test]
async fn post_detail_preserves_stored_json_and_rejects_invalid_snapshots() {
    let site = TestSite::new();
    let db = rusqlite::Connection::open(site.dir.join("db")).unwrap();
    let raw = r#"  {
        "title": "带\"引号\"的旧手记",
        "body": {"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"第一行\n第二行"}]}]},
        "extra": [null, true, 42]
    }  "#;
    db.execute(
        "INSERT INTO posts(id,draft_summary,live_summary,draft,live,updated_at,published_at)
         VALUES('legacy','{}','{}',?1,?1,20,10)",
        [raw],
    )
    .unwrap();
    let get = || site.json(Method::GET, "/api/posts/legacy", Value::Null, None);
    let expected: Value = serde_json::from_str(raw).unwrap();
    assert_eq!(
        value(get().await).await,
        json!({"id":"legacy","publishedAt":10,"featured":false,"minutes":1,"article":expected})
    );
    let page = site
        .json(Method::GET, "/posts/legacy", Value::Null, None)
        .await;
    assert_eq!(page.status(), StatusCode::OK);
    let html = text(page).await;
    assert!(html.contains("<h1>带&quot;引号&quot;的旧手记</h1>"));
    assert!(html.contains("<p>第一行\n第二行</p>"));
    db.execute("UPDATE posts SET live='{' WHERE id='legacy'", [])
        .unwrap();
    assert_eq!(get().await.status(), StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn uploads_store_only_decoded_photos() {
    let site = TestSite::new();
    let cookie = site.cookie().await;
    let endpoint = "/api/admin/media";
    let raw = include_bytes!("../frontend/public/images/coffee.webp").as_slice();
    assert_eq!(
        site.send(
            Method::POST,
            endpoint,
            Body::from(raw),
            Some(TEST_ORIGIN),
            None
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let data = value(
        site.send(
            Method::POST,
            endpoint,
            Body::from(raw),
            Some(TEST_ORIGIN),
            Some(&cookie),
        )
        .await,
    )
    .await;
    let src = data["src"].as_str().unwrap();
    assert!(content::local_image(src));
    let stored = std::fs::read(site.dir.join(src.trim_start_matches('/'))).unwrap();
    assert_eq!(
        image::guess_format(&stored).unwrap(),
        image::ImageFormat::Jpeg
    );
    assert_eq!(
        site.send(
            Method::POST,
            endpoint,
            Body::from("plain text"),
            Some(TEST_ORIGIN),
            Some(&cookie)
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[test]
fn structured_content_keeps_only_supported_formatting() {
    let mut article = content::Article::blank(JOURNAL.defaults.category.clone());
    article.title = "手记".into();
    article.body=serde_json::from_value(json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"文档","marks":[{"type":"link","attrs":{"href":"https://example.org/","title":"旧格式属性"}}]}]}]})).unwrap();
    assert!(article.validate(true).is_ok());
    assert_eq!(article.body.content[0].content[0].marks[0].attrs.len(), 1);
    article.body.content[0].content[0].marks[0]
        .attrs
        .insert("href".into(), json!("relative-link"));
    assert!(article.validate(true).is_err());
    let mut empty = content::Article::blank(JOURNAL.defaults.category.clone());
    assert!(empty.validate(false).is_ok());
    assert!(empty.validate(true).is_err());
}

#[test]
fn tables_keep_merged_headers_and_require_a_complete_grid() {
    let mut article = content::Article::blank(JOURNAL.defaults.category.clone());
    article.title = "观测记录".into();
    let cell = json!({"type":"tableCell","content":[{"type":"paragraph"}]});
    let heading = json!({"type":"tableHeader","attrs":{"rowspan":2,"colspan":2,"align":"center","colwidth":[88,96]},
        "content":[{"type":"paragraph","content":[{"type":"text","text":"日期"}]}]});
    let rows = json!([
        {"type":"tableRow","content":[heading,cell]},
        {"type":"tableRow","content":[cell]}
    ]);
    let body = |rows: Value| json!({"type":"doc","content":[{"type":"table","content":rows}]});
    article.body = serde_json::from_value(body(rows.clone())).unwrap();
    assert!(article.validate(true).is_ok());
    assert_eq!(
        serde_json::to_value(&article.body).unwrap(),
        body(rows.clone())
    );

    let mut missing = rows.clone();
    missing[1]["content"] = json!([]);
    let mut overshoot = rows.clone();
    overshoot[0]["content"][0]["attrs"]["rowspan"] = json!(3);
    let mut invalid_span = rows.clone();
    invalid_span[0]["content"][0]["attrs"]["colspan"] = json!(0);
    let mut orphan = rows;
    orphan[1]["content"][0]["content"] = json!([{"type":"tableRow"}]);
    for invalid in [missing, overshoot, invalid_span, orphan, json!([])] {
        article.body = serde_json::from_value(body(invalid)).unwrap();
        assert!(article.validate(false).is_err());
    }
}

#[test]
fn chart_only_articles_keep_their_values_and_reject_invalid_series() {
    let mut article = content::Article::blank(JOURNAL.defaults.category.clone());
    article.title = "海拔变化".into();
    let body = |kind: &str, points: Value| {
        json!({"type":"doc","content":[{"type":"chart",
        "attrs":{"kind":kind,"title":"","points":points}}]})
    };
    for kind in ["bar", "line", "pie"] {
        let doc = body(
            kind,
            json!([{"label":"起点","value":0},{"label":"山顶","value":12.5}]),
        );
        article.body = serde_json::from_value(doc.clone()).unwrap();
        assert!(article.validate(true).is_ok());
        assert_eq!(serde_json::to_value(&article.body).unwrap(), doc);
    }
    article.body =
        serde_json::from_value(body("line", json!([{"label":"下坡","value":-1.5}]))).unwrap();
    assert!(article.validate(true).is_ok());
    for invalid in [
        body("pie", json!([{"label":"下坡","value":-1}])),
        body("pie", json!([{"label":"起点","value":0}])),
        body("bar", json!([{"label":"  ","value":2}])),
        body("line", json!([{"label":"山顶","value":"12.5"}])),
        body("line", json!([])),
        body("other", json!([{"label":"起点","value":1}])),
        body(
            "bar",
            json!(vec![
                json!({"label":"日期","value":1});
                JOURNAL.limits.chart_points + 1
            ]),
        ),
    ] {
        article.body = serde_json::from_value(invalid).unwrap();
        assert!(article.validate(false).is_err());
    }
}

#[tokio::test]
async fn reader_shell_nonce_is_unique_and_matches_policy() {
    let site = TestSite::new();
    let fetch = || site.json(Method::GET, "/", Value::Null, None);
    let first = fetch().await;
    let policy = first.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .to_owned();
    let nonce = policy
        .split("'nonce-")
        .nth(1)
        .unwrap()
        .split('\'')
        .next()
        .unwrap();
    let html = text(first).await;
    assert!(html.contains(nonce));
    assert!(policy.contains("script-src 'self'"));
    assert_ne!(fetch().await.headers()["content-security-policy"], policy);
}

#[tokio::test]
async fn only_one_owner_can_enroll_and_login_survives_restart() {
    let mut site = TestSite::new();
    let status = value(site.json(Method::GET, STATUS, Value::Null, None).await).await;
    assert_eq!(status["setupRequired"], true);
    assert_eq!(
        site.json(Method::POST, STATUS, json!({"key":site.ticket}), None)
            .await
            .status(),
        StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(
        site.json(Method::POST, LOGIN_OPTIONS, Value::Null, None)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let mut first = SoftPasskey::new(true);
    let mut second = SoftPasskey::new(true);
    let (a, reg_a) = site.registration(&mut first).await;
    let (b, reg_b) = site.registration(&mut second).await;
    assert_eq!(
        site.json(Method::POST, SETUP_VERIFY, reg_a.clone(), None)
            .await
            .status(),
        StatusCode::GONE
    );
    let (left, right) = tokio::join!(
        site.json(Method::POST, SETUP_VERIFY, reg_a, Some(&a)),
        site.json(Method::POST, SETUP_VERIFY, reg_b, Some(&b))
    );
    let device = if left.status() == StatusCode::NO_CONTENT {
        assert_eq!(right.status(), StatusCode::CONFLICT);
        &mut first
    } else {
        assert_eq!(left.status(), StatusCode::CONFLICT);
        assert_eq!(right.status(), StatusCode::NO_CONTENT);
        &mut second
    };
    assert_eq!(
        site.json(Method::GET, "/api/admin/posts", Value::Null, Some(&a))
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    site.router = TestSite::router_at(&site.dir, None);
    let status = value(site.json(Method::GET, STATUS, Value::Null, None).await).await;
    assert_eq!(status["setupRequired"], false);
    assert_eq!(status["authenticated"], false);
    assert_eq!(
        site.json(
            Method::POST,
            SETUP_OPTIONS,
            json!({"ticket":site.ticket}),
            None
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let (flow, assertion) = site.assertion(device).await;
    let res = site
        .json(Method::POST, LOGIN_VERIFY, assertion.clone(), Some(&flow))
        .await;
    assert_eq!(res.status(), StatusCode::NO_CONTENT);
    let session = cookie_from(&res, "__Host-shanwai");
    assert_eq!(
        site.json(Method::GET, "/api/admin/posts", Value::Null, Some(&session))
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        site.json(Method::POST, LOGIN_VERIFY, assertion, Some(&flow))
            .await
            .status(),
        StatusCode::GONE
    );
}

#[tokio::test]
async fn authentication_is_bound_to_the_browser_challenge() {
    let site = TestSite::new();
    let mut device = SoftPasskey::new(true);
    let (flow, registration) = site.registration(&mut device).await;
    assert_eq!(
        site.json(Method::POST, SETUP_VERIFY, registration, Some(&flow))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    let (first_flow, first_reply) = site.assertion(&mut device).await;
    let (second_flow, _) = site.assertion(&mut device).await;
    assert_eq!(
        site.json(
            Method::POST,
            LOGIN_VERIFY,
            first_reply.clone(),
            Some(&second_flow)
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        site.json(Method::POST, LOGIN_VERIFY, first_reply, Some(&first_flow))
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn version_one_migration_preserves_posts_and_drafts() {
    let site = TestSite::new();
    let path = site.dir.join("db");
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("DROP TABLE author_passkey; DROP TABLE about_page; DROP TABLE categories; DROP TABLE guestbook_messages; PRAGMA user_version=1;
        INSERT INTO posts(id,draft_summary,updated_at,draft) VALUES('existing-draft','{}',42,'saved content');").unwrap();
    drop(conn);
    let migrated = storage::Db::init(path).unwrap();
    assert!(!auth::is_initialized(&migrated).await.unwrap());
    migrated
        .run(|c| {
            let (count, text): (i64, String) =
                c.query_row("SELECT count(*),max(draft) FROM posts", [], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?;
            assert_eq!((count, text), (1, "saved content".to_string()));
            Ok(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn upgrade_preserves_custom_content_with_legacy_names() {
    let site = TestSite::new();
    let path = site.dir.join("db");
    let c = rusqlite::Connection::open(&path).unwrap();
    c.execute_batch("DROP TABLE categories; DROP TABLE guestbook_messages; PRAGMA user_version=3;
        UPDATE about_page SET live=json_set(live,'$.title','关于山外手记'),
            draft=json_set(draft,'$.title','作者介绍'),version=2;
        INSERT INTO posts(id,draft,live,draft_summary,live_summary,updated_at,published_at)
        VALUES('morning-coffee','custom text','custom text','{\"category\":\"旧分类\"}','{\"category\":\"旧分类\"}',123,123);").unwrap();
    let custom_draft: String = c
        .query_row("SELECT draft FROM about_page", [], |r| r.get(0))
        .unwrap();
    drop(c);
    drop(storage::Db::init(path.clone()).unwrap());
    let db = storage::Db::init(path).unwrap();
    db.run(move |c| {
        let (title, draft, version): (String, String, i64) = c.query_row(
            "SELECT json_extract(live,'$.title'),draft,version FROM about_page",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        assert_eq!(title, format!("关于 {}", JOURNAL.site.title));
        assert_eq!(draft, custom_draft);
        assert_eq!(version, 3);
        let text: String = c.query_row(
            "SELECT draft FROM posts WHERE id='morning-coffee'",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(text, "custom text");
        categories::check_assignment(c, "旧分类")?;
        Ok(())
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn photo_bookmarks_and_missing_pages_have_the_right_http_status() {
    let site = TestSite::new();
    let get = |path| site.json(Method::GET, path, Value::Null, None);
    let redirect = get("/images/credits.txt").await;
    assert_eq!(redirect.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(redirect.headers()[header::LOCATION], "/about#photo-credits");
    for path in ["/old-bookmark", "/posts/into-the-mountains"] {
        let missing = get(path).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert!(
            missing.headers()[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .starts_with("text/html")
        );
    }
    assert_eq!(
        get("/images/missing.webp").await.status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(get("/admin/categories").await.status(), StatusCode::OK);
    assert_eq!(get("/guestbook").await.status(), StatusCode::OK);
    assert_eq!(get("/admin/guestbook").await.status(), StatusCode::OK);
    let empty = value(get("/api/posts?includeFeatured=true").await).await;
    assert_eq!(empty["posts"], json!([]));
    assert!(empty["featured"].is_null());
}

#[tokio::test]
async fn managing_categories_keeps_draft_and_published_snapshots_separate() {
    const CATEGORIES: &str = "/api/admin/categories";
    let mut site = TestSite::new();
    assert_eq!(
        site.json(Method::POST, CATEGORIES, json!({"name":"Birds"}), None)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let cookie = site.cookie().await;
    let auth = Some(cookie.as_str());
    assert_eq!(
        site.json(Method::POST, CATEGORIES, json!({"name":" Birds "}), auth)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        site.json(Method::POST, CATEGORIES, json!({"name":"birds"}), auth)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let topics = value(
        site.json(Method::GET, "/api/categories", Value::Null, None)
            .await,
    )
    .await;
    let topic = topics
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "Birds")
        .unwrap();
    assert!(topic.get("postCount").is_none());
    let endpoint = format!("{CATEGORIES}/{}", topic["id"]);

    let first = value(
        site.json(Method::POST, "/api/admin/posts", Value::Null, auth)
            .await,
    )
    .await;
    let id = first["id"].as_str().unwrap();
    let admin = format!("/api/admin/posts/{id}");
    let public = format!("/api/posts/{id}");
    let mut article = first["article"].clone();
    article["category"] = json!("Birds");
    article["title"] = json!("公开标题");
    article["body"] = json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"手记正文"}]}]});
    let save =
        |version, publish, doc: &Value| json!({"version":version,"publish":publish,"article":doc});
    value(
        site.json(Method::PUT, &admin, save(1, true, &article), auth)
            .await,
    )
    .await;
    article["category"] = json!(JOURNAL.defaults.category);
    value(
        site.json(Method::PUT, &admin, save(2, false, &article), auth)
            .await,
    )
    .await;
    let admin_topics = value(site.json(Method::GET, CATEGORIES, Value::Null, auth).await).await;
    for name in ["Birds", JOURNAL.defaults.category.as_str()] {
        let item = admin_topics
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .unwrap();
        assert_eq!(item["postCount"], 1);
    }
    let rename = json!({"expectedName":"Birds","name":"Nature"});
    assert_eq!(
        site.json(Method::PUT, &endpoint, rename.clone(), auth)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        site.json(Method::PUT, &endpoint, rename, auth)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        site.json(Method::PUT, &admin, save(3, false, &article), auth)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let draft = value(site.json(Method::GET, &admin, Value::Null, auth).await).await;
    assert_eq!(draft["article"], article);
    assert_eq!(draft["hasChanges"], true);
    let listing = value(
        site.json(
            Method::GET,
            "/api/posts?category=Nature&q=Nature",
            Value::Null,
            None,
        )
        .await,
    )
    .await;
    assert_eq!(listing["total"], 1);
    assert_eq!(listing["posts"][0]["category"], "Nature");
    let remove = json!({"expectedName":"Nature"});
    assert_eq!(
        site.json(Method::DELETE, &endpoint, remove, auth)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let move_to_draft = json!({"expectedName":"Nature","replacement":JOURNAL.defaults.category});
    assert_eq!(
        site.json(Method::DELETE, &endpoint, move_to_draft, auth)
            .await
            .status(),
        StatusCode::NO_CONTENT
    );
    let merged = value(site.json(Method::GET, &admin, Value::Null, auth).await).await;
    assert_eq!(merged["hasChanges"], false);
    assert_eq!(merged["article"], article);
    site.router = TestSite::router_at(&site.dir, None);
    let published = value(site.json(Method::GET, &public, Value::Null, None).await).await;
    assert_eq!(published["article"], article);
    let remaining = value(
        site.json(Method::GET, "/api/categories", Value::Null, None)
            .await,
    )
    .await;
    assert!(
        remaining
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["name"] != "Nature" && t["name"] != "Birds")
    );
}

#[tokio::test]
async fn authors_can_remove_all_named_categories_and_still_write() {
    let site = TestSite::new();
    let cookie = site.cookie().await;
    let auth = Some(cookie.as_str());
    let topics = value(
        site.json(Method::GET, "/api/admin/categories", Value::Null, auth)
            .await,
    )
    .await;
    for topic in topics.as_array().unwrap() {
        let url = format!("/api/admin/categories/{}", topic["id"]);
        assert_eq!(
            site.json(
                Method::DELETE,
                &url,
                json!({"expectedName":topic["name"]}),
                auth
            )
            .await
            .status(),
            StatusCode::NO_CONTENT
        );
    }
    let draft = value(
        site.json(Method::POST, "/api/admin/posts", Value::Null, auth)
            .await,
    )
    .await;
    assert_eq!(draft["article"]["category"], JOURNAL.defaults.uncategorized);
    let categories = value(
        site.json(Method::GET, "/api/categories", Value::Null, None)
            .await,
    )
    .await;
    assert_eq!(categories.as_array().unwrap().len(), 1);
    assert_eq!(categories[0]["name"], JOURNAL.defaults.uncategorized);
}

#[test]
fn direct_local_setup_checks_peer_host_and_proxy_headers() {
    use axum::http::{HeaderMap, HeaderValue};
    let dir = std::env::temp_dir();
    let access = auth::SetupAccess::prepare(&dir, "http://localhost:3112", None).unwrap();
    let local = [127, 0, 0, 1].into();
    let mut headers = HeaderMap::new();
    headers.insert(header::HOST, HeaderValue::from_static("localhost:3112"));
    assert!(access.authorize(local, &headers, None).is_ok());
    assert!(
        access
            .authorize([192, 0, 2, 1].into(), &headers, None)
            .is_err()
    );
    headers.insert("forwarded", HeaderValue::from_static("for=192.0.2.1"));
    assert!(access.authorize(local, &headers, None).is_err());
    headers.remove("forwarded");
    headers.insert(header::HOST, HeaderValue::from_static("journal.test"));
    assert!(access.authorize(local, &headers, None).is_err());
}

#[tokio::test]
async fn about_drafts_are_private_and_publication_is_versioned() {
    let mut site = TestSite::new();
    let public = "/api/about";
    let author = "/api/admin/about";
    let original = value(site.json(Method::GET, public, Value::Null, None).await).await;
    assert_eq!(original["title"], format!("关于 {}", JOURNAL.site.title));
    assert_eq!(
        site.json(Method::GET, author, Value::Null, None)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        site.json(Method::PUT, author, json!({}), None)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let cookie = site.cookie().await;
    assert!(!site.dir.join(paths::SETUP_LINK).exists());
    let draft = value(
        site.json(Method::GET, author, Value::Null, Some(&cookie))
            .await,
    )
    .await;
    let mut doc = draft["article"].clone();
    doc["title"] = json!("这里是我的关于页");
    doc["body"] = json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"作者简介","marks":[{"type":"bold"}]}]}]});
    let mut input = json!({"article":doc,"version":draft["version"],"publish":false});
    let next = value(
        site.json(Method::PUT, author, input.clone(), Some(&cookie))
            .await,
    )
    .await;
    assert_eq!(next["hasChanges"], true);
    assert_eq!(
        value(site.json(Method::GET, public, Value::Null, None).await).await,
        original
    );
    input["publish"] = json!(true);
    assert_eq!(
        site.json(Method::PUT, author, input.clone(), Some(&cookie))
            .await
            .status(),
        StatusCode::CONFLICT
    );
    input["version"] = next["version"].clone();
    let mut invalid = input.clone();
    invalid["article"]["cover"] = json!("/unknown-cover");
    assert_eq!(
        site.json(Method::PUT, author, invalid, Some(&cookie))
            .await
            .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let published = value(site.json(Method::PUT, author, input, Some(&cookie)).await).await;
    assert_eq!(published["hasChanges"], false);
    site.router = TestSite::router_at(&site.dir, None);
    assert_eq!(
        value(site.json(Method::GET, public, Value::Null, None).await).await,
        doc
    );
    let listing = value(
        site.json(Method::GET, "/api/posts", Value::Null, None)
            .await,
    )
    .await;
    assert_eq!(listing["total"], 0);
}
