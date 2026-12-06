<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./.github/assets/banner-dark.png" />
    <img src="./.github/assets/banner-light.png" alt="NasPanel" width="100%" />
  </picture>
</p>

<p align="center">
  <b>让成品 NAS 真正会用 Docker 的 Windows 桌面客户端</b><br />
  不装面板、不改系统，填一次地址，剩下的都是点几下。
</p>

<p align="center">
  <a href="https://github.com/yylx888/naspanel/releases/latest"><img src="https://img.shields.io/github/v/release/yylx888/naspanel?display_name=tag&label=release" alt="release" /></a>
  <a href="https://github.com/yylx888/naspanel/actions/workflows/ci.yml"><img src="https://github.com/yylx888/naspanel/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue.svg" alt="AGPL-3.0" /></a>
  <img src="https://img.shields.io/badge/templates-2687-3b82f6" alt="2687 templates" />
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-lightgrey" alt="Windows 10/11" />
  <a href="https://naspanel.online"><img src="https://img.shields.io/badge/website-naspanel.online-06b6d4" alt="website" /></a>
</p>

<p align="center">
  <a href="https://naspanel.online">官网</a> ·
  <a href="https://naspanel.online/docs.html">使用文档</a> ·
  <a href="https://naspanel.online/download/">下载</a> ·
  <a href="https://naspanel.online/changelog.html">更新日志</a> ·
  <a href="https://github.com/yylx888/naspanel/issues">问题反馈</a>
</p>

---

## 界面

<p align="center">
  <img src="docs/screenshots/store.png" alt="应用商店" width="49%" />
  &nbsp;
  <img src="docs/screenshots/settings.png" alt="授权与设置" width="49%" />
</p>
<p align="center">
  <img src="docs/screenshots/wizard.png" alt="初始化向导" width="49%" />
  &nbsp;
  <img src="docs/screenshots/about.png" alt="关于与更新" width="49%" />
</p>

<p align="center"><sub>应用商店 · 授权与设置 · 三步初始化 · 自动更新</sub></p>

---

## 它解决什么问题

「装一个服务」在成品 NAS 上通常要经历：找 compose → 改端口 → 建目录 → 查权限 → SSH 进去 `docker compose up` → 失败看日志。面板类工具解决的是「看见容器」，NasPanel 解决的是「把服务交付到位」：

- **不用 SSH**：所有操作由客户端通过系统 OpenSSH 执行标准 `docker` / `docker compose`，NAS 侧**零常驻程序**
- **交付服务不是容器**：模板、参数、端口顺延、套件编排、备份迁移、更新提示一起给
- **装完还是你原来的系统**：容器、目录、compose 都是标准形态，随时可以用命令行接管

## 功能

| | 能力 | 说明 |
|---|---|---|
| 🏪 | **应用商店** | 2687 个中文模板（153 个已实机验证），按热度排序；未激活也能浏览完整目录，激活后一键安装 |
| ⚡ | **一键安装** | 端口冲突自动顺延、必填参数校验、compose 渲染、安装过程逐行日志 |
| 📦 | **套件编排** | 影音一条龙、家庭数据等组合：按序安装、共享目录一次建好、失败自动回滚且不删数据 |
| 💾 | **备份迁移**（Plus） | 应用级备份打包与恢复，换 NAS 时配置与数据一起走 |
| 🌍 | **内网穿透** | 内置 frp 图形化配置，出门也能访问家里服务，不需要公网 IP |
| 🔧 | **厂商 skill** | 极空间 / 飞牛官方 CLI 免密接管，从仓库自动升级 |
| 🔑 | **授权与试用** | 授权绑定 NAS 机器码（换电脑不用换绑）；设置页可直接填授权码和注册邮箱，购买入口内置在客户端 |
| ⚡ | **镜像加速**（Plus） | Docker Hub 拉取走 NasPanel 缓存，受限网络更稳 |
| 🔄 | **自动更新** | 启动静默检查（6 小时节流），签名校验，失败自动回退官网下载 |

支持的设备：极空间 ZOS、飞牛 fnOS、群晖 DSM、威联通 QTS、绿联 NAS，以及任意能开 SSH 的 Linux + Docker。

## 工作方式

```
┌──────────────── Windows ────────────────┐
│  Vue 3 界面（Tauri WebView2）            │
│  Rust 后端 ── ssh.rs ──▶ 系统 OpenSSH    │
│           ├─ compose.rs  生成 compose    │
│           ├─ docker.rs   执行 docker     │
│           ├─ repo_client.rs 模板同步+验签 │
│           └─ license_client.rs 授权验签  │
└─────────┬───────────────────────┬───────┘
          │ SSH                   │ HTTPS
   ┌──────▼──────┐        ┌───────▼────────┐
   │   你的 NAS   │        │ naspanel.online │
   │ Docker 引擎  │        │ 授权 + 模板仓库  │
   └─────────────┘        └────────────────┘
```

- NAS 连接信息只保存在本机（`webview-data/` 与浏览器存储），密码通过 `SSH_ASKPASS` 传给系统 OpenSSH，不出现在命令行参数里
- 模板仓库由服务端签名，客户端校验 manifest 后才落盘；Plus 内容走服务端 tier 过滤与加密下发
- 客户端**不含**服务端、运营总台与模板数据

## 代码结构

```text
client/
├── src/                        Vue 3 + TypeScript 前端
│   ├── views/                  页面：商店 / 我的应用 / 套件 / 备份 / 穿透 / 设置 / 关于 / 订阅 / 向导
│   ├── components/             通用组件（卡片、对话框、侧边栏、标题栏、状态点…）
│   ├── stores/panel.ts         Pinia 全局状态与动作（容器、模板、授权、备份）
│   ├── services/               bridge（Tauri invoke）、catalog、theme、onboarding、update
│   ├── data/                   品牌定义、套件配方、目录快照、外链常量
│   ├── styles/                 设计令牌 tokens.css / base.css
│   └── layouts/ShellLayout.vue 应用外壳（标题栏 + 侧边栏 + 路由）
├── src-tauri/                  Rust 后端
│   ├── src/lib.rs              Tauri 命令注册、启动、路径解析
│   ├── src/ssh.rs              系统 OpenSSH 调用（ASKPASS、known_hosts）
│   ├── src/docker.rs           docker 命令生成与执行
│   ├── src/compose.rs          DeploySpec → compose.yaml
│   ├── src/spec.rs             部署规格结构
│   ├── src/repo_client.rs      模板仓库同步、manifest 验签
│   ├── src/license_client.rs   激活、换绑、license 验签与缓存
│   ├── src/skill.rs            厂商 CLI 安装与运行
│   ├── src/backup.rs           备份打包与恢复
│   ├── src/frp.rs              frpc 配置渲染与部署
│   └── src/session.rs          短时会话与内容密钥缓存
├── docs/screenshots/           README 截图
└── .github/workflows/          CI：类型检查 + Rust 单测 + 打包
```

技术栈：Tauri 2（WebView2 + Rust）、Vue 3 + TypeScript + Vite + Element Plus、Pinia。

## 快速开始

1. 从 [下载页](https://naspanel.online/download/) 获取 `NasPanel_x.y.z_x64-setup.exe`（或绿色版 zip）
2. 打开客户端，三步向导：选品牌 → 填 NAS 地址/SSH 端口/账号密码 → **测试连接**
3. 授权步骤可以填授权码，也可以先试用；之后在「设置 → 授权」随时补激活
4. 进入「应用商店」，挑模板安装，完成后在「我的应用」点卡片地址直接打开

> Windows 首次运行可能提示「未知发布者」，点 **更多信息 → 仍要运行**。安装后由客户端自动更新，不再弹这个提示。

## 从源码构建

环境：Windows 10/11、Node.js 20+、Rust stable、MSVC 生成工具、WebView2（Win11 自带）。

```bash
cd client
npm ci
npm run dev          # 浏览器预览（mock 数据，无 SSH）
npm run tauri dev    # 真实窗口调试
npm run typecheck    # vue-tsc
cd src-tauri && cargo test --lib
```

打包（必须走发布脚本，会带上更新签名）：

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = "<updater 私钥路径>"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "<口令>"
powershell -File scripts/release.ps1 -Version 1.1.0
```

> 直接 `cargo build --release` 会得到 **dev 模式** exe（加载本地 dev server），不是可分发产物；正式构建务必用 Tauri CLI 或上面的脚本。

## 常见问题

- **安装包被 SmartScreen / 360 拦截**：当前安装包没有 Authenticode 签名，属预期；选择「更多信息 → 仍要运行」即可
- **连不上 NAS**：确认 NAS 已开启 SSH、端口正确（极空间常用 10000+）、账号可用密码登录
- **模板库显示「未激活」**：未激活时只能浏览目录，激活授权后才会同步并允许安装
- **只支持 Windows**：远程 Web 门户在规划中，暂无可用的移动端/网页版

## 支持与购买

授权码通过爱发电发放（基础版买断 / Plus 年费），支付后按商品说明领取，在客户端「设置 → 授权」填入即可激活；也可以先试用再决定。

- 爱发电主页：<https://afdian.com/a/aiforever>
- 基础版（买断）：<https://afdian.com/item/3e65ee6af15a11f1a155525400c8052f>
- Plus（年费）：<https://afdian.com/item/d32ed940f15911f1bff552540083324c>

已购买？用爱发电订单号在 <https://naspanel.online/claim.html> 领取授权码。

## 许可证

客户端以 **AGPL-3.0** 开源，详见 [LICENSE](LICENSE) 与 [NOTICE](NOTICE)。服务端、运营总台与模板仓库为闭源组件，不在本仓库内。名称与标识见 [SECURITY.md](SECURITY.md) 中的说明。
