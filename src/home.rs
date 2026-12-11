// Home tab data from the core: where you are in the game right now, weekly tiles, playtime by day,
// session summary, match history.
use clipforge_core::gsi::{History, LiveView, MatchRec, RoundRec, SessionRec, is_roundless};
use clipforge_core::util::{Local, now_ms};
use std::collections::BTreeMap;

const DAY: u64 = 86_400_000;

pub fn map_name(m: &str) -> String {
    let known = match m {
        "de_dust2" => "Dust II",
        "de_mirage" => "Mirage",
        "de_inferno" => "Inferno",
        "de_nuke" => "Nuke",
        "de_ancient" => "Ancient",
        "de_anubis" => "Anubis",
        "de_vertigo" => "Vertigo",
        "de_overpass" => "Overpass",
        "de_train" => "Train",
        "de_italy" => "Italy",
        "de_office" => "Office",
        _ => "",
    };
    if !known.is_empty() {
        return known.into();
    }
    let n = m.strip_prefix("de_").or_else(|| m.strip_prefix("cs_")).or_else(|| m.strip_prefix("ar_")).unwrap_or(m);
    let mut c = n.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// signature map tints
pub fn map_tint(m: &str) -> u32 {
    match m {
        "de_dust2" => 0xd9a55b,
        "de_mirage" => 0xe0b46c,
        "de_inferno" => 0xe2683c,
        "de_nuke" => 0x4fa3d9,
        "de_ancient" => 0x5fae6e,
        "de_anubis" => 0x3fb6b0,
        "de_vertigo" => 0x8aa6c8,
        "de_overpass" => 0x7fa86b,
        "de_train" => 0x9a9fa6,
        _ => 0x2ee6c0,
    }
}

pub fn mode_name(m: &str) -> String {
    let n = match m {
        "competitive" => "Competitive",
        "premier" => "Premier",
        "casual" => "Casual",
        "deathmatch" => "Deathmatch",
        "scrimcomp2v2" | "wingman" => "Wingman",
        "gungameprogressive" | "armsrace" => "Arms Race",
        "training" => "Training",
        "custom" => "Custom",
        "survival" => "Danger Zone",
        "cooperative" | "coopmission" => "Co-op",
        "retake" | "retakes" => "Retakes",
        "rush" => "Rush",
        _ => return m.replace('_', " "),
    };
    n.into()
}

pub fn weapon(w: &str) -> String {
    match w {
        "ssg08" => "SSG 08".into(),
        "awp" => "AWP".into(),
        "ak47" => "AK-47".into(),
        "m4a1_silencer" => "M4A1-S".into(),
        "m4a1" => "M4A4".into(),
        "deagle" => "Deagle".into(),
        "usp_silencer" => "USP-S".into(),
        "glock" => "Glock".into(),
        "?" => "?".into(),
        _ => w.replace('_', " ").to_uppercase(),
    }
}

// Where you are in CS2 right now
pub struct Place {
    pub kind: &'static str, // off | menu | official | community | local | demo | game
    pub badge: &'static str,
    pub title: String,
    pub sub: String,
    pub hint: bool, // server unknown: no -condebug
}

pub fn place(live: &LiveView) -> Place {
    let p = |kind, badge, title: String, sub: String| Place { kind, badge, title, sub, hint: false };
    if !live.connected {
        return p("off", "OFF", t!("CS2 is not running").into(), String::new());
    }
    let s = &live.server;
        // Rush maps have internal names (rush_001…), don't show them
    let rush = live.map.trim_start_matches("de_").trim_start_matches("cs_").starts_with("rush_");
    let map = if rush { String::new() } else { map_name(&live.map) };
    let mode = if live.mode.is_empty() { String::new() } else { mode_name(&live.mode) };
    let join = |v: &[&str]| v.iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
    if live.map.is_empty() || (live.activity == "menu" && s.kind.is_empty()) {
        return p("menu", "MENU", t!("In the CS2 main menu").into(), t!("waiting for a match").into());
    }
    match s.kind.as_str() {
        "official" => p("official", "VALVE", join(&[&mode, &map]), t!("official Valve server").into()),
        "community" => {
            let players = if s.max > 0 { t!("{n}/{max} players", n = s.players, max = s.max) } else { String::new() };
            let title = if s.name.is_empty() { t!("Server {addr}", addr = s.addr) } else { s.name.clone() };
            p("community", "SERVER", title, join(&[&mode, &map, &players]))
        }
        "local" => p("local", "LOCAL", t!("Own game").into(), join(&[&mode, &map, t!("local server")])),
        "demo" => p("demo", "DEMO", t!("Watching a demo").into(), map),
        _ => {
            let t = join(&[&mode, &map]);
            Place { kind: "game", badge: "LIVE", title: if t.is_empty() { t!("In game").into() } else { t }, sub: String::new(), hint: !s.log }
        }
    }
}

pub fn when(ms: u64) -> String {
    let t = Local::at(ms);
    let today = Local::at(now_ms()).day;
    let hm = format!("{:02}:{:02}", t.h, t.mi);
    if t.day == today {
        t!("today {hm}", hm)
    } else if t.day == today - 1 {
        t!("yesterday {hm}", hm)
    } else {
        format!("{:02}.{:02} {hm}", t.d, t.mo)
    }
}

// hours from Steam minutes: whole numbers from 10 hours up, tenths below that
pub fn hours(min: u64) -> String {
    if min >= 600 { (min as f64 / 60.0).round().to_string() } else { format!("{}", (min as f64 / 6.0).round() / 10.0) }
}

pub fn fmt_h(sec: u64) -> String {
    if sec >= 3600 { t!("{h} h {m} min", h = sec / 3600, m = (sec % 3600 + 30) / 60) } else { t!("{m} min", m = (sec + 30) / 60) }
}

pub fn kd(k: u32, d: u32) -> String {
    format!("{:.2}", k as f64 / d.max(1) as f64)
}

pub fn pct(a: u32, b: u32) -> u32 {
    if b > 0 { (a as f64 / b as f64 * 100.0).round() as u32 } else { 0 }
}

// thousands separated by a space: 2 417
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('\u{a0}');
        }
        out.push(ch);
    }
    out
}

    // on community servers the map comes with the server name: "de_dust2 | AWPDM #12 | Moscow"
pub fn split_map(raw: &str) -> (String, String) {
    let mut it = raw.split(" | ");
    let map = it.next().unwrap_or("").trim().to_string();
    (map, it.collect::<Vec<_>>().join(" | ").trim().to_string())
}

// Match result: text and kind (1 win, -1 loss, 0 draw/other, 2 didn't finish)
pub fn result_of(m: &MatchRec) -> (String, i8) {
    match m.result.as_str() {
        "win" => (t!("win").into(), 1),
        "loss" => (t!("loss").into(), -1),
        "draw" => (t!("draw").into(), 0),
        _ if is_roundless(&m.mode) => (mode_name(&m.mode), 0),
        _ if m.finished => (String::new(), 0),
        _ => (t!("didn't finish").into(), 2),
    }
}

pub fn score_of(m: &MatchRec) -> String {
    if m.score_ct == 0 && m.score_t == 0 {
        return String::new();
    }
    if m.team == "CT" { format!("{}:{}", m.score_ct, m.score_t) } else { format!("{}:{}", m.score_t, m.score_ct) }
}

    // match history skips deathmatch and sessions shorter than 2 minutes
fn noise(m: &MatchRec) -> bool {
    is_roundless(&m.mode) || m.ended.unwrap_or(m.started).saturating_sub(m.started) < 2 * 60_000
}

#[derive(Default)]
pub struct Week {
    pub n: usize,
    pub k: u32,
    pub d: u32,
    pub hs: u32,
    pub w: u32,
}

pub const WD: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];

pub struct Days {
    pub hours: [f32; 14],
    pub labels: [&'static str; 14],
    pub tracked: u64, // seconds over 14 days
    pub active: usize,
    pub longest: Option<(u64, &'static str)>,
}

pub struct Session {
    pub rec: SessionRec,
    pub matches: Vec<MatchRec>,
    pub k: u32,
    pub d: u32,
    pub hs: u32,
    pub best: Option<(String, RoundRec)>, // map and round
    pub top_gun: Option<(String, u32)>,
}

// everything Home shows from history; recomputed only when the history changes
pub struct View {
    pub matches: Vec<MatchRec>, // newest first, map without the server name
    pub servers: Vec<String>,   // server name for each match
    pub shown: Vec<usize>,      // indices of matches shown in history (noise filtered out)
    pub week: Week,
    pub days: Days,
    pub session: Option<Session>,
}

impl View {
    pub fn new(h: &History) -> View {
        let now = now_ms();
        let mut ms: Vec<MatchRec> = h.matches.clone();
        ms.sort_by(|a, b| b.started.cmp(&a.started));
        let mut servers = Vec::with_capacity(ms.len());
        for m in ms.iter_mut() {
            let (map, server) = split_map(&m.map);
            m.map = map;
            servers.push(server);
        }
        let shown = (0..ms.len()).filter(|&i| !noise(&ms[i])).collect();

        let mut week = Week::default();
        for m in ms.iter().filter(|m| m.started >= now.saturating_sub(7 * DAY)) {
            week.n += 1;
            week.k += m.kills;
            week.d += m.deaths;
            week.hs += m.hs;
            week.w += (m.result == "win") as u32;
        }

        let mut days = Days { hours: [0.0; 14], labels: [""; 14], tracked: 0, active: 0, longest: None };
        for i in 0..14 {
            let t = Local::at(now.saturating_sub((13 - i as u64) * DAY));
            let sec = h.days.get(&t.day_key()).copied().unwrap_or(0);
            days.hours[i] = sec as f32 / 3600.0;
            days.labels[i] = clipforge_core::i18n::tr(WD[t.wd as usize]);
            days.tracked += sec;
    // days you actually played (5+ minutes) and the longest of them
            if sec >= 300 {
                days.active += 1;
                if days.longest.is_none_or(|(s, _)| sec > s) {
                    days.longest = Some((sec, clipforge_core::i18n::tr(WD[t.wd as usize])));
                }
            }
        }

        let session = h.sessions.iter().max_by_key(|s| s.started).map(|s| {
            let sm: Vec<MatchRec> = ms.iter().filter(|m| s.matches.contains(&m.id)).cloned().collect();
            let (k, d, hs) = sm.iter().fold((0, 0, 0), |a, m| (a.0 + m.kills, a.1 + m.deaths, a.2 + m.hs));
            let best = sm
                .iter()
                .flat_map(|m| m.rounds.iter().map(move |r| (m.map.clone(), r.clone())))
                .max_by(|a, b| a.1.kills.cmp(&b.1.kills).then(a.1.hs.cmp(&b.1.hs)));
            let mut guns: BTreeMap<String, u32> = BTreeMap::new();
            for m in &sm {
                for (w, n) in &m.weapons {
                    *guns.entry(w.clone()).or_insert(0) += n;
                }
            }
            let top_gun = guns.into_iter().max_by_key(|g| g.1);
            Session { rec: s.clone(), matches: sm, k, d, hs, best, top_gun }
        });

        View { matches: ms, servers, shown, week, days, session }
    }
}

// ---------- history: matches from the game + FACEIT + Valve + downloaded demos ----------

use clipforge_core::faceit::FaceitMatch;
use clipforge_core::replays::Replay;
use clipforge_core::valve::ValveMatch;

const MIN: u64 = 60_000;

/// A match history row: indices into the match, FACEIT, Valve and demo lists
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub t: u64,
    pub m: Option<usize>,
    pub f: Option<usize>,
    pub v: Option<usize>,
    pub demo: Option<usize>,
    pub hl: usize,
}

fn within(a: u64, b: u64, d: u64) -> bool {
    a.abs_diff(b) < d
}

/// FACEIT (1-<uuid>-1-1.dem) and Valve (match730_...) demos belong to their platform match by name
fn platform_demo(r: &Replay) -> bool {
    let n = std::path::Path::new(&r.path).file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
    n.starts_with("match730_") || (n.starts_with("1-") && n.len() > 40)
}
/// a downloaded demo that looks like a match with no platform: same map, file appeared soonest after the match
/// (within 3 days), not a platform demo and not taken by another row
fn demo_for(m: &MatchRec, rp: &[Replay], taken: &[usize]) -> Option<usize> {
    let end = m.ended.unwrap_or(m.started);
    rp.iter()
        .enumerate()
        .filter(|(i, r)| !taken.contains(i) && !platform_demo(r) && r.map == m.map && r.modified >= m.started && r.modified.saturating_sub(end) < 3 * DAY)
        .min_by_key(|(_, r)| r.modified)
        .map(|(i, _)| i)
}
/// a FACEIT demo is recognized by its file name: 1-<match uuid>-1-1.dem
fn faceit_demo(f: &FaceitMatch, rp: &[Replay]) -> Option<usize> {
    let id = f.id.to_lowercase();
    rp.iter().position(|r| r.path.to_lowercase().contains(&id))
}
/// game match ↔ FACEIT match: same map and started at nearly the same time
fn faceit_for(m: &MatchRec, fc: &[FaceitMatch]) -> Option<usize> {
    fc.iter().position(|f| f.map == m.map && within(f.started, m.started, 20 * MIN)).or_else(|| {
        fc.iter().position(|f| {
            (f.map.is_empty() || f.map == m.map)
                && m.started + 5 * MIN >= f.started
                && m.started <= if f.finished > 0 { f.finished } else { f.started + 60 * MIN }
        })
    })
}
/// a Valve demo is recognized by its file name: match730_<reservation>_<port>_<ip>.dem
fn valve_demo(v: &ValveMatch, rp: &[Replay]) -> Option<usize> {
    rp.iter().position(|r| r.path.to_lowercase().contains(&v.name))
}
/// game match ↔ Valve match: same map (if Valve named it) and the game started within the match (±10 minutes)
fn valve_for(m: &MatchRec, vm: &[ValveMatch]) -> Option<usize> {
    vm.iter().position(|v| {
        let span = v.duration * 1000 + 10 * MIN;
        (v.map.is_empty() || v.map == m.map) && m.started + span >= v.started && m.started <= v.started + span
    })
}

pub fn rows(view: &View, rp: &[Replay], fc: &[FaceitMatch], vm: &[ValveMatch]) -> Vec<Row> {
    let mut gsi_rows: Vec<Row> = Vec::new();
    // the game may have recorded one FACEIT/Valve match in pieces (reconnect, CS2 restart):
    // keep one row, the longest piece, and add up the moments from all of them
    let mut parts: Vec<(String, Vec<Row>)> = Vec::new();
    for &i in &view.shown {
        let m = &view.matches[i];
        let f = faceit_for(m, fc);
        let v = if f.is_some() { None } else { valve_for(m, vm) };
        // a platform match gets only its own demo by name; the guess by map and time is for the rest (below)
        let demo = f.and_then(|f| faceit_demo(&fc[f], rp)).or_else(|| v.and_then(|v| valve_demo(&vm[v], rp)));
        let x = Row { t: m.started, m: Some(i), f, v, demo, hl: m.rounds.iter().filter(|r| !r.tags.is_empty()).count() };
        match f.map(|f| fc[f].id.clone()).or_else(|| v.map(|v| vm[v].id.clone())) {
            None => gsi_rows.push(x),
            Some(id) => match parts.iter_mut().find(|p| p.0 == id) {
                Some(p) => p.1.push(x),
                None => parts.push((id, vec![x])),
            },
        }
    }
    for (_, g) in parts {
        let rounds = |r: &Row| r.m.map_or(0, |i| view.matches[i].rounds.len());
        let mut main = g.iter().fold(g[0].clone(), |a, b| if rounds(b) > rounds(&a) { b.clone() } else { a });
        main.demo = main.demo.or_else(|| g.iter().find_map(|x| x.demo));
        main.hl = g.iter().map(|x| x.hl).sum();
        gsi_rows.push(main);
    }
    // guessed demos for game matches without a platform, oldest match first so each gets the next file
    let mut taken: Vec<usize> = gsi_rows.iter().filter_map(|x| x.demo).collect();
    let mut order: Vec<usize> = (0..gsi_rows.len()).filter(|&j| gsi_rows[j].f.is_none() && gsi_rows[j].v.is_none() && gsi_rows[j].demo.is_none()).collect();
    order.sort_by_key(|&j| gsi_rows[j].t);
    for j in order {
        if let Some(d) = gsi_rows[j].m.and_then(|i| demo_for(&view.matches[i], rp, &taken)) {
            taken.push(d);
            gsi_rows[j].demo = Some(d);
        }
    }
    let mut all = gsi_rows.clone();
    for (i, f) in fc.iter().enumerate() {
        if !gsi_rows.iter().any(|x| x.f == Some(i)) {
            all.push(Row { t: f.started, f: Some(i), demo: faceit_demo(f, rp), ..Default::default() });
        }
    }
    for (i, v) in vm.iter().enumerate() {
        if !gsi_rows.iter().any(|x| x.v == Some(i)) {
            all.push(Row { t: v.started, v: Some(i), demo: valve_demo(v, rp), ..Default::default() });
        }
    }
    for (i, r) in rp.iter().enumerate() {
        if !all.iter().any(|x| x.demo == Some(i)) {
            all.push(Row { t: r.modified, demo: Some(i), ..Default::default() });
        }
    }
    all.sort_by(|a, b| b.t.cmp(&a.t));
    all.truncate(30);
    all
}
