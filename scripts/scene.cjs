// Все игроки на отрезке демки — для 3D-превью клипа (src/features/scene3d).
// argv: <demo> <startTick> <endTick> [<steamid>]
// stdout: JSON { step, start, offset, players: [{ id, name, team, f: [[x, y, z, pitch, yaw, alive, duck, hp], ...], w }], weapons }
// players[].z — его прицел так же, как zoom
// players[].w — оружие в руках этого игрока: [[номер кадра, имя], ...] со сменами (модели игроков в 3D)
// weapons — оружие в руках игрока steamid: [[номер кадра, имя], ...] со сменами
// kills — киллфид отрезка: [{ tick, a, an, at, v, vn, vt, w, hs, wb, smoke, blind, noscope, air, as, asn }]
// shots — выстрелы (без гранат и ножа): [[tick, steamid], ...]
// zoom — прицел игрока steamid: [[номер кадра, 0 | 1 | 2], ...] со сменами (0 — без зума)
// nades — разрывы гранат: [{ k: smoke|fire|flash|he, t: тик начала, e: тик конца, x, y, z }]
// С флагом --swarm <demo> <steamid> — путь игрока во всех раундах (окно «Рой», см. swarm()).
// С флагом --match <demo> — раунды матча для 3D всего матча (см. match()).
// С флагом --grenades вместо всего этого — полёт гранат: { nades: [{ k, id, p: [[tick, x, y, z], ...] }] }
// f[i] — состояние на тике start + i * step (null — игрока в этом тике нет).
// offset: game_time = tick / 64 + offset (время в XML mirv_campath — игровое).
const { parseTicks, parseEvent, parseEvents, parseGrenades } = require("@laihoe/demoparser2");

const STEP = 2;

// полёт гранат: parseGrenades читает всю демку (на большой — секунды), поэтому отдельным вызовом:
// превью открывается без него, траектории дорисовываются, когда придут
function flights(file, start, end) {
  const KIND = { CSmokeGrenadeProjectile: "smoke", CMolotovProjectile: "fire", CFlashbangProjectile: "flash", CHEGrenadeProjectile: "he", CDecoyProjectile: "decoy" };
  const rows = parseGrenades(file).filter((r) => KIND[r.grenade_type] && r.x != null && r.tick >= start - 64 * 4 && r.tick <= end && r.tick % STEP === 0);
  rows.sort((x, y) => x.tick - y.tick);
  const by = new Map(), all = [];
  for (const r of rows) {
    // id сущности переиспользуется: новая граната — после паузы больше секунды
    let n = by.get(r.grenade_entity_id);
    if (!n || n.p[n.p.length - 1][0] < r.tick - 64) { n = { k: KIND[r.grenade_type], p: [] }; by.set(r.grenade_entity_id, n); all.push(n); }
    n.p.push([r.tick, +r.x.toFixed(1), +r.y.toFixed(1), +r.z.toFixed(1)]);
  }
  // после приземления сущность ещё лежит (дым — до конца, HE — секунды): хвост без движения убираем
  for (const n of all) {
    let last = 0;
    for (let i = 1; i < n.p.length; i++) {
      const [, x, y, z] = n.p[i], [, px, py, pz] = n.p[i - 1];
      if (Math.abs(x - px) + Math.abs(y - py) + Math.abs(z - pz) > 0.5) last = i;
    }
    n.p.length = last + 1;
  }
  return { nades: all.filter((n) => n.p.length > 1) };
}

function clipData(file, a, b, me) {
  const start = Math.max(0, Math.floor(Number(a)));
  const end = Math.max(start, Math.floor(Number(b)));
  const ticks = [];
  for (let t = start; t <= end; t += STEP) ticks.push(t);
  const rows = parseTicks(file, ["X", "Y", "Z", "pitch", "yaw", "is_alive", "team_num", "duck_amount", "game_time", "active_weapon_name", "health", "is_scoped", "zoom_lvl"], ticks);
  const n = ticks.length;
  const byId = new Map();
  const held = new Array(n).fill(null);
  const zoomed = new Array(n).fill(0);
  let offset = null;
  for (const r of rows) {
    if (r.X == null || !r.steamid || String(r.steamid) === "0") continue;
    const id = String(r.steamid);
    if (!byId.has(id)) byId.set(id, { id, name: r.name || "", team: r.team_num, f: new Array(n).fill(null), w: [], z: [] });
    const p = byId.get(id);
    const i = Math.round((r.tick - start) / STEP);
    if (i < 0 || i >= n) continue;
    if (r.active_weapon_name) p.w.push([i, r.active_weapon_name]);
    p.z.push([i, r.is_scoped ? Math.max(1, Math.min(2, r.zoom_lvl || 1)) : 0]);
    if (me && id === String(me)) {
      if (r.active_weapon_name) held[i] = r.active_weapon_name;
      zoomed[i] = r.is_scoped ? Math.max(1, Math.min(2, r.zoom_lvl || 1)) : 0;
    }
    if (r.team_num === 2 || r.team_num === 3) p.team = r.team_num;
    p.f[i] = [+r.X.toFixed(1), +r.Y.toFixed(1), +r.Z.toFixed(1), +(r.pitch ?? 0).toFixed(2), +(r.yaw ?? 0).toFixed(2), r.is_alive ? 1 : 0, +(r.duck_amount || 0).toFixed(2), r.health ?? null];
    if (offset == null && r.game_time != null && r.tick % 64 === 0) offset = Math.round((r.game_time - r.tick / 64) * 64) / 64;
  }
  if (offset == null) {
    const r = rows.find((x) => x.game_time != null);
    offset = r ? Math.round((r.game_time - r.tick / 64) * 64) / 64 : 0;
  }
  const players = [...byId.values()].filter((p) => p.team === 2 || p.team === 3);
  // оружие игроков — только смены
  for (const p of players) {
    p.w.sort((x, y) => x[0] - y[0]);
    p.w = p.w.filter((x, k) => k === 0 || x[1] !== p.w[k - 1][1]);
    p.z.sort((x, y) => x[0] - y[0]);
    p.z = p.z.filter((x, k) => k === 0 || x[1] !== p.z[k - 1][1]);
  }
  const weapons = [];
  let cur = null;
  held.forEach((w, i) => { if (w && w !== cur) { weapons.push([i, w]); cur = w; } });
  const zoom = [];
  zoomed.forEach((z, i) => { if (i === 0 || z !== zoomed[i - 1]) zoom.push([i, z]); });
  const inRange = (r) => r.tick >= start && r.tick <= end;
  // разрывы гранат; дым висит ~18 с, поэтому берём и брошенные до начала клипа
  const ev = parseEvents(file, ["smokegrenade_detonate", "smokegrenade_expired", "inferno_startburn", "inferno_expire", "flashbang_detonate", "hegrenade_detonate"]);
  const KIND = { smokegrenade_detonate: "smoke", inferno_startburn: "fire", flashbang_detonate: "flash", hegrenade_detonate: "he" };
  const LEN = { smoke: 64 * 18, fire: 64 * 7, flash: 20, he: 26 };
  const nades = [];
  for (const r of ev) {
    const k = KIND[r.event_name];
    if (!k || r.x == null) continue;
    // конец — ближайшее «погасло» той же сущности после начала
    const stop = k === "smoke" ? "smokegrenade_expired" : k === "fire" ? "inferno_expire" : null;
    const x = stop && ev.find((q) => q.event_name === stop && q.entityid === r.entityid && q.tick >= r.tick);
    const e = Math.min(x ? x.tick : r.tick + LEN[k], r.tick + 64 * 25);
    if (e < start || r.tick > end) continue;
    nades.push({ k, t: r.tick, e, x: +r.x.toFixed(1), y: +r.y.toFixed(1), z: +r.z.toFixed(1) });
  }
  const kills = parseEvent(file, "player_death", [], []).filter(inRange).map((k) => ({
    tick: k.tick, a: k.attacker_steamid ? String(k.attacker_steamid) : null, an: k.attacker_name || "", at: k.attacker_team_num ?? null,
    v: String(k.user_steamid), vn: k.user_name || "", vt: k.user_team_num ?? null, w: k.weapon || "",
    hs: !!k.headshot, wb: Number(k.penetrated) > 0, smoke: !!k.thrusmoke, blind: !!k.attackerblind, noscope: !!k.noscope, air: !!k.attackerinair,
    as: k.assister_steamid ? String(k.assister_steamid) : null, asn: k.assister_name || "", flash: !!k.assistedflash,
  }));
  const NOT_GUN = /knife|bayonet|grenade|flashbang|molotov|incgrenade|decoy|smoke|c4|healthshot|taser/;
  const shots = parseEvent(file, "weapon_fire", [], []).filter((r) => inRange(r) && !NOT_GUN.test(r.weapon || ""))
    .map((r) => [r.tick, String(r.user_steamid)]);
  return { step: STEP, start, offset, players, weapons, kills, shots, zoom, nades };
}

// Весь матч: { rounds: [{ n, start, live, end, winner }], snaps: [{ tick, score: { 2, 3 }, names: { 2, 3 }, p: { id: [team, k, d, a, dmg, money, name] } }] }
// start — конец прошлого раунда (видно закупку), live — конец фризтайма, end — конец раунда.
// snaps — снимок счёта и таблицы на live каждого раунда и в конце матча (rounds.length + 1 штук).
function match(file) {
  const evTicks = (name, extra = []) => { try { return parseEvent(file, name, [], extra); } catch { return []; } };
  const fe = new Map();
  for (const e of evTicks("round_freeze_end", ["total_rounds_played"])) fe.set((e.total_rounds_played ?? 0) + 1, e.tick);
  const list = [...fe.entries()].sort((a, b) => a[0] - b[0]);
  const ends = evTicks("round_end").filter((e) => e.winner === "CT" || e.winner === "T" || e.winner === 2 || e.winner === 3).sort((a, b) => a.tick - b.tick);
  const deaths = evTicks("player_death");
  const lastTick = Math.max(0, ...evTicks("cs_win_panel_match").map((e) => e.tick), ...ends.map((e) => e.tick), ...deaths.map((d) => d.tick));
  const rounds = [];
  let prevEnd = 0;
  list.forEach(([n, live], i) => {
    const next = i + 1 < list.length ? list[i + 1][1] : lastTick + 64 * 6;
    const e = ends.find((x) => x.tick > live && x.tick < next);
    // разминка и перезапуски дают «раунды» без конца — пропускаем, если дальше есть настоящий с тем же номером
    const end = e ? e.tick : Math.min(next - 1, lastTick + 64 * 3);
    const w = e ? (e.winner === "CT" || e.winner === 3 ? 3 : 2) : null;
    rounds.push({ n, start: Math.max(prevEnd, live - 64 * 20), live, end: Math.min(end + 64 * 4, next - 1), winner: w });
    prevEnd = end + 64 * 4;
  });
  const snapTicks = [...rounds.map((r) => r.live), lastTick];
  const rows = parseTicks(file, ["team_num", "team_rounds_total", "team_clan_name", "kills_total", "deaths_total", "assists_total", "damage_total", "balance", "name"], snapTicks);
  const snaps = snapTicks.map((t) => ({ tick: t, score: { 2: 0, 3: 0 }, names: { 2: "", 3: "" }, p: {} }));
  const at = new Map(snapTicks.map((t, i) => [t, snaps[i]]));
  for (const r of rows) {
    const s = at.get(r.tick);
    if (!s || (r.team_num !== 2 && r.team_num !== 3) || !r.steamid || String(r.steamid) === "0") continue;
    s.score[r.team_num] = r.team_rounds_total ?? 0;
    if (r.team_clan_name) s.names[r.team_num] = String(r.team_clan_name);
    s.p[String(r.steamid)] = [r.team_num, r.kills_total ?? 0, r.deaths_total ?? 0, r.assists_total ?? 0, r.damage_total ?? 0, r.balance ?? 0, r.name || ""];
  }
  return { rounds, snaps };
}

// «Рой»: путь игрока steamid во всех раундах матча, время — от конца фризтайма.
// { step, rounds: [{ r, side, win, len, p: [[x, y, z], ...], died, killer, kills: [{ t, x, y, z, hs, vn }] }] }
// p[i] — позиция на секунде i * step / 64 раунда; путь кончается смертью или концом раунда.
// died — секунда смерти (null — дожил), win — true / false / null (не понять), len — длина раунда в секундах.
const SWARM_STEP = 8;
function swarm(file, me) {
  me = String(me);
  const starts = new Map();
  for (const e of parseEvent(file, "round_freeze_end", [], ["total_rounds_played"])) starts.set(e.total_rounds_played + 1, e.tick);
  const list = [...starts.entries()].sort((a, b) => a[0] - b[0]);
  if (!list.length) return { step: SWARM_STEP, rounds: [] };
  const evTicks = (name) => { try { return parseEvent(file, name, [], []).map((e) => e.tick).sort((a, b) => a - b); } catch { return []; } };
  const roundEnds = evTicks("round_end"), official = evTicks("round_officially_ended"), panel = evTicks("cs_win_panel_match");
  const deaths = parseEvent(file, "player_death", ["X", "Y", "Z", "team_num"], []);
  const lastTick = Math.max(0, ...panel, ...official, ...deaths.map((d) => d.tick));
  const bounds = list.map(([r, start], i) => {
    const next = i + 1 < list.length ? list[i + 1][1] : lastTick + 1;
    const end = roundEnds.find((t) => t > start && t < next) ?? official.find((t) => t > start && t < next) ?? next - 1;
    return { r, start, end: Math.max(start + SWARM_STEP, end) };
  });
  // счёт команд в начале каждого раунда и в конце матча: чей вырос — тот раунд и выиграл
  const snapTicks = [...bounds.map((b) => b.start), lastTick];
  const score = new Map(); // tick → { mine, other, side }
  for (const s of parseTicks(file, ["team_num", "team_rounds_total"], snapTicks)) {
    if (s.team_num !== 2 && s.team_num !== 3) continue;
    const at = score.get(s.tick) || {};
    if (String(s.steamid) === me) { at.mine = s.team_rounds_total ?? 0; at.side = s.team_num; }
    else at[`t${s.team_num}`] = s.team_rounds_total ?? 0;
    score.set(s.tick, at);
  }
  const enemyScore = (at) => (at && at.side ? at[`t${at.side === 2 ? 3 : 2}`] : undefined);
  const ticks = [];
  for (const b of bounds) for (let t = b.start; t <= b.end; t += SWARM_STEP) ticks.push(t);
  let rows = parseTicks(file, ["X", "Y", "Z", "is_alive", "team_num"], ticks, [me]);
  if (!rows.length) rows = parseTicks(file, ["X", "Y", "Z", "is_alive", "team_num"], ticks);
  const pos = new Map();
  for (const r of rows) if (String(r.steamid) === me && r.X != null) pos.set(r.tick, r);
  const rounds = [];
  bounds.forEach((b, i) => {
    const death = deaths.find((d) => String(d.user_steamid) === me && d.tick >= b.start && d.tick <= b.end);
    const stop = death ? death.tick : b.end;
    const p = [];
    let side = score.get(b.start)?.side ?? null;
    for (let t = b.start; t <= stop + SWARM_STEP - 1; t += SWARM_STEP) {
      const r = pos.get(t);
      if (!r) { if (p.length) p.push(p[p.length - 1]); continue; }
      if (!r.is_alive && p.length) break;
      if (r.team_num === 2 || r.team_num === 3) side ??= r.team_num;
      p.push([+r.X.toFixed(0), +r.Y.toFixed(0), +r.Z.toFixed(0)]);
    }
    if (p.length < 2 || !side) return;
    const a = score.get(b.start), z = score.get(i + 1 < bounds.length ? bounds[i + 1].start : lastTick);
    let win = null;
    if (a?.mine != null && z?.mine != null && z.mine > a.mine) win = true;
    else if (enemyScore(a) != null && enemyScore(z) != null && enemyScore(z) > enemyScore(a)) win = false;
    const kills = deaths.filter((d) => String(d.attacker_steamid) === me && String(d.user_steamid) !== me && d.tick >= b.start && d.tick <= b.end
      && d.user_team_num !== d.attacker_team_num && d.user_X != null)
      .map((d) => ({ t: +((d.tick - b.start) / 64).toFixed(2), x: +d.user_X.toFixed(0), y: +d.user_Y.toFixed(0), z: +d.user_Z.toFixed(0), hs: !!d.headshot, vn: d.user_name || "" }));
    rounds.push({
      r: b.r, side, win, len: +((b.end - b.start) / 64).toFixed(2), p,
      died: death ? +((death.tick - b.start) / 64).toFixed(2) : null,
      killer: death ? death.attacker_name || "" : null, weapon: death ? death.weapon || "" : null, kills,
    });
  });
  return { step: SWARM_STEP, rounds };
}

try {
  const args = process.argv.slice(2);
  const out = args[0] === "--grenades"
    ? flights(args[1], Math.floor(Number(args[2])), Math.floor(Number(args[3])))
    : args[0] === "--swarm" ? swarm(args[1], args[2])
    : args[0] === "--match" ? match(args[1])
    : clipData(...args);
  process.stdout.write(JSON.stringify(out));
} catch (e) {
  process.stderr.write(String(e && e.message ? e.message : e));
  process.exit(1);
}
