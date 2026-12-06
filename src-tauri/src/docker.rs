//! docker 操作：把「要做什么」翻译成远端 shell 脚本，并解析 `docker ps` 的输出。
//!
//! 支持多服务模板：拉取按镜像去重逐个来，启停/卸载按 compose 项目整体处理，
//! 健康检查盯主服务容器。

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::compose;
use crate::spec::DeploySpec;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ContainerRow {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: String,
    pub project: String,
    pub managed: bool,
    pub app_key: String,
}

fn label_of(labels: &str, key: &str) -> String {
    for pair in labels.split(',') {
        let mut it = pair.splitn(2, '=');
        let k = it.next().unwrap_or("").trim();
        if k == key {
            return it.next().unwrap_or("").trim().to_string();
        }
    }
    String::new()
}

/// 解析 `docker ps -a --format '{{json .}}'` 的逐行输出
pub fn parse_ps(stdout: &str) -> Vec<ContainerRow> {
    let mut rows = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if !line.starts_with('{') {
            continue;
        }
        let v: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let s = |k: &str| -> String { v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string() };
        let labels = s("Labels");
        let name = s("Names").trim_start_matches('/').to_string();
        rows.push(ContainerRow {
            id: s("ID"),
            name,
            image: s("Image"),
            state: s("State"),
            status: s("Status"),
            ports: s("Ports"),
            project: label_of(&labels, "com.docker.compose.project"),
            managed: label_of(&labels, "naspanel.managed") == "true",
            app_key: label_of(&labels, "naspanel.app"),
        });
    }
    rows
}

pub fn ps_command() -> String {
    "docker ps -a --format '{{json .}}'".to_string()
}

/// base64 写入文件：避免 YAML 里的引号/反斜杠在 shell 里被解释
fn write_file_script(path: &str, content: &str) -> String {
    let b64 = base64_encode(content.as_bytes());
    let p = shq(path);
    format!("mkdir -p \"$(dirname '{p}')\"\nprintf '%s' '{b64}' | base64 -d > '{p}'\n")
}

/// 给其它模块用（frp 写配置文件复用）
pub fn base64_encode_pub(input: &[u8]) -> String {
    base64_encode(input)
}

/// shell 单引号转义
pub fn shq(s: &str) -> String {
    s.replace('\'', "'\\''")
}

/// 容器名/项目名白名单
pub fn valid_ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && s.chars()
            .next()
            .map(|c| c.is_ascii_alphanumeric())
            .unwrap_or(false)
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// 健康等待：容器要么 healthy，要么没配 healthcheck 但 running
fn wait_healthy(container: &str) -> String {
    format!(
        r#"NAME='{c}'
i=0
while [ $i -lt 24 ]; do
  st=$(docker inspect -f '{{{{if .State.Health}}}}{{{{.State.Health.Status}}}}{{{{else}}}}{{{{.State.Status}}}}{{{{end}}}}' "$NAME" 2>/dev/null || echo missing)
  if [ "$st" = 'healthy' ] || [ "$st" = 'running' ]; then
    echo "健康检查通过：$st"
    exit 0
  fi
  if [ "$st" = 'exited' ] || [ "$st" = 'dead' ]; then
    echo "容器启动失败（$st），最近日志："
    docker logs --tail 30 "$NAME" 2>&1
    exit 3
  fi
  i=$((i+1)); sleep 5
done
echo "等待健康检查超时，最近日志："
docker logs --tail 30 "$NAME" 2>&1
exit 4
"#,
        c = shq(container)
    )
}

/// 安装第 1 步：建目录 + 写 compose.yaml（多服务一次性写全）
pub fn prepare_script(spec: &DeploySpec) -> Result<String, String> {
    if spec.data_dir.trim().is_empty() {
        return Err("数据目录为空".into());
    }
    let compose_path = format!("{}/compose.yaml", spec.data_dir.trim_end_matches('/'));
    let mut script = String::from("set -e\n");
    for d in &spec.create_dirs {
        script.push_str(&format!("mkdir -p '{}'\n", shq(d)));
    }
    script.push_str(&format!("mkdir -p '{}'\n", shq(&spec.data_dir)));
    if !spec.compose_template.trim().is_empty() {
        let rendered = spec
            .compose_template
            .replace("{{DATA_ROOT}}", &spec.data_dir);
        script.push_str(&write_file_script(&compose_path, &rendered));
        script.push_str(&format!(
            "chown -R 1000:1000 '{}' 2>/dev/null || true\n",
            shq(&spec.data_dir)
        ));
        return Ok(script);
    }
    for cfg in &spec.configs {
        let rel = cfg.path.trim_start_matches('/');
        if rel.is_empty() || rel.split('/').any(|c| c == "..") {
            return Err(format!("配置文件路径不合法：{}", cfg.path));
        }
        let full = format!("{}/{}", spec.data_dir.trim_end_matches('/'), rel);
        script.push_str(&write_file_script(&full, &cfg.content));
    }
    // 非 root 运行的应用（如 2fauth 的 www-data）需要写权限；root 容器不受影响
    script.push_str(&format!(
        "chown -R 1000:1000 '{}' 2>/dev/null || true\n",
        shq(&spec.data_dir)
    ));
    script.push_str(&write_file_script(&compose_path, &compose::render(spec)?));
    Ok(script)
}

/// 安装第 2 步：逐个拉镜像（前端按行显示进度）
/// 自建镜像加速：Docker Hub 镜像优先走服务端缓存仓库，失败再回退官方源
const HUB_MIRROR: &str = "naspanel.online:8443";

/// 把 Docker Hub 镜像名映射到加速仓库；ghcr/quay/lscr 等保持原样
pub fn mirror_ref(img: &str) -> Option<String> {
    let path = img.strip_prefix("docker.io/").unwrap_or(img);
    // 带命名空间时，首段若是域名/端口（ghcr.io、127.0.0.1:5000）则不是 Docker Hub
    if let Some((first, _)) = path.split_once('/') {
        if first.contains('.') || first.contains(':') {
            return None;
        }
    }
    let path = if path.contains('/') {
        path.to_string()
    } else {
        format!("library/{path}")
    };
    Some(format!("{HUB_MIRROR}/{path}"))
}

pub fn pull_command(spec: &DeploySpec) -> Result<String, String> {
    let mut s = String::new();
    // Plus 镜像加速：仓库 8443 需要鉴权，先 docker login（凭证由服务端下发，1 小时有效）
    if spec.mirror && !spec.mirror_user.is_empty() && !spec.mirror_pass.is_empty() {
        s.push_str(&format!(
            "printf '%s' '{}' | docker login {} -u '{}' --password-stdin >/dev/null 2>&1 || true\n",
            shq(&spec.mirror_pass).trim_matches('\''),
            HUB_MIRROR,
            shq(&spec.mirror_user).trim_matches('\'')
        ));
    }
    for img in spec.images() {
        if img.is_empty() || img.contains('\n') || img.contains('\'') {
            return Err(format!("镜像名不合法：{img}"));
        }
        let q = shq(&img);
        s.push_str(&format!("printf '==> 拉取 %s\\n' {q}\n"));
        if !spec.mirror {
            s.push_str(&format!("docker pull '{q}'\n"));
            continue;
        }
        match mirror_ref(&img) {
            Some(m) => {
                let mq = shq(&m);
                s.push_str(&format!(
                    "if docker pull '{mq}'; then docker tag '{mq}' '{q}'; else docker pull '{q}'; fi\n"
                ));
            }
            None => s.push_str(&format!("docker pull '{q}'\n")),
        }
    }
    Ok(s)
}

/// 安装第 3 步：起容器 + 等主容器健康检查
pub fn up_script(spec: &DeploySpec) -> Result<String, String> {
    let mut script = String::from("set -e\n");
    match spec.compose_mode.as_str() {
        "none" => {
            let args = compose::docker_run_args(spec)?;
            let joined = args
                .into_iter()
                .map(|a| format!("'{}'", a.replace('\'', "'\\''")))
                .collect::<Vec<_>>()
                .join(" ");
            let cname = spec
                .primary()
                .map(|s| s.container_name.clone())
                .unwrap_or_default();
            script.push_str(&format!(
                "docker rm -f '{}' >/dev/null 2>&1 || true\n",
                shq(&cname)
            ));
            script.push_str(&format!("docker run {joined}\n"));
        }
        "v1" => {
            if !valid_ident(&spec.project) {
                return Err(format!("项目名不合法：{}", spec.project));
            }
            script.push_str(&format!(
                "cd '{}'\ndocker-compose -p '{}' up -d\n",
                shq(&spec.data_dir),
                shq(&spec.project)
            ));
        }
        _ => {
            if !valid_ident(&spec.project) {
                return Err(format!("项目名不合法：{}", spec.project));
            }
            script.push_str(&format!(
                "cd '{}'\ndocker compose -p '{}' up -d --remove-orphans\n",
                shq(&spec.data_dir),
                shq(&spec.project)
            ));
        }
    }
    let primary = spec
        .primary()
        .map(|s| s.container_name.clone())
        .unwrap_or_default();
    script.push_str(&wait_healthy(&primary));
    Ok(script)
}

/// 安装：建目录 → 写 compose → 起容器（拉取由前端单独流式执行）
pub fn install_script(spec: &DeploySpec) -> Result<String, String> {
    let mut s = prepare_script(spec)?;
    s.push_str(&up_script(spec)?);
    Ok(s)
}

/// 启停/重启：直接对容器操作，不依赖 compose 文件是否还在
pub fn action_script(container: &str, action: &str) -> Result<String, String> {
    if !valid_ident(container) {
        return Err(format!("容器名不合法：{container}"));
    }
    let cmd = match action {
        "start" | "stop" | "restart" => action,
        _ => "restart",
    };
    Ok(format!("docker {} '{}'\n", cmd, shq(container)))
}

/// 卸载：compose down 会带走同项目所有服务；keep_data=false 时数据目录移入 .trash
pub fn remove_script(spec: &DeploySpec, keep_data: bool) -> Result<String, String> {
    let mut s = String::new();
    s.push_str("set +e\n");
    if !valid_ident(&spec.project) {
        return Err(format!("项目名不合法：{}", spec.project));
    }
    s.push_str(&format!(
        "cd '{}' 2>/dev/null && docker compose -p '{}' down --remove-orphans\n",
        shq(&spec.data_dir),
        shq(&spec.project)
    ));
    for svc in &spec.services {
        if !svc.container_name.is_empty() {
            s.push_str(&format!(
                "docker rm -f '{}' >/dev/null 2>&1\n",
                shq(&svc.container_name)
            ));
        }
    }
    if !keep_data {
        s.push_str(&format!(
            "TRASH=\"$(dirname '{}')/.trash\"\nmkdir -p \"$TRASH\"\n[ -d '{}' ] && mv '{}' \"$TRASH\"/'{}'-\"$(date +%Y%m%d%H%M%S)\"\necho 'data moved to trash'\n",
            shq(&spec.data_dir),
            shq(&spec.data_dir),
            shq(&spec.data_dir),
            shq(&spec.app_key)
        ));
    }
    s.push_str("exit 0\n");
    Ok(s)
}

/// 更新：拉全部镜像 → 重建 → 健康检查；失败用主服务旧镜像回滚
pub fn update_script(spec: &DeploySpec) -> Result<String, String> {
    let primary = spec
        .primary()
        .map(|s| s.container_name.clone())
        .unwrap_or_default();
    let primary_image = spec.primary().map(|s| s.image.clone()).unwrap_or_default();
    if !valid_ident(&primary) || !valid_ident(&spec.project) {
        return Err("主容器名或项目名不合法".into());
    }
    let mut s = String::from("set -e\n");
    s.push_str(&format!("NAME='{}'\n", shq(&primary)));
    s.push_str("OLD=$(docker inspect -f '{{.Image}}' \"$NAME\" 2>/dev/null || true)\n");
    for img in spec.images() {
        if img.contains('\n') || img.contains('\'') {
            return Err(format!("镜像名不合法：{img}"));
        }
        let q = shq(&img);
        s.push_str(&format!("printf '==> 拉取 %s\\n' {q}\ndocker pull {q}\n"));
    }
    s.push_str(&format!(
        "cd '{}' && docker compose -p '{}' up -d --force-recreate\n",
        shq(&spec.data_dir),
        shq(&spec.project)
    ));
    let check = wait_healthy(&primary);
    s.push_str(&format!(
        "if ! ( {check} ); then\n  if [ -n \"$OLD\" ]; then\n    docker tag \"$OLD\" '{}'\n    docker compose -p '{}' up -d --force-recreate\n    echo '更新失败，已回滚到旧镜像'\n    exit 5\n  fi\n  exit 4\nfi\n",
        shq(&primary_image),
        shq(&spec.project)
    ));
    Ok(s)
}

/// 检查这些镜像是否都已在本机（用于镜像源不可用时兜底）
pub fn image_present_script(images: &[String]) -> Result<String, String> {
    if images.is_empty() {
        return Err("没有镜像".into());
    }
    let mut s = String::new();
    for img in images {
        if img.trim().is_empty() || img.contains('\n') || img.contains('\'') {
            return Err(format!("镜像名不合法：{img}"));
        }
        s.push_str(&format!(
            "docker image inspect '{}' >/dev/null 2>&1 || exit 1\n",
            shq(img)
        ));
    }
    Ok(s)
}

pub fn logs_command(container: &str, tail: u32) -> Result<String, String> {
    if !valid_ident(container) {
        return Err(format!("容器名不合法：{container}"));
    }
    Ok(format!(
        "docker logs --tail {} '{}' 2>&1",
        tail,
        shq(container)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{DeploySpec, HealthSpec, PortMap, ServiceSpec, VolumeMap};
    use std::collections::BTreeMap;

    fn svc(name: &str, image: &str) -> ServiceSpec {
        ServiceSpec {
            name: name.into(),
            container_name: format!("naspanel-{name}"),
            image: image.into(),
            ports: vec![],
            volumes: vec![],
            env: BTreeMap::new(),
            health: None,
            depends_on: vec![],
            command: None,
            user: String::new(),
        }
    }

    fn single() -> DeploySpec {
        let mut env = BTreeMap::new();
        env.insert("TZ".into(), "Asia/Shanghai".into());
        let mut s = svc("jellyfin", "jellyfin/jellyfin:10.10.3");
        s.ports = vec![PortMap {
            host: 8096,
            container: 8096,
            protocol: "http".into(),
        }];
        s.volumes = vec![VolumeMap {
            source: "/data/docker/jellyfin".into(),
            target: "/config".into(),
            mode: "rw".into(),
        }];
        s.env = env;
        s.health = Some(HealthSpec {
            path: "/".into(),
            port: 8096,
            scheme: String::new(),
            start_period: 60,
        });
        DeploySpec {
            app_key: "jellyfin".into(),
            name: "Jellyfin".into(),
            project: "naspanel-jellyfin".into(),
            instance: "1".into(),
            data_dir: "/data/docker/jellyfin".into(),
            compose_mode: "v2".into(),
            create_dirs: vec!["/data/docker/jellyfin".into()],
            services: vec![s],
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
        let mut server = svc("immich-server", "ghcr.io/immich-app/immich-server:v1.119.0");
        server.ports = vec![PortMap {
            host: 2283,
            container: 2283,
            protocol: "http".into(),
        }];
        server.depends_on = vec!["database".into(), "redis".into()];
        server.health = Some(HealthSpec {
            path: "/api/server/ping".into(),
            port: 2283,
            scheme: String::new(),
            start_period: 120,
        });
        s.services = vec![
            server,
            svc("database", "docker.io/tensorchord/pgvecto-rs:pg14-v0.2.0"),
            svc("redis", "docker.io/redis:6.2-alpine"),
        ];
        s.primary_container = "naspanel-immich-server".into();
        s
    }

    #[test]
    fn parses_ps_json_lines_and_labels() {
        let out = concat!(
            r#"{"ID":"abc","Names":"/naspanel-jellyfin","Image":"jellyfin/jellyfin:10.10.3","State":"running","Status":"Up 2 hours (healthy)","Ports":"0.0.0.0:8096->8096/tcp","Labels":"com.docker.compose.project=naspanel-jellyfin,naspanel.managed=true,naspanel.app=jellyfin"}"#,
            "\n",
            r#"{"ID":"def","Names":"/old-thing","Image":"nginx","State":"exited","Status":"Exited (0)","Ports":"","Labels":"foo=bar"}"#,
            "\n"
        );
        let rows = parse_ps(out);
        assert_eq!(rows.len(), 2);
        assert!(rows[0].managed);
        assert_eq!(rows[0].app_key, "jellyfin");
        assert!(!rows[1].managed);
    }

    #[test]
    fn install_script_writes_compose_and_waits_primary() {
        let s = install_script(&multi()).unwrap();
        assert!(
            s.contains("| base64 -d > '/data/docker/immich/compose.yaml'"),
            "{s}"
        );
        assert!(
            s.contains("docker compose -p 'naspanel-immich' up -d"),
            "{s}"
        );
        assert!(
            s.contains("NAME='naspanel-immich-server'"),
            "应等主服务：{s}"
        );
    }

    #[test]
    #[test]
    fn pull_command_free_user_has_no_mirror() {
        let mut spec = multi();
        spec.mirror = false;
        let cmd = pull_command(&spec).unwrap();
        assert!(!cmd.contains("naspanel.online:8443"));
    }

    #[test]
    fn pull_command_covers_every_image_once() {
        let cmd = pull_command(&multi()).unwrap();
        // ghcr 保持原样
        assert!(
            cmd.contains("docker pull 'ghcr.io/immich-app/immich-server:v1.119.0'"),
            "{cmd}"
        );
        // Docker Hub 镜像优先走自建加速仓库，并保留官方源回退
        assert!(
            cmd.contains("docker pull 'naspanel.online:8443/tensorchord/pgvecto-rs:pg14-v0.2.0'"),
            "{cmd}"
        );
        assert!(cmd.contains("docker tag 'naspanel.online:8443/tensorchord/pgvecto-rs:pg14-v0.2.0' 'docker.io/tensorchord/pgvecto-rs:pg14-v0.2.0'"), "{cmd}");
        assert!(
            cmd.contains("docker pull 'docker.io/tensorchord/pgvecto-rs:pg14-v0.2.0'"),
            "{cmd}"
        );
        assert!(
            cmd.contains("docker pull 'naspanel.online:8443/library/redis:6.2-alpine'"),
            "{cmd}"
        );
        assert_eq!(cmd.matches("printf '==> 拉取 %s\\n'").count(), 3);
    }

    #[test]
    fn mirror_ref_only_maps_docker_hub() {
        assert_eq!(
            mirror_ref("redis:7-alpine").as_deref(),
            Some("naspanel.online:8443/library/redis:7-alpine")
        );
        assert_eq!(
            mirror_ref("docker.io/postgres:16-alpine").as_deref(),
            Some("naspanel.online:8443/library/postgres:16-alpine")
        );
        assert_eq!(mirror_ref("ghcr.io/gethomepage/homepage:latest"), None);
        assert_eq!(mirror_ref("lscr.io/linuxserver/jellyfin:latest"), None);
        assert_eq!(mirror_ref("127.0.0.1:5000/foo/bar:1"), None);
    }

    #[test]
    fn single_service_compose_missing_falls_back_to_run() {
        let mut sp = single();
        sp.compose_mode = "none".into();
        let s = install_script(&sp).unwrap();
        assert!(s.contains("docker run 'run'"), "{s}");
    }

    #[test]
    fn multi_service_without_compose_errors() {
        let mut sp = multi();
        sp.compose_mode = "none".into();
        let err = install_script(&sp).unwrap_err();
        assert!(err.contains("需要多个容器"), "{err}");
    }

    #[test]
    fn remove_script_removes_all_containers() {
        let s = remove_script(&multi(), false).unwrap();
        assert!(s.contains("docker compose -p 'naspanel-immich' down"));
        assert!(s.contains("docker rm -f 'naspanel-immich-server'"));
        assert!(s.contains("docker rm -f 'naspanel-database'"));
        assert!(s.contains("mv '/data/docker/immich'"));
        let keep = remove_script(&multi(), true).unwrap();
        assert!(!keep.contains("mv "));
    }

    #[test]
    fn update_script_pulls_all_and_can_rollback() {
        let s = update_script(&multi()).unwrap();
        assert_eq!(s.matches("docker pull").count(), 3);
        assert!(s.contains("--force-recreate"));
        assert!(
            s.contains("docker tag \"$OLD\" 'ghcr.io/immich-app/immich-server:v1.119.0'"),
            "{s}"
        );
        assert!(s.contains("已回滚到旧镜像"));
    }

    #[test]
    fn base64_roundtrip() {
        assert_eq!(base64_encode(b"hello"), "aGVsbG8=");
        assert_eq!(base64_encode(b"ab"), "YWI=");
    }
}
