// Режим «Бодикам» вкладки «Демо»: момент из демки рендерится в Unreal Engine 5 как запись нательной
// камеры — фишай 120°, тряска шага, руки на AK-47, трассеры, объёмный дым, таймстамп в углу.
// Сцену строит проект CS2Cine (src-tauri/src/bodycam.rs), здесь — требования, выбор момента и запуск.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { tr, trError, useLang } from "../../i18n";
import { mapName } from "../match/dossier";
import Scene3DButton from "../scene3d/Scene3DButton";
import Install from "./Install";
import { STAGES as INSTALL_STAGES } from "./stages";
import posterImg from "../../assets/previews/bodycam.webp";
import loopVideo from "../../assets/previews/bodycam.webm";
import "./bodycam.css";

// карты в том же порядке, что в пуле; ready — есть уровень в проекте (bodycam.rs MAPS)
const POOL = ["de_dust2", "de_mirage", "de_inferno", "de_nuke", "de_ancient", "de_anubis", "de_train", "de_overpass"];
const SUPPORTED = ["de_dust2", "de_mirage"];
const KEY = "cf-bodycam";
const DEFAULTS = { engine: "", project: "", installDir: "", quality: "final", shake: 1 };
const load = () => { try { return { ...DEFAULTS, ...JSON.parse(localStorage.getItem(KEY) || "{}") }; } catch { return DEFAULTS; } };
// секунд на кадр по замерам (816 кадров финала ≈ 8 мин на RTX) и время на сборку сцены и прогрев
// замер 2026-12-05: RX 9070 GRE 12 ГБ — финал 0.42 с/кадр, сцена ~30 с, прогрев ~15 с, чистка кадров и ffmpeg ~1 мин
const SEC_PER_FRAME = { draft: 0.15, final: 0.42 };
const OVERHEAD_S = 110;
// финал на том же замере занял ~11.7 из 12.2 ГБ видеопамяти (сам UE ~9.7) и ~9.5 ГБ оперативки
const VRAM_FINAL_GB = 11.5, VRAM_DRAFT_GB = 7.5;
const RAM_OK_GB = 31, RAM_MIN_GB = 15;
// МБ на PNG-кадр: финал 3072×1728, черновик 1920×1080
const MB_PER_FRAME = { draft: 3, final: 7.6 };
const STAGES = {
  export: "Читаю момент из демки",
  scene: "Собираю сцену в Unreal Engine",
  warmup: "Прогреваю шейдеры и свет",
  render: "Рендер кадров",
  fix: "Проверяю кадры",
  sound: "Свожу звук выстрелов",
  encode: "Собираю видео",
  done: "Готово",
};

const fmtDur = (s) => (s >= 60 ? `${Math.floor(s / 60)} ${tr("мин")} ${String(Math.round(s % 60)).padStart(2, "0")} ${tr("с")}` : `${Math.round(s)} ${tr("с")}`);

function Req({ state, title, detail, fix, children }) {
  return (
    <li className={`bc-req bc-req--${state}`}>
      <i className="bc-req__dot" aria-hidden="true" />
      <div className="bc-req__body">
        <b>{title}</b>
        {detail && <span className="mono dim">{detail}</span>}
        {fix && state !== "ok" && <span className="bc-req__fix">{fix}</span>}
        {children}
      </div>
      <span className="bc-req__tag mono">{state === "ok" ? tr("есть") : state === "warn" ? tr("внимание") : tr("нужно")}</span>
    </li>
  );
}

export default function Bodycam({ Frame, Slider, demo, demoTitle, opening, info, players, playerId, setPlayerId, clips, archive, onOpenDemo, onPickFile, paths, fov, onOpenClip }) {
  useLang();
  const [cfg, setCfg] = useState(load);
  useEffect(() => { try { localStorage.setItem(KEY, JSON.stringify(cfg)); } catch { /* приватный режим */ } }, [cfg]);
  const put = (k, v) => setCfg((c) => ({ ...c, [k]: v }));

  const [st, setSt] = useState(null);
  const [run, setRun] = useState(null); // { stage, done, total, r0 — начало кадров, eta — секунд до конца }
  const [checking, setChecking] = useState(false);
  const mine = useRef(false); // рендер запущен отсюда и ещё ждёт ответа
  const status = useCallback(() => invoke("bodycam_status", { engine: cfg.engine, project: cfg.project, hlae: paths.hlae })
    .then((s) => {
      setSt(s);
      // рендер, начатый до ухода с вкладки, мог кончиться — отпускаем полоску
      if (!s.running && !mine.current) setRun(null);
    }).catch(() => {}), [cfg.engine, cfg.project, paths.hlae]);
  const check = () => { setChecking(true); status().finally(() => setChecking(false)); };
  useEffect(() => {
    status();
    // редактор UE могли закрыть или открыть, пока окно было свёрнуто
    window.addEventListener("focus", status);
    return () => window.removeEventListener("focus", status);
  }, [status]);

  const map = info?.map || "";
  const mapOk = SUPPORTED.includes(map);
  // карта поддерживается, но её уровень ещё не собран в проекте (бодикам ставился до её появления) — нужно «Обновить»
  const mapMissing = mapOk && !!st?.project && !st.maps.includes(map);
  // выбранный момент — раунд; помнится для пары «демка + игрок», при смене выбор сбрасывается
  const pickKey = `${demo?.path}|${playerId}`;
  const [picked, setPicked] = useState({ k: "", r: null });
  const pick = picked.k === pickKey ? picked.r : null;
  const setPick = (r) => setPicked({ k: pickKey, r });
  const sel = clips.find((c) => c.round === pick) || null;

  const [err, setErr] = useState("");
  const [warn, setWarn] = useState("");
  const [result, setResult] = useState(null);
  useEffect(() => {
    const un = [
      listen("bodycam-progress", (e) => {
        const now = Date.now();
        setRun((r) => {
          const n = { ...(r || {}), ...e.payload };
          if (n.stage === "render" && !n.r0) n.r0 = now - 1;
          n.eta = n.stage === "render" && n.done > 3 && n.total ? ((now - n.r0) / 1000 / n.done) * (n.total - n.done) : null;
          return n;
        });
      }),
      listen("bodycam-warning", (e) => setWarn(String(e.payload))),
    ];
    return () => { un.forEach((p) => p.then((f) => f())); };
  }, []);
  // рендер, начатый до перехода на другую вкладку, продолжает идти: полоска появится с первым событием

  const frames = sel ? Math.round(((sel.end - sel.start) / 64) * 30) + 1 : 0;
  const estS = frames * SEC_PER_FRAME[cfg.quality] + OVERHEAD_S;
  const needGb = (frames * MB_PER_FRAME[cfg.quality]) / 1000 + 1;

  // требования: ok / warn / bad
  const reqs = useMemo(() => {
    if (!st) return null;
    const verOk = st.engine && st.engine_ver === st.need_ver;
    const vram = st.vram_gb;
    return {
      engine: !st.engine ? "bad" : verOk ? "ok" : "warn",
      project: st.project && st.scripts ? "ok" : "bad",
      hands: st.vm ? "ok" : "bad",
      agents: st.agents ? "ok" : "warn",
      gpu: vram == null ? "warn" : vram >= VRAM_FINAL_GB ? "ok" : vram >= VRAM_DRAFT_GB ? "warn" : "bad",
      ram: st.ram_gb == null ? "warn" : st.ram_gb >= RAM_OK_GB ? "ok" : st.ram_gb >= RAM_MIN_GB ? "warn" : "bad",
      disk: st.free_gb == null ? "warn" : st.free_gb >= Math.max(needGb, 8) ? "ok" : st.free_gb >= needGb ? "warn" : "bad",
      ffmpeg: st.ffmpeg ? "ok" : "bad",
      editor: st.editor_open ? "warn" : "ok",
    };
  }, [st, needGb]);
  // установка нужна, пока нет движка, проекта, рук, соперников или уровня Dust2; во время установки блок не прячем
  const [installing, setInstalling] = useState(false);
  // новой версии программы нужны свежие модели из CS2 (st.update): строка «Обновить» раскрывает тот же блок
  const [showUpdate, setShowUpdate] = useState(false);
  const update = st?.update || [];
  const needInstall = !!st && (installing || (showUpdate && update.length > 0) || !st.engine || !(st.project && st.scripts) || !st.vm || !st.agents || !st.maps.includes("de_dust2"));
  const blocking = !reqs || ["engine", "project", "hands", "ffmpeg"].some((k) => reqs[k] === "bad");
  const allOk = reqs && Object.values(reqs).every((v) => v === "ok");

  const browse = async (k, opts) => {
    const p = await openDialog(opts).catch(() => null);
    if (p) put(k, String(p));
  };

  const start = async () => {
    if (!sel || !demo) return;
    setErr(""); setWarn(""); setResult(null);
    setRun({ stage: "export", done: 0, total: frames });
    mine.current = true;
    try {
      const file = await invoke("bodycam_render", {
        job: {
          demo: demo.path, steamid: String(playerId), start: sel.start, end: sel.end,
          engine: cfg.engine, project: cfg.project, hlae: paths.hlae, cs2: paths.cs2 || "", out: paths.out || "",
          quality: cfg.quality,
          // стиль «Кино / после дождя» всегда, если он установлен в проекте UE; трассеры, смоки и гранаты всегда включены
          style: st?.rain_maps?.includes(map) ? "rain" : "bodycam", shake: cfg.shake, tracers: true, smoke: true, nades: true,
        },
      });
      setResult(file);
    } catch (e) {
      setErr(String(e));
    } finally {
      mine.current = false;
      setRun(null);
      status();
    }
  };
  const stop = () => invoke("bodycam_cancel").catch(() => {});

  const part = run?.total ? Math.min(1, run.done / run.total) : 0;
  const pct = run ? (run.stage === "export" ? 2 : run.stage === "scene" ? 6 : run.stage === "warmup" ? 10
    : run.stage === "render" ? 10 + 80 * part : run.stage === "fix" ? 90 + 3 * part : run.stage === "sound" ? 93 : run.stage === "encode" ? 93 + 7 * part : 100) : result ? 100 : 0;
  // финал на карте, где он не влезает в видеопамять: UE упадёт или будет ползти — советуем черновик
  const weakGpu = st?.vram_gb != null && st.vram_gb < VRAM_FINAL_GB;
  const eta = run?.eta ?? null;

  const okDemos = archive.filter((d) => SUPPORTED.includes(d.info?.map));
  const me = players.find((p) => p.id === playerId);

  return (
    <>
      {/* шапка: что это и как выглядит */}
      <section className="bc-hero span-2">
        <video className="bc-hero__video" src={loopVideo} poster={posterImg} autoPlay muted loop playsInline />
        <div className="bc-hero__shade" />
        <div className="bc-hero__text">
          <span className="bc-hero__rec mono"><i />REC · BWC-X1</span>
          <h2>{tr("Бодикам")} <em className="mono">beta</em></h2>
          <p>{tr("Момент из демки как запись нательной камеры: фишай 120°, тряска шага, руки и оружие из игры, трассеры, объёмный дым и таймстамп в углу. Рендер идёт в Unreal Engine 5 со светом Lumen - это не запись из CS2, а честная пересборка сцены.")}</p>
          <ul className="bc-hero__chips mono">
            <li>Unreal Engine 5.8</li><li>Lumen + RT</li><li>{tr("Руки из CS2")}</li><li>{tr("30 fps · 1080p")}</li>
          </ul>
        </div>
      </section>

      {needInstall ? (
        <Install Frame={Frame} st={st} cfg={cfg} put={put} paths={paths} onCheck={check} checking={checking}
          onBusy={setInstalling} onInstalled={(uproject) => { put("project", uproject); setShowUpdate(false); status(); }} />
      ) : update.length > 0 && (
        <section className="bc-upd span-2">
          <i className="bc-upd__dot" aria-hidden="true" />
          <span>
            <b>{tr("Для новых возможностей нужно докачать из CS2")}</b>
            <span className="mono dim">{update.map((k) => tr(INSTALL_STAGES.find(([x]) => x === k)?.[1] || k)).join(" · ")}</span>
          </span>
          <span className="mono dim bc-upd__note">{tr("рендер работает и без этого")}</span>
          <button type="button" className="go go--ghost" disabled={!!run}
            onClick={() => { if (st.install_dir) put("installDir", st.install_dir); setShowUpdate(true); }}>{tr("Обновить")}</button>
        </section>
      )}

      {/* требования */}
      <Frame title={tr("Что нужно, чтобы работало")} className="span-2"
        meta={!reqs ? tr("проверяю...") : allOk ? tr("все готово") : blocking ? tr("не все установлено") : tr("можно запускать")}
        help={tr("Рендер идет не в CS2, а в Unreal Engine 5 - поэтому нужен сам движок и проект CS2Cine с картой, руками и материалами. Все проверяется автоматически; после установки чего-то нажми \"Проверить снова\".")}>
        {!reqs ? <p className="dim mono">{tr("смотрю, что установлено...")}</p> : (
          <>
            <ul className="bc-reqs">
              <Req state={reqs.engine} title={`Unreal Engine ${st.need_ver}`}
                detail={st.engine ? `${st.engine}${st.engine_ver ? ` · ${st.engine_ver}` : ""}` : tr("не найден")}
                fix={st.engine ? tr("Проект сделан под {0} - на другой версии ассеты могут не открыться", st.need_ver) : tr("Поставь через Epic Games Launcher → Unreal Engine → Библиотека → + версия {0}. ~60 ГБ", st.need_ver)}>
                <span className="bc-path">
                  <button type="button" className="chip" onClick={() => browse("engine", { directory: true, title: tr("Папка Unreal Engine (UE_5.8)") })}>{tr("Указать папку")}</button>
                  {cfg.engine && <button type="button" className="chip" onClick={() => put("engine", "")}>{tr("Искать сам")}</button>}
                </span>
              </Req>
              <Req state={reqs.project} title={tr("Проект CS2Cine")}
                detail={st.project || tr("не найден")}
                fix={st.project ? tr("В проекте нет Scripts/scene.py, look_bodycam.env или comp_bodycam.txt") : tr("Папка с CS2Cine.uproject: карта, свет, материалы и скрипт сцены")}>
                <span className="bc-path">
                  <button type="button" className="chip" onClick={() => browse("project", { filters: [{ name: "Unreal project", extensions: ["uproject"] }], title: tr("CS2Cine.uproject") })}>{tr("Указать .uproject")}</button>
                  {cfg.project && <button type="button" className="chip" onClick={() => put("project", "")}>{tr("Искать сам")}</button>}
                </span>
              </Req>
              <Req state={reqs.hands} title={tr("Руки CS2: все пушки и нож")}
                detail={st.vm ? tr("viewmodel из игры с анимациями") : tr("нет Content/VM_vm_ak47")}
                fix={tr("Модели рук, перчаток и оружия от первого лица из CS2 - часть проекта CS2Cine")} />
              <Req state={reqs.agents} title={tr("Модели соперников")}
                detail={st.agents ? tr("agent_t с бегом, ходьбой и смертью") : tr("нет анимаций agent_t")}
                fix={tr("Без них рендер пойдет, но соперников в кадре не будет")} />
              <Req state={reqs.gpu} title={tr("Видеокарта")}
                detail={st.gpu ? `${st.gpu}${st.vram_gb ? ` · ${st.vram_gb} ${tr("ГБ")}` : ""}` : tr("не определилась")}
                fix={reqs.gpu === "bad"
                  ? tr("Меньше 8 ГБ видеопамяти: Unreal с Lumen и объемным дымом скорее всего не запустится или упадет посреди рендера")
                  : tr("Финал занимает ~12 ГБ видеопамяти (замер на 12-гиговой карте - заполнена почти вся). На этой карте - только черновик")} />
              <Req state={reqs.ram} title={tr("Оперативная память")}
                detail={st.ram_gb != null ? `${Math.round(st.ram_gb)} ${tr("ГБ")}` : tr("не определилась")}
                fix={reqs.ram === "bad"
                  ? tr("Unreal на рендере берет ~9.5 ГБ - на {0} ГБ вместе с Windows не хватит", Math.round(st.ram_gb))
                  : tr("Unreal на рендере берет ~9.5 ГБ: на 16 ГБ закрой браузер, игру и все тяжелое")} />
              <Req state={reqs.disk} title={tr("Место на диске")}
                detail={st.free_gb != null ? tr("свободно {0} ГБ{1}", st.free_gb, sel ? tr(" · на этот момент нужно ~{0} ГБ", needGb.toFixed(1)) : "") : ""}
                fix={tr("Кадры пишутся в PNG и после сборки видео удаляются, но на время рендера место нужно")} />
              <Req state={reqs.ffmpeg} title="ffmpeg" detail={st.ffmpeg ? tr("для сборки видео") : tr("не найден")}
                fix={tr("Поставь HLAE в \"Настройках\" - ffmpeg идет вместе с ним")} />
              <Req state={reqs.editor} title={tr("Редактор Unreal закрыт")}
                detail={st.editor_open ? tr("редактор сейчас открыт") : tr("ок")}
                fix={tr("Закрой редактор перед рендером: сцена пересобирается и сохраняет уровень карты")} />
            </ul>
            <div className="bc-reqs__foot">
              <button type="button" className="chip" disabled={checking} onClick={check}>{checking ? tr("проверяю...") : tr("Проверить снова")}</button>
            </div>
          </>
        )}
      </Frame>

      {/* карты */}
      <Frame title={tr("Карты")} meta={tr("{0} из {1}", SUPPORTED.length, POOL.length)} className="span-2"
        help={tr("Для каждой карты в Unreal собирается свой уровень: геометрия из CS2, свет, коллизия, материалы. Пока готовы Dust2 и Mirage, остальные добавятся в следующих версиях.")}>
        <ul className="bc-maps">
          {POOL.map((m) => {
            const ready = SUPPORTED.includes(m) && (!st || st.maps.includes(m));
            return (
              <li key={m} className={`bc-map ${ready ? "is-ready" : ""} ${map === m ? "is-cur" : ""}`}>
                <b>{mapName(m)}</b>
                <span className="mono">{ready ? tr("готово") : SUPPORTED.includes(m) ? tr("нет уровня") : tr("скоро")}</span>
              </li>
            );
          })}
        </ul>
      </Frame>

      {/* момент */}
      <Frame title={tr("Момент")} className="span-2"
        meta={demo ? `${mapName(map) || "..."} · ${me?.name || ""}` : tr("демка не открыта")}
        help={tr("Демка и игрок общие с вкладкой \"Демо\". Кнопка 3D покажет момент на карте еще до рендера - тот же путь камеры уйдет в Unreal.")}>
        {demo && (
          <div className="bc-demo">
            <span className="bc-demo__ic" aria-hidden="true" />
            <span className="bc-demo__txt">
              <b className="mono">{demoTitle || demo.name}</b>
              <span className="mono dim">{opening ? tr("открываю...") : `${mapName(map) || "..."} · ${players.length} ${tr("игроков ·")} ${clips.length} ${tr("моментов")}`}</span>
            </span>
            <button type="button" className="chip" onClick={onPickFile}>{tr("Сменить демку")}</button>
          </div>
        )}
        {!demo ? (
          <div className="bc-empty">
            <p>{tr("Открой демку с Dust2 или Mirage - найденные моменты появятся здесь.")}</p>
            <div className="bc-empty__btns">
              <button type="button" className="go go--ghost" onClick={onPickFile}>{tr("Выбрать .dem")}</button>
            </div>
            {okDemos.length > 0 && (
              <ul className="bc-arch">
                {okDemos.slice(0, 6).map((d) => (
                  <li key={d.path}><button type="button" className="chip" onClick={() => onOpenDemo(d.path)}>{d.title || d.file || d.path.split(/[\\/]/).pop()}</button></li>
                ))}
              </ul>
            )}
          </div>
        ) : !map ? (
          <p className="dim mono">{tr("разбираю демку...")}</p>
        ) : !mapOk ? (
          <div className="bc-empty">
            <p>{tr("{0} пока не поддерживается: в Unreal готовы Dust2 и Mirage. Открой демку с одной из них.", mapName(map))}</p>
            <div className="bc-empty__btns">
              <button type="button" className="go go--ghost" onClick={onPickFile}>{tr("Другая демка")}</button>
              {okDemos.slice(0, 4).map((d) => (
                <button key={d.path} type="button" className="chip" onClick={() => onOpenDemo(d.path)}>{d.title || d.file || d.path.split(/[\\/]/).pop()}</button>
              ))}
            </div>
          </div>
        ) : mapMissing && !needInstall ? (
          <div className="bc-empty">
            <p>{tr("Уровень {0} еще не собран в твоем проекте Unreal. Его нужно докачать из CS2: ~2 ГБ, ~15 мин.", mapName(map))}</p>
            <div className="bc-empty__btns">
              {update.length > 0 && <button type="button" className="go" onClick={() => setShowUpdate(true)}>{tr("Докачать карту")}</button>}
              <button type="button" className="go go--ghost" onClick={onPickFile}>{tr("Другая демка")}</button>
            </div>
          </div>
        ) : (
          <>
            {players.length > 0 && (
              <div className="players bc-players" role="radiogroup" aria-label={tr("Игрок")}>
                {players.map((p) => (
                  <button key={p.id} type="button" role="radio" aria-checked={playerId === p.id}
                    className={playerId === p.id ? "is-on" : ""} onClick={() => setPlayerId(p.id)}>
                    <b>{p.name}</b>
                    <span className="mono dim">{p.kills} K</span>
                  </button>
                ))}
              </div>
            )}
            {clips.length === 0 ? (
              <p className="dim">{tr("У этого игрока нет найденных моментов - выбери другого.")}</p>
            ) : (
              <ul className="bc-moments">
                {[...clips].sort((a, b) => a.round - b.round).map((c) => {
                  const sec = (c.end - c.start) / 64;
                  return (
                    <li key={c.round} className={`bc-card bc-card--${c.kind || "skill"} ${pick === c.round ? "is-on" : ""}`}>
                      <button type="button" role="radio" aria-checked={pick === c.round} className="bc-mo" onClick={() => setPick(c.round)}>
                        <span className="bc-mo__top">
                          <span className="bc-mo__round mono">R{String(c.round).padStart(2, "0")}</span>
                          <b className="bc-mo__kills">{c.kills >= 5 ? "ACE" : `${c.kills}K`}</b>
                          {c.clutch > 0 && <span className="bc-mo__tag mono">1v{c.clutch}</span>}
                          {c.hs > 0 && <span className="bc-mo__tag mono">{c.hs} HS</span>}
                          <i className="bc-mo__radio" />
                        </span>
                        <span className="bc-mo__meta mono">{sec.toFixed(1)} {tr("с")} · {Math.round(sec * 30)} {tr("кадров")}</span>
                      </button>
                      <Scene3DButton clip={c} demoPath={demo.path} steamid={playerId} map={map} cs2={paths.cs2} fov={fov} orbitOn={false} />
                    </li>
                  );
                })}
              </ul>
            )}
            <p className="bc-note mono dim">{tr("В руках то же оружие, что в демке: все пушки CS2, нож, гранаты и C4. Dual Berettas пока показываются как Deagle.")}</p>
          </>
        )}
      </Frame>

      {/* настройки */}
      <Frame title={tr("Камера и эффекты")} className="span-2">
        <div className="bc-field bc-field--row">
          <span className="bc-field__label">{tr("Качество")}</span>
          <div className="bc-seg" role="radiogroup" aria-label={tr("Качество")}>
            {[["draft", tr("Черновик"), tr("1080p · быстро")], ["final", tr("Финал"), tr("3K → 1080p · резко")]].map(([k, n, d]) => (
              <button key={k} type="button" role="radio" aria-checked={cfg.quality === k} className={cfg.quality === k ? "is-on" : ""} onClick={() => put("quality", k)}>
                <b>{n}</b><span className="mono">{d}</span>
              </button>
            ))}
          </div>
        </div>
        {weakGpu && cfg.quality === "final" && (
          <p className="bc-weak mono">
            {tr("У видеокарты {0} ГБ, финалу нужно ~12 ГБ: рендер может упасть или идти в разы дольше.", st.vram_gb)}
            <button type="button" className="chip" onClick={() => put("quality", "draft")}>{tr("Черновик")}</button>
          </p>
        )}
        <Slider label={tr("Тряска камеры")} help={tr("Шаги, повороты и отдача: 1 - как настоящая нательная камера, 0 - камера неподвижна на груди")}
          value={cfg.shake} min={0} max={2} step={0.1} onChange={(v) => put("shake", v)} />
      </Frame>

      {/* запуск */}
      <section className="launch span-2 bc-launch">
        <div className="launch__info mono">
          <span>{sel ? tr("R{0} · {1} кадров", sel.round, frames) : tr("момент не выбран")}</span>
          {sel && <span className="dim">≈ {fmtDur(estS)}</span>}
          <span className={`accent ${run ? "pulse" : ""}`}>{run ? tr(STAGES[run.stage] || "") : result ? tr("готово") : tr("ожидание")}</span>
        </div>
        <div className={`meter ${run ? "is-running" : ""}`} role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(pct)}>
          <div className="meter__track">
            <div className="meter__fill" style={{ width: `${pct}%` }} />
            {Array.from({ length: 19 }, (_, i) => <i key={i} style={{ left: `${(i + 1) * 5}%` }} />)}
          </div>
          <div className="meter__legend mono">
            <span className="y">{pct.toFixed(0)}%</span>
            <span className="dim">
              {run?.stage === "render" && run.total ? `${run.done} / ${run.total}` : ""}
              {eta != null ? ` · ${tr("осталось")} ~${fmtDur(eta)}` : ""}
            </span>
          </div>
        </div>
        {run ? (
          <button type="button" className="go go--stop" onClick={stop}>{tr("Остановить")}</button>
        ) : (
          <div className="launch__btns">
            {result && <button type="button" className="go go--ghost" onClick={() => onOpenClip(result)}>{tr("Открыть в хайлайтах")}</button>}
            <button type="button" className="go" disabled={!sel || !mapOk || blocking || st?.editor_open} onClick={start}
              title={st?.editor_open ? tr("Закрой редактор Unreal Engine") : ""}>
              {tr("Рендер в Unreal")}
            </button>
          </div>
        )}
        {warn && <p className="mono bc-warn">{warn}</p>}
        {err && <p className="mono err">{trError(err)}</p>}
      </section>
    </>
  );
}
