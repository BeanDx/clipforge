// Данные отрезка демки для рендера «Бодикам» в Unreal Engine (проект CS2Cine, Scripts/scene.py).
// argv: <demo> <steamid> <startTick> <endTick> <outDir>
// Пишет в outDir:
//   cam.json       — [{ tick, x, y, z, pitch, yaw }] глаза игрока на каждом тике
//   players.json   — [{ name, rows: [{ t, x, y, z, yaw, pitch, alive, duck, w }], fires: [tick] }] — соперники
//   vm_events.json — { weapon: [[tick, имя]], fires: [[tick, weapon_xxx]], reloads: [tick] } — руки игрока
//   smokes.json    — [{ id, t0, t1, x, y, z }] — дым, который висит на отрезке
//   nades.json     — [{ k: he|flash|smoke|molotov|incgrenade|decoy, p: [[tick, x, y, z]], det, x, y, z, end }] — полёт и разрыв
//   bomb.json      — { plant: { t, x, y, z, yaw } | null, begin: [tick], explode: tick | null, defuse: tick | null }
//   blind.json     — [[tick, секунд]] — когда игрока ослепила флешка
//   meta.json      — { map, team } — карта и команда игрока (2 = T, 3 = CT)
// stdout: JSON { map, ticks, weapons: { имя: тиков }, enemies, smokes, fires }
const fs = require("fs");
const path = require("path");
const { parseTicks, parseEvent, parseEvents, parseHeader, parseGrenades } = require("@laihoe/demoparser2");

// камера и игроки берутся с запасом: scene.py сглаживает движение и смотрит на соседние тики
const PAD_BEFORE = 96, PAD_AFTER = 64;

try {
  const [file, me, a, b, outDir] = process.argv.slice(2);
  const start = Math.max(0, Math.floor(Number(a))), end = Math.max(start + 1, Math.floor(Number(b)));
  const from = Math.max(0, start - PAD_BEFORE), to = end + PAD_AFTER;
  fs.mkdirSync(outDir, { recursive: true });
  let map = "";
  try { map = parseHeader(file).map_name || ""; } catch { /* старый формат */ }

  const ticks = [];
  for (let t = from; t <= to; t++) ticks.push(t);
  const rows = parseTicks(file, ["X", "Y", "Z", "pitch", "yaw", "is_alive", "team_num", "duck_amount", "active_weapon_name", "is_scoped", "zoom_lvl"], ticks);
  const byId = new Map();
  for (const r of rows) {
    if (r.X == null || !r.steamid || String(r.steamid) === "0") continue;
    const id = String(r.steamid);
    if (!byId.has(id)) byId.set(id, { id, name: r.name || id, team: 0, rows: [] });
    const p = byId.get(id);
    if (r.team_num === 2 || r.team_num === 3) p.team = r.team_num;
    p.rows.push(r);
  }
  const mine = byId.get(String(me));
  if (!mine || !mine.rows.length) throw new Error("игрока нет в демке на этом отрезке");
  mine.rows.sort((x, y) => x.tick - y.tick);

  // глаза: позиция ног + 64 (стоя) / 46 (присед), как в игре
  // zfov — угол зума снайперского прицела в единицах CS2 (fov 90 = без зума), 0 — не в прицеле:
  // первый зум у всех 40, второй у AWP 10, у SSG 08 / SCAR-20 / G3SG1 15
  const SNIPER = { "AWP": [40, 10], "SSG 08": [40, 15], "SCAR-20": [40, 15], "G3SG1": [40, 15] };
  const zfov = (r) => {
    const z = SNIPER[r.active_weapon_name];
    if (!z || !r.is_scoped) return 0;
    return (r.zoom_lvl || 1) >= 2 ? z[1] : z[0];
  };
  const cam = mine.rows.map((r) => ({
    tick: r.tick, x: r.X, y: r.Y, z: r.Z + 64 - 18 * (r.duck_amount || 0), pitch: r.pitch ?? 0, yaw: r.yaw ?? 0, zfov: zfov(r),
  }));
  // отрезки в прицеле [тик начала, тик конца] — приложение кладёт на них маску прицела при сборке видео
  const scope = [];
  for (const c of cam) {
    const last = scope[scope.length - 1];
    if (c.zfov) { if (last && last[1] === c.tick - 1) last[1] = c.tick; else scope.push([c.tick, c.tick]); }
  }

  const inRange = (t) => t >= from && t <= to;
  const NOT_GUN = /knife|bayonet|grenade|flashbang|molotov|incgrenade|decoy|smoke|c4|healthshot|taser/;
  const fireEv = parseEvent(file, "weapon_fire", [], []).filter((e) => inRange(e.tick) && !NOT_GUN.test(e.weapon || ""));
  const myFires = fireEv.filter((e) => String(e.user_steamid) === String(me)).map((e) => [e.tick, e.weapon || ""]);
  let reloads = [];
  try { reloads = parseEvent(file, "weapon_reload", [], []).filter((e) => inRange(e.tick) && String(e.user_steamid) === String(me)).map((e) => e.tick); } catch { /* нет события */ }
  const weapon = mine.rows.map((r) => [r.tick, r.active_weapon_name || ""]);
  // броски гранат игрока (клип броска) и начало установки бомбы (клип установки)
  const NADE = /grenade|flashbang|molotov|incgrenade|decoy/;
  const myThrows = parseEvent(file, "weapon_fire", [], []).filter((e) => inRange(e.tick) && String(e.user_steamid) === String(me) && NADE.test(e.weapon || ""))
    .map((e) => [e.tick, e.weapon]);
  const safeEv = (n, props = []) => { try { return parseEvent(file, n, props, []); } catch { return []; } };
  const plants = safeEv("bomb_beginplant").filter((e) => inRange(e.tick) && String(e.user_steamid) === String(me)).map((e) => e.tick);

  // соперники: их видно в кадре, у них анимации бега и вспышки выстрелов
  const enemies = [...byId.values()].filter((p) => p.id !== String(me) && p.team && p.team !== mine.team);
  const players = enemies.map((p) => ({
    name: p.name,
    rows: p.rows.sort((x, y) => x.tick - y.tick).map((r) => ({
      t: r.tick, x: r.X, y: r.Y, z: r.Z, yaw: r.yaw ?? 0, pitch: r.pitch ?? 0, alive: !!r.is_alive, duck: r.duck_amount || 0, w: r.active_weapon_name || "",
    })),
    fires: fireEv.filter((e) => String(e.user_steamid) === p.id).map((e) => e.tick),
  }));

  // дым: от разрыва до «погас» той же сущности (без события — ~18 с)
  const ev = parseEvents(file, ["smokegrenade_detonate", "smokegrenade_expired"]);
  const smokes = [];
  for (const r of ev) {
    if (r.event_name !== "smokegrenade_detonate" || r.x == null) continue;
    const x = ev.find((q) => q.event_name === "smokegrenade_expired" && q.entityid === r.entityid && q.tick >= r.tick);
    const t1 = Math.min(x ? x.tick : r.tick + 64 * 18, r.tick + 64 * 25);
    if (t1 < start || r.tick > end) continue;
    smokes.push({ id: r.entityid, t0: r.tick, t1, x: r.x, y: r.y, z: r.z });
  }

  // гранаты: полёт (parseGrenades, каждые 2 тика) + разрыв. Molotov и Incendiary — один класс снаряда,
  // различаем по тому, что бросивший кидал последним
  const KIND = { CSmokeGrenadeProjectile: "smoke", CMolotovProjectile: "molotov", CFlashbangProjectile: "flash", CHEGrenadeProjectile: "he", CDecoyProjectile: "decoy" };
  const allThrows = safeEv("weapon_fire").filter((e) => /molotov|incgrenade/.test(e.weapon || ""));
  const gr = parseGrenades(file).filter((r) => KIND[r.grenade_type] && r.x != null && r.tick >= from - 64 * 25 && r.tick <= to && r.tick % 2 === 0);
  gr.sort((x, y) => x.tick - y.tick);
  const byEnt = new Map(), nades = [];
  for (const r of gr) {
    let n = byEnt.get(r.grenade_entity_id);
    if (!n || n.p[n.p.length - 1][0] < r.tick - 64) {
      let k = KIND[r.grenade_type];
      if (k === "molotov") {
        const t = allThrows.filter((e) => String(e.user_steamid) === String(r.steamid) && e.tick <= r.tick).pop();
        if (t && /incgrenade/.test(t.weapon)) k = "incgrenade";
      }
      n = { k, ent: r.grenade_entity_id, p: [] }; byEnt.set(r.grenade_entity_id, n); nades.push(n);
    }
    n.p.push([r.tick, +r.x.toFixed(1), +r.y.toFixed(1), +r.z.toFixed(1)]);
  }
  // разрыв: событие той же сущности после начала полёта; дым и огонь висят до «погасло»
  const det = parseEvents(file, ["hegrenade_detonate", "flashbang_detonate", "smokegrenade_detonate", "smokegrenade_expired", "inferno_startburn", "inferno_expire", "decoy_started", "decoy_detonate"]);
  const DET = { he: "hegrenade_detonate", flash: "flashbang_detonate", smoke: "smokegrenade_detonate", molotov: "inferno_startburn", incgrenade: "inferno_startburn", decoy: "decoy_started" };
  const STOP = { smoke: "smokegrenade_expired", molotov: "inferno_expire", incgrenade: "inferno_expire", decoy: "decoy_detonate" };
  for (const n of nades) {
    const t0 = n.p[0][0];
    // у огня entityid события — не снаряда, а пожара: ищем по месту и времени
    const near = (q) => q.x != null && Math.hypot(q.x - n.p[n.p.length - 1][1], q.y - n.p[n.p.length - 1][2]) < 400;
    const d = det.find((q) => q.event_name === DET[n.k] && q.tick >= t0 - 128 && q.tick <= t0 + 64 * 25 && (q.entityid === n.ent || near(q)));
    if (d) {
      n.det = d.tick; n.x = +d.x.toFixed(1); n.y = +d.y.toFixed(1); n.z = +d.z.toFixed(1);
      const st = STOP[n.k] && det.find((q) => q.event_name === STOP[n.k] && q.tick >= d.tick && (q.entityid === d.entityid || (q.x === d.x && q.y === d.y)));
      n.end = st ? st.tick : d.tick + (n.k === "smoke" ? 64 * 18 : n.k.endsWith("grenade") || n.k === "molotov" ? 64 * 7 : 32);
      // снаряд исчезает в момент разрыва (дым и декой остаются лежать)
      if (!["smoke", "decoy"].includes(n.k)) n.p = n.p.filter(([t]) => t <= d.tick);
    }
    delete n.ent;
  }
  const nadesIn = nades.filter((n) => n.p.length > 1 && Math.max(n.end || 0, n.p[n.p.length - 1][0]) >= from && n.p[0][0] <= to);

  // бомба: место установки = ноги того, кто ставил, на тике установки
  const planted = safeEv("bomb_planted", ["X", "Y", "Z", "yaw"]).filter((e) => e.tick <= to).pop() || null;
  const roundStart = Math.max(0, ...safeEv("round_freeze_end").map((e) => e.tick).filter((t) => t <= start));
  const plantOk = planted && planted.tick >= roundStart;
  const after = (n) => (plantOk ? safeEv(n).find((e) => e.tick >= planted.tick && e.tick <= planted.tick + 64 * 60) : null);
  const bomb = {
    plant: plantOk ? { t: planted.tick, x: planted.user_X, y: planted.user_Y, z: planted.user_Z, yaw: planted.user_yaw ?? 0 } : null,
    begin: plants,
    explode: after("bomb_exploded")?.tick ?? null,
    defuse: after("bomb_defused")?.tick ?? null,
  };
  const blind = safeEv("player_blind").filter((e) => inRange(e.tick) && String(e.user_steamid) === String(me) && e.blind_duration > 0.1)
    .map((e) => [e.tick, +e.blind_duration.toFixed(2)]);

  fs.writeFileSync(path.join(outDir, "nades.json"), JSON.stringify(nadesIn));
  fs.writeFileSync(path.join(outDir, "bomb.json"), JSON.stringify(bomb));
  fs.writeFileSync(path.join(outDir, "blind.json"), JSON.stringify(blind));
  fs.writeFileSync(path.join(outDir, "cam.json"), JSON.stringify(cam));
  fs.writeFileSync(path.join(outDir, "scope.json"), JSON.stringify(scope));
  fs.writeFileSync(path.join(outDir, "players.json"), JSON.stringify(players));
  fs.writeFileSync(path.join(outDir, "vm_events.json"), JSON.stringify({ weapon, fires: myFires, reloads, throws: myThrows, plants }));
  fs.writeFileSync(path.join(outDir, "smokes.json"), JSON.stringify(smokes));
  // карта и команда игрока — для звука шагов (поверхность карты, шорох формы T/CT)
  fs.writeFileSync(path.join(outDir, "meta.json"), JSON.stringify({ map, team: mine.team }));

  // сколько тиков игрок держал каждое оружие внутри самого отрезка — модель в руках пока только AK-47
  const weapons = {};
  for (const r of mine.rows) if (r.tick >= start && r.tick <= end) { const w = r.active_weapon_name || "?"; weapons[w] = (weapons[w] || 0) + 1; }
  process.stdout.write(JSON.stringify({
    map, ticks: end - start, weapons, enemies: players.length, smokes: smokes.length, nades: nadesIn.length, bomb: !!bomb.plant,
    fires: myFires.filter(([t]) => t >= start && t <= end).length,
  }));
} catch (e) {
  process.stderr.write(String(e && e.message ? e.message : e));
  process.exit(1);
}
