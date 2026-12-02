# NasPanel Windows 客户端

管理 NAS 上 Docker 应用的 Windows 桌面客户端：应用商店、套件编排、备份迁移、内网穿透。
NAS 侧零安装——所有操作通过 SSH 执行标准 Docker 命令。

## 许可

本项目以 **GNU Affero General Public License v3.0** 发布，全文见 [LICENSE](LICENSE)。

- 你可以自由使用、修改、分发本客户端，包括商用
- 修改后的版本必须同样以 AGPL-3.0 开源，并通过网络提供服务时也要提供源码
- **商标不在授权范围**：名称「NasPanel」、Logo 归作者所有，修改版请改名，详见 [NOTICE](NOTICE)

## 哪些不开源

本仓库只包含客户端。以下部分闭源，属于商业内容：

- 授权服务与发码系统
- 模板仓库（应用模板、套件定义、教程）
- 运营总台
- 官网与发布流水线

客户端默认连接官方服务（`https://naspanel.online`）获取公钥与模板。**授权服务本身闭源**，所以「指向自己的服务端」分两种情况。

### 情况一：你有官方授权服务的部署（自建或购买）

不用改代码，启动前设两个环境变量即可：

| 变量 | 作用 | 示例 |
|---|---|---|
| `NASPANEL_SERVER` | 授权 / 仓库服务地址 | `https://license.example.com` |
| `NASPANEL_PUBLIC_KEY` | 服务端 ed25519 公钥（base64） | `M3xMK8F...` |

```powershell
# Windows（当前窗口生效，然后启动客户端）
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

客户端启动时会打印/使用这两个值；不设则用内置的官方地址与公钥。

### 情况二：你自己实现一套兼容的服务端

需要提供与官方一致的接口（见 `src-tauri/src/repo_client.rs` 与 `license_client.rs`）：

- `GET /healthz` → `{ ok, public_key }`
- `POST /api/activate` `{ code, machine_id }` → `{ license: { payload, signature } }`
- `GET /api/manifest`（Bearer license）→ 签名 manifest
- `GET /api/file/<path>`（Bearer license）→ 模板文件

manifest 的签名规则、文件清单格式、tier 过滤都在 `repo_client.rs` 里，按它实现即可。

### 自动更新地址

更新端点在 `src-tauri/tauri.conf.json` 的 `plugins.updater.endpoints`，默认是官方的 `latest.json`。**自己构建分发时需要改这里**，并使用你自己的更新签名密钥对（`tauri signer generate`），否则客户端不会接受你的更新包。

## 构建

依赖：Node.js 20+、Rust 1.77+、Windows 下需 WebView2 运行时。

```bash
npm ci
npm run build          # 前端（Vue + Vite）
cd src-tauri && cargo test
npm run tauri build    # 生成 NSIS 安装包
```

首次运行向导会从官方服务器下载对应厂商 skill 包（约 3MB，含 sha256 校验），不再随安装包分发。

## 项目结构

```
src/            Vue 3 前端（视图、组件、store）
src-tauri/      Tauri 2 Rust 后端
  src/          SSH、Docker 引擎、模板仓库同步、授权、skill
  capabilities/ Tauri 权限
tests/          端到端与 SSH 冒烟测试
```

## 安全

发现漏洞请勿开公开 issue，按 [SECURITY.md](SECURITY.md) 私下报告。

## 开发说明

- 前端：`npm run dev`，浏览器模式使用模拟数据
- 调试真实窗口：设置 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9333"` 后启动 exe
- 所有 UI 颜色/间距走 `src/styles/tokens.css`，不要写死 hex
