// Demo voice chat in the 3D preview: phrases (core voice.rs) play while their span is under the demo time.
// Audio runs on its own cpal stream: every frame the window reports tick, speed and pause, and the stream
// keeps its own position, resyncing if it drifts from the window (seek, loop). Speed changes the voice
// pitch too, which is fine for a preview.
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

const TICKRATE: f64 = 64.0;
const RATE: f64 = 48000.0;

#[derive(Clone)]
pub struct Line {
    pub id: String,
    pub tick: f64,
    pub dur: f64,
    pub pcm: Arc<Vec<f32>>,
}

impl std::fmt::Debug for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Line({} @{} {:.1}s)", self.id, self.tick, self.dur)
    }
}

#[derive(Default)]
struct Mix {
    lines: Vec<Line>,
    allow: HashSet<String>,
    /// tick according to the window, and the tick the audio stream is at
    ui: f64,
    pos: f64,
    playing: bool,
    speed: f64,
}

pub struct Voice {
    mix: Arc<Mutex<Mix>>,
    _stream: Option<cpal::Stream>,
}

impl Voice {
    pub fn new(lines: Vec<Line>) -> Self {
        let mix = Arc::new(Mutex::new(Mix { lines, speed: 1.0, ..Default::default() }));
        let stream = open(mix.clone());
        Voice { mix, _stream: stream }
    }

    /// Every frame: where the demo is, whether it's playing and how fast; who's audible
    pub fn sync(&self, tick: f64, playing: bool, speed: f64, allow: impl Fn(&str) -> bool) {
        let mut m = self.mix.lock().unwrap_or_else(|e| e.into_inner());
        m.ui = tick;
        m.playing = playing;
        m.speed = speed;
        let ids: HashSet<String> = m.lines.iter().map(|l| l.id.clone()).filter(|id| allow(id)).collect();
        m.allow = ids;
    }
}

fn open(mix: Arc<Mutex<Mix>>) -> Option<cpal::Stream> {
    let dev = cpal::default_host().default_output_device()?;
    let sup = dev.default_output_config().ok()?;
    let fmt = sup.sample_format();
    let cfg: cpal::StreamConfig = sup.into();
    let ch = cfg.channels as usize;
    let out_rate = cfg.sample_rate.0 as f64;
        // how many audio frames per output sample: demo ticks and phrase samples
    let fill = move |buf: &mut dyn FnMut(usize, f32), frames: usize| {
        let mut m = mix.lock().unwrap_or_else(|e| e.into_inner());
        if !m.playing {
            m.pos = m.ui;
            for i in 0..frames {
                buf(i, 0.0);
            }
            return;
        }
            // more than 0.15 s apart means a seek or a new loop
        if (m.pos - m.ui).abs() > 0.15 * TICKRATE {
            m.pos = m.ui;
        }
        let step = TICKRATE / out_rate * m.speed;
        let mut pos = m.pos;
        for i in 0..frames {
            let mut s = 0.0f32;
            for l in &m.lines {
                if !m.allow.contains(&l.id) {
                    continue;
                }
                let at = (pos - l.tick) / TICKRATE;
                if at < 0.0 || at >= l.dur {
                    continue;
                }
                let idx = (at * RATE) as usize;
                if let Some(v) = l.pcm.get(idx) {
                    s += *v;
                }
            }
            buf(i, s.clamp(-1.0, 1.0));
            pos += step;
        }
        m.pos = pos;
    };
    let err = |e| eprintln!("3D: audio: {e}");
    let stream = match fmt {
        cpal::SampleFormat::F32 => dev
            .build_output_stream(
                &cfg,
                move |data: &mut [f32], _| {
                    let frames = data.len() / ch;
                    fill(&mut |i, v| data[i * ch..(i + 1) * ch].fill(v), frames);
                },
                err,
                None,
            )
            .ok()?,
        cpal::SampleFormat::I16 => dev
            .build_output_stream(
                &cfg,
                move |data: &mut [i16], _| {
                    let frames = data.len() / ch;
                    fill(&mut |i, v| data[i * ch..(i + 1) * ch].fill((v * i16::MAX as f32) as i16), frames);
                },
                err,
                None,
            )
            .ok()?,
        _ => return None,
    };
    stream.play().ok()?;
    Some(stream)
}

/// Short scene sounds (shots, footsteps): play right away with volume and panning, on their own stream
#[derive(Default)]
struct Shots {
    /// sound, position in 48 kHz samples, left and right volume
    live: Vec<(Arc<Vec<f32>>, f64, f32, f32)>,
}

pub struct Sfx {
    mix: Arc<Mutex<Shots>>,
    _stream: Option<cpal::Stream>,
}

impl Sfx {
    pub fn new() -> Self {
        let mix = Arc::new(Mutex::new(Shots::default()));
        let stream = open_sfx(mix.clone());
        Sfx { mix, _stream: stream }
    }

    /// pan: -1 left, 1 right
    pub fn play(&self, pcm: Arc<Vec<f32>>, gain: f32, pan: f32) {
        let pan = pan.clamp(-1.0, 1.0);
        let (l, r) = (gain * (1.0 - pan.max(0.0) * 0.7), gain * (1.0 + pan.min(0.0) * 0.7));
        let mut m = self.mix.lock().unwrap_or_else(|e| e.into_inner());
        // at most 24 sounds at once (ten people spraying)
        if m.live.len() >= 24 {
            m.live.remove(0);
        }
        m.live.push((pcm, 0.0, l, r));
    }

    pub fn stop(&self) {
        self.mix.lock().unwrap_or_else(|e| e.into_inner()).live.clear();
    }
}

fn open_sfx(mix: Arc<Mutex<Shots>>) -> Option<cpal::Stream> {
    let dev = cpal::default_host().default_output_device()?;
    let sup = dev.default_output_config().ok()?;
    let fmt = sup.sample_format();
    let cfg: cpal::StreamConfig = sup.into();
    let ch = cfg.channels as usize;
    let step = RATE / cfg.sample_rate.0 as f64;
    let fill = move |buf: &mut dyn FnMut(usize, f32, f32), frames: usize| {
        let mut m = mix.lock().unwrap_or_else(|e| e.into_inner());
        for i in 0..frames {
            let (mut l, mut r) = (0.0f32, 0.0f32);
            for (pcm, pos, gl, gr) in m.live.iter_mut() {
                if let Some(v) = pcm.get(*pos as usize) {
                    l += v * *gl;
                    r += v * *gr;
                }
                *pos += step;
            }
            buf(i, l.clamp(-1.0, 1.0), r.clamp(-1.0, 1.0));
        }
        m.live.retain(|(pcm, pos, ..)| (*pos as usize) < pcm.len());
    };
    let err = |e| eprintln!("3D: audio: {e}");
    let put = move |frame: &mut [f32], l: f32, r: f32| {
        if frame.len() >= 2 {
            frame[0] = l;
            frame[1] = r;
            for x in frame.iter_mut().skip(2) {
                *x = 0.0;
            }
        } else if let Some(x) = frame.first_mut() {
            *x = (l + r) * 0.5;
        }
    };
    let stream = match fmt {
        cpal::SampleFormat::F32 => dev
            .build_output_stream(
                &cfg,
                move |data: &mut [f32], _| {
                    let frames = data.len() / ch;
                    fill(&mut |i, l, r| put(&mut data[i * ch..(i + 1) * ch], l, r), frames);
                },
                err,
                None,
            )
            .ok()?,
        cpal::SampleFormat::I16 => dev
            .build_output_stream(
                &cfg,
                move |data: &mut [i16], _| {
                    let frames = data.len() / ch;
                    let mut tmp = vec![0.0f32; ch];
                    fill(
                        &mut |i, l, r| {
                            put(&mut tmp, l, r);
                            for (k, v) in tmp.iter().enumerate() {
                                data[i * ch + k] = (v * i16::MAX as f32) as i16;
                            }
                        },
                        frames,
                    );
                },
                err,
                None,
            )
            .ok()?,
        _ => return None,
    };
    stream.play().ok()?;
    Some(stream)
}
