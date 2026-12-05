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
docker compose -f compose.source.yml -f compose.offline.yml up -d --no-build --pull never --wait
```

部署目录需要包含对应提交的两个 Compose 文件，并沿用原来的 `.env`、数据目录和 Compose 项目名。如果之前通过 `-p` 指定过项目名，这次也使用相同的 `-p`。DockPanel 的反向代理继续使用 `INKWELL_PORT` 对应的本机端口。更新会重建容器，可能短暂中断服务。

### 用 DockPanel Git Deploy 部署 Actions 镜像

`release/git-deploy` 的根目录与 `frontend/` 各有一个只含 `FROM` 的生产 Dockerfile。两个 Git Deploy 分别使用这两个构建目录，Dockerfile 路径都填 `Dockerfile`，容器端口都填 `3000`。后端添加持久路径 `/app/data` 并设置 `SITE_URL`，前端绑定博客域名和 HTTPS。若面板启用自动检测，后端的 Pre-build Command 选 `cargo build --release`，前端选 `npm ci`。DockPanel 使用仓库自带的 Dockerfile 时，这两个值仅用于选择构建方式。

1. 从 **Package offline images** 下载目标源码提交及服务器架构对应的归档。在 GitHub Actions 的产物详情中取得该归档的 SHA-256。生产 Dockerfile 中的标签必须与源码提交一致。
2. 将归档上传到服务器。在含本次发布 Dockerfile 的检出目录中，运行 `bash scripts/import_git_deploy_images.sh /path/to/bundle.tar.gz SHA256`。脚本校验归档、两个镜像的版本和架构，再导入本机 Docker。服务器需要 Bash、Python 3、sha256sum 和 Docker。
3. 依次部署后端与前端。离线包的 Next.js 转发规则在 CI 中编译为 `http://inkwell:3000`。前端的运行时环境也应设置 `INKWELL_API_ORIGIN=http://inkwell:3000`。让两个容器加入同一个用户自定义网络，后端的网络别名须包含 `inkwell`。若使用独立 Git Deploy，容器重新创建后需要恢复该网络连接。
4. 经公网验证 `/healthz` 和首页。更新时先构建和验证新源码的镜像包，再将两个生产 Dockerfile 中的完整提交 SHA 一起更新，导入对应归档后触发部署。保留上一版镜像和数据备份供回退。

源码 Compose 和 Actions 通过 `Dockerfile.build` 编译应用。发布分支的默认 Dockerfile 只引用 `localhost/` 下的版本化镜像，缺包时部署失败，避免生产主机回退到源码编译。

### 从已有 Inkwell 部署升级

升级前先备份 `data/`。在生产服务器拉取新版本后，执行上面的启动命令。Compose 会用同一个数据目录启动 Rust，再把原先的入口交给 Next.js。确认首页、文章正文和 canonical、后台登录、上传及 MCP 均通过现有域名访问。由 Typecho 迁入数据请先按[迁移文档](Migration.md)完成导入。

如果需要临时回到 Rust 页面，先停止 Next.js，再把同一个端口交回 Rust：

```bash
docker compose stop frontend
docker compose -f compose.source.yml -f compose.rust-fallback.yml up -d --no-deps --wait inkwell
```

恢复 Next.js 时运行 `docker compose up -d --wait`。两种入口共用 SQLite、媒体和会话数据。

Linux bind mount 使用容器 UID 10001。如果目录权限不允许写入，可调整宿主机目录所有者，或使用 Docker named volume。不要为了绕过权限问题将 `data/` 改成全局可读写；应让目录归容器服务 UID 所有。

## PostgreSQL 与单机蓝绿发布

生产环境可以在 `.env` 里配置独立的 PostgreSQL 和蓝绿两套容器共用的上传目录：

```dotenv
DATABASE_URL=postgresql://inkwell:password@db.example.com/inkwell?sslmode=verify-full
INKWELL_DATA_DIR=/srv/inkwell/data
```

数据库账号须能在目标 schema 创建表、索引和函数。目录需要事先创建，由容器 UID 10001 读写。原有部署的 `uploads/` 应位于该目录下，两套容器看到同一份文件。用 `pg_dump` 和上传目录备份保护数据。跨服务器部署另外需要共享文件存储。

### 从 SQLite 迁移

首次切换数据库安排在维护窗口。停掉旧应用的写入和后台任务，用 `inkwell backup <新目录>` 保存 SQLite 和上传文件。用新版本的 `inkwell migrate` 将**备份副本**升级到当前 SQLite schema，保留原库用于切换前恢复。指定副本的 `DATABASE_URL` 和 `DATA_DIR`，避免迁移原库。

用新版本的 `inkwell migrate` 创建空 PostgreSQL schema，先不要启动目标应用。使用 `PGSERVICE` 或 `PGHOST`、`PGDATABASE`、`PGUSER` 等 libpq 配置连接同一个目标库，再执行：

```bash
python3 scripts/import_sqlite_to_postgres.py /path/to/upgraded-backup/inkwell.db
```

导入工具要求目标表为空。它在同一事务内复制记录、校验外键并重置主键序列。上传文件随备份迁至共享目录。首次切换后若目标库已接受新写入，恢复原 SQLite 之前需先处理这些新数据。

### 发布和切流

一次性配置 DockPanel 的 Nginx 站点。在现有代理 `location` 中保留代理头等配置，将原有 `proxy_pass` 那一行改为 `include /etc/nginx/inkwell-upstream.inc;`。把原指令写入该 include 文件。脚本支持原站端口 `3000`，蓝、绿槽分别使用 `3100` 和 `3101`。确保 DockPanel 后续保存站点配置时仍会使用这条 include。先执行 `nginx -t` 验证这次配置改动，再重载 Nginx。

解包对应提交的镜像后，从固定的部署目录运行以下命令。需要 Docker、Python 3、curl、flock 和重载 Nginx 的 sudo 权限。

```bash
docker image load --input /path/to/inkwell-image-bundle.tar.gz
scripts/deploy_blue_green.sh migrate blue <完整提交SHA>
scripts/deploy_blue_green.sh stage blue <完整提交SHA>
scripts/deploy_blue_green.sh switch blue
```

后续在未接流量的槽部署新版本，每次先显式迁移、再启动和切流。数据库结构变更要兼容当前线上版本，删除或重命名字段应在旧版本及其回滚窗口结束后另行发布。阶段启动会验证健康端点和首页。切流后检查公网首页、登录、上传和 MCP。蓝绿槽已经运行时，可以再次 `switch` 切回上一槽。确认放弃该次回滚窗口后，执行 `scripts/deploy_blue_green.sh retire <旧槽>` 清理旧容器，脚本会阻止清理仍接流量或尚未排空的槽。首次切换前的旧 Compose 实例需要单独停用。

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
| `DATABASE_URL` | `sqlite://<DATA_DIR>/inkwell.db` | 支持 SQLite 和 PostgreSQL；默认复用已有的 `typecho.db` |
| `INKWELL_AUTO_MIGRATE` | `true` | 蓝绿 PostgreSQL 部署设为 `false`，改用 `inkwell migrate` 显式迁移 |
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
