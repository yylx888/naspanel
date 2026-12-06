//! 云仓库客户端：拉 manifest → 验签 → 按权益过滤 → 增量下载模板文件。
//!
//! 服务端已按 token 档位过滤，客户端仍要验签：万一服务器被换掉，签名对不上就不落地。

use std::collections::BTreeMap;
use std::path::Path;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// 开发期公钥（正式发布前替换成生产密钥，见 server/README）
pub const DEFAULT_PUBLIC_KEY: &str = "AEUaWER7nzokQVVi8jNQU4x69nvXyg77BwlBOMjUu04=";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FileEntry {
    pub path: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub key: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub tier: String,
    pub file: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub files: Vec<FileEntry>,
    /// 目录展示元数据（服务端 manifest 带，旧服务端没有则为空）
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub score: i64,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Payload {
    pub repo_version: String,
    #[serde(default)]
    pub issued_at: i64,
    #[serde(default)]
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedManifest {
    pub payload: String,
    pub signature: String,
}

impl Payload {
    pub fn visible_to(&self, tier: &str) -> Vec<Item> {
        if tier == "plus" {
            self.items.clone()
        } else {
            self.items
                .iter()
                .filter(|i| i.tier == "base")
                .cloned()
                .collect()
        }
    }
}

/// 客户端缓存索引：key → 目录指纹 + 逐文件指纹
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Index {
    #[serde(default)]
    pub repo_version: String,
    #[serde(default)]
    pub items: BTreeMap<String, IndexEntry>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IndexEntry {
    pub sha256: String,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncReport {
    pub repo_version: String,
    pub total: usize,
    pub changed: Vec<String>,
    pub downloaded_files: usize,
    pub cache_dir: String,
}

/// 目录条目（只含展示元数据，不含文件内容）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogApp {
    pub key: String,
    pub kind: String,
    pub name: String,
    pub summary: String,
    pub category: String,
    pub version: String,
    pub tier: String,
    pub score: i64,
    pub image: String,
    pub verified: bool,
}

fn to_catalog(item: &Item) -> CatalogApp {
    CatalogApp {
        key: item
            .key
            .split_once(':')
            .map(|(_, k)| k.to_string())
            .unwrap_or_else(|| item.key.clone()),
        kind: item.kind.clone(),
        name: if item.name.is_empty() {
            item.key.clone()
        } else {
            item.name.clone()
        },
        summary: item.summary.clone(),
        category: item.category.clone(),
        version: item.version.clone(),
        tier: item.tier.clone(),
        score: item.score,
        image: item.image.clone(),
        verified: item.verified,
    }
}

/// 公开目录：未激活也能看到全部模板（只拉元数据，几百 KB）
pub fn fetch_catalog(
    base_url: &str,
    public_key_b64: &str,
) -> Result<(String, Vec<CatalogApp>), String> {
    let url = format!("{}/api/catalog", base_url.trim_end_matches('/'));
    let resp = ureq::get(&url)
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .map_err(|e| format!("拉取模板目录失败：{e}"))?;
    let text = resp
        .into_string()
        .map_err(|e| format!("读取目录失败：{e}"))?;
    let body: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("目录不是 JSON：{e}"))?;
    let signed: SignedManifest = serde_json::from_value(
        body.get("catalog")
            .cloned()
            .ok_or("目录响应缺少 catalog 字段")?,
    )
    .map_err(|e| format!("解析目录失败：{e}"))?;
    let payload = verify_manifest(public_key_b64, &signed)?;
    let apps = payload.items.iter().map(to_catalog).collect();
    Ok((payload.repo_version, apps))
}

/// 按需下载单个模板的文件，返回带完整 meta 的 RepoApp
pub fn fetch_app(
    base_url: &str,
    token: &str,
    public_key_b64: &str,
    tier: &str,
    cache_dir: &Path,
    key: &str,
) -> Result<RepoApp, String> {
    let text = std::fs::read_to_string(cache_dir.join("manifest.json"))
        .map_err(|_| "本地还没有模板目录，先点「同步模板」".to_string())?;
    let signed: SignedManifest =
        serde_json::from_str(&text).map_err(|e| format!("缓存损坏：{e}"))?;
    let payload = verify_manifest(public_key_b64, &signed)?;
    let item = payload
        .items
        .iter()
        .find(|i| {
            i.kind == "app"
                && (i.key == format!("app:{key}") || i.key.ends_with(&format!(":{key}")))
        })
        .ok_or_else(|| format!("模板不存在：{key}"))?;
    if item.tier == "plus" && tier != "plus" {
        return Err("这个模板属于 Plus 专属，升级后可用".into());
    }

    let mut index = load_index(cache_dir);
    for f in &item.files {
        download_file(base_url, token, item, f, cache_dir)?;
    }
    let entry = index.items.entry(item.key.clone()).or_default();
    entry.sha256 = item.sha256.clone();
    for f in &item.files {
        entry.files.insert(f.path.clone(), f.sha256.clone());
    }
    save_index(cache_dir, &index)?;

    let meta_path = cache_dir.join("files").join(&item.file).join("meta.json");
    let raw =
        std::fs::read_to_string(&meta_path).map_err(|e| format!("读取 meta.json 失败：{e}"))?;
    parse_meta(key, item, &raw)
}

pub fn verify_manifest(public_b64: &str, signed: &SignedManifest) -> Result<Payload, String> {
    let bytes = B64
        .decode(signed.payload.trim())
        .map_err(|e| format!("manifest payload 解码失败：{e}"))?;
    verify_b64(public_b64, &bytes, &signed.signature)?;
    serde_json::from_slice(&bytes).map_err(|e| format!("manifest 解析失败：{e}"))
}

pub fn verify_b64(public_b64: &str, payload: &[u8], signature_b64: &str) -> Result<(), String> {
    let pk = B64
        .decode(public_b64.trim())
        .map_err(|e| format!("公钥解码失败：{e}"))?;
    let pk: [u8; 32] = pk
        .as_slice()
        .try_into()
        .map_err(|_| "公钥长度必须是 32 字节")?;
    let key = VerifyingKey::from_bytes(&pk).map_err(|e| format!("公钥无效：{e}"))?;

    let sig = B64
        .decode(signature_b64.trim())
        .map_err(|e| format!("签名解码失败：{e}"))?;
    let sig: [u8; 64] = sig
        .as_slice()
        .try_into()
        .map_err(|_| "签名长度必须是 64 字节")?;
    key.verify_strict(payload, &Signature::from_bytes(&sig))
        .map_err(|_| "签名校验失败（数据被改过或公钥不对）".to_string())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn load_index(cache_dir: &Path) -> Index {
    let path = cache_dir.join("index.json");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn save_index(cache_dir: &Path, index: &Index) -> Result<(), String> {
    std::fs::create_dir_all(cache_dir).map_err(|e| format!("创建缓存目录失败：{e}"))?;
    let text = serde_json::to_string_pretty(index).map_err(|e| e.to_string())?;
    std::fs::write(cache_dir.join("index.json"), text).map_err(|e| format!("写索引失败：{e}"))
}

/// 该条目需要下载哪些文件（相对模板目录）
pub fn files_to_fetch(item: &Item, index: &Index) -> Vec<FileEntry> {
    let done = index.items.get(&item.key);
    item.files
        .iter()
        .filter(|f| match done.and_then(|e| e.files.get(&f.path)) {
            Some(sha) => sha != &f.sha256,
            None => true,
        })
        .cloned()
        .collect()
}

/// 下载并落盘（路径做了穿越防护）
pub fn download_file(
    base_url: &str,
    token: &str,
    item: &Item,
    file: &FileEntry,
    cache_dir: &Path,
) -> Result<(), String> {
    if file.path.contains("..") || file.path.starts_with('/') || file.path.contains('\\') {
        return Err(format!("模板文件路径不合法：{}", file.path));
    }
    let url = format!(
        "{}/api/file/{}/{}",
        base_url.trim_end_matches('/'),
        item.file,
        file.path
    );
    // 大量模板同步时偶发连接重置：网络类错误重试 3 次
    let mut attempt = 0;
    let resp = loop {
        attempt += 1;
        match ureq::get(&url)
            .set("Authorization", &format!("Bearer {token}"))
            .timeout(std::time::Duration::from_secs(60))
            .call()
        {
            Ok(r) => break r,
            Err(ureq::Error::Status(code, r)) if code >= 500 && attempt < 3 => {
                let _ = r.into_string();
                std::thread::sleep(std::time::Duration::from_millis(400 * attempt));
            }
            Err(ureq::Error::Transport(e)) if attempt < 3 => {
                let _ = e;
                std::thread::sleep(std::time::Duration::from_millis(400 * attempt));
            }
            Err(e) => return Err(format!("下载 {url} 失败：{e}")),
        }
    };
    let mut bytes: Vec<u8> = Vec::new();
    resp.into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("读取响应失败：{e}"))?;

    let got = sha256_hex(&bytes);
    if got != file.sha256 {
        return Err(format!(
            "文件校验失败：{}（期望 {}，实际 {got}）",
            file.path, file.sha256
        ));
    }

    // 付费内容：先验密文哈希，再用内容密钥解成明文落盘
    let bytes = if crate::content::is_encrypted(&bytes) {
        let key = crate::content::key(base_url, token, cache_dir)?;
        crate::content::decrypt(&key, &bytes)?
    } else {
        bytes
    };

    let dest = cache_dir.join("files").join(&item.file).join(&file.path);
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建目录失败：{e}"))?;
    }
    std::fs::write(&dest, &bytes).map_err(|e| format!("写文件失败：{e}"))?;
    Ok(())
}

/// 一次完整同步
pub fn sync(
    base_url: &str,
    token: &str,
    public_key_b64: &str,
    tier: &str,
    cache_dir: &Path,
) -> Result<SyncReport, String> {
    let url = format!("{}/api/manifest", base_url.trim_end_matches('/'));
    let resp = ureq::get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .map_err(|e| format!("拉取 manifest 失败：{e}"))?;
    let text = resp
        .into_string()
        .map_err(|e| format!("读取 manifest 响应失败：{e}"))?;
    let body: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("manifest 响应不是 JSON：{e}"))?;
    let signed: SignedManifest = serde_json::from_value(
        body.get("manifest")
            .cloned()
            .ok_or("manifest 响应缺少 manifest 字段")?,
    )
    .map_err(|e| format!("解析 manifest 失败：{e}"))?;

    let payload = verify_manifest(public_key_b64, &signed)?;
    let visible = payload.visible_to(tier);

    std::fs::create_dir_all(cache_dir).map_err(|e| format!("创建缓存目录失败：{e}"))?;
    std::fs::write(
        cache_dir.join("manifest.json"),
        serde_json::to_string_pretty(&signed).unwrap_or_default(),
    )
    .ok();

    let mut index = load_index(cache_dir);
    let mut changed = Vec::new();
    let mut downloaded = 0usize;

    for item in &visible {
        // 目录/套件元数据随 manifest 一起下发；套件很小，直接预取，应用文件按需下载
        if item.kind != "bundle" {
            continue;
        }
        let todo = files_to_fetch(item, &index);
        if todo.is_empty() && index.items.contains_key(&item.key) {
            continue;
        }
        for f in &todo {
            download_file(base_url, token, item, f, cache_dir)?;
            downloaded += 1;
        }
        let entry = index.items.entry(item.key.clone()).or_default();
        entry.sha256 = item.sha256.clone();
        for f in &item.files {
            entry.files.insert(f.path.clone(), f.sha256.clone());
        }
        changed.push(item.key.clone());
    }

    // 服务端已经删掉的条目，本地索引也清掉（缓存文件先留着，便于回滚）
    let alive: Vec<String> = visible.iter().map(|i| i.key.clone()).collect();
    index.items.retain(|k, _| alive.contains(k));
    index.repo_version = payload.repo_version.clone();
    save_index(cache_dir, &index)?;

    Ok(SyncReport {
        repo_version: payload.repo_version,
        total: visible.len(),
        changed,
        downloaded_files: downloaded,
        cache_dir: cache_dir.display().to_string(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoPort {
    #[serde(default)]
    pub name: String,
    pub container: u16,
    #[serde(default)]
    pub host: u16,
    #[serde(default = "default_http")]
    pub protocol: String,
    #[serde(default)]
    pub path: String,
}

fn default_http() -> String {
    "http".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoVolume {
    /// meta 里的短名，例如 config / media
    #[serde(default)]
    pub key: String,
    pub container: String,
    #[serde(default = "default_rw")]
    pub mode: String,
    /// 共享目录名：有值时直接用，不再拼应用名
    #[serde(default)]
    pub shared: String,
}

fn default_rw() -> String {
    "rw".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoEnv {
    pub key: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub secret: bool,
    /// 生成规则：目前支持 "base64-32"（安装时由客户端随机生成）
    #[serde(default)]
    pub generate: String,
    /// 官方要求必填
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RepoHealth {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub port: u16,
    #[serde(default)]
    pub start_period: u32,
    /// 健康检查协议（http/https），空为 http
    #[serde(default)]
    pub scheme: String,
}

/// 仓库里的一行模板（meta.json + manifest 元信息合并后的结果）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoApp {
    pub key: String,
    pub name: String,
    /// 热度分（0-100）
    #[serde(default)]
    pub score: i64,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub ports: Vec<RepoPort>,
    #[serde(default)]
    pub volumes: Vec<RepoVolume>,
    #[serde(default)]
    pub env: Vec<RepoEnv>,
    #[serde(default)]
    pub health: Option<RepoHealth>,
    #[serde(default)]
    pub docs: String,
    /// 多容器部署配方（原样透传给前端）
    #[serde(default)]
    pub recipe: Option<serde_json::Value>,
}

/// 从缓存里的 meta.json 拼出模板定义；字段缺失一律给安全默认值
pub fn parse_meta(key: &str, manifest: &Item, raw: &str) -> Result<RepoApp, String> {
    let v: serde_json::Value = serde_json::from_str(raw)
        .map_err(|e| format!("{} 的 meta.json 解析失败：{e}", manifest.key))?;
    let get_str = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();

    let mut ports = Vec::new();
    if let Some(arr) = v.get("ports").and_then(|x| x.as_array()) {
        for p in arr {
            ports.push(RepoPort {
                name: p
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or("web")
                    .to_string(),
                container: p.get("container").and_then(|x| x.as_u64()).unwrap_or(0) as u16,
                host: p.get("host").and_then(|x| x.as_u64()).unwrap_or(0) as u16,
                protocol: p
                    .get("protocol")
                    .and_then(|x| x.as_str())
                    .unwrap_or("http")
                    .to_string(),
                path: p
                    .get("path")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
            });
        }
    }

    let mut volumes = Vec::new();
    if let Some(arr) = v.get("volumes").and_then(|x| x.as_array()) {
        for vol in arr {
            volumes.push(RepoVolume {
                key: vol
                    .get("key")
                    .and_then(|x| x.as_str())
                    .unwrap_or("data")
                    .to_string(),
                container: vol
                    .get("container")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                mode: vol
                    .get("mode")
                    .and_then(|x| x.as_str())
                    .unwrap_or("rw")
                    .to_string(),
                shared: vol
                    .get("shared")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
            });
        }
    }

    let mut env = Vec::new();
    if let Some(arr) = v.get("env").and_then(|x| x.as_array()) {
        for e in arr {
            env.push(RepoEnv {
                key: e
                    .get("key")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                label: e
                    .get("label")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                default: e
                    .get("default")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                secret: e.get("secret").and_then(|x| x.as_bool()).unwrap_or(false),
                generate: e
                    .get("generate")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                required: e.get("required").and_then(|x| x.as_bool()).unwrap_or(false),
            });
        }
    }

    let health = v.get("health").map(|h| RepoHealth {
        path: h
            .get("path")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        port: h.get("port").and_then(|x| x.as_u64()).unwrap_or(0) as u16,
        start_period: h.get("timeout").and_then(|x| x.as_u64()).unwrap_or(60) as u32,
        scheme: h
            .get("scheme")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
    });

    let recipe = v.get("recipe").cloned();

    Ok(RepoApp {
        key: key.to_string(),
        score: v.get("score").and_then(|x| x.as_i64()).unwrap_or(0),
        name: if get_str("name").is_empty() {
            key.to_string()
        } else {
            get_str("name")
        },
        category: get_str("category"),
        summary: get_str("summary"),
        version: if manifest.version.is_empty() {
            get_str("version")
        } else {
            manifest.version.clone()
        },
        tier: if manifest.tier.is_empty() {
            get_str("tier")
        } else {
            manifest.tier.clone()
        },
        image: get_str("image"),
        ports,
        volumes,
        env,
        health,
        docs: get_str("docs"),
        recipe,
    })
}

/// 只问服务器「仓库现在是什么版本」（轮询用，比拉整份 manifest 轻）
pub fn remote_version(base_url: &str, token: &str) -> Result<String, String> {
    let url = format!("{}/api/version", base_url.trim_end_matches('/'));
    let resp = ureq::get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .map_err(|e| format!("查询仓库版本失败：{e}"))?;
    let text = resp
        .into_string()
        .map_err(|e| format!("读取响应失败：{e}"))?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("版本响应不是 JSON：{e}"))?;
    v.get("repo_version")
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "版本响应里没有 repo_version".to_string())
}

/// 本地缓存的仓库版本号
pub fn local_version(cache_dir: &Path) -> String {
    load_index(cache_dir).repo_version
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item() -> Item {
        Item {
            key: "app:jellyfin".into(),
            kind: "app".into(),
            version: "10.10.3".into(),
            tier: "base".into(),
            file: "apps/jellyfin".into(),
            sha256: "dir".into(),
            size: 10,
            files: vec![
                FileEntry {
                    path: "meta.json".into(),
                    sha256: "a".into(),
                    size: 1,
                },
                FileEntry {
                    path: "compose.yaml".into(),
                    sha256: "b".into(),
                    size: 1,
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn filters_by_tier() {
        let payload = Payload {
            repo_version: "v1".into(),
            issued_at: 0,
            items: vec![
                item(),
                Item {
                    tier: "plus".into(),
                    key: "app:moviepilot".into(),
                    ..item()
                },
            ],
        };
        assert_eq!(payload.visible_to("base").len(), 1);
        assert_eq!(payload.visible_to("plus").len(), 2);
    }

    #[test]
    fn first_sync_fetches_all_files() {
        let idx = Index::default();
        assert_eq!(files_to_fetch(&item(), &idx).len(), 2);
    }

    #[test]
    fn second_sync_skips_unchanged_files() {
        let mut idx = Index::default();
        let mut e = IndexEntry::default();
        e.files.insert("meta.json".into(), "a".into());
        e.files.insert("compose.yaml".into(), "b".into());
        idx.items.insert("app:jellyfin".into(), e);

        assert!(files_to_fetch(&item(), &idx).is_empty());

        // 改一个文件 → 只下这一个
        let mut changed = item();
        changed.files[1].sha256 = "b2".into();
        let todo = files_to_fetch(&changed, &idx);
        assert_eq!(todo.len(), 1);
        assert_eq!(todo[0].path, "compose.yaml");
    }

    #[test]
    fn rejects_path_traversal() {
        let bad = FileEntry {
            path: "../../etc/passwd".into(),
            sha256: "x".into(),
            size: 0,
        };
        let err = download_file(
            "http://127.0.0.1:1",
            "t",
            &item(),
            &bad,
            &std::path::PathBuf::from("."),
        )
        .unwrap_err();
        assert!(err.contains("不合法"), "{err}");
    }

    #[test]
    fn index_roundtrip() {
        let dir = crate::testutil::temp_dir("repo-index");
        let mut idx = Index::default();
        idx.repo_version = "20261201-abc".into();
        idx.items.insert(
            "app:jellyfin".into(),
            IndexEntry {
                sha256: "dir".into(),
                files: BTreeMap::from([("meta.json".to_string(), "a".to_string())]),
            },
        );
        save_index(&dir, &idx).unwrap();
        let back = load_index(&dir);
        assert_eq!(back.repo_version, idx.repo_version);
        assert_eq!(back.items["app:jellyfin"].files["meta.json"], "a");
    }

    #[test]
    fn parses_meta_into_repo_app() {
        let raw = r#"{
            "key":"jellyfin","name":"Jellyfin","category":"影音","summary":"开源媒体服务器",
            "version":"10.10.3","tier":"base","image":"jellyfin/jellyfin:10.10.3",
            "ports":[{"name":"webui","container":8096,"host":8096,"protocol":"http"}],
            "volumes":[{"key":"config","container":"/config"},
                       {"key":"media","container":"/media","mode":"ro","shared":"media"}],
            "env":[{"key":"TZ","label":"时区","default":"Asia/Shanghai"},
                   {"key":"PUID","label":"用户","default":"auto","secret":false}],
            "health":{"type":"http","port":8096,"path":"/health","timeout":120},
            "docs":"docs/README.md"
        }"#;
        let item = Item {
            key: "app:jellyfin".into(),
            kind: "app".into(),
            version: "10.10.3".into(),
            tier: "base".into(),
            file: "apps/jellyfin".into(),
            sha256: "x".into(),
            size: 1,
            files: vec![],
            ..Default::default()
        };
        let app = parse_meta("jellyfin", &item, raw).unwrap();
        assert_eq!(app.name, "Jellyfin");
        assert_eq!(app.category, "影音");
        assert_eq!(app.image, "jellyfin/jellyfin:10.10.3");
        assert_eq!(app.ports.len(), 1);
        assert_eq!(app.ports[0].container, 8096);
        assert_eq!(app.volumes.len(), 2);
        assert_eq!(app.volumes[1].shared, "media");
        assert_eq!(app.volumes[1].mode, "ro");
        assert_eq!(app.env[0].default, "Asia/Shanghai");
        assert_eq!(app.health.as_ref().unwrap().port, 8096);
        assert_eq!(app.health.as_ref().unwrap().start_period, 120);
    }

    /// 联网自测（默认跳过）：NASPANEL_BENCH_TOKEN 设置后跑
    /// cargo test --lib live_sync_and_fetch_one_app -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_sync_and_fetch_one_app() {
        let token = std::env::var("NASPANEL_BENCH_TOKEN").expect("需要 NASPANEL_BENCH_TOKEN");
        let base = std::env::var("NASPANEL_BENCH_BASE")
            .unwrap_or_else(|_| "https://naspanel.online".to_string());
        let dir = std::env::var("NASPANEL_BENCH_DIR")
            .map(std::path::PathBuf::from)
            .expect("需要 NASPANEL_BENCH_DIR");
        let _ = std::fs::remove_dir_all(&dir);

        let (ver, apps) = fetch_catalog(&base, DEFAULT_PUBLIC_KEY).unwrap();
        assert!(apps.len() > 2000, "目录条目太少：{}", apps.len());
        assert!(!apps[0].name.is_empty(), "目录缺少名称");
        println!(
            "catalog {} 条，repo {}，首条 {}",
            apps.len(),
            ver,
            apps[0].name
        );

        let rep = sync(&base, &token, DEFAULT_PUBLIC_KEY, "plus", &dir).unwrap();
        assert!(rep.total > 2000);
        let bundles = list_bundles(&dir);
        println!("同步完成 {} 条，套件 {} 个", rep.total, bundles.len());
        assert_eq!(bundles.len(), 3, "套件应同步 3 个");

        let app = fetch_app(&base, &token, DEFAULT_PUBLIC_KEY, "plus", &dir, "jellyfin").unwrap();
        assert_eq!(app.key, "jellyfin");
        assert!(!app.ports.is_empty(), "meta 没解析出端口");
        println!("按需下载 {} 成功：{} 个端口", app.name, app.ports.len());
    }

    #[test]
    fn meta_defaults_when_fields_missing() {
        let item = Item {
            key: "app:demo".into(),
            kind: "app".into(),
            version: "1.0.0".into(),
            tier: "plus".into(),
            file: "apps/demo".into(),
            sha256: "x".into(),
            size: 0,
            files: vec![],
            ..Default::default()
        };
        let app = parse_meta("demo", &item, r#"{"image":"demo:1"}"#).unwrap();
        assert_eq!(app.name, "demo");
        assert_eq!(app.version, "1.0.0");
        assert_eq!(app.tier, "plus");
        assert!(app.ports.is_empty());
        assert!(app.health.is_none());
    }

    #[test]
    fn rejects_bad_meta_json() {
        let item = Item {
            key: "app:bad".into(),
            kind: "app".into(),
            version: String::new(),
            tier: String::new(),
            file: "apps/bad".into(),
            sha256: "x".into(),
            size: 0,
            files: vec![],
            ..Default::default()
        };
        assert!(parse_meta("bad", &item, "not json").is_err());
    }

    #[test]
    fn verify_rejects_tampered_manifest() {
        use ed25519_dalek::Signer;
        let kp = crate::testutil::signer();
        let payload = Payload {
            repo_version: "v1".into(),
            issued_at: 0,
            items: vec![item()],
        };
        let bytes = serde_json::to_vec(&payload).unwrap();
        let mut signed = SignedManifest {
            payload: B64.encode(&bytes),
            signature: B64.encode(kp.sign(&bytes).to_bytes()),
        };
        assert!(verify_manifest(&B64.encode(kp.verifying_key().to_bytes()), &signed).is_ok());

        let mut tampered = bytes.clone();
        tampered[0] ^= 1;
        signed.payload = B64.encode(tampered);
        assert!(verify_manifest(&B64.encode(kp.verifying_key().to_bytes()), &signed).is_err());
    }
}

// ---------------- 套件（bundle） ----------------

#[derive(Clone, Serialize, Deserialize)]
pub struct BundleApp {
    #[serde(rename = "appKey")]
    pub app_key: String,
    #[serde(default)]
    pub role: String,
    #[serde(default = "one")]
    pub order: i64,
}

fn one() -> i64 {
    1
}

#[derive(Clone, Serialize, Deserialize)]
pub struct BundleDef {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub version: String,
    #[serde(default = "base_tier")]
    pub tier: String,
    #[serde(default)]
    pub apps: Vec<BundleApp>,
    /// 教程正文（bundle.json 里 docs 指向的 Markdown）
    #[serde(default)]
    pub docs: String,
}

fn base_tier() -> String {
    "base".to_string()
}

/// 读同步到本地的套件：files/bundles/<key>/bundle.json（+ docs/README.md）
pub fn list_bundles(cache_dir: &Path) -> Vec<BundleDef> {
    let root = cache_dir.join("files").join("bundles");
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(&root) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(dir.join("bundle.json")) else {
            continue;
        };
        let Ok(mut bundle) = serde_json::from_str::<BundleDef>(&text) else {
            continue;
        };
        // 教程单独读，缺了就留空（不阻断安装）
        let docs_path = dir.join("docs").join("README.md");
        if let Ok(docs) = std::fs::read_to_string(&docs_path) {
            bundle.docs = docs;
        }
        bundle.apps.sort_by_key(|a| a.order);
        out.push(bundle);
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

#[cfg(test)]
mod bundle_tests {
    use super::*;

    #[test]
    fn list_bundles_reads_definition_and_docs() {
        let dir = crate::testutil::temp_dir("bundles");
        let b = dir.join("files/bundles/demo");
        std::fs::create_dir_all(b.join("docs")).unwrap();
        std::fs::write(
            b.join("bundle.json"),
            r#"{"key":"demo","name":"演示套件","summary":"x","version":"1.2.3","tier":"plus",
                "apps":[{"appKey":"b","role":"r2","order":2},{"appKey":"a","role":"r1","order":1}],
                "docs":"docs/README.md"}"#,
        )
        .unwrap();
        std::fs::write(b.join("docs/README.md"), "# 教程\n第一步").unwrap();

        let list = list_bundles(&dir);
        assert_eq!(list.len(), 1);
        let b = &list[0];
        assert_eq!(b.key, "demo");
        assert_eq!(b.version, "1.2.3");
        assert_eq!(b.tier, "plus");
        // 按 order 排序
        assert_eq!(b.apps[0].app_key, "a");
        assert_eq!(b.apps[1].app_key, "b");
        assert!(b.docs.contains("第一步"));
    }
}
