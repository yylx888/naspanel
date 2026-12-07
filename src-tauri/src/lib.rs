pub mod backup;
pub mod compose;
mod content;
pub mod docker;
pub mod frp;
pub mod license_client;
pub mod repo_client;
mod session;
pub mod skill;
pub mod spec;
pub mod ssh;
#[cfg(test)]
mod testutil;

use std::path::PathBuf;
use std::sync::OnceLock;

use serde::Serialize;
use ssh::{NasConn, SshClient};
use tauri::Manager;

/// 便携工作目录（exe 同级 webview-data）：known_hosts、askpass 脚本都放这里
static WORK_DIR: OnceLock<PathBuf> = OnceLock::new();
/// 安装包资源目录（随包分发的 skill 在这里）
static RESOURCE_DIR: OnceLock<PathBuf> = OnceLock::new();
/// 授权文件目录：放在用户配置目录（%APPDATA%），升级/换安装目录不会丢激活
static LICENSE_DIR: OnceLock<PathBuf> = OnceLock::new();

fn work_dir() -> PathBuf {
    WORK_DIR
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("."))
}

fn resource_dir() -> PathBuf {
    RESOURCE_DIR
        .get()
        .cloned()
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 下载下来的 skill 包缓存（webview-data/skills-pkg/<brand>-<version>）
fn skill_pkg_cache() -> PathBuf {
    work_dir().join("skills-pkg")
}

fn skills_dir() -> PathBuf {
    work_dir().join("skills")
}

fn license_path() -> PathBuf {
    LICENSE_DIR
        .get()
        .cloned()
        .unwrap_or_else(work_dir)
        .join("license.json")
}

fn repo_cache_dir() -> PathBuf {
    work_dir().join("repo")
}

/// 正式发布前替换成生产公钥（或通过 NASPANEL_PUBLIC_KEY 覆盖）
fn public_key() -> String {
    std::env::var("NASPANEL_PUBLIC_KEY")
        .unwrap_or_else(|_| repo_client::DEFAULT_PUBLIC_KEY.to_string())
}

/// 授权/仓库服务器地址：只认内置常量或构建时环境变量，不接受运行时参数
fn fixed_base_url() -> String {
    resolve_base_url(None)
}

fn resolve_base_url(input: Option<String>) -> String {
    input
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::env::var("NASPANEL_SERVER").ok())
        .unwrap_or_else(|| license_client::DEFAULT_BASE_URL.to_string())
}

#[derive(Serialize)]
pub struct ExecResult {
    code: i32,
    output: String,
}

/// 错误信息里不要塞整屏日志
fn brief(s: &str) -> String {
    let joined: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).take(6).collect();
    let text = joined.join("\n");
    if text.chars().count() > 800 {
        text.chars().take(800).collect::<String>() + "…"
    } else {
        text
    }
}

/// 测试连接 + 环境探测：一次 SSH 往返拿到系统/架构/Docker/compose/存储卷/端口
#[tauri::command]
async fn probe_nas(conn: NasConn) -> Result<String, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, out) = client.sudo(ssh::PROBE_SCRIPT)?;
        if code != 0 {
            return Err(format!("环境探测失败（退出码 {code}）：{}", brief(&out)));
        }
        if !out.trim_start().starts_with('{') {
            return Err(format!("探测脚本没有返回 JSON：{}", brief(&out)));
        }
        Ok(out)
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 普通命令（docker ps / logs 等读操作）
#[tauri::command]
async fn ssh_exec(conn: NasConn, cmd: String) -> Result<ExecResult, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, output) = client.exec(&cmd)?;
        Ok(ExecResult { code, output })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 需要 root 的命令（写文件、docker compose up、端口探测）
#[tauri::command]
async fn ssh_sudo(conn: NasConn, cmd: String) -> Result<ExecResult, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, output) = client.sudo(&cmd)?;
        Ok(ExecResult { code, output })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 列出 NAS 上的容器（含未托管），用于"我的应用"对账
#[tauri::command]
async fn list_containers(conn: NasConn) -> Result<Vec<docker::ContainerRow>, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, out) = client.sudo(&docker::ps_command())?;
        if code != 0 {
            return Err(format!(
                "读取容器列表失败（退出码 {code}）：{}",
                brief(&out)
            ));
        }
        Ok(docker::parse_ps(&out))
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 端口占用：宿主监听 + docker 已发布，部署前预检用
#[tauri::command]
async fn check_ports(conn: NasConn) -> Result<ssh::PortReport, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, out) = client.sudo(ssh::PORT_SCRIPT)?;
        if code != 0 {
            return Err(format!("端口探测失败（退出码 {code}）：{}", brief(&out)));
        }
        ssh::parse_port_report(&out)
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 备份 / 恢复 / 迁移是 Plus 权益：本地 license 校验（服务端另有授权记录）
fn require_plus() -> Result<license_client::LicenseInfo, String> {
    let info = license_client::load(&license_path(), &public_key())
        .ok_or("备份 / 恢复 / 迁移是 Plus 权益，请先在「设置 → 授权」激活 Plus")?;
    if info.tier != "plus" {
        return Err("备份 / 恢复 / 迁移是 Plus 权益，请升级 Plus 后使用".into());
    }
    if info.update_until < chrono::Utc::now().timestamp() {
        return Err("Plus 已过期，续费后可继续使用备份与迁移".into());
    }
    Ok(info)
}

/// 取镜像加速临时凭证（服务端 1 小时有效）
fn mirror_credentials(base: &str, token: &str) -> Result<(String, String), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(10))
        .build();
    let resp = agent
        .get(&format!("{}/api/mirror/token", base.trim_end_matches('/')))
        .set("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| e.to_string())?;
    let text = resp.into_string().map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let user = v.get("user").and_then(|x| x.as_str()).unwrap_or("");
    let pass = v.get("pass").and_then(|x| x.as_str()).unwrap_or("");
    if user.is_empty() || pass.is_empty() {
        return Err("镜像凭证为空".into());
    }
    Ok((user.to_string(), pass.to_string()))
}

/// 部署：写 compose → **流式**拉镜像（进度推给前端）→ 起容器 → 等健康检查
#[tauri::command]
async fn deploy_app(
    app: tauri::AppHandle,
    conn: NasConn,
    mut spec: spec::DeploySpec,
    task_id: String,
) -> Result<ExecResult, String> {
    // 镜像加速只有 Plus 可用：没有有效 Plus 就回退官方源；有则注入 8443 的临时凭证
    if spec.mirror {
        let plus = license_client::load(&license_path(), &public_key())
            .map(|i| i.tier == "plus" && i.update_until >= chrono::Utc::now().timestamp())
            .unwrap_or(false);
        if !plus {
            spec.mirror = false;
        } else if let Ok((u, p)) = mirror_credentials(
            &fixed_base_url(),
            &license_client::load(&license_path(), &public_key())
                .map(|i| i.token)
                .unwrap_or_default(),
        ) {
            spec.mirror_user = u;
            spec.mirror_pass = p;
        } else {
            spec.mirror = false;
        }
    }
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Emitter;
        let emit = {
            let app = app.clone();
            let tid = task_id.clone();
            move |line: &str| {
                let _ = app.emit(&format!("deploy://{tid}"), line.to_string());
            }
        };

        let client = SshClient::new(conn, &dir)?;

        emit("写入 compose.yaml 与数据目录…");
        let prepare = docker::prepare_script(&spec)?;
        let (code, out) = client.sudo(&prepare)?;
        if code != 0 {
            return Err(format!(
                "写入 compose 失败（退出码 {code}）：{}",
                brief(&out)
            ));
        }

        // 先看镜像是否已在本机：有就完全跳过拉取（NAS 没镜像源也能装）
        let check = docker::image_present_script(&spec.images())?;
        let (present, _pout) = client.sudo(&check)?;
        if present == 0 {
            emit("镜像已在本机，跳过拉取");
        } else {
            emit(&format!("拉取镜像 {}…", spec.images().join("、")));
            let pull = docker::pull_command(&spec)?;
            let (pcode, pout) = client.sudo_stream(
                &pull,
                |line| emit(line),
                std::time::Duration::from_secs(180),
            )?;
            if pcode != 0 {
                if present == 0 {
                    emit("镜像源不可用，但本地已有镜像，继续部署");
                } else {
                    return Err(format!("拉取镜像失败（退出码 {pcode}）：{}", brief(&pout)));
                }
            }
        }

        emit("启动容器并等待健康检查…");
        let up = docker::up_script(&spec)?;
        let (ucode, uout) = client.sudo(&up)?;
        if ucode != 0 {
            return Err(format!("启动失败（退出码 {ucode}）：{}", brief(&uout)));
        }
        emit("部署完成");
        Ok(ExecResult {
            code: 0,
            output: uout,
        })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 启停/重启
#[tauri::command]
async fn container_action(
    conn: NasConn,
    container: String,
    action: String,
) -> Result<ExecResult, String> {
    let dir = work_dir();
    let script = docker::action_script(&container, &action)?;
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, output) = client.sudo(&script)?;
        Ok(ExecResult { code, output })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 容器日志
#[tauri::command]
async fn container_logs(conn: NasConn, container: String, tail: u32) -> Result<String, String> {
    let dir = work_dir();
    let cmd = docker::logs_command(&container, tail.min(2000))?;
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (_, output) = client.sudo(&cmd)?;
        Ok(output)
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 卸载（keepData=false 时把数据目录移入 .trash）
#[tauri::command]
async fn remove_app(
    conn: NasConn,
    spec: spec::DeploySpec,
    keep_data: bool,
) -> Result<ExecResult, String> {
    let dir = work_dir();
    let script = docker::remove_script(&spec, keep_data)?;
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, output) = client.sudo(&script)?;
        Ok(ExecResult { code, output })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 在线更新：pull → 重建 → 健康检查，失败自动回滚
#[tauri::command]
async fn update_app(conn: NasConn, spec: spec::DeploySpec) -> Result<ExecResult, String> {
    let dir = work_dir();
    let script = docker::update_script(&spec)?;
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, output) = client.sudo(&script)?;
        if code == 5 {
            return Err(format!(
                "更新失败，已自动回滚到旧版本。\n{}",
                brief(&output)
            ));
        }
        if code != 0 {
            return Err(format!("更新失败（退出码 {code}）：{}", brief(&output)));
        }
        Ok(ExecResult { code, output })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

#[derive(Serialize)]
pub struct SkillStatus {
    brand: String,
    dir: String,
    installed: bool,
    entry: String,
    /// 预置好的厂商 CLI 路径（没有随包资产时为 null，交给厂商启动器自己下载）
    runtime: Option<String>,
}

/// 安装（复制）随包分发的品牌 skill，并预置厂商 CLI 二进制
#[tauri::command]
async fn skill_install(brand: String) -> Result<SkillStatus, String> {
    if !skill::valid_brand(&brand) {
        return Err("品牌标识不合法".into());
    }
    let res = resource_dir();
    let dest = skills_dir();
    let pk = public_key();
    let cache_root = std::env::var("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Cache"))
        .unwrap_or_else(|_| work_dir().join("Cache"));
    tauri::async_runtime::spawn_blocking(move || {
        let _ = res;
        // 优先级：仓库同步下来的 → 官方服务器下载（不随客户端打包）
        let from_repo = repo_cache_dir().join("files/skills").join(&brand);
        let (src, force) = if from_repo.join("SKILL.md").exists() {
            (from_repo, true)
        } else {
            let pkg = skill::fetch_package(&fixed_base_url(), &brand, &skill_pkg_cache(), &pk)?;
            (pkg, true)
        };
        let dir = skill::install_from_dir(&src, &brand, &dest, force)?;
        let runtime = skill::seed_runtime(&dir, &cache_root)?.map(|p| p.display().to_string());
        Ok(SkillStatus {
            brand,
            dir: dir.display().to_string(),
            installed: dir.join("SKILL.md").exists(),
            entry: dir.join("scripts").display().to_string(),
            runtime,
        })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 跑一条 skill CLI 命令（首次运行会自动下载厂商 CLI，超时给 180 秒）
#[tauri::command]
async fn skill_run(brand: String, args: Vec<String>) -> Result<ExecResult, String> {
    if !skill::valid_brand(&brand) {
        return Err("品牌标识不合法".into());
    }
    let dir = skills_dir().join(&brand);
    tauri::async_runtime::spawn_blocking(move || {
        let (code, output) = skill::run_cli(&dir, &args, std::time::Duration::from_secs(180))?;
        Ok(ExecResult { code, output })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 取授权链接
/// - 极空间：会话模式（CLI 常驻等授权码）
/// - 飞牛：无状态（`--authorize-only` 出链接即退出）
#[tauri::command]
async fn skill_login_url(
    brand: String,
    host: String,
    port: u16,
    profile: String,
) -> Result<String, String> {
    if !skill::valid_brand(&brand) {
        return Err("品牌标识不合法".into());
    }
    let dir = skills_dir().join(&brand);
    tauri::async_runtime::spawn_blocking(move || {
        skill::login_begin(&brand, &dir, &host, port, &profile)
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 用一次性授权码完成登录
#[tauri::command]
async fn skill_login_code(
    brand: String,
    host: String,
    port: u16,
    profile: String,
    code: String,
) -> Result<ExecResult, String> {
    if !skill::valid_brand(&brand) {
        return Err("品牌标识不合法".into());
    }
    let dir = skills_dir().join(&brand);
    tauri::async_runtime::spawn_blocking(move || {
        let (code, output) = skill::login_finish(&brand, &dir, &host, port, &profile, &code)?;
        Ok(ExecResult { code, output })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 当前授权（本地验签，被改过就当没授权）
#[tauri::command]
fn license_info() -> Option<license_client::LicenseInfo> {
    license_client::load(&license_path(), &public_key())
}

/// 静态资源根地址（图标等走这个 base，便于自建服务端）
#[tauri::command]
fn asset_base() -> String {
    fixed_base_url()
}

/// 激活：先 SSH 采集机器码，再向授权服务换 license
#[tauri::command]
async fn license_activate(
    conn: NasConn,
    base_url: Option<String>,
    code: String,
    email: Option<String>,
) -> Result<license_client::LicenseInfo, String> {
    let _ = base_url; // 地址写死，不接受运行时指定
    let dir = work_dir();
    let url = fixed_base_url();
    let pk = public_key();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let machine_id = license_client::machine_code(&client)?;
        let dev = session::device_public(&dir)?;
        let info = license_client::activate_with_email(
            &url,
            &code,
            &machine_id,
            email.as_deref().unwrap_or(""),
            &pk,
            &dev,
        )?;
        license_client::save(&license_path(), &info)?;
        Ok(info)
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 换绑到新的 NAS
#[tauri::command]
async fn license_rebind(
    conn: NasConn,
    base_url: Option<String>,
    code: String,
) -> Result<license_client::LicenseInfo, String> {
    let _ = base_url;
    let dir = work_dir();
    let url = fixed_base_url();
    let pk = public_key();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let machine_id = license_client::machine_code(&client)?;
        let dev = session::device_public(&dir)?;
        let info = license_client::rebind(&url, &code, &machine_id, &pk, &dev)?;
        license_client::save(&license_path(), &info)?;
        Ok(info)
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 同步云仓库：验签 + 增量下载
#[tauri::command]
async fn repo_sync(base_url: Option<String>) -> Result<repo_client::SyncReport, String> {
    let _ = base_url;
    let dir = repo_cache_dir();
    let url = fixed_base_url();
    let pk = public_key();
    tauri::async_runtime::spawn_blocking(move || {
        let info =
            license_client::load(&license_path(), &pk).ok_or("还没激活：先在向导里输入授权码")?;
        if info.update_until < chrono::Utc::now().timestamp() {
            return Err(
                "模板更新已到期：已装的应用继续可用，但拉不到新模板；续费后可继续同步".into(),
            );
        }
        let token = session::auth_token(&url, &info.token, &work_dir(), &dir)?;
        repo_client::sync(&url, &token, &pk, &info.tier, &dir)
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 本地已同步的模板清单（商店页可用它渲染远端模板）
#[tauri::command]
fn repo_items() -> Result<Vec<repo_client::Item>, String> {
    let dir = repo_cache_dir();
    let text = std::fs::read_to_string(dir.join("manifest.json"))
        .map_err(|_| "本地还没有模板缓存，先点「同步模板」".to_string())?;
    let signed: repo_client::SignedManifest =
        serde_json::from_str(&text).map_err(|e| format!("缓存损坏：{e}"))?;
    let payload = repo_client::verify_manifest(&public_key(), &signed)?;
    Ok(payload.items)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoCheck {
    pub local: String,
    pub remote: String,
    /// 服务器有了新模板（或本地还没同步过）
    pub need_sync: bool,
}

/// 检查仓库有没有更新（客户端启动/定时轮询用）
#[tauri::command]
async fn repo_check(base_url: Option<String>) -> Result<RepoCheck, String> {
    let _ = base_url;
    let dir = repo_cache_dir();
    let url = fixed_base_url();
    let pk = public_key();
    tauri::async_runtime::spawn_blocking(move || {
        let info =
            license_client::load(&license_path(), &pk).ok_or("还没激活：先在向导里输入授权码")?;
        let token = session::auth_token(&url, &info.token, &work_dir(), &dir)?;
        let remote = repo_client::remote_version(&url, &token)?;
        let local = repo_client::local_version(&dir);
        Ok(RepoCheck {
            need_sync: local != remote,
            local,
            remote,
        })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 已同步到本地的套件（含教程正文）
#[tauri::command]
fn repo_bundles() -> Vec<repo_client::BundleDef> {
    repo_client::list_bundles(&repo_cache_dir())
}

fn settings_path() -> PathBuf {
    LICENSE_DIR
        .get()
        .cloned()
        .unwrap_or_else(work_dir)
        .join("settings.json")
}

/// 读取本机设置（NAS 连接、向导状态）：放在用户配置目录，升级不丢
#[tauri::command]
fn load_settings() -> Result<Option<serde_json::Value>, String> {
    let p = settings_path();
    match std::fs::read_to_string(&p) {
        Ok(t) => Ok(serde_json::from_str(&t).ok()),
        Err(_) => Ok(None),
    }
}

/// 保存本机设置（含 SSH 密码，仅落本机）
#[tauri::command]
fn save_settings(value: serde_json::Value) -> Result<(), String> {
    let p = settings_path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    std::fs::write(&p, text).map_err(|e| format!("写设置失败：{e}"))
}

/// 公开目录（未激活也可看）：只含展示元数据
#[tauri::command]
fn catalog() -> Result<serde_json::Value, String> {
    let (repo_version, apps) = repo_client::fetch_catalog(&fixed_base_url(), &public_key())?;
    Ok(serde_json::json!({
        "repoVersion": repo_version,
        "apps": apps,
    }))
}

/// 按需下载一个模板的文件（安装前调用），返回完整 RepoApp
#[tauri::command]
async fn fetch_app(key: String) -> Result<repo_client::RepoApp, String> {
    let info =
        license_client::load(&license_path(), &public_key()).ok_or("先激活授权，再下载模板")?;
    let dir = repo_cache_dir();
    let base = fixed_base_url();
    let pk = public_key();
    tauri::async_runtime::spawn_blocking(move || {
        repo_client::fetch_app(&base, &info.token, &pk, &info.tier, &dir, &key)
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 商店页数据：已同步仓库里的模板 + 各自的 meta.json（验签后缓存）
#[tauri::command]
fn repo_apps() -> Result<Vec<repo_client::RepoApp>, String> {
    let dir = repo_cache_dir();
    let text = std::fs::read_to_string(dir.join("manifest.json"))
        .map_err(|_| "本地还没有模板缓存，先点「同步模板」".to_string())?;
    let signed: repo_client::SignedManifest =
        serde_json::from_str(&text).map_err(|e| format!("缓存损坏：{e}"))?;
    let payload = repo_client::verify_manifest(&public_key(), &signed)?;

    let mut out = Vec::new();
    for item in payload.items.iter().filter(|i| i.kind == "app") {
        let key = item
            .key
            .split_once(':')
            .map(|(_, k)| k.to_string())
            .unwrap_or_else(|| item.key.clone());
        let meta_path = dir.join("files").join(&item.file).join("meta.json");
        if let Ok(raw) = std::fs::read_to_string(&meta_path) {
            out.push(repo_client::parse_meta(&key, item, &raw)?);
        }
    }
    Ok(out)
}

/// 部署 frpc 到 NAS（写 frpc.toml + 起容器 + 回日志）
#[tauri::command]
async fn tunnel_apply(conn: NasConn, spec: frp::TunnelSpec) -> Result<ExecResult, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let script = frp::install_script(&spec)?;
        let (code, output) = client.sudo(&script)?;
        if code != 0 {
            return Err(format!(
                "frpc 部署失败（退出码 {code}）：{}",
                brief(&output)
            ));
        }
        Ok(ExecResult { code, output })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 查询 frpc 容器状态
#[tauri::command]
async fn tunnel_status(conn: NasConn) -> Result<String, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (_, out) = client.sudo(&frp::status_script())?;
        Ok(out.trim().to_string())
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 停止并移除 frpc
#[tauri::command]
async fn tunnel_remove(conn: NasConn) -> Result<String, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (_, out) = client.sudo(&frp::remove_script())?;
        Ok(out.trim().to_string())
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// frps 安装脚本文本（给用户在自己的服务器上执行）
#[tauri::command]
fn frps_install_script(
    port: Option<u16>,
    token: String,
    dashboard_port: Option<u16>,
) -> Result<String, String> {
    frp::frps_install_script(port.unwrap_or(7000), &token, dashboard_port.unwrap_or(7500))
}

/// 创建备份（tar.gz + sha256），返回一行结果
#[tauri::command]
async fn backup_create(
    conn: NasConn,
    spec: backup::BackupSpec,
) -> Result<backup::BackupEntry, String> {
    require_plus()?;
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, out) = client.sudo(&backup::create_script(&spec))?;
        if code != 0 {
            return Err(format!("备份失败（退出码 {code}）：{}", brief(&out)));
        }
        let line = out
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('{'))
            .ok_or_else(|| format!("备份输出里没有结果：{}", brief(&out)))?;
        let v: serde_json::Value =
            serde_json::from_str(line.trim()).map_err(|e| format!("解析备份结果失败：{e}"))?;
        Ok(backup::BackupEntry {
            file: v["file"].as_str().unwrap_or("").to_string(),
            size: v["size"].as_u64().unwrap_or(0),
            mtime: chrono::Utc::now().timestamp(),
            sha256: v["sha256"].as_str().unwrap_or("").to_string(),
        })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 列出备份
#[tauri::command]
async fn backup_list(
    conn: NasConn,
    backup_dir: String,
) -> Result<Vec<backup::BackupEntry>, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (_, out) = client.sudo(&backup::list_script(&backup_dir))?;
        Ok(backup::parse_list(&out, &backup_dir))
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 恢复备份
#[tauri::command]
async fn backup_restore(
    conn: NasConn,
    spec: backup::BackupSpec,
    file: String,
) -> Result<ExecResult, String> {
    require_plus()?;
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, out) = client.sudo(&backup::restore_script(&spec, &file))?;
        if code != 0 {
            return Err(format!("恢复失败（退出码 {code}）：{}", brief(&out)));
        }
        Ok(ExecResult { code, output: out })
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

#[tauri::command]
async fn backup_delete(conn: NasConn, file: String) -> Result<String, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        let (code, out) = client.sudo(&backup::delete_script(&file))?;
        if code != 0 {
            return Err(format!("删除失败：{}", brief(&out)));
        }
        Ok(out.trim().to_string())
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 把备份拉到本机
#[tauri::command]
async fn backup_download(
    conn: NasConn,
    remote_file: String,
    local_file: String,
) -> Result<String, String> {
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        client.download(&remote_file, &local_file)
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 迁移单个应用：源 NAS 打包 → 下载到本机 → 上传目标 NAS → 还原并起容器（Plus）
#[tauri::command]
async fn migrate_app(
    source: NasConn,
    target: NasConn,
    spec: backup::BackupSpec,
    root: String,
) -> Result<String, String> {
    require_plus()?;
    let root = root.trim().trim_end_matches('/').to_string();
    if root.is_empty()
        || !root
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '_' | '-' | '.'))
    {
        return Err("目标数据目录不合法（只允许字母、数字、/ _ - .）".into());
    }
    let target_ip = target.ip.clone();
    let app_key = spec.app_key.clone();
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        // 1) 源 NAS：打包
        let src = SshClient::new(source, &dir)?;
        let (code, out) = src.sudo(&backup::create_script(&spec))?;
        if code != 0 {
            return Err(format!("源 NAS 打包失败：{}", brief(&out)));
        }
        let line = out
            .lines()
            .find(|l| l.trim_start().starts_with('{'))
            .ok_or("打包结果解析失败")?;
        let v: serde_json::Value =
            serde_json::from_str(line).map_err(|e| format!("打包结果解析失败：{e}"))?;
        let remote = v
            .get("file")
            .and_then(|x| x.as_str())
            .ok_or("打包结果缺少文件路径")?
            .to_string();
        let name = std::path::Path::new(&remote)
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("备份文件名异常")?
            .to_string();

        // 2) 下载到本机临时目录
        let local_dir = dir.join("migrate");
        std::fs::create_dir_all(&local_dir).map_err(|e| format!("建临时目录失败：{e}"))?;
        let local = local_dir.join(&name);
        src.download(&remote, &local.to_string_lossy())?;

        // 3) 上传目标 NAS
        let dst = SshClient::new(target, &dir)?;
        let incoming = format!("{root}/.incoming");
        let (mc, mo) = dst.sudo(&format!(
            "mkdir -p '{}' && chmod 700 '{}'",
            incoming.replace('\'', ""),
            incoming.replace('\'', "")
        ))?;
        if mc != 0 {
            return Err(format!("目标目录创建失败：{}", brief(&mo)));
        }
        let remote_path = format!("{incoming}/{name}");
        dst.upload(&local.to_string_lossy(), &remote_path)?;

        // 4) 目标 NAS：还原并起容器
        let target_spec = backup::BackupSpec {
            app_key: app_key.clone(),
            data_dir: format!("{root}/{app_key}"),
            backup_dir: root.clone(),
            container: format!("naspanel-{app_key}"),
            project: Some(format!("naspanel-{app_key}")),
        };
        let (rc, ro) = dst.sudo(&backup::import_script(&target_spec, &remote_path))?;
        if rc != 0 {
            return Err(format!("目标还原失败：{}", brief(&ro)));
        }
        let _ = std::fs::remove_file(&local);
        Ok(format!(
            "{app_key} 已迁移到 {target_ip}（{}）",
            ro.lines().last().unwrap_or("完成").trim()
        ))
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

/// 迁移：本机文件 → 目标 NAS → 解包并起容器
#[tauri::command]
async fn backup_migrate(
    conn: NasConn,
    local_file: String,
    remote_file: String,
    spec: backup::BackupSpec,
) -> Result<String, String> {
    require_plus()?;
    let dir = work_dir();
    tauri::async_runtime::spawn_blocking(move || {
        let client = SshClient::new(conn, &dir)?;
        client.upload(&local_file, &remote_file)?;
        let (code, out) = client.sudo(&backup::import_script(&spec, &remote_file))?;
        if code != 0 {
            return Err(format!(
                "目标 NAS 上恢复失败（退出码 {code}）：{}",
                brief(&out)
            ));
        }
        Ok(out.trim().to_string())
    })
    .await
    .map_err(|e| format!("任务异常：{e}"))?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillVersion {
    pub brand: String,
    /// 本机已安装版本
    pub installed: Option<String>,
    /// 可获取的版本（仓库优先，其次随包）
    pub available: Option<String>,
    /// repo | bundled | none
    pub source: String,
    /// 是否需要更新（版本串不同即视为有新版）
    pub needs_update: bool,
}

/// 查每个品牌的 skill 版本，用于「检查 skill 更新」与自动升级
#[tauri::command]
fn skill_versions() -> Vec<SkillVersion> {
    let installed_root = skills_dir();
    let repo_root = repo_cache_dir().join("files/skills");
    // 不再随包分发 skill：可用版本只来自仓库同步
    let bundled_root = repo_cache_dir().join("files/skills");

    let mut out = Vec::new();
    for brand in ["zspace", "fnos"] {
        let installed = skill::installed_version(&installed_root.join(brand));
        let repo_v = skill::installed_version(&repo_root.join(brand));
        let bundled_v = skill::installed_version(&bundled_root.join(brand));
        let (available, source) = match (&repo_v, &bundled_v) {
            (Some(v), _) => (Some(v.clone()), "repo"),
            (None, Some(v)) => (Some(v.clone()), "bundled"),
            _ => (None, "none"),
        };
        let needs_update = match (&installed, &available) {
            (Some(i), Some(a)) => i != a,
            (None, Some(_)) => true,
            _ => false,
        };
        out.push(SkillVersion {
            brand: brand.to_string(),
            installed,
            available,
            source: source.to_string(),
            needs_update,
        });
    }
    out
}

/// 在应用内的 WebView 窗口里打开网页（购买页等）。
/// 不走系统浏览器，避开「Edge 单实例 + 权限级别不一致」导致的弹窗。
#[tauri::command]
async fn open_page_window(app: tauri::AppHandle, url: String, title: String) -> Result<(), String> {
    let parsed: tauri::Url = url.parse().map_err(|_| "链接不合法".to_string())?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("只允许打开 http(s) 页面".into());
    }
    if let Some(win) = app.get_webview_window("web-page") {
        win.navigate(parsed)
            .map_err(|e| format!("打开窗口失败：{e}"))?;
        let _ = win.set_focus();
        return Ok(());
    }
    tauri::WebviewWindowBuilder::new(&app, "web-page", tauri::WebviewUrl::External(parsed))
        .title(if title.is_empty() {
            "NasPanel".to_string()
        } else {
            title
        })
        .inner_size(1060.0, 780.0)
        .min_inner_size(720.0, 520.0)
        // 必须和主窗口共用便携目录：默认会落到 %LOCALAPPDATA%，本机被安全软件拒绝（os error 5）
        .data_directory(work_dir())
        .build()
        .map_err(|e| format!("打开窗口失败：{e}"))?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // 更新检查走系统代理时，坏掉的代理会让请求直接失败；给自家域名加白名单
    for key in ["NO_PROXY", "no_proxy"] {
        let mut v = std::env::var(key).unwrap_or_default();
        if !v.split(',').any(|x| x.trim() == "naspanel.online") {
            if !v.is_empty() {
                v.push(',');
            }
            v.push_str("naspanel.online");
        }
        std::env::set_var(key, v);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            probe_nas,
            ssh_exec,
            ssh_sudo,
            list_containers,
            check_ports,
            deploy_app,
            container_action,
            container_logs,
            remove_app,
            update_app,
            skill_install,
            skill_versions,
            skill_run,
            skill_login_url,
            skill_login_code,
            license_info,
            asset_base,
            license_activate,
            license_rebind,
            open_page_window,
            repo_sync,
            repo_items,
            repo_check,
            repo_bundles,
            repo_apps,
            catalog,
            fetch_app,
            load_settings,
            save_settings,
            tunnel_apply,
            tunnel_status,
            tunnel_remove,
            frps_install_script,
            backup_create,
            backup_list,
            backup_restore,
            backup_delete,
            backup_download,
            backup_migrate,
            migrate_app
        ])
        .setup(|app| {
            // WebView2 数据目录 + SSH 工作目录都放在 exe 同级，做成便携版
            let exe_dir = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            let data_dir = exe_dir.join("webview-data");
            let _ = std::fs::create_dir_all(&data_dir);
            let _ = WORK_DIR.set(data_dir.clone());

            // 授权放用户配置目录：便携版 <-> 安装版、升级换目录都不会丢
            let lic_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| data_dir.clone());
            let _ = std::fs::create_dir_all(&lic_dir);
            let legacy = data_dir.join("license.json");
            let target = lic_dir.join("license.json");
            if !target.exists() && legacy.exists() {
                let _ = std::fs::copy(&legacy, &target);
            }
            let _ = LICENSE_DIR.set(lic_dir);

            // 开发时资源在 src-tauri/resources，打包后在安装目录的 resources 下
            if let Ok(res) = app.path().resource_dir() {
                let _ = RESOURCE_DIR.set(res);
            } else {
                let _ = RESOURCE_DIR.set(exe_dir.join("resources"));
            }

            tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title("NasPanel · NAS 应用管理")
            .inner_size(1280.0, 840.0)
            .min_inner_size(1080.0, 700.0)
            .decorations(false)
            .data_directory(data_dir)
            .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
