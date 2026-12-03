// «Рой»: все раунды игрока на одной карте одновременно. Каждый раунд — светящийся призрак
// с хвостом-кометой; позади остаётся след, на киллах — вспышка и метка, на смерти призрак гаснет
// и оставляет красный крест. Два вида карты: «макет» — настоящая карта в своих цветах (цвет вершин
// из текстур, scripts/slim-map.cjs) под солнцем с тенями и tilt-shift, как миниатюра на столе;
// «голограмма» — тёмный стол с сеткой на полу и полосами на стенах. Поверх обоих — bloom.
// Всё считается от времени раунда t (секунды), поэтому перемотка бесплатна.
// Координаты Source, как в engine.js: x, y — пол, z вверх.
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { Line2 } from "three/examples/jsm/lines/Line2.js";
import { LineGeometry } from "three/examples/jsm/lines/LineGeometry.js";
import { LineMaterial } from "three/examples/jsm/lines/LineMaterial.js";
import { EffectComposer } from "three/examples/jsm/postprocessing/EffectComposer.js";
import { RenderPass } from "three/examples/jsm/postprocessing/RenderPass.js";
import { UnrealBloomPass } from "three/examples/jsm/postprocessing/UnrealBloomPass.js";
import { OutputPass } from "three/examples/jsm/postprocessing/OutputPass.js";
import { ShaderPass } from "three/examples/jsm/postprocessing/ShaderPass.js";

const TICKRATE = 64;
const BG = 0x04060b;
export const SIDE_COLOR = { 2: 0xffa53a, 3: 0x3fa9ff };
const KILL_COLOR = 0xffd27a, DEATH_COLOR = 0xff3554;
const LIFT = 12; // след и призраки чуть над полом
const TAIL = 1.4; // секунд в ярком хвосте кометы
const TAIL_PTS = 16;
const MARK = 0.03; // размер меток — доля высоты экрана
const smooth = (x) => { const k = Math.max(0, Math.min(1, x)); return k * k * (3 - 2 * k); };

// мягкое пятно: ядро белое, края в цвет (цвет задаёт материал)
function glowTexture() {
  const c = document.createElement("canvas");
  c.width = c.height = 128;
  const ctx = c.getContext("2d");
  const g = ctx.createRadialGradient(64, 64, 0, 64, 64, 64);
  g.addColorStop(0, "rgba(255,255,255,1)");
  g.addColorStop(0.12, "rgba(255,255,255,.9)");
  g.addColorStop(0.32, "rgba(255,255,255,.32)");
  g.addColorStop(0.65, "rgba(255,255,255,.07)");
  g.addColorStop(1, "rgba(255,255,255,0)");
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, 128, 128);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}

// метки на карте: крест — смерть, ромб — килл
function markTexture(kind) {
  const c = document.createElement("canvas");
  c.width = c.height = 64;
  const ctx = c.getContext("2d");
  ctx.translate(32, 32);
  ctx.shadowColor = "#fff";
  ctx.shadowBlur = 10;
  ctx.strokeStyle = ctx.fillStyle = "#fff";
  ctx.lineCap = "round";
  if (kind === "x") {
    ctx.lineWidth = 7;
    ctx.beginPath(); ctx.moveTo(-14, -14); ctx.lineTo(14, 14); ctx.moveTo(14, -14); ctx.lineTo(-14, 14); ctx.stroke();
  } else {
    ctx.lineWidth = 4;
    ctx.beginPath(); ctx.moveTo(0, -16); ctx.lineTo(16, 0); ctx.lineTo(0, 16); ctx.lineTo(-16, 0); ctx.closePath(); ctx.stroke();
    ctx.beginPath(); ctx.arc(0, 0, 4, 0, Math.PI * 2); ctx.fill();
  }
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}

// кольцо ударной волны на полу
function ringTexture() {
  const c = document.createElement("canvas");
  c.width = c.height = 128;
  const ctx = c.getContext("2d");
  const g = ctx.createRadialGradient(64, 64, 40, 64, 64, 64);
  g.addColorStop(0, "rgba(255,255,255,0)");
  g.addColorStop(0.7, "rgba(255,255,255,.9)");
  g.addColorStop(0.85, "rgba(255,255,255,.35)");
  g.addColorStop(1, "rgba(255,255,255,0)");
  ctx.fillStyle = g;
  ctx.fillRect(0, 0, 128, 128);
  const t = new THREE.CanvasTexture(c);
  t.colorSpace = THREE.SRGBColorSpace;
  return t;
}

// tilt-shift: верх и низ кадра размыты, середина резкая — карта читается как маленький макет
const TiltShift = {
  uniforms: { tDiffuse: { value: null }, uRes: { value: new THREE.Vector2(1, 1) }, uAmount: { value: 1 } },
  vertexShader: /* glsl */ `varying vec2 vUv; void main() { vUv = uv; gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0); }`,
  fragmentShader: /* glsl */ `
    uniform sampler2D tDiffuse;
    uniform vec2 uRes;
    uniform float uAmount;
    varying vec2 vUv;
    void main() {
      float d = smoothstep(0.16, 0.5, abs(vUv.y - 0.55));
      float r = d * uAmount;
      if (r < 0.3) { gl_FragColor = texture2D(tDiffuse, vUv); return; }
      vec4 c = vec4(0.0);
      for (int i = 0; i < 24; i++) {
        float fi = float(i);
        float a = fi * 2.39996;
        vec2 o = vec2(cos(a), sin(a)) * sqrt((fi + 0.5) / 24.0) * r / uRes;
        c += texture2D(tDiffuse, vUv + o);
      }
      gl_FragColor = c / 24.0;
    }`,
};

// карта «голограмма»: тёмный «стол». Пол светлее стен, на полу сетка, на стенах горизонтальные полосы высоты,
// чем выше — тем светлее; дальнее тонет в темноте
function mapMaterial(zMin, zMax) {
  return new THREE.ShaderMaterial({
    side: THREE.DoubleSide,
    uniforms: {
      uZ: { value: new THREE.Vector2(zMin, zMax) },
      uFloor: { value: new THREE.Color(0x1a2536) },
      uWall: { value: new THREE.Color(0x0b111b) },
      uLine: { value: new THREE.Color(0x3d6c8f) },
      uBg: { value: new THREE.Color(BG) },
      uFog: { value: new THREE.Vector2(2500, 14000) },
    },
    vertexShader: /* glsl */ `
      varying vec3 vW;
      varying vec3 vN;
      varying float vDepth;
      void main() {
        vec4 w = modelMatrix * vec4(position, 1.0);
        vW = w.xyz;
        vN = normalize(mat3(modelMatrix) * normal);
        vec4 mv = viewMatrix * w;
        vDepth = -mv.z;
        gl_Position = projectionMatrix * mv;
      }`,
    fragmentShader: /* glsl */ `
      uniform vec2 uZ;
      uniform vec3 uFloor, uWall, uLine, uBg;
      uniform vec2 uFog;
      varying vec3 vW;
      varying vec3 vN;
      varying float vDepth;
      float grid(float v, float step) {
        float f = v / step;
        float w = fwidth(f) * 1.2;
        float d = min(fract(f), 1.0 - fract(f));
        return 1.0 - smoothstep(0.0, w, d);
      }
      void main() {
        float up = smoothstep(0.55, 0.9, abs(vN.z));
        float h = clamp((vW.z - uZ.x) / max(1.0, uZ.y - uZ.x), 0.0, 1.0);
        vec3 col = mix(uWall, uFloor, up) * (0.55 + 0.75 * h);
        // свет сверху-сбоку, чтобы читался рельеф
        float lit = 0.6 + 0.4 * max(0.0, dot(normalize(vN), normalize(vec3(0.35, 0.25, 1.0))));
        col *= lit;
        float g = max(grid(vW.x, 128.0), grid(vW.y, 128.0)) * up;
        float stripes = grid(vW.z, 32.0) * (1.0 - up);
        col += uLine * (g * 0.22 + stripes * 0.3);
        float fog = smoothstep(uFog.x, uFog.y, vDepth);
        gl_FragColor = vec4(mix(col, uBg, fog), 1.0);
        #include <colorspace_fragment>
      }`,
  });
}

export class SwarmScene {
  constructor(canvas) {
    this.canvas = canvas;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: "high-performance" });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    // тени от солнца на «макете»: карта не двигается, поэтому карта теней считается один раз
    this.renderer.shadowMap.enabled = true;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.renderer.shadowMap.autoUpdate = false;
    this.scene = new THREE.Scene();
    this.scene.background = new THREE.Color(BG);
    this.hemi = new THREE.HemisphereLight(0xdde8ff, 0x5c4b38, 1.25);
    this.sun = new THREE.DirectionalLight(0xfff0d6, 2.6);
    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(4096, 4096);
    this.sun.shadow.bias = -0.0004;
    this.sun.shadow.normalBias = 1.5;
    this.sun.shadow.radius = 3;
    this.scene.add(this.hemi, this.sun, this.sun.target);
    this.style = "real";
    this.camera = new THREE.PerspectiveCamera(38, 16 / 9, 10, 60000);
    this.camera.up.set(0, 0, 1);
    this.controls = new OrbitControls(this.camera, canvas);
    this.controls.enableDamping = true;
    this.controls.dampingFactor = 0.06;
    this.controls.maxPolarAngle = Math.PI * 0.47; // не под карту
    this.controls.autoRotateSpeed = 0.35;
    this.controls.autoRotate = !window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    this.controls.addEventListener("start", () => { this.controls.autoRotate = false; clearTimeout(this.idle); this.intro = 1; });
    this.controls.addEventListener("end", () => {
      clearTimeout(this.idle);
      if (!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) this.idle = setTimeout(() => { this.controls.autoRotate = true; }, 7000);
    });
    this.composer = new EffectComposer(this.renderer);
    this.composer.addPass(new RenderPass(this.scene, this.camera));
    this.bloom = new UnrealBloomPass(new THREE.Vector2(256, 256), 0.95, 0.55, 0.12);
    this.composer.addPass(this.bloom);
    this.tilt = new ShaderPass(TiltShift);
    this.composer.addPass(this.tilt);
    this.composer.addPass(new OutputPass());
    this.tex = { glow: glowTexture(), x: markTexture("x"), kill: markTexture("kill"), ring: ringTexture() };
    this.rounds = [];
    this.t = 0;
    this.focus = -1;
    this.visible = () => true;
    this.intro = 0;
    this.raf = 0;
    this.loop = this.loop.bind(this);
    this.resize();
    this.raf = requestAnimationFrame(this.loop);
  }

  resize() {
    const r = this.canvas.parentElement.getBoundingClientRect();
    const w = Math.max(1, r.width), h = Math.max(1, r.height);
    this.w = w; this.h = h;
    this.renderer.setSize(w, h, false);
    this.composer.setPixelRatio(this.renderer.getPixelRatio());
    this.composer.setSize(w, h);
    const pr = this.renderer.getPixelRatio();
    this.tilt.uniforms.uRes.value.set(w * pr, h * pr);
    this.tilt.uniforms.uAmount.value = 7 * pr;
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    for (const r of this.rounds) { r.trail.material.resolution.set(w, h); r.head.material.resolution.set(w, h); }
  }

  setMap(geometry) {
    this.mapGeo = geometry;
  }

  // data — вывод scripts/scene.cjs --swarm
  setData(data) {
    this.step = data.step / TICKRATE; // секунд между точками пути
    const box = new THREE.Box3();
    for (const r of data.rounds) for (const [x, y, z] of r.p) box.expandByPoint(new THREE.Vector3(x, y, z));
    this.box = box;
    if (this.mapGeo) {
      this.holoMat = mapMaterial(box.min.z - 200, box.max.z + 300);
      const colored = !!this.mapGeo.attributes.color;
      this.realMat = new THREE.MeshLambertMaterial({ vertexColors: colored, color: colored ? 0xffffff : 0xc9bea9, side: THREE.DoubleSide });
      const map = new THREE.Mesh(this.mapGeo, this.realMat);
      map.castShadow = map.receiveShadow = true;
      this.scene.add(map);
      this.map = map;
      // солнце сбоку-сверху; тени — на всё, где ходил игрок, с запасом
      const c = box.getCenter(new THREE.Vector3());
      const half = Math.max(box.max.x - box.min.x, box.max.y - box.min.y) / 2 + 1500;
      this.sun.position.copy(c).add(new THREE.Vector3(0.55, 0.3, 1).normalize().multiplyScalar(6000));
      this.sun.target.position.copy(c);
      const sc = this.sun.shadow.camera;
      sc.left = sc.bottom = -half; sc.right = sc.top = half; sc.near = 100; sc.far = 14000;
      sc.updateProjectionMatrix();
    }
    // flat — метка постоянного размера на экране (крест, ромб): читается при любом зуме
    const sprite = (map, color, size, opacity = 1, flat = false) => {
      // метки — обычное смешивание (на светлой карте сложение выбелило бы их), свечение — сложение
      const s = new THREE.Sprite(new THREE.SpriteMaterial({ map, color, transparent: true, opacity, depthTest: false, depthWrite: false, blending: flat ? THREE.NormalBlending : THREE.AdditiveBlending, sizeAttenuation: !flat }));
      s.scale.set(size, size, 1);
      s.renderOrder = 20;
      this.scene.add(s);
      return s;
    };
    this.rounds = data.rounds.map((r, i) => {
      const color = new THREE.Color(SIDE_COLOR[r.side] || 0xffffff);
      const pts = r.p.map(([x, y, z]) => new THREE.Vector3(x, y, z + LIFT));
      // весь путь: тусклый след, растёт по времени (instanceCount — сколько отрезков рисовать)
      const tg = new LineGeometry();
      tg.setPositions(pts.flatMap((p) => [p.x, p.y, p.z]));
      const trail = new Line2(tg, new LineMaterial({ color, linewidth: 1.6, transparent: true, opacity: 0.4, depthTest: false, depthWrite: false }));
      trail.material.blending = THREE.AdditiveBlending;
      trail.frustumCulled = false;
      trail.renderOrder = 10;
      this.scene.add(trail);
      // яркий хвост кометы: последние TAIL секунд, от прозрачного к белому
      const hg = new LineGeometry();
      hg.setPositions(new Array(TAIL_PTS * 3).fill(0));
      const cols = [];
      for (let k = 0; k < TAIL_PTS; k++) {
        const f = Math.pow(k / (TAIL_PTS - 1), 1.6);
        const c = color.clone().lerp(new THREE.Color(0xffffff), f * 0.45).multiplyScalar(f);
        cols.push(c.r, c.g, c.b);
      }
      hg.setColors(cols);
      const head = new Line2(hg, new LineMaterial({ color: 0xffffff, vertexColors: true, linewidth: 3.6, transparent: true, depthTest: false, depthWrite: false }));
      head.material.blending = THREE.AdditiveBlending;
      head.frustumCulled = false;
      head.renderOrder = 15;
      this.scene.add(head);
      const orb = sprite(this.tex.glow, color, 150);
      const core = sprite(this.tex.glow, 0xffffff, 34);
      const last = pts[pts.length - 1];
      const deathMark = r.died != null ? sprite(this.tex.x, DEATH_COLOR, 1, 0.95, true) : null;
      deathMark?.position.copy(last).setZ(last.z + 6);
      const deathRing = r.died != null ? sprite(this.tex.ring, DEATH_COLOR, 10) : null;
      deathRing?.position.copy(last);
      const kills = r.kills.map((k) => {
        const at = new THREE.Vector3(k.x, k.y, k.z + LIFT + 6);
        const mark = sprite(this.tex.kill, KILL_COLOR, 1, 0.55, true);
        mark.position.copy(at);
        const ring = sprite(this.tex.ring, k.hs ? 0xffe27a : KILL_COLOR, 10);
        ring.position.copy(at);
        const beam = sprite(this.tex.glow, KILL_COLOR, 10);
        beam.position.copy(at);
        return { ...k, mark, ring, beam };
      });
      return { ...r, i, color, pts, trail, head, orb, core, deathMark, deathRing, kills, end: (pts.length - 1) * this.step, pos: new THREE.Vector3(), on: true };
    });
    this.length = Math.max(1, ...data.rounds.map((r) => r.len));
    this.setStyle(this.style);
    this.frame();
    this.resize();
  }

  // камера: вид сверху под углом на всё, где ходил игрок; в начале — плавный наезд издалека
  frame() {
    const b = this.box;
    if (!b || b.isEmpty()) return;
    const c = b.getCenter(new THREE.Vector3());
    const size = Math.max(b.max.x - b.min.x, b.max.y - b.min.y, 1200);
    // выше, чем под 45°: в макете крыши меньше закрывают следы на улицах
    this.home = { target: c.clone(), pos: new THREE.Vector3(c.x - size * 0.34, c.y - size * 0.5, c.z + size * 1.3) };
    this.controls.target.copy(c);
    this.camera.position.copy(this.home.pos).sub(c).multiplyScalar(1.6).add(c).setZ(c.z + size * 2.1);
    this.introFrom = this.camera.position.clone();
    this.intro = 0.0001;
    this.controls.minDistance = 300;
    this.controls.maxDistance = size * 4;
  }

  recenter() {
    if (!this.home) return;
    this.introFrom = this.camera.position.clone();
    this.intro = 0.0001;
    this.controls.target.copy(this.home.target);
  }

  // «real» — макет в цветах карты, «holo» — голограмма
  setStyle(style) {
    this.style = style;
    const real = style === "real";
    this.scene.background = new THREE.Color(real ? 0x0d1118 : BG);
    if (this.map) this.map.material = real ? this.realMat : this.holoMat;
    this.hemi.visible = this.sun.visible = real;
    this.renderer.shadowMap.needsUpdate = true;
    this.tilt.enabled = real;
    // на светлой карте светится только то, что ярче 1: следы и призраки, а не песок
    this.bloom.threshold = real ? 0.95 : 0.12;
    this.bloom.strength = real ? 0.75 : 0.95;
    this.bloom.radius = real ? 0.45 : 0.55;
    // следы на светлой карте: обычное смешивание и цвет «ярче белого», чтобы светились через bloom
    for (const r of this.rounds) {
      r.trail.material.blending = real ? THREE.NormalBlending : THREE.AdditiveBlending;
      r.trail.material.color.copy(r.color).multiplyScalar(real ? 1.9 : 1);
      r.head.material.color.setScalar(real ? 2.4 : 1);
      r.trail.material.needsUpdate = true;
    }
  }

  setTime(t) { this.t = t; }
  setFocus(i) { this.focus = i; }
  setFilter(fn) { this.visible = fn; }

  // позиция раунда r на секунде t (по пути, с интерполяцией)
  at(r, t, out) {
    const fi = Math.max(0, Math.min(r.pts.length - 1, t / this.step));
    const i = Math.floor(fi), j = Math.min(r.pts.length - 1, i + 1);
    return out.lerpVectors(r.pts[i], r.pts[j], fi - i);
  }

  update() {
    const t = this.t;
    const pulse = 0.5 + 0.5 * Math.sin(performance.now() / 260);
    const tmp = new THREE.Vector3();
    for (const r of this.rounds) {
      const on = this.visible(r);
      const focused = this.focus === r.i;
      const dim = this.focus >= 0 && !focused;
      r.on = on;
      const dead = r.died != null && t >= r.died;
      const alive = t < r.end && !dead;
      const sinceDeath = r.died != null ? t - r.died : -1;
      // след: длина по времени; у погибших бледнеет, у раунда в фокусе — ярче и толще
      const segs = Math.max(0, Math.min(r.pts.length - 1, Math.ceil(t / this.step)));
      r.trail.visible = on && segs > 0;
      r.trail.geometry.instanceCount = segs;
      const real = this.style === "real";
      const base = (r.win === false ? 0.26 : 0.42) * (real ? 2 : 1);
      r.trail.material.opacity = dim ? (real ? 0.12 : 0.05) : focused ? 0.95 : dead ? base * 0.55 : base;
      r.trail.material.linewidth = (focused ? 2.8 : 1.6) * (real ? 1.4 : 1);
      // хвост кометы
      const tailOn = on && alive && t > 0;
      r.head.visible = tailOn && !dim;
      if (r.head.visible) {
        const arr = r.head.geometry.attributes.instanceStart.data.array;
        let prev = null;
        for (let k = 0; k < TAIL_PTS; k++) {
          const tt = Math.max(0, t - TAIL * (1 - k / (TAIL_PTS - 1)));
          this.at(r, tt, tmp);
          if (prev) { const o = (k - 1) * 6; arr[o] = prev.x; arr[o + 1] = prev.y; arr[o + 2] = prev.z; arr[o + 3] = tmp.x; arr[o + 4] = tmp.y; arr[o + 5] = tmp.z; }
          prev = prev ? prev.copy(tmp) : tmp.clone();
        }
        r.head.geometry.attributes.instanceStart.data.needsUpdate = true;
      }
      // призрак: появляется со спавна, пульсирует; на килле вспыхивает; на смерти краснеет и гаснет
      this.at(r, Math.min(t, r.end), r.pos);
      let flash = 0;
      for (const k of r.kills) { const d = t - k.t; if (d >= 0 && d < 0.6) flash = Math.max(flash, 1 - d / 0.6); }
      const born = smooth(t / 0.5);
      const deathFade = sinceDeath >= 0 ? 1 - smooth(sinceDeath / 0.9) : 1;
      const endFade = !dead && t >= r.end ? 1 - smooth((t - r.end) / 1.2) : 1;
      const life = born * deathFade * endFade;
      const showOrb = on && life > 0.01 && !dim;
      r.orb.visible = r.core.visible = showOrb;
      if (showOrb) {
        r.orb.position.copy(r.pos);
        r.core.position.copy(r.pos);
        const k = focused ? 1.35 : 1;
        const s = (130 + 22 * pulse + 220 * flash + (sinceDeath >= 0 ? 260 * smooth(sinceDeath / 0.9) : 0)) * k;
        r.orb.scale.set(s, s, 1);
        r.orb.material.color.copy(sinceDeath >= 0 ? new THREE.Color(DEATH_COLOR) : r.color);
        r.orb.material.opacity = life * (r.win === false ? 0.75 : 1);
        const cs = (30 + 50 * flash) * k;
        r.core.scale.set(cs, cs, 1);
        r.core.material.opacity = life;
      }
      // смерть: крест остаётся навсегда, кольцо расходится один раз
      if (r.deathMark) {
        r.deathMark.visible = on && dead && !dim;
        if (r.deathMark.visible) {
          const pop = smooth(sinceDeath / 0.35);
          const s = MARK * ((0.4 + 0.6 * pop) * (focused ? 1.4 : 1) + (1 - pop) * 0.9);
          r.deathMark.scale.set(s, s, 1);
          r.deathMark.material.opacity = focused ? 1 : 0.85;
        }
        const ring = on && sinceDeath >= 0 && sinceDeath < 1.1 && !dim;
        r.deathRing.visible = ring;
        if (ring) { const k = sinceDeath / 1.1; const s = 40 + 520 * Math.sqrt(k); r.deathRing.scale.set(s, s, 1); r.deathRing.material.opacity = (1 - k) * 0.9; }
      }
      for (const k of r.kills) {
        const d = t - k.t;
        const show = on && d >= 0 && !dim;
        k.mark.visible = show;
        if (show) { const pop = smooth(d / 0.3); const s = MARK * 0.85 * ((0.5 + 0.5 * pop) * (focused ? 1.35 : 1) + (1 - pop) * 1.2); k.mark.scale.set(s, s, 1); }
        const fresh = show && d < 0.9;
        k.ring.visible = k.beam.visible = fresh;
        if (fresh) {
          const f = d / 0.9;
          const rs = 30 + 420 * Math.sqrt(f);
          k.ring.scale.set(rs, rs, 1);
          k.ring.material.opacity = (1 - f) * (k.hs ? 1 : 0.8);
          const bs = 260 * (1 - f);
          k.beam.scale.set(bs, bs, 1);
          k.beam.material.opacity = 1 - f;
        }
      }
    }
  }

  // ближайший к курсору призрак (или крест, если уже погиб): индекс раунда или -1
  pick(clientX, clientY) {
    const rect = this.canvas.getBoundingClientRect();
    const v = new THREE.Vector3();
    let best = -1, bestD = 30 * 30;
    for (const r of this.rounds) {
      if (!r.on || this.t <= 0) continue;
      this.at(r, Math.min(this.t, r.end), v).project(this.camera);
      if (v.z > 1) continue;
      const x = rect.left + ((v.x + 1) / 2) * rect.width, y = rect.top + ((1 - v.y) / 2) * rect.height;
      const d = (x - clientX) ** 2 + (y - clientY) ** 2;
      if (d < bestD) { bestD = d; best = r.i; }
    }
    return best;
  }

  loop() {
    this.raf = requestAnimationFrame(this.loop);
    // наезд камеры в начале и по «Вернуть вид»: 2.4 с, мягко
    if (this.intro > 0 && this.intro < 1 && this.home) {
      this.intro = Math.min(1, this.intro + 1 / (60 * 2.4));
      const k = 1 - Math.pow(1 - this.intro, 3);
      this.camera.position.lerpVectors(this.introFrom, this.home.pos, k);
    }
    this.controls.update();
    this.update();
    this.composer.render();
  }

  dispose() {
    cancelAnimationFrame(this.raf);
    clearTimeout(this.idle);
    this.controls.dispose();
    for (const t of Object.values(this.tex)) t.dispose();
    this.scene.traverse((o) => { o.geometry?.dispose(); o.material?.dispose(); });
    this.composer.dispose?.();
    this.renderer.dispose();
  }
}
