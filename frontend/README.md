# Inkwell Next.js 前端

公开博客和后台使用同一个 Next.js App Router 应用。React 负责页面渲染和交互，Rust/Axum 负责内容、登录会话、权限、SQLite 和写入。界面使用 shadcn/ui CLI 导入的组件源码。

## 本地开发

使用独立数据目录启动 Rust，避免在预览里写入正式数据。已有数据库使用 `inkwell backup` 和 `inkwell restore` 复制到预览目录。

```sh
DATA_DIR=/tmp/inkwell-dev-data BIND_ADDR=127.0.0.1:38082 \
SITE_URL=http://127.0.0.1:38084 cargo run -- serve
```

新数据库会在 Rust 首次启动时创建管理员。已有数据库的公开地址来自保存的站点设置。

```sh
cd frontend
npm ci
INKWELL_API_ORIGIN=http://127.0.0.1:38082 npm run dev -- --hostname 127.0.0.1 --port 38084
```

生产模式预览使用以下命令。构建和启动时都传入相同的 Rust 地址，因为 Next.js 在构建时生成回退路由配置。

```sh
export INKWELL_API_ORIGIN=http://127.0.0.1:38082
npm run build
npm run start -- --hostname 127.0.0.1 --port 38084
```

## 从哪开始读代码

1. [文章路由](app/archives/[slug]/page.tsx)调用[文章服务端组件](components/article-page.tsx)。查看页面源代码，可以看到 Rust 返回的正文如何进入初始 HTML，以及 canonical 如何生成。
2. [后台访问统计](app/admin/content-analysis.tsx)在服务端读取聚合数据。[图表](app/admin/traffic/interactive.tsx)和[侧栏](components/admin-shell.tsx)在浏览器里处理交互。
3. [Rust API 客户端](lib/inkwell.ts)从服务端转发会话 Cookie。页面上的表单仍交给 Rust 作 CSRF、权限和数据校验。
4. [代理](proxy.ts)负责登录 Cookie、表单转发和公开文章访问计数。[路由配置](next.config.mjs)把 API、评论提交、订阅和附件交给 Rust。部分校验失败的提交仍会返回原先的 Rust 错误页。

## 验证与切换

- `npm run typecheck` 检查 TypeScript，`npm run build` 检查生产构建。
- 仓库根目录运行 `cargo test`，覆盖公开文章权限、后台数据和现有写入流程。
- 正式切换前用独立数据演练公开页面的 SSR、404 和 canonical，以及管理员登录、发布、上传、批注、Token 和回滚。正式环境的反向代理还需要核对真实客户端 IP、CSP 和缓存头。
- 默认 Docker Compose 将 Next.js 作为统一入口。生产部署和 Rust 页面回退见[安装与部署](../wiki/Installation.md#docker)。

也可以在仓库根目录运行 `docker compose -f compose.frontend-preview.yml up --build`。该配置使用独立数据卷，并把预览绑定到本机 38084 端口。

### 访问统计的客户端 IP

直连 Rust 时使用实际连接地址。Next.js 部署在可信反向代理后时，入口代理须用客户端地址覆盖传入的 `X-Forwarded-For`，并限制对 Next.js 和 Rust 内部端口的直接访问。完成这些配置后，为 Next.js 设置 `INKWELL_TRUST_PROXY_HEADERS=true`，同时为 Rust 设置 `TRUST_PROXY_HEADERS=true`。Next.js 默认不转发访问统计的 IP；未配置可信入口时，明细显示「未知」。IP 明细只对管理员显示，轮询清理超过 7 天的记录。

如果可信入口会覆盖 `X-Real-IP`，可另设 `INKWELL_TRUST_REAL_IP_HEADER=true`，让 Next.js 优先转发其中的有效 IP。此开关默认关闭。

### 全站流量

管理员在仪表盘 `/admin` 查看数据概览、内容分析、访问记录和统计设置。旧链接 `/admin/analytics` 转到 `/admin?tab=content`。编辑仅可查看内容分析。文章历史报表保持原口径，全站占比仅按同一时间范围内留存的访问明细计算。部署时先更新后端并运行迁移，再更新前端。全站 PV 从启用后开始记录，历史文章浏览不会重复导入。

- Next.js 入口记录首页、完整时间线、搜索、年月归档、公开标签、独立页面和文章的文档请求。忽略预加载、RSC、后台和已登录的内容管理人员。访问次数按请求计，无法证明读者读完文章。直接使用 Rust 回退界面时仅文章进入此报表。此功能不采集任意 404 或静态资源。
- 时区使用站点设置。单日按小时展示，跨日按天展示，最多选择 90 天。PV 独立长期汇总。UV、独立 IP、来源和地域只统计尚存的明细，删除明细也移除相关近期文章记录，不冲减历史 PV。原始 IP 至多展示 7 天，后台每小时清理一次。明细默认保留 30 天，可改为 1 至 90 天。缩短时立即清理。
- 默认使用站点随机盐将规范化 IP 与 UA 组合散列，估算 UV。缺少可信 IP 且无访客标识时不计 UV。独立 IP 按加盐地址摘要去重。摘要也属于可关联数据，会随明细一起删除。开启排除规则前应先确认可信代理配置。
- 可按网站隐私政策选择在 Next.js 容器设置 `INKWELL_VISITOR_COOKIE=true`，允许发放 30 天的第一方 HttpOnly Cookie，优先按该标识统计访客。此选项独立于后台写入开关，默认关闭。来自同一设备或网络的记录不能直接等同于同一个人。
- 离线地域解析使用 City MMDB。可设置后端 INKWELL_GEOIP_DB 为容器内绝对路径，否则依次寻找 DATA_DIR 下的 GeoLite2-City.mmdb 和 dbip-city-lite.mmdb。Docker 默认数据目录为 /app/data。请从 [MaxMind](https://dev.maxmind.com/geoip/) 或 [DB-IP City Lite](https://db-ip.com/db/download/ip-to-city-lite) 下载并解压，更新后重启后端。数据库不随镜像分发。[IP Geolocation by DB-IP](https://db-ip.com/)（CC BY 4.0）。
- 默认不外发 IP。管理员可在统计设置中开启在线补充。离线未命中（包括未装库）时，先查本站加盐摘要缓存，仍未命中则排队。后台通过 HTTPS 向 IPWho.is 发送公网 IP，5 秒超时，每个站点每天最多 900 次（UTC），成功缓存 30 天。关闭在线补充并保存将清空缓存和待处理队列，已写入的地域随明细保留。
- 来源仅保留域名或合规的 utm_source，不保存完整引荐地址和搜索参数。按来源域名归类的 AI 或搜索引擎流量只能反映实际传来的来源。日志包含 UA 和可能的原始 IP，CSV 最多导出当前筛选最新 5,000 条，请妥善保管。筛选条件会出现在后台 URL 中。
