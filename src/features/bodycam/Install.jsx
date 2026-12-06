// Установка бодикама: шаг 1 — Unreal Engine 5.8 (пользователь ставит сам через Epic Games Launcher),
// шаг 2 — диск, шаг 3 — кнопка, которая копирует проект и собирает карту, руки и соперников из CS2 пользователя
// (src-tauri/src/bodycam_install.rs). Блок виден, пока чего-то не хватает или идёт установка.
import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { tr, trError, useLang } from "../../i18n";
import { STAGES } from "./stages";

const EPIC_UE = "com.epicgames.launcher://ue";
const EPIC_DOWNLOAD = "https://store.epicgames.com/download";
const MIN_FREE_GB = 20;

export default function Install({ Frame, st, cfg, put, paths, onCheck, checking, onBusy, onInstalled }) {
  useLang();
  const [info, setInfo] = useState(null);
  const [run, setRun] = useState(null); // { stage, done, total }
  const [err, setErr] = useState("");
  const dir = cfg.installDir || "";

  const refresh = useCallback(() => invoke("bodycam_install_info", { dir, cs2: paths.cs2 || "" })
    .then((i) => {
      setInfo(i);
      // диск по умолчанию — не системный, где больше всего места
      if (!dir && i.drives.length) {
        const best = [...i.drives].sort((a, b) => (a.root === "C:\\") - (b.root === "C:\\") || b.free_gb - a.free_gb)[0];
        put("installDir", `${best.root}clipforge`);
      }
    }).catch(() => {}), [dir, paths.cs2]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { refresh(); }, [refresh]);
  useEffect(() => {
    const un = listen("bodycam-install", (e) => setRun(e.payload));
    return () => { un.then((f) => f()); };
  }, []);

  const engineOk = !!st.engine;
  const done = new Set(info?.done || []);
  const outdated = new Set(info?.outdated || []);
  const drive = info?.drives.find((d) => dir.toUpperCase().startsWith(d.root.toUpperCase()));
  const lowDisk = drive && drive.free_gb < MIN_FREE_GB && done.size === 0;
  const cs2Ok = info?.cs2_ok;
  const busy = !!run || info?.running;
  useEffect(() => { onBusy?.(busy); }, [busy, onBusy]);
  const canInstall = engineOk && cs2Ok && dir && !lowDisk && !busy;
  // поставлено раньше, а новой версии нужны свежие модели из CS2 — пересобираются только устаревшие этапы
  const updating = outdated.size > 0;
  const partial = !updating && done.size > 0 && done.size < STAGES.length;
  const finished = STAGES.filter(([k]) => done.has(k)).length;

  const start = async () => {
    setErr("");
    setRun({ stage: STAGES.find(([k]) => !done.has(k))?.[0] || "copy", done: 0, total: 0 });
    try {
      const uproject = await invoke("bodycam_install", { job: { dir, engine: cfg.engine, cs2: paths.cs2 || "" } });
      onInstalled(uproject);
    } catch (e) {
      setErr(String(e));
    } finally {
      setRun(null);
      refresh();
    }
  };
  const stop = () => invoke("bodycam_install_cancel").catch(() => {});

  // общий прогресс: пройденные этапы + доля текущего
  const curIdx = run ? STAGES.findIndex(([k]) => k === run.stage) : -1;
  const curPart = run?.total ? run.done / run.total : 0;
  const pct = run?.stage === "done" ? 100 : ((finished + (curIdx >= 0 && !done.has(run.stage) ? curPart : 0)) / STAGES.length) * 100;

  return (
    <Frame title={tr("Установка бодикама")} className="span-2 bc-inst"
      meta={busy ? tr("устанавливаю...") : updating ? tr("обновить: {0}", outdated.size) : partial ? tr("пройдено {0} из {1}", finished, STAGES.length) : tr("~30 мин · ~25 ГБ")}
      help={tr("Карту, руки, оружие и модели игроков нельзя распространять вместе с программой - их делает установка прямо из твоего CS2. Сам Unreal Engine тоже ставится отдельно, через Epic Games Launcher.")}>
      <ol className="bc-inst__steps">
        {/* шаг 1: движок */}
        <li className={`bc-step ${engineOk ? "is-ok" : "is-cur"}`}>
          <span className="bc-step__n mono">{engineOk ? "✓" : "1"}</span>
          <div className="bc-step__body">
            <b>{tr("Unreal Engine {0}", st.need_ver)}</b>
            {engineOk ? (
              <span className="mono dim">{st.engine}{st.engine_ver ? ` · ${st.engine_ver}` : ""}</span>
            ) : (
              <>
                <span className="bc-step__hint">{tr("Движок бесплатный, но его нельзя положить в установщик - поставь его сам, это 5 минут работы и ~60 ГБ на диске.")}</span>
                <ol className="bc-guide">
                  <li>{tr("Установи и открой Epic Games Launcher, войди в аккаунт Epic.")}</li>
                  <li>{tr("Слева - Unreal Engine, сверху вкладка \"Библиотека\".")}</li>
                  <li>{tr("Рядом с \"Версии движка\" нажми \"+\", выбери версию {0} и \"Установить\".", st.need_ver)}</li>
                  <li>{tr("Когда скачается - вернись сюда и нажми \"Проверить снова\".")}</li>
                </ol>
                <div className="bc-step__btns">
                  <button type="button" className="go go--ghost" onClick={() => invoke("bodycam_open", { url: EPIC_UE }).catch((e) => setErr(String(e)))}>{tr("Открыть Epic Launcher")}</button>
                  <button type="button" className="chip" onClick={() => invoke("bodycam_open", { url: EPIC_DOWNLOAD }).catch((e) => setErr(String(e)))}>{tr("Скачать лаунчер")}</button>
                  <button type="button" className="chip" disabled={checking} onClick={onCheck}>{checking ? tr("проверяю...") : tr("Проверить снова")}</button>
                </div>
              </>
            )}
          </div>
        </li>

        {/* шаг 2: диск */}
        <li className={`bc-step ${!engineOk ? "is-off" : "is-cur"}`}>
          <span className="bc-step__n mono">2</span>
          <div className="bc-step__body">
            <b>{tr("Куда поставить")}</b>
            <span className="bc-step__hint">{tr("Нужно ~25 ГБ. Лучше быстрый SSD: Unreal постоянно читает проект во время рендера.")}</span>
            <div className="bc-drives" role="radiogroup" aria-label={tr("Диск")}>
              {(info?.drives || []).map((d) => {
                const on = drive?.root === d.root;
                const small = d.free_gb < MIN_FREE_GB;
                return (
                  <button key={d.root} type="button" role="radio" aria-checked={on} disabled={busy || partial || updating}
                    className={`${on ? "is-on" : ""} ${small ? "is-small" : ""}`} onClick={() => put("installDir", `${d.root}clipforge`)}>
                    <b className="mono">{d.root.replace("\\", "")}</b>
                    <span className="mono">{tr("{0} ГБ свободно", Math.round(d.free_gb))}</span>
                  </button>
                );
              })}
            </div>
            {dir && <span className="mono dim">{dir}\CS2Cine</span>}
            {lowDisk && <span className="bc-step__warn mono">{tr("На этом диске меньше {0} ГБ - выбери другой", MIN_FREE_GB)}</span>}
            {partial && !busy && <span className="mono dim">{tr("Установка уже начата здесь - продолжится с места остановки")}</span>}
          </div>
        </li>

        {/* шаг 3: установка */}
        <li className={`bc-step ${!engineOk ? "is-off" : "is-cur"}`}>
          <span className="bc-step__n mono">3</span>
          <div className="bc-step__body">
            <b>{tr("Собрать из CS2")}</b>
            {info && !cs2Ok && <span className="bc-step__warn mono">{tr("Не найдена CS2 - укажи путь к cs2.exe в \"Настройках\"")}</span>}
            <ul className="bc-stages">
              {STAGES.map(([k, name, hint]) => {
                const isDone = done.has(k);
                const isCur = run?.stage === k && !isDone;
                const state = isDone ? "done" : isCur ? "run" : outdated.has(k) && !err ? "upd" : err && !busy && STAGES.find(([x]) => !done.has(x))?.[0] === k ? "err" : "wait";
                return (
                  <li key={k} className={`bc-stage bc-stage--${state}`}>
                    <i className="bc-stage__ic" aria-hidden="true" />
                    <span className="bc-stage__name">{tr(name)}</span>
                    <span className="bc-stage__hint mono">
                      {isCur && run.total ? `${run.done} / ${run.total}` : isDone ? tr("готово") : outdated.has(k) ? tr("есть новая версия") : tr(hint)}
                    </span>
                    {isCur && <span className="bc-stage__bar"><i style={{ width: `${run.total ? (run.done / run.total) * 100 : 8}%` }} /></span>}
                  </li>
                );
              })}
            </ul>
          </div>
        </li>
      </ol>

      <div className="bc-inst__foot">
        <div className={`meter ${busy ? "is-running" : ""}`} role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(pct)}>
          <div className="meter__track"><div className="meter__fill" style={{ width: `${pct}%` }} /></div>
          <div className="meter__legend mono"><span className="y">{pct.toFixed(0)}%</span><span className="dim">{tr("можно закрыть программу - продолжится с того же места")}</span></div>
        </div>
        {busy ? (
          <button type="button" className="go go--stop" onClick={stop}>{tr("Остановить")}</button>
        ) : (
          <button type="button" className="go" disabled={!canInstall} onClick={start}
            title={!engineOk ? tr("Сначала поставь Unreal Engine {0}", st.need_ver) : !cs2Ok ? tr("Не найдена CS2") : ""}>
            {updating ? tr("Обновить") : partial ? tr("Продолжить установку") : tr("Установить бодикам")}
          </button>
        )}
      </div>
      {err && <p className="mono err">{trError(err)}</p>}
    </Frame>
  );
}
