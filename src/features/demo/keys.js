// Оверлей нажатых клавиш в стиле HUD: WASD, Shift/Ctrl, пробел, мышь и скорость игрока.
// Рисуется слева по центру высоты, размеры заданы для 1080 по короткой стороне.
// Состояние — битовая маска как в scripts/hud.cjs: W A S D, ЛКМ ПКМ, прыжок, присед, шаг (Shift).

export const K = { W: 1, A: 2, S: 4, D: 8, FIRE: 16, AIM: 32, JUMP: 64, DUCK: 128, WALK: 256 };
const FONT = '"Stratum2", "Stratum2 Bold", "Bahnschrift", "Arial Narrow", sans-serif';
const INK = "#0b0d12", WHITE = "#f2f2f2";
const SPEED_MAX = 250; // бег с ножом
const ACCURATE = 0.34; // ниже трети максимальной скорости выстрел точный — линия зеленеет
const GREEN = "#8fd16a";

function rr(ctx, x, y, w, h, r) {
  ctx.beginPath();
  ctx.moveTo(x + r, y);
  ctx.arcTo(x + w, y, x + w, y + h, r);
  ctx.arcTo(x + w, y + h, x, y + h, r);
  ctx.arcTo(x, y + h, x, y, r);
  ctx.arcTo(x, y, x + w, y, r);
  ctx.closePath();
}

// одна клавиша: отпущенная — тёмное стекло с тонкой рамкой, нажатая — белая с мягким свечением
function key(ctx, x, y, w, h, label, on, k, size = 20) {
  ctx.save();
  rr(ctx, x, y, w, h, 7 * k);
  if (on) {
    ctx.shadowColor = "rgba(255,255,255,.55)";
    ctx.shadowBlur = 16 * k;
    ctx.fillStyle = "rgba(242,242,242,.95)";
    ctx.fill();
    ctx.shadowBlur = 0;
  } else {
    const g = ctx.createLinearGradient(0, y, 0, y + h);
    g.addColorStop(0, "rgba(22,25,32,.62)");
    g.addColorStop(1, "rgba(8,10,14,.62)");
    ctx.fillStyle = g;
    ctx.fill();
    ctx.lineWidth = 1.5 * k;
    ctx.strokeStyle = "rgba(242,242,242,.2)";
    ctx.stroke();
    // нижняя кромка, как у настоящей клавиши
    ctx.fillStyle = "rgba(242,242,242,.1)";
    ctx.fillRect(x + 7 * k, y + h - 3 * k, w - 14 * k, 1.5 * k);
  }
  if (label) {
    ctx.fillStyle = on ? INK : "rgba(242,242,242,.62)";
    ctx.font = `700 ${size * k}px ${FONT}`;
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.fillText(label, x + w / 2, y + h / 2 + 1.5 * k);
  }
  ctx.restore();
}

// мышь: корпус с двумя кнопками и колесом; нажатая кнопка — белая, как клавиши
function mouse(ctx, x, y, w, h, fire, aim, k) {
  const r = w / 2, split = y + h * 0.44;
  ctx.save();
  // корпус
  rr(ctx, x, y, w, h, r);
  const g = ctx.createLinearGradient(0, y, 0, y + h);
  g.addColorStop(0, "rgba(22,25,32,.62)");
  g.addColorStop(1, "rgba(8,10,14,.62)");
  ctx.fillStyle = g;
  ctx.fill();
  ctx.lineWidth = 1.5 * k;
  ctx.strokeStyle = "rgba(242,242,242,.2)";
  ctx.stroke();
  // кнопки — половинки верхней части корпуса
  const btn = (left, on) => {
    ctx.save();
    rr(ctx, x, y, w, h, r);
    ctx.clip();
    ctx.beginPath();
    const gap = 2 * k;
    if (left) ctx.rect(x, y, w / 2 - gap, split - y - gap);
    else ctx.rect(x + w / 2 + gap, y, w / 2 - gap, split - y - gap);
    if (on) {
      ctx.shadowColor = "rgba(255,255,255,.55)";
      ctx.shadowBlur = 16 * k;
      ctx.fillStyle = "rgba(242,242,242,.95)";
    } else {
      ctx.fillStyle = "rgba(242,242,242,.06)";
    }
    ctx.fill();
    ctx.restore();
  };
  btn(true, fire);
  btn(false, aim);
  // колесо
  ctx.fillStyle = "rgba(242,242,242,.45)";
  rr(ctx, x + w / 2 - 2.5 * k, y + h * 0.13, 5 * k, h * 0.18, 2.5 * k);
  ctx.fill();
  ctx.restore();
}

// Рисует оверлей поверх того, что уже на холсте (HUD или пустой кадр).
// s — {keys, speed, trail, shots}: маска клавиш, скорость, история скорости и выстрелы в ней.
export function drawKeys(ctx, s, W, H) {
  if (!s) return;
  const k = Math.min(W, H) / 1080;
  const m = s.keys | 0, on = (b) => (m & b) !== 0;
  const u = 46 * k, gap = 6 * k; // клавиша и зазор
  const block = u * 3 + gap * 2; // ширина WASD
  const mw = 58 * k, mh = 88 * k; // мышь
  const total = block + 18 * k + mw;
  const rowH = [u, u, 30 * k, 22 * k];
  const height = rowH.reduce((a, b) => a + b, 0) + gap * 3 + (GRAPH_H + 8) * k;
  // слева по центру высоты: там в CS2 пусто в любом формате кадра (радар выше, деньги и чат ниже)
  const x0 = 40 * k;
  const y0 = H / 2 - height / 2;

  ctx.save();
  // подложка — тёмный градиент от левого края, как полосы HUD внизу; сверху и снизу мягко гаснет
  const bw = x0 + total + 140 * k, by0 = y0 - 60 * k, bh = height + 120 * k;
  const gx = ctx.createLinearGradient(0, 0, bw, 0);
  gx.addColorStop(0, "rgba(0,0,0,.55)");
  gx.addColorStop(.55, "rgba(0,0,0,.3)");
  gx.addColorStop(1, "rgba(0,0,0,0)");
  ctx.save();
  ctx.beginPath();
  ctx.rect(0, by0, bw, bh);
  ctx.clip();
  ctx.fillStyle = gx;
  ctx.fillRect(0, by0, bw, bh);
  // гасим верх и низ полосы
  ctx.globalCompositeOperation = "destination-out";
  const gy = ctx.createLinearGradient(0, by0, 0, by0 + bh);
  gy.addColorStop(0, "rgba(0,0,0,1)");
  gy.addColorStop(.28, "rgba(0,0,0,0)");
  gy.addColorStop(.72, "rgba(0,0,0,0)");
  gy.addColorStop(1, "rgba(0,0,0,1)");
  ctx.fillStyle = gy;
  ctx.fillRect(0, by0, bw, bh);
  ctx.restore();

  let y = y0;
  key(ctx, x0 + u + gap, y, u, u, "W", on(K.W), k);
  y += u + gap;
  key(ctx, x0, y, u, u, "A", on(K.A), k);
  key(ctx, x0 + u + gap, y, u, u, "S", on(K.S), k);
  key(ctx, x0 + (u + gap) * 2, y, u, u, "D", on(K.D), k);
  y += u + gap;
  const half = (block - gap) / 2;
  key(ctx, x0, y, half, rowH[2], "SHIFT", on(K.WALK), k, 13);
  key(ctx, x0 + half + gap, y, half, rowH[2], "CTRL", on(K.DUCK), k, 13);
  y += rowH[2] + gap;
  key(ctx, x0, y, block, rowH[3], "", on(K.JUMP), k);
  y += rowH[3] + gap;

  // мышь справа, по центру высоты клавиш
  const mx = x0 + block + 18 * k;
  const my = y0 + (y - y0 - gap) / 2 - mh / 2;
  mouse(ctx, mx, my, mw, mh, on(K.FIRE), on(K.AIM), k);

  speedMonitor(ctx, s, x0, y + 4 * k, total, GRAPH_H * k, k);
  ctx.restore();
}

// Скорость как кардиомонитор: линия бежит справа налево, на конце светится точка.
// s.trail — скорости за последние ~1.5 с (старые первыми), s.shots — индексы выстрелов в trail.
// Ниже пунктира скорость «точная»: линия зеленеет, выстрел там — зелёная точка, на бегу — красная.
const GRAPH_H = 52;
function speedMonitor(ctx, s, x, y, w, h, k) {
  const trail = s.trail?.length ? s.trail : [s.speed || 0];
  const numW = 54 * k, gw = w - numW - 8 * k;
  const pad = 6 * k, top = y + pad, bot = y + h - pad;
  const yOf = (v) => bot - (bot - top) * Math.min(1, Math.max(0, v) / SPEED_MAX);
  const xOf = (i) => x + pad + (gw - pad * 2) * (trail.length < 2 ? 1 : i / (trail.length - 1));
  const okV = (v) => v <= SPEED_MAX * ACCURATE;

  // экран монитора
  ctx.save();
  rr(ctx, x, y, gw, h, 7 * k);
  const g = ctx.createLinearGradient(0, y, 0, y + h);
  g.addColorStop(0, "rgba(22,25,32,.62)");
  g.addColorStop(1, "rgba(8,10,14,.62)");
  ctx.fillStyle = g;
  ctx.fill();
  ctx.lineWidth = 1.5 * k;
  ctx.strokeStyle = "rgba(242,242,242,.2)";
  ctx.stroke();
  ctx.clip();
  // сетка, как на мониторе, и пунктир порога точной стрельбы
  ctx.strokeStyle = "rgba(242,242,242,.05)";
  ctx.lineWidth = 1 * k;
  for (let gx = x + 12 * k; gx < x + gw; gx += 12 * k) { ctx.beginPath(); ctx.moveTo(gx, y); ctx.lineTo(gx, y + h); ctx.stroke(); }
  const ty = yOf(SPEED_MAX * ACCURATE);
  ctx.setLineDash([4 * k, 4 * k]);
  ctx.strokeStyle = "rgba(143,209,106,.35)";
  ctx.beginPath(); ctx.moveTo(x, ty); ctx.lineTo(x + gw, ty); ctx.stroke();
  ctx.setLineDash([]);

  // линия: каждый отрезок своим цветом, хвост гаснет
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.lineWidth = 2.4 * k;
  for (let i = 1; i < trail.length; i++) {
    const c = okV(trail[i]) ? GREEN : WHITE;
    ctx.globalAlpha = 0.15 + 0.85 * (i / (trail.length - 1));
    ctx.strokeStyle = c;
    ctx.shadowColor = c;
    ctx.shadowBlur = 8 * k;
    ctx.beginPath();
    ctx.moveTo(xOf(i - 1), yOf(trail[i - 1]));
    ctx.lineTo(xOf(i), yOf(trail[i]));
    ctx.stroke();
  }
  ctx.globalAlpha = 1;
  // выстрелы
  for (const i of s.shots || []) {
    const c = okV(trail[i]) ? GREEN : "#ff4040";
    ctx.fillStyle = c;
    ctx.shadowColor = c;
    ctx.shadowBlur = 10 * k;
    ctx.beginPath(); ctx.arc(xOf(i), yOf(trail[i]), 3.6 * k, 0, Math.PI * 2); ctx.fill();
  }
  // светящаяся голова линии
  const last = trail.length - 1, hc = okV(trail[last]) ? GREEN : WHITE;
  ctx.fillStyle = hc;
  ctx.shadowColor = hc;
  ctx.shadowBlur = 14 * k;
  ctx.beginPath(); ctx.arc(xOf(last), yOf(trail[last]), 4 * k, 0, Math.PI * 2); ctx.fill();
  ctx.restore();

  // число справа, как пульс на мониторе
  const sp = Math.max(0, Math.round(s.speed ?? trail[last]));
  const nc = okV(sp) ? GREEN : WHITE;
  ctx.save();
  ctx.textAlign = "right";
  ctx.textBaseline = "alphabetic";
  ctx.fillStyle = nc;
  ctx.shadowColor = okV(sp) ? "rgba(143,209,106,.5)" : "rgba(0,0,0,.65)";
  ctx.shadowBlur = 8 * k;
  ctx.font = `700 ${30 * k}px ${FONT}`;
  ctx.fillText(String(sp), x + w, y + h * 0.62);
  ctx.shadowBlur = 0;
  ctx.font = `600 ${11 * k}px ${FONT}`;
  ctx.fillStyle = "rgba(242,242,242,.5)";
  ctx.fillText("SPEED", x + w, y + h * 0.62 + 15 * k);
  ctx.restore();
}
