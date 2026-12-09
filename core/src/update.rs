//! App updates: latest.json from the latest GitHub release, a minisign-signed installer.
//! Same channel and key as the earlier clipforge versions, so they update into this one as well.
use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use serde_json::Value;
use std::io::Read;
use std::path::PathBuf;

const LATEST: &str = "https://github.com/BeanDx/FragLight/releases/latest/download/latest.json";
/// public key the installers are signed with (base64 of the minisign .pub file)
const PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDZGMDFFMUIxMTJBOUJFMEIKUldRTHZxa1NzZUVCYjRPUzBWYzR4UnBQMmVGcWdoRFdxdVNUSVpsVXA0VGxMdGJRdDV0R1o1cEQK";

#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub notes: String,
    url: String,
    signature: String,
}

fn parse_ver(v: &str) -> Option<(u64, u64, u64)> {
    let mut it = v.trim().trim_start_matches('v').split(['.', '-', '+']).map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

/// Whether `v` is newer than the running version
pub fn newer(v: &str) -> bool {
    match (parse_ver(v), parse_ver(env!("CARGO_PKG_VERSION"))) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// The latest release if it's newer than this build. CLIPFORGE_UPDATE_URL points at another latest.json (for testing).
pub fn check() -> Result<Option<Release>, String> {
    let url = std::env::var("CLIPFORGE_UPDATE_URL").unwrap_or_else(|_| LATEST.into());
    let mut r = ureq::get(&url).header("User-Agent", "clipforge").call().map_err(|e| t!("couldn't check for updates: {e}", e))?;
    let body = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let version = v["version"].as_str().unwrap_or_default().to_string();
    let p = &v["platforms"]["windows-x86_64"];
    let (Some(url), Some(sig)) = (p["url"].as_str(), p["signature"].as_str()) else {
        return Ok(None);
    };
    if !newer(&version) {
        return Ok(None);
    }
    Ok(Some(Release { version, notes: v["notes"].as_str().unwrap_or_default().to_string(), url: url.into(), signature: sig.into() }))
}

fn b64(s: &str) -> Result<String, String> {
    let raw = base64::engine::general_purpose::STANDARD.decode(s.trim()).map_err(|e| e.to_string())?;
    String::from_utf8(raw).map_err(|e| e.to_string())
}

/// Checks the installer against the release signature
pub fn verify(data: &[u8], signature: &str) -> Result<(), String> {
    let key = PublicKey::decode(&b64(PUBKEY)?).map_err(|e| e.to_string())?;
    let sig = Signature::decode(&b64(signature)?).map_err(|e| e.to_string())?;
    key.verify(data, &sig, true).map_err(|_| t!("the update's signature doesn't match, it wasn't installed").to_string())
}

/// Downloads and checks the installer; progress is MB done and MB total (0 when unknown)
pub fn download(rel: &Release, on: &dyn Fn(f64, f64)) -> Result<PathBuf, String> {
    let mut r = ureq::get(&rel.url).header("User-Agent", "clipforge").call().map_err(|e| t!("couldn't download the update: {e}", e))?;
    let total = r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) / 1048576.0;
    let mut body = r.body_mut().with_config().limit(1 << 30).reader();
    let mut data = Vec::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = body.read(&mut buf).map_err(|e| t!("couldn't download the update: {e}", e))?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        on(data.len() as f64 / 1048576.0, total);
    }
    verify(&data, &rel.signature)?;
    let path = std::env::temp_dir().join(format!("FragLight-{}-setup.exe", rel.version));
    std::fs::write(&path, &data).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Runs the installer quietly; it waits for this app to close and starts the new version (/R)
pub fn install(setup: &PathBuf) -> Result<(), String> {
    std::process::Command::new(setup).args(["/S", "/R"]).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(parse_ver("v1.2.3") == Some((1, 2, 3)));
        assert!(!newer("0.0.1"));
        assert!(newer("999.0.0"));
    }

    // a built installer against its .sig: CLIPFORGE_SETUP=<setup.exe> cargo test --lib update -- --ignored
    #[test]
    #[ignore]
    fn signed_installer() {
        let setup = std::env::var("CLIPFORGE_SETUP").unwrap();
        let data = std::fs::read(&setup).unwrap();
        let sig = std::fs::read_to_string(format!("{setup}.sig")).unwrap();
        verify(&data, &sig).unwrap();
        let mut broken = data.clone();
        broken[1000] ^= 1;
        assert!(verify(&broken, &sig).is_err());
    }
}
