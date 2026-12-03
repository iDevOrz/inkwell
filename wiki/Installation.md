# 安装与部署

## 本地运行

```bash
cp .env.example .env
```

首次运行建议在 `.env` 中设置 `ADMIN_PASSWORD`。未设置时，Inkwell 会生成随机密码并打印到启动日志。启动：

```bash
cargo run -- serve
```

这条命令启动 Rust API 和备用页面，默认地址为 <http://127.0.0.1:3000>。开发 Next.js 页面见[前端说明](../frontend/README.md)。

## Docker

```bash
cp .env.example .env
```

至少填写强密码 `ADMIN_PASSWORD`。公网部署时设置外部 HTTPS 地址，例如 `SITE_URL=https://example.com`。`MCP_TOKEN` 可留空，之后可从后台创建独立 Token。

```bash
docker compose up -d --build --wait
```

Compose 配置要求提供 `ADMIN_PASSWORD`，不会使用固定的管理员密码。数据保存在本地 `data/`，该目录已加入 `.gitignore`。Unix 系统启动时会将数据目录和媒体根目录权限收紧为仅服务账号可访问（`0700`）。
镜像内置健康检查：`inkwell healthcheck` 请求 `/healthz`（数据库可用时返回 200，否则 503），Docker 和 Compose 据此标记容器健康状态。也可以把反向代理或监控指向 `GET /healthz`。

默认入口为 <http://127.0.0.1:3000>，由 Next.js 渲染公开站点和后台。Rust API 在 Compose 网络内运行，Next.js 经同一入口转发 MCP、媒体、订阅和表单。HTTPS 反向代理继续指向宿主机的这个端口。可用 `INKWELL_PORT` 修改监听端口。

### 从离线镜像包部署

GitHub Actions 的 **Package offline images** 会构建同一提交的 Rust 和 Next.js 镜像。
根据服务器上的 `uname -m` 选择下载包，`x86_64` 对应 `linux-amd64`，`aarch64` 对应 `linux-arm64`。
将下载的归档通过 SCP 上传到服务器，再从原有 Compose 项目目录执行：

```bash
export INKWELL_IMAGE_TAG=镜像包文件名中的完整提交SHA
docker image load --input /path/to/inkwell-image-bundle.tar.gz
docker compose -f docker-compose.yml -f compose.offline.yml up -d --no-build --pull never --wait
```

部署目录需要包含对应提交的两个 Compose 文件，并沿用原来的 `.env`、数据目录和 Compose 项目名。如果之前通过 `-p` 指定过项目名，这次也使用相同的 `-p`。DockPanel 的反向代理继续使用 `INKWELL_PORT` 对应的本机端口。更新会重建容器，可能短暂中断服务。

### 从已有 Inkwell 部署升级

升级前先备份 `data/`。在生产服务器拉取新版本后，执行上面的启动命令。Compose 会用同一个数据目录启动 Rust，再把原先的入口交给 Next.js。确认首页、文章正文和 canonical、后台登录、上传及 MCP 均通过现有域名访问。由 Typecho 迁入数据请先按[迁移文档](Migration.md)完成导入。

如果需要临时回到 Rust 页面，先停止 Next.js，再把同一个端口交回 Rust：

```bash
docker compose stop frontend
docker compose -f docker-compose.yml -f compose.rust-fallback.yml up -d --no-deps --wait inkwell
```

恢复 Next.js 时运行 `docker compose up -d --wait`。两种入口共用 SQLite、媒体和会话数据。

Linux bind mount 使用容器 UID 10001。如果目录权限不允许写入，可调整宿主机目录所有者，或使用 Docker named volume。不要为了绕过权限问题将 `data/` 改成全局可读写；应让目录归容器服务 UID 所有。

## 反向代理与代理头

将 `SITE_URL` 设为浏览器访问的外部地址。HTTPS 部署时使用 `https://`，Inkwell 会据此默认启用 Secure Cookie。

默认**不信任**请求中的 `X-Forwarded-For` 和 `X-Real-IP`。只有当应用端口无法被外部直接访问，且反向代理会覆盖这些头时，才设置：

```text
TRUST_PROXY_HEADERS=true
```

使用 Next.js 入口时，同时设置 `INKWELL_TRUST_PROXY_HEADERS=true`，由 Next.js 将入口代理覆盖后的 IP 转发给 Rust 的文章统计接口。

启用后，Inkwell 取 `X-Forwarded-For` 的**最后一项**（即紧挨着应用的那层代理追加的地址），没有时再用 `X-Real-IP`。这要求应用前面只有一层代理；多层代理时，最外层之后的每一层都要覆盖而不是追加该头。

不要在应用端口仍可直接访问时启用此选项。

## 环境变量

| 变量 | 默认值 | 说明 |
|---|---|---|
| `BIND_ADDR` | `127.0.0.1:3000` | 监听地址；Docker 镜像内为 `0.0.0.0:3000` |
| `DATA_DIR` | `./data` | SQLite 数据库和上传文件目录 |
| `DATABASE_URL` | `sqlite://<DATA_DIR>/inkwell.db` | 数据库连接串；旧版本留下的 `typecho.db` 会继续被使用 |
| `SITE_URL` | `http://127.0.0.1:3000` | 对外站点地址 |
| `ADMIN_USER` | `admin` | 首次启动创建的用户名 |
| `ADMIN_PASSWORD` | 随机生成 | 首次启动的管理员密码 |
| `MCP_TOKEN` | 空 | 可选的部署级 HTTP MCP token |
| `MCP_TOKEN_SCOPES` | `read,write,review` | 部署级 MCP token 权限；可选 read、write、publish、review、admin，写错会导致启动失败 |
| `COOKIE_SECURE` | 根据 `SITE_URL` 自动判断 | 强制 Secure Cookie |
| `TRUST_PROXY_HEADERS` | `false` | 是否信任反向代理 IP 头 |
| `SESSION_DAYS` | `14` | 登录有效期（天），取值 1–365 |
| `MAX_UPLOAD_BYTES` | `10485760` | 单个上传文件的大小上限；不是整数时启动失败 |
| `RUST_LOG` | `inkwell=info,tower_http=info` | 日志级别 |

站点标题、简介、时区、评论设置和每页数量在 `/admin/settings` 管理。

## 备份

停止服务后，可备份整个 `data/` 目录。也可以使用 SQLite 在线备份：

```bash
sqlite3 data/inkwell.db ".backup 'data/backup.db'"
```
