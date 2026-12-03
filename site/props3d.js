// 3D в блоке «Скачать»: вокруг кнопки медленно плавают гранаты, молотов и патроны.
// Всё собрано из простых фигур (без файлов моделей), металл отражает «комнату» RoomEnvironment,
// подсветка — фиолетовая и мятная, как в теме Lumen. Мышь сдвигает предметы, прокрутка их крутит,
// наведение на кнопку скачивания раскручивает сильнее. Вне экрана рендер стоит.
import * as THREE from "three";
import { RoomEnvironment } from "three/addons/environments/RoomEnvironment.js";

const ACC = 0x9d8cff, MINT = 0x6ee7c8;

export function startProps(canvas) {
  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: "high-performance" });
  renderer.setPixelRatio(Math.min(devicePixelRatio, 1.75));
  renderer.setClearColor(0x000000, 0);
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.05;

  const scene = new THREE.Scene();
  const pmrem = new THREE.PMREMGenerator(renderer);
  scene.environment = pmrem.fromScene(new RoomEnvironment(), 0.04).texture;
  const camera = new THREE.PerspectiveCamera(32, 1, 0.1, 100);
  camera.position.set(0, 0, 16);

  scene.add(new THREE.AmbientLight(0xb8b0ff, 0.25));
  const lA = new THREE.PointLight(ACC, 120, 30); lA.position.set(-6, 3, 5); scene.add(lA);
  const lM = new THREE.PointLight(MINT, 70, 30); lM.position.set(6, -3, 4); scene.add(lM);
  const top = new THREE.DirectionalLight(0xffffff, 1.2); top.position.set(2, 6, 6); scene.add(top);

  // --- материалы ---
  const std = (color, metalness, roughness, extra = {}) => new THREE.MeshStandardMaterial({ color, metalness, roughness, ...extra });
  const M = {
    olive: std(0x46552f, 0.25, 0.55), oliveDark: std(0x2f3a20, 0.3, 0.5),
    steel: std(0xc9ccd2, 1, 0.28), steelDark: std(0x5a5e66, 1, 0.38),
    smoke: std(0x6d737c, 0.5, 0.45), smokeBand: std(0x9fb0c2, 0.4, 0.4),
    flash: std(0xc3c8ce, 0.85, 0.3), slot: std(0x15161a, 0.2, 0.8),
    brass: std(0xd9a441, 1, 0.22), copper: std(0xc0703f, 1, 0.25),
    glass: new THREE.MeshPhysicalMaterial({ color: 0x7fbf8a, metalness: 0, roughness: 0.06, transmission: 0.92, thickness: 0.6, ior: 1.5, transparent: true }),
    fuel: new THREE.MeshPhysicalMaterial({ color: 0xff8a2a, roughness: 0.2, transmission: 0.5, thickness: 0.4, transparent: true, opacity: 0.85, emissive: 0x7a2a00, emissiveIntensity: 0.25 }),
    cloth: std(0xe9e1cf, 0, 0.95),
    flame: new THREE.MeshBasicMaterial({ color: 0xffb347, transparent: true, opacity: 0.9, blending: THREE.AdditiveBlending, depthWrite: false }),
  };
  const mesh = (geo, mat, x = 0, y = 0, z = 0) => { const m = new THREE.Mesh(geo, mat); m.position.set(x, y, z); return m; };
  const lathe = (pts, seg = 40) => new THREE.LatheGeometry(pts.map(([x, y]) => new THREE.Vector2(x, y)), seg);

  // запал с рычагом и кольцом — общий для всех гранат
  function fuse(g, y) {
    g.add(mesh(new THREE.CylinderGeometry(0.17, 0.2, 0.22, 24), M.steelDark, 0, y + 0.11, 0));
    g.add(mesh(new THREE.CylinderGeometry(0.12, 0.12, 0.12, 20), M.steel, 0, y + 0.28, 0));
    const lever = mesh(new THREE.BoxGeometry(0.16, 0.95, 0.05), M.steel, 0.25, y - 0.22, 0);
    lever.rotation.z = 0.12;
    g.add(lever);
    const ring = mesh(new THREE.TorusGeometry(0.17, 0.025, 10, 32), M.steel, -0.3, y + 0.24, 0);
    ring.rotation.y = Math.PI / 2.4;
    g.add(ring);
    return g;
  }
  function he() {
    const g = new THREE.Group();
    const body = mesh(new THREE.SphereGeometry(0.58, 40, 32), M.olive);
    body.scale.set(1, 1.12, 1);
    g.add(body);
    for (const y of [-0.28, 0, 0.28]) {
      const r = Math.sqrt(Math.max(0, 0.58 * 0.58 - (y / 1.12) ** 2));
      const band = mesh(new THREE.TorusGeometry(r, 0.025, 8, 48), M.oliveDark, 0, y, 0);
      band.rotation.x = Math.PI / 2;
      g.add(band);
    }
    return fuse(g, 0.6);
  }
  function smoke() {
    const g = new THREE.Group();
    g.add(mesh(new THREE.CylinderGeometry(0.4, 0.4, 1.35, 40), M.smoke));
    g.add(mesh(new THREE.CylinderGeometry(0.405, 0.405, 0.32, 40), M.smokeBand, 0, 0.12, 0));
    for (const y of [-0.66, 0.66]) {
      const rim = mesh(new THREE.TorusGeometry(0.39, 0.035, 10, 40), M.steelDark, 0, y, 0);
      rim.rotation.x = Math.PI / 2; g.add(rim);
    }
    return fuse(g, 0.68);
  }
  function flash() {
    const g = new THREE.Group();
    g.add(mesh(new THREE.CylinderGeometry(0.34, 0.34, 1.25, 40), M.flash));
    for (let i = 0; i < 8; i++) {
      const a = (i / 8) * Math.PI * 2;
      const s = mesh(new THREE.BoxGeometry(0.09, 0.42, 0.04), M.slot, Math.cos(a) * 0.335, 0.05, Math.sin(a) * 0.335);
      s.rotation.y = -a + Math.PI / 2;
      g.add(s);
    }
    return fuse(g, 0.63);
  }
  function molotov() {
    const g = new THREE.Group();
    const bottle = [[0, 0], [0.4, 0], [0.43, 0.04], [0.43, 0.95], [0.36, 1.2], [0.15, 1.45], [0.13, 1.95], [0.16, 2.0], [0.16, 2.08], [0, 2.08]];
    g.add(mesh(lathe(bottle), M.glass));
    g.add(mesh(lathe([[0, 0.04], [0.38, 0.04], [0.38, 0.8], [0, 0.8]]), M.fuel));
    const rag = mesh(new THREE.ConeGeometry(0.2, 0.55, 12, 1, true), M.cloth, 0.02, 2.2, 0);
    rag.rotation.z = 0.25; g.add(rag);
    const fl = mesh(new THREE.ConeGeometry(0.16, 0.5, 14), M.flame, 0.08, 2.6, 0);
    g.add(fl);
    g.userData.flame = fl;
    g.position.y -= 1;
    const wrap = new THREE.Group(); wrap.add(g); wrap.userData.flame = fl;
    return wrap;
  }
  function bullet() {
    const g = new THREE.Group();
    g.add(mesh(lathe([[0, 0], [0.13, 0], [0.13, 0.05], [0.115, 0.07], [0.13, 0.1], [0.13, 0.72], [0.112, 0.82], [0.112, 0.9], [0, 0.9]], 28), M.brass));
    g.add(mesh(lathe([[0, 0.9], [0.11, 0.9], [0.105, 1.05], [0.07, 1.28], [0.02, 1.38], [0, 1.39]], 28), M.copper));
    g.position.y = -0.7;
    const wrap = new THREE.Group(); wrap.add(g);
    return wrap;
  }

  // --- раскладка: доли ширины и высоты блока (-1…1) и глубина — по краям, в стороне от текста ---
  const items = [];
  const add = (obj, x, y, z, s, spin) => {
    obj.scale.setScalar(s);
    obj.userData = { ...obj.userData, home: new THREE.Vector3(x, y, z), spin, bob: Math.random() * Math.PI * 2, rot: new THREE.Euler(Math.random() * 6, Math.random() * 6, Math.random() * 6) };
    scene.add(obj); items.push(obj);
  };
  add(he(), -0.82, 0.42, 0, 1.2, [0.25, 0.4, 0.1]);
  add(smoke(), 0.76, 0.42, -1, 1.15, [0.3, -0.25, 0.15]);
  add(flash(), -0.62, -0.52, 1, 1.05, [-0.2, 0.35, 0.2]);
  add(molotov(), 0.66, -0.46, 0.5, 1.0, [0.12, 0.3, -0.1]);
  add(he(), 0.96, -0.02, -4, 0.85, [-0.3, 0.2, 0.25]);
  const bulletSpots = [[-0.5, 0.82, -2], [-0.95, -0.05, -3], [0.47, -0.86, -1], [0.52, 0.84, -3], [-0.44, -0.88, -2.5], [0.98, 0.78, -5]];
  for (const [x, y, z] of bulletSpots) add(bullet(), x, y, z, 1.1, [Math.random() - 0.5, 0.8, Math.random() - 0.5]);

  // искры-пылинки вокруг
  const N = 160, pPos = new Float32Array(N * 3), pCol = new Float32Array(N * 3);
  const cA = new THREE.Color(ACC), cM = new THREE.Color(MINT);
  for (let i = 0; i < N; i++) {
    pPos[i * 3] = (Math.random() - 0.5) * 24; pPos[i * 3 + 1] = (Math.random() - 0.5) * 10; pPos[i * 3 + 2] = (Math.random() - 0.5) * 8 - 2;
    const c = Math.random() < 0.65 ? cA : cM; pCol.set([c.r, c.g, c.b], i * 3);
  }
  const dustGeo = new THREE.BufferGeometry();
  dustGeo.setAttribute("position", new THREE.BufferAttribute(pPos, 3));
  dustGeo.setAttribute("color", new THREE.BufferAttribute(pCol, 3));
  const dust = new THREE.Points(dustGeo, new THREE.PointsMaterial({ size: 0.06, vertexColors: true, transparent: true, opacity: 0.8, blending: THREE.AdditiveBlending, depthWrite: false }));
  scene.add(dust);

  // на узком экране предметы уходят вверх и вниз и мельче, чтобы не лезть на текст
  let narrow = false;
  const half = new THREE.Vector2();
  const resize = () => {
    const w = canvas.clientWidth, h = canvas.clientHeight;
    if (!w || !h) return;
    renderer.setSize(w, h, false);
    camera.aspect = w / h;
    narrow = w < 760;
    camera.updateProjectionMatrix();
    const hh = Math.tan(THREE.MathUtils.degToRad(camera.fov / 2)) * camera.position.z;
    half.set(hh * camera.aspect, hh);
  };
  new ResizeObserver(resize).observe(canvas);
  resize();

  const mouse = { x: 0, y: 0, tx: 0, ty: 0 };
  addEventListener("pointermove", (e) => { mouse.tx = e.clientX / innerWidth - 0.5; mouse.ty = e.clientY / innerHeight - 0.5; }, { passive: true });
  let boost = 0;
  const hit = () => { boost = 1; };

  let visible = false, running = false, last = performance.now(), t = 0;
  new IntersectionObserver(([e]) => { visible = e.isIntersecting; kick(); }, { rootMargin: "100px" }).observe(canvas);
  document.addEventListener("visibilitychange", kick);

  function frame(now) {
    running = false;
    const dt = Math.min(0.05, (now - last) / 1000); last = now;
    boost *= 0.97;
    const speed = 1 + boost * 5;
    t += dt * speed;
    mouse.x += (mouse.tx - mouse.x) * 0.05; mouse.y += (mouse.ty - mouse.y) * 0.05;
    // прокрутка: насколько блок прошёл через экран (-1…1)
    const r = canvas.getBoundingClientRect();
    const sk = (r.top + r.height / 2 - innerHeight / 2) / innerHeight;

    for (const o of items) {
      const { home, spin, bob, rot } = o.userData;
      const k = narrow ? Math.min(0.7, half.x / 4) : Math.min(1.1, half.y / 4.2);
      const d = (camera.position.z - home.z) / camera.position.z; // дальше — шире кадр
      const ny = narrow ? Math.sign(home.y || 1) * (0.72 + 0.22 * Math.abs(home.y)) : home.y;
      o.position.set(
        home.x * half.x * d * (narrow ? 0.85 : 1) + mouse.x * (1.2 + home.z * 0.15),
        ny * half.y * d * 0.92 + Math.sin(t * 0.8 + bob) * 0.25 - mouse.y * 0.8 + sk * home.z * 0.4,
        home.z,
      );
      o.rotation.set(rot.x + t * spin[0] + sk * 0.8, rot.y + t * spin[1], rot.z + t * spin[2]);
      o.scale.setScalar((o.userData.s0 ??= o.scale.x) * k);
      if (o.userData.flame) {
        const f = o.userData.flame;
        f.scale.set(1 + Math.sin(t * 17) * 0.12, 1 + Math.sin(t * 23 + 1) * 0.2, 1);
        f.material.opacity = 0.75 + Math.sin(t * 31) * 0.15;
      }
    }
    dust.rotation.y = t * 0.03;
    dust.position.y = Math.sin(t * 0.3) * 0.2;
    lA.intensity = 120 + boost * 200;
    lA.position.x = -6 + mouse.x * 4;

    renderer.render(scene, camera);
    if (!reduce) kick();
  }
  function kick() {
    if (running || (reduce && t > 0) || !visible || document.hidden) return;
    running = true;
    requestAnimationFrame(frame);
  }
  kick();
  return { hit };
}
