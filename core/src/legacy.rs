// Settings of the previous version (0.22 and older) lived in WebView2 localStorage, a leveldb database in
// %LOCALAPPDATA%\com.clipforge.app\EBWebView\Default\Local Storage\leveldb. On first run we take all
// cf-* keys from it so paths, the FACEIT key and so on survive the update.
// The database is copied to a temp folder first: WebView keeps it open if the old version is running.
use rusty_leveldb::{DB, LdbIterator, Options};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

// record key: "_" + page origin + "\0\x01" + localStorage key name
const ORIGIN: &[u8] = b"_http://tauri.localhost\x00\x01";

fn db_dir() -> Option<PathBuf> {
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let d = base.join("com.clipforge.app").join("EBWebView").join("Default").join("Local Storage").join("leveldb");
    d.is_dir().then_some(d)
}

// localStorage value: the first byte is the encoding, 1 = Latin-1 (byte per char), 0 = UTF-16LE
fn decode(v: &[u8]) -> Option<String> {
    let (&kind, rest) = v.split_first()?;
    match kind {
        1 => Some(rest.iter().map(|&b| b as char).collect()),
        0 => {
            let w: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            Some(String::from_utf16_lossy(&w))
        }
        _ => None,
    }
}

/// All cf-* keys from the previous version's localStorage. None if it was never installed here
pub fn old_storage() -> Option<BTreeMap<String, String>> {
    let src = db_dir()?;
    let tmp = std::env::temp_dir().join(format!("clipforge-legacy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).ok()?;
    for e in fs::read_dir(&src).ok()?.flatten() {
        if e.file_name() == "LOCK" || !e.path().is_file() {
            continue;
        }
        fs::copy(e.path(), tmp.join(e.file_name())).ok()?;
    }
    let out = (|| {
        let opt = Options { create_if_missing: false, ..Options::default() };
        let mut db = DB::open(&tmp, opt).ok()?;
        let mut it = db.new_iter().ok()?;
        let mut out = BTreeMap::new();
        let (mut k, mut v) = (vec![], vec![]);
        while it.advance() {
            it.current(&mut k, &mut v);
            let Some(name) = k.strip_prefix(ORIGIN) else { continue };
            let Some(name) = decode(&[&[1u8][..], name].concat()) else { continue };
            if !name.starts_with("cf-") {
                continue;
            }
            if let Some(val) = decode(&v) {
                out.insert(name, val);
            }
        }
        Some(out)
    })();
    let _ = fs::remove_dir_all(&tmp);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        assert_eq!(decode(b"\x01f10").as_deref(), Some("f10"));
        assert_eq!(decode(b"\x00r\x00u\x00").as_deref(), Some("ru"));
        assert_eq!(decode(&[0, 0xe9, 0x00]).as_deref(), Some("é"));
        assert_eq!(decode(b""), None);
    }
}
