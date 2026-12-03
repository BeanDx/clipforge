// Калькулятор рендера.

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const EN = document.documentElement.lang === "en";
const T = EN
  ? { s: "s", min: "min", h: "h", mb: "MB", gb: "GB", igpu: "Integrated graphics", around: (a, b) => `${a} – ${b}` }
  : { s: "с", min: "мин", h: "ч", mb: "МБ", gb: "ГБ", igpu: "Встроенная графика", around: (a, b) => `от ${a} до ${b}` };

const seg = (el, on) => $$("button", el).forEach((b) => b.addEventListener("click", () => {
  $$("button", el).forEach((x) => x.classList.toggle("on", x === b));
  on(b.dataset.v);
}));

// ====================== калькулятор рендера ======================
// Скорость записи — сколько кадров в секунду игра отдаёт HLAE при 1080p (оценка по классу видеокарты),
// скорость кодировщика — сколько кадров 1080p в секунду собирает ffmpeg (NVENC / AMF / Quick Sync / x264).
const GPUS = [
  ["RTX 5090 / 4090", 320, 480], ["RTX 5080 / 4080", 260, 460], ["RTX 5070 Ti / 4070 Ti", 215, 440], ["RTX 5070 / 4070", 185, 420],
  ["RTX 3080 / 3090", 175, 380], ["RTX 5060 / 4060 / 3070", 145, 380], ["RTX 3060", 110, 360], ["RTX 2060 / 2070", 85, 300],
  ["GTX 1660 / 1650", 58, 240], ["GTX 1060 / 1070", 45, 200],
  ["RX 9070 / 7900", 250, 320], ["RX 7800 XT / 7700 XT", 180, 300], ["RX 6700 XT / 6800", 135, 280], ["RX 7600 / 6600", 100, 260],
  ["Intel Arc B580 / A770", 105, 280], [T.igpu, 20, 60],
];
const RES = { 720: [1280, 720, 12], 1080: [1920, 1080, 20], 1440: [2560, 1440, 40], 2160: [3840, 2160, 80] };
const cc = { gpu: 6, len: 60, res: 1080, fps: 60, slowmo: true, blur: false };

const fmtT = (sec) => {
  sec = Math.round(sec);
  if (sec < 90) return `${sec} ${T.s}`;
  const m = Math.round(sec / 60);
  return m < 60 ? `${m} ${T.min}` : `${Math.floor(m / 60)} ${T.h} ${m % 60} ${T.min}`;
};
const fmtB = (mb) => (mb >= 1024 ? `${(mb / 1024).toFixed(1)} ${T.gb}` : `${Math.max(1, Math.round(mb))} ${T.mb}`);

function calc() {
  const [w, h, mbps] = RES[cc.res];
  const [, capFps, encFps] = GPUS[cc.gpu];
  const px = (1920 * 1080) / (w * h);
  // во сколько раз запись чаще готового видео — как recMult в приложении
  const mult = Math.max(cc.slowmo ? 3 : 1, cc.blur ? Math.max(3, Math.min(6, Math.floor(960 / cc.fps))) : 1);
  const recFps = cc.fps * mult;
  const clips = Math.max(1, Math.round(cc.len / 12));
  const recSecs = cc.len + clips * 3.5; // запас до и после каждого момента
  const frames = recSecs * recFps;
  const rec = frames / (capFps * Math.pow(px, 0.85)) * 1.1 + clips * 4;
  const edit = (cc.len * cc.fps) / (encFps * Math.pow(px, 0.9)) * 1.8 + 10;
  const boot = 50;
  const total = rec + edit + boot;
  $("#ccTime").textContent = `≈ ${fmtT(total)}`;
  $("#ccRange").textContent = T.around(fmtT(total * 0.75), fmtT(total * 1.3));
  $("#ccRec").textContent = fmtT(rec); $("#ccEdit").textContent = fmtT(edit); $("#ccBoot").textContent = fmtT(boot);
  const bar = $("#ccBar");
  bar.style.setProperty("--rec", rec / total); bar.style.setProperty("--edit", edit / total); bar.style.setProperty("--boot", boot / total);
  // готовый файл — битрейт пресета приложения; временное место — как raw_bytes в preflight.rs (GPU: 1,6 бита на пиксель)
  $("#ccSize").textContent = fmtB((cc.len * mbps) / 8);
  const raw = (s) => (w * h * recFps * s * 1.6) / 8 / 1048576;
  $("#ccDisk").textContent = fmtB(raw(Math.min(recSecs, 2 * (12 + 3.5))) + raw(recSecs) * 0.02);
  $("#ccFrames").textContent = Math.round(frames).toLocaleString(EN ? "en-US" : "ru-RU");
  $("#ccLenV").textContent = cc.len >= 60 ? `${Math.floor(cc.len / 60)}:${String(cc.len % 60).padStart(2, "0")}` : `${cc.len} ${T.s}`;
  const t = $("#ccTime"); t.classList.remove("bump"); void t.offsetWidth; t.classList.add("bump");
}
{
  const sel = $("#ccGpu");
  sel.innerHTML = GPUS.map(([n], i) => `<option value="${i}">${n}</option>`).join("");
  sel.value = cc.gpu;
  sel.addEventListener("change", () => { cc.gpu = Number(sel.value); calc(); });
  $("#ccLen").addEventListener("input", (e) => { cc.len = Number(e.target.value); calc(); });
  seg($("#ccRes"), (v) => { cc.res = Number(v); calc(); });
  seg($("#ccFps"), (v) => { cc.fps = Number(v); calc(); });
  $$("#ccFx button").forEach((b) => b.addEventListener("click", () => { cc[b.dataset.k] = !cc[b.dataset.k]; b.classList.toggle("on", cc[b.dataset.k]); calc(); }));
  calc();
}
