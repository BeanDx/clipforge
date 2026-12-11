// Achievements and badges of your own profile, counted from three sources:
// 1) game history (gsi.rs): aces, 4Ks, all-headshot rounds, knives, matches, wins, MVPs, hours;
// 2) feats from parsed demos (demo.rs): clutches, wallbangs, no-scopes, ninja defuses etc. Opening a
//    demo records moments of your own Steam accounts only, without repeats (file + round);
// 3) the finished render counter.
// Almost every badge has three tiers: bronze → silver → gold. One-offs (1v5 clutch) go straight to gold.
// Stored in achievements.json; on first run imported from the previous version (cf-achievements).
use crate::demo::Clip;
use crate::gsi::History;
use crate::util::{data_dir, now_ms};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
struct Feat {
    t: Vec<String>,
    k: u32,
    cl: u32,
    sc: i64,
    at: u64,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
struct Store {
    feats: BTreeMap<String, Feat>,
    renders: u32,
}

static LOCK: Mutex<()> = Mutex::new(());

fn file() -> PathBuf {
    data_dir().join("achievements.json")
}

fn load() -> Store {
    if let Ok(b) = fs::read(file()) {
        return serde_json::from_slice(&b).unwrap_or_default();
    }
    // first run: whatever the previous version had collected
    let s: Store = crate::settings::legacy("cf-achievements").and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
    save(&s);
    s
}

fn save(s: &Store) {
    let p = file();
    if let Some(d) = p.parent() {
        let _ = fs::create_dir_all(d);
    }
    let tmp = p.with_extension("json.tmp");
    if serde_json::to_vec(s).is_ok_and(|b| fs::write(&tmp, b).is_ok()) {
        let _ = fs::rename(&tmp, &p);
    }
}

/// Moments of a parsed demo → feats of your own accounts. true if something was added.
pub fn record_demo(path: &str, size: u64, clips: &[Clip]) -> bool {
    let ids = crate::steam::steam_ids();
    if ids.is_empty() || clips.is_empty() {
        return false;
    }
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let base = format!("{file}:{size}");
    let _g = LOCK.lock().unwrap();
    let mut s = load();
    let mut changed = false;
    for c in clips.iter().filter(|c| ids.contains(&c.steamid)) {
        let k = format!("{base}#{}", c.round);
        if s.feats.contains_key(&k) {
            continue;
        }
        s.feats.insert(k, Feat { t: c.tags.clone(), k: c.kills, cl: c.clutch, sc: c.score as i64, at: now_ms() });
        changed = true;
    }
    if changed {
        save(&s);
    }
    changed
}

pub fn note_render() {
    let _g = LOCK.lock().unwrap();
    let mut s = load();
    s.renders += 1;
    save(&s);
}

/// Renders done on this PC
pub fn render_count() -> u32 {
    let _g = LOCK.lock().unwrap();
    load().renders
}

// Renders done by every copy of FragLight, just for fun. After each finished render one empty
// request goes to the Abacus counter service: no file name, nothing from the demo. The last known
// number is kept on disk, so something shows up offline too.
const ABACUS: &str = "https://abacus.jasoncameron.dev";
const ABACUS_KEY: &str = "clipforge-beandx/renders";

fn global_cache() -> std::path::PathBuf {
    crate::util::data_dir().join("renders_global.txt")
}

/// The last known number of renders by everyone (0 if never fetched)
pub fn global_renders_cached() -> u64 {
    std::fs::read_to_string(global_cache()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// Renders by everyone; None when the service didn't answer
pub fn global_renders() -> Option<u64> {
    abacus("get")
}

/// One more finished render: counts it and returns the new total
pub fn global_renders_hit() -> Option<u64> {
    abacus("hit")
}

fn abacus(op: &str) -> Option<u64> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(8)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut r = agent.get(&format!("{ABACUS}/{op}/{ABACUS_KEY}")).call().ok()?;
    // no render at all yet: the key shows up with the first hit
    if r.status() == 404 {
        return Some(0);
    }
    if !r.status().is_success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&r.body_mut().read_to_string().ok()?).ok()?;
    let n = v["value"].as_u64()?;
    let _ = std::fs::write(global_cache(), n.to_string());
    Some(n)
}

// --- rules ---

pub struct Def {
    pub id: &'static str,
    pub icon: &'static str,
    pub name: &'static str,
    /// {0} is the next tier's threshold
    pub desc: &'static str,
    pub steps: &'static [u32],
    pub rare: bool,
}

const fn d(id: &'static str, icon: &'static str, name: &'static str, desc: &'static str, steps: &'static [u32]) -> Def {
    Def { id, icon, name, desc, steps, rare: false }
}
const fn r(id: &'static str, icon: &'static str, name: &'static str, desc: &'static str) -> Def {
    Def { id, icon, name, desc, steps: &[1], rare: true }
}

pub const ALL: [Def; 24] = [
    d("ace", "★", "Ace", "Kill the whole enemy team in one round {0} times", &[1, 10, 50]),
    d("4k", "◆", "Four of five", "Get a 4K in a round {0} times", &[5, 25, 100]),
    d("allhs", "⊕", "Headhunter", "Win {0} rounds where every kill is a headshot", &[5, 25, 100]),
    d("knife", "†", "Butcher", "Get {0} knife kills", &[1, 10, 50]),
    d("clutch", "♛", "Clutcher", "Win {0} clutches", &[1, 10, 50]),
    d("clutch4", "♚", "One against all", "Win a 1v4 or 1v5 clutch {0} times", &[1, 5, 20]),
    r("clutch5", "✪", "1v5 clutch", "Win a round alone against five"),
    d("wall", "▦", "X-ray", "Get {0} wallbang kills", &[5, 25, 100]),
    d("smoke", "☁", "Through the fog", "Get {0} kills through smoke", &[5, 25, 100]),
    d("noscope", "◎", "No scope needed", "Get {0} sniper no-scopes", &[1, 10, 50]),
    d("air", "⤒", "Jumper", "Get {0} jump-shot kills", &[5, 25, 100]),
    d("blind", "◐", "Blind faith", "Get {0} kills while flashed", &[1, 10, 50]),
    d("collat", "⁑", "Two for one", "Get {0} collaterals", &[1, 5, 25]),
    d("ninja", "☾", "Ninja", "Defuse the bomb while enemies are alive {0} times", &[1, 5, 20]),
    d("long", "↗", "Long shot", "Get {0} kills from 40+ meters", &[5, 25, 100]),
    d("eco", "$", "Eco hero", "Get {0} multikills on an eco", &[1, 10, 50]),
    d("legend", "✦", "Legendary", "Get {0} Legend-tier moments", &[1, 10, 50]),
    r("aceHs", "☠", "Headshot ace", "An ace with all five kills headshots"),
    r("aceKnife", "⚔", "Major style", "Finish an ace or a clutch with the knife"),
    d("matches", "▣", "Veteran", "Play {0} matches with FragLight open", &[10, 100, 500]),
    d("wins", "▲", "Winner", "Win {0} matches", &[10, 100, 500]),
    d("mvp", "✧", "MVP", "Be round MVP {0} times", &[10, 100, 500]),
    d("hours", "◷", "No sleep", "Spend {0} h in game with FragLight open", &[10, 100, 1000]),
    d("renders", "▶", "Director", "Finish {0} renders", &[1, 25, 100]),
];

pub const TIER_NAMES: [&str; 3] = ["bronze", "silver", "gold"];
/// Color per rank: locked, bronze, silver, gold (rare one-offs are gold too)
pub const TIER_COLOR: [u32; 4] = [0x55637a, 0xc98a52, 0xc7d0da, 0xf5c518];

fn counters(h: &History, s: &Store) -> BTreeMap<&'static str, u32> {
    let mut c: BTreeMap<&'static str, u32> = ALL.iter().map(|a| (a.id, 0)).collect();
    let mut inc = |id: &'static str| *c.get_mut(id).unwrap() += 1;
    let (mut d_ace, mut d4k, mut d_hs, mut d_knife) = (0, 0, 0, 0);
    let mut ace_hs = 0;
    let mut ace_knife = 0;
    for f in s.feats.values() {
        let has = |tag: &str| f.t.iter().any(|t| crate::demo::norm_tag(t) == tag);
        if f.k >= 5 {
            d_ace += 1;
        }
        if f.k == 4 {
            d4k += 1;
        }
        if has("all headshots") {
            d_hs += 1;
        }
        if has("knife kills") {
            d_knife += 1;
        }
        if f.cl > 0 {
            inc("clutch");
        }
        if f.cl >= 4 {
            inc("clutch4");
        }
        if f.cl >= 5 {
            inc("clutch5");
        }
        for (tag, id) in [("wallbang", "wall"), ("through smoke", "smoke"), ("no-scope", "noscope"), ("jumping", "air"), ("while blind", "blind"), ("collateral", "collat"), ("ninja defuse", "ninja")] {
            if has(tag) {
                inc(id);
            }
        }
        // "42 m"
        if f.t.iter().any(|t| crate::demo::norm_tag(t).strip_suffix(" m").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))) {
            inc("long");
        }
        if has("eco") && f.k >= 2 {
            inc("eco");
        }
        if f.sc >= 130 {
            inc("legend");
        }
        if f.k >= 5 && has("all headshots") {
            ace_hs += 1;
        }
        if (f.k >= 5 || f.cl > 0) && has("knife kills") {
            ace_knife += 1;
        }
    }
    let (mut g_ace, mut g4k, mut g_hs, mut g_knife) = (0, 0, 0, 0);
    let (mut matches, mut wins, mut mvp) = (0, 0, 0);
    for m in &h.matches {
        for r in &m.rounds {
            if r.kills >= 5 {
                g_ace += 1;
            }
            if r.kills == 4 {
                g4k += 1;
            }
            if r.kills >= 2 && r.hs == r.kills {
                g_hs += 1;
            }
            if r.knife {
                g_knife += 1;
            }
            if r.kills >= 5 && r.hs == r.kills {
                ace_hs = ace_hs.max(1);
            }
            if r.kills >= 5 && r.knife {
                ace_knife = ace_knife.max(1);
            }
        }
        if m.finished {
            matches += 1;
        }
        if m.result == "win" {
            wins += 1;
        }
        mvp += m.mvps;
    }
    // the same rounds can be both in the history and in a demo: take the bigger count, not the sum
    c.insert("ace", d_ace.max(g_ace));
    c.insert("4k", d4k.max(g4k));
    c.insert("allhs", d_hs.max(g_hs));
    c.insert("knife", d_knife.max(g_knife));
    c.insert("aceHs", ace_hs);
    c.insert("aceKnife", ace_knife);
    c.insert("matches", matches);
    c.insert("wins", wins);
    c.insert("mvp", mvp);
    c.insert("hours", (h.days.values().sum::<u64>() / 3600) as u32);
    c.insert("renders", s.renders);
    c
}

/// Badge state: tier (0 is locked) and progress to the next one
#[derive(Clone, Copy)]
pub struct Badge {
    pub def: &'static Def,
    pub value: u32,
    pub tier: usize,
    /// 0 locked, 1..3 bronze..gold (one-offs go straight to 3)
    pub level: usize,
    pub max: bool,
    pub next: u32,
    pub progress: f32,
    pub rank: f32,
}

impl Badge {
    pub fn name(&self) -> &'static str {
        crate::i18n::tr(self.def.name)
    }
    pub fn desc(&self) -> String {
        crate::i18n::tr(self.def.desc).replace("{0}", &self.next.to_string())
    }
    pub fn color(&self) -> u32 {
        TIER_COLOR[self.level]
    }
    pub fn tier_name(&self) -> &'static str {
        if self.tier == 0 {
            t!("locked")
        } else if self.def.steps.len() == 1 {
            t!("rare")
        } else {
            crate::i18n::tr(TIER_NAMES[self.tier - 1])
        }
    }
}

pub fn evaluate(h: &History) -> Vec<Badge> {
    let s = {
        let _g = LOCK.lock().unwrap();
        load()
    };
    let c = counters(h, &s);
    ALL.iter()
        .map(|a| {
            let v = c.get(a.id).copied().unwrap_or(0);
            let st = a.steps;
            let tier = st.iter().filter(|&&x| v >= x).count();
            let max = tier >= st.len();
            let next = if max { st[st.len() - 1] } else { st[tier] };
            let prev = if tier > 0 { st[tier - 1] } else { 0 };
            let level = if tier == 0 { 0 } else if st.len() == 1 { 3 } else { tier };
            let progress = if max { 1.0 } else { ((v as f32 - prev as f32) / (next.saturating_sub(prev)).max(1) as f32).clamp(0.0, 1.0) };
            let rank = level as f32 * 100.0 + if a.rare { 50.0 } else { 0.0 } + (st[tier.saturating_sub(1)] as f32 / 10.0).min(49.0);
            Badge { def: a, value: v, tier, level, max, next, progress, rank }
        })
        .collect()
}

/// Best unlocked badges, for the profile header and the player card
pub fn top(list: &[Badge], n: usize) -> Vec<Badge> {
    let mut v: Vec<Badge> = list.iter().filter(|b| b.tier > 0).copied().collect();
    v.sort_by(|a, b| b.rank.total_cmp(&a.rank));
    v.truncate(n);
    v
}
