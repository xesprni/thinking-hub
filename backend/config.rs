use serde::Deserialize;
use std::{net::SocketAddr, path::PathBuf, sync::LazyLock, time::Duration};
use url::Url;

#[derive(Deserialize)]
pub struct Category {
    pub name: String,
    pub tone: String,
}
#[derive(Deserialize)]
pub struct Cover {
    pub src: String,
}
#[derive(Deserialize)]
pub struct Defaults {
    pub category: String,
    pub uncategorized: String,
    pub cover: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    pub title_chars: usize,
    pub excerpt_chars: usize,
    pub image_bytes: usize,
    pub characters_per_minute: usize,
    pub home_count: i64,
    pub page_size: i64,
    pub max_page_size: i64,
    pub search_chars: usize,
    pub category_chars: usize,
    pub guest_name_chars: usize,
    pub guest_message_chars: usize,
    pub chart_points: usize,
    pub chart_label_chars: usize,
}
#[derive(Deserialize)]
pub struct Journal {
    pub site: Site,
    pub categories: Vec<Category>,
    pub covers: Vec<Cover>,
    pub defaults: Defaults,
    pub limits: Limits,
}

#[derive(Deserialize)]
pub struct Site {
    pub title: String,
    pub description: String,
    pub about: Vec<String>,
}

pub mod paths {
    pub const DATA: &str = "data";
    pub const DIST: &str = "dist";
    pub const PUBLIC_SOURCE: &str = "frontend/public";
    pub const MEDIA: &str = "media";
    pub const DATABASE: &str = "journal.sqlite3";
    pub const SETUP_LINK: &str = "setup-url.txt";
    pub const SETUP_PAGE: &str = "/admin/setup";
}

// 两端读取同一份站点配置，避免编辑器允许的分类或长度被服务端拒绝。
pub static JOURNAL: LazyLock<Journal> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../shared/journal.json")).expect("invalid journal.json")
});

pub mod security {
    use super::Duration;
    pub const SESSION_TTL: Duration = Duration::from_secs(8 * 60 * 60);
    pub const ATTEMPT_WINDOW: Duration = Duration::from_secs(60);
    pub const MAX_ATTEMPTS: u8 = 6;
    pub const MAX_PEERS: usize = 2048;
    pub const MAX_SESSIONS: usize = 16;
    pub const SETUP_REQUEST_BYTES: usize = 1024;
    pub const CREDENTIAL_BYTES: usize = 64 * 1024;
    pub const CHALLENGE_TTL: Duration = Duration::from_secs(5 * 60);
    pub const MAX_CHALLENGES: usize = 128;
    pub const MAX_STARTS_PER_WINDOW: u8 = 20;
    pub const AUTHOR_ACCOUNT: &str = "author";
    pub const BODY_BYTES: usize = 256 * 1024;
    pub const NONCE_MARKER: &str = "__JOURNAL_NONCE__";
    pub const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self'; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'";
}
pub mod document {
    pub const MAX_DEPTH: usize = 24;
    pub const MAX_NODES: usize = 8000;
    pub const MAX_MARKS: usize = 8;
    pub const MAX_HREF: usize = 2048;
    pub const MAX_ALT: usize = 300;
    pub const MAX_LIST_START: u64 = 100_000;
}
pub mod photos {
    pub const MAX_PIXELS: u64 = 24_000_000;
    pub const MAX_EDGE: u32 = 8000;
    pub const MAX_DECODE_BYTES: u64 = 128 * 1024 * 1024;
    pub const OUTPUT_EDGE: u32 = 1800;
    pub const QUALITY: u8 = 85;
    pub const PARALLEL_JOBS: usize = 2;
}

pub const DATABASE_CONNECTIONS: usize = 12;
pub const DATABASE_TIMEOUT: Duration = Duration::from_secs(5);
const DEFAULT_BIND: &str = "127.0.0.1:3000";

pub struct Config {
    pub bind: SocketAddr,
    pub origin: String,
    pub secure: bool,
    pub data: PathBuf,
}

impl Config {
    pub fn prepare_storage(&self) -> anyhow::Result<PathBuf> {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&self.data)?;
        let dir = self.data.canonicalize()?;
        // 即使部署时填错目录，也不能把作者密钥和 SQLite 文件放进可公开下载的路径。
        for root in [paths::DIST, paths::PUBLIC_SOURCE] {
            if let Ok(public) = std::fs::canonicalize(root) {
                anyhow::ensure!(
                    !dir.starts_with(public),
                    "BLOG_DATA_DIR must be outside the public site directories"
                );
            }
        }
        let media = dir.join(paths::MEDIA);
        builder.create(&media)?;
        Ok(media)
    }

    pub fn load() -> anyhow::Result<Self> {
        let limits = &JOURNAL.limits;
        anyhow::ensure!(
            limits.characters_per_minute > 0
                && limits.page_size > 0
                && limits.page_size <= limits.max_page_size,
            "Check reading speed and page limits in shared/journal.json"
        );
        anyhow::ensure!(
            JOURNAL
                .categories
                .iter()
                .any(|c| c.name == JOURNAL.defaults.category)
                && JOURNAL
                    .covers
                    .iter()
                    .any(|c| c.src == JOURNAL.defaults.cover),
            "Default category and cover must exist in shared/journal.json"
        );
        let bind: SocketAddr = std::env::var("BLOG_BIND")
            .unwrap_or_else(|_| DEFAULT_BIND.into())
            .parse()?;
        let mut origin =
            Url::parse(&std::env::var("BLOG_ORIGIN").unwrap_or_else(|_| format!("http://{bind}")))?;
        anyhow::ensure!(
            origin.path() == "/"
                && origin.query().is_none()
                && origin.fragment().is_none()
                && origin.username().is_empty()
                && origin.password().is_none(),
            "BLOG_ORIGIN must be one origin without a path"
        );
        let secure = origin.scheme() == "https";
        let local = match origin.host() {
            Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
            Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
            Some(url::Host::Domain(name)) => name == "localhost",
            None => false,
        };
        // 只有回环地址可以用 HTTP。公网部署必须显式指定 HTTPS 域名，让 Cookie 和来源校验使用同一边界。
        anyhow::ensure!(
            secure || (bind.ip().is_loopback() && origin.scheme() == "http" && local),
            "A public deployment requires an HTTPS BLOG_ORIGIN and a TLS reverse proxy"
        );
        // WebAuthn 凭据绑定域名。本机依旧监听回环 IP，通过 localhost 完成系统验证。
        if !secure && local && origin.domain().is_none() {
            origin.set_host(Some("localhost"))?;
        }
        anyhow::ensure!(
            origin.domain().is_some(),
            "BLOG_ORIGIN must use a domain name for passkeys"
        );
        Ok(Self {
            bind,
            origin: origin.origin().ascii_serialization(),
            secure,
            data: std::env::var_os("BLOG_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(paths::DATA)),
        })
    }
}
