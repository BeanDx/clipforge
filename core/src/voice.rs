// Demo voice chat for the 3D preview. FACEIT and community server demos carry voice (Opus 48 kHz,
// 10–20 ms packets tagged with the speaker's SteamID); Valve matchmaking demos have none at all.
// Packets of one player are joined into phrases and each phrase is wrapped as Ogg Opus, which the
// app decodes with ffmpeg. Voice that arrives encrypted (SvcEncryptedData) is decrypted with the
// key from .dem.info.
use crate::ice::Ice;
use source2_demo::prelude::*;
use source2_demo::proto::*;
use std::collections::HashMap;
use std::sync::Mutex;

const TICKRATE: f64 = 64.0;
const OPUS_RATE: f64 = 48000.0;
// a gap over half a second between packets starts a new phrase
const GAP_TICKS: f64 = 32.0;

struct Packet {
    tick: u32,
    seq: u32,
    data: Vec<u8>,
}

#[derive(Clone)]
pub struct Phrase {
    pub id: String,   // speaker steamid
    pub tick: f64,    // phrase start
    pub dur: f64,     // seconds
    pub ogg: std::sync::Arc<Vec<u8>>, // Ogg Opus
}

#[derive(Default)]
struct Collector {
    ice: Option<Ice>,
    by: HashMap<u64, Vec<Packet>>,
}

impl Collector {
    fn take(&mut self, tick: u32, m: CSvcMsgVoiceData) {
        let xuid = m.xuid();
        let Some(a) = m.audio else { return };
        if a.format() != VoiceDataFormatT::VoicedataFormatOpus || xuid == 0 { return; }
        let data = a.voice_data.unwrap_or_default();
        if data.is_empty() { return; }
        self.by.entry(xuid).or_default().push(Packet { tick, seq: a.section_number.unwrap_or(0), data });
    }

    // encrypted message: [padding byte count][padding][length BE u32][message bits]
    fn decrypt(&self, e: CSvcMsgEncryptedData) -> Option<CSvcMsgVoiceData> {
        let ice = self.ice.as_ref()?;
        let mut d = e.encrypted.unwrap_or_default();
        ice.decrypt(&mut d);
        let pad = *d.first()? as usize;
        let d = d.get(1 + pad..)?;
        if d.len() < 4 || u32::from_be_bytes([d[0], d[1], d[2], d[3]]) as usize != d.len() - 4 { return None; }
        let mut br = Bits { d: &d[4..], pos: 0 };
    if br.ubitvar() != SvcMessages::SvcVoiceData as u32 { return None; } // usually it's text chat
        let size = br.varint() as usize;
        CSvcMsgVoiceData::decode(br.bytes(size).as_slice()).ok()
    }
}

impl Observer for Collector {
    fn interests(&self) -> Interests { Interests::SVC_MESSAGE }
    fn on_svc_message(&mut self, ctx: &Context, t: SvcMessages, b: &[u8]) -> ObserverResult {
        let m = match t {
            SvcMessages::SvcVoiceData => CSvcMsgVoiceData::decode(b).ok(),
            SvcMessages::SvcEncryptedData => CSvcMsgEncryptedData::decode(b).ok().and_then(|e| self.decrypt(e)),
            _ => None,
        };
        if let Some(m) = m { self.take(ctx.tick(), m); }
        Ok(())
    }
}

// reading a message inside an encrypted block: bits LSB first, like Source 2 packets
struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
}
impl Bits<'_> {
    fn bit(&mut self) -> u32 {
        let b = (self.d.get(self.pos / 8).copied().unwrap_or(0) >> (self.pos % 8)) & 1;
        self.pos += 1;
        b as u32
    }
    fn read(&mut self, n: u32) -> u32 { (0..n).fold(0, |v, i| v | (self.bit() << i)) }
    fn ubitvar(&mut self) -> u32 {
        let r = self.read(6);
        match r & 0x30 {
            16 => (r & 15) | (self.read(4) << 4),
            32 => (r & 15) | (self.read(8) << 4),
            48 => (r & 15) | (self.read(28) << 4),
            _ => r,
        }
    }
    fn varint(&mut self) -> u32 {
        let mut v = 0;
        for i in 0..5 {
            let b = self.read(8);
            v |= (b & 0x7f) << (7 * i);
            if b & 0x80 == 0 { break; }
        }
        v
    }
    fn bytes(&mut self, n: usize) -> Vec<u8> { (0..n.min(self.d.len())).map(|_| self.read(8) as u8).collect() }
}

// samples (48 kHz) in an Opus packet, from the TOC byte (RFC 6716, 3.1)
fn opus_samples(p: &[u8]) -> u64 {
    let Some(&toc) = p.first() else { return 0 };
    let cfg = toc >> 3;
    let frame = match cfg {
        0..=11 => [480, 960, 1920, 2880][(cfg % 4) as usize],
        12..=15 => [480, 960][(cfg % 2) as usize],
        _ => [120, 240, 480, 960][(cfg % 4) as usize],
    };
    let frames = match toc & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => p.get(1).map_or(1, |b| (b & 0x3f) as u64),
    };
    frame * frames
}

// ---- Ogg ----
fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for (i, e) in t.iter_mut().enumerate() {
        let mut r = (i as u32) << 24;
        for _ in 0..8 { r = if r & 0x8000_0000 != 0 { (r << 1) ^ 0x04c1_1db7 } else { r << 1 }; }
        *e = r;
    }
    t
}

fn page(out: &mut Vec<u8>, crc: &[u32; 256], flags: u8, granule: u64, seq: u32, packet: &[u8]) {
    let start = out.len();
    out.extend_from_slice(b"OggS");
    out.push(0);
    out.push(flags);
    out.extend_from_slice(&granule.to_le_bytes());
    out.extend_from_slice(&0x434c_4950u32.to_le_bytes()); // stream serial
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(&[0; 4]); // CRC, filled in below
    let mut lacing = vec![255u8; packet.len() / 255];
    lacing.push((packet.len() % 255) as u8);
    out.push(lacing.len() as u8);
    out.extend_from_slice(&lacing);
    out.extend_from_slice(packet);
    let c = out[start..].iter().fold(0u32, |c, &b| (c << 8) ^ crc[(((c >> 24) as u8) ^ b) as usize]);
    out[start + 22..start + 26].copy_from_slice(&c.to_le_bytes());
}

fn ogg_opus(packets: &[&[u8]]) -> Vec<u8> {
    let crc = crc_table();
    let mut out = Vec::new();
    let mut head = b"OpusHead".to_vec();
    head.extend_from_slice(&[1, 1, 0, 0]); // version, mono, pre-skip 0 so the phrase start doesn't shift
    head.extend_from_slice(&48000u32.to_le_bytes());
    head.extend_from_slice(&[0, 0, 0]); // gain, channel mapping
    page(&mut out, &crc, 0x02, 0, 0, &head);
    let mut tags = b"OpusTags".to_vec();
    tags.extend_from_slice(&9u32.to_le_bytes());
    tags.extend_from_slice(b"clipforge");
    tags.extend_from_slice(&0u32.to_le_bytes());
    page(&mut out, &crc, 0, 0, 1, &tags);
    // pack up to 255 segments per page: one packet per page would double the file size
    let (mut granule, mut seq, mut i) = (0u64, 2u32, 0usize);
    while i < packets.len() {
        let mut body = Vec::new();
        let mut lacing = Vec::new();
        while i < packets.len() {
            let p = packets[i];
            let need = p.len() / 255 + 1;
            if lacing.len() + need > 255 { break; }
            lacing.extend(std::iter::repeat_n(255u8, p.len() / 255));
            lacing.push((p.len() % 255) as u8);
            body.extend_from_slice(p);
            granule += opus_samples(p);
            i += 1;
        }
        if lacing.is_empty() { break; } // a packet over 64 KB never happens in voice
        let flags = if i >= packets.len() { 0x04 } else { 0 };
        let start = out.len();
        out.extend_from_slice(b"OggS");
        out.push(0);
        out.push(flags);
        out.extend_from_slice(&granule.to_le_bytes());
        out.extend_from_slice(&0x434c_4950u32.to_le_bytes());
        out.extend_from_slice(&seq.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.push(lacing.len() as u8);
        out.extend_from_slice(&lacing);
        out.extend_from_slice(&body);
        let c = out[start..].iter().fold(0u32, |c, &b| (c << 8) ^ crc[(((c >> 24) as u8) ^ b) as usize]);
        out[start + 22..start + 26].copy_from_slice(&c.to_le_bytes());
        seq += 1;
    }
    out
}

// phrases: consecutive packets without a long pause. A phrase's tick is its first packet's tick
fn phrases(id: u64, list: &[Packet]) -> Vec<Phrase> {
    let mut out = vec![];
    let mut i = 0;
    while i < list.len() {
        let start = list[i].tick as f64;
        let mut samples = opus_samples(&list[i].data);
        let mut j = i + 1;
        while j < list.len() {
            let (prev, p) = (&list[j - 1], &list[j]);
            let end = start + samples as f64 / OPUS_RATE * TICKRATE;
            if p.seq != prev.seq.wrapping_add(1) || p.tick as f64 > end + GAP_TICKS { break; }
            samples += opus_samples(&p.data);
            j += 1;
        }
        let packets: Vec<&[u8]> = list[i..j].iter().map(|p| p.data.as_slice()).collect();
        out.push(Phrase { id: id.to_string(), tick: start, dur: samples as f64 / OPUS_RATE, ogg: std::sync::Arc::new(ogg_opus(&packets)) });
        i = j;
    }
    out
}

// all voice of a demo, by phrase; cached so the next clip of the same demo opens instantly
static CACHE: Mutex<Option<(String, std::time::SystemTime, Vec<Phrase>)>> = Mutex::new(None);

fn all_phrases(path: &str) -> Result<Vec<Phrase>, String> {
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).map_err(|e| e.to_string())?;
    if let Some((p, t, v)) = CACHE.lock().unwrap().as_ref() {
        if p == path && *t == mtime { return Ok(v.clone()); }
    }
    let key = std::fs::read(format!("{path}.info")).ok()
        .and_then(|b| CDataGccStrike15V2MatchInfo::decode(b.as_slice()).ok())
        .and_then(|mi| mi.watchablematchinfo)
        .map(|w| w.cl_decryptdata_key_pub())
        .filter(|&k| k != 0);
    let owned = path.to_string();
    let by = std::thread::Builder::new().stack_size(512 << 20).spawn(move || -> Result<_, String> {
        let file = std::fs::File::open(&owned).map_err(|e| e.to_string())?;
        let mut parser = Parser::from_reader(std::io::BufReader::new(file)).map_err(|e| e.to_string())?;
        let c = parser.register_observer::<Collector>();
        if let Some(k) = key { c.borrow_mut().ice = Some(Ice::new(2, format!("{k:016X}").as_bytes())); }
        parser.run_to_end().map_err(|e| e.to_string())?;
        let by = std::mem::take(&mut c.borrow_mut().by);
        Ok(by)
    }).map_err(|e| e.to_string())?.join().map_err(|_| t!("voice parsing crashed").to_string())??;
    let mut all: Vec<Phrase> = by.iter().flat_map(|(&id, list)| phrases(id, list)).collect();
    all.sort_by(|a, b| a.tick.total_cmp(&b.tick));
    *CACHE.lock().unwrap() = Some((path.to_string(), mtime, all.clone()));
    Ok(all)
}

/// Phrases audible within [start, end]. Empty means the demo has no voice (Valve matchmaking)
pub fn clip(path: &str, start: f64, end: f64) -> Result<Vec<Phrase>, String> {
    let all = all_phrases(path)?;
    Ok(all.into_iter().filter(|p| p.tick < end && p.tick + p.dur * TICKRATE > start).collect())
}

/// Phrase to audio: mono 48 kHz float, using the same ffmpeg as the render
pub fn decode(ffmpeg: &std::path::Path, ogg: &[u8]) -> Result<Vec<f32>, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-f", "ogg", "-i", "pipe:0", "-f", "f32le", "-ac", "1", "-ar", "48000", "pipe:1"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::util::no_window(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    let data = ogg.to_vec();
    // write from another thread, otherwise ffmpeg blocks on a full stdout while we block on a full stdin
    let w = std::thread::spawn(move || {
        let _ = stdin.write_all(&data);
    });
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = w.join();
    Ok(out.stdout.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

/// Audio file (wav, mp3) → mono f32 48 kHz
pub fn decode_file(ffmpeg: &std::path::Path, file: &std::path::Path) -> Result<Vec<f32>, String> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(ffmpeg);
    cmd.args(["-hide_banner", "-loglevel", "error", "-i"]).arg(file).args(["-f", "f32le", "-ac", "1", "-ar", "48000", "pipe:1"]).stdout(Stdio::piped()).stderr(Stdio::null()).stdin(Stdio::null());
    crate::util::no_window(&mut cmd);
    let out = cmd.output().map_err(|e| e.to_string())?;
    Ok(out.stdout.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}
