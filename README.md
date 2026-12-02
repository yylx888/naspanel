<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="./.github/assets/banner-dark.png" />
    <img src="./.github/assets/banner-light.png" alt="naspanel" width="100%" />
  </picture>
</p>

**让 NAS 真正会用 Docker 的 Windows 桌面客户端**：不用改系统、不用先装面板，点几下装好一整套服务。

[![License: AGPL-3.0](https://img.shields.io/badge/license-AGPL--3.0-blue.svg)](LICENSE)
[![CI](https://github.com/yylx888/naspanel/actions/workflows/ci.yml/badge.svg)](https://github.com/yylx888/naspanel/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/yylx888/naspanel?display_name=tag)](https://github.com/yylx888/naspanel/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-lightgrey.svg)](#)
[![Website](https://img.shields.io/badge/website-naspanel.online-3b82f6.svg)](https://naspanel.online)

不用记命令、不用敲 SSH。填一次 NAS 地址，后面都是点几下：装应用、装套件、改端口、看日志、做备份。

> 🌐 官网：**[https://naspanel.online](https://naspanel.online)** ｜ 文档：[naspanel.online/docs.html](https://naspanel.online/docs.html) ｜ 下载：[naspanel.online/download](https://naspanel.online/download/)

**它不是又一个 Docker 面板。** 面板负责「看见容器」，NasPanel 负责「交付服务」：模板、套件、教程、备份与更新一起给你，NAS 侧不装任何东西，装完还是你原来的系统。

---

## 它能做什么

| | 功能 | 说明 |
|---|---|---|
| 🏪 | **应用商店** | 120+ 常用 Docker 模板：影音、下载、相册、笔记、监控、数据库、AI；端口冲突自动顺延，装完直接给访问入口 |
| 📦 | **套件编排** | 影音一条龙、家庭数据、数据守护：按序安装多个应用，共享目录一次建好，失败自动回滚且不删数据 |
| 💾 | **备份迁移** | 应用级备份打包与恢复，换 NAS 时数据与配置一起走 |
| 🌍 | **内网穿透** | 内置 frp 图形化配置，出门也能访问家里服务，不需要公网 IP |
| 🔧 | **厂商 skill** | 极空间 / 飞牛官方 CLI 免密接管，Docker、Compose、应用中心都能用，客户端自动跟着升级 |
| 📜 | **看得见的日志** | 安装过程逐行显示拉取与启动输出，失败直接给原因，不用再 SSH 进 NAS 翻日志 |

**NAS 侧零安装**：所有操作通过 SSH 执行标准 `docker` / `docker compose` 命令，装出来的都是普通容器，随时可以用命令行接管。

支持的设备：极空间 ZOS、飞牛 fnOS、群晖 DSM、威联通 QTS、绿联 NAS，以及任意能开 SSH 的 Linux + Docker。

---

## 快速开始

1. 从 [官网下载页](https://naspanel.online/download/) 获取安装包 `NasPanel_x.y.z_x64-setup.exe`
2. 安装并打开，选择 NAS 品牌 → 填地址/SSH 端口/账号密码 → **测试连接**
3. 左侧「应用商店」挑一个模板点安装，装完在「我的应用」里点卡片地址直接打开

> Windows 首次安装可能提示「未知发行者」，点 **更多信息 → 仍要运行**。安装后通过客户端自动更新，不会再弹这个提示。

---

## 和同类工具的区别

| | NasPanel | 厂商自带 Docker 面板 | Portainer / Dockge 等 | CasaOS / Umbrel 等 | Dockerman / Dockev 等桌面工具 |
|---|---|---|---|---|---|
| 形态 | **Windows 客户端（exe）** | 系统内置网页 | 自托管网页 | 整机系统 | 桌面 App |
| 是否需要改系统 | ❌ | ❌ | ❌ | ✅ 要重装/接管 | ❌ |
| NAS 侧要先装东西 | ❌（走 SSH） | — | ✅ 要跑容器 | ✅ 要装系统 | ❌ 但要开 Docker API |
| 适配极空间 / 飞牛 | ✅ | 仅自家 | ❌ | ❌ | ❌ |
| 中文模板库 | ✅ 120+ | 少量 | ❌ | 以英文为主 | ❌ |
| 套件编排（多应用一条链路） | ✅ | ❌ | ❌ | 部分 | ❌ |
| 备份 / 迁移 | ✅ | 部分 | ❌ | ❌ | ❌ |
| 内网穿透配置 | ✅ | 部分 | ❌ | 部分 | ❌ |

一句话：**别人管容器，我们管你真正想用的那件事。**

---

## 技术栈

```
┌──────────────────────────────────────────────────────┐
│  Vue 3 + TypeScript + Vite + Element Plus (前端)      │
├──────────────────────────────────────────────────────┤
│  Tauri 2 (WebView2 外壳 + Rust 后端)                  │
│    ├── 系统 OpenSSH 执行远程命令（sudo -S 流式输出）   │
│    ├── Docker / Compose 引擎（compose 渲染 + 健康检查）│
│    ├── 仓库客户端（签名 manifest 校验 + 增量文件同步）  │
│    ├── 授权客户端（ed25519 验签、机器码绑定）           │
│    └── 自动更新（tauri-plugin-updater + 签名校验）      │
└──────────────────────────────────────────────────────┘
```

- **前端**：Vue 3、Pinia、Vue Router、Element Plus（深/浅色双主题）
- **后端**：Rust、Tauri 2、OpenSSH、`ed25519-dalek`、`flate2`、`tar`
- **测试**：Rust 单元测试 53 项 + 端到端/SSH 冒烟测试

---

## 目录结构

```
src/                 Vue 前端（视图 / 组件 / store / 服务）
src-tauri/           Tauri 后端
├── src/             SSH、Docker、仓库同步、授权、skill、更新
├── capabilities/    Tauri 权限声明
├── tests/           端到端与 SSH 冒烟测试
└── tauri.conf.json  打包与更新配置
scripts/             前端构建包装脚本
.github/workflows/   CI（类型检查、单测、打标签构建）
```

---

## 本地开发

环境：Node.js 20+、Rust 1.77+、Windows 10/11（需 WebView2 运行时，Win11 自带）。

```bash
npm ci
npm run dev            # 浏览器里跑前端（使用模拟数据）
npm run typecheck      # vue-tsc
npm run build          # 前端产物

cd src-tauri
cargo test --lib       # 单元测试
cargo fmt --all -- --check
```

打包安装程序：

```bash
npm run tauri build    # 产物在 src-tauri/target/release/bundle/nsis/
```

调试真实窗口：

```powershell
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=9333"
.\NasPanel.exe
```

---

## 指向自己的服务端

客户端默认连接官方服务（`https://naspanel.online`）获取授权与模板。**授权服务本身闭源**，所以「指向自己的服务端」分两种情况。

### 情况一：你有官方授权服务的部署

不用改代码，启动前设两个环境变量：

| 变量 | 作用 | 示例 |
|---|---|---|
| `NASPANEL_SERVER` | 授权 / 仓库服务地址 | `https://license.example.com` |
| `NASPANEL_PUBLIC_KEY` | 服务端 ed25519 公钥（base64） | `M3xMK8F...` |

```powershell
$env:NASPANEL_SERVER = "https://license.example.com"
$env:NASPANEL_PUBLIC_KEY = "你的服务端公钥"
.\NasPanel.exe
```

```bash
# 或者从源码跑
NASPANEL_SERVER=https://license.example.com \
NASPANEL_PUBLIC_KEY=你的公钥 \
cargo run --manifest-path src-tauri/Cargo.toml
```

### 情况二：自己实现一套兼容的服务端

需要提供与官方一致的接口（参考 `src-tauri/src/repo_client.rs` 与 `license_client.rs`）：

- `GET /healthz` → `{ ok, public_key }`
- `POST /api/activate` `{ code, machine_id }` → `{ license: { payload, signature } }`
- `GET /api/manifest`（Bearer license）→ 签名 manifest
- `GET /api/file/<path>`（Bearer license）→ 模板文件

manifest 的签名规则、文件清单格式、tier 过滤都在 `repo_client.rs` 里。

### 自动更新地址

更新端点在 `src-tauri/tauri.conf.json` 的 `plugins.updater.endpoints`，默认指向官方 `latest.json`。自己分发时需要改这里，并用自己的更新签名密钥对（`tauri signer generate`），否则客户端不会接受你的更新包。

---

## 参与贡献

- 提 Issue：[github.com/yylx888/naspanel/issues](https://github.com/yylx888/naspanel/issues)
- 提 PR 前请先开 Issue 讨论；提交前跑 `npm run typecheck` 与 `cargo test --lib`
- 代码风格：Rust 用 `cargo fmt`；前端颜色/间距一律走 `src/styles/tokens.css` 的设计令牌
- 安全漏洞请勿开公开 Issue，见 [SECURITY.md](SECURITY.md)

---

## 许可与商标

- 代码：[GNU AGPL-3.0](LICENSE)，可自由使用、修改、分发（含商用）；修改版需同样以 AGPL-3.0 开源
- **名称「NasPanel」与 Logo 不在授权范围**，修改版请改名，详见 [NOTICE](NOTICE)
- 模板仓库、授权服务、运营总台、官网为闭源商业内容，不在本仓库

## 免责声明

本软件仅提供应用部署与管理能力，不提供任何影视资源、下载源或内容。请遵守所在地区法律法规与各服务条款，风险自负。
