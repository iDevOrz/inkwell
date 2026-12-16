# 从 Git Deploy 迁移至 ACR 和 Compose

适用于单机 amd64、现有 SQLite 数据库和两个 DockPanel 容器。更新时会短暂中断。
保留 DockPanel 站点、证书、旧容器、原有本地镜像和 Git Deploy 配置。不要删除面板中的应用或数据目录。
合并代码不会自动选择新模式。切换前必须确认旧站健康、外部备份可恢复、旧应用能打开迁移后的数据库。

## 发布

保留 GitHub Variables 中的 INKWELL_AUTODEPLOY=true、ACR_REGISTRY（公网域名）和
ACR_NAMESPACE，Secrets 使用 ACR_USERNAME、ACR_PASSWORD。关闭面板直接 push 触发，
停用旧 inkwell-deploy.timer 并等待旧服务退出，确保没有部署进行中。确认旧容器重启策略为
unless-stopped，避免重启后争抢端口。保存旧发布分支 SHA 和对应的 localhost 镜像。

设置 INKWELL_COMPOSE_ACR=true 后，下一次 main push 通过 CI 才会发布新版本。
此模式暂停更新 release/git-deploy。两个完整 SHA 镜像都推送后，Actions 最后更新
inkwell-backend:production-pair。该标签包含版本、镜像清单摘要 和 /release 下的部署文件，不能当成后端运行。
ECS 只轮询 ACR。手动 workflow_dispatch 只打包，不能发布。
如遇不兼容数据库迁移，先停定时器并单独安排维护。

## 首次安装与预演

也可从 production-pair 镜像通过 docker create 和 docker cp 取出 /release 下的文件。逐个核对已审核提交的 SHA256 后再安装，定时器不会自动更新这些文件。

以 root 登录同地域 ACR VPC 域名，使用尽量小的拉取权限。在已审核的仓库根目录安装。

```sh
install -d -m 0700 /etc/inkwell-acr
install -m 0600 deploy/acr_update.py compose.production.yml /etc/inkwell-acr/
install -m 0644 deploy/inkwell-acr.{service,timer} /etc/systemd/system/
systemctl daemon-reload
```

创建 root 专用的 /etc/inkwell-acr/config（0600，systemd EnvironmentFile 格式）。
依据当前实例逐项核对，特别是数据绝对路径、端口、管理员和 MCP 设置。
确保入口覆盖真实 IP 请求头，两个端口仅在本机监听，私网使用 Compose 的 inkwell 服务名。
不要设置 DATABASE_URL。原有 dbip-city-lite.mmdb 跟随 /app/data 挂载。

```ini
REGISTRY_PREFIX=实例VPC域名/命名空间
SITE_URL=https://blog.example.com
INKWELL_DATA_DIR=/var/lib/dockpanel/git-data/inkwell-backend/app/data
BACKEND_PORT=7000
INKWELL_PORT=35889
ADMIN_USER=admin
# 已有 SQLite 账号无需设置 ADMIN_PASSWORD，保留已有密码哈希
TRUST_PROXY_HEADERS=true
INKWELL_TRUST_PROXY_HEADERS=true
INKWELL_TRUST_REAL_IP_HEADER=true
STAGE_ONLY=1
```

执行 systemctl start inkwell-acr.service 后查看 journalctl -u inkwell-acr.service。
预演只准备镜像，不更新容器。确认 Verified 后将 FIRST_SWITCH 设为该完整 SHA，
STAGE_ONLY 改为 0，手动再启动一次服务。切换前会在临时副本上运行迁移。此后如果发现迁移版本变化，需先复核回退兼容性并设置 MIGRATION_SHA 为目标完整提交号，完成后移除。旧版 SQLx 可能拒绝新增迁移，须预备兼容该数据库的回退镜像。首次切换会停止原容器，保留其配置。
核对首页、管理后台、文章、访客 IP、MMDB、上传和重启策略，删除 FIRST_SWITCH，
最后执行 systemctl enable --now inkwell-acr.timer。每次结束约十分钟后再次检查。
此后应用镜像自动更新，Compose 文件及部署程序变更仍需审核后重新安装。

## 失败和回退

状态目录为 /var/lib/inkwell-acr。切换前使用 SQLite backup API 并校验，
成功后保留最近五份本机备份以及当前和上一版受管镜像。不会清理整个 Docker 缓存。
资源门槛仅在拉取和切换前检查，不能限制 Docker 解包时的内存峰值。

首次切换前如旧容器不兼容新迁移，必须设置 FIRST_FALLBACK 为兼容版本的完整 SHA，预先准备两个 localhost 镜像。脚本会在迁移后的副本上检查回退镜像。首次失败且旧容器均已停止时将用 Compose 启动该版本，成功上线后移除 FIRST_FALLBACK。未设置时首次失败会尝试关闭 Compose 并恢复旧容器，以后失败则尝试启动上一对镜像。
中断或失败留下 pending，禁止自动重试。备份不自动覆盖数据库，以免丢失新写入。
先停定时器，等待执行结束，查看日志、current、previous、pending 和实际运行镜像。
检查数据库兼容性和服务健康后再归档 pending。修复发布版本后再恢复定时器。

旧容器不兼容迁移时，先核实冻结的 release/git-deploy 对应兼容版本，使用面板按该分支重新创建服务并恢复私网别名，不能直接启动旧容器。下面的命令仅适用于旧容器已兼容的情况。

手动退回 Git Deploy 时先停用新定时器并等待服务退出，确认数据库兼容且旧容器可用。
下列命令要求与服务相同的环境变量和当前完整 VERSION，不能直接用 shell 执行配置文件。
如需让 systemd 读取配置，可用下列方式。确认 Compose 已停止才启动原容器。

```sh
systemd-run --wait --collect -p EnvironmentFile=/etc/inkwell-acr/config \
  --setenv="VERSION=$(cut -d' ' -f1 /var/lib/inkwell-acr/current)" \
  docker compose --env-file /dev/null -p inkwell-acr -f /etc/inkwell-acr/compose.production.yml down &&
docker start dockpanel-git-inkwell-backend dockpanel-git-inkwell-frontend
```

验证站点后归档状态目录。要恢复原发布流程，取消 INKWELL_COMPOSE_ACR，
再按 [Git Deploy 说明](README.md) 预演。任何时候仅启用一个定时器。
