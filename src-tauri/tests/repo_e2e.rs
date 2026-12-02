//! 端到端：真的起一个授权/仓库服务，走「发码 → 激活 → 同步 → 二次增量」全流程。
//!
//! 需要先把 server 编译出来（cargo build --manifest-path ../server/Cargo.toml）；
//! 找不到二进制就跳过，不让 CI/他人机器红。

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use naspanel_lib::license_client;
use naspanel_lib::repo_client;

fn server_bin() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    root.parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("server/target/debug/naspanel-server.exe")
}

fn repo_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("server/repo")
}

struct ServerGuard {
    child: Child,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn wait_health(url: &str, timeout: Duration) -> Option<String> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if let Ok(resp) = ureq::get(url).timeout(Duration::from_millis(800)).call() {
            if let Ok(text) = resp.into_string() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(pk) = v.get("public_key").and_then(|x| x.as_str()) {
                        return Some(pk.to_string());
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

#[test]
fn activate_then_sync_incrementally() {
    let bin = server_bin();
    if !bin.exists() {
        eprintln!("跳过：没找到 server 二进制 {}", bin.display());
        return;
    }
    let repo = repo_dir();
    if !repo.join("apps/jellyfin").exists() {
        eprintln!("跳过：仓库目录不完整 {}", repo.display());
        return;
    }

    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-tmp")
        .join(format!("e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let data_dir = base.join("data");
    let cache_dir = base.join("cache");

    // 1) 发码
    let out = Command::new(&bin)
        .args(["issue-code", "--tier", "plus", "-n", "1"])
        .env("NASPANEL_DATA", &data_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("执行 issue-code 失败");
    let code = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    assert!(
        code.starts_with("NP-PLUS-"),
        "发码失败：{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // 2) 起服务
    let port = 18879;
    let child = Command::new(&bin)
        .args(["serve", "--port", &port.to_string()])
        .env("NASPANEL_DATA", &data_dir)
        .env("NASPANEL_REPO", &repo)
        .env("NASPANEL_ADMIN", "e2e-admin")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("启动服务失败");
    let _guard = ServerGuard { child };

    let base_url = format!("http://127.0.0.1:{port}");
    let public_key =
        wait_health(&format!("{base_url}/healthz"), Duration::from_secs(20)).expect("服务没起来");

    // 3) 激活（不经过 SSH：直接给机器码）
    let info = license_client::activate(&base_url, &code, "E2E-MACHINE-01", &public_key)
        .expect("激活失败");
    assert_eq!(info.tier, "plus");
    assert!(info.has("bundles"));

    // 4) 同步：首次应下载 jellyfin + moviepilot 的文件
    let first = repo_client::sync(&base_url, &info.token, &public_key, &info.tier, &cache_dir)
        .expect("首次同步失败");
    assert!(
        first.total >= 2,
        "plus 至少能看到 2 个模板，实际 {}",
        first.total
    );
    assert!(
        first.downloaded_files >= 4,
        "应下载多个文件，实际 {}",
        first.downloaded_files
    );
    assert!(
        first.changed.iter().any(|k| k.starts_with("skill:")),
        "skill 也应参与同步：{:?}",
        first.changed
    );

    let meta = cache_dir.join("files/apps/jellyfin/meta.json");
    assert!(meta.exists(), "模板文件没落盘：{}", meta.display());
    let text = std::fs::read_to_string(&meta).unwrap();
    assert!(text.contains("jellyfin"));

    // 4.1) 商店页数据：把缓存里的 meta.json 解析成模板定义
    let item = first
        .changed
        .iter()
        .find(|k| k.as_str() == "app:jellyfin")
        .expect("首次同步应包含 jellyfin");
    let _ = item;

    // 4.2) 厂商 skill 也走同一条同步链路：缓存里应有 SKILL.md
    let skill_meta = cache_dir.join("files/skills/fnos/manifest.json");
    assert!(
        skill_meta.exists(),
        "skill 包没有同步下来：{}",
        skill_meta.display()
    );
    let skill_ver: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&skill_meta).unwrap()).unwrap();
    assert!(!skill_ver["version"].as_str().unwrap_or("").is_empty());
    let jellyfin_item = naspanel_lib::repo_client::Item {
        key: "app:jellyfin".into(),
        kind: "app".into(),
        version: String::new(),
        tier: String::new(),
        file: "apps/jellyfin".into(),
        sha256: String::new(),
        size: 0,
        files: vec![],
    };
    let app = naspanel_lib::repo_client::parse_meta("jellyfin", &jellyfin_item, &text).unwrap();
    assert_eq!(app.name, "Jellyfin");
    assert_eq!(app.category, "影音");
    assert_eq!(app.image, "jellyfin/jellyfin:10.10.3");
    assert_eq!(app.ports.len(), 1);
    assert_eq!(app.ports[0].container, 8096);

    // 5) 二次同步：应该 0 下载、0 变更
    let second = repo_client::sync(&base_url, &info.token, &public_key, &info.tier, &cache_dir)
        .expect("二次同步失败");
    assert_eq!(second.downloaded_files, 0, "增量同步不该重复下载");
    assert!(
        second.changed.is_empty(),
        "增量同步不该有变更：{:?}",
        second.changed
    );

    // 5.1) 自动更新判断：同步过之后本地版本应等于服务器版本
    let remote = repo_client::remote_version(&base_url, &info.token).expect("查版本失败");
    let local = repo_client::local_version(&cache_dir);
    assert_eq!(local, remote, "同步后本地版本必须与服务器一致");
    assert_eq!(remote, first.repo_version);

    // 5.2) 本地版本落后时，需要重新同步
    let stale = base.join("stale-cache");
    std::fs::create_dir_all(&stale).unwrap();
    assert_ne!(
        repo_client::local_version(&stale),
        remote,
        "空缓存应判定为需要同步"
    );

    // 6) 换台机器二次激活应被拒
    let err =
        license_client::activate(&base_url, &code, "E2E-MACHINE-02", &public_key).unwrap_err();
    assert!(err.contains("已绑定其它 NAS"), "{err}");

    let _ = std::fs::remove_dir_all(&base);
}

/// 厂商 skill 发新版：服务器换版本 → 客户端同步到新版本。
/// 这是「极空间/飞牛官方 skill 更新」的实际链路验证。
#[test]
fn skill_update_propagates_to_client() {
    let bin = server_bin();
    if !bin.exists() {
        eprintln!("跳过：没找到 server 二进制 {}", bin.display());
        return;
    }
    let src_repo = repo_dir();
    if !src_repo.join("skills/fnos/manifest.json").exists() {
        eprintln!("跳过：仓库里没有 fnos skill");
        return;
    }

    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-tmp")
        .join(format!("skill-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let repo = base.join("repo");
    copy_dir(&src_repo, &repo).unwrap();
    let data_dir = base.join("data");
    let cache_dir = base.join("cache");

    // 发码 + 起服务
    let out = Command::new(&bin)
        .args(["issue-code", "--tier", "plus", "-n", "1"])
        .env("NASPANEL_DATA", &data_dir)
        .output()
        .expect("issue-code 失败");
    let code = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    assert!(code.starts_with("NP-PLUS-"));

    let port = 18881;
    let child = Command::new(&bin)
        .args(["serve", "--port", &port.to_string()])
        .env("NASPANEL_DATA", &data_dir)
        .env("NASPANEL_REPO", &repo)
        .env("NASPANEL_ADMIN", "e2e-admin")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("启动服务失败");
    let _guard = ServerGuard { child };

    let base_url = format!("http://127.0.0.1:{port}");
    let pk =
        wait_health(&format!("{base_url}/healthz"), Duration::from_secs(20)).expect("服务没起来");
    let info = license_client::activate(&base_url, &code, "SKILL-M-1", &pk).expect("激活失败");

    let version_of = |dir: &std::path::Path| -> String {
        let text =
            std::fs::read_to_string(dir.join("skills/fnos/manifest.json")).unwrap_or_default();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        v["version"].as_str().unwrap_or("").to_string()
    };

    // 第一次同步：拿到旧版本
    let first = repo_client::sync(&base_url, &info.token, &pk, &info.tier, &cache_dir)
        .expect("首次同步失败");
    let old = version_of(&cache_dir.join("files"));
    assert_eq!(old, "0.5.1", "客户端应拿到仓库里的版本");

    // 服务端「官方发了新版」：改版本号 + 改内容
    let skill_dir = repo.join("skills/fnos");
    let mut manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(skill_dir.join("manifest.json")).unwrap())
            .unwrap();
    manifest["version"] = serde_json::json!("0.5.2");
    std::fs::write(
        skill_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    std::fs::write(
        skill_dir.join("SKILL.md"),
        format!(
            "{}\n\n<!-- 0.5.2 -->\n",
            std::fs::read_to_string(skill_dir.join("SKILL.md")).unwrap_or_default()
        ),
    )
    .unwrap();

    // 第二次同步：必须拉到新版本
    let second = repo_client::sync(&base_url, &info.token, &pk, &info.tier, &cache_dir)
        .expect("二次同步失败");
    assert!(second.downloaded_files > 0, "skill 更新后应重新下载文件");
    assert!(
        second.changed.iter().any(|k| k == "skill:fnos"),
        "skill:fnos 应出现在变更列表：{:?}",
        second.changed
    );
    let new = version_of(&cache_dir.join("files"));
    assert_eq!(new, "0.5.2", "客户端应拿到更新后的版本");

    // 版本变了，说明「客户端可据此自动升级本机 skill」
    assert_ne!(first.repo_version, second.repo_version, "仓库版本号应变化");

    let _ = std::fs::remove_dir_all(&base);
}

fn copy_dir(src: &std::path::Path, dest: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
