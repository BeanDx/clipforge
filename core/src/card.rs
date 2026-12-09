// Player card 1080×1920 (stories / Discord): map, score, result and stats from the match dossier.
// Drawn with the same canvas as the HUD (hud.rs) using the app fonts.
use crate::hud::{Align, Ctx, Fill, circle, hex, line, rgba, with_alpha};
use serde_json::Value;
use tiny_skia::{Color, PathBuilder};

const W: f32 = 1080.0;
const H: f32 = 1920.0;
const PAD: f32 = 80.0;

const BG: u32 = 0x0a0a0e;
const LINE: u32 = 0x22222b;
const LINE_HI: u32 = 0x30303c;
const TEXT: u32 = 0xededf2;
const DIM: u32 = 0x9c9cab;
const ACC: u32 = 0xa596ff;
const TEAL: u32 = 0x6ee7c8;
const RED: u32 = 0xff5f6d;
const CT: u32 = 0x7fb2ff;
const T: u32 = 0xffb454;

static DISPLAY: &[u8] = include_bytes!("../../fonts/Unbounded.ttf");
static MONO: &[u8] = include_bytes!("../../fonts/JetBrainsMono.ttf");
static UI: &[u8] = include_bytes!("../../fonts/Inter.ttf");

fn map_name(m: &str) -> String {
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
    let s = m.trim_start_matches("de_").trim_start_matches("cs_").trim_start_matches("ar_");
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

fn map_tint(m: &str) -> u32 {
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
        _ => ACC,
    }
}

fn faceit_color(l: u64) -> u32 {
    if l >= 10 {
        0xfe1f00
    } else if l >= 8 {
        0xff6309
    } else if l >= 4 {
        0xffc800
    } else if l >= 2 {
        0x1ce400
    } else {
        0xeeeeee
    }
}

fn weapon(w: &str) -> String {
    w.strip_suffix("_silencer").map_or_else(|| w.to_string(), |s| format!("{s}-S")).to_uppercase()
}

fn num(v: &Value) -> String {
    match v.as_f64() {
        Some(f) if f.fract() == 0.0 => format!("{}", f as i64),
        Some(f) => format!("{f:.1}"),
        None => "-".into(),
    }
}

fn a(c: u32, al: f32) -> Color {
    with_alpha(hex(c), al)
}

/// Big text shrinks until it fits the width
fn fit(c: &mut Ctx, s: &str, max_w: f32, size: f32, weight: f32, family: &'static [u8]) {
    c.st.family = Some(family);
    c.st.spacing = 0.0;
    let mut sz = size;
    loop {
        c.font(weight, sz);
        if c.measure(s) <= max_w || sz <= 20.0 {
            break;
        }
        sz -= 2.0;
    }
}

/// Monospace caps label with letter spacing
fn label(c: &mut Ctx, s: &str, x: f32, y: f32, color: u32, size: f32, align: Align) {
    c.st.family = Some(MONO);
    c.font(600.0, size);
    c.st.spacing = 3.0;
    c.fill_color(hex(color));
    c.st.align = align;
    c.fill_text(&s.to_uppercase(), x, y);
    c.st.spacing = 0.0;
    c.st.align = Align::Left;
}

fn rrect(c: &mut Ctx, x: f32, y: f32, w: f32, h: f32, r: f32, stroke: Color, fill: Color) {
    let p = crate::hud::round_rect(x, y, w, h, r);
    c.fill_color(fill);
    c.fill_path(&p);
    c.stroke_color(stroke);
    c.st.line_width = 2.0;
    let p = crate::hud::round_rect(x + 1.0, y + 1.0, w - 2.0, h - 2.0, r - 1.0);
    c.stroke_path(&p);
}

/// Finished card: PNG (to save) and non-premultiplied RGBA (for the clipboard)
pub struct Card {
    pub png: Vec<u8>,
    pub rgba: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

impl std::fmt::Debug for Card {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Card {}×{}", self.w, self.h)
    }
}

/// Card of player `pid` from the match dossier (with FACEIT levels in info["faceit"])
pub fn render(info: &Value, pid: &str) -> Result<Card, String> {
    let players = info["players"].as_array().cloned().unwrap_or_default();
    let p = players.iter().find(|x| x["id"].as_str() == Some(pid)).or(players.first()).cloned().ok_or(t!("no players in the dossier"))?;
    let mut c = Ctx::new(W as u32, H as u32).ok_or("canvas")?;
    let map = info["map"].as_str().unwrap_or("");
    let tint = map_tint(map);

    // background: map color glow on top, purple at the bottom, thin hatching
    c.fill_color(hex(BG));
    c.fill_rect(0.0, 0.0, W, H);
    c.st.fill = Fill::Radial(W * 0.3, 260.0, 1000.0, vec![(0.0, a(tint, 0.30)), (0.55, a(tint, 0.06)), (1.0, Color::TRANSPARENT)]);
    c.fill_rect(0.0, 0.0, W, H);
    c.st.fill = Fill::Radial(W, H, 950.0, vec![(0.0, a(ACC, 0.16)), (1.0, Color::TRANSPARENT)]);
    c.fill_rect(0.0, 0.0, W, H);
    {
        let mut pb = PathBuilder::new();
        let mut x = -H;
        while x < W {
            pb.move_to(x, H);
            pb.line_to(x + H, 0.0);
            x += 26.0;
        }
        if let Some(path) = pb.finish() {
            c.stroke_color(rgba(255, 255, 255, 0.025));
            c.st.line_width = 1.0;
            c.stroke_path(&path);
        }
    }
    // corner frame
    {
        let (x, y, w, h, len) = (36.0, 36.0, W - 72.0, H - 72.0, 34.0);
        let mut pb = PathBuilder::new();
        for (cx, cy, dx, dy) in [(x, y, 1.0, 1.0), (x + w, y, -1.0, 1.0), (x, y + h, 1.0, -1.0), (x + w, y + h, -1.0, -1.0)] {
            pb.move_to(cx + dx * len, cy);
            pb.line_to(cx, cy);
            pb.line_to(cx, cy + dy * len);
        }
        if let Some(path) = pb.finish() {
            c.stroke_color(a(ACC, 0.85));
            c.st.line_width = 4.0;
            c.stroke_path(&path);
        }
    }

    // header
    label(&mut c, t!("FragLight · match recap"), PAD, 128.0, DIM, 26.0, Align::Left);
    label(&mut c, info["source"].as_str().unwrap_or(""), W - PAD, 128.0, tint, 26.0, Align::Right);

    // map
    let mn = map_name(map).to_uppercase();
    c.save();
    c.shadow(a(tint, 0.65), 60.0);
    fit(&mut c, &mn, W - PAD * 2.0, 150.0, 800.0, DISPLAY);
    c.fill_color(Color::WHITE);
    c.fill_text(&mn, PAD - 6.0, 300.0);
    c.restore();
    c.fill_color(hex(tint));
    c.fill_rect(PAD, 334.0, 120.0, 6.0);
    let mins = (info["matchSec"].as_f64().unwrap_or(0.0) / 60.0).round();
    label(&mut c, &t!("{map} · {mins} min · {r} rounds", map, mins, r = num(&info["rounds"])), PAD + 140.0, 344.0, DIM, 26.0, Align::Left);

    // score, the player's team highlighted
    let side = p["side"].as_str().unwrap_or("");
    let teams = info["teams"].as_array().cloned().unwrap_or_default();
    let mine = teams.iter().find(|t| t["side"].as_str() == Some(side)).cloned();
    let other = teams.iter().find(|t| t["side"].as_str() != Some(side)).cloned();
    let tw = (W - PAD * 2.0 - 24.0) / 2.0;
    let score = |t: &Option<Value>| t.as_ref().and_then(|t| t["score"].as_i64()).unwrap_or(0);
    for (i, t) in [&mine, &other].into_iter().enumerate() {
        let Some(t) = t else { continue };
        let (x, y) = (PAD + i as f32 * (tw + 24.0), 410.0);
        let win = mine.is_some() && other.is_some() && score(&Some(t.clone())) > if i == 0 { score(&other) } else { score(&mine) };
        rrect(&mut c, x, y, tw, 210.0, 16.0, if i == 0 { a(ACC, 0.55) } else { hex(LINE) }, rgba(14, 14, 19, 0.78));
        let s = t["side"].as_str().unwrap_or("");
        c.fill_color(hex(if s == "CT" { CT } else { T }));
        c.fill_path(&crate::hud::round_rect(x, y + 30.0, 6.0, 150.0, 3.0));
        label(&mut c, &if i == 0 { t!("{s} · your team", s) } else { s.to_string() }, x + 34.0, y + 54.0, if i == 0 { ACC } else { DIM }, 22.0, Align::Left);
        let sc = t["score"].as_i64().unwrap_or(0).to_string();
        c.st.family = Some(DISPLAY);
        c.font(800.0, 120.0);
        let sw = c.measure(&sc);
        let name = {
            let n = t["name"].as_str().unwrap_or("").trim();
            match n {
                "" | "TERRORIST" | "CT" => if s == "CT" { t!("Counter-Terrorists").to_string() } else { t!("Terrorists").to_string() },
                n => n.to_string(),
            }
        };
        fit(&mut c, &name, tw - 34.0 - 30.0 - sw - 24.0, 40.0, 600.0, UI);
        c.fill_color(hex(TEXT));
        c.fill_text(&name, x + 34.0, y + 160.0);
        c.st.family = Some(DISPLAY);
        c.font(800.0, 120.0);
        c.st.align = Align::Right;
        c.save();
        if win {
            c.shadow(a(ACC, 0.5), 30.0);
        }
        c.fill_color(if win { hex(ACC) } else { hex(DIM) });
        c.fill_text(&sc, x + tw - 30.0, y + 165.0);
        c.restore();
        c.st.align = Align::Left;
    }

    // result
    if mine.is_some() && other.is_some() {
        let (m, o) = (score(&mine), score(&other));
    let (s, col) = if m > o { (t!("VICTORY"), TEAL) } else if m < o { (t!("DEFEAT"), RED) } else { (t!("DRAW"), DIM) };
        c.st.family = Some(DISPLAY);
        c.font(800.0, 40.0);
        let w = c.measure(s) + 64.0;
        rrect(&mut c, PAD, 670.0, w, 76.0, 12.0, hex(col), a(col, 0.12));
        c.fill_color(hex(col));
        c.fill_text(s, PAD + 32.0, 725.0);
    }

    // player
    let fc = &info["faceit"][pid];
    let mut nx = PAD;
    if let Some(l) = fc[0].as_u64() {
        let col = faceit_color(l);
        c.save();
        c.shadow(hex(col), 24.0);
        c.stroke_color(hex(col));
        c.st.line_width = 7.0;
        if let Some(cp) = circle(PAD + 50.0, 858.0, 44.0) {
            c.stroke_path(&cp);
        }
        c.restore();
        c.st.family = Some(DISPLAY);
        c.font(800.0, 44.0);
        c.fill_color(hex(col));
        c.st.align = Align::Center;
        c.fill_text(&l.to_string(), PAD + 50.0, 875.0);
        c.st.align = Align::Left;
        nx = PAD + 124.0;
    }
    let name = p["name"].as_str().unwrap_or("");
    fit(&mut c, name, W - nx - PAD, 92.0, 800.0, DISPLAY);
    c.fill_color(Color::WHITE);
    c.fill_text(name, nx, 892.0);
    let kills = |x: &Value| x["kills"].as_i64().unwrap_or(0);
    let mut team: Vec<&Value> = players.iter().filter(|x| x["side"].as_str() == Some(side)).collect();
    team.sort_by_key(|x| -kills(x));
    let place = team.iter().position(|x| x["id"] == p["id"]).map_or(0, |i| i + 1);
    let top = players.iter().all(|x| kills(x) <= kills(&p));
    let mut sub = vec![if top { t!("top fragger of the match").to_string() } else { t!("#{place} on the team in kills", place) }];
    if let Some(f) = p["fav"].as_str().filter(|f| !f.is_empty()) {
        sub.push(t!("favorite weapon {w}", w = weapon(f)));
    }
    if let Some(e) = fc[1].as_u64() {
        sub.push(t!("{e} Elo", e));
    }
    label(&mut c, &sub.join(" · "), PAD, 958.0, if top { ACC } else { DIM }, 24.0, Align::Left);

    // K / D / A big, K/D on the right
    rrect(&mut c, PAD, 1010.0, W - PAD * 2.0, 230.0, 18.0, hex(LINE_HI), rgba(14, 14, 19, 0.78));
    label(&mut c, "k / d / a", PAD + 40.0, 1066.0, DIM, 26.0, Align::Left);
    let kda = format!("{}/{}/{}", num(&p["kills"]), num(&p["deaths"]), num(&p["assists"]));
    c.save();
    fit(&mut c, &kda, 560.0, 118.0, 800.0, DISPLAY);
    c.shadow(a(ACC, 0.45), 36.0);
    c.fill_color(hex(ACC));
    c.fill_text(&kda, PAD + 34.0, 1196.0);
    c.restore();
    let (k, d) = (p["kills"].as_f64().unwrap_or(0.0), p["deaths"].as_f64().unwrap_or(0.0));
    let kd = if d > 0.0 { k / d } else { k };
    label(&mut c, "k/d", W - PAD - 40.0, 1066.0, DIM, 26.0, Align::Right);
    c.st.family = Some(DISPLAY);
    c.font(800.0, 80.0);
    c.st.align = Align::Right;
    c.fill_color(hex(if kd >= 1.0 { TEAL } else { RED }));
    c.fill_text(&format!("{kd:.2}"), W - PAD - 40.0, 1190.0);
    c.st.align = Align::Left;

    // 3×2 stats grid
    let f = |k: &str| p[k].as_f64();
    let pct = |k: &str| f(k).map_or("-".to_string(), |_| format!("{}%", num(&p[k])));
    let cells: [(&str, String, bool); 6] = [
        ("adr", num(&p["adr"]), f("adr").unwrap_or(0.0) >= 85.0),
        (t!("headshots"), pct("hs"), f("hs").unwrap_or(0.0) >= 50.0),
        (t!("accuracy"), pct("accuracy"), f("accuracy").unwrap_or(0.0) >= 20.0),
        (t!("counter-strafe"), pct("strafe"), f("strafe").unwrap_or(0.0) >= 85.0),
        ("ttk", f("ttk").map_or("-".into(), |_| t!("{v}ms", v = num(&p["ttk"]))), f("ttk").is_some_and(|t| t <= 150.0)),
        (t!("opening duels"), format!("{}–{}", num(&p["openK"]), num(&p["openD"])), f("openK").unwrap_or(0.0) > f("openD").unwrap_or(0.0)),
    ];
    let (cw, ch) = ((W - PAD * 2.0 - 40.0) / 3.0, 180.0);
    for (i, (l, v, good)) in cells.iter().enumerate() {
        let (x, y) = (PAD + (i % 3) as f32 * (cw + 20.0), 1270.0 + (i / 3) as f32 * (ch + 20.0));
        rrect(&mut c, x, y, cw, ch, 16.0, if *good { a(TEAL, 0.5) } else { hex(LINE) }, rgba(14, 14, 19, 0.78));
        label(&mut c, l, x + 28.0, y + 52.0, DIM, 22.0, Align::Left);
        fit(&mut c, v, cw - 56.0, 64.0, 800.0, DISPLAY);
        c.fill_color(hex(if *good { TEAL } else { TEXT }));
        c.fill_text(v, x + 28.0, y + 140.0);
    }

    // facts strip
    let fy = 1690.0;
    rrect(&mut c, PAD, fy, W - PAD * 2.0, 130.0, 18.0, a(tint, 0.5), a(tint, 0.07));
    let facts = [
        (t!("longest kill"), t!("{v} m", v = num(&p["longest"]))),
        (t!("distance run"), t!("{v} km", v = format!("{:.1}", f("dist").unwrap_or(0.0) / 1000.0))),
        (t!("enemies flashed"), t!("{v} s", v = num(&p["flashSec"]))),
    ];
    let fw = (W - PAD * 2.0) / 3.0;
    for (i, (l, v)) in facts.iter().enumerate() {
        let x = PAD + i as f32 * fw + 34.0;
        label(&mut c, l, x, fy + 50.0, DIM, 20.0, Align::Left);
        c.st.family = Some(DISPLAY);
        c.font(800.0, 46.0);
        c.fill_color(hex(if i == 0 { tint } else { TEXT }));
        c.fill_text(v, x, fy + 108.0);
    }

    // footer
    c.stroke_color(hex(DIM));
    c.st.line_width = 2.0;
    for (x0, y0, x1, y1) in [(PAD, 1866.0, PAD + 22.0, 1866.0), (PAD + 11.0, 1855.0, PAD + 11.0, 1877.0)] {
        if let Some(l) = line(x0, y0, x1, y1) {
            c.stroke_path(&l);
        }
    }
    label(&mut c, "made with FragLight", PAD + 40.0, 1875.0, DIM, 20.0, Align::Left);
    label(&mut c, &t!("patch {p}", p = info["patch"].as_str().unwrap_or("-")), W - PAD, 1875.0, DIM, 20.0, Align::Right);
    let png = c.pm.encode_png().map_err(|e| e.to_string())?;
    let rgba = c.pm.pixels().iter().flat_map(|p| {
        let d = p.demultiply();
        [d.red(), d.green(), d.blue(), d.alpha()]
    }).collect();
    Ok(Card { png, rgba, w: W as u32, h: H as u32 })
}

/// Card file name: "de_inferno_nick.png" without forbidden characters
pub fn file_name(info: &Value, pid: &str) -> String {
    let name = info["players"].as_array().and_then(|a| a.iter().find(|p| p["id"].as_str() == Some(pid))).and_then(|p| p["name"].as_str()).unwrap_or("player");
    let s = format!("{}_{}.png", info["map"].as_str().unwrap_or("match"), name);
    s.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect()
}

#[cfg(test)]
mod tests {
    /// CF_CARD_INFO=<info json> CF_CARD_OUT=<png>: card of the first player
    #[test]
    #[ignore]
    fn card_png() {
        let info: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(std::env::var("CF_CARD_INFO").unwrap()).unwrap()).unwrap();
        let pid = std::env::var("CF_CARD_PID").unwrap_or_else(|_| info["players"][0]["id"].as_str().unwrap().to_string());
        std::fs::write(std::env::var("CF_CARD_OUT").unwrap(), super::render(&info, &pid).unwrap().png).unwrap();
    }
}
