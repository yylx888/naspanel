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

客户端默认连接官方服务（`https://naspanel.online`）以获取 public key 与模板。自行构建时可通过环境变量替换：

```bash
NASPANEL_BASE_URL=https://your-server \
NASPANEL_PUBLIC_KEY=<base64 ed25519 public key> \
cargo build --release
```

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
