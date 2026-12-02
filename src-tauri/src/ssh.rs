//! NAS 操作层：真实 SSH 执行。
//!
//! 实现方式：驱动 Windows 自带的 OpenSSH 客户端（`C:\Windows\System32\OpenSSH\ssh.exe`）。
//! 为什么不用 libssh2 / russh：Windows 上这两者都要 nasm/cmake 才能编（本机没有），
//! 而 OpenSSH 9.x 是系统组件、行为稳定。
//!
//! 密码不走命令行（会被进程列表看到），而是：
//!   SSH_ASKPASS=<便携目录>/askpass.cmd + SSH_ASKPASS_REQUIRE=force
//!   askpass.cmd 内容是 `echo %NAS_SSH_PASS%`，密码只存在于子进程环境变量里。
//!
//! sudo：极空间用户 15149640098a 在 sudo 组但**没有免密**，
//! 所以远端命令包成 `sudo -S -p '' bash -c '<cmd>'`，密码经 stdin 送进去。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Deserialize;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NasConn {
    pub ip: String,
    pub ssh_port: u16,
    pub user: String,
    pub password: String,
}

impl NasConn {
    fn validate(&self) -> Result<(), String> {
        if self.ip.trim().is_empty() {
            return Err("请填写 NAS 地址".into());
        }
        if self.user.trim().is_empty() {
            return Err("请填写 SSH 用户名".into());
        }
        if self.password.is_empty() {
            return Err("请填写 NAS 登录密码".into());
        }
        Ok(())
    }
}

/// 一次 SSH 会话（每个命令开一个进程，短连接，符合"NAS 上零常驻"的约束）
pub struct SshClient {
    ssh: PathBuf,
    askpass: PathBuf,
    known_hosts: PathBuf,
    conn: NasConn,
    timeout: Duration,
}

impl SshClient {
    pub fn new(conn: NasConn, work_dir: &Path) -> Result<Self, String> {
        conn.validate()?;
        let ssh = locate_ssh()?;
        std::fs::create_dir_all(work_dir).map_err(|e| format!("创建便携目录失败：{e}"))?;
        let askpass = work_dir.join("askpass.cmd");
        ensure_askpass(&askpass)?;
        Ok(Self {
            ssh,
            askpass,
            known_hosts: work_dir.join("known_hosts"),
            conn,
            timeout: Duration::from_secs(45),
        })
    }

    fn base(&self, remote_cmd: &str) -> Command {
        let mut cmd = Command::new(&self.ssh);
        cmd.arg("-p")
            .arg(self.conn.ssh_port.to_string())
            .arg("-o")
            .arg("StrictHostKeyChecking=accept-new")
            .arg("-o")
            .arg(format!("UserKnownHostsFile={}", self.known_hosts.display()))
            .arg("-o")
            .arg("PubkeyAuthentication=no")
            .arg("-o")
            .arg("PreferredAuthentications=password,keyboard-interactive")
            .arg("-o")
            .arg("NumberOfPasswordPrompts=1")
            .arg("-o")
            .arg("ConnectTimeout=8")
            .arg("-o")
            .arg("ServerAliveInterval=15")
            .arg("-T")
            .arg(format!("{}@{}", self.conn.user, self.conn.ip))
            .arg(remote_cmd)
            .env("SSH_ASKPASS", &self.askpass)
            .env("SSH_ASKPASS_REQUIRE", "force")
            .env("DISPLAY", "localhost:0")
            .env("NAS_SSH_PASS", &self.conn.password)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }

    /// 普通命令（docker ps / logs 等读操作）
    pub fn exec(&self, remote_cmd: &str) -> Result<(i32, String), String> {
        self.run(remote_cmd, None)
    }

    /// 需要 root 的命令：远端包一层 sudo，密码经 stdin 传入
    pub fn sudo(&self, remote_cmd: &str) -> Result<(i32, String), String> {
        let wrapped = format!("sudo -S -p '' bash -c {}", shell_quote(remote_cmd));
        self.run(&wrapped, Some(&self.conn.password))
    }

    /// 流式执行：逐行回调输出（用于 docker pull 这类长时间的进度输出），
    /// idle 时间内没有任何新输出就判定卡死并 kill
    pub fn run_stream<F>(
        &self,
        remote_cmd: &str,
        stdin_password: Option<&str>,
        mut on_line: F,
        idle: Duration,
    ) -> Result<(i32, String), String>
    where
        F: FnMut(&str),
    {
        use std::io::{BufRead, BufReader};
        use std::sync::mpsc;

        let mut child = self
            .base(remote_cmd)
            .spawn()
            .map_err(|e| format!("启动 ssh 客户端失败：{e}"))?;

        if let Some(pw) = stdin_password {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(pw.as_bytes());
                let _ = stdin.write_all(b"\n");
                let _ = stdin.flush();
            }
        } else {
            drop(child.stdin.take());
        }

        let (tx, rx) = mpsc::channel::<String>();
        let mut readers: Vec<Box<dyn std::io::Read + Send>> = Vec::new();
        if let Some(s) = child.stdout.take() {
            readers.push(Box::new(s));
        }
        if let Some(s) = child.stderr.take() {
            readers.push(Box::new(s));
        }
        for s in readers {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let reader = BufReader::new(s);
                for line in reader.split(b'\n').map_while(Result::ok) {
                    let text = String::from_utf8_lossy(&line).to_string();
                    // docker pull 用 \r 刷新同一行，按 \r 再切一次
                    for part in text.split('\r') {
                        let part = part.trim_end();
                        if !part.is_empty() {
                            let _ = tx.send(part.to_string());
                        }
                    }
                }
            });
        }
        drop(tx);

        let mut transcript = String::new();
        let mut last_activity = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => match rx.recv_timeout(Duration::from_millis(300)) {
                    Ok(line) => {
                        last_activity = Instant::now();
                        transcript.push_str(&line);
                        transcript.push('\n');
                        on_line(&line);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if last_activity.elapsed() > idle {
                            let _ = child.kill();
                            return Err(format!(
                                "命令超过 {} 秒没有输出，已中断（可能是网络卡住）",
                                idle.as_secs()
                            ));
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {}
                },
                Err(e) => return Err(format!("等待 SSH 进程失败：{e}")),
            }
        }

        while let Ok(line) = rx.try_recv() {
            transcript.push_str(&line);
            transcript.push('\n');
            on_line(&line);
        }

        let status = child
            .wait()
            .map_err(|e| format!("等待 SSH 进程失败：{e}"))?;
        let code = status.code().unwrap_or(-1);
        if code == 255 {
            return Err(friendly_error(&transcript, &self.conn));
        }
        Ok((code, transcript))
    }

    /// 带 sudo 的流式执行
    pub fn sudo_stream<F>(
        &self,
        remote_cmd: &str,
        on_line: F,
        idle: Duration,
    ) -> Result<(i32, String), String>
    where
        F: FnMut(&str),
    {
        let wrapped = format!("sudo -S -p '' bash -c {}", shell_quote(remote_cmd));
        self.run_stream(&wrapped, Some(&self.conn.password), on_line, idle)
    }

    /// 把 NAS 上的文件拉到本机（备份下载 / 迁移导出用），走系统 scp
    pub fn download(&self, remote_path: &str, local_path: &str) -> Result<String, String> {
        let ssh = locate_ssh()?;
        let scp = ssh.with_file_name(if cfg!(windows) { "scp.exe" } else { "scp" });
        if !scp.exists() {
            return Err(format!("没找到 scp：{}", scp.display()));
        }
        let askpass = self.askpass.clone();
        ensure_askpass(&askpass)?;

        let known_opt = format!("UserKnownHostsFile={}", self.known_hosts.display());
        let mut cmd = Command::new(&scp);
        cmd.args([
            "-P",
            &self.conn.ssh_port.to_string(),
            "-o",
            "StrictHostKeyChecking=accept-new",
            "-o",
            &known_opt,
            &format!("{}@{}:{}", self.conn.user, self.conn.ip, remote_path),
            local_path,
        ])
        .env("SSH_ASKPASS", &askpass)
        .env("SSH_ASKPASS_REQUIRE", "force")
        .env("DISPLAY", "localhost:0")
        .env("NAS_SSH_PASS", &self.conn.password)
        .env("PreferredAuthentications", "password")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = cmd.output().map_err(|e| format!("启动 scp 失败：{e}"))?;
        let stdout = String::from_utf8_lossy(&out.stdout).to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        if !out.status.success() {
            return Err(friendly_error(&stderr, &self.conn));
        }
        Ok(format!("{stdout}\n{stderr}").trim().to_string())
    }

    /// 把本机文件推到 NAS（迁移时上传备份包用）
    pub fn upload(&self, local_path: &str, remote_path: &str) -> Result<String, String> {
        let ssh = locate_ssh()?;
        let scp = ssh.with_file_name(if cfg!(windows) { "scp.exe" } else { "scp" });
        if !scp.exists() {
            return Err(format!("没找到 scp：{}", scp.display()));
        }
        let askpass = self.askpass.clone();
        ensure_askpass(&askpass)?;

        // 先保证远端目录存在
        let mkdir = format!(
            "mkdir -p \"$(dirname '{}')\"",
            remote_path.replace('\'', "'\\''")
        );
        let _ = self.exec(&mkdir);

        let known_opt = format!("UserKnownHostsFile={}", self.known_hosts.display());
        let mut cmd = Command::new(&scp);
        cmd.args([
            "-P",
            &self.conn.ssh_port.to_string(),
            "-o",
            "StrictHostKeyChecking=accept-new",
            "-o",
            &known_opt,
            local_path,
            &format!("{}@{}:{}", self.conn.user, self.conn.ip, remote_path),
        ])
        .env("SSH_ASKPASS", &askpass)
        .env("SSH_ASKPASS_REQUIRE", "force")
        .env("DISPLAY", "localhost:0")
        .env("NAS_SSH_PASS", &self.conn.password)
        .env("PreferredAuthentications", "password")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let out = cmd.output().map_err(|e| format!("启动 scp 失败：{e}"))?;
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        if !out.status.success() {
            return Err(friendly_error(&stderr, &self.conn));
        }
        Ok(stderr.trim().to_string())
    }

    fn run(&self, remote_cmd: &str, stdin_password: Option<&str>) -> Result<(i32, String), String> {
        let mut child = self
            .base(remote_cmd)
            .spawn()
            .map_err(|e| format!("启动 ssh 客户端失败：{e}"))?;

        if let Some(pw) = stdin_password {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(pw.as_bytes());
                let _ = stdin.write_all(b"\n");
                let _ = stdin.flush();
            }
        } else {
            drop(child.stdin.take());
        }

        // 超时看门狗：到点直接 kill，避免界面一直转圈
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if start.elapsed() > self.timeout {
                        let _ = child.kill();
                        return Err(format!(
                            "SSH 命令超时（{} 秒），检查网络或 NAS 是否卡住",
                            self.timeout.as_secs()
                        ));
                    }
                    std::thread::sleep(Duration::from_millis(60));
                }
                Err(e) => return Err(format!("等待 SSH 进程失败：{e}")),
            }
        }

        let out = child
            .wait_with_output()
            .map_err(|e| format!("读取 SSH 输出失败：{e}"))?;
        let code = out.status.code().unwrap_or(-1);
        let mut text = String::from_utf8_lossy(&out.stdout).to_string();
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        if !err.trim().is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&err);
        }

        if code == 255 || is_auth_error(&err) {
            return Err(friendly_error(&err, &self.conn));
        }
        Ok((code, text))
    }
}

fn is_auth_error(stderr: &str) -> bool {
    let s = stderr.to_ascii_lowercase();
    s.contains("permission denied") || s.contains("authentication failed")
}

/// 把 OpenSSH 的英文报错翻成小白能懂的中文 + 下一步动作
fn friendly_error(stderr: &str, conn: &NasConn) -> String {
    let s = stderr.to_ascii_lowercase();
    let target = format!("{}:{}", conn.ip, conn.ssh_port);
    if is_auth_error(stderr) {
        format!(
            "账号或密码不对（{target}）。确认用户名是 NAS 登录账号，密码和登录 NAS 用的是同一个。"
        )
    } else if s.contains("connection refused") {
        format!("{target} 拒绝连接。NAS 可能没开 SSH，或端口填错了（极空间默认 10000）。")
    } else if s.contains("timed out") || s.contains("no route") {
        format!("连不上 {target}。确认电脑和 NAS 在同一局域网，地址没打错。")
    } else if s.contains("host key verification failed") {
        format!(
            "SSH 主机指纹校验失败（{target}）。删掉本程序目录下 webview-data/known_hosts 再试。"
        )
    } else if s.contains("could not resolve") {
        format!("解析不了地址 {}。检查 IP 是否写错。", conn.ip)
    } else {
        let trimmed = stderr.trim();
        if trimmed.is_empty() {
            format!("SSH 执行失败（退出码 255，目标 {target}）")
        } else {
            format!("SSH 执行失败：{trimmed}")
        }
    }
}

/// 单引号安全包裹，避免命令里的引号/空格把远端 shell 拆坏
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn locate_ssh() -> Result<PathBuf, String> {
    let candidates = [
        r"C:\Windows\System32\OpenSSH\ssh.exe",
        r"C:\Program Files\OpenSSH\ssh.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Ok(p);
        }
    }
    // 退回 PATH 里的 ssh
    if let Ok(out) = Command::new("where").arg("ssh.exe").output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(line) = text.lines().next() {
                let p = PathBuf::from(line.trim());
                if p.exists() {
                    return Ok(p);
                }
            }
        }
    }
    Err("本机没找到 ssh.exe：Windows 设置 → 应用 → 可选功能 → 添加「OpenSSH 客户端」".into())
}

/// 生成 askpass 脚本（只读环境变量，不落密码）
fn ensure_askpass(path: &Path) -> Result<(), String> {
    let content = "@echo off\r\necho %NAS_SSH_PASS%\r\n";
    let need_write = match std::fs::read_to_string(path) {
        Ok(existing) => existing != content,
        Err(_) => true,
    };
    if need_write {
        std::fs::write(path, content).map_err(|e| format!("写入 askpass 脚本失败：{e}"))?;
    }
    Ok(())
}

/// 端口占用报告
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortReport {
    /// 宿主正在监听的端口
    pub listening: Vec<u16>,
    /// docker 已发布的宿主端口
    pub docker_ports: Vec<u16>,
}

impl PortReport {
    /// 认为「已被占用」的端口：两边取并集
    pub fn taken(&self) -> Vec<u16> {
        let mut v: Vec<u16> = self
            .listening
            .iter()
            .chain(self.docker_ports.iter())
            .copied()
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }
}

/// 解析 PORT_SCRIPT 的输出
pub fn parse_port_report(raw: &str) -> Result<PortReport, String> {
    let v: serde_json::Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("端口探测结果不是 JSON：{e}"))?;
    let nums = |key: &str| -> Vec<u16> {
        v.get(key)
            .and_then(|x| x.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|n| n.as_u64())
                    .filter(|n| *n > 0 && *n <= 65535)
                    .map(|n| n as u16)
                    .collect()
            })
            .unwrap_or_default()
    };
    Ok(PortReport {
        listening: nums("listening"),
        docker_ports: nums("dockerPorts"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_port_report_and_merges() {
        let raw = r#"{"listening":[22,10000,8080],"dockerPorts":[8096,8080]}"#;
        let r = parse_port_report(raw).unwrap();
        assert_eq!(r.listening, vec![22, 10000, 8080]);
        assert_eq!(r.docker_ports, vec![8096, 8080]);
        assert_eq!(r.taken(), vec![22, 8080, 8096, 10000]);
    }

    #[test]
    fn rejects_bad_json() {
        assert!(parse_port_report("not json").is_err());
    }

    #[test]
    fn tolerates_empty_arrays() {
        let r = parse_port_report(r#"{"listening":[],"dockerPorts":[]}"#).unwrap();
        assert!(r.taken().is_empty());
    }

    #[test]
    fn port_script_has_fallback() {
        assert!(PORT_SCRIPT.contains("ss -lnt"));
        assert!(PORT_SCRIPT.contains("netstat -lnt"));
        assert!(PORT_SCRIPT.contains("docker ps"));
    }
}
///
/// 注意：这里必须用 POSIX sh 能跑的写法（极空间是 bash，但不保证装了 coreutils 全家桶），
/// 每个能降级的地方都给了兜底：ss → netstat，df -B1 → df -k。
pub const PROBE_SCRIPT: &str = r#"
PORTLIST="$(ss -lnt 2>/dev/null | awk 'NR>1{split($4,a,":"); print a[length(a)]}')"
[ -z "$PORTLIST" ] && PORTLIST="$(netstat -lnt 2>/dev/null | awk 'NR>2{split($4,a,":"); print a[length(a)]}')"
VOLS="$(df -PB1 /tmp/zfsv3/*/*/data 2>/dev/null | awk 'NR>1{printf "%s{\"path\":\"%s/data/docker\",\"freeGb\":%d,\"totalGb\":%d}", sep, $6, $4/1073741824, $2/1073741824; sep=","}')"
[ -z "$VOLS" ] && VOLS="$(df -Pk /tmp/zfsv3/*/*/data 2>/dev/null | awk 'NR>1{printf "%s{\"path\":\"%s/data/docker\",\"freeGb\":%d,\"totalGb\":%d}", sep, $6, $4/1048576, $2/1048576; sep=","}')"
printf '{'
printf '"os":"%s",' "$(. /etc/os-release 2>/dev/null && echo "$PRETTY_NAME" | tr -d '"' || uname -s)"
printf '"arch":"%s",' "$(uname -m)"
printf '"dockerVersion":"%s",' "$(docker version --format '{{.Server.Version}}' 2>/dev/null)"
printf '"compose":"%s",' "$(docker compose version >/dev/null 2>&1 && echo v2 || (docker-compose version >/dev/null 2>&1 && echo v1 || echo none))"
printf '"cpu":"%s",' "$(grep -m1 'model name' /proc/cpuinfo 2>/dev/null | cut -d: -f2 | sed 's/^ *//' | tr -d '"')"
printf '"memKb":%s,' "$(grep MemTotal /proc/meminfo 2>/dev/null | awk '{print $2+0}')"
printf '"hasDri":%s,' "$(test -e /dev/dri && echo true || echo false)"
printf '"usedPorts":[%s],' "$(echo "$PORTLIST" | sort -un | paste -sd, -)"
printf '"volumes":[%s]' "$VOLS"
printf '}'
"#;

/// 端口占用探测：宿主监听端口 + docker 已发布端口，一次往返
pub const PORT_SCRIPT: &str = r#"
LP="$(ss -lnt 2>/dev/null | awk 'NR>1{split($4,a,":"); print a[length(a)]}')"
[ -z "$LP" ] && LP="$(netstat -lnt 2>/dev/null | awk 'NR>2{split($4,a,":"); print a[length(a)]}')"
DP="$(docker ps --format '{{.Ports}}' 2>/dev/null | tr ',' '\n' | sed -n 's/.*:\([0-9][0-9]*\)->.*/\1/p')"
printf '{"listening":[%s],"dockerPorts":[%s]}' \
  "$(echo "$LP" | grep -E '^[0-9]+$' | sort -un | paste -sd, -)" \
  "$(echo "$DP" | grep -E '^[0-9]+$' | sort -un | paste -sd, -)"
"#;
