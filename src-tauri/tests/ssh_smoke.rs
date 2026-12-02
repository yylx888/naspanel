//! SSH 执行层的冒烟测试：不依赖真实密码，验证「连得上 / 认证失败 / 连不上」三条路径的错误映射。
//! 需要目标机器在同一局域网（或至少网络可达）。

use naspanel_lib::ssh::{NasConn, SshClient};

fn work_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join("naspanel-ssh-test");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn conn(port: u16, password: &str) -> NasConn {
    NasConn {
        ip: "192.168.1.119".into(),
        ssh_port: port,
        user: "15149640098a".into(),
        password: password.into(),
    }
}

#[test]
fn wrong_password_gives_actionable_message() {
    let client = SshClient::new(conn(10000, "definitely-not-the-password"), &work_dir()).unwrap();
    let err = client.exec("echo hello").unwrap_err();
    let ok = err.contains("账号或密码不对")
        || err.contains("拒绝连接")
        || err.contains("连不上")
        || err.contains("超时");
    assert!(ok, "错误信息不够友好：{err}");
    assert!(
        !err.to_ascii_lowercase().contains("permission denied"),
        "英文报错没翻译：{err}"
    );
}

#[test]
fn closed_port_gives_connection_hint() {
    let client = SshClient::new(conn(1, "x"), &work_dir()).unwrap();
    let err = client.exec("echo hello").unwrap_err();
    let ok = err.contains("拒绝连接") || err.contains("连不上") || err.contains("超时");
    assert!(ok, "错误信息不够友好：{err}");
}

#[test]
fn askpass_script_is_written() {
    let dir = work_dir();
    let _ = SshClient::new(conn(10000, "x"), &dir).unwrap();
    let script = std::fs::read_to_string(dir.join("askpass.cmd")).unwrap();
    assert!(script.contains("%NAS_SSH_PASS%"));
    assert!(!script.contains("x\r\n"), "密码不应该写进脚本");
}
