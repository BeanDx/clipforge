// Public Steam profile (XML from steamcommunity.com, no key needed) and the friends list from the profile page.
use crate::util::{data_dir, now_ms};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct SteamProfile {
    pub steamid: String,
    pub name: String,
    // image URL; for our own account offline it's a file path in the Steam cache
    pub avatar: String,
    pub online: String, // online | offline | in-game
    pub status: String, // «Online», «In-Game Counter-Strike 2», «Last Online 3 hrs ago»
    pub game: String,
    pub vac: bool,
    pub trade_ban: String,
    pub limited: bool,
    pub since: String, // «December 3, 2021»
    pub url: String,
    pub location: String,
    pub public: bool,
    // Steam didn't answer (usually 429, too many requests): data comes from the cache or this PC
    pub stale: bool,
}

// tag value: <tag><![CDATA[...]]></tag> or <tag>...</tag>; Steam escapes &, <, > in nicknames
fn tag(xml: &str, name: &str) -> String {
    let open = format!("<{name}>");
    let Some(a) = xml.find(&open).map(|i| i + open.len()) else { return String::new() };
    let Some(b) = xml[a..].find(&format!("</{name}>")).map(|i| a + i) else { return String::new() };
    let v = xml[a..b].trim();
    let v = v.strip_prefix("<![CDATA[").and_then(|x| x.strip_suffix("]]>")).unwrap_or(v);
    unescape(v)
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&").trim().to_string()
}

// SteamID64, a /profiles/<id> or /id/<name> link, or just the custom name
fn steam_url(q: &str) -> String {
    let q = q.trim().trim_end_matches('/');
    if let Some(at) = q.find("/profiles/") {
        return format!("https://steamcommunity.com/profiles/{}", &q[at + 10..].split('/').next().unwrap_or(""));
    }
    if let Some(at) = q.find("/id/") {
        return format!("https://steamcommunity.com/id/{}", &q[at + 4..].split('/').next().unwrap_or(""));
    }
    if q.len() == 17 && q.starts_with("7656") && q.bytes().all(|c| c.is_ascii_digit()) {
        return format!("https://steamcommunity.com/profiles/{q}");
    }
    format!("https://steamcommunity.com/id/{q}")
}

// Profile cache: steamcommunity.com quickly starts answering 429 to frequent requests from one IP.
// Fresh entries (under 10 minutes) are served without a request, stale ones when Steam doesn't answer.
const FRESH_MS: u64 = 10 * 60_000;
type Cache = HashMap<String, (u64, SteamProfile)>;
static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn with_cache<R>(f: impl FnOnce(&mut Cache) -> R) -> R {
    let mut g = CACHE.lock().unwrap();
    let c = g.get_or_insert_with(|| fs::read(data_dir().join("steam-profiles.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
    f(c)
}

fn remember(keys: &[String], p: &SteamProfile) {
    let at = now_ms();
    let snapshot = with_cache(|c| {
        for k in keys {
            c.insert(k.clone(), (at, p.clone()));
        }
        serde_json::to_vec(c).ok()
    });
    if let Some(b) = snapshot {
        let dir = data_dir();
        let _ = fs::create_dir_all(&dir);
        let _ = fs::write(dir.join("steam-profiles.json"), b);
    }
}

// Own account offline: nick from loginusers.vdf, avatar from the Steam cache (config\avatarcache\<id>.png)
fn local_profile(id: &str) -> Option<SteamProfile> {
    if !crate::steam::steam_ids().iter().any(|x| x == id) {
        return None;
    }
    let root = crate::steam::steam_root();
    let png = Path::new(&root).join("config").join("avatarcache").join(format!("{id}.png"));
    Some(SteamProfile {
        steamid: id.into(),
        name: crate::steam::persona(&root, id),
        avatar: if png.is_file() { png.to_string_lossy().into_owned() } else { String::new() },
        url: format!("https://steamcommunity.com/profiles/{id}"),
        public: true,
        stale: true,
        ..Default::default()
    })
}

// Steam profile by SteamID64, link or custom name. Blocking, call from a background thread.
pub fn profile(query: &str) -> Result<SteamProfile, String> {
    let url = steam_url(query);
    if let Some((at, p)) = with_cache(|c| c.get(&url).cloned()) {
        if now_ms().saturating_sub(at) < FRESH_MS {
            return Ok(p);
        }
    }
    match fetch_profile(&url) {
        Ok(p) => {
            remember(&[url, p.url.clone()], &p);
            Ok(p)
        }
        Err(e) => {
    // Steam is silent: the last saved copy, or for our own account whatever this PC has
            if let Some((_, p)) = with_cache(|c| c.get(&url).cloned()) {
                return Ok(SteamProfile { stale: true, ..p });
            }
            let id = url.rsplit('/').next().unwrap_or("");
            local_profile(id).ok_or(e)
        }
    }
}

fn fetch_profile(url: &str) -> Result<SteamProfile, String> {
    let mut r = match ureq::get(&format!("{url}/?xml=1")).header("User-Agent", "FragLight").call() {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(429)) => return Err(t!("Steam is rate limiting requests for now, try again in a few minutes").into()),
        Err(e) => return Err(t!("Steam is not responding: {e}", e)),
    };
    let xml = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    if xml.contains("<error>") || !xml.contains("<steamID64>") {
        return Err(t!("Steam profile not found").into());
    }
    let id = tag(&xml, "steamID64");
    Ok(SteamProfile {
        stale: false,
        name: tag(&xml, "steamID"),
        avatar: tag(&xml, "avatarFull"),
        online: tag(&xml, "onlineState"),
        status: tag(&xml, "stateMessage").replace("<br/>", " · "),
        game: tag(&xml, "gameName"),
        vac: tag(&xml, "vacBanned") == "1",
        trade_ban: tag(&xml, "tradeBanState"),
        limited: tag(&xml, "isLimitedAccount") == "1",
        since: tag(&xml, "memberSince"),
        url: format!("https://steamcommunity.com/profiles/{id}"),
        location: tag(&xml, "location"),
        public: tag(&xml, "privacyState") == "public",
        steamid: id,
    })
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Friend {
    pub steamid: String,
    pub name: String,
    pub avatar: String,
}

// Friends page: <div class="selectable friend_block_v2 ..." data-steamid="7656..."> ... <img src="...">
// ... <div class="friend_block_content">Nick<br>...
fn parse_web(html: &str) -> Vec<Friend> {
    let mut out: Vec<Friend> = vec![];
    for chunk in html.split("friend_block_v2").skip(1) {
        let Some(id) = chunk.split("data-steamid=\"").nth(1).and_then(|s| s.split('"').next()) else { continue };
        if !id.bytes().all(|b| b.is_ascii_digit()) || id.len() != 17 {
            continue;
        }
        let avatar = chunk.split("<img src=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("").to_string();
        let name = chunk.split("friend_block_content\">").nth(1).and_then(|s| s.split("<br").next()).map(unescape).unwrap_or_default();
        if out.iter().any(|f| f.steamid == id) {
            continue;
        }
        out.push(Friend { steamid: id.into(), name, avatar });
    }
    out
}

    // the friends page is rate limited too, so remember it for 10 minutes
static WEB: Mutex<Option<HashMap<String, (u64, Vec<Friend>)>>> = Mutex::new(None);

pub fn friends(steamid: &str) -> Result<Vec<Friend>, String> {
    if let Some((at, l)) = WEB.lock().unwrap().as_ref().and_then(|c| c.get(steamid).cloned()) {
        if now_ms().saturating_sub(at) < 10 * 60_000 {
            return Ok(l);
        }
    }
    let url = format!("https://steamcommunity.com/profiles/{steamid}/friends/");
    let mut r = match ureq::get(&url).header("User-Agent", "FragLight").call() {
        Ok(r) => r,
        Err(ureq::Error::StatusCode(429)) => return Err(t!("Steam is rate limiting requests for now, try again in a few minutes").into()),
        Err(e) => return Err(t!("Steam is not responding: {e}", e)),
    };
    let html = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let list = parse_web(&html);
    WEB.lock().unwrap().get_or_insert_with(HashMap::new).insert(steamid.into(), (now_ms(), list.clone()));
    Ok(list)
}

// Image from a URL or from disk (avatars), as bytes for the window
pub fn image_bytes(src: &str) -> Option<Vec<u8>> {
    if src.starts_with("http") {
        let mut r = ureq::get(src).header("User-Agent", "FragLight").call().ok()?;
        r.body_mut().with_config().limit(4 << 20).read_to_vec().ok()
    } else if !src.is_empty() {
        fs::read(src).ok()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags() {
        let x = "<steamID><![CDATA[3&gt;]]></steamID><vacBanned>0</vacBanned>";
        assert_eq!(tag(x, "steamID"), "3>");
        assert_eq!(tag(x, "vacBanned"), "0");
        assert_eq!(tag(x, "nope"), "");
    }

    #[test]
    fn web_page() {
        let html = r#"<div class="selectable friend_block_v2 persona offline " data-steamid="76561198000000001">
  <div class="player_avatar"><img src="https://avatars.akamai.steamstatic.com/aa_medium.jpg"></div>
  <div class="friend_block_content">P&amp;L<br><span>Last Online</span></div>
</div>
<div class="selectable friend_block_v2 persona in-game " data-steamid="76561198000000002">
  <div class="friend_block_content">two<br></div>
</div>"#;
        let l = parse_web(html);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].name, "P&L");
        assert_eq!(l[1].steamid, "76561198000000002");
    }
}
