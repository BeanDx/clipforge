// Звуковая дорожка «Бодикам»: выстрелы, гранаты, бомба и шаги игрока и соперников по тикам демки, звуки — WAV из файлов CS2.
// argv: <dataDir> <soundsDir> <startTick> <endTick> <out.wav>
// dataDir — вывод scripts/bodycam.cjs (cam.json, players.json, vm_events.json, nades.json, bomb.json);
// soundsDir — папка, куда Source 2 Viewer выгрузил sounds/weapons/... (см. src-tauri/src/bodycam.rs).
// Свои выстрелы — близкий звук AK по центру; соперники — «дальний» звук их оружия: тише с расстоянием,
// с задержкой звука (343 м/с) и панорамой по направлению относительно камеры.
const fs = require("fs");
const path = require("path");

const RATE = 44100;
const TICK = 64;
const UNIT_M = 0.0254; // юнит Source ≈ дюйм
// свои выстрелы — близкий звук своего оружия. Ключ — classname из демки без weapon_ (M4A4 в CS2 — weapon_m4a1)
const n = (dir, base, k) => Array.from({ length: k }, (_, i) => `${dir}/${base}_0${i + 1}`);
const OWN = {
  ak47: n("ak47", "ak47", 4), deagle: n("deagle", "deagle", 2), glock: n("glock18", "glock", 2), hkp2000: n("hkp2000", "hkp2000", 3),
  usp_silencer: n("usp", "usp", 3), p250: ["p250/p250_01"], fiveseven: ["fiveseven/fiveseven_01"], tec9: ["tec9/tec9_02"],
  cz75a: n("cz75a", "cz75", 3), revolver: ["revolver/revolver-1_01"], elite: n("elite", "elites", 4),
  m4a1: n("m4a1", "m4a1", 4), m4a1_silencer: ["m4a1/m4a1_silencer_01"], famas: n("famas", "famas", 3), galilar: n("galilar", "galil", 4),
  aug: n("aug", "aug", 4), sg556: n("sg556", "sg556", 4), awp: n("awp", "awp", 2), ssg08: ["ssg08/ssg08_01"],
  scar20: n("scar20", "scar20", 3), g3sg1: n("g3sg1", "g3sg1", 3), mac10: n("mac10", "mac10", 2), mp9: n("mp9", "mp9", 4),
  mp7: n("mp7", "mp7", 4), mp5sd: ["mp5/mp5_01"], ump45: ["ump45/ump45_02"], p90: n("p90", "p90", 2), bizon: n("bizon", "bizon", 2),
  nova: ["nova/nova-1"], xm1014: ["xm1014/xm1014-1"], sawedoff: ["sawedoff/sawedoff-1"], mag7: n("mag7", "mag7", 2),
  m249: n("m249", "m249", 3), negev: n("negev", "negev", 2),
};
const PISTOLS = ["deagle", "desert eagle", "glock", "usp", "p2000", "hkp2000", "p250", "five-seven", "fiveseven", "tec-9", "tec9", "cz75", "elite", "dual berettas", "r8", "revolver"];
const ownKind = (w) => {
  const k = String(w || "").toLowerCase().replace(/^weapon_/, "");
  if (OWN[k]) return k;
  return PISTOLS.some((p) => k.includes(p)) ? "deagle" : "ak47";
};
// оружие соперника (как в демке) → дальний звук; чего нет — звучит как AK издалека
const DISTANT = {
  "AK-47": "ak47/ak47_distant", "M4A4": "m4a1/m4a1_distant_01", "M4A1-S": "m4a1/m4a1_silencer_01", "AWP": "awp/awp_distant",
  "Desert Eagle": "deagle/deagle-1-distant", "USP-S": "usp/usp_01", "Glock-18": "glock18/glock18-1-distant", "P2000": "hkp2000/hkp2000-1-distant",
  "FAMAS": "famas/famas_distant_01", "Galil AR": "galilar/galil_distant", "SSG 08": "ssg08/ssg08_distant", "AUG": "aug/aug_distant",
  "SG 553": "sg556/sg556_distant", "MP9": "mp9/mp9-1-distant", "MAC-10": "mac10/mac10-1-distant", "MP7": "mp7/mp7-1-distant",
  "UMP-45": "ump45/ump45-1-distant", "P90": "p90/p90-1-distant", "PP-Bizon": "bizon/bizon-1-distant", "P250": "p250/p250_distant_01",
  "Five-SeveN": "fiveseven/fiveseven-1-distant", "Tec-9": "tec9/tec9_distant_01", "CZ75-Auto": "cz75a/cz75a-1-distant",
  "Dual Berettas": "elite/elite-1-distant", "R8 Revolver": "revolver/revolver-1_distant", "Nova": "nova/nova-1-distant",
  "MAG-7": "mag7/mag7_distant_01", "Sawed-Off": "sawedoff/sawedoff-1-distant", "Negev": "negev/negev-1-distant", "M249": "m249/m249-1-distant",
  "SCAR-20": "scar20/scar20_distant_01", "G3SG1": "g3sg1/g3sg1_distant_01",
};
// гранаты (k из nades.json): разрыв вблизи и издалека; огонь молотова — петля до конца горения
const NADE = {
  he: { near: ["hegrenade/hegrenade_detonate_02", "hegrenade/hegrenade_detonate_03"], far: ["hegrenade/hegrenade_distant_detonate_01", "hegrenade/hegrenade_distant_detonate_02"], gain: 1.4 },
  flash: { near: ["flashbang/flashbang_explode1", "flashbang/flashbang_explode2"], far: ["flashbang/flashbang_explode1_distant", "flashbang/flashbang_explode2_distant"], gain: 1.2 },
  smoke: { near: ["smokegrenade/smoke_emit"], far: ["smokegrenade/sg_explode_distant"], gain: 0.7 },
  molotov: { near: ["molotov/molotov_detonate_1", "molotov/molotov_detonate_2"], far: ["molotov/molotov_detonate_1_distant", "molotov/molotov_detonate_2_distant"], gain: 1, fire: true },
  incgrenade: { near: ["incgrenade/inc_grenade_detonate_1", "incgrenade/inc_grenade_detonate_2"], far: ["incgrenade/inc_grenade_detonate_1_distant", "incgrenade/inc_grenade_detonate_2_distant"], gain: 1, fire: true },
};
// у оружия с глушителем дальнего звука в CS2 нет — берём ближний и глушим его по расстоянию (иначе звучит как свой выстрел)
const SILENCED = new Set(["USP-S", "M4A1-S"]);
const FIRE = { loop: "molotov/fire_loop_1", out: "molotov/fire_loop_fadeout_01" };
// свои броски: чека и замах (вид гранаты по weapon_xxx из weapon_fire)
const THROW = { pin: "hegrenade/pinpull", throw: "hegrenade/grenade_throw", molotov: "molotov/grenade_throw" };
// бомба: кнопки при установке, писк таймера (те же моменты, что мигает диод в scene.py), взрыв, разминирование
const C4 = {
  keys: [1, 2, 3, 4, 5, 6, 7].map((i) => `c4/key_press${i}`), plant: "c4/c4_plant", beep: "c4/c4_beep2",
  explode: ["c4/c4_explode1", "c4/c4_explode_close_01"], far: "c4/c4_explode1", defuse: "c4/c4_disarmfinish", disarm: "c4/c4_disarmstart",
};
const FAR_M = 30; // дальше — «дальний» вариант звука
// шаги: поверхность под ногами не знаем — берём основную для карты; ключи с "player/" лежат в sounds/player/...
const st = (base, k, from = 1) => Array.from({ length: k }, (_, i) => `player/footsteps/${base}_${String(i + from).padStart(2, "0")}`);
const STEPS = {
  sand: { step: st("sand", 12), land: st("land_sand", 6) },
  tile: { step: st("tile", 14), land: st("land_tile", 5) },
  concrete: { step: st("concrete_ct", 17), land: st("land_concrete", 1) },
};
const MAP_SURFACE = { de_dust2: "sand", de_mirage: "tile" };
// шорох формы поверх своих шагов (suit_ct_10 в игре нет)
const SUIT = { 2: st("suit_t", 12), 3: st("suit_ct", 9).concat(st("suit_ct", 1, 11)) };
// оружие в руках: доставание при смене, перезарядка (магазин, затвор), передёргивание после выстрела у болтовок и помповых.
// Моменты внутри перезарядки — доли длины клипа модели (кадры 30 fps из vm_*_clips.json)
const RELOAD = (len, steps) => steps.map(([k, f]) => [k, (len / 30) * f]);
const mag = (dir, p, len, bolt = ["boltback", "boltforward"]) => RELOAD(len, [
  [`${dir}/${p}_clipout`, 0.16], [`${dir}/${p}_clipin`, 0.5], ...(bolt ? [[`${dir}/${p}_${bolt[0]}`, 0.7], [`${dir}/${p}_${bolt[1]}`, 0.77]] : []),
]);
const pistol = (dir, p, len, slide = ["slideback", "sliderelease"]) => mag(dir, p, len, slide);
const shells = (dir, list) => [0.45, 0.95, 1.45].map((t, i) => [`${dir}/${list[i % list.length]}`, t]);
const HAND = {
  "Glock-18": { draw: "glock18/glock_draw", reload: pistol("glock18", "glock", 69) },
  "P2000": { draw: "hkp2000/hkp2000_draw", reload: pistol("hkp2000", "hkp2000", 69) },
  "USP-S": { draw: "usp/usp_draw", reload: pistol("usp", "usp", 66) },
  "P250": { draw: "p250/p250_draw", reload: pistol("p250", "p250", 69) },
  "Five-SeveN": { draw: "fiveseven/fiveseven_draw", reload: pistol("fiveseven", "fiveseven", 69) },
  "Tec-9": { draw: "tec9/tec9_draw", reload: pistol("tec9", "tec9", 78, ["boltpull", "boltrelease"]) },
  "CZ75-Auto": { draw: "p250/p250_draw", reload: RELOAD(83, [["p250/p250_clipout", 0.16], ["cz75a/cz75_clipin_01", 0.5], ["p250/p250_sliderelease", 0.75]]) },
  "Desert Eagle": { draw: "deagle/de_draw", reload: pistol("deagle", "de", 67, ["slideback", "slideforward"]) },
  "R8 Revolver": { draw: "revolver/revolver_draw", reload: RELOAD(69, [["revolver/revolver_sideback", 0.1], ["revolver/revolver_clipout", 0.25], ["revolver/revolver_clipin", 0.6], ["revolver/revolver_siderelease", 0.8]]) },
  "Dual Berettas": { draw: "elite/elite_draw", reload: RELOAD(115, [["elite/elite_reloadstart", 0.08], ["elite/elite_clipout", 0.18], ["elite/elite_leftclipin", 0.45], ["elite/elite_rightclipin", 0.65], ["elite/elite_sliderelease", 0.82]]) },
  // у AK в CS2 своих щелчков магазина нет — магазин от Galil, затвор свой
  "AK-47": { draw: "ak47/ak47_draw", reload: RELOAD(93, [["ak47/ak47_clipout_01", 0.16], ["galilar/galil_clipin", 0.5], ["ak47/ak47_boltpull", 0.72]]) },
  "M4A4": { draw: "m4a1/m4a1_draw", reload: mag("m4a1", "m4a1", 93) },
  "M4A1-S": { draw: "m4a1/m4a1_draw", reload: mag("m4a1", "m4a1", 93, ["silencer_boltback", "silencer_boltforward"]) },
  "FAMAS": { draw: "famas/famas_draw", reload: mag("famas", "famas", 100) },
  "Galil AR": { draw: "galilar/galil_draw", reload: mag("galilar", "galil", 92) },
  "AUG": { draw: "aug/aug_draw", reload: mag("aug", "aug", 97, ["boltpull", "boltrelease"]) },
  "SG 553": { draw: "sg556/sg556_draw", reload: mag("sg556", "sg556", 84) },
  "AWP": { draw: "awp/awp_draw", reload: mag("awp", "awp", 111), bolt: ["awp/awp_boltback", "awp/awp_boltforward"] },
  "SSG 08": { draw: "ssg08/ssg08_draw", reload: mag("ssg08", "ssg08", 112), bolt: ["ssg08/ssg08_boltback", "ssg08/ssg08_boltforward"] },
  "SCAR-20": { draw: "scar20/scar20_draw", reload: mag("scar20", "scar20", 93) },
  "G3SG1": { draw: "g3sg1/g3sg1_draw", reload: mag("g3sg1", "g3sg1", 141, ["slideback", "slideforward"]) },
  "MAC-10": { draw: "mac10/mac10_draw", reload: mag("mac10", "mac10", 78) },
  "MP9": { draw: "mp9/mp9_draw", reload: mag("mp9", "mp9", 65) },
  "MP7": { draw: "mp7/mp7_draw", reload: mag("mp7", "mp7", 95, ["slideback", "slideforward"]) },
  "MP5-SD": { draw: "mp5/mp5_draw", reload: mag("mp5", "mp5", 90, ["slideback", "slideforward"]) },
  "UMP-45": { draw: "ump45/ump45_draw", reload: mag("ump45", "ump45", 104) },
  "P90": { draw: "p90/p90_draw", reload: mag("p90", "p90", 102) },
  "PP-Bizon": { draw: "bizon/bizon_draw", reload: mag("bizon", "bizon", 74) },
  "Nova": { draw: "nova/nova_draw", reload: shells("nova", ["nova_insertshell_01", "nova_insertshell_02", "nova_insertshell_03"]), pump: ["nova/nova_pump"] },
  "XM1014": { draw: "xm1014/xm1014_draw", reload: shells("xm1014", ["xm1014_insertshell_01", "xm1014_insertshell_02", "xm1014_insertshell_03"]) },
  "Sawed-Off": { draw: "sawedoff/sawedoff_draw", reload: shells("sawedoff", ["sawedoff_insertshell_01", "sawedoff_insertshell_02", "sawedoff_insertshell_03"]), pump: ["sawedoff/sawedoff_pump"] },
  "MAG-7": { draw: "mag7/mag7_draw", reload: mag("mag7", "mag7", 75, ["pump_back", "pump_forward"]), pump: ["mag7/mag7_pump_back", "mag7/mag7_pump_forward"] },
  "M249": { draw: "m249/m249_draw", reload: RELOAD(172, [["m249/m249_coverup", 0.12], ["m249/m249_boxout", 0.25], ["m249/m249_boxin", 0.5], ["m249/m249_chain", 0.62], ["m249/m249_coverdown", 0.78], ["m249/m249_pump", 0.88]]) },
  "Negev": { draw: "negev/negev_draw", reload: RELOAD(172, [["negev/negev_coverup", 0.12], ["negev/negev_boxout", 0.25], ["negev/negev_boxin", 0.5], ["negev/negev_chain", 0.62], ["negev/negev_coverdown", 0.78], ["negev/negev_pump", 0.88]]) },
  "Flashbang": { draw: "flashbang/flashbang_draw" }, "High Explosive Grenade": { draw: "hegrenade/he_draw" }, "HE Grenade": { draw: "hegrenade/he_draw" },
  "Smoke Grenade": { draw: "smokegrenade/smokegrenade_draw" }, "Molotov": { draw: "molotov/molotov_draw" },
  "Incendiary Grenade": { draw: "incgrenade/inc_grenade_draw" }, "Decoy Grenade": { draw: "decoy/decoy_draw" },
  "C4 Explosive": { draw: "c4/c4_draw" }, "C4": { draw: "c4/c4_draw" }, "Zeus x27": { draw: "taser/taser_draw" },
};
const KNIFE = { draw: "knife/knife_deploy1" };
// чужие пули мимо камеры: у винтовок — сверхзвуковой «треск», у пистолетов, ПП и дробовиков — дозвуковой свист;
// попадания в карту рядом — удар пули о бетон (поверхность не знаем). Куда летят пули — audio_space.json из scene.py
const nn = (base, k) => Array.from({ length: k }, (_, i) => `${base}_0${i + 1}`);
const WHIZ = { crack: nn("fx/nearmiss/bulletby_supersonic_crack", 7), sub: nn("fx/nearmiss/bulletby_subsonic", 7) };
const SUBSONIC = new Set(["Glock-18", "USP-S", "P2000", "P250", "Five-SeveN", "Tec-9", "CZ75-Auto", "Dual Berettas", "R8 Revolver",
  "MAC-10", "MP9", "MP7", "MP5-SD", "UMP-45", "P90", "PP-Bizon", "Nova", "XM1014", "Sawed-Off", "MAG-7"]);
const IMPACT = Array.from({ length: 7 }, (_, i) => `physics/concrete/concrete_impact_bullet${i + 1}`);
const FLESH = Array.from({ length: 5 }, (_, i) => `physics/flesh/flesh_impact_bullet${i + 1}`); // пуля в тело игрока
const BULLET_MS = 800; // скорость пули, м/с
const WHIZ_M = 4, IMPACT_M = 15; // свист — пуля прошла ближе стольких метров, попадание — слышно ближе стольких
const handOf = (w) => HAND[w] || (/knife|bayonet|karambit|daggers|butterfly|falchion|bowie|huntsman|navaja|stiletto|talon|ursus|kukri|nomad|skeleton|survival|paracord|classic|gut|flip/i.test(w || "") ? KNIFE : null);
const STEP_EVERY = 80; // юнитов пути между шагами: на беге с AK (215 ю/с) ~0.37 с
const STEP_SPEED = 140; // медленнее (шифт, присед) — тихо, как в игре
const STEP_HEAR_M = 28; // соперников дальше не слышно
// всё, что надо выгрузить из pak01 (Rust берёт список отсюда: node bodycam_audio.cjs --list)
const ALL = [...new Set([
  ...Object.values(OWN).flat(), ...Object.values(DISTANT),
  ...Object.values(NADE).flatMap((x) => [...x.near, ...x.far]), ...Object.values(FIRE), ...Object.values(THROW),
  ...C4.keys, C4.plant, C4.beep, ...C4.explode, C4.defuse, C4.disarm,
  ...Object.values(STEPS).flatMap((x) => [...x.step, ...x.land]), ...Object.values(SUIT).flat(),
  ...[...Object.values(HAND), KNIFE].flatMap((h) => [h.draw, ...(h.reload || []).map(([k]) => k), ...(h.bolt || []), ...(h.pump || [])]),
  ...WHIZ.crack, ...WHIZ.sub, ...IMPACT, ...FLESH,
])];
const soundPath = (k) => (/^(player|physics)\//.test(k) ? `sounds/${k}` : `sounds/weapons/${k}`);

// WAV PCM 16 бит → [левый, правый] Float32Array на RATE (другую частоту грубо пересэмплируем)
function readWav(file) {
  const b = fs.readFileSync(file);
  let p = 12, fmt = null, data = null;
  while (p + 8 <= b.length) {
    const id = b.toString("ascii", p, p + 4), len = b.readUInt32LE(p + 4);
    if (id === "fmt ") fmt = { ch: b.readUInt16LE(p + 10), rate: b.readUInt32LE(p + 12), bits: b.readUInt16LE(p + 22) };
    if (id === "data") data = b.subarray(p + 8, Math.min(b.length, p + 8 + len));
    p += 8 + len + (len & 1);
  }
  if (!fmt || !data || fmt.bits !== 16) return null;
  const n = Math.floor(data.length / 2 / fmt.ch);
  const k = fmt.rate / RATE, m = Math.floor(n / k);
  const L = new Float32Array(m), R = new Float32Array(m);
  for (let i = 0; i < m; i++) {
    const j = Math.min(n - 1, Math.floor(i * k));
    L[i] = data.readInt16LE(j * fmt.ch * 2) / 32768;
    R[i] = fmt.ch > 1 ? data.readInt16LE((j * fmt.ch + 1) * 2) / 32768 : L[i];
  }
  return [L, R];
}

if (process.argv[2] === "--list") {
  process.stdout.write(ALL.map((s) => `${soundPath(s)}.vsnd_c`).join(","));
  process.exit(0);
}

try {
  const [dataDir, soundsDir, a, b, out] = process.argv.slice(2);
  const start = Number(a), end = Number(b);
  const len = Math.ceil(((end - start) / TICK + 0.5) * RATE);
  const L = new Float32Array(len), R = new Float32Array(len);
  const cache = new Map();
  const snd = (key) => {
    if (!cache.has(key)) {
      const f = path.join(soundsDir, soundPath(key) + ".wav");
      cache.set(key, fs.existsSync(f) ? readWav(f) : null);
    }
    return cache.get(key);
  };
  // тот же звук через однополюсный фильтр нижних частот (срез fc, Гц; кэш по шагу 200 Гц)
  const muffled = (key, fc) => {
    const f = Math.round(fc / 200) * 200, id = `${key}@${f}`;
    if (!cache.has(id)) {
      const s = snd(key);
      if (!s) { cache.set(id, null); return null; }
      const a = 1 - Math.exp((-2 * Math.PI * f) / RATE);
      cache.set(id, s.map((ch) => { const o = new Float32Array(ch.length); let y = 0; for (let i = 0; i < ch.length; i++) { y += a * (ch[i] - y); o[i] = y; } return o; }));
    }
    return cache.get(id);
  };
  const put = (s, t, gl, gr) => {
    if (!s) return;
    const at = Math.round(t * RATE);
    for (let i = 0; i < s[0].length; i++) {
      const j = at + i;
      if (j < 0) continue;
      if (j >= len) break;
      L[j] += s[0][i] * gl; R[j] += s[1][i] * gr;
    }
  };

  const cam = JSON.parse(fs.readFileSync(path.join(dataDir, "cam.json"), "utf8"));
  const camAt = (t) => cam.reduce((best, r) => (Math.abs(r.tick - t) < Math.abs(best.tick - t) ? r : best), cam[0]);
  const ev = JSON.parse(fs.readFileSync(path.join(dataDir, "vm_events.json"), "utf8"));
  let own = 0, enemy = 0, v = 0;
  // свои: звук того оружия, которое показывает модель в руках, чтобы звук совпал с кадром
  for (const [t, w] of ev.fires || []) {
    if (t < start - 32 || t > end) continue;
    const set = OWN[ownKind(w)];
    put(snd(set[v++ % set.length]), (t - start) / TICK, 0.85, 0.85);
    own++;
  }
  const players = JSON.parse(fs.readFileSync(path.join(dataDir, "players.json"), "utf8"));
  for (const p of players) {
    const rows = new Map(p.rows.map((r) => [r.t, r]));
    for (const t of p.fires || []) {
      if (t < start - 64 || t > end) continue;
      const r = rows.get(t) || p.rows.reduce((best, x) => (Math.abs(x.t - t) < Math.abs(best.t - t) ? x : best), p.rows[0]);
      const c = camAt(t);
      const dx = r.x - c.x, dy = r.y - c.y, dz = r.z + 64 - c.z;
      const m = Math.max(1, Math.hypot(dx, dy, dz) * UNIT_M);
      // справа/слева относительно взгляда: yaw в демке растёт против часовой
      const rel = Math.atan2(dy, dx) - (c.yaw * Math.PI) / 180;
      const pan = -Math.sin(rel); // +1 — справа
      const quiet = SILENCED.has(r.w);
      const g = quiet ? Math.min(0.4, Math.max(0.03, 2.5 / m)) : Math.min(0.75, Math.max(0.06, 6 / m));
      const key = DISTANT[r.w] || "ak47/ak47_distant";
      // воздух гасит верха: на 6 м почти без изменений, на 20 м остаётся ~1.8 кГц
      const s = quiet ? muffled(key, Math.min(6000, Math.max(1200, 36000 / m))) : snd(key);
      put(s, (t - start) / TICK + m / 343, g * Math.min(1, 1 - pan * 0.6), g * Math.min(1, 1 + pan * 0.6));
      enemy++;
    }
  }

  // звук из точки мира (координаты CS): громкость по расстоянию, задержка звука, панорама относительно взгляда
  const spatial = (x, y, z, t, ref = 6, max = 0.9) => {
    const c = camAt(t);
    const dx = x - c.x, dy = y - c.y, dz = z - c.z;
    const m = Math.max(1, Math.hypot(dx, dy, dz) * UNIT_M);
    const pan = -Math.sin(Math.atan2(dy, dx) - (c.yaw * Math.PI) / 180);
    const g = Math.min(max, Math.max(0.04, ref / m));
    return { m, delay: m / 343, gl: g * Math.min(1, 1 - pan * 0.6), gr: g * Math.min(1, 1 + pan * 0.6) };
  };
  // петля от t0 до t1 (секунды) с мягким входом и выходом
  const loop = (s, t0, t1, gl, gr) => {
    if (!s || t1 <= t0) return;
    const a = Math.max(0, Math.round(t0 * RATE)), b = Math.min(len, Math.round(t1 * RATE)), n = s[0].length, fade = 0.4 * RATE;
    for (let j = a; j < b; j++) {
      const k = (j - Math.round(t0 * RATE)) % n;
      const e = Math.min(1, (j - a) / fade, (b - j) / fade);
      L[j] += s[0][k] * gl * e; R[j] += s[1][k] * gr * e;
    }
  };
  const sec = (t) => (t - start) / TICK;
  let nades = 0, c4 = 0;
  const nadesFile = path.join(dataDir, "nades.json");
  for (const g of fs.existsSync(nadesFile) ? JSON.parse(fs.readFileSync(nadesFile, "utf8")) : []) {
    const set = NADE[g.k];
    if (!set || g.det == null || g.det > end || (g.end ?? g.det) < start - 64) continue;
    const sp = spatial(g.x, g.y, g.z, g.det, 8);
    const list = sp.m > FAR_M ? set.far : set.near;
    if (g.det >= start - 64) put(snd(list[nades % list.length]), sec(g.det) + sp.delay, sp.gl * set.gain, sp.gr * set.gain);
    if (set.fire && g.end) {
      const f = spatial(g.x, g.y, g.z, g.det, 3, 0.6);
      loop(snd(FIRE.loop), sec(g.det) + 0.3, sec(g.end), f.gl, f.gr);
      if (g.end <= end) put(snd(FIRE.out), sec(g.end) - 0.3, f.gl, f.gr);
    }
    nades++;
  }
  // свои броски: чека за ~0.6 с до броска, затем замах
  for (const [t, w] of ev.throws || []) {
    if (t < start - 64 || t > end) continue;
    put(snd(THROW.pin), sec(t) - 0.6, 0.5, 0.5);
    put(snd(/molotov|incgrenade/.test(w) ? THROW.molotov : THROW.throw), sec(t), 0.6, 0.6);
  }
  // бомба: своя установка — кнопки по ходу анимации; писк по таймеру 40 с; взрыв или разминирование
  for (const t of ev.plants || []) {
    if (t > end || t + 3.2 * TICK < start) continue;
    for (let i = 0; i < 7; i++) put(snd(C4.keys[i]), sec(t) + 0.35 + i * 0.32, 0.45, 0.45);
    c4++;
  }
  const bombFile = path.join(dataDir, "bomb.json");
  const bomb = fs.existsSync(bombFile) ? JSON.parse(fs.readFileSync(bombFile, "utf8")) : null;
  if (bomb && bomb.plant) {
    const p = bomb.plant;
    const T_END = p.t + 40 * TICK;
    const stop = Math.min(bomb.defuse ?? Infinity, bomb.explode ?? Infinity, T_END, end);
    if (p.t >= start - 64 && p.t <= end) { const sp = spatial(p.x, p.y, p.z, p.t, 2); put(snd(C4.plant), sec(p.t), sp.gl, sp.gr); }
    for (let t = p.t; t < stop; ) {
      if (t >= start) { const sp = spatial(p.x, p.y, p.z, t, 2.5, 0.7); put(snd(C4.beep), sec(t) + sp.delay, sp.gl, sp.gr); }
      t += (0.12 + 0.88 * Math.min(1, (T_END - t) / TICK / 32)) * TICK;
    }
    if (bomb.defuse != null && bomb.defuse >= start - 64 && bomb.defuse <= end) {
      const sp = spatial(p.x, p.y, p.z, bomb.defuse, 2.5);
      put(snd(C4.defuse), sec(bomb.defuse), sp.gl, sp.gr);
    }
    if (bomb.explode != null && bomb.explode >= start - 64 && bomb.explode <= end) {
      const sp = spatial(p.x, p.y, p.z, bomb.explode, 25, 1.2);
      for (const k of sp.m > FAR_M * 2 ? [C4.far] : C4.explode) put(snd(k), sec(bomb.explode) + sp.delay, sp.gl, sp.gr);
    }
    c4++;
  }

  // оружие в руках: доставание, перезарядка, затвор/помпа после выстрела; при смене оружия недоигранное обрывается
  const wl = (ev.weapon || []).filter(([, w]) => w && w !== "?");
  const changes = wl.filter(([, w], i) => i > 0 && w !== wl[i - 1][1]).map(([t]) => t);
  const heldAt = (t) => { let w = null; for (const [tt, x] of wl) { if (tt > t) break; w = x; } return w; };
  const nextChange = (t) => changes.find((c) => c > t) ?? Infinity;
  const inSegH = (t) => t >= start - 8 && t <= end;
  let hand = 0;
  const handPut = (k, at, until, g = 0.42) => {
    if (at * TICK + start >= until) return;
    put(snd(k), at, g, g); hand++;
  };
  for (const t of changes) {
    const h = handOf(heldAt(t));
    if (h && inSegH(t)) handPut(h.draw, sec(t), nextChange(t), 0.4);
  }
  for (const t of ev.reloads || []) {
    const h = handOf(heldAt(t));
    if (!h || !h.reload || t > end || t + 6 * TICK < start) continue;
    for (const [k, d] of h.reload) handPut(k, sec(t) + d, nextChange(t), 0.45);
  }
  for (const [t] of ev.fires || []) {
    const h = handOf(heldAt(t));
    if (!h || !inSegH(t)) continue;
    if (h.bolt) { handPut(h.bolt[0], sec(t) + 0.5, nextChange(t), 0.4); handPut(h.bolt[1], sec(t) + 0.72, nextChange(t), 0.4); }
    if (h.pump) h.pump.forEach((k, i) => handPut(k, sec(t) + 0.32 + i * 0.15, nextChange(t), 0.45));
  }

  // шаги: по пройденному пути на земле, быстрее STEP_SPEED; приземление после прыжка или падения
  const metaFile = path.join(dataDir, "meta.json");
  const meta = fs.existsSync(metaFile) ? JSON.parse(fs.readFileSync(metaFile, "utf8")) : {};
  const surf = STEPS[MAP_SURFACE[meta.map]] || STEPS.concrete;
  let steps = 0, si = 0;
  // rows: [{ t, x, y, z }] по тикам; z — высота ног (у камеры — глаз, разница не важна: смотрим только скорость)
  const walk = (rows, onStep, onLand) => {
    let dist = 0, air = 0, fall = 0;
    for (let i = 1; i < rows.length; i++) {
      const a = rows[i - 1], b = rows[i];
      const dt = (b.t - a.t) / TICK;
      if (dt <= 0 || dt > 0.1) { dist = 0; air = 0; fall = 0; continue; }
      const vz = (b.z - a.z) / dt, h = Math.hypot(b.x - a.x, b.y - a.y);
      // в воздухе: заметная вертикальная скорость несколько тиков подряд (присед — 18 юнитов, его не считаем)
      if (Math.abs(vz) > 60) { air++; if (vz < 0) fall += a.z - b.z; continue; }
      if (air >= 6 && fall > 30) { onLand(b, Math.min(1.3, 0.5 + fall / 120)); dist = STEP_EVERY * 0.5; }
      air = 0; fall = 0;
      if (b.duck > 0.5 || h / dt < STEP_SPEED) { dist = Math.min(dist, STEP_EVERY * 0.7); continue; }
      dist += h;
      if (dist >= STEP_EVERY) { dist -= STEP_EVERY; onStep(b); }
    }
  };
  const inSeg = (t) => t >= start - 8 && t <= end;
  const suit = SUIT[meta.team] || SUIT[2];
  walk(cam.map((c) => ({ t: c.tick, x: c.x, y: c.y, z: c.z, duck: 0 })), (b) => {
    if (!inSeg(b.t)) return;
    // свои шаги у самого микрофона: чуть разные по громкости и каналам, плюс шорох формы
    const g = 0.32 + 0.08 * ((si * 7) % 3) / 2, side = si % 2 ? 0.9 : 1;
    put(snd(surf.step[si % surf.step.length]), sec(b.t), g * side, g * (2 - side));
    put(snd(suit[si % suit.length]), sec(b.t) + 0.02, 0.16, 0.16);
    si++; steps++;
  }, (b, k) => { if (inSeg(b.t)) { put(snd(surf.land[si++ % surf.land.length]), sec(b.t), 0.5 * k, 0.5 * k); steps++; } });
  for (const p of players) {
    const rows = p.rows.filter((r) => r.alive);
    const hear = (b) => inSeg(b.t) && spatial(b.x, b.y, b.z + 8, b.t).m < STEP_HEAR_M;
    walk(rows, (b) => {
      if (!hear(b)) return;
      const sp = spatial(b.x, b.y, b.z + 8, b.t, 2.2, 0.45);
      put(snd(surf.step[si++ % surf.step.length]), sec(b.t) + sp.delay, sp.gl, sp.gr);
      steps++;
    }, (b, k) => {
      if (!hear(b)) return;
      const sp = spatial(b.x, b.y, b.z + 8, b.t, 3, 0.6);
      put(snd(surf.land[si++ % surf.land.length]), sec(b.t) + sp.delay, sp.gl * k, sp.gr * k);
      steps++;
    });
  }

  // пули рядом: свист мимо камеры и удары в стены и пол (из audio_space.json, его пишет scene.py до сведения звука)
  const auFile = path.join(dataDir, "audio_space.json");
  const au = fs.existsSync(auFile) ? JSON.parse(fs.readFileSync(auFile, "utf8")) : null;
  let whiz = 0, impacts = 0;
  for (const s of au?.shots || []) {
    if (s.t < start - 64 || s.t > end) continue;
    const [fx, fy, fz] = s.from, [tx, ty, tz] = s.to;
    const L = Math.hypot(tx - fx, ty - fy, tz - fz) || 1, ux = (tx - fx) / L, uy = (ty - fy) / L, uz = (tz - fz) / L;
    if (s.who !== "me") {
      const c = camAt(s.t), along = (c.x - fx) * ux + (c.y - fy) * uy + (c.z - fz) * uz;
      if (along > 0 && along < L) {
        const px = fx + ux * along, py = fy + uy * along, pz = fz + uz * along;
        const dm = Math.hypot(c.x - px, c.y - py, c.z - pz) * UNIT_M;
        // ближе 0.6 м — пуля попала в самого игрока, это не свист
        if (dm > 0.6 && dm < WHIZ_M) {
          const sp = spatial(px, py, pz, s.t, 1, 0.75);
          const g = Math.min(0.75, 0.9 / dm) / Math.max(sp.gl, sp.gr, 1e-6);
          const set = SUBSONIC.has(s.w) ? WHIZ.sub : WHIZ.crack;
          put(snd(set[whiz % set.length]), sec(s.t) + (along * UNIT_M) / BULLET_MS, sp.gl * g, sp.gr * g);
          whiz++;
        }
      }
    }
    if (s.hit) {
      const sp = spatial(tx, ty, tz, s.t, 1.6, 0.55);
      const set = s.body ? FLESH : IMPACT;
      if (sp.m < IMPACT_M) { put(snd(set[impacts % set.length]), sec(s.t) + (L * UNIT_M) / BULLET_MS + sp.delay, sp.gl, sp.gr); impacts++; }
    }
  }

  // эхо по месту: дальность до стен (8 направлений) и потолка вокруг камеры из audio_space.json.
  // Тесно или под крышей — короткий плотный ревер; стены в 8–40 м — отражения с задержкой по расстоянию; открыто — почти сухо
  const space = (au?.space || []).map(([t, ...d]) => {
    const hor = d.slice(0, 8).map((x) => (x == null ? 40 : x / 100)), up = d[8] == null ? null : d[8] / 100;
    const mean = hor.reduce((a, b) => a + b, 0) / 8;
    const close = Math.max(0, Math.min(1, (16 - mean) / 12));
    const roof = up != null && up < 8 ? 1 : 0;
    const far = hor.filter((x) => x >= 8 && x < 40);
    return {
      t, room: Math.min(1, 0.12 + 0.55 * close + 0.4 * roof),
      echo: (far.length / 8) * (1 - 0.6 * roof), delay: far.length ? (2 * far.reduce((a, b) => a + b, 0) / far.length) / 343 : 0.1,
    };
  });
  if (space.length) {
    // параметры на каждый сэмпл: линейно между замерами
    const param = (k) => {
      const out = new Float32Array(len);
      for (let i = 0; i < len; i++) {
        const tk = start + (i / RATE) * TICK;
        let j = 0; while (j < space.length - 2 && space[j + 1].t <= tk) j++;
        const a = space[j], b = space[Math.min(space.length - 1, j + 1)], u = b.t > a.t ? Math.max(0, Math.min(1, (tk - a.t) / (b.t - a.t))) : 0;
        out[i] = a[k] + (b[k] - a[k]) * u;
      }
      return out;
    };
    const room = param("room"), echo = param("echo"), delay = param("delay");
    const inL = Float32Array.from(L), inR = Float32Array.from(R);
    // ревер Шрёдера: 4 гребёнки с затуханием в петле и 2 фазовращателя, в правом канале чуть другие задержки
    const reverb = (src, ms, off) => {
      const combs = ms.map((m) => ({ b: new Float32Array(Math.round(((m + off) * RATE) / 1000)), i: 0, lp: 0 }));
      const aps = [5.0, 1.7].map((m) => ({ b: new Float32Array(Math.round(((m + off * 0.3) * RATE) / 1000)), i: 0 }));
      const out = new Float32Array(len);
      for (let n = 0; n < len; n++) {
        const t60 = 0.35 + 0.65 * room[n];
        let y = 0;
        for (const c of combs) {
          const v = c.b[c.i]; c.lp += 0.45 * (v - c.lp);
          c.b[c.i] = src[n] + c.lp * Math.pow(10, (-3 * c.b.length) / RATE / t60);
          c.i = (c.i + 1) % c.b.length; y += v;
        }
        y *= 0.25;
        for (const a of aps) { const v = a.b[a.i]; const w = y + 0.5 * v; a.b[a.i] = w; a.i = (a.i + 1) % a.b.length; y = v - 0.5 * w; }
        out[n] = y;
      }
      return out;
    };
    const mono = inL.map((x, i) => (x + inR[i]) * 0.5);
    const rl = reverb(mono, [29.7, 37.1, 41.1, 43.7], 0), rr = reverb(mono, [29.7, 37.1, 41.1, 43.7], 1.3);
    // отражение от дальних стен: линия задержки с плавно меняющейся длиной, глухое (без верхов), пара повторов
    const EB = new Float32Array(Math.round(0.35 * RATE)); let ei = 0, elp = 0, d0 = delay[0];
    for (let n = 0; n < len; n++) {
      d0 += 0.0005 * (delay[n] - d0);
      const dl = Math.min(EB.length - 2, Math.max(1, d0 * RATE));
      const rp = (ei - dl + EB.length) % EB.length, k0 = Math.floor(rp), fr = rp - k0;
      const v = EB[k0] * (1 - fr) + EB[(k0 + 1) % EB.length] * fr;
      elp += 0.25 * (v - elp);
      EB[ei] = mono[n] + 0.3 * elp; ei = (ei + 1) % EB.length;
      const e = elp * 0.45 * echo[n], w = 0.5 * room[n];
      L[n] += rl[n] * w + e; R[n] += rr[n] * w + e * 0.85;
    }
  }

  // микрофон нательной камеры: мягкий перегруз на громком
  const pcm = Buffer.alloc(len * 4);
  const drive = 1.6, norm = Math.tanh(drive);
  const sat = (x) => Math.round(Math.max(-1, Math.min(1, Math.tanh(x * drive) / norm)) * 32000);
  for (let i = 0; i < len; i++) {
    pcm.writeInt16LE(sat(L[i]), i * 4);
    pcm.writeInt16LE(sat(R[i]), i * 4 + 2);
  }
  const h = Buffer.alloc(44);
  h.write("RIFF", 0); h.writeUInt32LE(36 + pcm.length, 4); h.write("WAVE", 8);
  h.write("fmt ", 12); h.writeUInt32LE(16, 16); h.writeUInt16LE(1, 20); h.writeUInt16LE(2, 22);
  h.writeUInt32LE(RATE, 24); h.writeUInt32LE(RATE * 4, 28); h.writeUInt16LE(4, 32); h.writeUInt16LE(16, 34);
  h.write("data", 36); h.writeUInt32LE(pcm.length, 40);
  fs.writeFileSync(out, Buffer.concat([h, pcm]));
  process.stdout.write(JSON.stringify({ own, enemy, nades, c4, steps, hand, whiz, impacts, space: space.length, missing: [...cache].filter(([k, s]) => !s && !k.includes("@")).map(([k]) => k) }));
} catch (e) {
  process.stderr.write(String(e && e.message ? e.message : e));
  process.exit(1);
}
