use crate::manifest::ComponentManifest;
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SupplyChainError {
    #[error("offline policy blocked external fetch for component '{0}'")]
    OfflineBlocked(String),
    #[error("invalid hex encoding for {field}: {reason}")]
    InvalidHex { field: &'static str, reason: String },
    #[error("invalid Ed25519 public key: {0}")]
    InvalidPublicKey(String),
    #[error("Ed25519 signature verification failed; execution aborted")]
    SignatureInvalid,
    #[error("invalid manifest JSON: {0}")]
    InvalidManifest(#[from] serde_json::Error),
    #[error("I/O error verifying artifact: {0}")]
    Io(#[from] std::io::Error),
    #[error("unverified download blocked for '{0}' (provide --manifest, a SHA256 override, or pass --allow-unverified-download)")]
    UnverifiedBlocked(String),
    #[error("SHA256 mismatch (got={actual}, expected={expected}); tampered file purged")]
    HashMismatch { actual: String, expected: String },
}

/// 涉密/离线模式硬门禁：只要启用 --offline，任何外部拉取在发起网络请求前即被阻断
pub fn enforce_offline_policy(offline: bool, component: &str) -> Result<(), SupplyChainError> {
    if offline {
        return Err(SupplyChainError::OfflineBlocked(component.to_string()));
    }
    Ok(())
}

/// 使用 Ed25519 strict 模式校验组件清单签名（防签名可延展攻击），通过后解析清单
pub fn verify_and_parse_manifest(
    pubkey_hex: &str,
    manifest_bytes: &[u8],
    sig_hex: &str,
) -> Result<ComponentManifest, SupplyChainError> {
    let pub_bytes: [u8; 32] = decode_fixed_hex(pubkey_hex, "public_key")?;
    let sig_bytes: [u8; 64] = decode_fixed_hex(sig_hex, "signature")?;

    let vk = VerifyingKey::from_bytes(&pub_bytes)
        .map_err(|e| SupplyChainError::InvalidPublicKey(e.to_string()))?;
    let sig = Signature::from_bytes(&sig_bytes);

    vk.verify_strict(manifest_bytes, &sig)
        .map_err(|_| SupplyChainError::SignatureInvalid)?;

    let manifest: ComponentManifest = serde_json::from_slice(manifest_bytes)?;
    Ok(manifest)
}

/// 流式校验本地文件 SHA256；若不匹配，立即删除该可疑产物防止残留在磁盘上
pub fn verify_file_sha256_or_purge(
    path: &Path,
    expected_hex: &str,
) -> Result<String, SupplyChainError> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    let _check_valid: [u8; 32] = decode_fixed_hex(&expected, "expected_sha256")?;

    let actual = compute_file_sha256(path)?;
    if actual != expected {
        let _ = fs::remove_file(path);
        return Err(SupplyChainError::HashMismatch { actual, expected });
    }
    Ok(actual)
}


/// 零信任产物校验策略：
/// - 若提供了预期 SHA256，则强制校验（不匹配立即销毁）；
/// - 若未提供预期 SHA256 且未开启 allow_unverified，则立即销毁产物并拒绝执行；
/// - 若显式开启 allow_unverified，仍会计算并返回真实 SHA256 写入审计信封。
pub fn verify_or_enforce_policy(
    component: &str,
    path: &Path,
    expected_sha256: Option<&str>,
    allow_unverified: bool,
) -> Result<(String, bool), SupplyChainError> {
    if let Some(expected) = expected_sha256 {
        let verified_hash = verify_file_sha256_or_purge(path, expected)?;
        return Ok((verified_hash, true));
    }
    if !allow_unverified {
        let _ = fs::remove_file(path);
        return Err(SupplyChainError::UnverifiedBlocked(component.to_string()));
    }
    let actual = compute_file_sha256(path)?;
    Ok((actual, false))
}

pub fn compute_file_sha256(path: &Path) -> Result<String, std::io::Error> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65_536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(encode_hex(&hasher.finalize()))
}

pub fn encode_hex(bytes: &[u8]) -> String {
    const LUT: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(LUT[(b >> 4) as usize] as char);
        out.push(LUT[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn decode_fixed_hex<const N: usize>(
    raw: &str,
    field: &'static str,
) -> Result<[u8; N], SupplyChainError> {
    let s = raw.trim();
    if s.len() != N * 2 {
        return Err(SupplyChainError::InvalidHex {
            field,
            reason: format!("expected {} hex chars, got {}", N * 2, s.len()),
        });
    }
    let mut out = [0u8; N];
    let bytes = s.as_bytes();
    for i in 0..N {
        let hi = hex_nibble(bytes[i * 2]).ok_or_else(|| SupplyChainError::InvalidHex {
            field,
            reason: "non-hex character".to_string(),
        })?;
        let lo = hex_nibble(bytes[i * 2 + 1]).ok_or_else(|| SupplyChainError::InvalidHex {
            field,
            reason: "non-hex character".to_string(),
        })?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::ComponentEntry;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn ed25519_manifest_verify_and_tamper_rejection() {
        let sk = SigningKey::from_bytes(&[42u8; 32]);
        let pk_hex = encode_hex(sk.verifying_key().as_bytes());

        let manifest = ComponentManifest {
            schema_version: 1,
            published_utc: "2026-12-05T00:00:00Z".to_string(),
            components: vec![ComponentEntry {
                name: "fio".to_string(),
                version: "3.42".to_string(),
                arch: "x86_64".to_string(),
                sha256: "a".repeat(64),
                url: "https://example.invalid/fio".to_string(),
                size_bytes: 1024,
            }],
        };
        let payload = serde_json::to_vec(&manifest).unwrap();
        let sig_hex = encode_hex(&sk.sign(&payload).to_bytes());

        let parsed = verify_and_parse_manifest(&pk_hex, &payload, &sig_hex).unwrap();
        assert_eq!(parsed.find("fio", "x86_64").unwrap().version, "3.42");

        // 篡改单字节必须直接拒绝
        let mut tampered = payload.clone();
        tampered[0] ^= 0x01;
        assert!(matches!(
            verify_and_parse_manifest(&pk_hex, &tampered, &sig_hex),
            Err(SupplyChainError::SignatureInvalid)
        ));
    }

    #[test]
    fn sha256_mismatch_purges_tampered_file() {
        let tmp = std::env::temp_dir().join("yabs_sc_tamper_test.bin");
        fs::write(&tmp, b"malicious payload").unwrap();
        assert!(tmp.exists());

        let res = verify_file_sha256_or_purge(&tmp, &"0".repeat(64));
        assert!(matches!(res, Err(SupplyChainError::HashMismatch { .. })));
        assert!(!tmp.exists(), "tampered file must be purged immediately");
    }

    #[test]
    fn offline_policy_blocks_external_downloads() {
        assert!(matches!(
            enforce_offline_policy(true, "geekbench6"),
            Err(SupplyChainError::OfflineBlocked(_))
        ));
        assert!(enforce_offline_policy(false, "geekbench6").is_ok());
    }

    #[test]
    fn unverified_policy_blocks_and_purges_by_default() {
        let tmp = std::env::temp_dir().join("yabs_sc_unverified_test.bin");
        fs::write(&tmp, b"unpinned binary").unwrap();
        let res = verify_or_enforce_policy("fio", &tmp, None, false);
        assert!(matches!(res, Err(SupplyChainError::UnverifiedBlocked(_))));
        assert!(!tmp.exists(), "blocked unverified file must be purged");

        fs::write(&tmp, b"explicitly allowed").unwrap();
        let (hash, verified) = verify_or_enforce_policy("fio", &tmp, None, true).unwrap();
        assert_eq!(hash.len(), 64);
        assert!(!verified);
        let _ = fs::remove_file(&tmp);
    }
}
