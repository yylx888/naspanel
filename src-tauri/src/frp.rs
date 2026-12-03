//! 内网穿透（frp）：把界面上的通道渲染成 frpc.toml，并在 NAS 上用容器跑 frpc。
//!
//! 我们只做"装好、配好、简化"，不代运营、不提供服务器（方案 §11 红线）：
//! - frps 由用户在自有服务器上跑，这里只给出安装脚本文本
//! - frpc 用官方镜像 `snowdreamtech/frpc`，配置持久化到数据目录

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TunnelSpec {
    /// frps 地址
    pub server_addr: String,
    /// frps 端口，默认 7000
    #[serde(default = "default_server_port")]
    pub server_port: u16,
    #[serde(default)]
    pub token: String,
    /// 数据目录（宿主绝对路径），放 frpc.toml
    pub data_dir: String,
    #[serde(default = "default_image")]
    pub image: String,
    #[serde(default)]
    pub channels: Vec<TunnelChannel>,
}

fn default_server_port() -> u16 {
    7000
}

fn default_image() -> String {
    "snowdreamtech/frpc:0.61.1".to_string()
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TunnelChannel {
    pub name: String,
    /// tcp | http | https
    #[serde(default = "default_tcp")]
    pub mode: String,
    pub local_port: u16,
    #[serde(default = "default_local_ip")]
    pub local_ip: String,
    /// tcp 用：服务端暴露的端口
    #[serde(default)]
    pub remote_port: Option<u16>,
    /// http/https 用：自定义域名
    #[serde(default)]
    pub custom_domain: Option<String>,
}

fn default_tcp() -> String {
    "tcp".to_string()
}

fn default_local_ip() -> String {
    "127.0.0.1".to_string()
}

/// 通道名要能当 TOML 表名：只保留字母数字下划线和横杠
pub fn sanitize_name(raw: &str) -> String {
    let mut s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() {
        s = "tunnel".into();
    }
    if s.len() > 40 {
        s.truncate(40);
    }
    s
}

fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// 渲染 frpc.toml（v1 格式：[[proxies]]）
pub fn render_frpc(spec: &TunnelSpec) -> Result<String, String> {
    if spec.server_addr.trim().is_empty() {
        return Err("没填 frps 服务器地址".into());
    }
    if spec.channels.is_empty() {
        return Err("还没有任何穿透通道".into());
    }

    let mut out = String::new();
    out.push_str("serverAddr = ");
    out.push_str(&q(spec.server_addr.trim()));
    out.push('\n');
    out.push_str(&format!("serverPort = {}\n", spec.server_port));
    if !spec.token.trim().is_empty() {
        out.push_str(&format!("auth.token = {}\n", q(spec.token.trim())));
    }
    out.push_str("log.level = \"info\"\n");

    let mut seen = std::collections::BTreeSet::new();
    for ch in &spec.channels {
        let name = sanitize_name(&ch.name);
        if !seen.insert(name.clone()) {
            return Err(format!("通道名重复：{name}（换个名字再试）"));
        }
        out.push('\n');
        out.push_str("[[proxies]]\n");
        out.push_str(&format!("name = {}\n", q(&name)));
        out.push_str(&format!("type = {}\n", q(&ch.mode.to_lowercase())));
        out.push_str(&format!("localIP = {}\n", q(ch.local_ip.trim())));
        out.push_str(&format!("localPort = {}\n", ch.local_port));
        match ch.mode.to_lowercase().as_str() {
            "tcp" => {
                let rp = ch
                    .remote_port
                    .ok_or_else(|| format!("tcp 通道 {name} 缺少远端端口"))?;
                out.push_str(&format!("remotePort = {rp}\n"));
            }
            "http" | "https" => {
                let domain = ch
                    .custom_domain
                    .as_deref()
                    .map(str::trim)
                    .filter(|d| !d.is_empty())
                    .ok_or_else(|| format!("{name} 是对外网站通道，必须填自己的域名"))?;
                out.push_str(&format!("customDomains = [{}]\n", q(domain)));
            }
            other => return Err(format!("不支持的通道类型：{other}")),
        }
    }
    Ok(out)
}

pub fn config_path(spec: &TunnelSpec) -> String {
    format!("{}/frpc.toml", spec.data_dir.trim_end_matches('/'))
}

/// 部署脚本：写配置 → 起容器（替换旧的）→ 看日志确认连上
pub fn install_script(spec: &TunnelSpec) -> Result<String, String> {
    let config = render_frpc(spec)?;
    let path = config_path(spec);
    let b64 = crate::docker::base64_encode_pub(config.as_bytes());
    let container = "naspanel-frpc";

    if spec.image.trim().is_empty() || spec.image.contains('\'') || spec.image.contains('\n') {
        return Err("镜像名不合法".into());
    }
    let data_q = crate::docker::shq(spec.data_dir.trim_end_matches('/'));
    let path_q = crate::docker::shq(&path);
    let image_q = crate::docker::shq(spec.image.trim());
    let mut s = String::from("set -e\n");
    s.push_str(&format!("mkdir -p '{data_q}'\n"));
    s.push_str(&format!("printf '%s' '{b64}' | base64 -d > '{path_q}'\n"));
    s.push_str(&format!(
        "docker rm -f {container} >/dev/null 2>&1 || true\n"
    ));
    s.push_str(&format!(
        "docker run -d --name {container} --restart unless-stopped \
--label naspanel.managed=true --label naspanel.app=frpc \
-v '{path_q}:/etc/frp/frpc.toml:ro' {image_q}\n"
    ));
    s.push_str(&format!(
        r#"sleep 3
if docker ps --format '{{{{.Names}}}}' | grep -qx '{container}'; then
  echo 'frpc 已启动，最近日志：'
  docker logs --tail 12 {container} 2>&1
  exit 0
fi
echo 'frpc 启动失败，日志：'
docker logs --tail 30 {container} 2>&1
exit 3
"#
    ));
    Ok(s)
}

pub fn status_script() -> String {
    r#"docker inspect -f '{{if .State.Running}}running{{else}}{{.State.Status}}{{end}}' naspanel-frpc 2>/dev/null || echo missing"#
        .to_string()
}

pub fn remove_script() -> String {
    "docker rm -f naspanel-frpc >/dev/null 2>&1 || true\necho removed\n".to_string()
}

/// frps 安装脚本（给用户在**自有服务器**上执行，我们不代跑）
pub fn frps_install_script(port: u16, token: &str, dashboard_port: u16) -> Result<String, String> {
    let token = token.trim();
    if token.is_empty() || token == "换成你的token" || token.len() < 16 {
        return Err("frps 认证 token 未设置：请先生成至少 16 位的随机 token".into());
    }
    // 配置走 base64 落盘：token 里有引号/反斜杠也不会破坏脚本
    let config = format!(
        "bindPort = {port}\nauth.token = {}\nwebServer.addr = \"127.0.0.1\"\nwebServer.port = {dashboard_port}\nwebServer.user = \"admin\"\nwebServer.password = {}\n",
        q(token),
        q(token)
    );
    let b64 = crate::docker::base64_encode_pub(config.as_bytes());
    Ok(format!(
        r#"# 在你自己的云服务器上执行（需要 docker）
mkdir -p /opt/frp
umask 077
printf '%s' '{b64}' | base64 -d > /opt/frp/frps.toml
chmod 600 /opt/frp/frps.toml

docker rm -f frps >/dev/null 2>&1 || true
docker run -d --name frps --restart unless-stopped   -p {port}:{port}   -v /opt/frp/frps.toml:/etc/frp/frps.toml:ro   snowdreamtech/frps:0.61.1

echo "frps 已启动（管理面板仅容器内 127.0.0.1:{dashboard_port}，需 SSH 隧道访问）"
"#
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> TunnelSpec {
        TunnelSpec {
            server_addr: "frp.example.com".into(),
            server_port: 7000,
            token: "tok123".into(),
            data_dir: "/data/docker/frpc".into(),
            image: default_image(),
            channels: vec![
                TunnelChannel {
                    name: "jellyfin".into(),
                    mode: "http".into(),
                    local_port: 8096,
                    local_ip: "127.0.0.1".into(),
                    remote_port: None,
                    custom_domain: Some("jf.example.com".into()),
                },
                TunnelChannel {
                    name: "nas-ssh".into(),
                    mode: "tcp".into(),
                    local_port: 22,
                    local_ip: "127.0.0.1".into(),
                    remote_port: Some(6000),
                    custom_domain: None,
                },
            ],
        }
    }

    #[test]
    fn renders_valid_toml() {
        let text = render_frpc(&spec()).unwrap();
        let v: toml::Value = toml::from_str(&text).expect("必须是合法 TOML");
        assert_eq!(v["serverAddr"].as_str().unwrap(), "frp.example.com");
        assert_eq!(v["serverPort"].as_integer().unwrap(), 7000);
        assert_eq!(v["auth"]["token"].as_str().unwrap(), "tok123");
        let proxies = v["proxies"].as_array().unwrap();
        assert_eq!(proxies.len(), 2);
        assert_eq!(proxies[0]["type"].as_str().unwrap(), "http");
        assert_eq!(
            proxies[0]["customDomains"][0].as_str().unwrap(),
            "jf.example.com"
        );
        assert_eq!(proxies[1]["remotePort"].as_integer().unwrap(), 6000);
    }

    #[test]
    fn rejects_tcp_without_remote_port() {
        let mut s = spec();
        s.channels = vec![TunnelChannel {
            name: "ssh".into(),
            mode: "tcp".into(),
            local_port: 22,
            local_ip: "127.0.0.1".into(),
            remote_port: None,
            custom_domain: None,
        }];
        let err = render_frpc(&s).unwrap_err();
        assert!(err.contains("缺少远端端口"), "{err}");
    }

    #[test]
    fn rejects_http_without_domain() {
        let mut s = spec();
        s.channels[0].custom_domain = Some("  ".into());
        let err = render_frpc(&s).unwrap_err();
        assert!(err.contains("必须填自己的域名"), "{err}");
    }

    #[test]
    fn rejects_duplicate_names_and_empty_channels() {
        let mut s = spec();
        s.channels[1].name = "jellyfin".into();
        assert!(render_frpc(&s).unwrap_err().contains("通道名重复"));

        let mut empty = spec();
        empty.channels.clear();
        assert!(render_frpc(&empty)
            .unwrap_err()
            .contains("没有任何穿透通道"));
    }

    #[test]
    fn sanitizes_names() {
        let cleaned = sanitize_name("我的 电视!");
        assert!(!cleaned.is_empty());
        assert!(
            cleaned
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'),
            "{cleaned}"
        );
        assert_eq!(sanitize_name(""), "tunnel");
        assert_eq!(sanitize_name("ok-name_1"), "ok-name_1");
    }

    #[test]
    fn install_script_writes_config_and_runs_container() {
        let s = install_script(&spec()).unwrap();
        assert!(
            s.contains("| base64 -d > '/data/docker/frpc/frpc.toml'"),
            "{s}"
        );
        assert!(s.contains("docker run -d --name naspanel-frpc"));
        assert!(s.contains("--label naspanel.app=frpc"));
        assert!(s.contains("-v '/data/docker/frpc/frpc.toml:/etc/frp/frpc.toml:ro'"));
        assert!(s.contains("snowdreamtech/frpc:0.61.1"));
    }

    #[test]
    fn frps_script_contains_token_and_ports() {
        let s = frps_install_script(7000, "0123456789abcdef", 7500).unwrap();
        assert!(s.contains("base64 -d > /opt/frp/frps.toml"), "{s}");
        assert!(s.contains("-p 7000:7000"), "{s}");
        assert!(!s.contains("7500:7500"), "面板端口不应对外发布：{s}");
        assert!(s.contains("snowdreamtech/frps"), "{s}");
    }
}
