//! 付费内容解密：服务端把 Plus 的 compose/docs/套件加密成 NPC2 文件，
//! 客户端拿到当前密钥后在同步阶段解密落盘，后续逻辑看到的仍是明文。

use std::path::Path;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};

const MAGIC_V1: &[u8; 4] = b"NPC1";
const MAGIC_V2: &[u8; 4] = b"NPC2";
const NONCE_LEN: usize = 12;

#[derive(Clone)]
pub struct ContentKey {
    pub id: String,
    pub key: [u8; 32],
}

pub fn is_encrypted(bytes: &[u8]) -> bool {
    bytes.len() > 4 + NONCE_LEN && (bytes.starts_with(MAGIC_V1) || bytes.starts_with(MAGIC_V2))
}

pub fn decrypt(ck: &ContentKey, data: &[u8]) -> Result<Vec<u8>, String> {
    if !is_encrypted(data) {
        return Ok(data.to_vec());
    }
    if data.starts_with(MAGIC_V1) {
        return decrypt_gcm(&ck.key, &data[4..4 + NONCE_LEN], &data[4 + NONCE_LEN..]);
    }
    let idlen = data[4] as usize;
    if data.len() < 5 + idlen + NONCE_LEN {
        return Err("密文格式损坏".into());
    }
    let id = String::from_utf8_lossy(&data[5..5 + idlen]).to_string();
    if !ck.id.is_empty() && id != ck.id {
        return Err(format!(
            "内容密钥版本不匹配（文件 {id} / 本地 {}），重新同步即可",
            ck.id
        ));
    }
    decrypt_gcm(
        &ck.key,
        &data[5 + idlen..5 + idlen + NONCE_LEN],
        &data[5 + idlen + NONCE_LEN..],
    )
}

fn decrypt_gcm(key: &[u8; 32], nonce: &[u8], ct: &[u8]) -> Result<Vec<u8>, String> {
    Aes256Gcm::new_from_slice(key)
        .map_err(|e| format!("初始化解密器失败：{e}"))?
        .decrypt(Nonce::from_slice(nonce), ct)
        .map_err(|_| "解密失败：密钥不对或文件损坏".to_string())
}

#[derive(Serialize, Deserialize)]
struct CachedKey {
    id: String,
    key: String,
    exp: i64,
}

/// 取内容密钥（缓存 1 小时）；不在 Plus 授权时返回可读错误
pub fn key(base_url: &str, token: &str, cache_dir: &Path) -> Result<ContentKey, String> {
    let path = cache_dir.join("content-key.json");
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(c) = serde_json::from_str::<CachedKey>(&text) {
            if c.exp - 60 > chrono::Utc::now().timestamp() {
                if let Ok(raw) = B64.decode(c.key.trim()) {
                    if raw.len() == 32 {
                        let mut k = [0u8; 32];
                        k.copy_from_slice(&raw);
                        return Ok(ContentKey { id: c.id, key: k });
                    }
                }
            }
        }
    }

    let url = format!("{}/api/content-key", base_url.trim_end_matches('/'));
    let resp = ureq::get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .timeout(std::time::Duration::from_secs(20))
        .call();
    let text = match resp {
        Ok(r) => r
            .into_string()
            .map_err(|e| format!("读取内容密钥失败：{e}"))?,
        Err(ureq::Error::Status(code, r)) => {
            let msg = r
                .into_string()
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| {
                    v.get("error")
                        .and_then(|e| e.as_str().map(|s| s.to_string()))
                })
                .unwrap_or_else(|| format!("HTTP {code}"));
            return Err(msg);
        }
        Err(e) => return Err(format!("内容密钥请求失败：{e}")),
    };
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("内容密钥响应解析失败：{e}"))?;
    let key_b64 = v
        .get("key")
        .and_then(|k| k.as_str())
        .ok_or("内容密钥响应里没有 key")?;
    let id = v
        .get("id")
        .and_then(|k| k.as_str())
        .unwrap_or("k1")
        .to_string();
    let raw = B64
        .decode(key_b64)
        .map_err(|e| format!("内容密钥格式不对：{e}"))?;
    if raw.len() != 32 {
        return Err("内容密钥长度不对".into());
    }
    let ttl = v.get("ttl").and_then(|t| t.as_i64()).unwrap_or(3600);
    let cached = CachedKey {
        id: id.clone(),
        key: key_b64.to_string(),
        exp: chrono::Utc::now().timestamp() + ttl,
    };
    if let Ok(s) = serde_json::to_string(&cached) {
        let _ = std::fs::create_dir_all(cache_dir);
        let _ = std::fs::write(&path, s);
    }
    let mut k = [0u8; 32];
    k.copy_from_slice(&raw);
    Ok(ContentKey { id, key: k })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enc_v2(id: &str, key: &[u8; 32], plain: &[u8]) -> Vec<u8> {
        let cipher = Aes256Gcm::new_from_slice(key).unwrap();
        let nonce = [1u8; 12];
        let ct = cipher.encrypt(Nonce::from_slice(&nonce), plain).unwrap();
        let idb = id.as_bytes();
        let mut data = Vec::new();
        data.extend_from_slice(MAGIC_V2);
        data.push(idb.len() as u8);
        data.extend_from_slice(idb);
        data.extend_from_slice(&nonce);
        data.extend_from_slice(&ct);
        data
    }

    #[test]
    fn decrypts_v2_and_rejects_wrong_id() {
        let key = [5u8; 32];
        let data = enc_v2("k2", &key, b"services: {}");
        assert!(is_encrypted(&data));
        let ck = ContentKey {
            id: "k2".into(),
            key,
        };
        assert_eq!(decrypt(&ck, &data).unwrap(), b"services: {}");
        let wrong = ContentKey {
            id: "k1".into(),
            key,
        };
        assert!(decrypt(&wrong, &data).is_err());
    }

    #[test]
    fn decrypts_legacy_v1() {
        let key = [6u8; 32];
        let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
        let nonce = [2u8; 12];
        let ct = cipher
            .encrypt(Nonce::from_slice(&nonce), &b"legacy"[..])
            .unwrap();
        let mut data = Vec::new();
        data.extend_from_slice(MAGIC_V1);
        data.extend_from_slice(&nonce);
        data.extend_from_slice(&ct);
        let ck = ContentKey {
            id: "k1".into(),
            key,
        };
        assert_eq!(decrypt(&ck, &data).unwrap(), b"legacy");
    }
}
