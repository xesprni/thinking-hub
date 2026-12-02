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

pub(crate) enum SetupAccess {
    Loopback { authority: String },
    Link { digest: [u8; 32], file: PathBuf },
}

impl SetupAccess {
    pub fn prepare(dir: &Path, origin: &str) -> anyhow::Result<Self> {
        let mut url = Url::parse(origin)?;
        // 配置层只允许回环监听配合 localhost 使用 HTTP；公网反向代理始终走专属链接。
        if url.scheme() == "http" && url.domain() == Some("localhost") {
            return Ok(Self::Loopback {
                authority: url[url::Position::BeforeHost..url::Position::AfterPort].to_owned(),
            });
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
