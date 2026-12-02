# ThinkingHub

一个单作者中文博客。访客可以直接阅读、搜索和按分类翻阅文章。作者在写作台编辑草稿、预览排版、上传照片、选择首页精选、发布和撤回文章。外观默认跟随系统，点击导航栏的月亮或太阳即可切换明暗，浏览器会记住选择。

## 在本机运行

安装 Node.js 22.12 或更新的 LTS 版本、npm 和稳定版 Rust。项目包含 npm 和 Cargo 的锁文件。

```sh
npm ci
npm start
```

浏览器打开[博客首页](http://localhost:3000/)即可阅读。新站第一次进入[写作台](http://localhost:3000/admin)时会自动打开[初始化页面](http://localhost:3000/admin/setup)。已有站点继续使用之前绑定的通行密钥。

首次绑定时点击「在本机创建通行密钥」，按系统提示保存。随后点击「使用本机通行密钥」，用 Touch ID 或设备解锁进入写作台。若密钥保存在手机或实体安全密钥上，选择「使用手机或安全密钥」。完成首次绑定后，初始化入口会转到登录页。

登录时若浏览器显示二维码，它正在提供跨设备验证。要在 Mac 上直接验证，请在「密码」App 或创建密钥时使用的密码管理器里，按站点域名查找通行密钥。本机开发时查找 `localhost`。使用 iCloud 钥匙串的设备可以通过同一 Apple 账户同步这把密钥。

开发时运行 `npm run dev` 可以同时启动 Rust 接口和支持热更新的 React 前端。默认开发入口为 [localhost:5174](http://localhost:5174/)。前端改动会自动更新，修改 Rust 后需重启该命令。

## 写作与发布

- 新建手记后，正文、标题、摘要、分类和封面会自动保存。也可以按 ⌘S 或 Ctrl+S 手动保存。
- 在单篇手记的「文章设置」中勾选「显示 AI 占比」，可拖动滑杆标注 0–100%。预览会显示当前占比，发布后读者可在阅读时长旁看到指示条。取消勾选并发布即可隐藏。
- 工具栏支持标题、粗体、斜体、下划线、列表、引用、代码块、链接、插图、撤销与重做。使用「预览」可查看当前草稿的阅读效果。
- 「发布文章」和「发布更新」会在一个事务内替换公开版本。编辑中的修改留在写作台。两个窗口同时编辑时，过期版本会收到冲突提示，可以下载当前草稿留存。
- 撤回会保留草稿。删除会清除文章的草稿与公开版本。
- 在写作台点击「编辑关于页」，可修改页面标题、简介、封面和富文本正文。修改会自动保存为草稿，点击「发布更新」后访客就能看到新版[关于页](http://localhost:3000/about)。
- 写作台的「主题管理」可以新增、改名和删除文章分类。改名会同步更新使用该分类的草稿和公开版本。删除被使用的分类时，可以把文章移入其他分类或「未分类」。删除初始默认分类后，新草稿会归入「未分类」。
- 新站从零篇文章开始。旧站升级时会清理六篇原始示例中仍保持出厂内容的记录。已编辑的手记、独立草稿和作者凭据会保留。

## 模块与配置

| 位置 | 职责 |
| --- | --- |
| `shared/journal.json` | 站名、介绍、初始分类、图库和署名、默认封面、输入上限和分页规则 |
| `shared/dev.json` | 开发服务地址与端口 |
| `frontend/src/pages/` | 首页、归档、文章阅读、关于和后台管理页面 |
| `frontend/src/editor/` | Tiptap 编辑器、扩展、格式工具栏、封面设置、预览及串行保存 |
| `frontend/src/components/` | 阅读组件、外观切换、搜索和 shadcn/ui 控件 |
| `frontend/src/lib/`、`frontend/src/styles/` | API 访问、路由、界面常量、设计令牌和主题样式 |
| `backend/http.rs`、`backend/auth.rs`、`backend/auth/` | 路由、会话、来源校验、一次性初始化与 WebAuthn 凭据验证和存储 |
| `backend/posts/` | HTTP 适配、分页查询和事务写入 |
| `backend/categories.rs` | 分类目录、写作台管理和文章分类迁移 |
| `backend/about.rs` | 关于页的初始内容、草稿、公开版本和版本冲突检查 |
| `backend/content.rs`、`backend/media.rs` | 富文本树校验和照片处理 |
| `backend/storage.rs`、`backend/config.rs` | SQLite 初始化、连接复用、并发限制和运行配置 |

站点资料编入前端和 Rust 服务，修改共享配置后需重新构建并重启。初始化后的分类保存在 SQLite，通过写作台修改后立即生效。

## 运行参数

| 环境变量 | 用途 |
| --- | --- |
| `BLOG_BIND` | Rust 监听地址，默认 `127.0.0.1:3000` |
| `BLOG_ORIGIN` | 浏览器访问的完整来源，例如 `https://blog.example.com` |
| `BLOG_DATA_DIR` | 持久化目录，默认 `data/`，保存数据库和上传的图片。公网域名首次绑定前也在此生成专属设置链接 |
| `BLOG_SETUP_CLIENT_IP` | 可直接在 `/admin` 完成首次绑定的作者设备出口 IP。仅在尚未绑定时使用 |
| `BLOG_SETUP_PROXY_IP` | 可选。填写应用在 TCP 连接上看到的受信反向代理 IP。该代理须覆盖 `X-Forwarded-For` 或在末尾追加它实际连接的客户端 IP |

## 部署与安全

生产环境运行 `npm ci && npm run build` 和 `cargo build --release --locked`。从包含 `dist/` 的工作目录启动 `target/release/thinkinghub`。首次上线使用一个空的持久化目录，以便为正式域名绑定通行密钥。用 HTTPS 反向代理转发至 Rust 的回环监听地址，并把 `BLOG_ORIGIN` 设置成实际域名。例如，反向代理上游为 `127.0.0.1:3000` 时，可按如下方式启动服务。

```sh
BLOG_ORIGIN=https://blog.example.com BLOG_DATA_DIR=/srv/thinkinghub/data ./target/release/thinkinghub
```

首次绑定前先确定正式域名。设置 `BLOG_SETUP_CLIENT_IP` 后，作者从该出口打开站点的 `/admin`，点击「在本机创建通行密钥」即可绑定。经过反向代理时同时设置 `BLOG_SETUP_PROXY_IP`，并确保应用能从 TCP 连接区分该代理与其他来访者。绑定成功后，作者可以从任何网络使用通行密钥登录。

未配置作者出口 IP 的公网部署沿用数据目录中的 `setup-url.txt`，该链接在绑定成功或服务重启时失效。本机开发直接访问 `localhost` 的写作台。

后台登录通过 WebAuthn 验证一次性挑战、站点来源、设备签名和用户验证标志。服务端保存凭据公钥，设备或密码管理器管理私钥。初始化和登录均有频率限制。登录会话有效期为 8 小时，Cookie 使用 HttpOnly 和 SameSite=Strict，HTTPS 下启用 Secure 和 HSTS。写操作校验来源。富文本按允许的节点和链接协议渲染，SQL 查询使用参数绑定。图片上传校验格式、像素、文件大小和解码并发，并重新编码照片。脚本仅从本站加载，弹窗使用每份页面独立的样式 nonce。

草稿和公开版本各自保留快照。列表读取预生成的摘要，按分类和日期使用索引分页。后台和编辑器按路由加载，带指纹的静态资源可长期缓存，并在构建时生成 Brotli 和 gzip 版本。Safari 使用适配安全区的布局、移动端字号和输入法组合期间延迟保存。

备份时停服复制整个数据目录，或用 SQLite 在线备份接口备份数据库并一并备份图片。恢复数据库后用绑定时的域名访问。若更换设备，可使用密码管理器中已同步的通行密钥。如果所有副本都已丢失，部署者可以停服并备份数据库，离线清空 `author_passkey` 表并重启，再按首次部署流程绑定新凭据。

## 验证

```sh
npm run build
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
npm audit
cargo audit
```

最后一个命令需要安装 RustSec 的 `cargo-audit`。六张内置照片的摄影师和原图链接收录在关于页的「照片来源」，标题字体许可证见 `frontend/public/fonts/OFL.txt`。
