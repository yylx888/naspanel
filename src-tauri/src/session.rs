//! 设备会话：设备密钥对 + 短时会话令牌
//!
//! 目的：license 只用来证明授权，取模板时再用设备私钥换 15 分钟会话令牌。
//! license 文件被复制到别的机器上没有用，因为私钥在本机。

use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

const SESSION_TTL_SKEW: i64 = 60;

fn key_path(dir: &Path) -> PathBuf {
    dir.join("device.key")
}

fn session_path(dir: &Path) -> PathBuf {
    dir.join("session.json")
}

/// 读取或生成本机设备密钥（32 字节种子，base64 存盘）
fn load_or_create_seed(dir: &Path) -> Result<[u8; 32], String> {
    let path = key_path(dir);
    if let Ok(text) = std::fs::read_to_string(&path) {
        let raw = B64
            .decode(text.trim())
            .map_err(|e| format!("设备密钥损坏：{e}"))?;
        if raw.len() == 32 {
            let mut seed = [0u8; 32];
            seed.copy_from_slice(&raw);
            return Ok(seed);
        }
    }
    let mut seed = [0u8; 32];
    getrandom::getrandom(&mut seed).map_err(|e| format!("生成设备密钥失败：{e}"))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("创建目录失败：{e}"))?;
    std::fs::write(&path, B64.encode(seed)).map_err(|e| format!("保存设备密钥失败：{e}"))?;
    Ok(seed)
}

/// 本机设备公钥（base64）
pub fn device_public(dir: &Path) -> Result<String, String> {
    let seed = load_or_create_seed(dir)?;
    let vk: VerifyingKey = SigningKey::from_bytes(&seed).verifying_key();
    Ok(B64.encode(vk.to_bytes()))
}

/// 用设备私钥对消息签名
fn sign(dir: &Path, msg: &str) -> Result<String, String> {
    let seed = load_or_create_seed(dir)?;
    let sk = SigningKey::from_bytes(&seed);
    Ok(B64.encode(sk.sign(msg.as_bytes()).to_bytes()))
}

#[derive(Serialize, Deserialize)]
struct CachedSession {
    token: String,
    exp: i64,
    /// license 指纹（code）；换了授权码就不复用旧会话
    #[serde(default)]
    code: String,
}

fn load_cached(dir: &Path, code: &str) -> Option<CachedSession> {
    let text = std::fs::read_to_string(session_path(dir)).ok()?;
    let s: CachedSession = serde_json::from_str(&text).ok()?;
    if s.code != code {
        return None;
    }
    if s.exp - SESSION_TTL_SKEW > chrono::Utc::now().timestamp() {
        Some(s)
    } else {
        None
    }
}

/// 从 license token 的 payload 里取授权码，取不到就用 token 哈希兜底
fn license_code(license_token: &str) -> String {
    if let Some((payload, _)) = license_token.split_once('.') {
        if let Ok(raw) = B64.decode(payload) {
            if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&raw) {
                if let Some(code) = v.get("code").and_then(|c| c.as_str()) {
                    return code.to_string();
                }
            }
        }
    }
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(license_token.as_bytes()))
}

/// 换会话令牌
/// - 网络错误：回落到原始 license（老服务端/断网也能用）
/// - 授权错误（403/401）：直接报错，不回落（防止 license 被复制到别的电脑继续用）
pub fn auth_token(
    base_url: &str,
    license_token: &str,
    key_dir: &Path,
    cache_dir: &Path,
) -> Result<String, String> {
    let code = license_code(license_token);
    if let Some(c) = load_cached(cache_dir, &code) {
        return Ok(c.token);
    }
    match new_session(base_url, license_token, &code, key_dir, cache_dir) {
        Ok(c) => Ok(c.token),
        Err(SessionError::Net(_)) => Ok(license_token.to_string()),
        Err(SessionError::Auth(msg)) => Err(msg),
    }
}

enum SessionError {
    /// 网络/服务不可达：可以回落
    Net(String),
    /// 服务端拒绝：不能回落
    Auth(String),
}

fn new_session(
    base_url: &str,
    license_token: &str,
    code: &str,
    key_dir: &Path,
    cache_dir: &Path,
) -> Result<CachedSession, SessionError> {
    let (payload, signature) = license_token
        .split_once('.')
        .ok_or_else(|| SessionError::Net("license 格式不对".into()))?;
    let device_pub = device_public(key_dir).map_err(SessionError::Net)?;
    let ts = chrono::Utc::now().timestamp();
    let mut nonce_raw = [0u8; 16];
    getrandom::getrandom(&mut nonce_raw)
        .map_err(|e| SessionError::Net(format!("生成随机数失败：{e}")))?;
    let nonce = nonce_raw
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let msg = format!("session|{payload}|{ts}|{nonce}");
    let sig = sign(key_dir, &msg).map_err(SessionError::Net)?;

    let url = format!("{}/api/session", base_url.trim_end_matches('/'));
    let body = serde_json::json!({
        "license": { "payload": payload, "signature": signature },
        "device_pub": device_pub,
        "ts": ts,
        "nonce": nonce,
        "sig": sig,
    });
    let resp = ureq::post(&url)
        .set("Content-Type", "application/json")
        .timeout(std::time::Duration::from_secs(15))
        .send_string(&body.to_string());
    let value: serde_json::Value = match resp {
        Ok(r) => {
            let t = r
                .into_string()
                .map_err(|e| SessionError::Net(format!("会话响应读取失败：{e}")))?;
            serde_json::from_str(&t)
                .map_err(|e| SessionError::Net(format!("会话响应解析失败：{e}")))?
        }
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
            return Err(SessionError::Auth(msg));
        }
        Err(e) => return Err(SessionError::Net(format!("会话请求失败：{e}"))),
    };
    let token = value
        .get("token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| SessionError::Net("会话响应里没有 token".into()))?
        .to_string();
    let exp = value
        .get("expires_at")
        .and_then(|v| v.as_i64())
        .unwrap_or_else(|| chrono::Utc::now().timestamp() + 900);
    let cached = CachedSession {
        token,
        exp,
        code: code.to_string(),
    };
    if let Ok(text) = serde_json::to_string(&cached) {
        let _ = std::fs::create_dir_all(cache_dir);
        let _ = std::fs::write(session_path(cache_dir), text);
    }
    Ok(cached)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_key_is_stable_and_public_matches() {
        let dir = std::env::temp_dir().join(format!("np-sess-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = device_public(&dir).unwrap();
        let b = device_public(&dir).unwrap();
        assert_eq!(a, b);
        let raw = B64.decode(a).unwrap();
        assert_eq!(raw.len(), 32);
    }

    #[test]
    fn cached_session_is_reused_until_expiry() {
        let dir = std::env::temp_dir().join(format!("np-sess2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cached = CachedSession {
            token: "sess1.x.y".into(),
            exp: chrono::Utc::now().timestamp() + 600,
            code: "NP-PLUS-TEST".into(),
        };
        std::fs::write(session_path(&dir), serde_json::to_string(&cached).unwrap()).unwrap();
        // license 的 payload 不是合法 base64 时，用 token 哈希作指纹
        // 这里换成合法 payload 才能命中缓存
        let payload = B64.encode(serde_json::json!({ "code": "NP-PLUS-TEST" }).to_string());
        let token = format!("{payload}.sig");
        assert_eq!(
            auth_token("http://127.0.0.1:9", &token, &dir, &dir).unwrap(),
            "sess1.x.y"
        );
    }
}
