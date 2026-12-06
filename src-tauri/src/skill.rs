//! 品牌 skill 管理：把厂商官方 skill（CLI + 文档）从安装包复制到便携目录，
//! 并提供「跑一条 CLI 命令」的通用入口。
//!
//! 现状：
//! - 飞牛 fnOS：官方 skill `fnos-cli` v0.5.1（MIT），已随安装包分发
//! - 极空间 ZOS：官方 skill `zspace-cli`，包较大且更新频繁，暂走首次使用时下载
//!
//! 厂商 CLI 第一次执行时会自己下载对应平台的二进制（飞牛走 GitHub Release → npmmirror 回退），
//! 所以我们只负责把 skill 目录放好、把命令跑起来、把输出原样回给前端。

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 需要「保持进程等待 stdin」的登录会话（极空间 zspace-cli 是这种模式）
struct LoginSession {
    child: Child,
    stdin: ChildStdin,
    buf: Arc<Mutex<String>>,
}

static LOGIN_SESSIONS: OnceLock<Mutex<HashMap<String, LoginSession>>> = OnceLock::new();

fn sessions() -> &'static Mutex<HashMap<String, LoginSession>> {
    LOGIN_SESSIONS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 找到可用的 CLI 入口（.cmd 要走 cmd.exe）
fn entry_script(skill_dir: &Path) -> Result<PathBuf, String> {
    let candidates = [
        "scripts/fnos-cli.cmd",
        "scripts/zspace-cli.cmd",
        "scripts/fnos-cli.ps1",
        "scripts/zspace-cli.ps1",
    ];
    for c in candidates {
        let p = skill_dir.join(c);
        if p.exists() {
            return Ok(p);
        }
    }
    Err(format!(
        "在 {} 里没找到 CLI 入口脚本（scripts/*.cmd）",
        skill_dir.display()
    ))
}

/// 厂商 CLI 的临时目录：放在程序工作目录下，避开本机 %TEMP% 偶发不可写。
/// 极空间启动器会用 Add-Type 现场编译 C#（退出钩子、stdin 转发），编译产物写到 %TEMP%；
/// 该目录被拦掉时报 UnauthorizedAccessException，登录会直接失败。
fn skill_temp_dir(skill_dir: &Path) -> Option<PathBuf> {
    let work = skill_dir.parent()?.parent()?;
    let tmp = work.join("tmp");
    std::fs::create_dir_all(&tmp).ok()?;
    Some(tmp)
}

/// 极空间 CLI 的配置目录（登录态、profile）。默认在 %APPDATA%\zconnect，
/// 本机被安全软件判为受保护目录时建目录会 os error 5，所以固定到程序目录；
/// 用户自己设了 ZSPACE_CLI_HOME 时不覆盖。
fn zspace_cli_home(skill_dir: &Path) -> Option<PathBuf> {
    if skill_dir.file_name().and_then(|n| n.to_str()) != Some("zspace") {
        return None;
    }
    if std::env::var_os("ZSPACE_CLI_HOME").is_some() {
        return None;
    }
    let work = skill_dir.parent()?.parent()?;
    let home = work.join("zspace-home");
    std::fs::create_dir_all(&home).ok()?;
    Some(home)
}

/// Windows 上 .cmd 不能直接 CreateProcess，必须经 cmd.exe /C
fn build_command(entry: &Path, skill_dir: &Path) -> Command {
    let ext = entry
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut c = if cfg!(windows) && (ext == "cmd" || ext == "bat") {
        let mut c = Command::new("cmd.exe");
        c.arg("/C").arg(entry);
        c
    } else {
        Command::new(entry)
    };
    #[cfg(windows)]
    c.creation_flags(CREATE_NO_WINDOW);
    if let Some(dir) = skill_temp_dir(skill_dir) {
        c.env("TEMP", &dir).env("TMP", &dir).env("TMPDIR", &dir);
    }
    if let Some(home) = zspace_cli_home(skill_dir) {
        c.env("ZSPACE_CLI_HOME", &home);
    }
    c
}

/// 品牌名只能是安全标识符（会被拼进路径）
pub fn valid_brand(brand: &str) -> bool {
    !brand.is_empty()
        && brand.len() <= 40
        && brand
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// 读 skill 自己的 manifest.json 版本号
pub fn installed_version(skill_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(skill_dir.join("manifest.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get("version")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
}

/// 从任意来源安装：src 是 skill 目录本身；force=true 时覆盖已有版本
pub fn install_from_dir(
    src: &Path,
    brand: &str,
    dest_root: &Path,
    force: bool,
) -> Result<PathBuf, String> {
    if !brand
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("品牌标识不合法".into());
    }
    if !src.join("SKILL.md").exists() {
        return Err(format!("{} 不是完整的 skill（缺 SKILL.md）", src.display()));
    }
    let dest = dest_root.join(brand);
    if dest.join("SKILL.md").exists() && !force {
        return Ok(dest);
    }
    if force && dest.exists() {
        std::fs::remove_dir_all(&dest).map_err(|e| format!("清理旧版本失败：{e}"))?;
    }
    copy_dir(src, &dest)?;

    // 安装结果必须仍落在 skills/ 下，防止被奇怪的名字带出去
    let root = dest_root
        .canonicalize()
        .unwrap_or_else(|_| dest_root.to_path_buf());
    let installed = dest
        .canonicalize()
        .map_err(|e| format!("安装目录校验失败：{e}"))?;
    if !installed.starts_with(&root) {
        let _ = std::fs::remove_dir_all(&dest);
        return Err("安装路径越界，已回滚".into());
    }
    Ok(dest)
}

fn copy_dir(src: &Path, dest: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dest).map_err(|e| format!("创建目录失败：{e}"))?;
    for entry in std::fs::read_dir(src).map_err(|e| format!("读取 {} 失败：{e}", src.display()))?
    {
        let entry = entry.map_err(|e| e.to_string())?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        let meta = std::fs::symlink_metadata(&from).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            // skill 包里不该有符号链接，直接跳过
            continue;
        }
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            std::fs::copy(&from, &to).map_err(|e| format!("复制 {:?} 失败：{e}", from))?;
        }
    }
    Ok(())
}

/// 跑一条 skill CLI 命令（超时可设），返回 (退出码, stdout+stderr)
pub fn run_cli(
    skill_dir: &Path,
    args: &[String],
    timeout: Duration,
) -> Result<(i32, String), String> {
    let entry = entry_script(skill_dir)?;
    let mut cmd = build_command(&entry, skill_dir);
    cmd.args(args)
        .current_dir(skill_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 {} 失败：{e}", entry.display()))?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    return Err(format!(
                        "skill 命令超时（{}s）。首次运行会自动下载 CLI，网络慢时会久一点，可重试。",
                        timeout.as_secs()
                    ));
                }
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => return Err(format!("等待进程失败：{e}")),
        }
    }
    let mut out = String::new();
    if let Some(mut s) = child.stdout.take() {
        let _ = s.read_to_string(&mut out);
    }
    let mut err = String::new();
    if let Some(mut s) = child.stderr.take() {
        let _ = s.read_to_string(&mut err);
    }
    let code = child.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
    if !err.trim().is_empty() {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&err);
    }
    Ok((code, out))
}

fn extract_url(text: &str) -> String {
    // 授权链接可能出现在 JSON 的 url 字段里，也可能直接打印出来
    text.split(|c: char| c.is_whitespace() || c == '"' || c == ',' || c == '\\')
        .filter(|t| t.starts_with("https://"))
        .max_by_key(|t| t.len())
        .unwrap_or("")
        .to_string()
}

/// 发起授权：
/// - 极空间 zspace-cli 会**保持进程等待 stdin**，这里把子进程留在内存里，等用户把码交回来
/// - 飞牛 fnos-cli 的 `--authorize-only` 拿到链接就退出，属于无状态流程
pub fn login_begin(
    brand: &str,
    skill_dir: &Path,
    host: &str,
    port: u16,
    profile: &str,
) -> Result<String, String> {
    let entry = entry_script(skill_dir)?;

    if brand == "zspace" {
        let mut cmd = build_command(&entry, skill_dir);
        cmd.args([
            "--profile",
            profile,
            "login",
            "--no-open",
            "--auth-code-stdin",
        ])
        .current_dir(skill_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("启动 {} 失败：{e}", entry.display()))?;
        let stdin = child.stdin.take().ok_or("无法获取 CLI 的 stdin")?;
        let buf = Arc::new(Mutex::new(String::new()));

        if let Some(out) = child.stdout.take() {
            let b = buf.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if let Ok(mut g) = b.lock() {
                        g.push_str(&line);
                        g.push('\n');
                    }
                }
            });
        }
        if let Some(err) = child.stderr.take() {
            let b = buf.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(err).lines().map_while(Result::ok) {
                    if let Ok(mut g) = b.lock() {
                        g.push_str(&line);
                        g.push('\n');
                    }
                }
            });
        }

        // 等链接出现（首次运行还要下载 CLI，给 60 秒）
        let start = Instant::now();
        loop {
            if start.elapsed() > Duration::from_secs(60) {
                let _ = child.kill();
                let log = buf.lock().map(|g| g.clone()).unwrap_or_default();
                return Err(format!("等待授权链接超时。CLI 输出：\n{log}"));
            }
            let url = {
                let g = buf.lock().map_err(|_| "读取 CLI 输出失败")?;
                extract_url(&g)
            };
            if !url.is_empty() {
                sessions()
                    .lock()
                    .map_err(|_| "会话表锁失败")?
                    .insert(brand.to_string(), LoginSession { child, stdin, buf });
                return Ok(url);
            }
            // CLI 已经退出却没给出链接：立刻把它的输出带回去，别让用户干等 60 秒
            if let Ok(Some(status)) = child.try_wait() {
                std::thread::sleep(Duration::from_millis(300));
                let log = buf.lock().map(|g| g.clone()).unwrap_or_default();
                return Err(format!("厂商 CLI 提前退出（{status}）。CLI 输出：\n{log}"));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    // 无状态流程：拿链接即可
    let args: Vec<String> = vec![
        "--profile".into(),
        profile.into(),
        "--host".into(),
        host.into(),
        "--port".into(),
        port.to_string(),
        "login".into(),
        "--authorize-only".into(),
    ];
    let (code, output) = run_cli(skill_dir, &args, Duration::from_secs(90))?;
    let url = extract_url(&output);
    if url.is_empty() {
        return Err(format!("没拿到授权链接（退出码 {code}）：\n{}", output));
    }
    Ok(url)
}

/// 提交一次性授权码
pub fn login_finish(
    brand: &str,
    skill_dir: &Path,
    host: &str,
    port: u16,
    profile: &str,
    code: &str,
) -> Result<(i32, String), String> {
    if brand == "zspace" {
        let session = sessions().lock().map_err(|_| "会话表锁失败")?.remove(brand);
        let Some(mut s) = session else {
            return Err("授权会话已失效，请重新点「打开授权页」".into());
        };
        s.stdin
            .write_all(code.as_bytes())
            .and_then(|_| s.stdin.write_all(b"\n"))
            .and_then(|_| s.stdin.flush())
            .map_err(|e| format!("把授权码交给 CLI 失败：{e}"))?;
        let _ = s.stdin.flush();
        drop(s.stdin);

        let start = Instant::now();
        loop {
            match s.child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if start.elapsed() > Duration::from_secs(120) {
                        let _ = s.child.kill();
                        return Err("授权处理超时，可重新发起授权".into());
                    }
                    std::thread::sleep(Duration::from_millis(150));
                }
                Err(e) => return Err(format!("等待 CLI 退出失败：{e}")),
            }
        }
        let exit = s
            .child
            .wait()
            .map(|st| st.code().unwrap_or(-1))
            .unwrap_or(-1);
        std::thread::sleep(Duration::from_millis(120));
        let log = s.buf.lock().map(|g| g.clone()).unwrap_or_default();
        return Ok((exit, log));
    }

    let args: Vec<String> = vec![
        "--profile".into(),
        profile.into(),
        "--host".into(),
        host.into(),
        "--port".into(),
        port.to_string(),
        "login".into(),
        "--code".into(),
        code.into(),
    ];
    run_cli(skill_dir, &args, Duration::from_secs(120))
}

/// 把随包的 CLI 资产预置进厂商 CLI 的缓存目录，避免用户被 GitHub 墙住。
///
/// 厂商启动器首次运行会去 GitHub / npm 镜像下载；国内这两条经常都不通
/// （实测 fnos：GitHub network failure，npmmirror 404）。所以我们把校验过的
/// 二进制直接放进它期望的位置，启动器校验 SHA-256 通过后直接用。
pub fn seed_runtime(skill_dir: &Path, cache_root: &Path) -> Result<Option<PathBuf>, String> {
    use sha2::{Digest, Sha256};

    let manifest_path = skill_dir.join("runtime-manifest.json");
    if !manifest_path.exists() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(&manifest_path)
        .map_err(|e| format!("读 runtime-manifest 失败：{e}"))?;
    let manifest: serde_json::Value =
        serde_json::from_str(&raw).map_err(|e| format!("解析 runtime-manifest 失败：{e}"))?;

    let version = manifest
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let product = manifest
        .get("product")
        .and_then(|v| v.as_str())
        .or_else(|| manifest.get("command").and_then(|v| v.as_str()))
        .unwrap_or("");
    if version.is_empty() || product.is_empty() {
        return Ok(None);
    }

    // 清单来自外部，product/version 会被拼进缓存路径，必须保证是单段名字
    let safe_seg = |v: &str| {
        !v.is_empty()
            && v.len() <= 64
            && v != "."
            && v != ".."
            && !v.contains('/')
            && !v.contains('\\')
    };
    if !safe_seg(version) || !safe_seg(product) {
        return Err("skill 清单里的 product/version 不合法".into());
    }

    let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "windows-x64",
        ("windows", "aarch64") => "windows-arm64",
        ("macos", "x86_64") => "darwin-x64",
        ("macos", "aarch64") => "darwin-arm64",
        ("linux", "x86_64") => "linux-x64",
        ("linux", "aarch64") => "linux-arm64",
        _ => return Ok(None),
    };

    let Some(asset) = manifest.get("assets").and_then(|a| a.get(platform)) else {
        return Ok(None);
    };
    let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let want_sha = asset.get("sha256").and_then(|v| v.as_str()).unwrap_or("");
    let bin_sha = asset
        .get("binarySha256")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let bin_name = asset
        .get("binaryName")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let archive = skill_dir.join("assets").join(name);
    if !archive.exists() {
        // 没有随包资产就交给厂商启动器自己下载
        return Ok(None);
    }

    let gz = std::fs::read(&archive).map_err(|e| format!("读资产失败：{e}"))?;
    let got = format!("{:x}", Sha256::digest(&gz));
    if got != want_sha {
        return Err(format!(
            "随包 CLI 资产校验失败（期望 {want_sha}，实际 {got}）"
        ));
    }

    let mut decoder = flate2::read::GzDecoder::new(&gz[..]);
    let mut binary = Vec::new();
    decoder
        .read_to_end(&mut binary)
        .map_err(|e| format!("解压 CLI 失败：{e}"))?;
    let bin_got = format!("{:x}", Sha256::digest(&binary));
    if bin_got != bin_sha {
        return Err(format!(
            "CLI 二进制校验失败（期望 {bin_sha}，实际 {bin_got}）"
        ));
    }

    if !bin_name.is_empty() && !safe_seg(bin_name) {
        return Err("skill 清单里的 binaryName 不合法".into());
    }

    let exe_name = if bin_name.is_empty() {
        if cfg!(windows) {
            format!("{product}.exe")
        } else {
            product.to_string()
        }
    } else {
        bin_name.to_string()
    };

    let dir = cache_root.join(product).join(version).join(platform);
    let root_c = cache_root
        .canonicalize()
        .unwrap_or_else(|_| cache_root.to_path_buf());
    if let Some(parent) = dir.parent() {
        let p = parent
            .canonicalize()
            .unwrap_or_else(|_| parent.to_path_buf());
        if !p.starts_with(&root_c) {
            return Err("CLI 缓存路径越界，已拒绝".into());
        }
    }
    let dest = dir.join(&exe_name);
    if dest.exists() {
        if let Ok(existing) = std::fs::read(&dest) {
            if format!("{:x}", Sha256::digest(&existing)) == bin_sha {
                return Ok(Some(dest));
            }
        }
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建 CLI 缓存目录失败：{e}"))?;
    std::fs::write(&dest, &binary).map_err(|e| format!("写入 CLI 缓存失败：{e}"))?;
    Ok(Some(dest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_skill_tree_once() {
        let base = std::env::temp_dir().join("naspanel-skill-test");
        let _ = std::fs::remove_dir_all(&base);
        let res = base.join("res");
        let dest = base.join("dest");
        std::fs::create_dir_all(res.join("skills/demo/scripts")).unwrap();
        std::fs::write(res.join("skills/demo/SKILL.md"), "# demo").unwrap();
        std::fs::write(res.join("skills/demo/scripts/fnos-cli.cmd"), "@echo off").unwrap();

        let out = install_from_dir(&res.join("skills/demo"), "demo", &dest, false).unwrap();
        assert!(out.join("SKILL.md").exists());
        assert!(out.join("scripts/fnos-cli.cmd").exists());
        // 第二次调用（force=true）应覆盖成功
        assert!(install_from_dir(&res.join("skills/demo"), "demo", &dest, true).is_ok());
    }

    #[test]
    fn errors_when_skill_missing() {
        let base = std::env::temp_dir().join("naspanel-skill-test2");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("res/skills")).unwrap();
        let err = install_from_dir(
            &base.join("res/skills/nope"),
            "nope",
            &base.join("dest"),
            false,
        )
        .unwrap_err();
        assert!(!err.is_empty(), "{err}");
    }

    #[test]
    fn seeds_runtime_from_bundled_asset() {
        use sha2::{Digest, Sha256};
        use std::io::Write;

        let base = std::env::temp_dir().join("naspanel-skill-seed");
        let _ = std::fs::remove_dir_all(&base);
        let skill_dir = base.join("skills/demo");
        std::fs::create_dir_all(skill_dir.join("assets")).unwrap();

        let binary = b"fake-cli-binary".to_vec();
        let bin_sha = format!("{:x}", Sha256::digest(&binary));
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(&binary).unwrap();
        let gz = enc.finish().unwrap();
        let gz_sha = format!("{:x}", Sha256::digest(&gz));

        std::fs::write(skill_dir.join("assets/demo-cli.gz"), &gz).unwrap();
        let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("windows", "x86_64") => "windows-x64",
            ("windows", "aarch64") => "windows-arm64",
            ("macos", "x86_64") => "darwin-x64",
            ("macos", "aarch64") => "darwin-arm64",
            ("linux", "x86_64") => "linux-x64",
            _ => "linux-arm64",
        };
        let manifest = format!(
            r#"{{"product":"demo","version":"1.0.0","assets":{{"{platform}":{{"name":"demo-cli.gz","sha256":"{gz_sha}","binarySha256":"{bin_sha}","binaryName":"demo-cli"}}}}}}"#
        );
        std::fs::write(skill_dir.join("runtime-manifest.json"), manifest).unwrap();

        let cache = base.join("cache");
        let out = seed_runtime(&skill_dir, &cache)
            .unwrap()
            .expect("应当预置成功");
        assert!(out.exists());
        assert_eq!(std::fs::read(&out).unwrap(), binary);
        // 再跑一次走「已存在且校验通过」分支
        assert!(seed_runtime(&skill_dir, &cache).unwrap().is_some());
    }

    #[test]
    fn seed_skips_when_no_asset() {
        let base = std::env::temp_dir().join("naspanel-skill-seed2");
        let _ = std::fs::remove_dir_all(&base);
        let skill_dir = base.join("skills/demo");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(
            skill_dir.join("runtime-manifest.json"),
            r#"{"product":"demo","version":"1.0.0","assets":{}}"#,
        )
        .unwrap();
        assert!(seed_runtime(&skill_dir, &base.join("cache"))
            .unwrap()
            .is_none());
    }

    /// CLI 的 TEMP 必须指到程序目录，不能落到系统 %TEMP%（本机偶发不可写）
    #[cfg(windows)]
    #[test]
    fn build_command_pins_temp_dir() {
        let base = crate::testutil::temp_dir("skill-tmpdir");
        let skill_dir = base.join("skills/zspace");
        std::fs::create_dir_all(skill_dir.join("scripts")).unwrap();
        let entry = skill_dir.join("scripts/zspace-cli.cmd");
        std::fs::write(&entry, "@echo off\r\n").unwrap();

        let tmp = skill_temp_dir(&skill_dir).expect("应能创建临时目录");
        assert!(tmp.ends_with("tmp"));
        let cmd = build_command(&entry, &skill_dir);
        let envs: Vec<(String, Option<String>)> = cmd
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().to_string(),
                    v.map(|v| v.to_string_lossy().to_string()),
                )
            })
            .collect();
        for key in ["TEMP", "TMP", "TMPDIR"] {
            assert!(
                envs.iter().any(|(k, v)| k.eq_ignore_ascii_case(key)
                    && v.as_deref() == Some(tmp.to_string_lossy().as_ref())),
                "{key} 应指向 {}，实际 {envs:?}",
                tmp.display()
            );
        }

        // 极空间 CLI 的配置目录也要挪出 %APPDATA%，否则安全软件拦目录创建
        let home = skill_dir
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("zspace-home");
        assert!(
            envs.iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("ZSPACE_CLI_HOME")
                    && v.as_deref() == Some(home.to_string_lossy().as_ref())),
            "ZSPACE_CLI_HOME 应指向 {}，实际 {envs:?}",
            home.display()
        );
    }

    /// CLI 起不来/立刻退出时，要马上把它的输出带回去，而不是干等 60 秒
    #[cfg(windows)]
    #[test]
    fn login_reports_cli_early_exit() {
        let base = crate::testutil::temp_dir("skill-login-exit");
        let dir = base.join("skills/zspace");
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::write(
            dir.join("scripts/zspace-cli.cmd"),
            "@echo off\r\necho boom 1>&2\r\nexit /b 2\r\n",
        )
        .unwrap();
        let err = login_begin("zspace", &dir, "192.168.1.2", 22, "home")
            .expect_err("CLI 立即退出时应报错");
        assert!(err.contains("提前退出"), "实际错误：{err}");
        assert!(err.contains("boom"), "应带回 CLI 输出：{err}");
    }
}

/// 从官方服务器下载 skill 包并解到本地缓存（首次运行用；不在客户端仓库里放包）
/// 服务器需要提供 /skills/index.json 与 /skills/<brand>.tar.gz
pub fn fetch_package(
    base_url: &str,
    brand: &str,
    cache_root: &Path,
    public_b64: &str,
) -> Result<PathBuf, String> {
    if !valid_brand(brand) {
        return Err("品牌标识不合法".into());
    }
    let base = base_url.trim_end_matches('/');

    // 1) 读清单，验签后再信 sha256
    let index_text = http_get(&format!("{base}/skills/index.json"))?;
    // 服务端签出的文件叫 index.sig；index.json.sig 是给旧版本客户端的兼容别名
    let sig_text = http_get(&format!("{base}/skills/index.sig"))
        .or_else(|_| http_get(&format!("{base}/skills/index.json.sig")))?;
    let sig = String::from_utf8_lossy(&sig_text).trim().to_string();
    crate::repo_client::verify_b64(public_b64, &index_text, &sig)
        .map_err(|e| format!("skill 清单签名校验失败：{e}"))?;
    let index: serde_json::Value =
        serde_json::from_slice(&index_text).map_err(|e| format!("skill 清单解析失败：{e}"))?;
    let meta = index
        .get(brand)
        .ok_or_else(|| format!("服务器上没有 {brand} 的 skill 包"))?;
    let version = meta.get("version").and_then(|v| v.as_str()).unwrap_or("");
    let want = meta
        .get("sha256")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if want.is_empty() {
        return Err("skill 清单里缺少 sha256".into());
    }

    // version 来自远端清单，必须限制为单段安全名字（防路径穿越）
    let version_safe = !version.is_empty()
        && version.len() <= 64
        && version != "."
        && version != ".."
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_');
    if !version_safe {
        return Err(format!("skill 版本号不合法：{version}"));
    }

    // 2) 命中缓存就直接用
    let dir = cache_root.join(format!("{brand}-{version}"));
    if dir.join("SKILL.md").exists() && installed_version(&dir).is_some() {
        return Ok(dir);
    }
    // 删除前确认目标在缓存根内，且是这个品牌的包目录
    if !dir.starts_with(cache_root)
        || !dir
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.starts_with(&format!("{brand}-")))
            .unwrap_or(false)
    {
        return Err("skill 缓存路径越界，已拒绝".into());
    }
    let _ = std::fs::remove_dir_all(&dir);

    // 3) 下载 + 校验 + 解包
    let url = meta
        .get("url")
        .and_then(|v| v.as_str())
        .map(|u| {
            if u.starts_with("http") {
                u.to_string()
            } else {
                format!("{base}{u}")
            }
        })
        .unwrap_or_else(|| format!("{base}/skills/{brand}.tar.gz"));
    let bytes = http_get(&url)?;

    use sha2::{Digest, Sha256};
    let got = format!("{:x}", Sha256::digest(&bytes));
    if got != want {
        return Err(format!("skill 包校验失败（期望 {want}，实际 {got}）"));
    }

    std::fs::create_dir_all(&dir).map_err(|e| format!("建缓存目录失败：{e}"))?;
    let gz = flate2::read::GzDecoder::new(bytes.as_slice());
    let mut archive = tar::Archive::new(gz);
    archive
        .unpack(&dir)
        .map_err(|e| format!("解压 skill 包失败：{e}"))?;

    if !dir.join("SKILL.md").exists() {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("skill 包里没有 SKILL.md".into());
    }
    Ok(dir)
}

/// 极简 HTTP GET：带超时，错误信息给用户看得懂
fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(60))
        .build();
    let resp = agent
        .get(url)
        .call()
        .map_err(|e| format!("下载失败（{url}）：{e}"))?;
    let mut buf = Vec::new();
    resp.into_reader()
        .take(64 * 1024 * 1024)
        .read_to_end(&mut buf)
        .map_err(|e| format!("读取响应失败：{e}"))?;
    Ok(buf)
}
