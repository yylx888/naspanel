import type { AppDef, BackupRecord, Instance, TunnelChannel } from '@/types'

export const CATEGORIES = [
  '全部',
  '影音',
  '下载',
  '相册',
  '安全',
  '同步',
  '监控',
  '开发',
  '自动化',
  '工具',
]

export const APPS: AppDef[] = [
  {
    key: 'jellyfin',
    name: 'Jellyfin',
    category: '影音',
    summary: '开源媒体服务器，免费替代 Emby，支持硬解与多端播放。',
    tier: 'base',
    version: '10.10.3',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 8096, host: 8096, protocol: 'http' }],
    env: [
      { key: 'PUID', label: '运行用户 ID', value: 'auto' },
      { key: 'TZ', label: '时区', value: 'Asia/Shanghai' },
    ],
    requirements: { memMb: 1024, diskGb: 1 },
    iconText: 'JF',
    color: '#8b5cf6',
  },
  {
    key: 'qbittorrent',
    name: 'qBittorrent',
    category: '下载',
    summary: '轻量 BT/PT 下载器，带 Web 界面，可接入影视套件。',
    tier: 'base',
    version: '4.6.7',
    arch: ['amd64', 'arm64'],
    ports: [
      { name: 'webui', container: 8080, host: 8080, protocol: 'http' },
      { name: 'torrent-tcp', container: 6881, host: 6881, protocol: 'tcp' },
    ],
    env: [
      { key: 'PUID', label: '运行用户 ID', value: 'auto' },
      { key: 'TZ', label: '时区', value: 'Asia/Shanghai' },
      { key: 'WEBUI_PORT', label: 'Web 端口', value: '8080' },
    ],
    requirements: { memMb: 256, diskGb: 1 },
    iconText: 'qB',
    color: '#2f6bff',
  },
  {
    key: 'immich',
    name: 'Immich',
    category: '相册',
    summary: '自建相册，人脸识别与手机自动备份，替代 iCloud 照片。',
    tier: 'base',
    version: '1.119.0',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 2283, host: 2283, protocol: 'http' }],
    env: [
      { key: 'TZ', label: '时区', value: 'Asia/Shanghai' },
      { key: 'DB_PASSWORD', label: '数据库密码', value: 'auto', secret: true },
    ],
    requirements: { memMb: 2048, diskGb: 10 },
    iconText: 'IM',
    color: '#f59e0b',
  },
  {
    key: 'vaultwarden',
    name: 'Vaultwarden',
    category: '安全',
    summary: '兼容 Bitwarden 的密码管理器，全端同步，数据在自己手里。',
    tier: 'base',
    version: '1.32.4',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 80, host: 8180, protocol: 'http', path: '/admin' }],
    env: [{ key: 'SIGNUPS_ALLOWED', label: '允许注册', value: 'false' }],
    requirements: { memMb: 256, diskGb: 1 },
    iconText: 'VW',
    color: '#0ea5e9',
  },
  {
    key: 'memos',
    name: 'Memos',
    category: '同步',
    summary: '轻量自托管备忘录，手机和电脑随手记，支持标签与分享。',
    tier: 'base',
    version: '0.22.4',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 5230, host: 5230, protocol: 'http' }],
    env: [{ key: 'TZ', label: '时区', value: 'Asia/Shanghai' }],
    requirements: { memMb: 128, diskGb: 1 },
    iconText: 'ME',
    color: '#14b8a6',
  },
  {
    key: 'kopia',
    name: 'Kopia',
    category: '备份',
    summary: '快照式备份，支持本地目录、NAS、云存储，自带网页管理。',
    tier: 'plus',
    version: '0.17.3',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 51515, host: 51515, protocol: 'http' }],
    env: [{ key: 'KOPIA_PASSWORD', label: '仓库密码', value: 'auto', secret: true }],
    requirements: { memMb: 256, diskGb: 2 },
    iconText: 'KO',
    color: '#0891b2',
  },
  {
    key: 'syncthing',
    name: 'Syncthing',
    category: '同步',
    summary: '点对点文件同步，不经过第三方服务器。',
    tier: 'base',
    version: '1.28.1',
    arch: ['amd64', 'arm64'],
    ports: [
      { name: 'webui', container: 8384, host: 8384, protocol: 'http' },
      { name: 'sync', container: 22000, host: 22000, protocol: 'tcp' },
    ],
    env: [{ key: 'PUID', label: '运行用户 ID', value: 'auto' }],
    requirements: { memMb: 256, diskGb: 1 },
    iconText: 'SY',
    color: '#0891b2',
  },
  {
    key: 'navidrome',
    name: 'Navidrome',
    category: '影音',
    summary: '自建音乐库，支持 Subsonic 协议，手机上直接听。',
    tier: 'base',
    version: '0.53.3',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 4533, host: 4533, protocol: 'http' }],
    env: [{ key: 'TZ', label: '时区', value: 'Asia/Shanghai' }],
    requirements: { memMb: 256, diskGb: 1 },
    iconText: 'NV',
    color: '#f97316',
  },
  {
    key: 'uptime-kuma',
    name: 'Uptime Kuma',
    category: '监控',
    summary: '网站与端口可用性监控，异常时推送到微信/邮件。',
    tier: 'base',
    version: '1.23.16',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 3001, host: 3001, protocol: 'http' }],
    env: [{ key: 'TZ', label: '时区', value: 'Asia/Shanghai' }],
    requirements: { memMb: 256, diskGb: 1 },
    iconText: 'UK',
    color: '#22c55e',
  },
  {
    key: 'filebrowser',
    name: 'FileBrowser',
    category: '工具',
    summary: '浏览器里管理 NAS 文件，替代难用的自带文件站。',
    tier: 'base',
    version: '2.31.2',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 80, host: 8082, protocol: 'http' }],
    env: [{ key: 'PUID', label: '运行用户 ID', value: 'auto' }],
    requirements: { memMb: 128, diskGb: 1 },
    iconText: 'FB',
    color: '#6366f1',
  },
  {
    key: 'caddy',
    name: 'Caddy',
    category: '工具',
    summary: '自动 HTTPS 反向代理，给内网应用加域名和证书。',
    tier: 'base',
    version: '2.8.4',
    arch: ['amd64', 'arm64'],
    ports: [
      { name: 'http', container: 80, host: 8088, protocol: 'http' },
      { name: 'https', container: 443, host: 8443, protocol: 'tcp' },
    ],
    env: [{ key: 'TZ', label: '时区', value: 'Asia/Shanghai' }],
    requirements: { memMb: 128, diskGb: 1 },
    iconText: 'CD',
    color: '#16a34a',
  },
  {
    key: 'emby',
    name: 'Emby',
    category: '影音',
    summary: '商业媒体服务器，需自备 Emby Premiere 授权才能硬解。',
    tier: 'base',
    version: '4.8.11',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 8096, host: 8097, protocol: 'http' }],
    env: [
      { key: 'PUID', label: '运行用户 ID', value: 'auto' },
      { key: 'TZ', label: '时区', value: 'Asia/Shanghai' },
    ],
    requirements: { memMb: 1024, diskGb: 1 },
    iconText: 'EM',
    color: '#52b54b',
  },
  {
    key: 'code-server',
    name: 'code-server',
    category: '开发',
    summary: '浏览器里的 VS Code，在 NAS 上写代码或改配置。',
    tier: 'base',
    version: '4.95.3',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 8080, host: 8443, protocol: 'http' }],
    env: [
      { key: 'PUID', label: '运行用户 ID', value: 'auto' },
      { key: 'PASSWORD', label: '访问密码', value: 'auto', secret: true },
    ],
    requirements: { memMb: 1024, diskGb: 2 },
    iconText: 'CS',
    color: '#3b82f6',
  },
  {
    key: 'moviepilot',
    name: 'MoviePilot',
    category: '影音',
    summary: '订阅、自动下载、重命名与刮削，影视一条龙的中枢。',
    tier: 'plus',
    version: '2.6.1',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 3001, host: 3000, protocol: 'http' }],
    env: [
      { key: 'TZ', label: '时区', value: 'Asia/Shanghai' },
      { key: 'PUID', label: '运行用户 ID', value: 'auto' },
    ],
    requirements: { memMb: 1024, diskGb: 2 },
    iconText: 'MP',
    color: '#a855f7',
  },
  {
    key: 'n8n',
    name: 'n8n',
    category: '自动化',
    summary: '可视化自动化工作流，把 NAS 上的服务串起来。',
    tier: 'plus',
    version: '1.68.0',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 5678, host: 5678, protocol: 'http' }],
    env: [{ key: 'TZ', label: '时区', value: 'Asia/Shanghai' }],
    requirements: { memMb: 1024, diskGb: 2 },
    iconText: 'n8',
    color: '#ef4444',
  },
  {
    key: 'gitea',
    name: 'Gitea',
    category: '开发',
    summary: '自建 Git 代码仓库，轻量、够快，可替代私有 GitHub。',
    tier: 'plus',
    version: '1.22.6',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 3000, host: 3002, protocol: 'http' }],
    env: [{ key: 'TZ', label: '时区', value: 'Asia/Shanghai' }],
    requirements: { memMb: 512, diskGb: 2 },
    iconText: 'GT',
    color: '#609926',
  },
  {
    key: 'home-assistant',
    name: 'Home Assistant',
    category: '自动化',
    summary: '智能家居中枢，把家里的灯、传感器、音箱接到一起。',
    tier: 'plus',
    version: '2024.11.2',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 8123, host: 8123, protocol: 'http' }],
    env: [{ key: 'TZ', label: '时区', value: 'Asia/Shanghai' }],
    requirements: { memMb: 1024, diskGb: 2 },
    iconText: 'HA',
    color: '#41bdf5',
  },
  {
    key: 'frigate',
    name: 'Frigate',
    category: '监控',
    summary: '摄像头录像与 AI 人物识别，需配合支持硬解的设备。',
    tier: 'plus',
    version: '0.14.1',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 5000, host: 5000, protocol: 'http' }],
    env: [{ key: 'TZ', label: '时区', value: 'Asia/Shanghai' }],
    requirements: { memMb: 2048, diskGb: 20 },
    iconText: 'FG',
    color: '#4f46e5',
  },
  {
    key: 'grafana',
    name: 'Grafana',
    category: '监控',
    summary: '可视化看板，看 NAS 的 CPU、内存、磁盘与业务指标。',
    tier: 'plus',
    version: '11.3.0',
    arch: ['amd64', 'arm64'],
    ports: [{ name: 'webui', container: 3000, host: 3003, protocol: 'http' }],
    env: [{ key: 'TZ', label: '时区', value: 'Asia/Shanghai' }],
    requirements: { memMb: 512, diskGb: 2 },
    iconText: 'GF',
    color: '#f46800',
  },
]

export const INSTANCES: Instance[] = [
  {
    id: 'inst-jellyfin',
    appKey: 'jellyfin',
    name: 'Jellyfin',
    state: 'running',
    hostPort: 8096,
    path: '/data/docker/jellyfin',
    memMb: 486,
    cpu: 2.1,
    uptime: '3 天 4 小时',
    version: '10.10.3',
    latestVersion: '10.11.0',
    url: 'http://nas.local:8096',
  },
  {
    id: 'inst-qbittorrent',
    appKey: 'qbittorrent',
    name: 'qBittorrent',
    state: 'running',
    hostPort: 8080,
    path: '/data/docker/qbittorrent',
    memMb: 132,
    cpu: 0.4,
    uptime: '12 天 2 小时',
    version: '4.6.7',
    latestVersion: '5.0.1',
    url: 'http://nas.local:8080',
  },
  {
    id: 'inst-immich',
    appKey: 'immich',
    name: 'Immich',
    state: 'running',
    hostPort: 2283,
    path: '/data/docker/immich',
    memMb: 1420,
    cpu: 5.8,
    uptime: '12 天 2 小时',
    version: '1.119.0',
    url: 'http://nas.local:2283',
  },
  {
    id: 'inst-uptime-kuma',
    appKey: 'uptime-kuma',
    name: 'Uptime Kuma',
    state: 'stopped',
    hostPort: 3001,
    path: '/data/docker/uptime-kuma',
    memMb: 0,
    cpu: 0,
    uptime: '已停止 2 天',
    version: '1.23.16',
    url: 'http://nas.local:3001',
  },
  {
    id: 'inst-n8n',
    appKey: 'n8n',
    name: 'n8n',
    state: 'error',
    hostPort: 5678,
    path: '/data/docker/n8n',
    memMb: 0,
    cpu: 0,
    uptime: '启动失败',
    version: '1.68.0',
    latestVersion: '1.70.2',
    url: 'http://nas.local:5678',
  },
]

export const CHANNELS: TunnelChannel[] = [
  {
    id: 'ch-1',
    appName: 'Jellyfin',
    mode: 'tcp',
    localPort: 8096,
    remotePort: 12081,
    status: 'online',
  },
  {
    id: 'ch-2',
    appName: 'Immich',
    mode: 'http',
    localPort: 2283,
    domain: 'immich.example.com',
    status: 'online',
  },
  {
    id: 'ch-3',
    appName: 'qBittorrent',
    mode: 'tcp',
    localPort: 8080,
    remotePort: 12082,
    status: 'offline',
  },
]

export const BACKUPS: BackupRecord[] = [
  {
    id: 'bk-1',
    name: 'naspanel-20261130-0210',
    kind: 'data',
    size: '842 MB',
    createdAt: '2026-11-30 02:10',
    contents: ['compose 与参数快照 ×5', '容器数据卷 ×5', 'sha256 校验文件'],
    status: 'ok',
  },
  {
    id: 'bk-2',
    name: 'naspanel-20261123-0210',
    kind: 'config',
    size: '18 MB',
    createdAt: '2026-11-23 02:10',
    contents: ['compose 与参数快照 ×5', '环境变量（已脱敏）'],
    status: 'ok',
  },
]

export const DOCS: Record<string, string> = {
  frp: `## 内网穿透要准备什么

穿透需要一台**你自己的云服务器**（1 核 1G 就够），以及（可选）一个你自己的域名。
我们不出售服务器和域名，也不代办备案，只负责把配置写对。

## 第一步：填服务器

「我的应用 → 内网穿透 → 云服务器」里填 IP、SSH 端口、账号、密码，
软件会检测这台机器上有没有 frps（frp 的服务端），没有就一键装好。

## 第二步：开安全组

云厂商控制台（阿里云/腾讯云/华为云）里放行 **7000** 与通道端口段
（默认 10000-19999）。这一步必须手动做，软件改不了云控制台。

## 第三步：加通道

- **TCP 方式**（推荐）：填一个远端端口，访问地址是 \`http://服务器IP:远端端口\`。
  不需要域名，不需要备案，绝大多数场景够用。
- **域名方式**：把 \`app你的域名\` 解析到服务器，软件自动签 HTTPS 证书。
  境内服务器用域名对外，需要先完成备案，否则 80/443 会被拦。

## 常见问题

**通道显示在线但打不开？** 先测安全组，再确认应用本身在局域网内能打开。
**和已有 frp 冲突？** 软件会先探测机器上已有的 frp，默认另起独立容器，
不会抢 7000 端口，也不会改你原来的配置。`,
  naming: `## 目录结构

\`\`\`
/media/movies/            电影
/media/tv/                剧集
/downloads/completed/     下载完成（与 media 同一块盘才能硬链接）
\`\`\`

## 电影命名

\`\`\`
片名 (年份)/片名 (年份) - 分辨率.mkv
示例：流浪地球 (2019)/流浪地球 (2019) - 1080p.mkv
\`\`\`

## 剧集命名

\`\`\`
剧名 (年份)/Season 01/剧名 - S01E01 - 分集标题.mkv
示例：三体 (2023)/Season 01/三体 - S01E01 - 红岸.mkv
\`\`\`

## 为什么必须这样

Emby / Jellyfin / MoviePilot 都按这套规则识别年份、季、集。
文件夹层级少一层、季号写成 \`S1\`、标题里带广告词，都会刮错或刮不到。

## 刮削设置

1. 媒体库语言选「中文」
2. 优先使用 TMDB 中文数据
3. 电影和剧集**分开建库**，不要放在同一个库里

## 常见问题

**海报是英文？** 库里语言没改，或者 TMDB 没有中文条目。
**少了几集？** 文件名里缺 \`S01E01\` 这种标记，补上再重新扫描。`,
  hwdecode: `## 先看你的机器有没有核显

- Intel 核显（N100 / N305 / J4125 等）：支持，最好用
- AMD 核显：支持，走 VAAPI
- ARM 机型（部分入门 NAS）：多数不支持硬解，建议直接播放不转码

软件在「测试连接」时就会告诉你有没有 \`/dev/dri\`，有就是支持。

## 开启方式（Jellyfin）

1. 控制台 → 播放 → 转码
2. 硬件加速选 **Intel QuickSync（QSV）** 或 **VAAPI**
3. 勾选「启用硬件解码」，编码器选 \`H.264 (QSV)\`

## 开启方式（Emby）

同样在「转码」页选 QSV/VAAPI。注意 Emby 的硬解需要
**Emby Premiere 授权**，自备。

## 没有核显怎么办

不要开转码。在客户端里选「直接播放」，让电视或手机自己解码，
反而更流畅、更省电。

## 常见问题

**开了硬解还是卡？** 播放器在转码说明客户端的码率上限被限制了。
**提示权限不足？** 安装时没有映射 \`/dev/dri\`，重装一次并确认检测到核显。`,
  jellyfin: `## Jellyfin 是什么

开源媒体服务器。把你下载的电影、剧集整理成海报墙，手机、电视、电脑都能看。

## 安装前准备

- 一块放媒体的硬盘，剩余空间 **≥ 1GB**（媒体文件另算）
- 记住你的媒体目录，例如 \`/media/movies\`

## 安装

1. 在「应用商店」找到 Jellyfin，点「安装」
2. 数据目录保持默认，或改成你想要的位置
3. 端口默认 8096，被占用时会自动顺延，安装页会告诉你最终端口
4. 点「开始安装」，等进度到 100%

## 首次配置

1. 打开 \`http://NAS地址:8096\`，选语言「中文（简体）」
2. 设置管理员账号密码
3. 添加媒体库 → 选择 **电影 / 电视剧** → 指向你的媒体目录

## 硬解

如果你的 NAS 有 Intel 核显，安装时自动映射了 \`/dev/dri\`。进入
「控制台 → 播放 → 转码」勾选 **Intel QuickSync** 即开启硬解。
没有核显的机型建议直接播放，不要转码。

## 常见问题

**打不开网页？** 先确认容器是「运行中」，再确认端口没被其他应用占用。
**看不到电影？** 媒体库路径要选到「分类目录」，不是整块硬盘的根目录。
**播放卡顿？** 关闭转码，或在客户端里调低码率。`,
  qbittorrent: `## qBittorrent 是什么

BT/PT 下载器，带 Web 界面。可以在单位或手机上添加任务，回家再看。

## 安装

1. 应用商店 → qBittorrent → 安装
2. 数据目录默认 \`/data/docker/qbittorrent\`，下载目录建议单独指定
3. 端口 8080 被占用会自动顺延

## 首次登录

刚装好时 qBittorrent 会生成**临时密码**，在「我的应用 → 日志」里可以看到：
\`The WebUI administrator password is ...\`

登录后第一件事：**选项 → Web UI → 修改密码**。

## 常见问题

**提示 Unauthorized？** 用日志里的临时密码登录，别用 admin/admin。
**下载没速度？** 检查种子是否有做种者，或端口是否被路由器挡住。`,
  immich: `## Immich 是什么

自建相册。手机照片自动备份到 NAS，带人脸识别、时间线、共享相册。

## 安装

1. 应用商店 → Immich → 安装
2. 需要 **≥ 10GB** 空间；照片多的话预先留够
3. 数据库密码会自动生成，请到「我的应用 → 详情」里查看

## 首次配置

1. 打开 \`http://NAS地址:2283\`，注册管理员账号
2. 手机装 Immich App，服务器地址填同一地址
3. 开启「自动备份」

## 常见问题

**备份很慢？** 首次备份会生成缩略图，属于正常现象。
**手机连不上？** 手机和 NAS 必须在同一个局域网。`,
  moviepilot: `## MoviePilot 是什么

影视套件的中枢：订阅剧集 → 通知 qBittorrent 下载 → 重命名整理 → 通知
Emby/Jellyfin 刷新媒体库。

## 前置条件

建议先在「套件」页用**影视一条龙**一键安装，会自动配好下载器与目录。
单独安装时请确认 qBittorrent 已装好并记下地址。

## 预设说明

套件会自动套用中文预设：目录结构、电影/剧集命名规则、TMDB 中文刮削、
硬链接开关。**站点需要你自己添加**，预设里不含任何站点配置。

## 常见问题

**下载完成但没整理？** 检查「设置 → 下载器」里 qBittorrent 的地址与密码。
**刮削成英文？** 把媒体库语言改成「中文」，并优先使用 TMDB 中文数据。`,
}

export const GENERIC_DOC = `## 使用说明

这个应用的详细教程正在编写中，当前可先按安装页的提示完成部署。

## 安装

1. 在「应用商店」找到应用，点「安装」
2. 确认数据目录与端口（端口冲突会自动顺延）
3. 点「开始安装」，等待进度完成

## 安装后

在「我的应用」里点 **打开网页** 即可访问。首次进入通常需要设置管理员账号。

## 遇到问题

点应用卡片上的「日志」查看容器输出；也可以在「设置 → 诊断」里导出诊断包。
`
