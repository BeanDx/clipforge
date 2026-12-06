// Склейка viewmodel CS2 в один glTF: руки (weapon_arms) + перчатки + AK на кости wpn + анимации из клипов .vnmclip.
// Анимации glTF хранят локальные TRS костей в абсолютных значениях, поэтому клип можно повесить на кости рук по именам
// (в Blender перенос «действия» между скелетами с разной исходной позой съезжает).
// node merge.js <папка> <out.gltf> <перчатки> <оружие> <клип1> [клип2 ...]
const fs = require("fs"), path = require("path");
const [dir, outName, gloveName, weaponName, ...clips] = process.argv.slice(2);
const load = (n) => JSON.parse(fs.readFileSync(path.join(dir, n + ".gltf"), "utf8"));

const out = load("weapon_arms");
for (const k of ["accessors", "bufferViews", "buffers", "images", "samplers", "textures", "materials", "meshes", "nodes", "skins", "animations"]) out[k] ??= [];

// документ src добавляется в out со сдвигом всех индексов; возвращает сдвиги
function append(src) {
  const off = {};
  for (const k of ["accessors", "bufferViews", "buffers", "images", "samplers", "textures", "materials", "meshes", "nodes", "skins"]) off[k] = out[k].length;
  for (const b of src.buffers || []) out.buffers.push({ ...b });
  for (const v of src.bufferViews || []) out.bufferViews.push({ ...v, buffer: v.buffer + off.buffers });
  for (const a of src.accessors || []) out.accessors.push({ ...a, ...(a.bufferView != null ? { bufferView: a.bufferView + off.bufferViews } : {}) });
  for (const im of src.images || []) out.images.push({ ...im, ...(im.bufferView != null ? { bufferView: im.bufferView + off.bufferViews } : {}) });
  for (const s of src.samplers || []) out.samplers.push({ ...s });
  for (const t of src.textures || []) out.textures.push({ ...t, ...(t.source != null ? { source: t.source + off.images } : {}), ...(t.sampler != null ? { sampler: t.sampler + off.samplers } : {}) });
  const texRef = (o) => { if (!o || typeof o !== "object") return; for (const [k, v] of Object.entries(o)) { if (k === "index" && typeof v === "number" && o.texCoord !== undefined || (k === "index" && /Texture$/.test(o.__key || ""))) o[k] = v + off.textures; else texRef(v); } };
  for (const m of src.materials || []) {
    const c = JSON.parse(JSON.stringify(m));
    // все ссылки на текстуры в материале — объекты вида { index: N, ... } внутри *Texture
    const fix = (o) => { if (!o || typeof o !== "object") return; for (const [k, v] of Object.entries(o)) { if (/[tT]exture$/.test(k) && v && typeof v.index === "number") v.index += off.textures; fix(v); } };
    fix(c); out.materials.push(c);
  }
  for (const m of src.meshes || []) out.meshes.push({ ...m, primitives: m.primitives.map((p) => ({
    ...p, attributes: Object.fromEntries(Object.entries(p.attributes).map(([k, v]) => [k, v + off.accessors])),
    ...(p.indices != null ? { indices: p.indices + off.accessors } : {}),
    ...(p.material != null ? { material: p.material + off.materials } : {}),
    ...(p.targets ? { targets: p.targets.map((t) => Object.fromEntries(Object.entries(t).map(([k, v]) => [k, v + off.accessors]))) } : {}),
  })) });
  for (const n of src.nodes || []) out.nodes.push({ ...n,
    ...(n.children ? { children: n.children.map((c) => c + off.nodes) } : {}),
    ...(n.mesh != null ? { mesh: n.mesh + off.meshes } : {}),
    ...(n.skin != null ? { skin: n.skin + off.skins } : {}) });
  for (const s of src.skins || []) out.skins.push({ ...s, joints: s.joints.map((j) => j + off.nodes),
    ...(s.inverseBindMatrices != null ? { inverseBindMatrices: s.inverseBindMatrices + off.accessors } : {}),
    ...(s.skeleton != null ? { skeleton: s.skeleton + off.nodes } : {}) });
  return off;
}

const armsByName = new Map(out.nodes.map((n, i) => [n.name, i]));
const scene = out.scenes[out.scene || 0];
const isHelper = (n) => /^Icosphere/.test(n.name || "") || /worldmodel/.test(n.name || "");

// ---- перчатки: меши на кости рук (по именам; *_TWIST — на родительскую кость плеча) ----
const glove = load(gloveName);
const gOff = append(glove);
for (let si = 0; si < (glove.skins || []).length; si++) {
  const s = out.skins[gOff.skins + si];
  s.joints = s.joints.map((j) => {
    const nm = out.nodes[j].name;
    return armsByName.get(nm) ?? armsByName.get(nm.replace(/_TWIST\d*$/, "")) ?? j;
  });
  delete s.skeleton;
}
for (const ri of glove.scenes[glove.scene || 0].nodes) {
  const n = glove.nodes[ri];
  // корни перчаток с мешами — в сцену; их скелет не нужен (меш ходит за костями рук)
  const keep = (i) => { const nn = glove.nodes[i]; if (nn.mesh != null && !isHelper(nn)) scene.nodes.push(i + gOff.nodes); for (const c of nn.children || []) keep(c); };
  keep(ri);
}

// ---- оружие: скелет под костью wpn, через узел, снимающий поворот осей, зашитый в корень оружия ----
const wpn = load(weaponName);
const wOff = append(wpn);
const clip0 = load(clips[0]);
const rm = clip0.nodes.find((n) => n.name === "root_motion").rotation || [0, 0, 0, 1];
const fixNode = out.nodes.push({ name: "weapon_attach", rotation: [-rm[0], -rm[1], -rm[2], rm[3]], children: [] }) - 1;
const wpnIdx = armsByName.get("wpn");
out.nodes[wpnIdx].children = [...(out.nodes[wpnIdx].children || []), fixNode];
for (const ri of wpn.scenes[wpn.scene || 0].nodes) {
  const n = wpn.nodes[ri];
  if (isHelper(n) || /physics/i.test(n.name || "")) continue;
  if (n.mesh != null && n.children == null) scene.nodes.push(ri + wOff.nodes);  // меш со скином — в корень сцены (glTF: скин не зависит от родителя)
  else out.nodes[fixNode].children.push(ri + wOff.nodes);
}
// один скелет для UE: в скин оружия добавляем кости рук и узлы крепления (иначе UE делает отдельный скелет
// оружия и теряет привязку к wpn). Матрицы bind: у рук — их собственные, у узлов крепления — единичные
// (вершины на них не весят), у оружия — исходные (меш встаёт в кадр wpn * поправка осей).
const chunks = []; let byteLen = 0; const bridgeAll = new Set();
const pushData = (data) => { out.bufferViews.push({ buffer: -1, byteOffset: byteLen, byteLength: data.length }); chunks.push(data); byteLen += data.length; while (byteLen % 4) { chunks.push(Buffer.alloc(1)); byteLen++; } return out.bufferViews.length - 1; };
{
  const readF = (accIdx) => { const a = out.accessors[accIdx], bv = out.bufferViews[a.bufferView];
    const buf = fs.readFileSync(path.join(dir, out.buffers[bv.buffer].uri));
    return new Float32Array(buf.buffer.slice(buf.byteOffset + (bv.byteOffset || 0) + (a.byteOffset || 0), buf.byteOffset + (bv.byteOffset || 0) + (a.byteOffset || 0) + a.count * 64)); };
  const armsSkin = out.skins[0];
  const armsIbm = readF(armsSkin.inverseBindMatrices);
  for (let k = 0; k < (wpn.skins || []).length; k++) {
    const sk = out.skins[wOff.skins + k];
    // узлы между wpn и корнем скелета оружия
    const bridge = [fixNode];
    const parentOf = new Map(); out.nodes.forEach((n, i) => (n.children || []).forEach((c) => parentOf.set(c, i)));
    let r = sk.joints[0]; const up = [];
    while (parentOf.has(r) && parentOf.get(r) !== fixNode) { r = parentOf.get(r); up.push(r); }
    bridge.push(...up.reverse());
    bridge.forEach((b) => bridgeAll.add(b));
    const extra = bridge.filter((j) => !sk.joints.includes(j));
    const ibm = new Float32Array((armsSkin.joints.length + extra.length + sk.joints.length) * 16);
    ibm.set(armsIbm, 0);
    for (let e = 0; e < extra.length; e++) ibm.set([1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1], (armsSkin.joints.length + e) * 16);
    ibm.set(readF(sk.inverseBindMatrices), (armsSkin.joints.length + extra.length) * 16);
    const shift = armsSkin.joints.length + extra.length;
    // индексы костей в вершинах меша оружия сдвигаются на число добавленных костей
    for (const mi of out.nodes.filter((n) => n.skin === wOff.skins + k && n.mesh != null).map((n) => n.mesh)) {
      for (const p of out.meshes[mi].primitives) for (const key of Object.keys(p.attributes).filter((a) => a.startsWith("JOINTS_"))) {
        const a = out.accessors[p.attributes[key]], bv = out.bufferViews[a.bufferView];
        const buf = fs.readFileSync(path.join(dir, out.buffers[bv.buffer].uri));
        const T = a.componentType === 5121 ? Uint8Array : Uint16Array;
        const src = new T(buf.buffer.slice(buf.byteOffset + (bv.byteOffset || 0) + (a.byteOffset || 0), buf.byteOffset + (bv.byteOffset || 0) + (a.byteOffset || 0) + a.count * 4 * T.BYTES_PER_ELEMENT));
        const dst = new Uint16Array(src.length); for (let q = 0; q < src.length; q++) dst[q] = src[q] + shift;
        const data = Buffer.from(dst.buffer);
        const jv = pushData(data);
        out.accessors.push({ bufferView: jv, componentType: 5123, count: a.count, type: "VEC4" });
        p.attributes[key] = out.accessors.length - 1;
      }
    }
    const data = Buffer.from(ibm.buffer);
    const ibmView = pushData(data);
    out.accessors.push({ bufferView: ibmView, componentType: 5126, count: ibm.length / 16, type: "MAT4" });
    sk.joints = [...armsSkin.joints, ...extra, ...sk.joints];
    sk.inverseBindMatrices = out.accessors.length - 1;
    sk.skeleton = armsSkin.skeleton ?? armsSkin.joints[0];
  }
}
// float-данные accessor'а исходного документа (до append: индексы и uri буферов — его собственные)
function readAcc(doc, idx) {
  const a = doc.accessors[idx], bv = doc.bufferViews[a.bufferView];
  const comps = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 }[a.type];
  const buf = fs.readFileSync(path.join(dir, doc.buffers[bv.buffer].uri));
  const start = buf.byteOffset + (bv.byteOffset || 0) + (a.byteOffset || 0), stride = bv.byteStride || comps * 4;
  const outF = new Float32Array(a.count * comps), dv = new DataView(buf.buffer);
  for (let i = 0; i < a.count; i++) for (let c = 0; c < comps; c++) outF[i * comps + c] = dv.getFloat32(start + i * stride + c * 4, true);
  return outF;
}
const qmul = (a, b) => [
  a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
  a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
  a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
  a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
];
const weaponByName = new Map();
for (let i = wOff.nodes; i < wOff.nodes + wpn.nodes.length; i++) weaponByName.set(out.nodes[i].name, i);

// ---- анимации: каналы клипа на кости рук и оружия по именам ----
for (const c of clips) {
  const g = load(c);
  const off = append({ ...g, nodes: [], meshes: [], skins: [], materials: [], textures: [], images: [], samplers: [] });
  for (const a of g.animations || []) {
    const samplers = a.samplers.map((s) => ({ ...s, input: s.input + off.accessors, output: s.output + off.accessors }));
    const channels = [];
    for (const ch of a.channels) {
      const nm = g.nodes[ch.target.node].name;
      const tgt = armsByName.get(nm) ?? weaponByName.get(nm);
      if (tgt == null) continue;
      channels.push({ sampler: ch.sampler, target: { node: tgt, path: ch.target.path } });
    }
    // узлы-мостики (wpn -> поправка осей -> корень модели оружия): постоянные каналы с их настоящими значениями,
    // иначе UE берёт для них исходную позу из bind-матриц и оружие съезжает
    for (const b of bridgeAll) {
      const n = out.nodes[b];
      for (const [p, val, type] of [["translation", n.translation || [0, 0, 0], "VEC3"], ["rotation", n.rotation || [0, 0, 0, 1], "VEC4"], ["scale", n.scale || [1, 1, 1], "VEC3"]]) {
        const tIn = pushData(Buffer.from(new Float32Array([0]).buffer));
        out.accessors.push({ bufferView: tIn, componentType: 5126, count: 1, type: "SCALAR", min: [0], max: [0] });
        const inAcc = out.accessors.length - 1;
        const tOut = pushData(Buffer.from(new Float32Array(val).buffer));
        out.accessors.push({ bufferView: tOut, componentType: 5126, count: 1, type });
        samplers.push({ input: inAcc, output: out.accessors.length - 1, interpolation: "LINEAR" });
        channels.push({ sampler: samplers.length - 1, target: { node: b, path: p } });
      }
    }
    // кости-скрутки предплечья (arm_lower_*_TWIST на 1/3, *_TWIST1 на 2/3 длины): в CS2 их крутит сама игра
    // вслед за кистью, в клипах их нет. Без них предплечье переламывается уступом. Берём поворот кисти в каждом
    // ключе, выделяем из него скрутку вокруг оси предплечья (X родителя) относительно исходной позы и раздаём долями.
    for (const side of ["L", "R"]) {
      const handCh = a.channels.find((ch) => g.nodes[ch.target.node].name === `hand_${side}` && ch.target.path === "rotation");
      const bind = out.nodes[armsByName.get(`hand_${side}`)]?.rotation;
      if (!handCh || !bind) continue;
      const s = a.samplers[handCh.sampler];
      const q = readAcc(g, s.output), n = q.length / 4;
      for (const [bone, frac] of [[`arm_lower_${side}_TWIST`, 1 / 3], [`arm_lower_${side}_TWIST1`, 2 / 3]]) {
        const tgt = armsByName.get(bone);
        if (tgt == null) continue;
        const res = new Float32Array(n * 4);
        for (let k = 0; k < n; k++) {
          const d = qmul([q[k * 4], q[k * 4 + 1], q[k * 4 + 2], q[k * 4 + 3]], [-bind[0], -bind[1], -bind[2], bind[3]]);
          if (d[3] < 0) for (let j = 0; j < 4; j++) d[j] = -d[j];  // кратчайший поворот
          const ang = 2 * Math.atan2(d[0], d[3]) * frac;
          res.set([Math.sin(ang / 2), 0, 0, Math.cos(ang / 2)], k * 4);
        }
        const v = pushData(Buffer.from(res.buffer));
        out.accessors.push({ bufferView: v, componentType: 5126, count: n, type: "VEC4" });
        samplers.push({ input: s.input + off.accessors, output: out.accessors.length - 1, interpolation: s.interpolation || "LINEAR" });
        channels.push({ sampler: samplers.length - 1, target: { node: tgt, path: "rotation" } });
      }
    }
    out.animations.push({ name: c, samplers, channels });
  }
}
{
  const extraName = outName.replace(/\.gltf$/, "_extra.bin");
  fs.writeFileSync(path.join(dir, extraName), Buffer.concat(chunks));
  out.buffers.push({ uri: extraName, byteLength: byteLen });
  for (const bv of out.bufferViews) if (bv.buffer === -1) bv.buffer = out.buffers.length - 1;
}
// служебные заглушки рук — из сцены
scene.nodes = scene.nodes.filter((i) => !isHelper(out.nodes[i]));
fs.writeFileSync(path.join(dir, outName), JSON.stringify(out));
console.log("merged:", out.nodes.length, "nodes,", out.meshes.length, "meshes,", out.skins.length, "skins,", out.animations.length, "animations:", out.animations.map((a) => `${a.name}(${a.channels.length})`).join(", "));
