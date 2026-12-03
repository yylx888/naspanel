//! 付费内容解密：服务端把 Plus 的 compose/docs/套件加密成 NPC1 文件，
//! 客户端拿到密钥后在同步阶段解密落盘，后续逻辑看到的仍是明文。

use std::path::Path;

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};

const MAGIC: &[u8; 4] = b"NPC1";
const NONCE_LEN: usize = 12;

pub fn is_encrypted(bytes: &[u8]) -> bool {
    bytes.len() > MAGIC.len() + NONCE_LEN && bytes.starts_with(MAGIC)
}

pub fn decrypt(key: &[u8; 32], data: &[u8]) -> Result<Vec<u8>, String> {
    if !is_encrypted(data) {
        return Ok(data.to_vec());
    }
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|e| format!("初始化解密器失败：{e}"))?;
    let nonce = Nonce::from_slice(&data[4..4 + NONCE_LEN]);
    cipher
        .decrypt(nonce, &data[4 + NONCE_LEN..])
        .map_err(|_| "解密失败：密钥不对或文件损坏".to_string())
}

#[derive(Serialize, Deserialize)]
struct CachedKey {
    key: String,
    exp: i64,
}

/// 取内容密钥（缓存 1 小时）；不在 Plus 授权时返回可读错误
pub fn key(base_url: &str, token: &str, cache_dir: &Path) -> Result<[u8; 32], String> {
    let path = cache_dir.join("content-key.json");
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(c) = serde_json::from_str::<CachedKey>(&text) {
            if c.exp - 60 > chrono::Utc::now().timestamp() {
                if let Ok(raw) = B64.decode(c.key.trim()) {
                    if raw.len() == 32 {
                        let mut k = [0u8; 32];
                        k.copy_from_slice(&raw);
                        return Ok(k);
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
    let raw = B64
        .decode(key_b64)
        .map_err(|e| format!("内容密钥格式不对：{e}"))?;
    if raw.len() != 32 {
        return Err("内容密钥长度不对".into());
    }
    let ttl = v.get("ttl").and_then(|t| t.as_i64()).unwrap_or(3600);
    let cached = CachedKey {
        key: key_b64.to_string(),
        exp: chrono::Utc::now().timestamp() + ttl,
    };
    if let Ok(s) = serde_json::to_string(&cached) {
        let _ = std::fs::create_dir_all(cache_dir);
        let _ = std::fs::write(&path, s);
    }
    let mut k = [0u8; 32];
    k.copy_from_slice(&raw);
    Ok(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decrypts_server_format() {
        // 用服务端同样的格式手工构造：NPC1 + nonce + AES-256-GCM 密文
        let key = [5u8; 32];
        let cipher = Aes256Gcm::new_from_slice(&key).unwrap();
        let nonce = [1u8; 12];
        let ct = cipher
            .encrypt(Nonce::from_slice(&nonce), &b"services: {}"[..])
            .unwrap();
        let mut data = Vec::new();
        data.extend_from_slice(MAGIC);
        data.extend_from_slice(&nonce);
        data.extend_from_slice(&ct);
        assert!(is_encrypted(&data));
        assert_eq!(decrypt(&key, &data).unwrap(), b"services: {}");
        assert!(decrypt(&[6u8; 32], &data).is_err());
        assert_eq!(decrypt(&key, b"plain").unwrap(), b"plain");
    }
}
