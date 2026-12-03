//! 授权客户端：采集 NAS 机器码 → 调授权服务 → 验签落盘 → 按权益开通功能。

use std::path::Path;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::repo_client::verify_b64;
use crate::ssh::SshClient;

/// 内置授权服务器地址（写死，客户端界面上不暴露、不可改）
/// 换服务器：改这一行后重新打包，或打包时用环境变量 NASPANEL_SERVER 覆盖
pub const DEFAULT_BASE_URL: &str = "https://naspanel.online";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LicensePayload {
    pub code: String,
    pub machine_id: String,
    pub tier: String,
    #[serde(default)]
    pub entitlements: Vec<String>,
    pub issued_at: i64,
    pub update_until: i64,
    #[serde(default)]
    pub devices_allowed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedLicense {
    pub payload: String,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LicenseInfo {
    pub code: String,
    pub machine_id: String,
    pub tier: String,
    pub entitlements: Vec<String>,
    pub issued_at: i64,
    pub update_until: i64,
    pub devices_allowed: u32,
    /// 原始签名串（同步仓库时当 Bearer token 用）
    pub token: String,
}

/// 机器码：/etc/machine-id + 系统盘序列号，取 sha256 前 8 位并分两组
pub fn machine_code_from_raw(raw: &str) -> String {
    let hex = format!("{:x}", Sha256::digest(raw.trim().as_bytes())).to_uppercase();
    format!("{}-{}", &hex[0..4], &hex[4..8])
}

pub fn parse_and_verify(
    public_b64: &str,
    signed: &SignedLicense,
) -> Result<LicensePayload, String> {
    let bytes = B64
        .decode(signed.payload.trim())
        .map_err(|e| format!("license 解码失败：{e}"))?;
    verify_b64(public_b64, &bytes, &signed.signature)?;
    serde_json::from_slice(&bytes).map_err(|e| format!("license 解析失败：{e}"))
}

impl LicenseInfo {
    pub fn from_signed(public_b64: &str, signed: &SignedLicense) -> Result<Self, String> {
        let p = parse_and_verify(public_b64, signed)?;
        Ok(Self {
            code: p.code,
            machine_id: p.machine_id,
            tier: p.tier,
            entitlements: p.entitlements,
            issued_at: p.issued_at,
            update_until: p.update_until,
            devices_allowed: p.devices_allowed,
            token: format!("{}.{}", signed.payload, signed.signature),
        })
    }

    pub fn has(&self, entitlement: &str) -> bool {
        self.entitlements.iter().any(|e| e == entitlement)
    }
}

pub fn load(path: &Path, public_b64: &str) -> Option<LicenseInfo> {
    let text = std::fs::read_to_string(path).ok()?;
    let info: LicenseInfo = serde_json::from_str(&text).ok()?;
    // 落盘内容也要验签，防止本地被改
    let mut parts = info.token.splitn(2, '.');
    let signed = SignedLicense {
        payload: parts.next()?.to_string(),
        signature: parts.next()?.to_string(),
    };
    LicenseInfo::from_signed(public_b64, &signed).ok()
}

pub fn save(path: &Path, info: &LicenseInfo) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建目录失败：{e}"))?;
    }
    let text = serde_json::to_string_pretty(info).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("保存授权失败：{e}"))
}

/// 通过 SSH 采集机器码
pub fn machine_code(client: &SshClient) -> Result<String, String> {
    let script = "printf '%s|' \"$(cat /etc/machine-id 2>/dev/null || hostname)\"; \
                  (lsblk -no SERIAL 2>/dev/null || true) | head -1";
    let (code, out) = client.exec(script)?;
    if code != 0 {
        return Err(format!("采集机器码失败（退出码 {code}）：{}", out.trim()));
    }
    if out.trim().is_empty() {
        return Err("采集机器码失败：NAS 没返回 machine-id".into());
    }
    Ok(machine_code_from_raw(&out))
}

fn post_json(url: &str, body: &serde_json::Value) -> Result<serde_json::Value, String> {
    let resp = ureq::post(url)
        .set("content-type", "application/json")
        .timeout(std::time::Duration::from_secs(20))
        .send_string(&body.to_string());
    let resp = match resp {
        Ok(r) => r,
        Err(ureq::Error::Status(code, r)) => {
            // 把服务端的错误原文带出来，比 "status code 400" 有用得多
            let detail = r.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<serde_json::Value>(&detail)
                .ok()
                .and_then(|v| {
                    v.get("error")
                        .and_then(|e| e.as_str())
                        .map(|s| s.to_string())
                })
                .unwrap_or(detail);
            return Err(format!("服务端拒绝（HTTP {code}）：{msg}"));
        }
        Err(e) => return Err(format!("请求 {url} 失败：{e}")),
    };
    let text = resp
        .into_string()
        .map_err(|e| format!("读取服务端响应失败：{e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("服务端返回不是 JSON：{e}"))
}

fn take_license(resp: &serde_json::Value) -> Result<SignedLicense, String> {
    if resp.get("ok").and_then(|v| v.as_bool()) == Some(false) {
        let msg = resp
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("未知错误");
        return Err(msg.to_string());
    }
    let lic = resp.get("license").ok_or("响应里没有 license")?;
    serde_json::from_value(lic.clone()).map_err(|e| format!("解析 license 失败：{e}"))
}

pub fn activate(
    base_url: &str,
    code: &str,
    machine_id: &str,
    public_b64: &str,
) -> Result<LicenseInfo, String> {
    activate_with_email(base_url, code, machine_id, "", public_b64, "")
}

/// 带注册邮箱的激活：邮箱会存进服务端的激活记录，方便后期核对
pub fn activate_with_email(
    base_url: &str,
    code: &str,
    machine_id: &str,
    email: &str,
    public_b64: &str,
    device_pub: &str,
) -> Result<LicenseInfo, String> {
    let url = format!("{}/api/activate", base_url.trim_end_matches('/'));
    let body = serde_json::json!({ "code": code, "machine_id": machine_id, "email": email, "device_pub": device_pub });
    let resp = post_json(&url, &body)?;
    let signed = take_license(&resp)?;
    LicenseInfo::from_signed(public_b64, &signed)
}

pub fn rebind(
    base_url: &str,
    code: &str,
    machine_id: &str,
    public_b64: &str,
    device_pub: &str,
) -> Result<LicenseInfo, String> {
    let url = format!("{}/api/rebind", base_url.trim_end_matches('/'));
    let body =
        serde_json::json!({ "code": code, "machine_id": machine_id, "device_pub": device_pub });
    let resp = post_json(&url, &body)?;
    let signed = take_license(&resp)?;
    LicenseInfo::from_signed(public_b64, &signed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Signer;

    fn sign(
        public_and_signing: &ed25519_dalek::SigningKey,
        p: &LicensePayload,
    ) -> (String, SignedLicense) {
        let bytes = serde_json::to_vec(p).unwrap();
        let signed = SignedLicense {
            payload: B64.encode(&bytes),
            signature: B64.encode(public_and_signing.sign(&bytes).to_bytes()),
        };
        (
            B64.encode(public_and_signing.verifying_key().to_bytes()),
            signed,
        )
    }

    fn payload() -> LicensePayload {
        LicensePayload {
            code: "NP-PLUS-AAAA-BBBB".into(),
            machine_id: "AB12-CD34".into(),
            tier: "plus".into(),
            entitlements: vec!["base_templates".into(), "bundles".into()],
            issued_at: 100,
            update_until: 200,
            devices_allowed: 3,
        }
    }

    #[test]
    fn machine_code_is_stable_and_formatted() {
        let a = machine_code_from_raw("abc123|SERIAL1");
        let b = machine_code_from_raw("abc123|SERIAL1");
        assert_eq!(a, b);
        assert_eq!(a.len(), 9);
        assert_eq!(&a[4..5], "-");
        assert_ne!(a, machine_code_from_raw("abc123|SERIAL2"));
    }

    #[test]
    fn parses_and_verifies_license() {
        let kp = crate::testutil::signer();
        let (pub_b64, signed) = sign(&kp, &payload());
        let info = LicenseInfo::from_signed(&pub_b64, &signed).unwrap();
        assert_eq!(info.tier, "plus");
        assert!(info.has("bundles"));
        assert!(!info.has("backup_migrate"));
    }

    #[test]
    fn rejects_tampered_license() {
        let kp = crate::testutil::signer();
        let (pub_b64, mut signed) = sign(&kp, &payload());
        let mut bytes = B64.decode(&signed.payload).unwrap();
        bytes[3] ^= 0x01;
        signed.payload = B64.encode(bytes);
        assert!(LicenseInfo::from_signed(&pub_b64, &signed).is_err());
    }

    #[test]
    fn save_load_roundtrip_and_tamper_detection() {
        let dir = crate::testutil::temp_dir("license-client");
        let path = dir.join("license.json");
        let kp = crate::testutil::signer();
        let (pub_b64, signed) = sign(&kp, &payload());
        let info = LicenseInfo::from_signed(&pub_b64, &signed).unwrap();
        save(&path, &info).unwrap();

        let back = load(&path, &pub_b64).unwrap();
        assert_eq!(back.code, info.code);

        // 改缓存里的 tier 字段没用：档位以 token 为准，重新验签后仍是 plus
        let text = std::fs::read_to_string(&path).unwrap();
        let base_text = text.replace("\"tier\": \"plus\"", "\"tier\": \"base\"");
        std::fs::write(&path, &base_text).unwrap();
        assert_eq!(load(&path, &pub_b64).unwrap().tier, "plus");

        // 改 token 本身 → 验签失败 → 视为无授权
        let mut v: serde_json::Value = serde_json::from_str(&base_text).unwrap();
        let token = v["token"].as_str().unwrap().to_string();
        let mut parts = token.splitn(2, '.');
        let payload_b64 = parts.next().unwrap().to_string();
        let sig = parts.next().unwrap().to_string();
        let mut bytes = B64.decode(&payload_b64).unwrap();
        bytes[9] ^= 0x04;
        v["token"] = serde_json::Value::String(format!("{}.{}", B64.encode(bytes), sig));
        std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
        assert!(load(&path, &pub_b64).is_none());
    }

    #[test]
    fn expired_update_does_not_break_usage() {
        // 到期只影响"能否拉新模板"，license 本身仍有效
        let kp = crate::testutil::signer();
        let mut p = payload();
        p.update_until = 1;
        let (pub_b64, signed) = sign(&kp, &p);
        assert!(LicenseInfo::from_signed(&pub_b64, &signed).is_ok());
    }
}
