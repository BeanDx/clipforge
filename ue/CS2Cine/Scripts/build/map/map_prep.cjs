// Подготовка карты из Source 2 Viewer к импорту в UE (этап установки "map").
// node map_prep.cjs need <папка> [карта, по умолчанию de_dust2]  -> need_textures.txt: текстуры второго слоя и масок двухслойных материалов,
//                                    которых нет в выгрузке карты (их докачивает S2V из pak01 в <папка>/layers)
// node map_prep.cjs prep <папка> [карта]  -> <карта>_ue.gltf (без служебных мешей, веса смешивания слоёв в COLOR_0)
//                                    и blend_materials.json (для Scripts/blend_mats.py)
const fs = require("fs"), path = require("path");
const [mode, dir, map = "de_dust2"] = process.argv.slice(2);
const g = JSON.parse(fs.readFileSync(path.join(dir, `${map}.gltf`), "utf8"));

if (mode === "need") {
  const have = new Set(fs.readdirSync(dir).map((f) => f.toLowerCase()));
  const need = new Set(); let blendMats = 0;
  for (const m of g.materials || []) {
    const t = m.extras?.vmat?.TextureParams;
    if (!t?.g_tLayer2Color) continue;
    blendMats++;
    for (const k of ["g_tBlendModulation", "g_tLayer2Color", "g_tLayer2NormalRoughness", "g_tLayer1NormalRoughness"]) {
      const p = t[k]; if (!p || p.startsWith("materials/default/")) continue;
      if (!have.has(path.basename(p).replace(/\.vtex$/, ".png").toLowerCase())) need.add(p + "_c");
    }
  }
  fs.writeFileSync(path.join(dir, "need_textures.txt"), [...need].join(","));
  console.log(JSON.stringify({ blendMats, need: need.size }));
} else if (mode === "prep") {
  // 1. без инструментальных мешей (clip, nodraw...), эффектов, blocklight и скайбокса
  const bad = (mi) => { const v = g.materials[mi]?.extras?.vmat || {}; return (v.Name || "").includes("materials/tools/") || v.ShaderName === "csgo_effects.vfx"; };
  const meshBad = (m) => m.primitives.every((p) => p.material != null && bad(p.material));
  const scene = g.scenes[g.scene || 0];
  const before = scene.nodes.length;
  scene.nodes = scene.nodes.filter((i) => {
    const n = g.nodes[i];
    if (/blocklight|skybox/i.test(n.name || "")) return false;
    return !(n.mesh != null && meshBad(g.meshes[n.mesh]));
  });
  // 2. двухслойные материалы: вес второго слоя (_TEXCOORD_4) -> COLOR_0, текстуры слоя и маски — из выгрузки или layers/
  const files = {};
  const walk = (d) => { for (const f of fs.readdirSync(d, { withFileTypes: true })) { const p = path.join(d, f.name); if (f.isDirectory()) walk(p); else if (f.name.toLowerCase().endsWith(".png")) files[f.name.toLowerCase()] ??= p; } };
  walk(dir);
  const png = (v) => (v ? files[path.basename(v).replace(/\.vtex$/, ".png").toLowerCase()] || null : null);
  const blendMats = new Map();
  (g.materials || []).forEach((m, i) => {
    const v = m.extras?.vmat; const t = v?.TextureParams;
    if (!t?.g_tLayer2Color) return;
    blendMats.set(i, { name: m.name, layer2: png(t.g_tLayer2Color), blendmod: png(t.g_tBlendModulation), soft: v.FloatParams?.g_flBlendSoftness ?? 0.2, tint: (v.VectorParams?.g_vLayer2Tint ?? [1, 1, 1]).slice(0, 3) });
  });
  let prims = 0, noattr = 0, foliage = 0;
  for (const mesh of g.meshes) for (const p of mesh.primitives) {
    // листва CS2 хранит в цвете вершин веса ветра, а UE по glTF умножает на него цвет: деревья становятся бордовыми
    if (p.attributes.COLOR_0 != null && g.materials[p.material]?.extras?.vmat?.ShaderName === "csgo_foliage.vfx") { delete p.attributes.COLOR_0; foliage++; }
    if (!blendMats.has(p.material)) continue;
    const a = p.attributes._TEXCOORD_4;
    if (a == null) { noattr++; continue; }
    p.attributes.COLOR_0 = a; prims++;
  }
  fs.writeFileSync(path.join(dir, `${map}_ue.gltf`), JSON.stringify(g));
  const list = [...blendMats.values()];
  fs.writeFileSync(path.join(dir, "blend_materials.json"), JSON.stringify(list, null, 1));
  console.log(JSON.stringify({ nodes: [before, scene.nodes.length], blend: list.length, prims, noattr, foliage, noLayer2: list.filter((x) => !x.layer2).length }));
} else {
  console.error("mode: need | prep"); process.exit(1);
}
