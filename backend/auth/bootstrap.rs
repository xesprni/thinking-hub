use super::random_token;
use crate::{ApiError, ApiResult, config::paths};
use axum::http::{HeaderMap, StatusCode, header};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    net::IpAddr,
    path::{Path, PathBuf},
};
use subtle::ConstantTimeEq;
use url::Url;

pub(super) fn last_forwarded_ip(headers: &HeaderMap) -> Option<IpAddr> {
    // 只读代理追加的最后一跳；重复的头部不能确定顺序。
    let mut values = headers.get_all("x-forwarded-for").iter();
    let field = values.next()?.to_str().ok()?;
    if values.next().is_some() {
        return None;
    }
    field
        .rsplit(',')
        .next()?
        .trim()
        .parse::<IpAddr>()
        .ok()
        .map(|ip| ip.to_canonical())
}

pub(crate) struct SetupNetwork {
    pub client: IpAddr,
    pub proxy: Option<IpAddr>,
}

impl SetupNetwork {
    pub fn from_env() -> anyhow::Result<Option<Self>> {
        fn address(name: &str) -> anyhow::Result<Option<IpAddr>> {
            match std::env::var(name) {
                Ok(value) => value
                    .parse()
                    .map(Some)
                    .map_err(|_| anyhow::anyhow!("{name} must be one IP address")),
                Err(std::env::VarError::NotPresent) => Ok(None),
                Err(error) => Err(error.into()),
            }
        }
        let client = address("BLOG_SETUP_CLIENT_IP")?;
        let proxy = address("BLOG_SETUP_PROXY_IP")?;
        anyhow::ensure!(
            proxy.is_none() || client.is_some(),
            "BLOG_SETUP_PROXY_IP requires BLOG_SETUP_CLIENT_IP"
        );
        if let Some(client) = client {
            let client = client.to_canonical();
            let proxy = proxy.map(|ip| ip.to_canonical());
            anyhow::ensure!(
                !client.is_unspecified()
                    && !client.is_multicast()
                    && !client.is_loopback()
                    && proxy != Some(client),
                "Use the administrator's client IP, distinct from the proxy"
            );
            return Ok(Some(Self { client, proxy }));
        }
        Ok(None)
    }

    fn permits(&self, peer: IpAddr, headers: &HeaderMap) -> bool {
        let peer = peer.to_canonical();
        if let Some(proxy) = self.proxy {
            return peer == proxy && last_forwarded_ip(headers) == Some(self.client);
        }
        peer == self.client
    }
}

pub(crate) enum SetupAccess {
    Loopback { authority: String },
    Network(SetupNetwork),
    Link { digest: [u8; 32], file: PathBuf },
}

impl SetupAccess {
    pub fn prepare(
        dir: &Path,
        origin: &str,
        network: Option<SetupNetwork>,
    ) -> anyhow::Result<Self> {
        let mut url = Url::parse(origin)?;
        if url.scheme() == "http" && url.domain() == Some("localhost") {
            return Ok(Self::Loopback {
                authority: url[url::Position::BeforeHost..url::Position::AfterPort].to_owned(),
            });
        }
        if let Some(network) = network {
            if let Err(error) = fs::remove_file(dir.join(paths::SETUP_LINK))
                && error.kind() != ErrorKind::NotFound
            {
                eprintln!("清理已失效的初始化链接失败：{error}");
            }
            return Ok(Self::Network(network));
        }
        let ticket = random_token();
        url.set_path(paths::SETUP_PAGE);
        url.set_fragment(Some(&ticket));
        let file = dir.join(paths::SETUP_LINK);
        let pending = dir.join(format!(".setup-{}", uuid::Uuid::new_v4()));
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut writer = options.open(&pending)?;
        let result = (|| -> std::io::Result<()> {
            writeln!(writer, "{url}")?;
            writer.sync_all()?;
            drop(writer);
            fs::rename(&pending, &file)
        })();
        if let Err(error) = result {
            let _ = fs::remove_file(pending);
            return Err(error.into());
        }
        println!("首次绑定请打开 {} 中的专属链接。", file.display());
        Ok(Self::Link {
            digest: Sha256::digest(ticket.as_bytes()).into(),
            file,
        })
    }

    pub fn authorize(
        &self,
        peer: IpAddr,
        headers: &HeaderMap,
        ticket: Option<&str>,
    ) -> ApiResult<()> {
        match self {
            Self::Loopback { authority }
                if peer.is_loopback()
                    && headers.get(header::HOST).and_then(|v| v.to_str().ok())
                        == Some(authority.as_str())
                    && ![
                        "forwarded",
                        "x-forwarded-for",
                        "x-forwarded-host",
                        "x-real-ip",
                    ]
                    .iter()
                    .any(|&h| headers.contains_key(h)) =>
            {
                Ok(())
            }
            Self::Loopback { .. } => Err(ApiError::new(
                StatusCode::FORBIDDEN,
                "请在部署机器上通过 localhost 初始化写作台。",
            )),
            Self::Network(network) => {
                if network.permits(peer, headers) {
                    Ok(())
                } else {
                    Err(ApiError::new(
                        StatusCode::FORBIDDEN,
                        "请从部署时配置的管理网络打开写作台。",
                    ))
                }
            }
            Self::Link { digest, .. } => {
                let supplied: [u8; 32] =
                    Sha256::digest(ticket.unwrap_or_default().as_bytes()).into();
                if bool::from(digest.ct_eq(&supplied)) {
                    Ok(())
                } else {
                    Err(ApiError::new(
                        StatusCode::FORBIDDEN,
                        "请打开部署机器数据目录中 setup-url.txt 里的专属链接。",
                    ))
                }
            }
        }
    }

    pub async fn finish(self) {
        if let Self::Link { file, .. } = self
            && let Err(err) = tokio::fs::remove_file(file).await
            && err.kind() != ErrorKind::NotFound
        {
            eprintln!("清理已失效的初始化链接失败：{err}");
        }
    }
}
