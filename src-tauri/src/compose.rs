//! compose 渲染：结构化规格 → compose.yaml。
//!
//! 为什么不直接下发 compose 文本：端口顺延、路径改写、PUID 注入都必须在安装前做，
//! 结构化渲染才能保证这些值一定被替换进去（方案 §5.3）。
//!
//! 支持多服务（depends_on / 每服务独立 healthcheck / 每服务独立镜像）。

use crate::spec::{DeploySpec, ServiceSpec};

/// YAML 双引号字符串：转义反斜杠和双引号
fn q(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// 只有少数值需要引号，其余保持裸写，输出更像人写的 compose
fn scalar(s: &str) -> String {
    let looks_numeric = s.parse::<f64>().is_ok();
    let looks_boolish = matches!(
        s.to_ascii_lowercase().as_str(),
        "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "~"
    );
    let starts_risky = s
        .chars()
        .next()
        .map(|c| "!&*-?#@`>|%\"'[]{}, ".contains(c))
        .unwrap_or(true);
    let needs_quote = s.is_empty()
        || looks_numeric
        || looks_boolish
        || starts_risky
        || s.ends_with(':')
        || s.ends_with(' ')
        || s.contains(": ")
        || s.contains(" #")
        || s.chars().any(|c| c.is_whitespace());
    if needs_quote {
        q(s)
    } else {
        s.to_string()
    }
}

/// 端口协议后缀：只认 tcp/udp；模板里的 http/https 是"网页入口"的语义标记，映射成 tcp
fn port_suffix(protocol: &str) -> String {
    if protocol.eq_ignore_ascii_case("udp") {
        "/udp".to_string()
    } else {
        String::new()
    }
}

/// 服务名/容器名：字母数字开头，允许 _ . -
fn valid_service_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 63
        && name
            .chars()
            .next()
            .map(|c| c.is_ascii_alphanumeric())
            .unwrap_or(false)
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

/// env 键：大写字母/数字/下划线，不能以数字开头
/// YAML/JSON 里不允许出现控制字符（换行、回车、NUL），否则可以拼出额外结构
fn has_control(s: &str) -> bool {
    s.contains('\n') || s.contains('\r') || s.contains('\0')
}

fn valid_env_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn render_service(out: &mut String, spec: &DeploySpec, svc: &ServiceSpec) -> Result<(), String> {
    if !valid_service_name(&svc.name) {
        return Err(format!("服务名不合法：{}", svc.name));
    }
    if !svc.container_name.is_empty() && !valid_service_name(&svc.container_name) {
        return Err(format!("容器名不合法：{}", svc.container_name));
    }
    for k in svc.env.keys() {
        if !valid_env_key(k) {
            return Err(format!("环境变量名不合法：{k}"));
        }
    }
    if !svc.user.is_empty() && !svc.user.chars().all(|c| c.is_ascii_digit() || c == ':') {
        return Err(format!("user 不合法：{}", svc.user));
    }
    if has_control(&svc.image) {
        return Err("镜像名含控制字符".into());
    }
    for d in &svc.depends_on {
        if !valid_service_name(d) {
            return Err(format!("depends_on 服务名不合法：{d}"));
        }
    }
    for v in &svc.volumes {
        if has_control(&v.source) || has_control(&v.target) || has_control(&v.mode) {
            return Err("挂载路径含控制字符".into());
        }
        if !v.target.starts_with('/') {
            return Err(format!("容器内挂载点必须是绝对路径：{}", v.target));
        }
    }
    for (k, v) in &svc.env {
        if has_control(v) {
            return Err(format!("环境变量 {k} 的值含控制字符"));
        }
    }
    if let Some(h) = &svc.health {
        if has_control(&h.path) {
            return Err("健康检查路径含控制字符".into());
        }
    }
    if let Some(cmd) = &svc.command {
        if cmd.iter().any(|a| has_control(a)) {
            return Err("command 含控制字符".into());
        }
    }
    out.push_str(&format!("  {}:\n", svc.name));
    out.push_str(&format!("    image: {}\n", scalar(&svc.image)));
    if !svc.user.is_empty() {
        out.push_str(&format!("    user: \"{}\"\n", svc.user));
    }
    if !svc.container_name.is_empty() {
        out.push_str(&format!(
            "    container_name: {}\n",
            scalar(&svc.container_name)
        ));
    }
    out.push_str(&format!("    restart: {}\n", spec.restart_policy()));

    if !svc.ports.is_empty() {
        out.push_str("    ports:\n");
        for p in &svc.ports {
            out.push_str(&format!(
                "      - \"{}:{}{}\"\n",
                p.host,
                p.container,
                port_suffix(&p.protocol)
            ));
        }
    }

    if !svc.volumes.is_empty() {
        out.push_str("    volumes:\n");
        for v in &svc.volumes {
            let suffix = if v.mode.is_empty() || v.mode == "rw" {
                String::new()
            } else {
                format!(":{}", v.mode)
            };
            out.push_str(&format!(
                "      - \"{}:{}{}\"\n",
                v.source, v.target, suffix
            ));
        }
    }

    if !svc.env.is_empty() {
        out.push_str("    environment:\n");
        for (k, v) in &svc.env {
            out.push_str(&format!("      {}: {}\n", k, scalar(v)));
        }
    }

    if !svc.depends_on.is_empty() {
        out.push_str("    depends_on:\n");
        for d in &svc.depends_on {
            out.push_str(&format!("      - {}\n", d));
        }
    }

    if let Some(cmd) = &svc.command {
        if !cmd.is_empty() {
            out.push_str("    command:\n");
            for c in cmd {
                out.push_str(&format!("      - {}\n", scalar(c)));
            }
        }
    }

    // 托管标签：卸载/更新/对账都靠它认领容器
    out.push_str("    labels:\n");
    out.push_str("      naspanel.managed: \"true\"\n");
    out.push_str(&format!("      naspanel.app: {}\n", q(&spec.app_key)));
    out.push_str(&format!("      naspanel.instance: {}\n", q(&spec.instance)));
    out.push_str(&format!("      naspanel.service: {}\n", q(&svc.name)));

    if let Some(h) = &svc.health {
        let cmd = if !h.path.is_empty() {
            let path = if h.path.starts_with('/') {
                h.path.clone()
            } else {
                format!("/{}", h.path)
            };
            if h.scheme == "https" {
                format!(
                    "wget -qO- --no-check-certificate https://127.0.0.1:{}{} >/dev/null 2>&1 || exit 1",
                    h.port, path
                )
            } else {
                format!(
                    "wget -qO- http://127.0.0.1:{}{} >/dev/null 2>&1 || exit 1",
                    h.port, path
                )
            }
        } else {
            format!("nc -z 127.0.0.1 {} >/dev/null 2>&1 || exit 1", h.port)
        };
        out.push_str("    healthcheck:\n");
        out.push_str(&format!("      test: [\"CMD-SHELL\", {}]\n", q(&cmd)));
        out.push_str("      interval: 15s\n");
        out.push_str("      timeout: 5s\n");
        out.push_str("      retries: 12\n");
        out.push_str(&format!("      start_period: {}s\n", h.start_period));
    }
    Ok(())
}

pub fn render(spec: &DeploySpec) -> Result<String, String> {
    let mut out = String::from("services:\n");
    for svc in &spec.services {
        render_service(&mut out, spec, svc)?;
    }
    Ok(out)
}

/// 没有 compose 时的降级：只支持单服务
pub fn docker_run_args(spec: &DeploySpec) -> Result<Vec<String>, String> {
    let svc = spec.primary().ok_or("部署规格里没有任何服务")?;
    if spec.is_multi() {
        return Err(format!(
            "{} 需要多个容器（{} 个服务），目标 NAS 没有 compose 无法降级部署",
            spec.name,
            spec.services.len()
        ));
    }

    let mut args: Vec<String> = vec!["run".into(), "-d".into()];
    if !svc.container_name.is_empty() {
        args.push("--name".into());
        args.push(svc.container_name.clone());
    }
    args.push("--restart".into());
    args.push(spec.restart_policy().into());

    for p in &svc.ports {
        args.push("-p".into());
        args.push(format!(
            "{}:{}{}",
            p.host,
            p.container,
            port_suffix(&p.protocol)
        ));
    }
    for v in &svc.volumes {
        let suffix = if v.mode.is_empty() || v.mode == "rw" {
            String::new()
        } else {
            format!(":{}", v.mode)
        };
        args.push("-v".into());
        args.push(format!("{}:{}{}", v.source, v.target, suffix));
    }
    for (k, v) in &svc.env {
        args.push("-e".into());
        args.push(format!("{k}={v}"));
    }
    args.push("--label".into());
    args.push("naspanel.managed=true".into());
    args.push("--label".into());
    args.push(format!("naspanel.app={}", spec.app_key));
    args.push("--label".into());
    args.push(format!("naspanel.instance={}", spec.instance));
    args.push("--label".into());
    args.push(format!("naspanel.service={}", svc.name));
    args.push(svc.image.clone());
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{HealthSpec, PortMap, VolumeMap};
    use std::collections::BTreeMap;

    fn single() -> DeploySpec {
        let mut env = BTreeMap::new();
        env.insert("TZ".to_string(), "Asia/Shanghai".to_string());
        env.insert("PUID".to_string(), "1000".to_string());
        env.insert("NOTE".to_string(), "带空格 和:冒号".to_string());
        DeploySpec {
            app_key: "jellyfin".into(),
            name: "Jellyfin".into(),
            project: "naspanel-jellyfin".into(),
            instance: "1".into(),
            data_dir: "/data/docker/jellyfin".into(),
            compose_mode: "v2".into(),
            create_dirs: vec!["/data/docker/jellyfin".into()],
            services: vec![ServiceSpec {
                name: "jellyfin".into(),
                container_name: "naspanel-jellyfin".into(),
                image: "jellyfin/jellyfin:10.10.3".into(),
                ports: vec![
                    PortMap {
                        host: 8097,
                        container: 8096,
                        protocol: "http".into(),
                    },
                    PortMap {
                        host: 6881,
                        container: 6881,
                        protocol: "udp".into(),
                    },
                ],
                volumes: vec![
                    VolumeMap {
                        source: "/data/docker/jellyfin".into(),
                        target: "/config".into(),
                        mode: "rw".into(),
                    },
                    VolumeMap {
                        source: "/data/docker/media".into(),
                        target: "/media".into(),
                        mode: "ro".into(),
                    },
                ],
                env,
                health: Some(HealthSpec {
                    path: "/health".into(),
                    port: 8096,
                    scheme: String::new(),
                    start_period: 90,
                }),
                depends_on: vec![],
                command: None,
                user: String::new(),
            }],
            primary_container: "naspanel-jellyfin".into(),
            configs: vec![],
            compose_template: String::new(),
            substitutions: Default::default(),
            mirror: true,
            mirror_user: String::new(),
            mirror_pass: String::new(),
        }
    }

    fn multi() -> DeploySpec {
        let mut s = single();
        s.app_key = "immich".into();
        s.name = "Immich".into();
        s.project = "naspanel-immich".into();
        s.data_dir = "/data/docker/immich".into();
        s.primary_container = "naspanel-immich-server".into();
        s.services = vec![
            ServiceSpec {
                name: "immich-server".into(),
                container_name: "naspanel-immich-server".into(),
                image: "ghcr.io/immich-app/immich-server:v1.119.0".into(),
                ports: vec![PortMap {
                    host: 2283,
                    container: 2283,
                    protocol: "http".into(),
                }],
                volumes: vec![VolumeMap {
                    source: "/data/docker/immich/upload".into(),
                    target: "/usr/src/app/upload".into(),
                    mode: "rw".into(),
                }],
                env: BTreeMap::from([("DB_HOSTNAME".to_string(), "database".to_string())]),
                health: Some(HealthSpec {
                    path: "/api/server/ping".into(),
                    port: 2283,
                    scheme: String::new(),
                    start_period: 120,
                }),
                depends_on: vec!["database".into(), "redis".into()],
                command: None,
                user: String::new(),
            },
            ServiceSpec {
                name: "database".into(),
                container_name: "naspanel-immich-db".into(),
                image: "docker.io/tensorchord/pgvecto-rs:pg14-v0.2.0".into(),
                ports: vec![],
                volumes: vec![VolumeMap {
                    source: "/data/docker/immich/db".into(),
                    target: "/var/lib/postgresql/data".into(),
                    mode: "rw".into(),
                }],
                env: BTreeMap::from([("POSTGRES_DB".to_string(), "immich".to_string())]),
                health: None,
                depends_on: vec![],
                command: None,
                user: String::new(),
            },
            ServiceSpec {
                name: "redis".into(),
                container_name: "naspanel-immich-redis".into(),
                image: "docker.io/redis:6.2-alpine".into(),
                ports: vec![],
                volumes: vec![],
                env: BTreeMap::new(),
                health: None,
                depends_on: vec![],
                command: None,
                user: String::new(),
            },
        ];
        s
    }

    #[test]
    fn healthcheck_https_scheme() {
        let mut sp = single();
        sp.services[0].health = Some(HealthSpec {
            path: "/".into(),
            port: 8443,
            start_period: 60,
            scheme: "https".into(),
        });
        let out = render(&sp).unwrap();
        assert!(
            out.contains("--no-check-certificate https://127.0.0.1:8443/"),
            "{out}"
        );
    }

    #[test]
    fn renders_user_override() {
        let mut sp = single();
        sp.services[0].user = "0:0".into();
        let out = render(&sp).unwrap();
        assert!(out.contains("user: \"0:0\""), "{out}");
    }

    #[test]
    fn renders_single_service() {
        let y = render(&single()).unwrap();
        assert!(y.starts_with("services:\n  jellyfin:\n"));
        assert!(y.contains("    image: jellyfin/jellyfin:10.10.3\n"));
        assert!(y.contains("      - \"8097:8096\"\n"));
        assert!(y.contains("      - \"6881:6881/udp\"\n"));
        assert!(y.contains("      - \"/data/docker/media:/media:ro\"\n"));
        assert!(y.contains("      NOTE: \"带空格 和:冒号\"\n"));
        assert!(y.contains("      naspanel.service: \"jellyfin\"\n"));
    }

    #[test]
    fn renders_multi_service_with_depends_on() {
        let y = render(&multi()).unwrap();
        assert!(y.contains("services:\n  immich-server:\n"));
        assert!(y.contains("  database:\n"));
        assert!(y.contains("  redis:\n"));
        assert!(
            y.contains("    depends_on:\n      - database\n      - redis\n"),
            "{y}"
        );
        assert!(y.contains("      naspanel.service: \"database\"\n"));
        // 只有主服务有端口和健康检查
        assert!(y.contains("      - \"2283:2283\"\n"));
        assert_eq!(y.matches("healthcheck:").count(), 1);
    }

    #[test]
    fn output_is_parseable_yaml() {
        for spec in [single(), multi()] {
            let y = render(&spec).unwrap();
            let v: serde_yaml::Value = serde_yaml::from_str(&y).expect("渲染结果必须是合法 YAML");
            let services = v["services"].as_mapping().unwrap();
            assert_eq!(services.len(), spec.services.len());
            for svc in &spec.services {
                assert_eq!(
                    v["services"][&svc.name]["image"].as_str().unwrap(),
                    svc.image
                );
            }
        }
    }

    #[test]
    fn docker_run_rejects_multi() {
        let err = docker_run_args(&multi()).unwrap_err();
        assert!(err.contains("需要多个容器"), "{err}");
    }

    #[test]
    fn docker_run_single_ok() {
        let args = docker_run_args(&single()).unwrap();
        let joined = args.join(" ");
        assert!(joined.starts_with("run -d --name naspanel-jellyfin"));
        assert!(joined.contains("--label naspanel.service=jellyfin"));
        assert!(joined.ends_with("jellyfin/jellyfin:10.10.3"));
    }

    #[test]
    fn images_dedupes() {
        let mut s = multi();
        s.services.push(ServiceSpec {
            name: "extra".into(),
            container_name: "naspanel-immich-extra".into(),
            image: "docker.io/redis:6.2-alpine".into(),
            ports: vec![],
            volumes: vec![],
            env: BTreeMap::new(),
            health: None,
            depends_on: vec![],
            command: None,
            user: String::new(),
        });
        assert_eq!(s.images().len(), 3);
    }

    #[test]
    fn yaml_quotes_dangerous_scalars() {
        assert_eq!(scalar("a #b"), "\"a #b\"");
        assert_eq!(scalar("a b"), "\"a b\"");
        assert_eq!(scalar("/plain/path"), "/plain/path");
        assert_eq!(
            scalar("jellyfin/jellyfin:10.10.3"),
            "jellyfin/jellyfin:10.10.3"
        );
        assert_eq!(scalar("1000"), "\"1000\"");
    }
}
