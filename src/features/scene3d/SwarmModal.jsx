// Окно «Весь матч на карте» (в коде — «Рой»): все раунды игрока одновременно на одной карте (движок — ./swarm.js).
// Только смотрит: на рендер и настройки не влияет.
import { useEffect, useMemo, useRef, useState } from "react";
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { tr, trError } from "../../i18n";
import { loadMapGeometry } from "./engine";
import { SwarmScene } from "./swarm";
import "./swarm.css";

const DURATIONS = [10, 20, 40]; // весь раунд за столько секунд
const SIDES = [["all", "Обе стороны"], ["2", "T"], ["3", "CT"]];
const RESULTS = [["all", "Все"], ["win", "Победы"], ["loss", "Поражения"]];
const STYLES = [["real", "Макет"], ["holo", "Голограмма"]];
const STYLE_KEY = "cf-swarm-style";
const savedStyle = () => { try { return localStorage.getItem(STYLE_KEY) === "holo" ? "holo" : "real"; } catch { return "real"; } };
// этапы загрузки: доля общего прогресса и подпись. Выгрузка и подготовка карты идут без счётчика —
// там прогресс «оценочный» (подходит к концу этапа, но не перескакивает), остальное — по факту
const STEPS = [
  ["tool", 0.08, "Source 2 Viewer"],
  ["export", 0.42, "Карта из CS2"],
  ["slim", 0.25, "Цвета и сжатие"],
  ["geo", 0.2, "3D-модель"],
  ["rounds", 0.05, "Раунды из демки"],
];
const ease = (sec, tau) => 1 - Math.exp(-sec / tau);
function progressOf(load, now) {
  let total = 0;
  const marks = STEPS.map(([k, w]) => {
    let f = 0;
    if (load.done.has(k)) f = 1;
    else if (load.step === k) {
      const sec = (now - load.since) / 1000;
      f = k === "tool" || k === "geo" ? load.frac : k === "export" ? 0.95 * ease(sec, 14) : k === "slim" ? 0.95 * ease(sec, 8) : 0.9 * ease(sec, 1.2);
    }
    total += w * f;
    return f;
  });
  return { total: Math.min(0.999, total), marks };
}
const clock = (s) => `${Math.floor(Math.max(0, s) / 60)}:${String(Math.floor(Math.max(0, s) % 60)).padStart(2, "0")}`;

const done_ = ([, d, t]) => (t ? Math.min(1, d / t) : 0);
const done_mb = ([, d]) => d;

export default function SwarmModal({ demoPath, steamid, name, map, cs2, onClose }) {
  const canvasRef = useRef(null);
  const sceneRef = useRef(null);
  // загрузка: текущий этап, его доля (если известна) и пройденные этапы
  const [load, setLoad] = useState(() => ({ step: "export", since: performance.now(), frac: 0, done: new Set(), mb: null, evt: false }));
  const [now, setNow] = useState(() => performance.now());
  const [error, setError] = useState("");
  const [data, setData] = useState(null);
  const [mapLabel, setMapLabel] = useState(map || "");
  const [t, setT] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [dur, setDur] = useState(20);
  const [side, setSide] = useState("all");
  const [result, setResult] = useState("all");
  const [focus, setFocus] = useState(-1);
  const [style, setStyle] = useState(savedStyle);
  const [tip, setTip] = useState(null); // { i, x, y }
  const playRef = useRef({ playing: false, t: 0, rate: 1, end: 1 });

  // окно на весь экран: полосы прокрутки программы под ним не нужны (swarm.css, html.swm-open)
  useEffect(() => {
    document.documentElement.classList.add("swm-open");
    return () => document.documentElement.classList.remove("swm-open");
  }, []);

  useEffect(() => {
    let dead = false;
    const un = listen("scene3d-progress", (e) => {
      const [kind, , total] = e.payload;
      const step = kind === "download" ? "tool" : kind === "slim" ? "slim" : "export";
      setLoad((l) => {
        const order = STEPS.findIndex(([k]) => k === step);
        const done = new Set(l.done);
        STEPS.slice(0, order).forEach(([k]) => { if (k !== "tool" || l.step === "tool") done.add(k); });
        return { step, since: l.step === step ? l.since : performance.now(), frac: kind === "download" && total ? done_(e.payload) : 0, done, mb: kind === "download" ? [Math.round(done_mb(e.payload)), Math.round(total) || null] : null, evt: true };
      });
    });
    const scene = new SwarmScene(canvasRef.current);
    sceneRef.current = scene;
    (async () => {
      try {
        let m = map;
        if (!m) m = await invoke("demo_header", { path: demoPath }).catch(() => "");
        if (!m) throw new Error(tr("Не удалось узнать карту демки"));
        setMapLabel(m);
        // карта и пути читаются одновременно: путь по демке — секунда-две
        const swarmP = invoke("scene_swarm", { path: demoPath, steamid: String(steamid) }).then(JSON.parse);
        const mapFile = await invoke("scene_map", { cs2, map: m });
        if (dead) return;
        // карта уже была в кэше — выгрузка и подготовка пропущены
        setLoad((l) => ({ step: "geo", since: performance.now(), frac: 0, done: new Set([...l.done, "export", "slim", ...(l.step === "tool" ? ["tool"] : [])]), mb: null, cached: !l.evt }));
        const geo = await loadMapGeometry(convertFileSrc(mapFile), (l, total) => {
          if (!dead && total) setLoad((x) => (x.step === "geo" ? { ...x, frac: l / total } : x));
        });
        if (dead) return;
        setLoad((l) => ({ ...l, step: "rounds", since: performance.now(), frac: 0, done: new Set([...l.done, "geo"]) }));
        const d = await swarmP;
        if (dead) return;
        if (!d.rounds.length) throw new Error(tr("В демке не нашлось раундов этого игрока"));
        scene.setMap(geo);
        scene.setData(d);
        playRef.current.end = scene.length + 1.5;
        setData(d);
        // пауза на наезд камеры, потом рой стартует
        setTimeout(() => { if (!dead) setPlaying(true); }, 900);
      } catch (e) {
        if (!dead) setError(trError(String(e?.message || e)));
      }
    })();
    const ro = new ResizeObserver(() => scene.resize());
    ro.observe(canvasRef.current.parentElement);
    return () => {
      dead = true;
      ro.disconnect();
      un.then((f) => f());
      scene.dispose();
      sceneRef.current = null;
    };
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // пока грузится — часы для оценочного прогресса
  useEffect(() => {
    if (data || error) return;
    const id = setInterval(() => setNow(performance.now()), 80);
    return () => clearInterval(id);
  }, [data, error]);

  const length = data ? Math.max(1, ...data.rounds.map((r) => r.len)) : 1;
  useEffect(() => { playRef.current.playing = playing; playRef.current.rate = length / dur; }, [playing, dur, length]);

  useEffect(() => {
    if (!data) return;
    let raf = 0, last = performance.now(), shown = 0;
    const step = (now) => {
      raf = requestAnimationFrame(step);
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      const p = playRef.current;
      if (!p.playing) return;
      p.t = Math.min(p.end, p.t + dt * p.rate);
      sceneRef.current?.setTime(p.t);
      if (now - shown > 50 || p.t >= p.end) { shown = now; setT(p.t); }
      if (p.t >= p.end) setPlaying(false);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [data]);

  const keep = useMemo(() => (r) => (side === "all" || String(r.side) === side)
    && (result === "all" || (result === "win" ? r.win === true : r.win === false)), [side, result]);
  useEffect(() => { sceneRef.current?.setFilter(keep); }, [keep]);
  useEffect(() => {
    try { localStorage.setItem(STYLE_KEY, style); } catch { /* приватное окно */ }
    if (data) sceneRef.current?.setStyle(style);
  }, [style, data]);

  const seek = (v) => { playRef.current.t = v; sceneRef.current?.setTime(v); setT(v); };
  const toggle = () => {
    if (!data) return;
    if (!playing && playRef.current.t >= playRef.current.end - 0.01) seek(0);
    setPlaying((x) => !x);
  };

  useEffect(() => {
    const onKey = (e) => {
      if (e.key === "Escape") onClose();
      else if (!data) return;
      else if (e.key === " ") { e.preventDefault(); toggle(); }
      else if (e.key === "ArrowLeft") seek(Math.max(0, playRef.current.t - 2));
      else if (e.key === "ArrowRight") seek(Math.min(playRef.current.end, playRef.current.t + 2));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const shown = data ? data.rounds.filter(keep) : [];
  const live = {
    alive: shown.filter((r) => t > 0 && (r.died == null ? t < (r.p.length - 1) * (data.step / 64) : t < r.died)).length,
    kills: shown.reduce((s, r) => s + r.kills.filter((k) => k.t <= t).length, 0),
    deaths: shown.filter((r) => r.died != null && r.died <= t).length,
    wins: shown.filter((r) => r.win === true).length,
  };
  // плотность по секундам раунда: где чаще убиваешь (вверх) и где умираешь (вниз)
  const bins = useMemo(() => {
    const n = Math.ceil(length / 2);
    const k = new Array(n).fill(0), d = new Array(n).fill(0);
    for (const r of shown) {
      for (const x of r.kills) k[Math.min(n - 1, Math.floor(x.t / 2))]++;
      if (r.died != null) d[Math.min(n - 1, Math.floor(r.died / 2))]++;
    }
    return { n, k, d, max: Math.max(1, ...k, ...d) };
  }, [data, keep, length]); // eslint-disable-line react-hooks/exhaustive-deps

  const onMove = (e) => {
    const i = sceneRef.current?.pick(e.clientX, e.clientY) ?? -1;
    const box = e.currentTarget.getBoundingClientRect();
    setTip(i >= 0 ? { i, x: e.clientX - box.left, y: e.clientY - box.top } : null);
  };
  const focused = focus >= 0 ? focus : tip?.i ?? -1;
  useEffect(() => { sceneRef.current?.setFocus(focused); }, [focused]);
  const fr = data && focused >= 0 ? data.rounds[focused] : null;
  const sideName = (s) => (s === 2 ? "T" : "CT");
  const resultText = (r) => (r.win === true ? tr("победа") : r.win === false ? tr("поражение") : "");
  const fate = (r) => (r.died != null ? tr("погиб на {0} от {1}", clock(r.died), r.killer || "?") : tr("дожил до конца"));

  return (
    <div className="swm" role="dialog" aria-modal="true" aria-label={tr("Весь матч на карте")}>
      <div className="swm__view" onMouseMove={onMove} onMouseLeave={() => setTip(null)}>
        <canvas ref={canvasRef} />
        <div className="swm__vignette" aria-hidden="true" />

        <header className="swm__title">
          <h2>{tr("Матч на карте")}</h2>
          <p className="mono">
            <b>{name}</b>
            <span>{mapLabel.replace(/^.*[\\/]/, "")}</span>
            {data && <span>{tr("{0} раундов разом", shown.length)}</span>}
          </p>
        </header>

        <button type="button" className="swm__close" onClick={onClose} aria-label={tr("Закрыть")}>×</button>

        {data && (
          <div className="swm__clock" aria-live="off">
            <span className="mono swm__time">{clock(Math.min(t, length))}</span>
            <dl className="mono">
              <div><dt>{tr("в живых")}</dt><dd className="is-alive">{live.alive}<i>/{shown.length}</i></dd></div>
              <div><dt>{tr("киллы")}</dt><dd className="is-kill">{live.kills}</dd></div>
              <div><dt>{tr("смерти")}</dt><dd className="is-death">{live.deaths}</dd></div>
            </dl>
          </div>
        )}

        {data && (
          <aside className="swm__rounds" onMouseLeave={() => setFocus(-1)}>
            {data.rounds.map((r) => {
              const on = keep(r);
              return (
                <button key={r.r} type="button" disabled={!on}
                  className={`swm-r swm-r--${r.side === 2 ? "t" : "ct"} ${r.win === true ? "is-win" : r.win === false ? "is-loss" : ""} ${focused === r.i ? "is-focus" : ""}`}
                  onMouseEnter={() => setFocus(r.i)} onFocus={() => setFocus(r.i)} onBlur={() => setFocus(-1)}>
                  <span className="mono swm-r__n">R{String(r.r).padStart(2, "0")}</span>
                  <span className="swm-r__kills">{r.kills.map((k, j) => <i key={j} className={k.hs ? "is-hs" : ""} />)}</span>
                  <span className={`swm-r__fate ${r.died != null ? "is-dead" : ""}`}>{r.died != null ? "✕" : "●"}</span>
                </button>
              );
            })}
          </aside>
        )}

        {fr && (
          <div className="swm__tip" style={tip && tip.i === focused ? { left: tip.x + 18, top: tip.y + 14 } : { right: 156, top: 120 }}>
            <b className={`mono ${fr.side === 2 ? "is-t" : "is-ct"}`}>R{fr.r} · {sideName(fr.side)}</b>
            {fr.win != null && <span className={fr.win ? "is-win" : "is-loss"}>{resultText(fr)}</span>}
            <span>{fr.kills.length ? tr("{0} килл.: {1}", fr.kills.length, fr.kills.map((k) => k.vn).join(", ")) : tr("без киллов")}</span>
            <span className="dim">{fate(fr)}</span>
          </div>
        )}

        {!data && (
          <div className="swm__wait">
            {error ? <p className="swm__err">{error}</p> : (() => {
              const { total, marks } = progressOf(load, now);
              const R = 54, C = 2 * Math.PI * R;
              const shown = STEPS.filter(([k]) => k !== "tool" || load.step === "tool" || load.done.has("tool"));
              const first = !load.cached && (load.step === "export" || load.step === "slim" || load.step === "tool");
              return (
                <div className="swm-load">
                  <div className="swm-load__ring">
                    <i className="swm-load__orbit swm-load__orbit--t" />
                    <i className="swm-load__orbit swm-load__orbit--ct" />
                    <svg viewBox="0 0 128 128" aria-hidden="true">
                      <defs>
                        <linearGradient id="swm-load-g" x1="0" y1="0" x2="1" y2="1">
                          <stop offset="0" stopColor="#ffa53a" /><stop offset=".5" stopColor="#fff" /><stop offset="1" stopColor="#3fa9ff" />
                        </linearGradient>
                      </defs>
                      <circle cx="64" cy="64" r={R} className="swm-load__track" />
                      <circle cx="64" cy="64" r={R} className="swm-load__bar" style={{ strokeDasharray: C, strokeDashoffset: C * (1 - total) }} />
                    </svg>
                    <span className="swm-load__pct mono" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(total * 100)}>
                      {Math.round(total * 100)}<i>%</i>
                    </span>
                  </div>
                  <ol className="swm-load__steps">
                    {shown.map(([k, , label]) => {
                      const i = STEPS.findIndex(([q]) => q === k);
                      const st = load.done.has(k) ? "done" : load.step === k ? "on" : "wait";
                      return (
                        <li key={k} className={`is-${st}`}>
                          <i className="swm-load__dot">{st === "done" ? "✓" : ""}</i>
                          <span>{tr(label)}</span>
                          {st === "on" && k === "tool" && load.mb && <em className="mono">{load.mb[0]} / {load.mb[1] ?? "?"} {tr("МБ")}</em>}
                          {st === "on" && k !== "tool" && <em className="mono">{Math.round(marks[i] * 100)}%</em>}
                          {st === "done" && load.cached && (k === "export" || k === "slim") && <em className="mono">{tr("из кэша")}</em>}
                        </li>
                      );
                    })}
                  </ol>
                  <p className="swm-load__note">{first ? tr("Карта готовится один раз, дальше открывается за секунды") : tr("Почти готово")}</p>
                </div>
              );
            })()}
          </div>
        )}

        {data && (
          <div className="swm__bar">
            <button type="button" className="swm__play" onClick={toggle} aria-label={playing ? tr("Пауза") : tr("Играть")}>
              {playing ? <svg viewBox="0 0 16 16"><path d="M4 2h3v12H4zM9 2h3v12H9z" /></svg> : <svg viewBox="0 0 16 16"><path d="M4 2l10 6-10 6z" /></svg>}
            </button>
            <div className="swm__track">
              <svg className="swm__hist" viewBox={`0 0 ${bins.n} 40`} preserveAspectRatio="none" aria-hidden="true">
                {bins.k.map((v, i) => v > 0 && <rect key={`k${i}`} className="k" x={i + 0.12} width={0.76} y={20 - (v / bins.max) * 18} height={(v / bins.max) * 18} />)}
                {bins.d.map((v, i) => v > 0 && <rect key={`d${i}`} className="d" x={i + 0.12} width={0.76} y={21} height={(v / bins.max) * 18} />)}
              </svg>
              <div className="swm__fill" style={{ width: `${(Math.min(t, length) / length) * 100}%` }} />
              <input type="range" min={0} max={length} step={0.01} value={Math.min(t, length)}
                onChange={(e) => seek(Number(e.target.value))} aria-label={tr("Время раунда")} />
            </div>
            <span className="mono swm__len">{clock(length)}</span>
            <div className="swm-seg" role="radiogroup" aria-label={tr("Весь раунд за")}>
              {DURATIONS.map((s) => (
                <button key={s} type="button" role="radio" aria-checked={dur === s} className={dur === s ? "is-on" : ""} onClick={() => setDur(s)}>{tr("{0} с", s)}</button>
              ))}
            </div>
            <div className="swm-seg" role="radiogroup" aria-label={tr("Сторона")}>
              {SIDES.map(([k, l]) => (
                <button key={k} type="button" role="radio" aria-checked={side === k} className={`${side === k ? "is-on" : ""} swm-seg--${k}`} onClick={() => setSide(k)}>{tr(l)}</button>
              ))}
            </div>
            <div className="swm-seg" role="radiogroup" aria-label={tr("Исход раунда")}>
              {RESULTS.map(([k, l]) => (
                <button key={k} type="button" role="radio" aria-checked={result === k} className={result === k ? "is-on" : ""} onClick={() => setResult(k)}>{tr(l)}</button>
              ))}
            </div>
            <div className="swm-seg" role="radiogroup" aria-label={tr("Вид карты")}>
              {STYLES.map(([k, l]) => (
                <button key={k} type="button" role="radio" aria-checked={style === k} className={style === k ? "is-on" : ""} onClick={() => setStyle(k)}>{tr(l)}</button>
              ))}
            </div>
            <button type="button" className="swm__home" onClick={() => sceneRef.current?.recenter()} title={tr("Вернуть вид")} aria-label={tr("Вернуть вид")}>
              <svg viewBox="0 0 16 16"><path d="M8 1v3M8 12v3M1 8h3M12 8h3" /><circle cx="8" cy="8" r="3.2" /></svg>
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
