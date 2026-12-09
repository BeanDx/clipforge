// 3D preview of a moment: the map from the installed CS2 colored from its own textures, player agent
// models posed from the demo, tracers, grenades, player POV and a free camera. View only, it doesn't
// touch the render or settings. Drawn by s3d_gpu.rs with labels and the crosshair on a canvas on top.
// Weapon models come from s3d_model.rs, voice from s3d_voice.rs, the whole-match mode from s3d/full.rs.
use crate::s3d_gpu::{Cam, Draw, Dyn, FOG, Frame};
use crate::s3d_model::{Model, POSE_CROUCH, POSE_CROUCH_RUN, POSE_IDLE, POSE_RUN, RUN_FRAMES};
use glam::Mat4;
use crate::s3d_voice::{Line, Sfx, Voice};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use crate::{App, H, Msg, ca, col, fade, mix, white};
use crate::{ACC, DIM, LINE_HI, MONO, MONO_B, RED, TEAL, TEXT, UI_M};
use clipforge_core::scene3d::{self, Data, Flight, MapMesh, Player};
use glam::Vec3;
use iced::futures::channel::mpsc;
use iced::futures::{SinkExt, StreamExt};
use iced::widget::canvas::{self, Path, Stroke};
use iced::widget::{Space, canvas as canvas_w, column, container, mouse_area, opaque, row, shader, slider, space, stack, text};
use iced::{Background, Border, Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Task, Theme, mouse};
use std::sync::Arc;
use std::time::Instant;

const TICKRATE: f64 = 64.0;
const SHOT_TICKS: f64 = 5.0;
/// volume of shots and footsteps (voice is separate)
const SFX_GAIN: f32 = 0.3;
const T_COLOR: u32 = 0xe8a33d;
const CT_COLOR: u32 = 0x5b9cf0;
const ME_COLOR: u32 = 0x2ee6c0;
const HV_CLOSE: u32 = 1;
const HV_PLAY: u32 = 2;
const HV_MODE: u32 = 10; // +i
const HV_SPEED: u32 = 20; // +i
const SPEEDS: [f64; 3] = [0.25, 0.5, 1.0];
const HV_VOICE: u32 = 30; // +i
/// whose voice is audible; everyone on every open
static VOICE_MODE: AtomicU8 = AtomicU8::new(2);

mod full;

/// What to open: a demo moment from the player's eyes
#[derive(Debug, Clone, Default)]
pub struct Target {
    pub demo: String,
    pub steamid: String,
    pub map: String,
    pub cs2: String,
    pub round: u32,
    pub name: String,
    pub start: i64,
    pub end: i64,
    pub kills: Vec<i64>,
    /// for ffmpeg (voice)
    pub hlae: String,
    /// whole match: rounds can be flipped, round is the one to start from (1..)
    pub full: bool,
    /// round change: the map and player models are already there
    pub reload: bool,
    /// models that are already loaded (don't load them again)
    pub have: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum S3Msg {
    Open(Box<Target>),
    Stage(String),
    Loaded(Result<Box<(Option<Arc<MapMesh>>, Arc<Data>)>, String>),
    /// whole match: rounds and score snapshots
    Info(Result<Arc<scene3d::MatchInfo>, String>),
    /// whole match: go to a round (index in the list)
    Round(usize),
    /// whole match: follow a player
    Spec(String),
    Avatar(String, iced::widget::image::Handle),
    /// Tab held: the scoreboard
    Tab(bool),
    /// in-game shot and footstep sounds are ready
    Sounds(HashMap<String, Arc<Vec<f32>>>),
    Flights(Vec<Flight>),
    /// a weapon or grenade model has loaded
    Model(String, Arc<Model>),
    Icons(std::path::PathBuf),
    /// voice for the segment is ready (empty if the demo has none)
    Voice(Vec<Line>),
    /// whose voice is audible: 0 teammates, 1 enemies, 2 everyone, 3 nobody
    VoiceMode(u8),
    Close,
    Play,
    Seek(f64),
    Speed(usize),
    /// 0 player POV, 1 free camera
    Mode(u8),
    /// free camera: being dragged with the mouse (right button pans)
    Drag(bool, f32, f32),
    Zoom(f32),
}

/// Free camera orbiting a point
#[derive(Debug, Clone, Copy)]
struct Free {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    dist: f32,
}

impl Free {
    fn cam(&self) -> Cam {
        let d = dir(self.pitch, self.yaw);
        Cam { eye: self.target - d * self.dist, dir: d, vfov: vfov(90.0) }
    }
}

pub struct S3d {
    t: Target,
    stage: String,
    error: Option<String>,
    map: Option<Arc<MapMesh>>,
    data: Option<Arc<Data>>,
    flights: Arc<Vec<Flight>>,
    models: HashMap<String, Arc<Model>>,
    /// folder with the game's killfeed icons
    icons: Option<std::path::PathBuf>,
    /// None while the voice is still being read
    voice: Option<(Vec<Line>, Option<Voice>)>,
    tick: f64,
    playing: bool,
    speed: usize,
    free: Option<Free>,
    last: Option<Instant>,
    fps: (u32, f32, u32),
    info: Option<Arc<scene3d::MatchInfo>>,
    ri: usize,
    avatars: HashMap<String, iced::widget::image::Handle>,
    tab: bool,
    /// loading of the current round (aborted on a round change)
    job: Option<iced::task::Handle>,
    sfx: Option<Sfx>,
    sounds: Arc<HashMap<String, Arc<Vec<f32>>>>,
    /// the player's path since the last step: where they were and how far they went
    steps: HashMap<String, (Vec3, f32)>,
    rng: Rng,
}

/// the game's fov is horizontal at 4:3, the camera's is vertical
fn vfov(fov: f32) -> f32 {
    2.0 * ((fov.to_radians() / 2.0).tan() * 0.75).atan().to_degrees()
}

/// view direction from Source angles: pitch is positive downward
fn dir(pitch: f32, yaw: f32) -> Vec3 {
    let (p, y) = (pitch.to_radians(), yaw.to_radians());
    Vec3::new(p.cos() * y.cos(), p.cos() * y.sin(), -p.sin())
}

fn lin3(hex: u32) -> [f32; 3] {
    let l = |c: u32| {
        let c = (c & 255) as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    [l(hex >> 16), l(hex >> 8), l(hex)]
}

fn lerp(a: f64, b: f64, f: f64) -> f64 {
    a + (b - a) * f
}
fn lerp_angle(a: f64, b: f64, f: f64) -> f64 {
    a + ((((b - a) % 360.0) + 540.0) % 360.0 - 180.0) * f
}
fn smooth(x: f64) -> f64 {
    let k = x.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Player state at a fractional tick
#[derive(Clone, Copy)]
struct St {
    p: Vec3,
    pitch: f32,
    yaw: f32,
    alive: bool,
    duck: f32,
    hp: Option<i32>,
}

fn state_at(d: &Data, pl: &Player, tick: f64) -> Option<St> {
    let n = pl.f.len();
    if n == 0 {
        return None;
    }
    let fi = (tick - d.start as f64) / d.step.max(1) as f64;
    let i = (fi.floor().max(0.0) as usize).min(n - 1);
    let mut a = pl.f[i].as_ref();
    let mut b = pl.f[(i + 1).min(n - 1)].as_ref();
    if a.is_none() {
        a = b;
    }
    if b.is_none() {
        b = a;
    }
    let (a, b) = (a?, b?);
    let g = |v: &Vec<Option<f64>>, k: usize| v.get(k).copied().flatten().unwrap_or(0.0);
    let f = (fi - i as f64).clamp(0.0, 1.0);
    Some(St {
        p: Vec3::new(lerp(g(a, 0), g(b, 0), f) as f32, lerp(g(a, 1), g(b, 1), f) as f32, lerp(g(a, 2), g(b, 2), f) as f32),
        pitch: lerp(g(a, 3), g(b, 3), f) as f32,
        yaw: lerp_angle(g(a, 4), g(b, 4), f) as f32,
        alive: g(a, 5) > 0.5,
        duck: lerp(g(a, 6), g(b, 6), f) as f32,
        hp: a.get(7).copied().flatten().map(|h| h as i32),
    })
}

/// Last value at a tick from a list of changes [frame number, value]
fn changes_at<T: Clone>(d: &Data, list: &[(i64, T)], tick: f64) -> Option<T> {
    let fi = (tick - d.start as f64) / d.step.max(1) as f64;
    let mut v = list.first().map(|x| x.1.clone())?;
    for (i, x) in list {
        if *i as f64 <= fi { v = x.clone() } else { break }
    }
    Some(v)
}

/// Sniper zoom as in game: fov on the first and second click; AUG/SG have no black scope
fn zoom_fov(w: &str) -> Option<([f32; 2], bool)> {
    match w {
        "AWP" => Some(([40.0, 10.0], true)),
        "SSG 08" | "SCAR-20" | "G3SG1" => Some(([40.0, 15.0], true)),
        "AUG" | "SG 553" => Some(([45.0, 45.0], false)),
        _ => None,
    }
}

/// Key of a team's player model in S3d::models
fn agent_key(team: i64) -> &'static str {
    if team == 2 { "agent_t" } else { "agent_ct" }
}

/// Where a grenade is at a fractional tick (None if not thrown yet or already landed)
fn flight_at(f: &Flight, t: f64) -> Option<Vec3> {
    let (first, last) = (f.p.first()?, f.p.last()?);
    if t < first.0 as f64 || t > last.0 as f64 {
        return None;
    }
    let i = f.p.iter().rposition(|q| q.0 as f64 <= t)?;
    let a = f.p[i];
    let b = f.p.get(i + 1).copied().unwrap_or(a);
    let k = if b.0 > a.0 { ((t - a.0 as f64) / (b.0 - a.0) as f64).clamp(0.0, 1.0) } else { 0.0 };
    Some(Vec3::new(lerp(a.1, b.1, k) as f32, lerp(a.2, b.2, k) as f32, lerp(a.3, b.3, k) as f32))
}

/// Seeded random numbers, so one grenade's smoke cloud looks the same when scrubbing
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0 as f32 / 4294967296.0
    }
}

impl S3d {
    fn team_of(&self, id: &str) -> Option<i64> {
        self.data.as_ref()?.players.iter().find(|p| p.id == id).map(|p| p.team)
    }

    /// whether this player is audible in the chosen mode
    fn heard(&self, id: &str) -> bool {
        match VOICE_MODE.load(Ordering::Relaxed) {
            2 => true,
            3 => false,
            m => {
                let (t, mine) = (self.team_of(id), self.team_of(&self.t.steamid));
                t.is_some() && if m == 0 { t == mine } else { t != mine }
            }
        }
    }

    /// sound follows demo time
    fn voice_sync(&self) {
        if let Some((_, Some(v))) = &self.voice {
            v.sync(self.tick, self.playing && self.data.is_some(), SPEEDS[self.speed], |id| self.heard(id));
        }
    }

    /// who is talking now (deduplicated)
    fn talking(&self) -> Vec<String> {
        let Some((lines, _)) = &self.voice else { return vec![] };
        let mut out: Vec<String> = vec![];
        for l in lines {
            let at = (self.tick - l.tick) / TICKRATE;
            if at >= 0.0 && at < l.dur && self.heard(&l.id) && !out.contains(&l.id) {
                out.push(l.id.clone());
            }
        }
        out
    }

    /// Shots and steps between the previous frame and this one: volume by distance to the camera, pan by direction
    fn sfx_update(&mut self, prev: f64) {
        let now = self.tick;
        if self.sfx.is_none() {
            return;
        }
        let Some(d) = self.data.clone().filter(|_| self.playing) else {
            self.steps.clear();
            return;
        };
        // scrub, a new loop or round: play nothing and restart the step path
        if now <= prev || now - prev > 32.0 {
            self.steps.clear();
            return;
        }
        let Some(cam) = self.cam() else { return };
        let right = cam.dir.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
        let place = |p: Vec3| {
            let v = p - cam.eye;
            ((v.length() * 0.0254) as f32, v.try_normalize().map_or(0.0, |n| n.dot(right)))
        };
        let pov = self.free.is_none();
        let mut plays: Vec<(String, f32, f32)> = vec![];
        for (t, id) in d.shots.iter().filter(|(t, _)| (*t as f64) > prev && (*t as f64) <= now) {
            let Some(p) = d.players.iter().find(|p| &p.id == id) else { continue };
            let Some(st) = state_at(&d, p, *t as f64) else { continue };
            let w = changes_at(&d, &p.w, *t as f64).unwrap_or_default();
            let (near, far) = scene3d::shot_sound(&w);
            let own = pov && *id == self.t.steamid;
            let (dist, pan) = place(st.p + Vec3::Z * 56.0);
            if own {
                plays.push((near.into(), 0.32, 0.15));
            } else if dist < 150.0 {
                plays.push(((if dist < 25.0 { near } else { far }).into(), 0.42 / (1.0 + dist / 12.0), pan));
            }
        }
        let keys = scene3d::step_sounds(&self.t.map);
        for p in &d.players {
            let Some(st) = state_at(&d, p, now).filter(|x| x.alive) else {
                self.steps.remove(&p.id);
                continue;
            };
            let e = self.steps.entry(p.id.clone()).or_insert((st.p, 0.0));
            let mv = (st.p - e.0).truncate().length();
            e.0 = st.p;
            let speed = mv / (now - prev) as f32 * TICKRATE as f32;
            // running (not shift-walking, not crouching); a jump in position is a respawn, not a step
            if !(135.0..400.0).contains(&speed) || st.duck > 0.5 {
                continue;
            }
            e.1 += mv;
            if e.1 < 80.0 {
                continue;
            }
            e.1 -= 80.0;
            let own = pov && p.id == self.t.steamid;
            let (dist, pan) = place(st.p);
            if own || dist < 28.0 {
                let k = keys[(self.rng.next() * keys.len() as f32) as usize % keys.len()].clone();
                plays.push((k, if own { 0.16 } else { 0.3 / (1.0 + dist / 4.0) }, if own { 0.0 } else { pan }));
            }
        }
        if let Some(sfx) = &self.sfx {
            for (k, g, pan) in plays {
                if let Some(pcm) = self.sounds.get(&k) {
                    // overall volume: quiet, in the background
                    sfx.play(pcm.clone(), g * SFX_GAIN, pan);
                }
            }
        }
    }

    fn me(&self) -> Option<&Player> {
        self.data.as_ref()?.players.iter().find(|p| p.id == self.t.steamid)
    }

    /// ticks since the player's last shot
    fn since_shot(d: &Data, id: &str, tick: f64) -> f64 {
        d.shots.iter().filter(|(t, s)| s == id && (*t as f64) <= tick).map(|(t, _)| tick - *t as f64).fold(f64::INFINITY, f64::min)
    }

    fn held(&self) -> Option<String> {
        let d = self.data.as_ref()?;
        match self.me() {
            Some(p) if !p.w.is_empty() => changes_at(d, &p.w, self.tick),
            _ => changes_at(d, &d.weapons, self.tick),
        }
    }

    fn zoom(&self) -> i64 {
        let Some(d) = self.data.as_ref() else { return 0 };
        match self.me() {
            Some(p) if !p.z.is_empty() => changes_at(d, &p.z, self.tick),
            _ => changes_at(d, &d.zoom, self.tick),
        }
        .unwrap_or(0)
    }

    /// Frame camera: free or the player's POV (with sniper zoom)
    fn cam(&self) -> Option<Cam> {
        if let Some(f) = self.free {
            return Some(f.cam());
        }
        let d = self.data.as_ref()?;
        let s = state_at(d, self.me()?, self.tick)?;
        let eye = s.p + Vec3::Z * (64.0 - 18.0 * s.duck);
        let held = self.held().unwrap_or_default();
        let z = self.zoom();
        let fov = match zoom_fov(&held) {
            Some((f, _)) if z > 0 => f[(z as usize - 1).min(1)],
            _ => 90.0,
        };
        Some(Cam { eye, dir: dir(s.pitch, s.yaw), vfov: vfov(fov) })
    }

    fn scoped(&self) -> bool {
        self.free.is_none() && self.zoom() > 0 && zoom_fov(&self.held().unwrap_or_default()).is_some_and(|(_, black)| black)
    }

    /// Player model pose by speed and crouch
    fn pose_of(&self, d: &Data, p: &Player, st: &St) -> usize {
        let t = self.tick;
        let speed = state_at(d, p, t - 8.0).map_or(0.0, |b| (st.p - b.p).truncate().length() * (TICKRATE as f32 / 8.0));
        let crouch = st.duck > 0.5;
        if speed < 30.0 {
            if crouch { POSE_CROUCH } else { POSE_IDLE }
        } else {
            // a step is about 140 units per run cycle
            let phase = ((t / TICKRATE) as f32 * speed / 140.0).fract();
            let k = ((phase * RUN_FRAMES as f32) as usize).min(RUN_FRAMES - 1);
            if crouch { POSE_CROUCH_RUN + k } else { POSE_RUN + k }
        }
    }

    /// Player model pose in the world (inches, z up, facing the view direction)
    fn agent_at(st: &St) -> Mat4 {
        Mat4::from_translation(st.p) * Mat4::from_rotation_z((st.yaw + 90.0).to_radians()) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2) * Mat4::from_scale(Vec3::splat(39.37))
    }

    /// Muzzle of the weapon in the model's hands (for the muzzle flash)
    fn muzzle(&self, p: &Player, st: &St) -> Option<Vec3> {
        let d = self.data.as_ref()?;
        let m = self.models.get(agent_key(p.team))?;
        let sock = m.sockets.get(self.pose_of(d, p, st))?;
        Some((Self::agent_at(st) * *sock).transform_point3(Vec3::new(0.0, 0.03, 0.7)))
    }

    /// Game models in the frame: the held weapon (bottom right as in game, with recoil) and grenades in flight
    fn draws(&self) -> Vec<Draw> {
        let mut out = vec![];
        let Some(d) = self.data.as_ref() else { return out };
        let t = self.tick;
        let pov = self.free.is_none();
        let alive = self.me().and_then(|p| state_at(d, p, t)).is_some_and(|s| s.alive);
        if pov && alive && !self.scoped() {
            if let Some((name, m)) = self.held().and_then(|n| self.models.get(&n).map(|m| (n, m.clone()))) {
                let knife = scene3d::is_knife(&name);
                let nade = scene3d::is_grenade(&name);
                let since = S3d::since_shot(d, &self.t.steamid, t);
                let kick = if since < 10.0 { (1.0 - since / 10.0).powi(2) as f32 } else { 0.0 };
                let sway = ((t * 0.12).sin() * 0.002) as f32;
                // "pro player" viewmodel: further right and closer to the camera, barrel almost straight
                let pos = if knife { [0.17, -0.15, -0.28] } else if nade { [0.16, -0.14, -0.26] } else { [0.165, -0.145, -0.30] };
                // sniper rifles have their origin well below the barrel, lower them so the scope lines up with the rifles
                let yoff = if m.max.y > 0.2 { -(m.max.y - 0.15) } else { 0.0 };
                let at = Mat4::from_translation(Vec3::new(pos[0] + sway, pos[1] + sway.abs() + kick * 0.006, pos[2] + kick * 0.03))
                    * Mat4::from_rotation_x(if knife { 0.2 } else { 0.03 } + kick * 0.09)
                    * Mat4::from_rotation_y(if knife { 0.35 } else { 0.05 })
                    * Mat4::from_rotation_z(if knife { 0.25 } else { 0.04 })
                    * Mat4::from_translation(Vec3::new(0.0, yoff, 0.0))
                    * Mat4::from_rotation_y(std::f32::consts::PI);
                out.push(Draw { key: name, model: m, at, vm: true, pose: 0 });
            }
        }
        // players: game models posed by speed and crouch
        for p in &d.players {
            let me = p.id == self.t.steamid;
            if me && pov {
                continue;
            }
            let Some(m) = self.models.get(agent_key(p.team)) else { continue };
            let Some(st) = state_at(d, p, t).filter(|x| x.alive) else { continue };
            let pose = self.pose_of(d, p, &st);
            // model in meters, y up, facing +z: convert to inches, z up, facing the view direction
            let at = Self::agent_at(&st);
            out.push(Draw { key: agent_key(p.team).to_string(), model: m.clone(), at, vm: false, pose });
            let held = if me { self.held() } else { changes_at(d, &p.w, t) };
            if let (Some(sock), Some((wn, wm))) = (m.sockets.get(pose), held.and_then(|n| self.models.get(&n).map(|x| (n, x.clone())))) {
                out.push(Draw { key: wn, model: wm, at: at * *sock, vm: false, pose: 0 });
            }
        }
        for (i, f) in self.flights.iter().enumerate() {
            let Some(at) = flight_at(f, t) else { continue };
            let Some(m) = scene3d::grenade_name(&f.k).and_then(|n| self.models.get(n).map(|m| (n, m.clone()))) else { continue };
            // model in meters with y up: to inches and z up; it spins in flight
            let spin = (t as f32 - f.p[0].0 as f32) * 0.25 + i as f32;
            let at = Mat4::from_translation(at) * Mat4::from_rotation_z(spin * 0.6) * Mat4::from_rotation_y(spin) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2) * Mat4::from_scale(Vec3::splat(39.37));
            out.push(Draw { key: m.0.to_string(), model: m.1, at, vm: false, pose: 0 });
        }
        out
    }

    /// Everything that moves: players, tracers, grenades
    fn dyns(&self) -> Dyn {
        let mut g = Dyn::default();
        let Some(d) = self.data.as_ref() else { return g };
        let t = self.tick;
        let pov = self.free.is_none();
        for p in &d.players {
            let Some(s) = state_at(d, p, t).filter(|s| s.alive) else { continue };
            let me = p.id == self.t.steamid;
            let c = lin3(if me { ME_COLOR } else if p.team == 2 { T_COLOR } else { CT_COLOR });
            let since = S3d::since_shot(d, &p.id, t);
            let fwd = dir(s.pitch, s.yaw);
            let eye = s.p + Vec3::Z * (64.0 - 18.0 * s.duck);
            let has_model = self.models.contains_key(agent_key(p.team));
            if !(me && pov) && has_model {
                // draws() renders the player model; a team-colored ring under the feet tells sides apart
                g.disc(s.p + Vec3::Z * 1.5, 20.0, c, 0.6);
                if since < SHOT_TICKS {
                    let k = (1.0 - since / SHOT_TICKS) as f32;
                    g.ellipsoid(self.muzzle(p, &s).unwrap_or(eye + fwd * 34.0), Vec3::splat(2.0 + 4.0 * k), lin3(0xffd26e), 1.0, 8);
                }
            } else if !(me && pov) {
                let crouch = s.duck * 18.0;
                let h = 68.0 * (1.0 - s.duck * 0.3);
                let glow = if me { 0.35 } else { 0.15 };
                g.capsule(Vec3::new(s.p.x, s.p.y, s.p.z + 34.0 - crouch * 0.5 - h / 2.0), 14.0, h, c, glow);
                g.ellipsoid(s.p + Vec3::Z * (66.0 - crouch), Vec3::splat(9.0), c, glow, 14);
                // the "nose" is where the player is looking
                let yaw = s.yaw.to_radians();
                g.boxed(s.p + Vec3::new(12.0 * yaw.cos(), 12.0 * yaw.sin(), 64.0 - crouch), Vec3::new(9.0, 2.0, 2.0), yaw, [1.0, 1.0, 1.0], 1.0);
                if since < SHOT_TICKS {
                    let k = (1.0 - since / SHOT_TICKS) as f32;
                    g.ellipsoid(eye + fwd * 30.0, Vec3::splat(3.0 + 5.0 * k), lin3(0xffd26e), 1.0, 8);
                }
            }
            // a tracer flies from the muzzle: a short segment moving forward as the bullet travels
            if since < SHOT_TICKS {
                let mut from = eye + fwd * (30.0 + since as f32 * 320.0);
                let mut to = eye + fwd * (30.0 + since as f32 * 320.0 + 260.0);
                if me && pov {
                    from.z -= 6.0;
                    to.z -= 3.0;
                }
                g.line(from, to, lin3(0xffe08a));
            }
        }
        // detonations: smoke, fire, flashbang flash, HE explosion
        for b in &d.nades {
            let (bt, be) = (b.t as f64, b.e as f64);
            if t < bt || t > be {
                continue;
            }
            let (age, left) = (t - bt, be - t);
            let at = Vec3::new(b.x as f32, b.y as f32, b.z as f32);
            match b.k.as_str() {
                "smoke" => {
                    let grow = (0.25 + 0.75 * smooth(age / 64.0)) * (0.3 + 0.7 * smooth(left / 128.0));
                    let mut r = Rng((b.x * 7.0 + b.y * 13.0).round() as i64 as u32 | 1);
                    for _ in 0..18 {
                        let (a, dd, hh) = (r.next() * std::f32::consts::TAU, r.next().sqrt() * 95.0, r.next() * 90.0);
                        let s = 55.0 + r.next() * 35.0;
                        let c = at + Vec3::new(a.cos() * dd, a.sin() * dd, 30.0 + hh) * grow as f32;
                        g.ellipsoid(c, Vec3::new(s, s, s * 0.85) * grow as f32, lin3(0xc4c9cf), 0.12, 12);
                    }
                }
                "fire" => {
                    let grow = (0.3 + 0.7 * smooth(age / 48.0)) * smooth(left / 48.0).max(0.05);
                    g.disc(at + Vec3::Z * 2.0, 115.0 * grow as f32, lin3(0xff5a10), 1.0);
                    let mut r = Rng((b.x * 11.0 + b.y * 3.0).round() as i64 as u32 | 1);
                    for _ in 0..10 {
                        let (a, dd, ph) = (r.next() * std::f32::consts::TAU, r.next().sqrt() * 100.0, r.next() * 10.0);
                        let w = ((t * 0.45 + ph as f64).sin() * 0.5 + 0.5) as f32;
                        let sz = (12.0 + 12.0 * w) * grow as f32;
                        g.ellipsoid(at + Vec3::new(a.cos() * dd, a.sin() * dd, 8.0 + sz) * Vec3::new(grow as f32, grow as f32, 1.0), Vec3::new(sz * 0.6, sz * 0.6, sz), lin3(0xffa040), 1.0, 8);
                    }
                }
                k => {
                    let p = (age / (be - bt).max(1.0)).sqrt();
                    let sz = if k == "flash" { 65.0 } else { 55.0 } * (0.4 + 0.6 * p) as f32;
                    g.ellipsoid(at + Vec3::Z * 20.0, Vec3::splat(sz), lin3(if k == "flash" { 0xffffff } else { 0xff9a50 }), 1.0, 12);
                }
            }
        }
        // grenade flight: the trail is visible for the whole flight plus a second and a half after landing
        for f in self.flights.iter() {
            let (Some(first), Some(last)) = (f.p.first(), f.p.last()) else { continue };
            if t < first.0 as f64 || t > last.0 as f64 + 96.0 {
                continue;
            }
            let c = lin3(match f.k.as_str() {
                "smoke" => 0xd8dde3,
                "fire" => 0xff8a2a,
                "flash" => 0xfff6c8,
                "he" => 0xff4a3a,
                _ => 0x9aa3ad,
            });
            let mut pts: Vec<Vec3> = f.p.iter().take_while(|q| q.0 as f64 <= t).map(|q| Vec3::new(q.1 as f32, q.2 as f32, q.3 as f32)).collect();
            if let Some(p) = flight_at(f, t) {
                pts.push(p);
            }
            g.strip(&pts, c);
            // a ball until the grenade model has loaded
            let has_model = scene3d::grenade_name(&f.k).is_some_and(|n| self.models.contains_key(n));
            if let Some(p) = flight_at(f, t).filter(|_| !has_model) {
                g.ellipsoid(p, Vec3::splat(3.0), c, 1.0, 8);
            }
        }
        g
    }
}

impl App {
    pub(crate) fn s3d_open(&self) -> bool {
        self.s3d.is_some()
    }

    /// Frames are needed while playing or loading (the caption animates)
    pub(crate) fn s3d_busy(&self) -> bool {
        self.s3d.as_ref().is_some_and(|s| s.playing || (s.map.is_none() && s.error.is_none()))
    }

    /// New frame: demo time moves forward (looping)
    pub(crate) fn s3d_frame(&mut self, now: Instant) -> Task<Msg> {
        let Some(s) = self.s3d.as_mut() else { return Task::none() };
        let dt = s.last.map_or(0.0, |l| now.duration_since(l).as_secs_f64().min(0.1));
        s.last = Some(now);
        s.fps.0 += 1;
        s.fps.1 += dt as f32;
        if s.fps.1 >= 0.5 {
            s.fps.2 = (s.fps.0 as f32 / s.fps.1).round() as u32;
            s.fps = (0, 0.0, s.fps.2);
        }
        let prev = s.tick;
        if s.playing && s.data.is_some() {
            s.tick += dt * TICKRATE * SPEEDS[s.speed];
            if s.tick >= s.t.end as f64 {
                // whole match: move on to the next round, a single segment loops
                if s.t.full {
                    s.tick = s.t.end as f64;
                    if s.ri + 1 < s.info.as_ref().map_or(0, |i| i.rounds.len()) {
                        let next = s.ri + 1;
                        return self.s3d_update(S3Msg::Round(next));
                    }
                    s.playing = false;
                } else {
                    s.tick = s.t.start as f64;
                }
            }
        }
        if s.t.full {
            s.follow_alive();
        }
        s.sfx_update(prev);
        s.voice_sync();
        Task::none()
    }

    /// "3D" button on a moment card
    pub(crate) fn s3d_btn<'a>(&self, id: H, t: Target) -> Element<'a, Msg> {
        let h = self.hv(id);
        let b = container(text("3D").font(MONO_B).size(11).color(mix(col(DIM), col(ACC), h))).padding([3, 8]).style(move |_| container::Style {
            background: Some(Background::Color(mix(white(0.03), ca(ACC, 0.12), h))),
            border: Border { color: mix(col(LINE_HI), ca(ACC, 0.7), h), width: 1.0, radius: 7.0.into() },
            ..Default::default()
        });
        mouse_area(b)
            .on_press(Msg::S3d(S3Msg::Open(Box::new(t))))
            .on_enter(Msg::Hover(id, true))
            .on_exit(Msg::Hover(id, false))
            .interaction(mouse::Interaction::Pointer)
            .into()
    }

    pub(crate) fn s3d_update(&mut self, m: S3Msg) -> Task<Msg> {
        self.now = Instant::now();
        match m {
            S3Msg::Open(t) => {
                let t = *t;
                VOICE_MODE.store(2, Ordering::Relaxed);
                let tick = t.start as f64;
                let job = t.clone();
                let full = t.full;
                self.s3d = Some(S3d {
                    t,
                    stage: t!("Preparing the map...").into(),
                    error: None,
                    map: None,
                    data: None,
                    flights: Arc::new(vec![]),
                    models: HashMap::new(),
                    voice: None,
                    icons: None,
                    tick,
                    playing: false,
                    speed: 2,
                    free: None,
                    last: None,
                    fps: (0, 0.0, 0),
                    info: None,
                    ri: 0,
                    avatars: HashMap::new(),
                    tab: false,
                    job: None,
                    sfx: None,
                    sounds: Arc::new(HashMap::new()),
                    steps: HashMap::new(),
                    rng: Rng(7),
                });
                if full {
                    let demo = job.demo.clone();
                    if let Some(s) = self.s3d.as_mut() {
                        s.stage = t!("Reading the match rounds...").into();
                    }
                    return Task::perform(crate::blocking(move || scene3d::match_info(&demo).map(Arc::new)), |r| Msg::S3d(S3Msg::Info(r)));
                }
                let (task, h) = Task::run(load(job), Msg::S3d).abortable();
                if let Some(s) = self.s3d.as_mut() {
                    s.job = Some(h);
                }
                return task;
            }
            S3Msg::Info(r) => return self.full_info(r),
            S3Msg::Round(i) => return self.full_round(i),
            S3Msg::Spec(id) => {
                if let Some(s) = self.s3d.as_mut() {
                    s.t.steamid = id;
                    s.free = None;
                }
            }
            S3Msg::Avatar(id, h) => {
                if let Some(s) = self.s3d.as_mut() {
                    s.avatars.insert(id, h);
                }
            }
            S3Msg::Sounds(map) => {
                if let Some(s) = self.s3d.as_mut() {
                    s.sounds = Arc::new(map);
                    s.sfx = Some(Sfx::new());
                }
            }
            S3Msg::Tab(on) => {
                if let Some(s) = self.s3d.as_mut() {
                    s.tab = on;
                }
            }
            S3Msg::Stage(st) => {
                if let Some(s) = self.s3d.as_mut() {
                    s.stage = st;
                }
            }
            S3Msg::Loaded(r) => {
                let Some(s) = self.s3d.as_mut() else { return Task::none() };
                match r {
                    Ok(b) => {
                        let (map, data) = *b;
                        if let Some(m) = map {
                            s.map = Some(m);
                        }
                        // whole match: the round's kill marks on the bar; who to follow if the previous player is gone
                        if s.t.full {
                            s.t.kills = data.kills.iter().map(|k| k.tick).collect();
                            if !data.players.iter().any(|p| p.id == s.t.steamid) {
                                if let Some(p) = data.players.first() {
                                    s.t.steamid = p.id.clone();
                                }
                            }
                        }
                        s.data = Some(data);
                        s.playing = true;
                        // CLIPFORGE_3D_NEXT=1: whole match, jump to the next round right away (tests the round switch)
                        if s.t.full && !s.t.reload && std::env::var("CLIPFORGE_3D_NEXT").is_ok() {
                            let next = s.ri + 1;
                            return self.s3d_update(S3Msg::Round(next));
                        }
                        // CLIPFORGE_3D_TAB=1: start with the scoreboard (for testing)
                        if std::env::var("CLIPFORGE_3D_TAB").is_ok() {
                            s.tab = true;
                        }
                        s.last = None;
                        // CLIPFORGE_3D_KILL=1: stop right after the first kill (for testing)
                        if let Ok(v) = std::env::var("CLIPFORGE_3D_KILL") {
                            if let Some(k) = s.t.kills.first() {
                                s.tick = *k as f64 + v.parse::<f64>().unwrap_or(20.0);
                                s.playing = false;
                            }
                        }
                        let mut tasks = vec![];
                        // free camera was picked while loading: place it now that we know where the player is
                        if s.free.is_some() {
                            s.free = None;
                            tasks.push(self.s3d_update(S3Msg::Mode(1)));
                        }
                        // CLIPFORGE_SHOT=<png>: window screenshot 6 s after loading (for testing)
                        if let Ok(out) = std::env::var("CLIPFORGE_SHOT") {
                            tasks.push(
                                Task::perform(crate::blocking(|| std::thread::sleep(std::time::Duration::from_secs(std::env::var("CLIPFORGE_SHOT_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(6)))), |_| ())
                                    .then(|_| iced::window::latest())
                                    .then(|id| id.map_or(Task::none(), iced::window::screenshot))
                                    .map(move |shot| {
                                        if let Some(img) = image::RgbaImage::from_raw(shot.size.width, shot.size.height, shot.rgba.to_vec()) {
                                            let _ = img.save(&out);
                                        }
                                        Msg::Nop
                                    }),
                            );
                        }
                        return Task::batch(tasks);
                    }
                    Err(e) => s.error = Some(e),
                }
            }
            S3Msg::Flights(f) => {
                if let Some(s) = self.s3d.as_mut() {
                    // CLIPFORGE_3D_NADE=1: stop in the middle of the first throw (for testing)
                    if std::env::var("CLIPFORGE_3D_NADE").is_ok() {
                        if let Some(x) = f.iter().find(|x| x.p.len() > 4 && x.p[0].0 >= s.t.start) {
                            s.tick = x.p[x.p.len() / 3].0 as f64;
                            s.playing = false;
                        }
                    }
                    s.flights = Arc::new(f);
                }
            }
            S3Msg::Voice(lines) => {
                if let Some(s) = self.s3d.as_mut() {
                    let player = (!lines.is_empty()).then(|| Voice::new(lines.clone()));
                    s.voice = Some((lines, player));
                }
            }
            S3Msg::Icons(p) => {
                if let Some(s) = self.s3d.as_mut() {
                    s.icons = Some(p);
                }
            }
            S3Msg::VoiceMode(m) => VOICE_MODE.store(m.min(3), Ordering::Relaxed),
            S3Msg::Model(name, m) => {
                if let Some(s) = self.s3d.as_mut() {
                    s.models.insert(name, m);
                }
            }
            S3Msg::Close => {
                if let Some(h) = self.s3d.as_ref().and_then(|s| s.job.as_ref()) {
                    h.abort();
                }
                self.s3d = None;
            }
            S3Msg::Play => {
                if let Some(s) = self.s3d.as_mut().filter(|s| s.data.is_some()) {
                    s.playing = !s.playing;
                    s.last = None;
                }
            }
            S3Msg::Seek(t) => {
                if let Some(s) = self.s3d.as_mut() {
                    s.tick = t;
                }
            }
            S3Msg::Speed(i) => {
                if let Some(s) = self.s3d.as_mut() {
                    s.speed = i.min(SPEEDS.len() - 1);
                }
            }
            S3Msg::Mode(m) => {
                let Some(s) = self.s3d.as_mut() else { return Task::none() };
                if m == 0 {
                    s.free = None;
                } else if s.free.is_none() {
                    // the free camera starts behind and above the player, above the roofs: lower it's easy to end up inside a building
                    let st = s.data.as_ref().and_then(|d| state_at(d, s.me().or(d.players.first())?, s.tick));
                    let (target, yaw) = st.map_or((Vec3::ZERO, 0.0), |st| (st.p + Vec3::Z * 40.0, st.yaw));
                    let back = dir(0.0, yaw) * -480.0;
                    let eye = target - Vec3::Z * 40.0 + Vec3::new(back.x, back.y, 720.0);
                    let d = target - eye;
                    let dist = d.length();
                    let dn = d / dist.max(1.0);
                    s.free = Some(Free { target, yaw: dn.y.atan2(dn.x).to_degrees(), pitch: (-dn.z).asin().to_degrees(), dist });
                    // CLIPFORGE_3D_LOOK=<name>: camera right next to the player, front-side (for testing)
                    if let Ok(q) = std::env::var("CLIPFORGE_3D_LOOK") {
                        let st = s.data.as_ref().and_then(|d| d.players.iter().find(|p| p.name.contains(&q)).and_then(|p| state_at(d, p, s.tick)));
                        if let Some(st) = st {
                            s.free = Some(Free { target: st.p + Vec3::Z * 40.0, yaw: st.yaw + 150.0, pitch: 8.0, dist: 130.0 });
                        }
                    }
                }
            }
            S3Msg::Drag(pan, dx, dy) => {
                let Some(f) = self.s3d.as_mut().and_then(|s| s.free.as_mut()) else { return Task::none() };
                if pan {
                    // pan in the screen plane, proportional to the distance
                    let d = dir(f.pitch, f.yaw);
                    let right = d.cross(Vec3::Z).try_normalize().unwrap_or(Vec3::X);
                    let up = right.cross(d);
                    let k = f.dist * 0.0016;
                    f.target += (-right * dx + up * dy) * k;
                } else {
                    f.yaw -= dx * 0.3;
                    f.pitch = (f.pitch + dy * 0.3).clamp(-89.0, 89.0);
                }
            }
            S3Msg::Zoom(y) => {
                if let Some(f) = self.s3d.as_mut().and_then(|s| s.free.as_mut()) {
                    f.dist = (f.dist * 0.9_f32.powf(y)).clamp(40.0, 20000.0);
                }
            }
        }
        if let Some(s) = self.s3d.as_ref() {
            s.voice_sync();
        }
        Task::none()
    }

    // ---------- view ----------

    pub(crate) fn s3d_modal(&self) -> Option<Element<'_, Msg>> {
        let s = self.s3d.as_ref()?;
        let ready = s.data.is_some() && s.map.is_some();
        let mut modes = row![].spacing(6);
        for (i, label) in [t!("Player POV"), t!("Free camera")].into_iter().enumerate() {
            let on = (i == 1) == s.free.is_some();
            modes = modes.push(self.pill(H::S3(HV_MODE + i as u32), label, on, Msg::S3d(S3Msg::Mode(i as u8))));
        }
        let close = {
            let id = H::S3(HV_CLOSE);
            let h = self.hv(id);
            let b = container(text("✕").size(14).color(mix(col(DIM), col(RED), h))).center_x(34).center_y(34).style(move |_| container::Style {
                background: Some(Background::Color(mix(white(0.03), ca(RED, 0.08), h))),
                border: Border { color: mix(col(LINE_HI), ca(RED, 0.5), h), width: 1.0, radius: 9.0.into() },
                ..Default::default()
            });
            mouse_area(b).on_press(Msg::S3d(S3Msg::Close)).on_enter(Msg::Hover(id, true)).on_exit(Msg::Hover(id, false)).interaction(mouse::Interaction::Pointer)
        };
        let who = if s.t.full { s.me().map_or(String::new(), |p| t!("following: {name}", name = p.name)) } else { s.t.name.clone() };
        let head = row![
            text(if s.t.full { t!("Whole match in 3D") } else { t!("3D preview") }).font(UI_M).size(17).color(Color::WHITE),
            text(format!("R{:02} · {who}", s.t.round)).font(MONO).size(12).color(col(DIM)),
            space::horizontal(),
            modes,
            close,
        ]
        .spacing(14)
        .align_y(iced::Alignment::Center);

        let fog = Color::from_rgb8(FOG[0], FOG[1], FOG[2]);
        let view: Element<Msg> = if ready {
            let cam = s.cam().unwrap_or(Cam { eye: Vec3::new(0.0, 0.0, 2000.0), dir: -Vec3::Z + Vec3::X * 0.01, vfov: vfov(90.0) });
            let key = format!("{}|{}", s.t.map, Arc::as_ptr(s.map.as_ref().expect("ready")) as usize);
            let frame = Frame { map: s.map.clone().map(|m| (key, m)), dyns: Arc::new(s.dyns()), cam, models: s.draws() };
            let sh = shader(Prog { frame, free: s.free.is_some() }).width(Length::Fill).height(Length::Fill);
            let over = canvas_w(Overlay { s, cam }).width(Length::Fill).height(Length::Fill);
            let mut st = stack![sh, over];
            st = st.push(container(self.s3d_info(s)).padding(12));
            st = st.push(container(self.s3d_feed(s)).width(Length::Fill).align_x(iced::Alignment::End).padding(Padding { top: if s.t.full { 78.0 } else { 12.0 }, right: 12.0, bottom: 12.0, left: 12.0 }));
            if s.t.full {
                st = st.push(self.full_top(s));
                st = st.push(self.full_hud(s));
                if s.tab {
                    st = st.push(self.full_board(s));
                }
            }
            let talking = s.talking();
            if !talking.is_empty() {
                let mut c = column![].spacing(4);
                for id in talking {
                    let name = s.data.as_ref().and_then(|d| d.players.iter().find(|p| p.id == id)).map_or(id.clone(), |p| p.name.clone());
                    let tc = match s.team_of(&id) {
                        Some(2) => col(T_COLOR),
                        Some(3) => col(CT_COLOR),
                        _ => col(TEXT),
                    };
                    c = c.push(container(row![text("🎙").size(12), text(name).font(UI_M).size(12.5).color(tc)].spacing(6).align_y(iced::Alignment::Center)).padding([4, 9]).style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba8(7, 9, 13, 0.72))),
                        border: Border { radius: 6.0.into(), ..Default::default() },
                        ..Default::default()
                    }));
                }
                st = st.push(container(c).width(Length::Fill).height(Length::Fill).align_y(iced::Alignment::End).padding(12));
            }
            if s.free.is_some() {
                st = st.push(
                    container(text(t!("mouse to rotate, wheel to zoom, right button to pan")).font(MONO).size(11).color(col(0x1b2430)))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_y(iced::Alignment::End)
                        .center_x(Length::Fill)
                        .padding(10),
                );
            }
            st.into()
        } else {
            let msg: Element<Msg> = match &s.error {
                Some(e) => text(e.clone()).font(MONO).size(13).color(col(RED)).into(),
                None => text(s.stage.clone()).font(MONO).size(13).color(col(0x1b2430)).into(),
            };
            container(msg).center_x(Length::Fill).center_y(Length::Fill).padding(20).into()
        };
        let view = container(view).width(Length::Fill).height(Length::Fill).clip(true).style(move |_| container::Style {
            background: Some(Background::Color(fog)),
            border: Border { color: col(LINE_HI), width: 1.0, radius: 10.0.into() },
            ..Default::default()
        });

        let len = (s.t.end - s.t.start).max(1) as f64;
        let play = {
            let id = H::S3(HV_PLAY);
            let h = self.hv(id);
            let b = container(text(if s.playing { "❚❚" } else { "▶" }).size(14).color(if ready { Color::WHITE } else { col(DIM) })).center_x(38).center_y(34).style(move |_| container::Style {
                background: Some(Background::Color(mix(white(0.04), ca(ACC, 0.2), h))),
                border: Border { color: mix(col(LINE_HI), ca(ACC, 0.7), h), width: 1.0, radius: 9.0.into() },
                ..Default::default()
            });
            mouse_area(b).on_press(Msg::S3d(S3Msg::Play)).on_enter(Msg::Hover(id, true)).on_exit(Msg::Hover(id, false)).interaction(mouse::Interaction::Pointer)
        };
        let sl = slider(s.t.start as f64..=s.t.end as f64, s.tick.clamp(s.t.start as f64, s.t.end as f64), |v| Msg::S3d(S3Msg::Seek(v))).step(1.0).height(20).style(crate::studio::slider_style);
        let marks = canvas_w(Marks { kills: s.t.kills.iter().map(|k| ((*k - s.t.start) as f64 / len) as f32).collect() }).width(Length::Fill).height(6);
        let track = column![sl, marks].spacing(2).width(Length::Fill);
        let time = text(t!("{a} / {b} s", a = format!("{:.1}", (s.tick - s.t.start as f64) / TICKRATE), b = format!("{:.1}", len / TICKRATE))).font(MONO).size(12).color(col(DIM));
        let mut speeds = row![].spacing(6);
        for (i, sp) in SPEEDS.iter().enumerate() {
            speeds = speeds.push(self.pill(H::S3(HV_SPEED + i as u32), crate::studio::leak(format!("{sp}×")), s.speed == i, Msg::S3d(S3Msg::Speed(i))));
        }
        let mut bar = row![play, track, time, speeds].spacing(14).align_y(iced::Alignment::Center);
        match &s.voice {
            Some((lines, _)) if !lines.is_empty() => {
                let mode = VOICE_MODE.load(Ordering::Relaxed);
                let mut v = row![text(t!("voice")).font(MONO).size(11).color(col(DIM))].spacing(6).align_y(iced::Alignment::Center);
                for (m, l) in [(2u8, t!("all")), (0, t!("teammates")), (1, t!("enemies")), (3, t!("off"))] {
                    v = v.push(self.pill(H::S3(HV_VOICE + m as u32), l, mode == m, Msg::S3d(S3Msg::VoiceMode(m))));
                }
                bar = bar.push(v);
            }
            Some(_) => bar = bar.push(text(t!("no voice")).font(MONO).size(11).color(col(DIM))),
            None if ready => bar = bar.push(text(t!("voice...")).font(MONO).size(11).color(col(DIM))),
            None => {}
        }
        let note = text(if s.t.full {
            t!("Tab shows the scoreboard · switch player: Tab + click a name, or click an avatar on top · rounds switch at the bottom. Doesn't affect the recording.")
        } else {
            t!("A simplified map and player models, to see in advance where the camera looks. Doesn't affect the recording.")
        })
        .size(12)
        .color(col(DIM));

        let mut body = column![head, view, bar].spacing(12);
        if s.t.full {
            body = body.push(self.full_rounds(s));
        }
        let boxed = container(body.push(note))
            .padding(Padding { top: 16.0, bottom: 14.0, left: 18.0, right: 18.0 })
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(col(0x111116))),
                border: Border { color: col(LINE_HI), width: 1.0, radius: 14.0.into() },
                ..Default::default()
            });
        let mp = self.modal_p(4);
        let shade = mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_| crate::bg(Color::from_rgba(0.0, 0.0, 0.0, 0.7 * mp)))).on_press(Msg::S3d(S3Msg::Close));
        Some(stack![shade, container(self.pop(4, opaque(boxed), iced::Vector::ZERO)).padding([36, 48]).width(Length::Fill).height(Length::Fill)].into())
    }

    /// Info panel: fps, round and tick, weapon, the player's HP and speed, alive per team
    fn s3d_info<'a>(&self, s: &'a S3d) -> Element<'a, Msg> {
        let mut c = column![].spacing(3);
        let fps_c = if s.fps.2 >= 60 { col(TEAL) } else if s.fps.2 >= 30 { col(0xffc857) } else { col(RED) };
        c = c.push(row![text(s.fps.2.to_string()).font(MONO_B).size(12).color(fps_c), text(" FPS").font(MONO).size(12).color(col(TEXT))]);
        c = c.push(text(t!("{map} · R{r} · tick {tick}", map = s.t.map, r = s.t.round, tick = s.tick.round())).font(MONO).size(12).color(col(TEXT)));
        if let (Some(d), Some(me)) = (s.data.as_ref(), s.me()) {
            // in the whole match, HP and the weapon sit at the bottom center
            if let Some(st) = state_at(d, me, s.tick).filter(|_| !s.t.full) {
                let b = state_at(d, me, s.tick - 8.0);
                let speed = b.map_or(0.0, |b| ((st.p.x - b.p.x).hypot(st.p.y - b.p.y)) * (TICKRATE as f32 / 8.0));
                let hp = if st.alive { st.hp.unwrap_or(0) } else { 0 };
                c = c.push(text(format!("{} · HP {hp} · {} u/s", s.held().unwrap_or_else(|| "-".into()), speed.round())).font(MONO).size(12).color(col(TEXT)));
            }
            let alive = |team: i64| d.players.iter().filter(|p| p.team == team && state_at(d, p, s.tick).is_some_and(|x| x.alive)).count();
            c = c.push(row![
                text(format!("T {}", alive(2))).font(MONO_B).size(12).color(col(T_COLOR)),
                text(" : ").font(MONO).size(12).color(col(TEXT)),
                text(format!("{} CT", alive(3))).font(MONO_B).size(12).color(col(CT_COLOR)),
            ]);
        }
        container(c).padding([8, 10]).style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba8(7, 9, 13, 0.72))),
            border: Border { radius: 8.0.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
    }

    /// Killfeed: the last 5 seconds, as in game
    fn s3d_feed<'a>(&self, s: &'a S3d) -> Element<'a, Msg> {
        let Some(d) = s.data.as_ref() else { return Space::new().into() };
        killfeed(&d.kills, s.tick, &s.t.steamid, |id| s.team_of(id), s.icons.as_deref())
    }
}

/// Game icon at height h (width from the SVG proportions); None without the file
fn icon<'a>(dir: Option<&std::path::Path>, rel: &str, h: f32, tint: Color) -> Option<Element<'a, Msg>> {
    use std::sync::{Mutex, OnceLock};
    static ASPECT: OnceLock<Mutex<HashMap<std::path::PathBuf, Option<f32>>>> = OnceLock::new();
    let path = dir?.join("panorama").join("images").join(format!("{rel}.svg"));
    let mut cache = ASPECT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    let aspect = *cache.entry(path.clone()).or_insert_with(|| {
        let t = std::fs::read_to_string(&path).ok()?;
        // viewBox="0 0 w h"
        let vb = t.split("viewBox=\"").nth(1)?.split('"').next()?;
        let n: Vec<f32> = vb.split([' ', ',']).filter_map(|x| x.parse().ok()).collect();
        (n.len() == 4 && n[3] > 0.0).then(|| n[2] / n[3])
    });
    let a = aspect?;
    Some(
        iced::widget::svg(iced::widget::svg::Handle::from_path(path))
            .width(h * a)
            .height(h)
            .style(move |_, _| iced::widget::svg::Style { color: Some(tint) })
            .into(),
    )
}

/// Killfeed as in CS2: top right, a line stays 5 s, your own kills get a red frame, icons from the game
pub(crate) fn killfeed<'a>(kills: &[scene3d::Kill], tick: f64, me: &str, team_of: impl Fn(&str) -> Option<i64>, icons: Option<&std::path::Path>) -> Element<'a, Msg> {
    let mut c = column![].spacing(4).align_x(iced::Alignment::End);
    let team_c = |t: Option<i64>| match t {
        Some(2) => col(0xeabf5a),
        Some(3) => col(0x8cb4ff),
        _ => col(TEXT),
    };
    let white = col(0xf2f4f7);
    let rows: Vec<&scene3d::Kill> = kills.iter().filter(|k| (k.tick as f64) <= tick && (k.tick as f64) > tick - 5.0 * TICKRATE).collect();
    for k in rows.iter().rev().take(5).rev() {
        let mine = k.a.as_deref() == Some(me);
        let dead = k.v == me;
        let mark = |name: &str| icon(icons, &format!("hud/deathnotice/{name}"), 15.0, white);
        let mut r = row![].spacing(5).align_y(iced::Alignment::Center);
        if k.blind {
            if let Some(e) = mark("blind_kill") {
                r = r.push(e);
            }
        }
        if let Some(a) = k.a.as_deref().filter(|a| *a != k.v) {
            r = r.push(text(k.an.clone()).font(UI_M).size(12.5).color(team_c(team_of(a).or(k.at))));
        }
        if let Some(asr) = k.assister.as_deref() {
            r = r.push(text("+").font(UI_M).size(12.5).color(white));
            if k.flash {
                if let Some(e) = icon(icons, "icons/equipment/flashbang_assist", 15.0, white) {
                r = r.push(e);
            }
            }
            r = r.push(text(k.asn.clone()).font(UI_M).size(12.5).color(team_c(team_of(asr))));
        }
        let w = k.w.trim_start_matches("weapon_").to_string();
        match icon(icons, &format!("icons/equipment/{w}"), 17.0, white) {
            Some(i) => r = r.push(i),
            None => r = r.push(text(w).font(MONO).size(11.5).color(white)),
        }
        for (on, name) in [(k.air, "inairkill"), (k.noscope, "noscope"), (k.smoke, "smoke_kill"), (k.wb, "penetrate"), (k.hs, "icon_headshot")] {
            if on {
                if let Some(e) = mark(name) {
                r = r.push(e);
            }
            }
        }
        r = r.push(text(k.vn.clone()).font(UI_M).size(12.5).color(team_c(team_of(&k.v).or(k.vt))));
        c = c.push(container(r).padding([4, 9]).style(move |_| container::Style {
            background: Some(Background::Color(if dead { Color::from_rgba8(120, 20, 24, 0.75) } else { Color::from_rgba8(7, 9, 13, 0.72) })),
            border: Border { color: if mine { col(0xe23b3b) } else { Color::TRANSPARENT }, width: if mine { 1.5 } else { 0.0 }, radius: 6.0.into() },
            ..Default::default()
        }));
    }
    c.into()
}

/// Background loading: map, players, then grenades; stage captions go to the window as it goes
fn load(t: Target) -> impl iced::futures::Stream<Item = S3Msg> {
    iced::stream::channel(16, async move |mut out: mpsc::Sender<S3Msg>| {
        let (tx, mut rx) = mpsc::unbounded::<S3Msg>();
        // voice runs separately and in parallel: a full demo parse plus ffmpeg per phrase
        {
            let (tx, t) = (tx.clone(), t.clone());
            std::thread::spawn(move || {
                let lines = voice_lines(&t).unwrap_or_else(|e| {
                    eprintln!("3D: voice: {e}");
                    vec![]
                });
                eprintln!("3D: voice: {} phrases", lines.len());
                let _ = tx.unbounded_send(S3Msg::Voice(lines));
            });
        }
        std::thread::spawn(move || {
            let tx2 = tx.clone();
            let res = (|| -> Result<Box<(Option<Arc<MapMesh>>, Arc<Data>)>, String> {
                if t.map.is_empty() {
                    return Err(t!("Could not tell which map the demo is on").into());
                }
                if t.reload {
                    let _ = tx.unbounded_send(S3Msg::Stage(t!("Round {r}...", r = t.round)));
                    let data = scene3d::players(&t.demo, t.start, t.end, &t.steamid)?;
                    let mut held: Vec<String> = vec![];
                    for (_, n) in data.players.iter().flat_map(|p| p.w.iter()) {
                        if !held.contains(n) && !t.have.contains(n) && scene3d::weapon_model(n).is_some() {
                            held.push(n.clone());
                        }
                    }
                    for n in &held {
                        load_model(&t.cs2, n, &tx);
                    }
                    return Ok(Box::new((None, Arc::new(data))));
                }
                let file = scene3d::map_file(&t.cs2, &t.map, &|st| {
                    let _ = tx2.unbounded_send(S3Msg::Stage(st.into()));
                })?;
                let _ = tx.unbounded_send(S3Msg::Stage(t!("Reading players from the demo...").into()));
                let data = scene3d::players(&t.demo, t.start, t.end, &t.steamid)?;
                let _ = tx.unbounded_send(S3Msg::Stage(t!("Loading geometry...").into()));
                let mesh = scene3d::load_map(&file)?;
                // held weapons load before showing so they're there from the first frame (extracted from the game once)
                let mut held: Vec<String> = vec![];
                for (_, n) in data.weapons.iter().chain(data.players.iter().flat_map(|p| p.w.iter())) {
                    if !held.contains(n) && scene3d::weapon_model(n).is_some() {
                        held.push(n.clone());
                    }
                }
                for (i, n) in held.iter().enumerate() {
                    let _ = tx.unbounded_send(S3Msg::Stage(t!("Weapon models {i}/{n}...", i = i + 1, n = held.len())));
                    load_model(&t.cs2, n, &tx);
                }
                // T and CT player models (extracted from the game once)
                let _ = tx.unbounded_send(S3Msg::Stage(t!("Player models...").into()));
                for team in [2, 3] {
                    match scene3d::agent_file(&t.cs2, team).and_then(|p| crate::s3d_model::load_agent(&p)) {
                        Ok(m) => {
                            let _ = tx.unbounded_send(S3Msg::Model(agent_key(team).to_string(), Arc::new(m)));
                        }
                        Err(e) => eprintln!("3D: player model: {e}"),
                    }
                }
                Ok(Box::new((Some(Arc::new(mesh)), Arc::new(data))))
            })();
            let ok = res.is_ok();
            let _ = tx.unbounded_send(S3Msg::Loaded(res));
            // grenade flights take the longest to read, they're drawn in when they arrive; grenade models after that
            if ok {
                // shot and footstep sounds load in parallel, once per window
                if !t.reload {
                    let (tx, t) = (tx.clone(), t.clone());
                    std::thread::spawn(move || {
                        let Some(ff) = clipforge_core::ffmpeg::find(&t.hlae) else { return };
                        match scene3d::sounds(&t.cs2) {
                            Ok(files) => {
                                let mut map = HashMap::new();
                                for chunk in files.chunks(6) {
                                    let hs: Vec<_> = chunk
                                        .iter()
                                        .cloned()
                                        .map(|(k, f)| {
                                            let ff = ff.clone();
                                            std::thread::spawn(move || clipforge_core::voice::decode_file(&ff, &f).ok().filter(|x| !x.is_empty()).map(|pcm| (k, Arc::new(pcm))))
                                        })
                                        .collect();
                                    map.extend(hs.into_iter().filter_map(|h| h.join().ok().flatten()));
                                }
                                eprintln!("3D: {} sounds", map.len());
                                let _ = tx.unbounded_send(S3Msg::Sounds(map));
                            }
                            Err(e) => eprintln!("3D: sounds: {e}"),
                        }
                    });
                }
                if t.reload {
                } else if let Ok(p) = scene3d::icons_dir(&t.cs2) {
                    let _ = tx.unbounded_send(S3Msg::Icons(p));
                }
                if let Ok(f) = scene3d::grenades(&t.demo, t.start, t.end) {
                    let mut kinds: Vec<&'static str> = f.iter().filter_map(|x| scene3d::grenade_name(&x.k)).collect();
                    kinds.sort();
                    kinds.dedup();
                    let _ = tx.unbounded_send(S3Msg::Flights(f));
                    for n in kinds.into_iter().filter(|n| !t.have.iter().any(|h| h == n)) {
                        load_model(&t.cs2, n, &tx);
                    }
                }
            }
        });
        while let Some(m) = rx.next().await {
            if out.send(m).await.is_err() {
                break;
            }
        }
    })
}

/// Segment voice: phrases from the demo, each through ffmpeg into audio (4 at a time)
fn voice_lines(t: &Target) -> Result<Vec<Line>, String> {
    let list = clipforge_core::voice::clip(&t.demo, t.start as f64, t.end as f64)?;
    if list.is_empty() {
        return Ok(vec![]);
    }
    let ff = clipforge_core::ffmpeg::find(&t.hlae).ok_or(t!("no ffmpeg"))?;
    let mut out = vec![];
    for chunk in list.chunks(4) {
        let hs: Vec<_> = chunk
            .iter()
            .cloned()
            .map(|p| {
                let ff = ff.clone();
                std::thread::spawn(move || clipforge_core::voice::decode(&ff, &p.ogg).ok().map(|pcm| Line { id: p.id, tick: p.tick, dur: p.dur, pcm: Arc::new(pcm) }))
            })
            .collect();
        out.extend(hs.into_iter().filter_map(|h| h.join().ok().flatten()));
    }
    Ok(out)
}

/// A model from the game: extract (once) and read it; if that fails, go without it
fn load_model(cs2: &str, name: &str, tx: &mpsc::UnboundedSender<S3Msg>) {
    match scene3d::weapon_file(cs2, name).and_then(|p| crate::s3d_model::load(&p)) {
        Ok(m) => {
            let _ = tx.unbounded_send(S3Msg::Model(name.to_string(), Arc::new(m)));
        }
        Err(e) => eprintln!("3D: model {name}: {e}"),
    }
}

/// The scene on the GPU; in free mode the mouse orbits the camera
struct Prog {
    frame: Frame,
    free: bool,
}

#[derive(Default)]
struct Drag {
    btn: Option<(bool, Point)>,
}

impl shader::Program<Msg> for Prog {
    type State = Drag;
    type Primitive = Frame;

    fn update(&self, st: &mut Drag, event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<shader::Action<Msg>> {
        if !self.free {
            st.btn = None;
            return None;
        }
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(b @ (mouse::Button::Left | mouse::Button::Right))) => {
                let p = cursor.position_in(bounds)?;
                st.btn = Some((*b == mouse::Button::Right, p));
                Some(shader::Action::capture())
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(_)) => {
                st.btn = None;
                None
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let (pan, last) = st.btn?;
                let now = Point::new(position.x - bounds.x, position.y - bounds.y);
                st.btn = Some((pan, now));
                Some(shader::Action::publish(Msg::S3d(S3Msg::Drag(pan, now.x - last.x, now.y - last.y))).and_capture())
            }
            iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                cursor.position_in(bounds)?;
                let y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                };
                Some(shader::Action::publish(Msg::S3d(S3Msg::Zoom(y))).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, _st: &Drag, _cursor: mouse::Cursor, _bounds: Rectangle) -> Frame {
        self.frame.clone()
    }

    fn mouse_interaction(&self, st: &Drag, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if !self.free {
            return mouse::Interaction::default();
        }
        if st.btn.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }
}


/// Over the scene: names above players, the crosshair, the sniper scope
struct Overlay<'a> {
    s: &'a S3d,
    cam: Cam,
}

impl canvas::Program<Msg> for Overlay<'_> {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(renderer, b.size());
        let s = self.s;
        let (w, h) = (b.width, b.height);
        let vp = self.cam.view_proj(w / h.max(1.0));
        let project = |p: Vec3| -> Option<Point> {
            let c = vp * p.extend(1.0);
            (c.w > 1.0).then(|| Point::new((c.x / c.w * 0.5 + 0.5) * w, (1.0 - (c.y / c.w * 0.5 + 0.5)) * h))
        };
        let pov = s.free.is_none();
        if let Some(d) = s.data.as_ref() {
            for p in &d.players {
                let me = p.id == s.t.steamid;
                // your own name only in the free camera
                if me && pov {
                    continue;
                }
                let Some(st) = state_at(d, p, s.tick).filter(|x| x.alive) else { continue };
                let Some(at) = project(st.p + Vec3::Z * (92.0 - st.duck * 18.0)) else { continue };
                let c = if me { col(ME_COLOR) } else if p.team == 2 { col(0xf0b860) } else { col(0x8cbcff) };
                let tw = p.name.chars().count() as f32 * 7.0 + 14.0;
                f.fill_rectangle(Point::new(at.x - tw / 2.0, at.y - 10.0), Size::new(tw, 19.0), Color::from_rgba8(7, 9, 13, 0.7));
                f.fill_text(canvas::Text {
                    content: p.name.clone(),
                    position: at,
                    color: c,
                    size: 12.5.into(),
                    font: UI_M,
                    align_x: iced::widget::text::Alignment::Center,
                    align_y: iced::alignment::Vertical::Center,
                    ..Default::default()
                });
            }
        }
        let (cx, cy) = (w / 2.0, h / 2.0);
        if pov && s.scoped() {
            // scope: a black mask with a round window and a thin crosshair
            let r = h * 0.46;
            let mut mask = canvas::path::Builder::new();
            mask.rectangle(Point::ORIGIN, Size::new(w, h));
            mask.circle(Point::new(cx, cy), r);
            f.fill(&mask.build(), canvas::Fill { style: canvas::Style::Solid(Color::BLACK), rule: canvas::fill::Rule::EvenOdd });
            let thin = Stroke::default().with_color(Color::BLACK).with_width(1.0);
            f.stroke(&Path::line(Point::new(0.0, cy), Point::new(w, cy)), thin);
            f.stroke(&Path::line(Point::new(cx, 0.0), Point::new(cx, h)), thin);
        } else if pov {
            // crosshair as in game: green ticks with a dark outline
            let arms = [((0.0, -1.0)), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)];
            for (dx, dy) in arms {
                let a = Point::new(cx + dx * 4.0, cy + dy * 4.0);
                let b2 = Point::new(cx + dx * 11.0, cy + dy * 11.0);
                f.stroke(&Path::line(a, b2), Stroke::default().with_color(Color::from_rgba(0.0, 0.0, 0.0, 0.8)).with_width(4.0));
                f.stroke(&Path::line(a, b2), Stroke::default().with_color(col(0x4cff4c)).with_width(2.0));
            }
        }
        vec![f.into_geometry()]
    }
}

/// Kill marks under the slider
struct Marks {
    kills: Vec<f32>,
}

impl canvas::Program<Msg> for Marks {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, b: Rectangle, _: mouse::Cursor) -> Vec<canvas::Geometry> {
        let mut f = canvas::Frame::new(renderer, b.size());
        for k in &self.kills {
            let x = (k.clamp(0.0, 1.0)) * (b.width - 16.0) + 8.0;
            f.fill_rectangle(Point::new(x - 1.5, 0.0), Size::new(3.0, b.height), fade(col(0xff5f6d), 0.9));
        }
        vec![f.into_geometry()]
    }
}
