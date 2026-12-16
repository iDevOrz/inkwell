# Inkwell · DockPanel 发布

另见 [ACR 与 Compose 迁移及回退](ACR.md)。两种模式互斥。

默认关闭。生产环境为单机 amd64，后端使用持久化 SQLite。切换容器可能短暂中断访问。发布脚本保留本地镜像入口，原来的手动离线发布仍可使用。

## 首次配置

1. 默认使用 GHCR，Actions 使用内置 GITHUB_TOKEN 发布到 ghcr.io/idevorz。服务器登录只需读包权限，先确认账号的包可见性和存储配额。也可在 ACR 个人版或企业版准备私有仓库 `inkwell-backend`、`inkwell-frontend`。GitHub 仓库变量 `ACR_REGISTRY` 填公网主机名，`ACR_NAMESPACE` 填命名空间。Secrets `ACR_USERNAME` 和 `ACR_PASSWORD` 使用仅可推送这两个仓库的凭据。镜像 ID 和提交号会出现在公开发布分支，凭据不会写入分支。
2. 两个 DockPanel Git Deploy 都指向 `release/git-deploy`，路径分别是根目录和 frontend。关闭直接 push 自动触发，避免镜像到达前启动构建。保留数据挂载、回环端口、私网 inkwell-private 和后端别名 inkwell。先验证重建会保留这些设置。入口须覆盖 X-Real-IP，后端只接受可信来源。后端配置 TRUST_PROXY_HEADERS=true，前端配置 INKWELL_TRUST_PROXY_HEADERS=true 和 INKWELL_TRUST_REAL_IP_HEADER=true。
3. ECS 上用只读账号登录 GHCR 或 ACR 内网端点。创建仅 root 可访问的 /etc/inkwell-deploy，config 按下面格式填写。backend.curl 和 frontend.curl 各写一行 `url = "对应部署的 HTTPS Webhook URL"`，文件权限 0600。禁止把 URL 提交到 Git。每个 URL 必须只触发对应的部署。若面板不支持独立触发或无法保留私网别名，请保持预演模式。
4. 将 dockpanel-update.sh 安装为 /usr/local/sbin/inkwell-deploy (0755)，两个 unit 安装到 /etc/systemd/system 后执行 systemctl daemon-reload。脚本依赖 Bash、Python 3、Docker、curl、flock 和 Linux PSI。根用户运行。使用系统已有的 Docker 配置，不要将推送密钥放在服务器。
5. GitHub 变量 INKWELL_AUTODEPLOY=true 打开 CI 成功后的打包发布。首次在 main push 通过 CI 后，执行 systemctl start inkwell-deploy.service，再检查 journalctl -u inkwell-deploy.service。只在镜像校验通过后，将 STAGE_ONLY 改为 0，手动执行一次服务并检查两个部署的版本、首页、统计和数据。确认后再 systemctl enable --now inkwell-deploy.timer。

```ini
REGISTRY_PREFIX=ghcr.io/idevorz
BLOG_URL=https://blog.devorz.com
STAGE_ONLY=1
```

## 失败处理

通过 GitHub REST API 每 10 分钟检查一次公开仓库，镜像按服务串行拉取。内存不足 384 MiB、1 分钟负载达到 2、磁盘剩余不足 6 GiB 或 I/O 压力过大时暂停。systemd 资源限制只作用于脚本及其子进程，Docker 守护进程的实际传输和解包不受此限制。

切换失败时 /var/lib/inkwell-deploy/pending 会阻断下一次部署。停止 timer，检查 DockPanel 日志、私网、挂载和数据库兼容性。按需在面板回滚到上一可用版本，确保两个容器和数据都正常后再归档 pending 并恢复 timer。没有自动回滚数据库，涉及迁移的版本应先备份。定期检查 Docker 磁盘占用，保留回滚镜像。手动更新时先停止 timer 并等待服务结束。
