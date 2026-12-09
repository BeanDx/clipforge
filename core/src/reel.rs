// A reel built from several demos: moments picked in a demo that was later switched away from are
// rendered together with the current ones, in one video and one CS2 session (render.rs moves on to
// the next demo by itself). So each moment stores everything the render needs without its demo
// loaded: player slot, roster (victims for replays, voice mask) and hits. Saved to data_dir/reel.json.
use crate::demo::{Clip, Hurt, Member, Parsed};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const TICK: i64 = 64;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub demo: String,
    pub title: String,
    pub map: String,
    pub player: String,
    pub slot: u32,
    pub roster: Vec<Member>,
    pub hurts: Vec<Hurt>,
    pub clip: Clip,
    pub added_at: u64,
}

fn file() -> PathBuf {
    crate::util::data_dir().join("reel.json")
}

pub fn load() -> Vec<Entry> {
    std::fs::read_to_string(file())
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<Entry>>(&s).ok())
        .map(|v| v.into_iter().filter(|e| !e.demo.is_empty()).collect())
        .unwrap_or_default()
}

pub fn save(list: &[Entry]) -> Result<(), String> {
    let p = file();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(p, serde_json::to_string(list).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// A moment of the open demo, with everything the render needs once the demo is closed
pub fn entry(p: &Parsed, clip: &Clip, title: &str, map: &str) -> Option<Entry> {
    let slot = p.players.iter().find(|x| x.id == clip.steamid).and_then(|x| x.slot).filter(|s| (1..=10).contains(s))?;
        // some slack: the trim setting may widen the clip a little
    let (lo, hi) = (clip.start - 10 * TICK, clip.end + 10 * TICK);
    Some(Entry {
        demo: p.path.clone(),
        title: title.to_string(),
        map: map.to_string(),
        player: p.players.iter().find(|x| x.id == clip.steamid).map(|x| x.name.clone()).unwrap_or_else(|| clip.name.clone()),
        slot,
        roster: p.roster.iter().filter(|m| m.slot > 0).cloned().collect(),
        hurts: p.hurts.iter().filter(|h| h.steamid == clip.steamid && clip.victims.contains(&h.victim) && h.tick >= lo && h.tick <= hi).cloned().collect(),
        clip: clip.clone(),
        added_at: now(),
    })
}

