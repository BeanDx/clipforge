// Steam friends for the Profile tab. Our own list comes from localconfig.vdf (works offline and even
// when the list is private); anyone else's from steamcommunity.com/.../friends, where an empty page
// means the list is hidden.
use crate::steam_web::{self, Friend};
use std::fs;
use std::path::Path;

const BASE: u64 = 76561197960265728; // SteamID64 = account id + BASE

#[derive(Clone, Debug, Default)]
pub struct Friends {
    /// read from this PC rather than the Steam page
    pub local: bool,
    /// Steam showed no friends at all: the list is hidden (or empty)
    pub private: bool,
    pub list: Vec<Friend>,
}

#[derive(Debug, PartialEq)]
enum Tok {
    S(String),
    Open,
    Close,
}

fn tokens(s: &str) -> Vec<Tok> {
    let mut out = vec![];
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' => out.push(Tok::Open),
            '}' => out.push(Tok::Close),
            '"' => {
                let mut v = String::new();
                while let Some(c) = it.next() {
                    match c {
                        '\\' => {
                            if let Some(n) = it.next() {
                                v.push(n);
                            }
                        }
                        '"' => break,
                        _ => v.push(c),
                    }
                }
                out.push(Tok::S(v));
            }
            _ => {}
        }
    }
    out
}

fn avatar_url(hash: &str) -> String {
    if hash.is_empty() || hash.bytes().all(|b| b == b'0') {
        return String::new();
    }
    format!("https://avatars.steamstatic.com/{hash}_medium.jpg")
}

// The "friends" block of localconfig.vdf: { "<account id>" { "name" ... "avatar" ... } ... "PersonaName" "..." }
fn parse_local(vdf: &str, own_acc: u64) -> Vec<Friend> {
    let Some(at) = vdf.find("\"friends\"") else { return vec![] };
    let t = tokens(&vdf[at..]);
    let mut out = vec![];
    if t.get(1) != Some(&Tok::Open) {
        return out;
    }
    let mut i = 2;
    while i < t.len() {
        match (&t[i], t.get(i + 1)) {
            (Tok::Close, _) => break,
            (Tok::S(key), Some(Tok::Open)) => {
                let (mut name, mut avatar) = (String::new(), String::new());
                let mut depth = 1;
                i += 2;
                while i < t.len() && depth > 0 {
                    match &t[i] {
                        Tok::Open => {
                            depth += 1;
                            i += 1;
                        }
                        Tok::Close => {
                            depth -= 1;
                            i += 1;
                        }
                        Tok::S(k) => {
                            if let Some(Tok::S(v)) = t.get(i + 1) {
                                if depth == 1 && k == "name" {
                                    name = v.clone();
                                }
                                if depth == 1 && k == "avatar" {
                                    avatar = v.clone();
                                }
                                i += 2;
                            } else {
                                i += 1;
                            }
                        }
                    }
                }
                if let Ok(acc) = key.parse::<u64>() {
                    if acc != own_acc && !name.is_empty() {
                        out.push(Friend { steamid: (acc + BASE).to_string(), name, avatar: avatar_url(&avatar) });
                    }
                }
            }
            (Tok::S(_), Some(Tok::S(_))) => i += 2,
            _ => i += 1,
        }
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

fn local_friends(steamid: &str) -> Option<Vec<Friend>> {
    let acc = steamid.parse::<u64>().ok()?.checked_sub(BASE)?;
    let p = Path::new(&crate::steam::steam_root()).join("userdata").join(acc.to_string()).join("config").join("localconfig.vdf");
    let raw = fs::read(p).ok()?;
    let list = parse_local(&String::from_utf8_lossy(&raw), acc);
    (!list.is_empty()).then_some(list)
}

/// Blocking, call from a background thread.
pub fn list(steamid: &str) -> Result<Friends, String> {
    if crate::steam::steam_ids().iter().any(|x| x == steamid) {
        if let Some(list) = local_friends(steamid) {
            return Ok(Friends { local: true, private: false, list });
        }
    }
    let list = steam_web::friends(steamid)?;
    Ok(Friends { local: false, private: list.is_empty(), list })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_block() {
        let vdf = r#""friends" { "PersonaName" "me" "123" { "name" "Bob" "avatar" "abc" "NameHistory" { "0" "old" } } "5" { "name" "Me" } }"#;
        let l = parse_local(vdf, 5);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].name, "Bob");
        assert_eq!(l[0].steamid, (123 + BASE).to_string());
    }
}
