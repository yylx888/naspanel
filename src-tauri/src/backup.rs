//! 备份 / 恢复 / 迁移：用 NAS 上的 tar 打包数据目录，sha256 留痕，恢复前停容器。
//!
//! 只备份"这个应用自己的数据目录"，不动系统盘；恢复会先停容器再解包，避免半写状态。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSpec {
    pub app_key: String,
    /// 要打包的数据目录（宿主绝对路径）
    pub data_dir: String,
    /// 备份存放目录（宿主绝对路径）
    pub backup_dir: String,
    /// 恢复时要停/启的容器名
    #[serde(default)]
    pub container: String,
    /// 恢复后是否用 compose 重新拉起
    #[serde(default)]
    pub project: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackupEntry {
    pub file: String,
    pub size: u64,
    pub mtime: i64,
    #[serde(default)]
    pub sha256: String,
}

fn valid_ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 63
        && s.chars()
            .next()
            .map(|c| c.is_ascii_alphanumeric())
            .unwrap_or(false)
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-')
}

fn sq(s: &str) -> String {
    s.replace('\'', "'\\''")
}

/// 打包：tar.gz + 记录大小与 sha256，输出一行 JSON
pub fn create_script(spec: &BackupSpec) -> String {
    let key = spec.app_key.replace('\'', "");
    format!(
        r#"set -e
mkdir -p '{backup}'
TS=$(date +%Y%m%d-%H%M%S)
FILE='{backup}/{key}-'"$TS"'.tar.gz'
tar -czf "$FILE" -C '{data}' .
SIZE=$(stat -c %s "$FILE")
SHA=$(sha256sum "$FILE" | cut -d' ' -f1)
printf '{{"file":"%s","size":%s,"sha256":"%s"}}\n' "$FILE" "$SIZE" "$SHA"
"#,
        backup = sq(&spec.backup_dir),
        data = sq(&spec.data_dir),
        key = key
    )
}

/// 列表：只有 .tar.gz，按时间倒序
pub fn list_script(backup_dir: &str) -> String {
    format!(
        r#"ls -ln --time-style=+%s '{dir}' 2>/dev/null | awk '$NF ~ /\.tar\.gz$/ {{printf "%s|%s|%s\n", $NF, $5, $6}}'
"#,
        dir = sq(backup_dir)
    )
}

pub fn parse_list(raw: &str, backup_dir: &str) -> Vec<BackupEntry> {
    let mut v: Vec<BackupEntry> = raw
        .lines()
        .filter_map(|line| {
            let mut it = line.trim().split('|');
            let name = it.next()?.to_string();
            // 只在客户端也过滤一次：列目录的命令万一被改，别把别的文件当备份
            if !name.ends_with(".tar.gz") {
                return None;
            }
            let size = it.next()?.parse::<u64>().ok()?;
            let mtime = it.next()?.parse::<i64>().unwrap_or(0);
            Some(BackupEntry {
                file: format!("{}/{}", backup_dir.trim_end_matches('/'), name),
                size,
                mtime,
                sha256: String::new(),
            })
        })
        .collect();
    v.sort_by(|a, b| b.mtime.cmp(&a.mtime));
    v
}

/// 恢复：停容器 → 解包 → 重新拉起
pub fn restore_script(spec: &BackupSpec, backup_file: &str) -> String {
    let mut s = String::from("set -e\n");
    s.push_str(&format!(
        "[ -f '{}' ] || {{ echo '备份文件不存在'; exit 4; }}\n",
        sq(backup_file)
    ));
    if !spec.container.is_empty() {
        s.push_str(&format!(
            "docker stop '{}' >/dev/null 2>&1 || true\n",
            sq(&spec.container)
        ));
    }
    s.push_str(&format!("mkdir -p '{}'\n", sq(&spec.data_dir)));
    s.push_str(&format!(
        "tar -xzf '{}' -C '{}'\n",
        sq(backup_file),
        sq(&spec.data_dir)
    ));
    s.push_str(&format!("echo '已恢复到 {}'\n", sq(&spec.data_dir)));

    match spec.project.as_deref().filter(|p| !p.is_empty()) {
        Some(project) => {
            if !valid_ident(project) {
                return format!("echo '非法项目名'; exit 6\n");
            }
            s.push_str(&format!(
                "cd '{}' && docker compose -p '{}' up -d --remove-orphans\n",
                sq(&spec.data_dir),
                sq(project)
            ))
        }
        None => {
            if !spec.container.is_empty() {
                s.push_str(&format!(
                    "docker start '{}' >/dev/null 2>&1 || true\n",
                    sq(&spec.container)
                ));
            }
        }
    }
    s.push_str("echo done\n");
    s
}

pub fn delete_script(backup_file: &str) -> String {
    format!("rm -f '{}' && echo deleted\n", sq(backup_file))
}

/// 迁移到另一台 NAS：在目标机执行「建目录 + 解包 + 起容器」
/// （传输由客户端用 scp 完成，这里只负责落地）
pub fn import_script(spec: &BackupSpec, remote_file: &str) -> String {
    let mut s = restore_script(spec, remote_file);
    s.push_str(&format!("echo 'migrated to {}'\n", sq(&spec.app_key)));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> BackupSpec {
        BackupSpec {
            app_key: "jellyfin".into(),
            data_dir: "/data/docker/jellyfin".into(),
            backup_dir: "/data/docker/backups".into(),
            container: "naspanel-jellyfin".into(),
            project: Some("naspanel-jellyfin".into()),
        }
    }

    #[test]
    fn create_script_packs_and_reports_json() {
        let s = create_script(&spec());
        assert!(s.contains("tar -czf \"$FILE\" -C '/data/docker/jellyfin' ."));
        assert!(s.contains("sha256sum \"$FILE\""));
        assert!(s.contains("mkdir -p '/data/docker/backups'"));
        assert!(
            s.contains(r#"printf '{"file":"%s","size":%s,"sha256":"%s"}\n'"#),
            "{s}"
        );
    }

    #[test]
    fn list_script_filters_tar_gz() {
        let s = list_script("/data/docker/backups");
        assert!(s.contains("/\\.tar\\.gz$/"), "{s}");
    }

    #[test]
    fn parse_list_sorts_by_time_desc() {
        let raw = "jellyfin-1.tar.gz|1024|1700000100\njellyfin-2.tar.gz|2048|1700000200\nignore.txt|1|1700000300\n";
        let v = parse_list(raw, "/bk");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].file, "/bk/jellyfin-2.tar.gz");
        assert_eq!(v[0].size, 2048);
        assert_eq!(v[1].mtime, 1_700_000_100);
    }

    #[test]
    fn restore_stops_extracts_and_restarts() {
        let s = restore_script(&spec(), "/bk/jellyfin-1.tar.gz");
        let stop = s
            .find("docker stop 'naspanel-jellyfin'")
            .expect("要先停容器");
        let extract = s.find("tar -xzf").expect("要解包");
        assert!(stop < extract, "顺序必须是先停再解包：{s}");
        assert!(s.contains("docker compose -p 'naspanel-jellyfin' up -d"));
    }

    #[test]
    fn restore_without_compose_falls_back_to_start() {
        let mut sp = spec();
        sp.project = None;
        let s = restore_script(&sp, "/bk/a.tar.gz");
        assert!(s.contains("docker start 'naspanel-jellyfin'"));
        assert!(!s.contains("docker compose"));
    }

    #[test]
    fn rejects_missing_backup_file() {
        let s = restore_script(&spec(), "/bk/nope.tar.gz");
        assert!(s.contains("[ -f '/bk/nope.tar.gz' ]"));
    }

    #[test]
    fn escapes_single_quotes_in_paths() {
        let mut sp = spec();
        sp.data_dir = "/data/o'brien".into();
        let s = create_script(&sp);
        assert!(s.contains("/data/o'\\''brien"), "{s}");
    }

    #[test]
    fn import_script_marks_migration() {
        let s = import_script(&spec(), "/tmp/jellyfin-1.tar.gz");
        assert!(s.contains("migrated to jellyfin"));
    }
}
