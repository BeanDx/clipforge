// Profile tab: a player by SteamID, Steam/FACEIT link or nick. Steam (steam_web, no key) and FACEIT
// (level, elo, last 100 matches, maps; needs a Data API key), summary, records and fun facts.
use crate::steam_web::{self, SteamProfile};
use crate::util::{Local, now_ms};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;

/// FACEIT CS2 levels: lower elo bound of each level
pub const LEVELS: [u32; 11] = [0, 100, 501, 751, 901, 1051, 1201, 1351, 1531, 1751, 2001];

pub fn level_color(l: u32) -> u32 {
    match l {
        10.. => 0xfe1f00,
        8.. => 0xff6309,
        4.. => 0xffc800,
        2.. => 0x1ce400,
        _ => 0xeeeeee,
    }
}

/// A number from a FACEIT response: almost everything there is a string ("1.25", "48")
pub fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite()),
        _ => None,
    }
}

/// FACEIT map ("Dust2", "de_dust2") → internal name
pub fn map_id(m: &str) -> String {
    let s: String = m.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    if s.contains('_') { s } else { format!("de_{s}") }
}

pub fn steam_like(q: &str) -> bool {
    let q = q.trim();
    (q.len() == 17 && q.starts_with("7656") && q.bytes().all(|c| c.is_ascii_digit())) || q.to_lowercase().contains("steamcommunity.com")
}

/// "2024-03-01T18:22:11Z" → unix ms
fn iso_ms(s: &str) -> Option<u64> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let n = |a: usize, z: usize| s.get(a..z)?.parse::<i64>().ok();
    let (y, mo, d, h, mi, se) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if mo > 2 { mo - 3 } else { mo + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let day = era * 146097 + doe - 719468;
    Some(((day * 86400 + h * 3600 + mi * 60 + se) * 1000) as u64)
}

/// One FACEIT match with the player's stats
#[derive(Clone, Debug, Default)]
pub struct Game {
    pub id: String,
    pub t: u64,
    pub map: String,
    pub win: bool,
    pub k: u32,
    pub d: u32,
    pub a: u32,
    pub kd: f64,
    pub adr: Option<f64>,
    pub hs: Option<f64>,
    pub mvp: u32,
    pub k3: u32,
    pub k4: u32,
    pub k5: u32,
    pub sniper: Option<f64>,
    pub clutch: u32,
    pub first: Option<f64>,
    pub rounds: Option<u32>,
    pub diff: Option<u32>,
    pub score: String,
}

fn game(g: &Value) -> Game {
    let f = |k: &str| num(&g[k]);
    let u = |k: &str| f(k).unwrap_or(0.0).max(0.0) as u32;
    let (k, d) = (u("Kills"), u("Deaths"));
    let raw = g["Score"].as_str().unwrap_or("");
    let sc: Vec<f64> = raw.split('/').filter_map(|x| x.trim().parse::<f64>().ok()).collect();
    let rounds = f("Rounds").map(|r| r as u32).or((sc.len() == 2).then(|| (sc[0] + sc[1]) as u32));
    let t = f("Match Finished At").map(|x| x as u64).filter(|&x| x > 0).or_else(|| g["Created At"].as_str().and_then(iso_ms)).unwrap_or(0);
    Game {
        id: g["Match Id"].as_str().unwrap_or("").to_string(),
        t,
        map: map_id(g["Map"].as_str().unwrap_or("")),
        win: g["Result"].as_str() == Some("1"),
        k,
        d,
        a: u("Assists"),
        kd: f("K/D Ratio").unwrap_or(k as f64 / d.max(1) as f64),
        adr: f("ADR"),
        hs: f("Headshots %"),
        mvp: u("MVPs"),
        k3: u("Triple Kills"),
        k4: u("Quadro Kills"),
        k5: u("Penta Kills"),
        sniper: f("Sniper Kills"),
        clutch: u("1v1Wins") + u("1v2Wins"),
        first: f("First Kills"),
        rounds,
        diff: (sc.len() == 2).then(|| (sc[0] - sc[1]).abs() as u32),
        score: raw.chars().filter(|c| !c.is_whitespace()).collect(),
    }
}

#[derive(Clone, Debug, Default)]
pub struct FcPlayer {
    pub id: String,
    pub nickname: String,
    pub avatar: String,
    pub cover: String,
    pub country: String,
    pub url: String,
    pub region: String,
    pub steamid: String,
    pub level: Option<u32>,
    pub elo: Option<u32>,
    pub verified: bool,
}

#[derive(Clone, Debug, Default)]
pub struct FcMap {
    pub id: String,
    pub img: String,
    pub n: u32,
    pub wr: f64,
    pub kd: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Faceit {
    pub player: FcPlayer,
    pub life: Value,
    /// 5v5 maps played, most played first
    pub maps: Vec<FcMap>,
    /// 30 latest matches (old → new): form and tiles
    pub games: Vec<Game>,
    /// 100 latest matches (old → new): records and fun facts
    pub more: Vec<Game>,
}

fn fget(key: &str, url: &str) -> Result<Option<Value>, String> {
    match ureq::get(url).header("Authorization", &format!("Bearer {}", key.trim())).call() {
        Ok(mut r) => serde_json::from_str(&r.body_mut().read_to_string().map_err(|e| e.to_string())?).map(Some).map_err(|e| e.to_string()),
        Err(ureq::Error::StatusCode(401 | 403)) => Err(t!("FACEIT rejected the API key").into()),
        Err(ureq::Error::StatusCode(404)) => Ok(None),
        Err(e) => Err(t!("FACEIT is not responding: {e}", e)),
    }
}

fn s(v: &Value) -> String {
    match v {
        Value::String(x) => x.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// FACEIT player by SteamID64 or nick (a faceit.com/<lang>/players/<nick> link works too). No account means None.
pub fn faceit_profile(key: &str, steamid: Option<&str>, nickname: Option<&str>) -> Result<Option<Faceit>, String> {
    const API: &str = "https://open.faceit.com/data/v4";
    let nick = nickname.map(|n| {
        let n = n.trim().trim_end_matches('/');
        let n = n.rsplit("/players/").next().unwrap_or(n);
        n.split('/').next().unwrap_or(n).to_string()
    });
    let player = match (steamid.filter(|x| !x.is_empty()), nick.as_deref().filter(|x| !x.is_empty())) {
        (Some(id), _) => fget(key, &format!("{API}/players?game=cs2&game_player_id={id}"))?,
        (_, Some(n)) => fget(key, &format!("{API}/players?nickname={n}"))?,
        _ => None,
    };
    let Some(p) = player else { return Ok(None) };
    let pid = p["player_id"].as_str().ok_or(t!("FACEIT: no player_id"))?.to_string();
    let stats = fget(key, &format!("{API}/players/{pid}/stats/cs2"))?.unwrap_or(Value::Null);
    let games = fget(key, &format!("{API}/players/{pid}/games/cs2/stats?offset=0&limit=100"))?.unwrap_or(Value::Null);
    let cs2 = &p["games"]["cs2"];
    // FACEIT gives newest first; we want old → new
    let mut all: Vec<Game> = games["items"].as_array().map(|a| a.iter().map(|g| game(&g["stats"])).collect()).unwrap_or_default();
    all.sort_by_key(|g| g.t);
    let games: Vec<Game> = all.iter().skip(all.len().saturating_sub(30)).cloned().collect();
    let mut maps: Vec<FcMap> = stats["segments"]
        .as_array()
        .map(|a| a.iter().filter(|x| x["mode"].as_str().is_none_or(|m| m == "5v5")).cloned().collect::<Vec<_>>())
        .unwrap_or_default()
        .iter()
        .map(|x| FcMap {
            id: map_id(x["label"].as_str().unwrap_or("")),
            img: s(&x["img_regular"]),
            n: num(&x["stats"]["Matches"]).unwrap_or(0.0) as u32,
            wr: num(&x["stats"]["Win Rate %"]).unwrap_or(0.0),
            kd: num(&x["stats"]["Average K/D Ratio"]),
        })
        .filter(|m| m.n > 0)
        .collect();
    maps.sort_by(|a, b| b.n.cmp(&a.n));
    Ok(Some(Faceit {
        player: FcPlayer {
            id: pid,
            nickname: s(&p["nickname"]),
            avatar: s(&p["avatar"]),
            cover: s(&p["cover_image"]),
            country: s(&p["country"]),
            url: s(&p["faceit_url"]).replace("{lang}", "en"),
            region: s(&cs2["region"]),
            steamid: s(&cs2["game_player_id"]),
            level: num(&cs2["skill_level"]).map(|x| x as u32),
            elo: num(&cs2["faceit_elo"]).map(|x| x as u32),
            verified: p["verified"].as_bool().unwrap_or(false),
        },
        life: stats["lifetime"].clone(),
        maps,
        games,
        more: all,
    }))
}

/// Player for the profile: Steam and/or FACEIT
#[derive(Clone, Debug, Default)]
pub struct Player {
    pub steam: Option<SteamProfile>,
    pub fc: Option<Faceit>,
    /// one of this PC's Steam accounts
    pub own: bool,
    /// Steam didn't answer, show at least FACEIT
    pub steam_err: Option<String>,
}

impl Player {
    pub fn steamid(&self) -> String {
        self.steam.as_ref().map(|s| s.steamid.clone()).filter(|s| !s.is_empty()).or_else(|| self.fc.as_ref().map(|f| f.player.steamid.clone())).unwrap_or_default()
    }
    pub fn name(&self) -> String {
        self.fc.as_ref().map(|f| f.player.nickname.clone()).filter(|s| !s.is_empty()).or_else(|| self.steam.as_ref().map(|s| s.name.clone())).unwrap_or_default()
    }
}

// cache for the app's lifetime: the tab gets switched back and forth, and FACEIT and Steam count requests
static CACHE: Mutex<Option<HashMap<String, (u64, Player)>>> = Mutex::new(None);
const TTL: u64 = 5 * 60_000;

/// Player by SteamID, Steam/FACEIT link or nick. Not found is an error. Blocking, call from a background thread.
pub fn fetch(q: &str, key: &str, own_ids: &[String]) -> Result<Player, String> {
    let q = q.trim();
    let has_key = key.trim().len() >= 32;
    let ck = format!("{q}|{has_key}");
    if let Some((at, p)) = CACHE.lock().unwrap().as_ref().and_then(|c| c.get(&ck).cloned()) {
        if now_ms().saturating_sub(at) < TTL {
            return Ok(p);
        }
    }
    let mut steam_err: Option<String> = None;
    let mut steam_of = |query: &str| match steam_web::profile(query) {
        Ok(p) => Some(p),
        Err(e) => {
            steam_err = Some(e);
            None
        }
    };
    let is_faceit = q.to_lowercase().contains("faceit.com");
    let (mut steam, mut fc) = (None, None);
    if is_faceit || (!steam_like(q) && has_key) {
    // a FACEIT nick or link; if there's no such nick, try it as a Steam custom name
        fc = faceit_profile(key, None, Some(q))?;
        match fc.as_ref().map(|f| f.player.steamid.clone()).filter(|s| !s.is_empty()) {
            Some(sid) => steam = steam_of(&sid),
            None if !is_faceit => steam = steam_of(q),
            None => {}
        }
    } else {
        steam = steam_of(q);
    }
    let sid64 = steam.as_ref().map(|s| s.steamid.clone()).filter(|s| !s.is_empty()).or_else(|| {
        q.match_indices("7656").map(|(i, _)| &q[i..]).find(|t| t.len() >= 17 && t[..17].bytes().all(|c| c.is_ascii_digit())).map(|t| t[..17].to_string())
    });
    if fc.is_none() && has_key {
        if let Some(id) = &sid64 {
            fc = faceit_profile(key, Some(id), None)?;
        }
    }
    if steam.is_none() && fc.is_none() {
        return Err(steam_err.unwrap_or_else(|| t!("player not found").into()));
    }
    let own = own_ids.iter().any(|id| steam.as_ref().is_some_and(|s| &s.steamid == id) || fc.as_ref().is_some_and(|f| &f.player.steamid == id));
    let p = Player { steam_err: if steam.is_some() { None } else { steam_err }, steam, fc, own };
    // Steam didn't answer: don't cache, so the next visit tries again
    if p.steam.as_ref().is_some_and(|s| !s.stale) {
        CACHE.lock().unwrap().get_or_insert_with(HashMap::new).insert(ck, (now_ms(), p.clone()));
    }
    Ok(p)
}

// ---------- summary ----------

#[derive(Clone, Debug, Default)]
pub struct Summary {
    pub level: Option<u32>,
    pub elo: Option<u32>,
    pub matches: Option<f64>,
    pub wins: Option<f64>,
    pub wr: Option<f64>,
    pub kd: Option<f64>,
    pub hs: Option<f64>,
    pub kd30: Option<f64>,
    pub hs30: Option<f64>,
    pub adr: Option<f64>,
    pub streak: Option<f64>,
    pub current: Option<f64>,
    /// last 5 results (old → new)
    pub recent: Vec<bool>,
    /// wins out of the last 30
    pub w30: u32,
    pub best_map: Option<String>,
}

pub fn summarize(f: &Faceit) -> Summary {
    let life = &f.life;
    let g = &f.games;
    let n = g.len() as f64;
    let (k, d, w, adr, hs) = g.iter().fold((0u32, 0u32, 0u32, 0.0, 0.0), |a, x| (a.0 + x.k, a.1 + x.d, a.2 + x.win as u32, a.3 + x.adr.unwrap_or(0.0), a.4 + x.hs.unwrap_or(0.0)));
    let recent: Vec<bool> = life["Recent Results"].as_array().map(|a| a.iter().map(|r| s(r) == "1").collect::<Vec<_>>()).unwrap_or_default();
    let recent = recent[recent.len().saturating_sub(5)..].to_vec();
    let best_map = f.maps.iter().filter(|m| m.n >= 5).fold(None::<&FcMap>, |b, m| if b.is_none_or(|b| m.wr > b.wr) { Some(m) } else { b }).map(|m| m.id.clone());
    Summary {
        level: f.player.level,
        elo: f.player.elo,
        matches: num(&life["Matches"]),
        wins: num(&life["Wins"]),
        wr: num(&life["Win Rate %"]),
        kd: num(&life["Average K/D Ratio"]),
        hs: num(&life["Average Headshots %"]),
        kd30: (!g.is_empty()).then(|| k as f64 / d.max(1) as f64),
        hs30: (!g.is_empty()).then(|| hs / n),
        adr: if g.is_empty() { num(&life["ADR"]) } else { Some(adr / n) },
        streak: num(&life["Longest Win Streak"]),
        current: num(&life["Current Win Streak"]),
        recent,
        w30: w,
        best_map,
    }
}

// ---------- records and fun facts ----------

pub struct Arche {
    pub icon: &'static str,
    pub name: &'static str,
    pub why: String,
}

pub struct Rec {
    pub icon: &'static str,
    pub label: &'static str,
    pub value: String,
    pub game: Game,
    pub bad: bool,
}

pub struct Part {
    pub icon: &'static str,
    pub name: &'static str,
    pub n: usize,
    pub wr: Option<u32>,
    pub kd: Option<f64>,
}

pub struct Records {
    pub n: usize,
    pub kind: Arche,
    pub recs: Vec<Rec>,
    pub parts: Vec<Part>,
    pub best_part: Option<usize>,
    pub facts: Vec<(&'static str, String)>,
}

const PARTS: [(&str, &str, u32, u32); 4] = [("🌙", "at night", 0, 6), ("🌅", "in the morning", 6, 12), ("☀️", "in the afternoon", 12, 18), ("🌆", "in the evening", 18, 24)];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

fn wr(xs: &[&Game]) -> Option<u32> {
    (!xs.is_empty()).then(|| (xs.iter().filter(|x| x.win).count() as f64 / xs.len() as f64 * 100.0).round() as u32)
}

/// First match with the highest value (None values don't take part)
fn max_by<'a>(xs: impl Iterator<Item = &'a Game>, f: impl Fn(&Game) -> Option<f64>) -> Option<&'a Game> {
    let mut best: Option<(&Game, f64)> = None;
    for x in xs {
        if let Some(v) = f(x) {
            if best.is_none_or(|(_, b)| v > b) {
                best = Some((x, v));
            }
        }
    }
    best.map(|b| b.0)
}

fn archetype(kd: f64, adr: f64, hs: f64, a: f64, sniper: Option<f64>) -> Arche {
    let (icon, name, why) = if sniper.is_some_and(|s| s >= 0.35) {
        ("🔭", t!("AWPer"), t!("{p}% of kills with a sniper", p = (sniper.unwrap_or(0.0) * 100.0).round()))
    } else if hs >= 58.0 {
        ("🎯", t!("Headshot machine"), t!("{p}% headshots", p = hs.round()))
    } else if kd >= 1.35 && adr >= 90.0 {
        ("👑", t!("Carry"), t!("K/D {kd} and {adr} ADR", kd = format!("{kd:.2}"), adr = adr.round()))
    } else if adr >= 88.0 {
        ("💥", t!("Damage dealer"), t!("{adr} damage per round", adr = adr.round()))
    } else if kd >= 1.2 {
        ("🔪", t!("Fragger"), format!("K/D {kd:.2}"))
    } else if a >= 6.0 {
        ("🤝", t!("Team player"), t!("{a} assists per match", a = format!("{a:.1}")))
    } else if kd < 0.85 {
        ("🛡", t!("Meat shield"), t!("takes the bullets for the team: K/D {kd}", kd = format!("{kd:.2}")))
    } else {
        ("🪖", t!("Soldier"), t!("steady K/D {kd}", kd = format!("{kd:.2}")))
    };
    Arche { icon, name, why }
}

/// Records, player type, time of day and fun facts over the last 100 matches. map_name gives the map title for text.
pub fn records(f: &Faceit, map_name: impl Fn(&str) -> String) -> Option<Records> {
    let rs: &[Game] = if f.more.is_empty() { &f.games } else { &f.more };
    if rs.is_empty() {
        return None;
    }
    let n = rs.len();
    let nf = n as f64;
    let sum = |g: fn(&Game) -> f64| rs.iter().map(g).sum::<f64>();
    let (k, d, a) = (sum(|r| r.k as f64), sum(|r| r.d as f64), sum(|r| r.a as f64));
    let (k3, k4, k5) = (sum(|r| r.k3 as f64), sum(|r| r.k4 as f64), sum(|r| r.k5 as f64));
    let (mvp, cl, fk) = (sum(|r| r.mvp as f64), sum(|r| r.clutch as f64), sum(|r| r.first.unwrap_or(0.0)));
    let sniper = rs.iter().any(|r| r.sniper.is_some()).then(|| sum(|r| r.sniper.unwrap_or(0.0)) / k.max(1.0));
    let kind = archetype(k / d.max(1.0), sum(|r| r.adr.unwrap_or(0.0)) / nf, sum(|r| r.hs.unwrap_or(0.0)) / nf, a / nf, sniper);

    let mut recs = Vec::new();
    let mut push = |icon, label, r: Option<&Game>, v: &dyn Fn(&Game) -> String, bad| {
        if let Some(g) = r {
            recs.push(Rec { icon, label, value: v(g), game: g.clone(), bad });
        }
    };
    push("🔪", t!("most kills"), max_by(rs.iter(), |r| Some(r.k as f64)), &|r| r.k.to_string(), false);
    push("⚖️", t!("best K/D"), max_by(rs.iter(), |r| Some(r.kd)), &|r| format!("{:.2}", r.kd), false);
    push("💥", t!("most damage"), max_by(rs.iter(), |r| r.adr), &|r| format!("{} ADR", r.adr.unwrap_or(0.0).round()), false);
    push("⭐", t!("most MVPs"), max_by(rs.iter(), |r| (r.mvp > 0).then_some(r.mvp as f64)), &|r| format!("{} MVP", r.mvp), false);
    push("🚂", t!("biggest stomp"), max_by(rs.iter().filter(|r| r.win), |r| r.diff.map(|x| x as f64)), &|r| r.score.clone(), false);
    push("😤", t!("carried, still lost"), max_by(rs.iter().filter(|r| !r.win), |r| Some(r.kd)), &|r| format!("K/D {:.2}", r.kd), false);
    push("💀", t!("the match to forget"), max_by(rs.iter(), |r| Some(-r.kd)), &|r| format!("{}-{}", r.k, r.d), true);

    // when you play best
    let at: Vec<Option<Local>> = rs.iter().map(|r| (r.t > 0).then(|| Local::at(r.t))).collect();
    let parts: Vec<Part> = PARTS
        .iter()
        .map(|&(icon, name, from, to)| {
            let xs: Vec<&Game> = rs.iter().zip(&at).filter(|(_, l)| l.is_some_and(|l| l.h >= from && l.h < to)).map(|(r, _)| r).collect();
            let (k, d) = xs.iter().fold((0, 0), |s, r| (s.0 + r.k, s.1 + r.d));
            Part { icon, name: crate::i18n::tr(name), n: xs.len(), wr: wr(&xs), kd: (!xs.is_empty()).then(|| k as f64 / d.max(1) as f64) }
        })
        .collect();
    let best_part = parts.iter().enumerate().filter(|(_, p)| p.n >= 5).fold(None::<(usize, u32)>, |b, (i, p)| {
        let w = p.wr.unwrap_or(0);
        if b.is_none_or(|(_, bw)| w > bw) { Some((i, w)) } else { b }
    });
    let days: Vec<(usize, Option<u32>)> = (0..7)
        .map(|i| {
            let xs: Vec<&Game> = rs.iter().zip(&at).filter(|(_, l)| l.is_some_and(|l| l.wd == i)).map(|(r, _)| r).collect();
            (xs.len(), wr(&xs))
        })
        .collect();
    let best_day = days.iter().enumerate().filter(|(_, d)| d.0 >= 4).fold(None::<(usize, u32)>, |b, (i, d)| {
        let w = d.1.unwrap_or(0);
        if b.is_none_or(|(_, bw)| w > bw) { Some((i, w)) } else { b }
    });

    // tilt: how you play right after a loss and after a win
    let after_l: Vec<&Game> = rs.windows(2).filter(|w| !w[0].win).map(|w| &w[1]).collect();
    let after_w: Vec<&Game> = rs.windows(2).filter(|w| w[0].win).map(|w| &w[1]).collect();
    let (mut sw, mut sl, mut cw, mut cl2) = (0, 0, 0, 0);
    for r in rs {
        if r.win {
            cw += 1;
            cl2 = 0;
        } else {
            cl2 += 1;
            cw = 0;
        }
        sw = sw.max(cw);
        sl = sl.max(cl2);
    }
    let ot: Vec<&Game> = rs.iter().filter(|r| r.rounds.is_some_and(|x| x > 24)).collect();
    let close: Vec<&Game> = rs.iter().filter(|r| r.diff.is_some_and(|x| x <= 2)).collect();
    let mut by_map: Vec<(String, usize)> = Vec::new();
    for r in rs {
        match by_map.iter_mut().find(|(m, _)| *m == r.map) {
            Some(e) => e.1 += 1,
            None => by_map.push((r.map.clone(), 1)),
        }
    }
    let fav = by_map.iter().fold(None::<&(String, usize)>, |b, m| if b.is_none_or(|b| m.1 > b.1) { Some(m) } else { b });

    let mut facts: Vec<(&'static str, String)> = vec![
        ("🧨", t!("triple kills: {k3} · quads: {k4} · aces: {k5}", k3, k4, k5)),
        ("🪦", t!("kills: {k}, that's {n} enemy teams wiped out", k, n = (k / 5.0).floor())),
        ("🔥", t!("longest streaks: {sw} wins in a row, {sl} losses in a row", sw, sl)),
    ];
    if after_l.len() >= 4 && after_w.len() >= 4 {
        let (l, w) = (wr(&after_l).unwrap_or(0), wr(&after_w).unwrap_or(0));
        facts.push(if l + 8 < w {
            ("🧂", t!("after a loss the win rate drops to {l}% ({w}% after a win). Tilt is real", l, w))
        } else {
            ("🧊", t!("{l}% win rate after a loss, {w}% after a win: nerves of steel", l, w))
        });
    }
    if !ot.is_empty() {
        facts.push(("⏱", t!("overtimes: {n}, {w}% won", n = ot.len(), w = wr(&ot).unwrap_or(0))));
    }
    if close.len() >= 3 {
        facts.push(("🫣", t!("matches decided by 1-2 rounds: {n}, {w}% of them won", n = close.len(), w = wr(&close).unwrap_or(0))));
    }
    if cl > 0.0 {
        facts.push(("🧠", t!("1v1 and 1v2 clutches won: {cl}", cl)));
    }
    if fk > 0.0 {
        facts.push(("🚪", t!("opening kills: {fk}, {per} per match", fk, per = format!("{:.1}", fk / nf))));
    }
    if let Some((m, c)) = fav {
        facts.push(("🗺", t!("most played: {map}, {c} of {n} matches", map = map_name(m), c, n)));
    }
    if let Some((i, w)) = best_day {
        facts.push(("📅", t!("best day of the week: {day}, {w}% wins", day = crate::i18n::tr(DAYS[i]), w)));
    }
    facts.push(("🏅", t!("MVPs: {mvp}, {per} per match", mvp, per = format!("{:.1}", mvp / nf))));

    Some(Records { n, kind, recs, parts, best_part: best_part.map(|b| b.0), facts })
}

// ---------- FACEIT seasons ----------
// FACEIT CS2 matchmaking seasons (Season 7, 8, 9, 10…) last a few months and start with a soft elo reset.
// The Open Data API doesn't expose them, so dates come from FACEIT announcements (support.faceit.com) and
// get added here with every new season. Season stats are computed from matches within its dates.

/// (number, start, end) in UTC; empty end means the season is ongoing
const MM_SEASONS: &[(u32, &str, &str)] = &[
    (10, "2026-12-09T12:00:00Z", ""),
    (9, "2026-08-05T00:00:00Z", "2026-12-08T16:00:00Z"),
    (8, "2026-04-22T00:00:00Z", "2026-08-04T11:00:00Z"),
    (7, "2025-11-19T00:00:00Z", "2026-04-06T00:00:00Z"),
];

#[derive(Clone, Debug, Default)]
pub struct Season {
    pub number: u32,
    pub start: u64,
    /// 0 means ongoing
    pub end: u64,
    pub current: bool,
    pub n: u32,
    pub w: u32,
    pub k: u32,
    pub d: u32,
    pub adr: Option<f64>,
    pub hs: Option<f64>,
    /// match with the most kills
    pub best: Option<Game>,
}

impl Season {
    pub fn wr(&self) -> Option<u32> {
        (self.n > 0).then(|| (self.w as f64 / self.n as f64 * 100.0).round() as u32)
    }
    pub fn kd(&self) -> Option<f64> {
        (self.n > 0).then(|| self.k as f64 / self.d.max(1) as f64)
    }
}

// past seasons never change, keep them until restart
static DONE: Mutex<Option<HashMap<(String, u32), Season>>> = Mutex::new(None);

/// Matchmaking seasons the player played in (newest first). pid is the FACEIT player id. Blocking.
pub fn seasons(key: &str, pid: &str) -> Result<Vec<Season>, String> {
    let now = now_ms();
    let out: Vec<Result<Option<Season>, String>> = std::thread::scope(|sc| {
        let hs: Vec<_> = MM_SEASONS
            .iter()
            .filter_map(|&(n, a, b)| {
                let start = iso_ms(a)?;
                let end = if b.is_empty() { 0 } else { iso_ms(b)? };
                (start <= now).then_some((n, start, end))
            })
            .map(|(n, start, end)| sc.spawn(move || one_season(key, pid, n, start, end)))
            .collect();
        hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err(t!("failure").into()))).collect()
    });
    let mut list = Vec::new();
    for r in out {
        if let Some(s) = r? {
            list.push(s);
        }
    }
    Ok(list)
}

fn one_season(key: &str, pid: &str, n: u32, start: u64, end: u64) -> Result<Option<Season>, String> {
    const API: &str = "https://open.faceit.com/data/v4";
    let current = end == 0;
    let ck = (pid.to_string(), n);
    if !current {
        let done = DONE.lock().unwrap().as_ref().and_then(|m| m.get(&ck).cloned());
        if let Some(s) = done {
            return Ok((s.n > 0).then_some(s));
        }
    }
    let to = if current { now_ms() + 3_600_000 } else { end };
    // matches within the season dates, up to 1000 (from/to in milliseconds)
    let mut games: Vec<Game> = Vec::new();
    for page in 0..10 {
        let url = format!("{API}/players/{pid}/games/cs2/stats?offset={}&limit=100&from={start}&to={to}", page * 100);
        let v = fget(key, &url)?.unwrap_or(Value::Null);
        let items = v["items"].as_array().cloned().unwrap_or_default();
        games.extend(items.iter().map(|g| game(&g["stats"])).filter(|g| g.t >= start && g.t < to));
        if items.len() < 100 {
            break;
        }
    }
    let adr: Vec<f64> = games.iter().filter_map(|g| g.adr).collect();
    let hs: Vec<f64> = games.iter().filter_map(|g| g.hs).collect();
    let season = Season {
        number: n,
        start,
        end,
        current,
        n: games.len() as u32,
        w: games.iter().filter(|g| g.win).count() as u32,
        k: games.iter().map(|g| g.k).sum(),
        d: games.iter().map(|g| g.d).sum(),
        adr: (!adr.is_empty()).then(|| adr.iter().sum::<f64>() / adr.len() as f64),
        hs: (!hs.is_empty()).then(|| hs.iter().sum::<f64>() / hs.len() as f64),
        best: max_by(games.iter(), |g| Some(g.k as f64)).cloned(),
    };
    if !current {
        DONE.lock().unwrap().get_or_insert_with(HashMap::new).insert(ck, season.clone());
    }
    Ok((season.n > 0).then_some(season))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso() {
        assert_eq!(iso_ms("1970-01-02T00:00:00Z"), Some(86_400_000));
        assert_eq!(iso_ms("2024-03-01T00:00:00.000Z"), Some(1_709_251_200_000));
    }

    #[test]
    fn maps() {
        assert_eq!(map_id("Dust2"), "de_dust2");
        assert_eq!(map_id("de_mirage"), "de_mirage");
    }
}
