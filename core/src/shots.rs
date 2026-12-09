// "How you shoot" on Home: from downloaded demos, how many kills were headshots, taps (1–2 bullets
// within 0.6 s before the kill) and sprays (5+). Parsing takes ~2 s per demo, so per-demo results are
// cached in home-stats.json (key "path|size").
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const TICK: f64 = 64.0;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub kills: u32,
    pub hs: u32,
    pub deaths: u32,
    pub taps: u32,
    pub sprays: u32,
}

pub type Cache = BTreeMap<String, Stats>;

pub fn key(path: &str, size: u64) -> String {
    format!("{path}|{size}")
}

fn file() -> std::path::PathBuf {
    crate::util::data_dir().join("home-stats.json")
}

pub fn load() -> Cache {
    if let Ok(raw) = std::fs::read(file()) {
        return serde_json::from_slice(&raw).unwrap_or_default();
    }
    let c: Cache = crate::settings::legacy("cf-home-demo-stats").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    if !c.is_empty() {
        save(&c);
    }
    c
}

pub fn save(c: &Cache) {
    if let Some(d) = file().parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(j) = serde_json::to_vec(c) {
        let _ = std::fs::write(file(), j);
    }
}

fn num(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0)
}

fn id(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// Totals of one demo for the given steamid
pub fn count(path: &str, steamid: &str) -> Result<Stats, String> {
    let out = crate::node::run("parse.cjs", &[path])?;
    let raw: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    Ok(of_raw(&raw, steamid))
}

fn of_raw(raw: &Value, me: &str) -> Stats {
    let start_of: BTreeMap<i64, f64> = raw["rounds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| !r["round"].is_null())
        .map(|r| (num(&r["round"]) as i64, num(&r["start"])))
        .collect();
    let mut mine: Vec<f64> = raw["fires"].as_array().into_iter().flatten().filter(|f| id(&f[1]) == me).map(|f| num(&f[0])).collect();
    mine.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let has_fires = raw["fires"].is_array();
    let shots = |tick: f64| -> Option<u32> {
        has_fires.then(|| mine.iter().filter(|&&t| t <= tick && t >= tick - 0.6 * TICK).count() as u32)
    };
    let mut s = Stats::default();
    for d in raw["events"].as_array().into_iter().flatten() {
        if id(&d["user_steamid"]) == me {
            s.deaths += 1;
        }
        if id(&d["attacker_steamid"]) != me || id(&d["user_steamid"]) == me {
            continue;
        }
            // teamkills don't count
        if !d["attacker_team_num"].is_null() && d["attacker_team_num"] == d["user_team_num"] {
            continue;
        }
        let tick = num(&d["tick"]);
            // kills before the round starts (warmup, pause) don't count
        if !start_of.is_empty() {
            let r = num(&d["total_rounds_played"]) as i64 + 1;
            if start_of.get(&r).is_some_and(|&st| tick < st) {
                continue;
            }
        }
        s.kills += 1;
        if d["headshot"].as_bool().unwrap_or(false) {
            s.hs += 1;
        }
        match shots(tick) {
            Some(n) if n <= 2 => s.taps += 1,
            Some(n) if n >= 5 => s.sprays += 1,
            _ => {}
        }
    }
    s
}
