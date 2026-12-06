// План сборки viewmodel всех пушек CS2: модель + клипы idle/draw/shoot/reload из списка файлов pak01.
// node weapons_plan.cjs <vpk_list.txt> > weapons_plan.json
// Каждая запись: key (имя модели в UE: vm_<key>), demo (названия оружия в демке), class (для запасной модели), model, clips.
const fs = require("fs");
const files = fs.readFileSync(process.argv[2], "utf8").split(/\r?\n/).map((l) => l.split(" ")[0]).filter(Boolean);
// key, папка модели, файл модели, папка клипов, имена в демке, класс
const W = [
  ["glock18", "glock18", "weapon_pist_glock18", "pistol/pistol_glock18", ["Glock-18"], "pistol"],
  ["hkp2000", "hkp2000", "weapon_pist_hkp2000", "pistol/pistol_hkp2000", ["P2000"], "pistol"],
  ["usp_silencer", "usp_silencer", "weapon_pist_usp_silencer", "pistol/_default_pistol", ["USP-S"], "pistol"],
  ["p250", "p250", "weapon_pist_p250", "pistol/pistol_p250", ["P250"], "pistol"],
  ["fiveseven", "fiveseven", "weapon_pist_fiveseven", "pistol/pistol_fiveseven", ["Five-SeveN"], "pistol"],
  ["tec9", "tec9", "weapon_pist_tec9", "pistol/pistol_tec9", ["Tec-9"], "pistol"],
  ["cz75a", "cz75a", "weapon_pist_cz75a", "pistol/pistol_cz75a", ["CZ75-Auto"], "pistol"],
  ["revolver", "revolver", "weapon_pist_revolver", "pistol/pistol_revolver", ["R8 Revolver"], "pistol"],
  ["m4a4", "m4a4", "weapon_rif_m4a4", "rifle/rifle_m4a4", ["M4A4"], "rifle"],
  ["m4a1_silencer", "m4a1_silencer", "weapon_rif_m4a1_silencer", "rifle/_default_rifle", ["M4A1-S"], "rifle"],
  ["famas", "famas", "weapon_rif_famas", "rifle/rifle_famas", ["FAMAS"], "rifle"],
  ["galilar", "galilar", "weapon_rif_galilar", "rifle/rifle_galilar", ["Galil AR"], "rifle"],
  ["aug", "aug", "weapon_rif_aug", "rifle/rifle_aug", ["AUG"], "rifle"],
  ["sg556", "sg556", "weapon_rif_sg556", "rifle/rifle_sg556", ["SG 553"], "rifle"],
  ["awp", "awp", "weapon_snip_awp", "rifle/rifle_awp", ["AWP"], "rifle"],
  ["ssg08", "ssg08", "weapon_snip_ssg08", "rifle/rifle_ssg08", ["SSG 08"], "rifle"],
  ["scar20", "scar20", "weapon_snip_scar20", "rifle/rifle_scar20", ["SCAR-20"], "rifle"],
  ["g3sg1", "g3sg1", "weapon_snip_g3sg1", "rifle/rifle_g3sg1", ["G3SG1"], "rifle"],
  ["mac10", "mac10", "weapon_smg_mac10", "rifle/rifle_mac10", ["MAC-10"], "rifle"],
  ["mp9", "mp9", "weapon_smg_mp9", "rifle/rifle_mp9", ["MP9"], "rifle"],
  ["mp7", "mp7", "weapon_smg_mp7", "rifle/rifle_mp7", ["MP7"], "rifle"],
  ["mp5sd", "mp5sd", "weapon_smg_mp5sd", "rifle/rifle_mp5sd", ["MP5-SD"], "rifle"],
  ["ump45", "ump45", "weapon_smg_ump45", "rifle/rifle_ump45", ["UMP-45"], "rifle"],
  ["p90", "p90", "weapon_smg_p90", "rifle/rifle_p90", ["P90"], "rifle"],
  ["bizon", "bizon", "weapon_smg_bizon", "rifle/rifle_bizon", ["PP-Bizon"], "rifle"],
  ["nova", "nova", "weapon_shot_nova", "rifle/rifle_nova", ["Nova"], "rifle"],
  ["xm1014", "xm1014", "weapon_shot_xm1014", "rifle/rifle_xm1014", ["XM1014"], "rifle"],
  ["sawedoff", "sawedoff", "weapon_shot_sawedoff", "rifle/rifle_sawedoff", ["Sawed-Off"], "rifle"],
  ["mag7", "mag7", "weapon_shot_mag7", "rifle/rifle_mag7", ["MAG-7"], "rifle"],
  ["m249", "m249", "weapon_mach_m249", "rifle/rifle_m249", ["M249"], "rifle"],
  ["negev", "negev", "weapon_mach_negev", "rifle/rifle_negev", ["Negev"], "rifle"],
];
// гранаты и C4: вместо выстрела — бросок (установка бомбы), вместо перезарядки — выдернуть чеку
const NADES = [
  ["hegrenade", "grenade/hegrenade", "weapon_hegrenade", "grenade/grenade_hegrenade", ["High Explosive Grenade", "HE Grenade"]],
  ["flashbang", "grenade/flashbang", "weapon_flashbang", "grenade/grenade_flashbang", ["Flashbang"]],
  ["smokegrenade", "grenade/smokegrenade", "weapon_smokegrenade", "grenade/grenade_smokegrenade", ["Smoke Grenade"]],
  ["molotov", "grenade/molotov", "weapon_molotov", "grenade/grenade_molotov", ["Molotov"]],
  ["incgrenade", "grenade/incendiary", "weapon_incendiarygrenade", "grenade/grenade_incendiary", ["Incendiary Grenade"]],
  ["decoy", "grenade/decoy", "weapon_decoy", "grenade/_default_grenade", ["Decoy Grenade"]],
  ["c4", "c4", "weapon_c4", "equipment/c4", ["C4 Explosive", "C4"]],
];
const plan = [], skipped = [];
// AK, Deagle и нож — первыми и вручную: у ножа нет перезарядки, у AK и Deagle клипы не по общему шаблону
const BASE = [
  ["ak47", ["AK-47"], "rifle", "weapons/models/ak47/weapon_rif_ak47.vmdl_c", "rifle/rifle_ak", { idle: "idle_ak", draw: "draw_ak", shoot: "shoot1_ak", reload: "reload_ak" }],
  ["deagle", ["Desert Eagle"], "pistol", "weapons/models/deagle/weapon_pist_deagle.vmdl_c", "pistol/pistol_deagle", { idle: "idle_deagle", draw: "draw_deagle", shoot: "shoot1_deagle", reload: "reload_deagle" }],
  ["knife", [], "knife", "weapons/models/knife/knife_default_ct/weapon_knife_default_ct.vmdl_c", "knife/_default_knife", { idle: "idle_knife", draw: "draw_knife", shoot: "light_miss1_knife", reload: null }],
];
for (const [key, demo, cls, model, cdir, clips] of BASE)
  plan.push({ key, demo, cls, model, clips, paths: Object.fromEntries(Object.entries(clips).filter(([, c]) => c).map(([k, c]) => [k, `animation/anims/viewmodel/${cdir}/${c}.vnmclip_c`])) });
for (const [key, mdir, mfile, cdir, demo, cls] of W) {
  const model = `weapons/models/${mdir}/${mfile}.vmdl_c`;
  const pre = `animation/anims/viewmodel/${cdir}/`;
  const names = files.filter((f) => f.startsWith(pre) && f.endsWith(".vnmclip_c") && !f.includes("+")).map((f) => f.slice(pre.length, -".vnmclip_c".length));
  // основной клип каждого вида: <вид>_<суффикс> без уточнений (slide_back, empty, silent, from_activity...)
  const pick = (kind, alts = []) => {
    for (const k of [kind, ...alts]) {
      const c = names.filter((n) => new RegExp(`^${k}_[a-z0-9]+$`).test(n));
      if (c.length) return c.sort((a, b) => a.length - b.length)[0];
    }
    return null;
  };
  const clips = { idle: pick("idle", ["idle1"]), draw: key === "usp_silencer" ? "draw_silenced_pistol" : pick("draw"), shoot: pick("shoot1", ["shoot"]), reload: pick("reload") };
  if (!files.includes(model) || Object.values(clips).some((c) => !c || !names.includes(c))) { skipped.push({ key, model: files.includes(model), clips, names }); continue; }
  plan.push({ key, demo, cls, model, clips, paths: Object.fromEntries(Object.entries(clips).map(([k, c]) => [k, pre + c + ".vnmclip_c"])) });
}
for (const [key, mdir, mfile, cdir, demo] of NADES) {
  const model = `weapons/models/${mdir}/${mfile}.vmdl_c`;
  const pre = `animation/anims/viewmodel/${cdir}/`;
  const names = files.filter((f) => f.startsWith(pre) && f.endsWith(".vnmclip_c")).map((f) => f.slice(pre.length, -".vnmclip_c".length));
  const one = (k) => names.find((n) => new RegExp(`^${k}_[a-z0-9]+$`).test(n)) || null;
  const clips = key === "c4"
    ? { idle: one("idle"), draw: one("draw"), shoot: one("plant"), reload: one("lookat01") }
    : { idle: one("idle"), draw: one("draw"), shoot: one("throw_overhand"), reload: one("pullpin") };
  if (!files.includes(model) || Object.values(clips).some((c) => !c)) { skipped.push({ key, model: files.includes(model), clips, names }); continue; }
  plan.push({ key, demo, cls: key === "c4" ? "c4" : "nade", model, clips, paths: Object.fromEntries(Object.entries(clips).map(([k, c]) => [k, pre + c + ".vnmclip_c"])) });
}
process.stdout.write(JSON.stringify({ plan, skipped }, null, 1));
