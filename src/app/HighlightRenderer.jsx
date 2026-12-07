import { useState, useRef, useMemo, useEffect, useLayoutEffect, useCallback } from "react";
import { createPortal } from "react-dom";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { videoDir, join } from "@tauri-apps/api/path";
import { open as openDialog, save as saveDialog, ask } from "@tauri-apps/plugin-dialog";
import { parseDemo } from "../features/demo/demo";
import { tierOf, tagLabel } from "../features/demo/moments";
import { splitGaps, GAP_DEFAULTS } from "../features/demo/gaps";
import { fontsReady, renderHudFrames } from "../features/demo/hud";
import { SkinsPanel, planForRust, planIsEmpty } from "../features/skins/skins";
import { MusicPanel, MUSIC_DEFAULT, renderLyricFrames, chorusDrops, alignChorusToKill, chainMusic } from "../features/music/music";
import { orbitPath, tailPath } from "../features/demo/cine";
import Scene3DButton from "../features/scene3d/Scene3DButton";
import SwarmButton from "../features/scene3d/SwarmButton";
import Bodycam from "../features/bodycam/Bodycam";
import { lyricStyle } from "../features/music/lyricStyles";
import { MatchDossier, infoSummary, mapName, mapTint } from "../features/match/dossier";
import { drawCard } from "../features/match/card";
import { recordDemo, noteRender, loadHistory, evaluate, topBadges, isOwn } from "../features/profile/badges";
import { CompareModal } from "../features/gallery/CompareModal";
import { Gallery } from "../features/gallery/Gallery";
import { LiveStatus } from "./LiveStatus";
import { RenderCounter } from "./RenderCounter";
import { hitGlobalRenders } from "../features/profile/counter";
import { NightEdit } from "../features/edit/NightEdit";
import { ReelPanel } from "../features/reel/OtherDemos";
import { loadReel, saveReel, reelEntry, entryVoice } from "../features/reel/reel";
import { Home } from "../features/home/Home";
import { FpsOptimizer } from "../features/fps/FpsOptimizer";
import { Profile } from "../features/profile/Profile";
import { Updater, CHECK_EVENT as UPDATE_CHECK } from "../features/update/Updater";
import { SetupWizard } from "../features/setup/SetupWizard";
import { isFirstRun } from "../features/setup/setup";
import { buildSkyEquirect, skyAzOfYaw } from "../features/edit/nightfx";
import { Chicken } from "../features/chicken/Chicken";
import { useChickenPrefs, setChickenPrefs } from "../features/chicken/prefs";
import shotHudMatch from "../assets/previews/hud-match.webp";
import shotHudDemo from "../assets/previews/hud-demo.webp";
import shotHudKeys from "../assets/previews/hud-keys.webp";
import shotHudGame from "../assets/previews/hud-game.webp";
import shotPotato from "../assets/previews/gfx-potato.webp";
import "./highlight-renderer.css";
import "./theme-lumen.css";
import { THEMES, readTheme, applyTheme } from "./theme";
import { WindowControls } from "./WindowControls";
import { version as APP_VERSION } from "../../package.json";

import { tr, trError, getLang, setLang, useLang } from "../i18n";
// «Эдит» — режим вкладки «Демо» (переключатель «Клипы / Эдит»): трек и видео у них общие
const TABS = ["Главная", "Демо", "Бодикам", "Архив", "Хайлайты", "Профиль", "FPS", "Настройки"];
const PROFILE_TAB = TABS.indexOf("Профиль");
const HOME_TAB = TABS.indexOf("Главная");
const DEMO_TAB = TABS.indexOf("Демо");
const BODYCAM_TAB = TABS.indexOf("Бодикам");
const ARCHIVE_TAB = TABS.indexOf("Архив");
const HIGHLIGHTS_TAB = TABS.indexOf("Хайлайты");
const SETTINGS_TAB = TABS.indexOf("Настройки");
const FPS_TAB = TABS.indexOf("FPS");
// иконки вкладок: видны в теме Lumen, где вкладки идут меню слева
const TAB_ICONS = {
  "Главная": "M3 11l9-7 9 7v9a1 1 0 0 1-1 1h-5v-6h-6v6H4a1 1 0 0 1-1-1z",
  "Демо": "M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM10 9l5 3-5 3z",
  "Бодикам": "M6 4h12a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM16.5 7.2v.1",
  "Архив": "M3 5h18v4H3zM5 9v10h14V9M10 13h4",
  "Хайлайты": "M12 3l2.6 5.6 6.1.7-4.5 4.2 1.2 6L12 16.6 6.6 19.5l1.2-6L3.3 9.3l6.1-.7z",
  "Профиль": "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21c1-4 4-6 8-6s7 2 8 6",
  "FPS": "M3.5 17a8.5 8.5 0 1 1 17 0M12 17l4.2-5.2M6.6 12.4l1 .8M12 8.5V10M17.4 12.4l-1 .8",
  "Настройки": "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z",
};

// Вкладки блока «Настройки клипа»
const STUDIO_TABS = [
  { id: "video", label: "Видео", icon: "▶" },
  { id: "effects", label: "Эффекты", icon: "✦" },
  { id: "camera", label: "Камера", icon: "◉" },
  { id: "sound", label: "Звук", icon: "♪" },
  { id: "skins", label: "Скины", icon: "◆" },
];
// версия формата досье: при изменении scripts/info.cjs старый кэш пересчитывается
const INFO_V = 2;
// клавиши, которыми в игре запускается запись (имя для bind в CS2, подпись)
const START_KEYS = [["f10", "F10"], ["f9", "F9"], ["f8", "F8"], ["f7", "F7"], ["f6", "F6"], ["f11", "F11"], ["ins", "Insert"], ["home", "Home"], ["end", "End"], ["pgup", "Page Up"], ["pgdn", "Page Down"]];
const VIDEO_DEFAULT = { aspect: "16:9", resId: "1920x1080", stretch: true };
const FLASH_COLORS = [["pink", "Розовая"], ["white", "Белая"], ["gold", "Золотая"]];
const VOICE_MODES = [["none", "Выключено"], ["all", "Все"], ["team", "Тиммейты"], ["enemy", "Противники"]];

const RESOLUTIONS = [
  { id: "1280x720",  ratio: "16:9", label: "720p",  width: 1280, height: 720,  mbps: 12, crf: 20 },
  { id: "1920x1080", ratio: "16:9", label: "1080p", width: 1920, height: 1080, mbps: 20, crf: 18 },
  { id: "2560x1440", ratio: "16:9", label: "1440p", width: 2560, height: 1440, mbps: 40, crf: 16 },
  { id: "3840x2160", ratio: "16:9", label: "4K",    width: 3840, height: 2160, mbps: 80, crf: 15 },
  { id: "960x720",   ratio: "4:3",  label: "720p",  width: 960,  height: 720,  mbps: 10, crf: 20 },
  { id: "1280x960",  ratio: "4:3",  label: "960p",  width: 1280, height: 960,  mbps: 14, crf: 18 },
  // растянутый 4:3 под Full HD: после растяжки ровно 1920×1080, пиксель в пиксель
  { id: "1440x1080", ratio: "4:3",  label: "1080p", width: 1440, height: 1080, mbps: 16, crf: 17 },
  { id: "1600x1200", ratio: "4:3",  label: "1200p", width: 1600, height: 1200, mbps: 18, crf: 17 },
  { id: "1080x1080", ratio: "1:1",  label: "1080p", width: 1080, height: 1080, mbps: 16, crf: 18 },
  { id: "1080x1920", ratio: "9:16", label: "1080p", width: 1080, height: 1920, mbps: 20, crf: 18 },
  { id: "720x1280",  ratio: "9:16", label: "720p",  width: 720,  height: 1280, mbps: 12, crf: 20 },
];
const RATIOS = ["16:9", "4:3", "1:1", "9:16"];
// субкадров на кадр видео для блюра; потолок частоты записи — как MAX_REC_FPS в render.rs
const BLUR_SAMPLES = [3, 6, 12];
const MAX_REC_FPS = 960;
// во сколько раз запись чаще готового видео (как rec_mult в render.rs)
const recMult = ({ blur, blurSamples, fps, slowmo }) =>
  Math.max(slowmo ? 3 : 1, blur ? Math.max(3, Math.min(blurSamples, Math.floor(MAX_REC_FPS / fps))) : 1);

const DEFAULT_PATHS = {
  hlae: "C:\\Program Files (x86)\\HLAE\\HLAE.exe",
  cs2: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Counter-Strike Global Offensive\\game\\bin\\win64\\cs2.exe",
  out: "", // подставляется при запуске: <папка «Видео» пользователя>\clipforge
};
const LEGACY_OUT = "C:\\Users\\Public\\Videos\\clipforge";

// "2026-10-30_15-40-12" — имя временной папки рендера и префикс готовых клипов
const renderStamp = () => {
  const d = new Date(), p = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}_${p(d.getHours())}-${p(d.getMinutes())}-${p(d.getSeconds())}`;
};

// Чистый кадр — центр скриншота с HUD из матча без нижней полосы HUD (см. .pv img.is-crop)
const CLEAN = "3 / 1";

// Строка килфида поверх чистого кадра: в превью скриншота с ним нет
const KillfeedRow = () => (
  <span className="pv-kf"><b>you</b><i>AK-47</i><b className="pv-kf__t">enemy</b></span>
);

// Режимы интерфейса игры в записи. "game" — настоящий HUD игрока CS2 (mirv_pov, pov.rs),
// "match" — свой HUD ClipForge поверх видео (см. hud.js).
const HUD_MODES = [
  { id: "full", label: "Как в демке",
    help: "Интерфейс наблюдателя остается как есть: панель игрока внизу, деньги, оружие, килфид.",
    preview: <Shot src={shotHudDemo} ratio="360 / 84" /> },
  { id: "killfeed", label: "Только килфид",
    help: "Прячет весь интерфейс, кроме килфида в правом верхнем углу. Чистый кадр для монтажа.",
    preview: <Shot src={shotHudMatch} ratio={CLEAN} crop><KillfeedRow /></Shot> },
  { id: "game", label: "Как в игре",
    help: "Настоящий интерфейс CS2 глазами игрока, как у него в матче: здоровье, броня, патроны, деньги, круглый радар с цветами команды, табло сверху без здоровья и денег соперников. Интерфейса наблюдателя нет. Делает наш хук HLAE с командой mirv_pov, твоя HLAE не меняется.",
    preview: <Shot src={shotHudGame} ratio="874 / 442" /> },
  { id: "match", label: "HUD от ClipForge",
    help: "Интерфейс как у игрока в матче: деньги, здоровье, броня, патроны и оружие, сверху табло со счетом, временем раунда и живыми игроками. Значения берутся из демки и меняются по ходу клипа, килфид остается игровым. На повторах глазами жертв HUD скрыт. Подстраивается под любой формат кадра.",
    preview: <HudZoom src={shotHudMatch} /> },
];

// Настройки клипа (эффекты, камера, голоса, видео, тайминги) переживают рендер и перезапуск —
// читаются один раз при старте, пишутся при каждом изменении (cf-clip)
const FX_DEFAULT = { slowmo: false, damage: false, xray: false, hideDemoUi: true, hud: "full", keys: false, camVictim: true, replayMark: true, replayVoice: false, voiceTail: true, camOrbit: false, killFlash: false, flashColor: "pink", hsZoom: false, rtx: false, ultra: false, potato: false };
const SAVED_CLIP = (() => {
  try { const v = JSON.parse(localStorage.getItem("cf-clip") || "{}"); return v && typeof v === "object" ? v : {}; } catch { return {}; }
})();
const savedOr = (k, def, ok = (v) => typeof v === typeof def) => (ok(SAVED_CLIP[k]) ? SAVED_CLIP[k] : def);
const isObj = (v) => !!v && typeof v === "object";

// «Реакция после раунда» на спавне следующего раунда: через сколько тиков после респавна начинается
// (камера и модели успевают встать на место); длительность выбирается во вкладке «Звук» (tailSecs)
const TAIL_DELAY = 64;
const TAIL_SECS = { min: 2, max: 12, def: 4 };

// Графика записи (вкладка «Эффекты»): как в игре, Кино-графика (ReShade, пресет Cinematic) или
// Мега-качество (свой пресет без зерна + запись в 2 раза больше, render.rs ULTRA_SS)
const GFX = [
  { id: "game", label: "Как в игре", sub: "без обработки · быстрее всего",
    help: "Игра записывается как есть, без ReShade. Самый быстрый рендер." },
  { id: "cine", label: "Кино-графика", sub: "тени, отраженный свет, отражения, кино-цвет",
    help: "Как в пресете Cinematic: игра записывается через ReShade с эффектами по глубине кадра - мягкие тени по углам, цветной свет от стен, отражения на полу и стеклах, свечение и кино-цвет. Ярко и атмосферно, но на стенах бывает зерно. При «Пересобрать без игры» остается как было записано." },
  { id: "ultra", label: "Мега-качество", sub: "2x разрешение · без зерна и лесенок", badge: "MAX",
    help: "Самая чистая картинка. Игра пишется в 2 раза больше нужного и при сборке уменьшается: нет лесенок на краях крыш и проводах, текстуры четче, шум усредняется. ReShade - свой пресет без зерна: мягкие тени без «отраженного света», спокойные отражения, контраст без дымки." },
  { id: "potato", label: "Картошка", sub: "без света и теней", badge: "LOL", shot: shotPotato,
    help: "Графон как в мемных хайлайтах: без света и теней, текстуры мыльные. Включается только на запись, твои настройки CS2 не трогаются." },
];
const gfxOf = (fx) => (fx.potato ? "potato" : fx.rtx ? (fx.ultra ? "ultra" : "cine") : "game");
const gfxFx = (id) => ({ rtx: id === "cine" || id === "ultra", ultra: id === "ultra", potato: id === "potato" });

// Где включается виртуальное разрешение больше экрана — по видеокарте (display.rs ultra_check)
const VSR_STEPS = {
  amd: { name: "AMD Virtual Super Resolution (VSR)", steps: [
    "Открой AMD Software: Adrenalin Edition",
    "Нажми шестеренку справа вверху",
    "Вкладка Display",
    "Включи Virtual Super Resolution",
  ] },
  nvidia: { name: "NVIDIA DSR", steps: [
    "Открой Панель управления NVIDIA",
    "Управление параметрами 3D → Глобальные параметры",
    "DSR - степень: отметь 4.00x",
    "Нажми «Применить»",
  ] },
};

// Под карточками графики: что делает выбранный режим. Для «Мега-качества» — проверка системы
// по шагам: видеокарта, виртуальное разрешение (и как его включить именно на этой карте), что будет при записи
function GfxInfo({ mode, check, onRecheck, rec, out }) {
  const g = GFX.find((x) => x.id === mode);
  if (mode !== "ultra") return <p className="gfx-info gfx-info--plain">{tr(g.help)}</p>;
  const [rw, rh] = rec, [ow, oh] = out;
  const vsr = VSR_STEPS[check?.vendor];
  const ok = check?.fitsNow || !!check?.mode;
  const st = (s) => <i className={`gfx-step__st gfx-step__st--${s}`} aria-hidden="true" />;
  return (
    <div className="gfx-info">
      <p className="gfx-info__lead">{tr(g.help)}</p>
      <ol className="gfx-steps">
        <li className="gfx-step">
          {st(check?.gpu ? "ok" : "info")}
          <div><b>{tr("Видеокарта")}</b><span className="dim">{check?.gpu || (check?.busy ? tr("проверяю...") : tr("не определилась"))}</span></div>
        </li>
        <li className={`gfx-step ${check && !check.busy && !ok ? "is-bad" : ""}`}>
          {st(!check || check.busy ? "info" : ok ? "ok" : "bad")}
          <div>
            <b>{tr("Разрешение больше экрана")}{vsr && <span className="mono dim"> · {vsr.name}</span>}</b>
            {!check || check.busy ? (
              <span className="dim">{tr("проверяю...")}</span>
            ) : check.fitsNow ? (
              <span className="dim">{tr("Экран {0}x{1} и так достаточно большой - ничего включать не нужно.", ...check.screen)}</span>
            ) : check.mode ? (
              <span className="dim">{tr("Включено. На время записи экран станет {0}x{1}, потом вернется {2}x{3}.", ...check.mode, ...(check.screen || ["?", "?"]))}</span>
            ) : vsr ? (
              <>
                <span>{tr("Не включено - без этого игра запишется в обычном разрешении, и двойного качества не будет. Включи один раз:")}</span>
                <ol className="gfx-howto">{vsr.steps.map((s) => <li key={s}>{tr(s)}</li>)}</ol>
                <button type="button" className="chip" onClick={onRecheck}>{tr("Я включил - проверить снова")}</button>
              </>
            ) : (
              <span>{tr("У этой видеокарты нет режимов больше экрана. Мега-качество все равно уберет зерно и дымку, но запись будет в обычном разрешении.")}</span>
            )}
          </div>
        </li>
        <li className="gfx-step">
          {st("info")}
          <div>
            <b>{tr("Что будет при записи")}</b>
            <span className="dim">{tr("Игра пишет {0}x{1}, видео выйдет {2}x{3}. Пока идет запись, экран станет мельче и может подтормаживать - это нормально, потом все вернется.", rw, rh, ow, oh)}</span>
          </div>
        </li>
        <li className="gfx-step">
          {st("info")}
          <div>
            <b>{tr("Время и место")}</b>
            <span className="dim">{tr("Рендер примерно в 3-4 раза дольше обычного: каждый кадр в 4 раза больше. Сырые записи на диске тоже больше.")}</span>
          </div>
        </li>
      </ol>
    </div>
  );
}

const GPU_NAMES ={ h264_nvenc: "NVIDIA NVENC", h264_amf: "AMD AMF", h264_qsv: "Intel Quick Sync" };

const fmtSize = (b) => (b > 1e6 ? (b / 1e6).toFixed(1) + " MB" : (b / 1e3).toFixed(0) + " KB");
const fmtDate = (t) => new Date(t).toLocaleString(getLang() === "en" ? "en-US" : "ru-RU", { day: "2-digit", month: "2-digit", year: "numeric", hour: "2-digit", minute: "2-digit" });

// Архив — только список путей в localStorage; сами .dem-файлы на диске не трогаем.
const loadArchive = () => {
  try { return JSON.parse(localStorage.getItem("cf-demos") || "[]"); } catch { return []; }
};

// Вызов на каждую пару «демка + игрок» с её клипами (в эдите и подборке клипы из разных демок).
// call отдаёт по ответу на клип — они раскладываются обратно в порядок list.
async function perDemo(list, demoOf, sidOf, call) {
  const out = new Array(list.length);
  const keyOf = (c) => `${demoOf(c)}\n${sidOf(c)}`;
  for (const key of new Set(list.map(keyOf))) {
    const idx = list.map((c, i) => (keyOf(c) === key ? i : -1)).filter((i) => i >= 0);
    const got = await call(demoOf(list[idx[0]]), sidOf(list[idx[0]]), idx.map((i) => list[i]));
    idx.forEach((i, k) => { out[i] = got[k]; });
  }
  return out;
}

// Отклик интерфейса, которого нет в CSS: подсветка блока следует за курсором (--mx/--my на .frame)
// и «волна» от точки клика на кнопках. Один делегированный обработчик на всё приложение.
const RIPPLE_SEL = ".go, .chip, .presets button, .ratios button, .players button, .events button, .sk-card, .sk-types button";
function useInteractionFx(rootRef) {
  useEffect(() => {
    const root = rootRef.current;
    if (!root || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    let raf = 0, last = null;
    const move = (e) => {
      last = e;
      if (raf) return;
      raf = requestAnimationFrame(() => {
        raf = 0;
        const f = last.target.closest?.(".frame");
        root.querySelectorAll(".frame.is-lit").forEach((el) => {
          if (el !== f) { el.classList.remove("is-lit"); el.style.removeProperty("--mx"); el.style.removeProperty("--my"); }
        });
        if (!f) return;
        const r = f.getBoundingClientRect();
        f.classList.add("is-lit");
        f.style.setProperty("--mx", `${last.clientX - r.left}px`);
        f.style.setProperty("--my", `${last.clientY - r.top}px`);
      });
    };
    const down = (e) => {
      const b = e.target.closest?.(RIPPLE_SEL);
      // кнопки с «?» не трогаем: overflow: hidden обрезал бы всплывающую подсказку
      if (!b || b.disabled || b.querySelector(".hint")) return;
      const r = b.getBoundingClientRect();
      const s = document.createElement("span");
      s.className = "ripple";
      s.style.setProperty("--x", `${e.clientX - r.left}px`);
      s.style.setProperty("--y", `${e.clientY - r.top}px`);
      s.style.setProperty("--d", `${Math.hypot(r.width, r.height) * 2}px`);
      b.classList.add("ripple-host");
      b.appendChild(s);
      s.addEventListener("animationend", () => s.remove(), { once: true });
    };
    root.addEventListener("pointermove", move, { passive: true });
    root.addEventListener("pointerdown", down);
    return () => { root.removeEventListener("pointermove", move); root.removeEventListener("pointerdown", down); cancelAnimationFrame(raf); };
  }, [rootRef]);
}

// Серый «?» рядом с названием: при наведении показывает короткое описание функции.
// Клик по нему не должен переключать тумблер или кнопку, внутри которой он стоит.
// Превью в подсказке: кадр-пример сверху, поверх — элементы, которых нет на скриншоте.
// crop — показать только верх картинки (кадр без HUD); долю задаёт ratio контейнера.
function Shot({ src, ratio, pos = "center", crop, children }) {
  return (
    <span className="pv" style={{ aspectRatio: ratio }}>
      <img src={src} alt="" className={crop ? "is-crop" : ""} style={{ objectPosition: pos }} />
      {children}
      <em className="pv__tag">{tr("пример")}</em>
    </span>
  );
}

// Две увеличенные полосы низа кадра — левая и правая часть HUD, чтобы его было видно крупно
function HudZoom({ src }) {
  return (
    <span className="pv pv--zoom">
      <span className="pv-zoom" style={{ backgroundImage: `url(${src})`, backgroundPosition: "left bottom" }} />
      <span className="pv-zoom" style={{ backgroundImage: `url(${src})`, backgroundPosition: "right bottom" }} />
      <em className="pv__tag">{tr("пример")}</em>
    </span>
  );
}

// График скорости slow-mo: те же ступени, что в SLOWMO_RAMP в render.rs
function SlowmoCurve() {
  const steps = [[0, 1], [0.24, 0.75], [0.3, 0.5], [0.38, 0.35], [0.62, 0.5], [0.7, 0.75], [0.76, 1], [1, 1]];
  const y = (s) => 8 + (1 - s) * 70;
  const d = steps.map(([x, s], i) => `${i ? "H" : "M"}${x * 300} ${i ? `V${y(s)}` : y(s)}`).join(" ");
  return (
    <span className="pv pv--chart">
      <svg viewBox="0 0 300 92" aria-hidden="true">
        <line x1="150" y1="4" x2="150" y2="80" className="pv-kill" />
        <path d={d} className="pv-curve" />
        <text x="4" y="88">{tr("скорость")}</text>
        <text x="150" y="88" textAnchor="middle" className="pv-kill-t">{tr("килл")}</text>
        <text x="296" y="88" textAnchor="end">×1 → ×0.35 → ×1</text>
      </svg>
    </span>
  );
}

// Окошко подсказки поверх всего (в .app, position: fixed) — для «?» внутри прокручиваемых блоков,
// где обычное окошко обрезалось бы краем прокрутки (заголовки таблицы досье)
// Нижний край того, что прилипло к верху окна: шапки (.topbar) и полосы шагов (.wz). В Lumen .topbar —
// боковое меню во всю высоту окна, его низ — низ окна; это не шапка, поэтому высокие блоки не считаем
function stickyTop() {
  return Math.max(0, ...[".topbar", ".wz"].map((q) => {
    const r = document.querySelector(q)?.getBoundingClientRect();
    return r && r.height < window.innerHeight / 2 ? r.bottom : 0;
  }));
}

function FloatPop({ anchor, children }) {
  const ref = useRef(null);
  useLayoutEffect(() => {
    const el = ref.current;
    const w = el.offsetWidth, h = el.offsetHeight, m = 8;
    const left = Math.min(Math.max(anchor.left + anchor.width / 2 - w / 2, m), window.innerWidth - w - m);
    const header = stickyTop();
    const top = anchor.top - h - 9 >= header + m ? anchor.top - h - 9 : anchor.bottom + 9;
    el.style.left = `${left}px`;
    el.style.top = `${top}px`;
    el.classList.add("is-shown");
  }, [anchor]);
  return createPortal(
    <span ref={ref} className="hint__pop hint__float" role="tooltip"><span className="hint__text">{children}</span></span>,
    document.querySelector(".app") || document.body,
  );
}

function Hint({ text, preview, float }) {
  const popRef = useRef(null);
  const [anchor, setAnchor] = useState(null);
  if (float) {
    return (
      <span className="hint" aria-label={text}
        onMouseEnter={(e) => setAnchor(e.currentTarget.getBoundingClientRect())} onMouseLeave={() => setAnchor(null)}
        onClick={(e) => { e.stopPropagation(); e.preventDefault(); }}>
        ?{anchor && <FloatPop anchor={anchor}>{text}</FloatPop>}
      </span>
    );
  }
  // Окошко центрируется над «?», но сдвигается, чтобы не вылезать за края окна,
  // и открывается вниз, если сверху его закрыла бы шапка. Высокое окошко (с превью), которому
  // не хватает места ни сверху, ни снизу, открывается сбоку от «?» и встаёт между шапкой и панелью.
  const place = (e) => {
    const pop = popRef.current;
    if (!pop) return;
    const r = e.currentTarget.getBoundingClientRect();
    const w = pop.offsetWidth, h = pop.offsetHeight, m = 8;
    const left = r.left + r.width / 2 - w / 2;
    // слева край — не окно, а начало контента: иначе окошко уходит под боковую панель
    const minL = (e.currentTarget.closest("main")?.getBoundingClientRect().left ?? 0) + m;
    const dx = Math.min(Math.max(left, minL), window.innerWidth - w - m) - left;
    // сверху мешают шапка и полоса шагов, снизу — прилипшая панель «Назад / Далее»
    const header = stickyTop();
    const footer = document.querySelector(".wz-nav")?.getBoundingClientRect().top ?? window.innerHeight;
    const above = r.top - 9 - (header + m), below = footer - m - (r.bottom + 9);
    const side = above < h && below < h;
    if (side) {
      // по высоте — по центру «?», но в пределах между шапкой и панелью; справа, если там хватает места
      const top = Math.max(header + m, Math.min(r.top + r.height / 2 - h / 2, footer - m - h));
      pop.style.setProperty("--dy", `${top - r.top}px`);
      pop.classList.toggle("is-left", window.innerWidth - r.right - 9 - m < w && r.left - 9 - m > window.innerWidth - r.right - 9 - m);
    }
    pop.style.setProperty("--dx", `${dx}px`);
    pop.classList.toggle("is-side", side);
    pop.classList.toggle("is-below", !side && above < h && below > above);
  };
  return (
    <span className="hint" aria-label={text} onMouseEnter={place}
      onClick={(e) => { e.stopPropagation(); e.preventDefault(); }}>
      ?<span className={`hint__pop ${preview ? "has-pv" : ""}`} role="tooltip" ref={popRef}>
        {preview}
        <span className="hint__text">{text}</span>
      </span>
    </span>
  );
}

function Frame({ title, meta, help, children, className = "" }) {
  return (
    <section className={`frame ${className}`}>
      <header className="frame__head">
        <h2>{title}{help && <Hint text={help} />}</h2>
        <span className="frame__rule" />
        {meta && <span className="mono dim">{meta}</span>}
      </header>
      {children}
    </section>
  );
}

function Slider({ label, help, value, min, max, step = 1, unit = "", onChange }) {
  const pct = ((value - min) / (max - min)) * 100;
  return (
    <label className="field">
      <span className="field__row">
        <span>{label}{help && <Hint text={help} />}</span>
        <b className="mono accent">{value}{unit}</b>
      </span>
      <input
        type="range" min={min} max={max} step={step} value={value}
        style={{ "--pct": `${pct}%` }}
        onChange={(e) => onChange(+e.target.value)}
      />
      <span className="field__row mono dim"><span>{min}</span><span>{max}</span></span>
    </label>
  );
}

function Toggle({ label, hint, help, preview, checked, onChange, disabled = false }) {
  return (
    <button type="button" role="switch" aria-checked={checked} disabled={disabled}
      className={`toggle ${checked ? "is-on" : ""}`} onClick={() => onChange(!checked)}>
      <span className="toggle__text">
        <span>{label}{help && <Hint text={help} preview={preview} />}</span>
        {hint && <small className="dim">{hint}</small>}
      </span>
      <span className="toggle__track"><i /></span>
    </button>
  );
}

function NumField({ label, value, onChange }) {
  return (
    <label className="num">
      <span className="mono dim">{label}</span>
      <input className="mono" type="number" step="0.1" value={value}
        onChange={(e) => onChange(+e.target.value)} />
    </label>
  );
}

export default function HighlightRenderer() {
  const lang = useLang();
  const [tab, setTab] = useState(0);
  // демки, которые «Главная» передаёт в эдит (кнопка «в эдит»)
  const [editPreset, setEditPreset] = useState(null);
  // вкладка «Демо»: клипы из одной демки или эдит из нескольких
  const [demoMode, setDemoMode] = useState(() => { try { return localStorage.getItem("cf-demo-mode") === "edit" ? "edit" : "clips"; } catch { return "clips"; } });
  useEffect(() => { try { localStorage.setItem("cf-demo-mode", demoMode); } catch { /* приватный режим */ } }, [demoMode]);
  const openEdit = () => { setDemoMode("edit"); setTab(DEMO_TAB); };
  const [openClip, setOpenClip] = useState(null); // клип, который надо открыть в «Хайлайтах»

  // Рамка активной вкладки — один элемент, который переезжает под нужную кнопку.
  const tabRefs = useRef([]);
  const [ink, setInk] = useState(null);
  useLayoutEffect(() => {
    const measure = () => {
      const b = tabRefs.current[tab];
      if (b) setInk({ left: b.offsetLeft, width: b.offsetWidth });
    };
    measure();
    document.fonts?.ready.then(measure); // ширина кнопок меняется после загрузки шрифта
    window.addEventListener("resize", measure);
    // ширина надписей меняется и при смене языка: следим за всеми кнопками — сдвиг соседней тоже двигает рамку
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(measure) : null;
    tabRefs.current.forEach((el) => el && ro?.observe(el));
    return () => { window.removeEventListener("resize", measure); ro?.disconnect(); };
  }, [tab, lang]); // смена языка — новые надписи уже в DOM, меряем сразу
  const [demo, setDemo] = useState(null);
  const [over, setOver] = useState(false);
  const [clips, setClips] = useState([]);
  const [players, setPlayers] = useState([]);
  const [playerId, setPlayerId] = useState(null);
  const [roster, setRoster] = useState([]);
  const [voice, setVoice] = useState(() => savedOr("voice", "none")); // none | all | team | enemy — по умолчанию без голосов
  const [studioTab, setStudioTab] = useState(() => { try { return localStorage.getItem("cf-studio") || "video"; } catch { return "video"; } });
  useEffect(() => { try { localStorage.setItem("cf-studio", studioTab); } catch {} }, [studioTab]);
  const [maxRound, setMaxRound] = useState(24);
  const [parsing, setParsing] = useState(false);
  const [error, setError] = useState("");
  const [paths, setPaths] = useState(() => JSON.parse(localStorage.getItem("cf-paths") || "null") || DEFAULT_PATHS);
  useEffect(() => localStorage.setItem("cf-paths", JSON.stringify(paths)), [paths]);

  // Если HLAE по указанному пути нет (например, настройки сбросились), ищем его в стандартных местах,
  // а не нашли — скачиваем официальную zip-версию (src-tauri/src/hlae.rs): ставить HLAE вручную не нужно.
  // От него зависят запись, ffmpeg (трек, склейка) и поиск GPU-кодировщика.
  const [hlaeReady, setHlaeReady] = useState(false);
  const [hlLoad, setHlLoad] = useState(null); // [скачано, всего] МБ, пока качается
  const [hlErr, setHlErr] = useState("");
  const ensureHlae = useCallback(async () => {
    setHlErr("");
    const un = await listen("hlae-progress", (e) => setHlLoad(e.payload));
    try {
      const found = await invoke("ensure_hlae", { current: paths.hlae });
      setPaths((p) => (p.hlae === found ? p : { ...p, hlae: found }));
      setHlaeReady(true);
      return found;
    } catch (e) { setHlErr(String(e)); throw e; }
    finally { un(); setHlLoad(null); }
  }, [paths.hlae]);
  useEffect(() => { ensureHlae().catch(() => {}); }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // Папка клипов по умолчанию — «Видео»\clipforge. Старый дефолт (Public\Videos) тоже заменяем.
  const [defaultOut, setDefaultOut] = useState("");
  useEffect(() => {
    videoDir().then((v) => join(v, "clipforge")).then((dir) => {
      setDefaultOut(dir);
      setPaths((p) => (!p.out || p.out === LEGACY_OUT ? { ...p, out: dir } : p));
    }).catch(() => {});
  }, []);
  const pickOutDir = async () => {
    const dir = await openDialog({ directory: true, defaultPath: paths.out || defaultOut || undefined });
    if (typeof dir === "string") setPaths((p) => ({ ...p, out: dir }));
  };
  const [startKey, setStartKey] = useState(() => { try { return localStorage.getItem("cf-start-key") || "f10"; } catch { return "f10"; } });
  useEffect(() => { try { localStorage.setItem("cf-start-key", startKey); } catch {} }, [startKey]);
  const [archive, setArchive] = useState(loadArchive);
  useEffect(() => localStorage.setItem("cf-demos", JSON.stringify(archive)), [archive]);
  const [renaming, setRenaming] = useState(null); // path демки, которую переименовываем
  const [archiveOpen, setArchiveOpen] = useState(null); // path демки с раскрытым досье в архиве

  // Досье матча (scripts/info.cjs) считается в фоне после загрузки демки и кэшируется по пути файла
  const [info, setInfo] = useState(null);
  const [infoBusy, setInfoBusy] = useState(false);
  const [faceit, setFaceit] = useState(null);
  const [faceitErr, setFaceitErr] = useState("");
  // мини-режим в трее: крестик прячет окно, статистика матчей пишется дальше (tray.rs)
  const chickPrefs = useChickenPrefs();
  const [theme, setTheme] = useState(readTheme);
  useEffect(() => applyTheme(theme), [theme]);
  // В Lumen вкладка «Клипы» ведёт по шагам: моменты → вкладки настроек клипа → рендер.
  // Новая демка (из архива, с главной, перетаскиванием) начинает с первого шага.
  const wizard = theme === "lumen";
  // Lumen: у «Настроек» в меню слева — подменю по разделам (заголовки карточек). Клик плавно
  // прокручивает к разделу, при прокрутке подсвечивается тот, что сейчас наверху.
  const [subNav, setSubNav] = useState([]);
  const [subOn, setSubOn] = useState(0);
  const subRef = useRef(null);
  const subLock = useRef(false); // после клика держим выбранный пункт, пока пользователь не начнёт листать сам
  useEffect(() => {
    if (!wizard || tab !== SETTINGS_TAB) { setSubNav([]); return; }
    const frames = () => [...document.querySelectorAll("main.grid > .frame")];
    setSubNav(frames().map((f) => f.querySelector(".frame__head h2")?.firstChild?.textContent?.trim() || ""));
    setSubOn(0);
    let raf = 0;
    const update = (el) => {
      const list = frames(), ul = subRef.current;
      if (!list.length || !ul) return;
      const max = el.scrollHeight - el.clientHeight;
      const top0 = el === document.scrollingElement ? 0 : el.getBoundingClientRect().top;
      // где начинается каждый раздел (как при переходе из подменю). Нижние до верха не долистываются
      // и упираются в конец страницы, карточки в одном ряду начинаются вместе — такие точки
      // разносим равномерно, чтобы каждый пункт получил свой отрезок прокрутки
      const s = list.map((f) => Math.min(max, Math.max(0, f.getBoundingClientRect().top - top0 + el.scrollTop - 28)));
      for (let i = 1; i < s.length; i++) s[i] = Math.max(s[i], s[i - 1]);
      for (let a = 0; a < s.length;) {
        let b = a;
        while (b + 1 < s.length && s[b + 1] === s[a]) b++;
        const n = b - a + 1;
        if (n > 1) {
          if (b + 1 < s.length) for (let m = 0; m < n; m++) s[a + m] += ((s[b + 1] - s[a]) * m) / n; // до следующего раздела
          else { const prev = a > 0 ? s[a - 1] : 0, v = s[a]; for (let m = 0; m < n; m++) s[a + m] = prev + ((v - prev) * (m + 1)) / n; } // упёрлись в конец
        }
        a = b + 1;
      }
      // дробный номер раздела по прокрутке: 2.4 — между вторым и третьим
      const y = el.scrollTop;
      let f = 0;
      for (let k = 0; k < s.length - 1; k++) {
        if (y >= s[k + 1]) f = k + 1;
        else if (y > s[k]) { f = k + (y - s[k]) / (s[k + 1] - s[k] || 1); break; }
        else break;
      }
      // полоса в подменю доходит до этой точки между центрами пунктов
      const mid = (li) => li.offsetTop + li.offsetHeight / 2;
      const items = ul.children, lo = Math.floor(f), hi = Math.min(items.length - 1, lo + 1);
      if (!items[lo]) return;
      ul.style.setProperty("--fill", `${mid(items[lo]) + (mid(items[hi]) - mid(items[lo])) * (f - lo)}px`);
      setSubOn(Math.min(items.length - 1, Math.round(f)));
    };
    const onScroll = (e) => {
      const grid = document.querySelector("main.grid");
      const el = e.target instanceof Element ? e.target : document.scrollingElement;
      // своя прокрутка подменю и других списков страницу не листает — их не слушаем
      if (!grid || !el.contains(grid) || subLock.current) return;
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => update(el));
    };
    const unlock = () => { subLock.current = false; };
    document.addEventListener("scroll", onScroll, true);
    addEventListener("wheel", unlock, { passive: true });
    addEventListener("keydown", unlock);
    addEventListener("pointerdown", unlock, true);
    // начальное положение полосы — когда подменю уже нарисовано
    const first = requestAnimationFrame(() => {
      const grid = document.querySelector("main.grid");
      let el = grid?.parentElement;
      while (el && el !== document.body && !(el.scrollHeight > el.clientHeight && /auto|scroll/.test(getComputedStyle(el).overflowY))) el = el.parentElement;
      if (grid) update(el && el !== document.body ? el : document.scrollingElement);
    });
    return () => {
      document.removeEventListener("scroll", onScroll, true);
      removeEventListener("wheel", unlock);
      removeEventListener("keydown", unlock);
      removeEventListener("pointerdown", unlock, true);
      cancelAnimationFrame(raf); cancelAnimationFrame(first);
    };
  }, [wizard, tab, lang]);
  // активный пункт не прячется за краем подменю, если оно прокручивается
  useEffect(() => {
    const ul = subRef.current, li = ul?.children[subOn];
    if (!li) return;
    if (li.offsetTop < ul.scrollTop) ul.scrollTo({ top: li.offsetTop - 8, behavior: "smooth" });
    else if (li.offsetTop + li.offsetHeight > ul.scrollTop + ul.clientHeight) ul.scrollTo({ top: li.offsetTop + li.offsetHeight - ul.clientHeight + 8, behavior: "smooth" });
  }, [subOn]);
  const goSub = (i) => {
    const f = document.querySelectorAll("main.grid > .frame")[i], li = subRef.current?.children[i];
    if (!f) return;
    subLock.current = true;
    f.scrollIntoView({ behavior: "smooth", block: "start" });
    f.classList.remove("frame--flash");
    void f.offsetWidth; // перезапуск анимации подсветки
    f.classList.add("frame--flash");
    if (li) subRef.current.style.setProperty("--fill", `${li.offsetTop + li.offsetHeight / 2}px`);
    setSubOn(i);
  };
  const [step, setStep] = useState(0);
  const [stepDemo, setStepDemo] = useState(null);
  if ((demo?.path ?? null) !== stepDemo) { setStepDemo(demo?.path ?? null); setStep(0); }
  const [closeToTray, setCloseToTray] = useState(() => { try { return localStorage.getItem("cf-close-to-tray") !== "0"; } catch { return true; } });
  useEffect(() => {
    try { localStorage.setItem("cf-close-to-tray", closeToTray ? "1" : "0"); } catch {}
    invoke("set_tray", { closeToTray, labels: {
      show: tr("Открыть clipforge"), quit: tr("Выйти"), tip: tr("clipforge · пишет статистику матчей"),
      hiddenTitle: tr("clipforge работает в трее"),
      hiddenSub: tr("Статистика матчей пишется дальше. Выйти — правой кнопкой по значку в трее"),
    } }).catch(() => {});
  }, [closeToTray, lang]);
  const [autostart, setAutostart] = useState(false);
  useEffect(() => { invoke("autostart_enabled").then(setAutostart).catch(() => {}); }, []);
  const toggleAutostart = (on) => invoke("set_autostart", { on }).then(() => setAutostart(on)).catch((e) => setError(String(e)));
  // сводка системы для «Настроек»: видеокарты с датой драйвера, свободное место, батарея
  const [sysInfo, setSysInfo] = useState(null);
  const [faceitKey, setFaceitKey] = useState(() => { try { return localStorage.getItem("cf-faceit-key") || ""; } catch { return ""; } });
  useEffect(() => { try { localStorage.setItem("cf-faceit-key", faceitKey.trim()); } catch {} }, [faceitKey]);
  // экспериментально: игроки матча из памяти CS2 (src-tauri/src/lobby.rs), по умолчанию выключено
  const [lobbyMem, setLobbyMem] = useState(() => { try { return localStorage.getItem("cf-lobby-mem") === "1"; } catch { return false; } });
  useEffect(() => { try { localStorage.setItem("cf-lobby-mem", lobbyMem ? "1" : "0"); } catch {} }, [lobbyMem]);
  const infoReq = useRef(0);
  const cachedInfo = (path) => { try { return JSON.parse(localStorage.getItem(`cf-info:${path}`) || "null"); } catch { return null; } };
  const saveInfo = (path, i) => { try { localStorage.setItem(`cf-info:${path}`, JSON.stringify(i)); } catch {} };
  const loadInfo = async (path) => {
    const req = ++infoReq.current;
    const cached = cachedInfo(path);
    setInfo(cached); setFaceit(cached?.faceit || null); setFaceitErr("");
    if (cached?.v === INFO_V) return;
    setInfoBusy(true);
    try {
      const i = { ...JSON.parse(await invoke("demo_info", { path })), v: INFO_V };
      if (req !== infoReq.current) return;
      setInfo(i);
      saveInfo(path, i);
      setArchive((list) => list.map((d) => (d.path === path ? { ...d, info: infoSummary(i) } : d)));
    } catch (e) {
      if (req === infoReq.current) setFaceitErr(tr("не удалось разобрать матч: {0}", e));
    } finally {
      if (req === infoReq.current) setInfoBusy(false);
    }
  };
  // уровни FACEIT — только с ключом API (UUID из 36 символов), один раз на демку
  useEffect(() => {
    const key = faceitKey.trim();
    if (!info || !demo || info.faceit || key.length < 32) return;
    let alive = true;
    const path = demo.path;
    invoke("faceit_levels", { key, steamids: info.players.map((p) => p.id) })
      .then((l) => {
        if (!alive) return;
        const i = { ...info, faceit: l };
        setFaceit(l); setInfo(i); saveInfo(path, i);
      })
      .catch((e) => alive && setFaceitErr(String(e)));
    return () => { alive = false; };
  }, [info, faceitKey, demo]); // eslint-disable-line react-hooks/exhaustive-deps
  const [filter, setFilter] = useState({ ace: true, clutch: true, multi: true, skill: true });
  const [momentSort, setMomentSort] = useState(() => { try { return localStorage.getItem("cf-moment-sort") || "score"; } catch { return "score"; } });
  useEffect(() => { try { localStorage.setItem("cf-moment-sort", momentSort); } catch {} }, [momentSort]);
  const [picked, setPicked] = useState(new Set());

  // Номера слотов (1–10) игроков в текущей демке. Определяются автоматически
  // по порядку из parsePlayerInfo (см. scripts/parse.cjs), пользователь их не видит.
  const [slots, setSlots] = useState({});
  const playerSlot = slots[playerId] ?? "";

  const [fps, setFps] = useState(() => savedOr("fps", 120));
  const [blur, setBlur] = useState(() => savedOr("blur", true));
  const [blurSamples, setBlurSamples] = useState(() => savedOr("blurSamples", 3, (v) => BLUR_SAMPLES.includes(v)));
  const [blurShort, setBlurShort] = useState(() => savedOr("blurShort", false));
  const [fov, setFov] = useState(() => savedOr("fov", 90));
  // формат видео по умолчанию (задаётся в «Настройках», переживает перезапуск) — с него стартует каждый клип
  const [videoDefault, setVideoDefault] = useState(() => {
    try { return { ...VIDEO_DEFAULT, ...JSON.parse(localStorage.getItem("cf-video-default") || "{}") }; } catch { return VIDEO_DEFAULT; }
  });
  useEffect(() => { try { localStorage.setItem("cf-video-default", JSON.stringify(videoDefault)); } catch {} }, [videoDefault]);
  const [aspect, setAspect] = useState(() => savedOr("aspect", videoDefault.aspect));
  const [stretch, setStretch] = useState(() => savedOr("stretch", videoDefault.stretch)); // 4:3 — растягивать до 16:9 (как в игре)
  // несколько клипов — склеить в один ролик (по умолчанию да); выбор переживает перезапуск
  const [merge, setMerge] = useState(() => { try { return JSON.parse(localStorage.getItem("cf-merge") || "null") ?? { on: true, keep: false }; } catch { return { on: true, keep: false }; } });
  useEffect(() => { try { localStorage.setItem("cf-merge", JSON.stringify(merge)); } catch {} }, [merge]);
  const [resId, setResId] = useState(() => savedOr("resId", videoDefault.resId));
  // Выбор из других демок (src/features/reel): моменты, выбранные вручную в демке, которую потом
  // сменили. Они рендерятся вместе с выбранными в открытой демке — одним заданием, одним роликом.
  // Вернулся к той демке — её выбор снова на шкале, а из этого списка уходит. Переживает перезапуск.
  const [reel, setReel] = useState(loadReel);
  useEffect(() => saveReel(reel), [reel]);
  const reelRef = useRef(reel);
  reelRef.current = reel;
  // выбор в открытой демке трогали руками — тогда при смене демки он сохраняется (автовыбор
  // лучших в каждой просмотренной демке копиться не должен)
  const touchedRef = useRef(false);
  // выбор, который вернётся, когда загрузится демка: { steamid, rounds }
  const restoreRef = useRef(null);
  const carryRef = useRef(() => {});
  // новый формат по умолчанию сразу применяется и к текущему клипу
  const applyVideoDefault = (patch) => {
    const next = { ...videoDefault, ...patch };
    if (patch.aspect && !RESOLUTIONS.some((r) => r.ratio === next.aspect && r.id === next.resId)) {
      next.resId = RESOLUTIONS.find((r) => r.ratio === next.aspect)?.id;
    }
    setVideoDefault(next);
    setAspect(next.aspect); setResId(next.resId); setStretch(next.stretch);
  };
  const [trim, setTrim] = useState(() => savedOr("trim", true));
  // вырезать беготню между киллами одного момента (src/features/demo/gaps.js)
  const [cutGaps, setCutGaps] = useState(() => { try { return localStorage.getItem("cf-cut-gaps") !== "0"; } catch { return true; } });
  useEffect(() => { try { localStorage.setItem("cf-cut-gaps", cutGaps ? "1" : "0"); } catch { /* без localStorage — только на сессию */ } }, [cutGaps]);
  const [pad, setPad] = useState(() => ({ before: 1.5, after: 2, ...savedOr("pad", {}, isObj) }));
  const [vm, setVm] = useState(() => ({ fov: 68, x: 2.5, y: 0, z: -1.5, bob: false, ...savedOr("vm", {}, isObj) }));
  const [hurts, setHurts] = useState([]);

  // Свой трек и текст песни — по умолчанию выключено, настройки переживают перезапуск
  const [music, setMusic] = useState(() => {
    try { return { ...MUSIC_DEFAULT, ...JSON.parse(localStorage.getItem("cf-music") || "{}") }; } catch { return MUSIC_DEFAULT; }
  });
  useEffect(() => { try { localStorage.setItem("cf-music", JSON.stringify(music)); } catch {} }, [music]);

  // Выбранные скины — свои для каждой демки и игрока, переживают перезапуск
  const skinKey = demo && playerId ? `cf-skins:${demo.path}|${playerId}` : null;
  const [skinPlan, setSkinPlan] = useState({});
  useEffect(() => {
    try { setSkinPlan(skinKey ? JSON.parse(localStorage.getItem(skinKey) || "{}") : {}); } catch { setSkinPlan({}); }
  }, [skinKey]);
  useEffect(() => {
    if (!skinKey) return;
    try { planIsEmpty(skinPlan) ? localStorage.removeItem(skinKey) : localStorage.setItem(skinKey, JSON.stringify(skinPlan)); } catch {}
  }, [skinKey, skinPlan]);
  // «Реакция после раунда»: сколько секунд на спавне от третьего лица, переживает перезапуск
  const [tailSecs, setTailSecs] = useState(() => {
    try { const v = Number(localStorage.getItem("cf-tail-secs")); return v >= TAIL_SECS.min && v <= TAIL_SECS.max ? v : TAIL_SECS.def; } catch { return TAIL_SECS.def; }
  });
  useEffect(() => { try { localStorage.setItem("cf-tail-secs", String(tailSecs)); } catch { /* только на сессию */ } }, [tailSecs]);
  const [fx, setFx] = useState(() => {
    const { atmo, atmoGame, ...f } = savedOr("fx", {}, isObj); // eslint-disable-line no-unused-vars -- «Атмосфера» убрана
    return { ...FX_DEFAULT, ...f };
  });

  // ffmpeg: рядом с HLAE его может не быть (установщик HLAE ставит его отдельно, в zip-версии его нет) —
  // тогда программа сама скачивает свою копию (src-tauri/src/ffmpeg.rs). ffReady — путь, когда готов.
  const [ffReady, setFfReady] = useState(null);
  const [ffLoad, setFfLoad] = useState(null); // [скачано, всего] МБ, пока качается
  const [ffErr, setFfErr] = useState("");
  const ensureFfmpeg = useCallback(async (hl = paths.hlae) => {
    setFfErr("");
    const un = await listen("ffmpeg-progress", (e) => setFfLoad(e.payload));
    try {
      const p = await invoke("ensure_ffmpeg", { hlae: hl });
      setFfReady(p);
      return p;
    } catch (e) { setFfErr(String(e)); throw e; }
    finally { un(); setFfLoad(null); }
  }, [paths.hlae]);
  // ffmpeg ищем только когда HLAE уже на месте: его ffmpeg.ini и папка bin — первые места поиска
  useEffect(() => { if (hlaeReady && paths.hlae) ensureFfmpeg().catch(() => {}); }, [ensureFfmpeg, hlaeReady, paths.hlae]);

  // Аппаратный кодировщик ищем в том же ffmpeg: null — нет, undefined — ещё проверяем.
  const [gpuEnc, setGpuEnc] = useState(undefined);
  const [useGpu, setUseGpu] = useState(() => savedOr("useGpu", true));
  useEffect(() => {
    let alive = true;
    setGpuEnc(undefined);
    if (!ffReady) return;
    invoke("detect_gpu_encoder", { hlae: paths.hlae })
      .then((e) => alive && setGpuEnc(e ?? null))
      .catch(() => alive && setGpuEnc(null));
    return () => { alive = false; };
  }, [paths.hlae, ffReady]);

  useEffect(() => {
    try { localStorage.setItem("cf-clip", JSON.stringify({ fx, voice, fps, blur, blurSamples, blurShort, fov, aspect, stretch, resId, trim, pad, vm, useGpu })); } catch { /* только на сессию */ }
  }, [fx, voice, fps, blur, blurSamples, blurShort, fov, aspect, stretch, resId, trim, pad, vm, useGpu]);

  const resOptions = useMemo(() => RESOLUTIONS.filter((r) => r.ratio === aspect), [aspect]);
  const res = resOptions.find((r) => r.id === resId) ?? resOptions[0];

  // «Мега-качество»: видеокарта, экран и режим VSR/DSR, в который экран переключится под окно игры
  // (двойной кадр) — для панели под карточками графики
  const [ultraCheck, setUltraCheck] = useState(null);
  const askUltra = useCallback(() => invoke("ultra_check", { width: res.width * 2, height: res.height * 2 }), [res.width, res.height]);
  // «Я включил - проверить снова»: пока проверяется — «проверяю...»
  const checkUltra = () => {
    setUltraCheck((c) => ({ ...c, busy: true }));
    askUltra().then(setUltraCheck).catch(() => setUltraCheck(null));
  };
  useEffect(() => {
    if (!(fx.rtx && fx.ultra)) return;
    let alive = true;
    askUltra().then((c) => alive && setUltraCheck(c)).catch(() => alive && setUltraCheck(null));
    return () => { alive = false; };
  }, [fx.rtx, fx.ultra, askUltra]);

  // при смене пропорции переключаемся на первое доступное разрешение в ней
  useEffect(() => {
    if (!resOptions.some((r) => r.id === resId)) setResId(resOptions[0]?.id);
  }, [aspect]); // eslint-disable-line react-hooks/exhaustive-deps

  const [progress, setProgress] = useState(0);
  const [rendering, setRendering] = useState(false);
  const [stage, setStage] = useState(""); // подготовительный шаг до запуска игры (кадры HUD)
  // сырая запись прошлого рендера (для «Пересобрать без игры»); обновляем после каждого рендера
  const [lastRender, setLastRender] = useState(null);
  useEffect(() => {
    if (rendering || !paths.out) return;
    invoke("last_render", { out: paths.out }).then(setLastRender).catch(() => setLastRender(null));
    invoke("compare_list", { out: paths.out }).then(setCompareList).catch(() => setCompareList([]));
  }, [rendering, paths.out]);
  // «До / после» по клипам последнего рендера
  const [compareList, setCompareList] = useState([]);
  const [compareOpen, setCompareOpen] = useState(false);
  const cancelRef = useRef(false); // нажата «Остановить» во время подготовки
  const waitRef = useRef(null); // { resolve, reject } текущего рендера — монтаж ждёт каждую демку
  const fileRef = useRef(null);
  const appRef = useRef(null);
  useInteractionFx(appRef);

  // Ошибка разбора демки — понятным текстом: MalformedMessage и обрыв данных значат битый или недокачанный файл
  const demoError = (path, e) => {
    const msg = String(e?.message || e);
    const file = String(path || "").split(/[\\/]/).pop();
    return /malformed|unexpected end|eof|truncat/i.test(msg)
      ? tr("{0}: файл демки поврежден или недокачан ({1}). Скачай его заново.", file, msg)
      : `${file}: ${msg}`;
  };
  // Демка была сломана и parse.cjs её исправил (scripts/fixdemo.cjs): чем именно — понятным текстом
  const [fixNote, setFixNote] = useState(null);
  const fixText = (f, file) => {
    if (!f) return null;
    const pre = file ? `${file}: ` : "";
    if (f.error) return pre + tr("демка сломана (курица FACEIT), но исправить не вышло: {0}. Закрой CS2 и открой демку снова.", f.error);
    const parts = [];
    if (f.crash?.length) parts.push(f.crash.includes("CChicken") ? tr("курица-питомец в первом тике — CS2 падала на playdemo") : tr("baseline {0} в первом тике — CS2 падала на playdemo", f.crash.join(", ")));
    if (f.text) parts.push(tr("битый текст в событиях: {0}", f.text));
    return pre + tr("🐔 Демка была сломана и исправлена: {0}. Геймплей не изменился.", parts.join("; "));
  };
  // номер последней загрузки: если пока разбиралась одна демка, открыли другую, ответ первой не нужен
  const loadReq = useRef(0);
  // какая демка сейчас открывается: пока она разбирается, прошлую не показываем (заготовка досье вместо неё)
  const [opening, setOpening] = useState(null);
  const loadPath = useCallback(async (path) => {
    if (!path?.toLowerCase().endsWith(".dem")) return;
    const req = ++loadReq.current;
    setError(""); setParsing(true); setFixNote(null); setOpening(path);
    try {
      const raw = JSON.parse(await invoke("parse_demo", { path }));
      if (req !== loadReq.current) return;
      setFixNote(fixText(raw.fixed));
      const r = parseDemo(raw, 64, pad.before, pad.after);
      // выбор в уходящей демке остаётся в рендере; у этой демки — возвращается свой, если был
      carryRef.current(path);
      const saved = reelRef.current.filter((e) => e.demo === path);
      const back = saved.length && r.players.some((p) => p.id === saved[0].clip.steamid) ? saved[0].clip.steamid : null;
      restoreRef.current = back ? { steamid: back, rounds: saved.map((e) => e.clip.round) } : null;
      touchedRef.current = !!back;
      if (saved.length) setReel((l) => l.filter((e) => e.demo !== path));
      setDemo({ path, name: path.split(/[\\/]/).pop(), size: raw.size });
      setClips(r.clips); setPlayers(r.players); setMaxRound(r.maxRound); setRoster(r.roster); setHurts(r.hurts);
      recordDemo({ path, size: raw.size }, r.clips).catch(() => {});
      const auto = {};
      r.players.forEach((p) => { if (p.slot) auto[p.id] = String(p.slot); });
      setSlots(auto);
      setPlayerId(back ?? r.players[0]?.id ?? null);
      setArchive((list) => {
        const prev = list.find((d) => d.path === path);
        const entry = {
          path, file: path.split(/[\\/]/).pop(), title: prev?.title ?? "",
          size: raw.size, clips: r.clips.length, info: prev?.info,
          addedAt: prev?.addedAt ?? Date.now(), openedAt: Date.now(),
        };
        return [entry, ...list.filter((d) => d.path !== path)];
      });
      loadInfo(path);
    } catch (e) { if (req === loadReq.current) setError(demoError(path, e)); }
    if (req === loadReq.current) { setParsing(false); setOpening(null); }
  }, [pad]); // eslint-disable-line react-hooks/exhaustive-deps

  // Пачка демок сразу (выбор нескольких файлов или перетаскивание): каждая разбирается и попадает
  // в архив — оттуда её можно открыть или взять в «Эдит». Битые пропускаются со своей причиной.
  // Одна демка — открывается как раньше.
  const [importing, setImporting] = useState(null); // { i, n, file } пока идёт
  const [importMsg, setImportMsg] = useState(null); // { added, bad: [текст ошибки] }
  const importDemos = useCallback(async (paths) => {
    const list = [...new Set((paths || []).filter((x) => x?.toLowerCase().endsWith(".dem")))];
    if (list.length <= 1) return loadPath(list[0]);
    setImportMsg(null);
    const bad = [], fixed = [];
    let added = 0;
    for (let i = 0; i < list.length; i++) {
      const path = list[i];
      const file = path.split(/[\\/]/).pop();
      setImporting({ i: i + 1, n: list.length, file });
      try {
        const raw = JSON.parse(await invoke("parse_demo", { path }));
        if (raw.fixed) fixed.push(fixText(raw.fixed, file));
        const r = parseDemo(raw, 64, pad.before, pad.after);
        recordDemo({ path, size: raw.size }, r.clips).catch(() => {});
        const map = await invoke("demo_header", { path }).catch(() => "");
        setArchive((arc) => {
          const prev = arc.find((d) => d.path === path);
          const entry = {
            path, file, title: prev?.title ?? "", size: raw.size, clips: r.clips.length,
            info: prev?.info ?? (map ? { map } : undefined),
            addedAt: prev?.addedAt ?? Date.now(), openedAt: prev?.openedAt,
          };
          return [entry, ...arc.filter((d) => d.path !== path)];
        });
        added++;
      } catch (e) { bad.push(demoError(path, e)); }
    }
    setImporting(null);
    setImportMsg({ added, bad, fixed });
    setTab(ARCHIVE_TAB);
  }, [loadPath, pad]); // eslint-disable-line react-hooks/exhaustive-deps

  const openFromArchive = (path) => { setDemoMode("clips"); setTab(DEMO_TAB); loadPath(path); };
  const renameDemo = (path, title) =>
    setArchive((list) => list.map((d) => (d.path === path ? { ...d, title: title.trim() } : d)));
  const removeDemo = (path) => setArchive((list) => list.filter((d) => d.path !== path));
  const demoTitle = demo && (archive.find((d) => d.path === demo.path)?.title || demo.name);
  // открывается другая демка: вместо прошлой — её имя и заготовка досье (карта, если она уже известна архиву)
  const switching = !!opening && opening !== demo?.path;
  const openingEntry = switching ? archive.find((d) => d.path === opening) : null;
  const openingTitle = switching ? (openingEntry?.title || opening.split(/[\\/]/).pop()) : "";
  const openingMap = openingEntry?.info?.map || (switching ? cachedInfo(opening)?.map : "") || "";

  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent((e) => {
      const t = e.payload.type;
      if (t === "over" || t === "enter") setOver(true);
      else if (t === "drop") { setOver(false); importDemos(e.payload.paths); }
      else setOver(false);
    });
    return () => { un.then((f) => f()); };
  }, [importDemos]);

  // можно выбрать сразу несколько демок (Ctrl/Shift): тогда все уйдут в архив
  const pickFile = async () => {
    const f = await openDialog({ multiple: true, filters: [{ name: "CS2 demo", extensions: ["dem"] }] });
    importDemos(Array.isArray(f) ? f : f ? [f] : []);
  };

  const myClips = useMemo(() => clips.filter((c) => c.steamid === playerId), [clips, playerId]);

  // момент открытой демки — со всем, что нужно для рендера без неё (слот, состав, попадания)
  const entryOf = (c) => reelEntry({
    clip: c, demo: demo.path, title: demoTitle, roster, hurts, slot: slots[c.steamid],
    map: info?.map || cachedInfo(demo.path)?.map || archive.find((d) => d.path === demo.path)?.info?.map,
    player: players.find((p) => p.id === c.steamid)?.name,
  });
  // выбранное в открытой демке, по раундам
  const slotOk = (s) => Number.isInteger(Number(s)) && Number(s) >= 1 && Number(s) <= 10;
  const mine = demo ? myClips.filter((c) => picked.has(c.round) && slotOk(slots[c.steamid])).sort((a, b) => a.round - b.round).map(entryOf) : [];
  // при смене демки (loadPath) — выбор открытой, если его трогали, уходит в «другие демки»
  carryRef.current = (nextPath) => {
    if (!demo || demo.path === nextPath || !touchedRef.current) return;
    setReel((l) => [...l.filter((e) => e.demo !== demo.path), ...mine]);
  };
  const others = reel.filter((e) => e.demo !== demo?.path);
  // рендер из нескольких демок: всё выбранное в других демках плюс выбранное в открытой
  const multi = others.length > 0;
  const allPicked = [...others, ...mine];
  // скины: для каждой пары «демка + игрок» — план, выбранный у той демки на вкладке «Скины»
  const reelSkins = (list) => {
    const seen = new Map();
    for (const e of list) {
      const k = `${e.demo}|${e.clip.steamid}`;
      if (seen.has(k)) continue;
      let plan = null;
      try { plan = JSON.parse(localStorage.getItem(`cf-skins:${k}`) || "null"); } catch { /* нет плана */ }
      seen.set(k, plan && !planIsEmpty(plan) ? { demo: e.demo, steamid: e.clip.steamid, plan } : null);
    }
    return [...seen.values()].filter(Boolean);
  };
  const nClips = multi ? allPicked.length : picked.size;
  // «Пересобрать без игры» — только если прошлая запись сделана из тех же демок, что выбраны сейчас
  // (в старых записях демок нет — для них кнопку не показываем)
  const pickedDemos = new Set(multi ? allPicked.map((e) => e.demo) : demo ? [demo.path] : []);
  const lastDemos = new Set(lastRender?.demos || []);
  const reuseFits = !!lastRender && lastDemos.size > 0 && lastDemos.size === pickedDemos.size
    && [...lastDemos].every((d) => pickedDemos.has(d));
  const nDemos = new Set(allPicked.map((e) => e.demo)).size;
  // карточка игрока (src/card.js): превью в окне, сохранить PNG или скопировать в буфер для Discord
  const [card, setCard] = useState(null);
  const [cardMsg, setCardMsg] = useState("");
  const makeCard = async () => {
    const p = info?.players.find((x) => x.id === playerId) || info?.players[0];
    if (!p) return;
    // бейджи — только на карточке своего аккаунта
    const badges = (await isOwn(p.id)) ? topBadges(evaluate(await loadHistory())) : [];
    const cv = await drawCard({ info, player: p, faceit, badges });
    const blob = await new Promise((r) => cv.toBlob(r, "image/png"));
    setCardMsg("");
    setCard((c) => {
      if (c) URL.revokeObjectURL(c.url);
      return { url: URL.createObjectURL(blob), blob, name: `${info.map}_${p.name}.png`.replace(/[\\/:*?"<>|]+/g, "_") };
    });
  };
  const saveCard = async () => {
    const path = await saveDialog({ defaultPath: `${paths.out || defaultOut}\\${card.name}`, filters: [{ name: "PNG", extensions: ["png"] }] });
    if (typeof path !== "string") return;
    try {
      await invoke("save_file", new Uint8Array(await card.blob.arrayBuffer()), { headers: { "x-path": encodeURIComponent(path) } });
      setCardMsg(tr("сохранено · {0}", path.split(/[\\/]/).pop()));
    } catch (e) { setCardMsg(tr("не сохранилось: {0}", e)); }
  };
  const copyCard = async () => {
    try {
      await navigator.clipboard.write([new ClipboardItem({ "image/png": card.blob })]);
      setCardMsg(tr("скопировано - вставь в Discord через Ctrl+V"));
    } catch (e) { setCardMsg(tr("не скопировалось: {0}", e)); }
  };
  useEffect(() => {
    if (!card) return;
    const onKey = (e) => e.key === "Escape" && setCard(null);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [card]);

  const clipCount = useMemo(() => {
    const m = {};
    for (const c of clips) m[c.steamid] = (m[c.steamid] || 0) + 1;
    return m;
  }, [clips]);
  // Диапазоны тиков выбранных клипов — по ним ищем оружие, которое попадёт в кадр
  const pickedRanges = useMemo(() => myClips.filter((c) => picked.has(c.round)).map((c) => [c.start, c.end]), [myClips, picked]);
  // средняя длина выбранных клипов в секундах — под неё подбирается кусок трека с припевом
  const clipLen = pickedRanges.length ? pickedRanges.reduce((s, [a, b]) => s + (b - a), 0) / pickedRanges.length / 64 : 15;
  // Слот — то же число 1–10, что и в spec_player. Маска — бит (slot-1) выставлен
// в 1 для тех, кого нужно слушать. Подтверждённый механизм: tv_listen_voice_indices
// (+ _h для слотов 33–64, нам не нужен) принимает именно такую битовую маску.
const voiceMasks = useMemo(() => {
  if (!playerId || roster.length === 0) return { team: 0, enemy: 0 };
  const self = roster.find((p) => p.id === playerId);
  const maskOf = (list) => list.reduce((m, p) => m | (1 << (p.slot - 1)), 0);
  return {
    team: maskOf(roster.filter((p) => p.team === self?.team)),
    enemy: maskOf(roster.filter((p) => p.team !== self?.team)),
  };
}, [roster, playerId]);

const voicePayload = useMemo(() => {
  if (voice === "team") return { indices: voiceMasks.team, indicesHigh: 0 };
  if (voice === "enemy") return { indices: voiceMasks.enemy, indicesHigh: 0 };
  if (voice === "none") return { indices: 0, indicesHigh: 0 };
  return { indices: -1, indicesHigh: -1 }; // all
}, [voice, voiceMasks]);

  // раунды матча: момент игрока в раунде (если есть) с баллами, метками и видом (src/moments.js)
  const rounds = useMemo(() => Array.from({ length: maxRound }, (_, i) => {
    const c = myClips.find((x) => x.round === i + 1);
    const kind = c ? c.kind || (c.kills >= 5 ? "ace" : "multi") : null;
    return { round: i + 1, kills: c?.kills ?? 0, clutch: c?.clutch ?? 0, ace: kind === "ace", kind,
      score: c?.score ?? (c ? c.kills * 15 : 0), tags: c?.tags ?? (c ? [`${c.kills}K`] : []) };
  }), [myClips, maxRound]);
  // по умолчанию выбраны сильные моменты: эйсы, клатчи и всё от «Топ» (45 баллов) и выше
  const bestRounds = (min = 45) => myClips.filter((c) => c.kind === "ace" || c.kind === "clutch" || (c.score ?? 99) >= min).map((c) => c.round);
  // вернулись к демке, в которой уже выбирали, — её выбор, а не автоматический
  useEffect(() => {
    const back = restoreRef.current;
    if (back && back.steamid === playerId) { restoreRef.current = null; setPicked(new Set(back.rounds)); return; }
    setPicked(new Set(bestRounds()));
  }, [myClips]); // eslint-disable-line react-hooks/exhaustive-deps

  const shown = (r) => !!r.kind && !!filter[r.kind];

  const events = useMemo(() => {
    const l = rounds.filter(shown);
    return momentSort === "score" ? [...l].sort((a, b) => b.score - a.score || a.round - b.round) : l;
  }, [rounds, filter, momentSort]); // eslint-disable-line react-hooks/exhaustive-deps
  const stats = useMemo(() => {
    const s = { ace: 0, clutch: 0, multi: 0, skill: 0 };
    for (const r of rounds) if (r.kind) s[r.kind]++;
    return s;
  }, [rounds]);
  const topScore = Math.max(60, ...rounds.map((r) => r.score));

  // выбор руками — он и сохранится при переходе к другой демке
  const pickRounds = (s) => { touchedRef.current = true; setPicked(s); };
  const toggleRound = (n) => {
    touchedRef.current = true;
    setPicked((p) => { const s = new Set(p); s.has(n) ? s.delete(n) : s.add(n); return s; });
  };

  useEffect(() => {
    const subs = [
      listen("render-progress", (e) => setProgress(e.payload)),
      listen("render-done", () => { noteRender(); hitGlobalRenders(); setRendering(false); setStage(""); setProgress(100); waitRef.current?.resolve(); waitRef.current = null; }),
      // «Смотреть» в уведомлении «хайлайт готов» — открываем клип на вкладке «Хайлайты»
      listen("open-clip", (e) => { setOpenClip(String(e.payload)); setTab(HIGHLIGHTS_TAB); }),
      listen("open-home", () => setTab(HOME_TAB)),
      // рендер собрал не всё (CS2 упала посреди записи): клипы есть, но об обрыве надо сказать
      listen("render-warning", (e) => setError(String(e.payload))),
      listen("render-error", (e) => { setRendering(false); setStage(""); setError(String(e.payload)); waitRef.current?.reject(new Error(String(e.payload))); waitRef.current = null; }),
    ];
    return () => subs.forEach((p) => p.then((f) => f()));
  }, []);

  const validSlot = playerSlot !== "" &&
    Number.isInteger(Number(playerSlot)) &&
    Number(playerSlot) >= 1 && Number(playerSlot) <= 10;

  // reuse — «Пересобрать без игры»: эффекты заново на сырой записи прошлого рендера.
  // o — кусок монтажа (вкладка «Эдит»): своя демка, игрок и клипы { demoPath, steamid, roster, clips, partsDir };
  // у клипов может быть своя демка (c.demo) — тогда все демки пишутся за один запуск CS2;
  // у клипов с night — ночной вид, пыль, рамка на цели и текст песни (без самого трека: он ляжет при монтаже).
  // Возвращает промис, который ждёт конца рендера (render-done).
  // list — выбранное из нескольких демок (src/features/reel): у каждого клипа своя c.demo, слот,
  // состав и попадания из его демки; всё за один запуск CS2, со всеми эффектами клипов
  // test — тестовые 5 секунд из мастера первого запуска: без эффектов, голосов, трека и скинов,
  // 60 fps без размытия — быстрая запись, по которой видно, что игра, HLAE и ffmpeg работают
  const live = { fx, music, voice, merge, trim, cutGaps, fps, blur, pad };
  const startRender = async (reuse = false, o = null, list = null, test = false) => {
    const { fx, music, voice, merge, trim, cutGaps, fps, blur, pad } = test ? {
      ...live, voice: "none", trim: true, pad: { before: 1.5, after: 2 }, cutGaps: false, fps: 60, blur: false, merge: { on: false, keep: false },
      music: { ...live.music, enabled: false },
      fx: { ...live.fx, slowmo: false, damage: false, xray: false, camVictim: false, replayVoice: false, voiceTail: false,
        camOrbit: false, killFlash: false, hsZoom: false, rtx: false, ultra: false, potato: false, keys: false },
    } : live;
    const rl = !o && list ? list : null;
    if (rl && !rl.length) return;
    if (!o && !rl && !validSlot) {
      setError(tr("Не удалось определить слот игрока в демке - попробуй другую демку или сообщи разработчику"));
      return;
    }
    const demoPath0 = o?.demoPath ?? rl?.[0].demo ?? demo.path;
    const pid = o?.steamid ?? rl?.[0].clip.steamid ?? playerId;
    // демка и игрок клипа: в подборке у каждого свои, иначе общие для задания
    const demoOf = (c) => c.demo || demoPath0;
    const sidOf = (c) => (rl ? c.steamid : pid);
    // кусок эдита: HUD всегда полный (как в TikTok-эдитах), без своих повторов и замедлений —
    // ритм делает монтаж
    const fxJob = o ? { ...fx, slowmo: false, camVictim: false, camOrbit: false, hsZoom: false, killFlash: false, hud: "full", keys: false, xray: false, potato: false } : fx;
    // «Мега-качество» — только у клипов (у эдита своя кино-графика): запись в 2 раза больше, итог чуть качественнее
    const ultraOn = !o && !!fx.rtx && !!fx.ultra;
    const { width, height } = res;
    const crf = ultraOn ? Math.max(12, res.crf - 2) : res.crf;
    // момент клипа и то, что про него знает его демка
    const base = rl
      ? rl.map((e) => ({
        c: { ...e.clip, demo: e.demo }, slot: e.slot, hurts: e.hurts,
        vslots: Object.fromEntries(e.roster.map((p) => [p.id, p.slot])),
        voice: entryVoice(e, voice),
      }))
      : myClips.filter((c) => picked.has(c.round)).map((c) => ({ c, slot: Number(playerSlot), hurts }));
    const sel = o ? o.clips : base
      .map((b) => ({ ...b, c: trim
        ? { ...b.c, start: Math.max(0, b.c.start + Math.round((1.5 - pad.before) * 64)), end: b.c.end + Math.round((pad.after - 2) * 64) }
        : { ...b.c, start: Math.max(0, b.c.start - 192), end: b.c.end + 192 } }))
      // долгий поиск между киллами — момент пишется кусками, render.rs склеит их обратно в один клип
      .flatMap((b, gi) => (cutGaps ? splitGaps(b.c, gi) : [b.c]).map((c) => ({ ...b, c })))
      .map(({ c, slot, hurts: hs, vslots, voice: v }) => ({
        ...c, slot,
        hits: hs.filter((h) => h.steamid === c.steamid && c.victims?.includes(h.victim)
          && h.tick >= c.start && h.tick <= c.end),
        ...(vslots ? { vslots } : {}),
        ...(v ? { voice: v } : {}),
      }));
    // «Реакция после раунда»: голосовой чат слышно, а момент закончил раунд — после клипа и повторов
    // демка перематывается к респавну следующего раунда (все стоят на спавне) и пишет ещё tailSecs:
    // камера облетает игрока (tailPath ниже), слышно голоса. Не дольше фризтайма — дальше все побегут.
    // У момента, порезанного на куски, — только у последнего. Нет респавна (последний раунд матча,
    // старая демка) — нет и реакции
    if (!o && fx.voiceTail !== false && voice !== "none") {
      for (const c of sel) {
        if (c.endsRound && c.respawn && !(c.parts && c.part < c.parts - 1)) {
          const from = c.respawn + TAIL_DELAY;
          const to = Math.min(from + Math.round(tailSecs * 64), c.nextStart ? c.nextStart - 8 : Infinity);
          if (to - from >= 64) c.tail = { from, to };
        }
      }
    }
    // замедление на припеве: момент в записи каждого клипа, который придётся на начало припева
    // «припев на последний килл» — ещё и своё начало трека для каждого клипа (musicStart)
    if (!o && music.enabled && music.path && music.chorusSlow && music.lrc) {
      for (const c of sel) {
        const onKill = music.chorusOnKill !== false && alignChorusToKill({ lrc: music.lrc, start: music.start, clip: c, slowmo: fx.slowmo });
        if (onKill) { c.musicStart = onKill.start; c.drops = onKill.drops; }
        else c.drops = chorusDrops({ lrc: music.lrc, start: music.start, clip: c, slowmo: fx.slowmo });
      }
    }
    // HLAE под текущую CS2: после обновления игры старый HLAE падает при запуске, поэтому перед
    // записью сверяем версию и при необходимости докачиваем свежую (hlae.rs). Без интернета — что есть
    const hlae = reuse ? paths.hlae : await ensureHlae().catch(() => paths.hlae);
    // проверка системы: место на диске, пути, драйвер, батарея — ошибки не пускают, предупреждения спрашивают
    {
      const recFps = fps * recMult({ blur, blurSamples, fps, slowmo: fxJob.slowmo || sel.some((c) => c.drops?.length) });
      // повторы от лица жертвы добавляют к записи примерно половину длины клипов
      const secs = reuse ? 0 : sel.reduce((s, c) => s + (c.end - c.start) / 64, 0) * (fxJob.camVictim ? 1.6 : 1);
      // самый длинный клип: сырьё лежит на диске только у пары клипов сразу, а не у всей записи
      const maxClipSeconds = reuse ? 0 : Math.max(0, ...sel.map((c) => (c.end - c.start) / 64)) * (fxJob.camVictim ? 1.6 : 1);
      const issues = await invoke("preflight", { plan: {
        out: paths.out, cs2: paths.cs2, hlae, demo: demoPath0, width: ultraOn && !reuse ? width * 2 : width, height: ultraOn && !reuse ? height * 2 : height, ultra: ultraOn && !reuse, recFps, seconds: secs, maxClipSeconds,
        gpu: !!(useGpu && gpuEnc), skins: !reuse && !o && !test && (rl ? reelSkins(rl).length > 0 : !planIsEmpty(skinPlan)),
      } }).catch(() => []);
      const text = (list) => list.map((i) => tr(i.text, ...i.args));
      const errs = issues.filter((i) => i.level === "error");
      if (errs.length) { const m = text(errs).join(" · "); setError(m); if (test) throw new Error(m); return; }
      const warns = issues.filter((i) => i.level === "warn");
      if (warns.length && !await ask(`${text(warns).join("\n\n")}\n\n${tr("Все равно начать рендер?")}`,
        { title: tr("Проверка системы"), kind: "warning", okLabel: tr("Начать"), cancelLabel: tr("Отмена") })) return;
    }
    // HLAE не запускает вторую CS2 («already running») — предлагаем закрыть открытую
    if (!reuse && !o && await invoke("cs2_running").catch(() => false)) {
      const ok = await ask(tr("CS2 уже запущена (например, осталась от прошлого рендера). Закрыть ее и начать рендер?"),
        { title: "clipforge", kind: "warning", okLabel: tr("Закрыть и начать"), cancelLabel: tr("Отмена") });
      if (!ok) return;
    }
    setError(""); setProgress(0); setRendering(true);
    cancelRef.current = false;
    // подготовка (HUD, скины) идёт до запуска игры — между шагами проверяем «Остановить»
    const stopped = () => { if (cancelRef.current) throw new Error(tr("рендер остановлен")); };
    const stamp = renderStamp();
    const done = new Promise((resolve, reject) => { waitRef.current = { resolve, reject }; });
    done.catch(() => {});
    try {
      // без ffmpeg не запишется и не соберётся ничего — если его ещё нет, сначала скачиваем
      // HLAE мог только что обновиться: в архиве нового ffmpeg нет — ищем или качаем под его путь
      if (!ffReady || hlae !== paths.hlae) {
        setStage(tr("скачиваю ffmpeg..."));
        await ensureFfmpeg(hlae);
      }
      // RTX-графика (ReShade с аддоном HLAE): скачивается один раз, ~10 МБ (src-tauri/src/reshade.rs)
      if (!reuse && !o && fx.rtx) {
        const un = await listen("reshade-progress", (e) => {
          const [what, got, total] = e.payload;
          setStage(tr("скачиваю {0}: {1} МБ", what, total > 0 ? `${got.toFixed(1)} / ${total.toFixed(1)}` : got.toFixed(1)));
        });
        setStage(tr("готовлю ReShade..."));
        try { await invoke("ensure_reshade"); } finally { un(); }
        stopped();
      }
      if (!reuse) {
        setStage(tr("закрываю CS2..."));
        await invoke("close_cs2");
        setStage("");
      }
      // кинокамера: повтор глазами каждой жертвы клипа (по очереди после клипа) и облёт на последнем фраге.
      // Повторы нужны и при пересборке без игры — по ним считается длина клипа (они уже есть в записи).
      // облёт «реакции после раунда» на спавне — часть записи, при пересборке без игры не нужен
      const tails = reuse ? [] : sel.filter((c) => c.tail);
      if (tails.length) {
        setStage(tr("кинокамера..."));
        const tailData = await perDemo(tails, demoOf, sidOf, async (path, steamid, cl) => JSON.parse(await invoke("parse_cine", {
          path, steamid, kills: JSON.stringify(cl.map((c) => c.tail.from)),
        })));
        tails.forEach((c, k) => { c.tail.xml = tailPath(tailData[k], c.tail.from, c.tail.to, fov)?.xml ?? null; });
        stopped();
      }
      if (fxJob.camVictim || (!reuse && fxJob.camOrbit)) {
        setStage(tr("кинокамера..."));
        const kills = sel.map((c) => c.killTicks?.[c.killTicks.length - 1] ?? null);
        const orbitOn = !reuse && fx.camOrbit;
        // облёт — после последнего фрага момента: у кусков с вырезанным поиском только на последнем
        const orbitAt = (c, i) => (c.parts && c.part < c.parts - 1 ? null : kills[i]);
        // данные облёта — по одной записи на клип с облётом (в подборке — из демки каждого клипа)
        const withOrbit = sel.filter((c, i) => orbitAt(c, i) != null);
        const data = orbitOn
          ? await perDemo(withOrbit, demoOf, sidOf, async (path, steamid, cl) => JSON.parse(await invoke("parse_cine", {
            path, steamid, kills: JSON.stringify(cl.map((c) => orbitAt(c, sel.indexOf(c)))),
          })))
          : [];
        let di = 0;
        sel.forEach((c, i) => {
          const kill = kills[i];
          if (kill == null) return;
          // killTicks отсортированы, а victims идут в порядке событий демки — сортируем пары вместе
          const order = (c.rawTicks || c.killTicks).map((t, j) => [t, c.victims?.[j]]).sort((a, b) => a[0] - b[0]);
          const slotOf = (v) => (c.vslots ? c.vslots[v] : roster.find((p) => p.id === v)?.slot);
          const victims = fx.camVictim
            ? order.map(([t, v]) => ({ kill: t, slot: slotOf(v) })).filter((v) => v.slot != null)
            : [];
          const orbit = orbitOn && orbitAt(c, i) != null ? orbitPath(data[di++], kill, c.end, fov) : null;
          c.cine = { kill, victimSlot: victims.at(-1)?.slot ?? null, victims, orbitXml: orbit?.xml ?? null, orbitEnd: orbit?.end ?? null };
        });
        stopped();
      }
      // HUD от ClipForge и клавиши: после кинокамеры — облёт должен быть уже известен
      const panels = fxJob.hud === "match";
      if (panels || fxJob.keys) {
        // Кадры HUD готовим заранее: по одной папке hud_N на клип внутри временной папки рендера
        setStage(tr("готовлю HUD..."));
        const mode = [panels && "hud", fxJob.keys && "keys"].filter(Boolean).join(",");
        const states = await perDemo(sel, demoOf, sidOf, async (path, steamid, cl) => JSON.parse(await invoke("parse_hud", {
          path, steamid, ranges: JSON.stringify(cl.map((c) => [c.start, c.end])), mode,
        })));
        await fontsReady();
        const work = await join(paths.out, ".clipforge_tmp", stamp);
        for (let i = 0; i < sel.length; i++) {
          stopped();
          const dir = await join(work, `hud_${i}`);
          const save = (name, bytes) => invoke("save_file", bytes, { headers: { "x-path": encodeURIComponent(`${dir}\\${name}`) } });
          // после клипа в записи идут повторы глазами жертв и реакция на спавне — там HUD игрока нет;
          // на облёте камеры его тоже прячем (игровой HUD в это время выключен)
          const c = sel[i], sec = (t) => (t - c.start) / 64;
          const orbit = c.cine?.orbitXml && c.cine.orbitEnd != null ? [[sec(c.cine.kill + 6), sec(Math.min(c.cine.orbitEnd, c.end - 2))]] : [];
          const list = await renderHudFrames(states[i] || null, c.start, width, height, save, { end: sec(c.end), hide: orbit, panels });
          await save("hud.ffconcat", new TextEncoder().encode(list));
        }
      }
      // Клипы склеиваются в один ролик — песня идёт через них подряд, без перескоков назад
      // (длина клипа известна только теперь: в неё входят повторы глазами жертв)
      if (!o && merge.on && sel.length >= 2 && music.enabled && music.path) {
        chainMusic({ clips: sel, lrc: music.lrc, start: music.start, slowmo: fx.slowmo,
          chorusSlow: !!music.chorusSlow, chorusOnKill: music.chorusOnKill !== false });
      }
      // Текст песни: кадры на каждый клип (папки lyr_N), накладываются после slow-mo
      // в кусках монтажа трека нет (он ляжет при сборке), но текст песни нужен клипу-интро
      const withMusic = !o && music.enabled && music.path;
      const lyricsOn = music.enabled && music.path && music.showLyrics && music.lrc;
      const nightOn = sel.some((c) => c.night);
      // рамка на цели — у ночных клипов на всех киллах, у остальных на киллах через смок (boxTicks)
      const boxOf = (c) => (c.night ? (c.rawTicks || c.killTicks || []) : (c.boxTicks || []));
      const boxOn = sel.some((c) => boxOf(c).length);
      if ((withMusic && lyricsOn) || nightOn || boxOn) {
        setStage(tr("текст песни: углы камеры..."));
        // куда смотрела камера на каждом тике клипов — текст «закрепляется» в мире;
        // для ночных клипов ещё глаз игрока и жертвы перед киллами (рамка на цели)
        const victims = boxOn ? JSON.stringify(sel.map((c) => {
          const all = c.rawTicks || c.killTicks || [];
          return boxOf(c).map((t) => [c.victims?.[all.indexOf(t)], t]).filter(([v]) => v);
        })) : null;
        // в эдите и подборке клипы из разных демок (c.demo) — камеру читаем из каждой демки для её клипов
        const camData = await perDemo(sel, demoOf, sidOf, async (path, steamid, cl) => JSON.parse(await invoke("parse_cam", {
          path, steamid, ranges: JSON.stringify(cl.map((c) => [c.start, c.end])),
          victims: victims && JSON.stringify(cl.map((c) => JSON.parse(victims)[sel.indexOf(c)])),
        })));
        const cams = camData.map((d) => (Array.isArray(d) ? d : d.cam));
        const work = await join(paths.out, ".clipforge_tmp", stamp);
        for (let i = 0; i < sel.length; i++) {
          stopped();
          // в монтаже текст только у интро; у остальных кусков нечего рисовать
          if (o && !sel[i].night && !boxOf(sel[i]).length) continue;
          const dir = await join(work, `lyr_${i}`);
          const save = (name, bytes) => invoke("save_file", bytes, { headers: { "x-path": encodeURIComponent(`${dir}\\${name}`) } });
          // для стилей «под бит» слова встают на удары трека: находим их в куске под этот клип
          const lyricStart = sel[i].musicStart ?? music.start;
          const beats = lyricStyle(music.lyricStyle).snap
            ? (await invoke("track_beats", { hlae: paths.hlae, path: music.path, offset: lyricStart, dur: 120 }).catch(() => [])).map((b) => lyricStart + b)
            : [];
          const nd = boxOf(sel[i]).length && !Array.isArray(camData[i]) ? camData[i] : null;
          const list = await renderLyricFrames({
            // в эдите текст в самом куске — только у интро и только со стилем Night (в мире); «Акцент»
            // ложится поверх всего эдита при склейке, а у ночных кусков остаются пыль и рамка
            lrc: lyricsOn && (!o || (o.partLyrics && sel[i].clean)) ? music.lrc : "",
            start: sel[i].musicStart ?? music.start, clip: sel[i], cam: cams[i] || [], slowmo: fxJob.slowmo, drops: sel[i].drops || [], fov, fps,
            W: width, H: height, save, style: o ? "night" : music.lyricStyle, beats, smart: o ? false : music.smartLyrics !== false,
            night: nd ? { dust: !!sel[i].night, eye: nd.eye, targets: nd.targets } : null,
            onFrame: (f, n) => { stopped(); setStage(tr("текст песни: клип {0}/{1} · {2}%", i + 1, sel.length, Math.round((f / n) * 100))); },
          });
          await save("lyrics.ffconcat", new TextEncoder().encode(list));
          // звёздное небо — настоящий скайбокс игры (sky.rs, mirv_sky material). Луна встаёт чуть левее
          // того, куда игрок смотрит в начале интро, чтобы сразу была в кадре. Материал один на всю
          // запись демки — ставим его по первому ночному клипу (интро, если оно в этой демке)
          const firstNight = sel.findIndex((c) => c.night && c.clean) >= 0 ? sel.findIndex((c) => c.night && c.clean) : sel.findIndex((c) => c.night);
          if (sel[i].night && i === firstNight) {
            setStage(tr("ночное небо: клип {0}/{1}", i + 1, sel.length));
            const yaw0 = cams[i]?.[0]?.[2] ?? 0;
            const sky = buildSkyEquirect(skyAzOfYaw(yaw0 + 14));
            const png = await new Promise((ok, fail) => sky.toBlob((b) => (b ? b.arrayBuffer().then((a) => ok(new Uint8Array(a)), fail) : fail(new Error("toBlob"))), "image/png"));
            await save("night_sky.png", png);
            await invoke("install_sky", { cs2: paths.cs2, png: `${dir}\\night_sky.png` });
          }
        }
      }
      // Скины: игра проигрывает переписанную копию демки, оригинал не трогаем
      let demoPath = demoPath0;
      // скины — часть записи: при пересборке без игры они уже такие, какими были записаны
      if (!reuse && rl) {
        // в подборке — свои скины каждой демки и игрока (как выбраны на вкладке «Скины» у той демки):
        // клипы такой пары играются из её перекрашенной копии
        const plans = test ? [] : reelSkins(rl);
        for (let k = 0; k < plans.length; k++) {
          stopped();
          const { demo: dp, steamid, plan } = plans[k];
          setStage(tr("перекрашиваю демку {0}/{1}...", k + 1, plans.length));
          const mine = sel.filter((c) => c.demo === dp && c.steamid === steamid);
          const outPath = await join(paths.out, ".clipforge_tmp", stamp, `skins_${k}.dem`);
          await invoke("rewrite_skins", {
            input: dp, output: outPath, steamid, ranges: mine.map((c) => [c.start, c.end]), plan: planForRust(plan),
          });
          mine.forEach((c) => { c.demo = outPath; });
        }
        demoPath = sel[0].demo;
      } else if (!reuse && !o && !planIsEmpty(skinPlan)) {
        setStage(tr("перекрашиваю демку..."));
        demoPath = await join(paths.out, ".clipforge_tmp", stamp, "skins.dem");
        await invoke("rewrite_skins", {
          input: demo.path, output: demoPath, steamid: playerId,
          ranges: sel.map((c) => [c.start, c.end]), plan: planForRust(skinPlan),
        });
      }
      stopped();
      setStage("");
      if (o) demoPath = demoPath0;
      await invoke("start_render", { job: { demo: demoPath, hlae, cs2: paths.cs2, out: paths.out,
        clips: sel, fps, blur, blurSamples, blurShort, fov, width, height, crf, vmFov: vm.fov, vmX: vm.x, vmY: vm.y, vmZ: vm.z,
        voiceIndices: voicePayload.indices, voiceIndicesHigh: voicePayload.indicesHigh,
        gpuEncoder: useGpu && gpuEnc ? gpuEnc : null, ...fxJob, stamp, startKey, stretch: stretch && aspect === "4:3", merge: o ? false : merge.on, keepParts: merge.keep,
        partsDir: o?.partsDir ?? null, reshade: o ? !!o.reshade : !reuse && !!fx.rtx, ultra: ultraOn,
        music: withMusic ? {
          path: music.path, offset: music.start, musicVol: music.musicVol, gameVol: music.gameVol,
          beatFx: music.beatFx ? music.beatMode || "zoom" : null, beatAmount: music.beatAmount ?? 1,
        } : null,
        reuseLast: reuse } });
    } catch (e) {
      setRendering(false); setStage(""); setError(String(e.message || e));
      waitRef.current = null;
      throw e;
    }
    return done.then(() => true);
  };

  // «Остановить»: до запуска игры прерывает подготовку, после — Rust закрывает игру и выходит
  const stopRender = () => {
    cancelRef.current = true;
    setStage(tr("останавливаю..."));
    invoke("cancel_render").catch(() => {});
  };

  // Мастер первого запуска: открывается сам, пока его ни разу не проходили; повторно — из «Настроек»
  const [setupOpen, setSetupOpen] = useState(isFirstRun);
  // тест из мастера: лучший килл демки (свой, если ты есть в демке) — 3 с до него и 2 с после
  const testRender = async (path) => {
    const raw = JSON.parse(await invoke("parse_demo", { path }));
    const r = parseDemo(raw, 64, 1.5, 2);
    const me = new Set((await invoke("steam_users").catch(() => [])).map(String));
    const withKill = r.clips.filter((c) => c.slot && c.killTicks?.length);
    if (!withKill.length) throw new Error(tr("В этой демке не нашлось киллов - выбери другую"));
    const own = withKill.filter((c) => me.has(String(c.steamid)));
    const best = [...(own.length ? own : withKill)].sort((a, b) => (b.score ?? b.kills) - (a.score ?? a.kills))[0];
    const k = best.killTicks[best.killTicks.length - 1];
    const clip = { ...best, start: Math.max(0, k - 3 * 64), end: k + 2 * 64 };
    const entry = reelEntry({ clip, demo: path, title: "test", player: best.name, slot: best.slot, roster: r.roster, hurts: r.hurts });
    const ok = await startRender(false, null, [entry], true);
    if (ok !== true) throw new Error(tr("Рендер не запустился"));
  };

  const canRender = (multi ? allPicked.length > 0 : demo && picked.size > 0 && validSlot) && !rendering && paths.hlae && paths.cs2 && paths.out;

  // коротко, что включено на каждой вкладке «Настроек клипа»
  const onList = (pairs, none) => pairs.filter(([on]) => on).map(([, l]) => l).join(" · ") || none;
  const skinCount = Object.keys(skinPlan.weapons || {}).length + (skinPlan.knife ? 1 : 0) + (skinPlan.gloves ? 1 : 0);
  const studioSummary = {
    video: `${res.label} · ${aspect} · ${fps} fps${blur ? ` · blur ${blurSamples}×${blurShort ? " 180°" : ""}` : ""}`,
    effects: onList([[fx.potato, tr("картошка")], [fx.rtx && !fx.ultra, tr("кино-графика")], [fx.rtx && fx.ultra, tr("мега-качество")], [fx.slowmo, "slow-mo"], [fx.damage, tr("урон")], [fx.killFlash, tr("вспышка")], [fx.hsZoom, tr("зум на HS")], [fx.xray, "x-ray"], [fx.hud !== "full", fx.hud === "match" ? tr("HUD ClipForge") : fx.hud === "game" ? tr("HUD как в игре") : tr("килфид")], [fx.keys, tr("клавиши")]], tr("без эффектов")),
    camera: onList([[fx.camVictim, tr("повтор")], [fx.camOrbit, tr("облет")]], tr("обычная")),
    sound: onList([[voice !== "none", tr("голоса: {0}", tr(VOICE_MODES.find(([k]) => k === voice)?.[1] ?? "").toLowerCase())], [music.enabled && music.path, tr("трек")], [music.enabled && music.path && music.beatFx, tr("в такт")]], tr("звук игры")),
    skins: skinCount ? tr("изменено: {0}", skinCount) : tr("как в демке"),
  };
  const estSize = Math.round(((nClips * 14 + 10) * res.mbps) / 8);

  // шаги пошагового режима (Lumen): моменты, вкладки «Настроек клипа», рендер
  const wzSteps = [
    { id: "moments", label: "Моменты", sum: nClips ? tr("выбрано {0}", nClips) : tr("выбери моменты") },
    ...STUDIO_TABS.map((t) => ({ id: t.id, label: t.label, sum: studioSummary[t.id] })),
    { id: "render", label: "Рендер", sum: rendering ? tr("идет...") : `≈ ${estSize} MB` },
  ];
  const wzReady = nClips > 0;
  // без выбранных моментов дальше первого шага не пускаем
  const wzStep = wzReady ? Math.min(step, wzSteps.length - 1) : 0;
  const wzId = wzSteps[wzStep].id;
  const wzIs = (id) => !wizard || wzId === id;
  // курица-проводник: идёт к «Далее», на последнем шаге — к запуску; без путей стоит с вопросом
  const missingPath = !paths.hlae ? "HLAE?" : !paths.cs2 ? "CS2?" : !paths.out ? tr("папка?") : null;
  // во время рендера сидит на блоке запуска у «Остановить» и показывает проценты
  const chickGuide = !wizard || tab !== DEMO_TAB || demoMode !== "clips" || !wzReady ? null
    : rendering ? (wzId === "render" ? { kind: "watch", sel: ".launch .go--stop" } : null)
    : wzId !== "render" ? { kind: "next", sel: ".wz-nav__next" }
    : missingPath ? { kind: "missing", sel: ".launch__btns .go:last-child", text: missingPath }
    : canRender ? { kind: "render", sel: ".launch__btns .go:last-child" } : null;
  const goStep = (i) => {
    const n = Math.max(0, Math.min(wzSteps.length - 1, i));
    setStep(n);
    if (STUDIO_TABS.some((t) => t.id === wzSteps[n].id)) setStudioTab(wzSteps[n].id);
    window.scrollTo({ top: 0, behavior: "smooth" });
  };

  const resetPaths = () => setPaths({ ...DEFAULT_PATHS, out: defaultOut });

  // Все настройки клипа — один блок с вкладками: короче страница, а сводка на вкладке показывает,
  // что включено, не открывая её. В режиме «Эдит» — только «Видео» и «Звук» (те же настройки, общие с клипами)
  // only: одна вкладка без переключателя — шаг пошагового режима
  const renderStudio = (edit = false, only = null) => {
    const tabsShown = edit ? STUDIO_TABS.filter((t) => t.id === "video" || t.id === "sound") : STUDIO_TABS;
    const st = only || (tabsShown.some((t) => t.id === studioTab) ? studioTab : "sound");
    const onlyTab = only && STUDIO_TABS.find((t) => t.id === only);
    return (
    <Frame title={onlyTab ? tr(onlyTab.label) : edit ? tr("Настройки эдита") : tr("Настройки клипа")}
      meta={onlyTab ? studioSummary[only] : edit ? tr("видео и трек для эдита") : tr("все, что попадет в рендер")}
      className={`span-2 studio ${edit ? "studio--edit" : ""} ${only ? "studio--step" : ""}`}
      help={onlyTab ? null : tr("Настройки разложены по вкладкам. Под названием каждой вкладки - коротко, что сейчас включено.")}>
      {!only && <div className="studio__tabs" role="tablist" aria-label={tr("Настройки клипа")}>
        {tabsShown.map((t) => (
          <button key={t.id} type="button" role="tab" aria-selected={st === t.id}
            className={st === t.id ? "is-on" : ""} onClick={() => setStudioTab(t.id)}>
            <span className="studio__ico" aria-hidden="true">{t.icon}</span>
            <span className="studio__name">{tr(t.label)}</span>
            <small className="studio__sum mono">{studioSummary[t.id]}</small>
          </button>
        ))}
      </div>}

      <div className="studio__body" key={st}>
        {st === "video" && (
          <div className="studio-cols">
            <div className="studio-col">
              <span className="mono dim sub">{tr("пропорции")}<Hint text={tr("16:9 - YouTube и обычные видео, 9:16 - TikTok, Shorts и Reels, 1:1 - посты, 4:3 - растянутый \"про\"-формат.")} /></span>
              <div className="ratios" role="radiogroup" aria-label={tr("Соотношение сторон")}>
                {RATIOS.map((r) => (
                  <button key={r} type="button" role="radio" aria-checked={aspect === r}
                    className={aspect === r ? "is-on" : ""} onClick={() => setAspect(r)}>{r}</button>
                ))}
              </div>
              <div className={`mu-sub ${aspect === "4:3" ? "is-open" : ""}`}>
                <Toggle label={tr("Растянуть до 16:9")} hint={tr("Stretched, как в игре на 4:3 - во весь экран без черных полос")}
                  checked={stretch} disabled={aspect !== "4:3"} onChange={setStretch}
                  help={tr("Игра пишется в 4:3, а готовое видео растягивается по ширине до 16:9 - как выглядит игра у тех, кто играет на растянутом разрешении. Плееры и YouTube покажут его во весь экран, без полос по бокам.")} />
              </div>
              <Toggle label={tr("Склеить клипы в один ролик")} hint={tr("Несколько хайлайтов - одно видео подряд")}
                checked={merge.on} onChange={(v) => setMerge((m) => ({ ...m, on: v }))}
                help={tr("Если выбрано несколько моментов, после рендера они склеиваются в один ролик по порядку раундов. Видео не пережимается, поэтому склейка занимает секунды. Отдельные клипы по умолчанию убираются из папки, чтобы не мешали, но остаются доступны в \"До / после\".")} />
              <div className={`mu-sub ${merge.on ? "is-open" : ""}`}>
                <Toggle label={tr("Оставить и отдельные клипы")} hint={tr("Рядом с роликом будут лежать клипы по одному")}
                  checked={merge.keep} disabled={!merge.on} onChange={(v) => setMerge((m) => ({ ...m, keep: v }))} />
              </div>
              <span className="mono dim sub">{tr("разрешение")}<Hint text={tr("Чем выше, тем четче картинка, но дольше запись и тяжелее файл.")} /></span>
              <div className="presets" role="radiogroup" aria-label={tr("Разрешение")}>
                {resOptions.map((r) => (
                  <button key={r.id} role="radio" aria-checked={resId === r.id} type="button"
                    className={resId === r.id ? "is-on" : ""} onClick={() => setResId(r.id)}>
                    <b className="mono">{r.label}</b>
                    <small className="mono dim">{r.width}×{r.height}</small>
                  </button>
                ))}
              </div>
              <Slider label={tr("Целевой FPS")} value={fps} min={30} max={240} step={30} onChange={setFps}
                help={tr("Частота кадров готового клипа. 60 - стандарт для соцсетей, 120+ - для плавного монтажа и замедлений.")} />
              <Slider label="FOV" value={fov} min={60} max={120} onChange={setFov}
                help={tr("Угол обзора камеры. Больше - видно шире, но края картинки растягиваются. В игре по умолчанию 90.")} />
            </div>
            <div className="studio-col">
              <Toggle label="Motion Blur" hint={tr("Смешивание субкадров")} checked={blur} onChange={setBlur}
                help={tr("Игра пишется в несколько раз чаще, чем частота готового видео, и соседние кадры смешиваются в один. Движения выглядят мягко и \"кинематографично\".")} />
              <div className={`mu-sub ${blur ? "is-open" : ""}`}>
                <div className="blur-opts">
                  <div className="field">
                    <span className="field__row"><span>{tr("Плавность")}<Hint text={tr("Сколько кадров игры смешивается в один кадр видео. 3× - быстро, но на резких движениях видны отдельные копии картинки. 6× и 12× дают сплошной шлейф, но запись и сборка идут во столько же раз дольше, а сырье занимает больше места. При высоком FPS субкадров меньше, чтобы запись не шла вечно.")} /></span>
                      <b className="mono accent">{tr("запись {0} к/с", fps * recMult({ blur: true, blurSamples, fps, slowmo: fx.slowmo }))}</b></span>
                    <div className="ratios" role="radiogroup" aria-label={tr("Плавность блюра")}>
                      {BLUR_SAMPLES.map((n) => (
                        <button key={n} type="button" role="radio" aria-checked={blurSamples === n} disabled={!blur}
                          className={blurSamples === n ? "is-on" : ""} onClick={() => setBlurSamples(n)}>{n}×</button>
                      ))}
                    </div>
                  </div>
                  <Toggle label={tr("Кино-выдержка 180°")} hint={tr("Шлейф вдвое короче, картинка четче")} checked={blurShort} disabled={!blur} onChange={setBlurShort}
                    help={tr("Смешивается только половина кадров, как у киношной камеры. Размытие слабее, движение остается плавным, а мелкие детали читаются лучше.")} />
                </div>
              </div>
              <Toggle label={tr("Кодировать на GPU")}
                help={tr("Сжимать видео на видеокарте, а не на процессоре. В разы быстрее, качество почти то же. Если не получится, программа сама перейдет на CPU.")}
                hint={gpuEnc === undefined ? tr("Проверяю видеокарту...") : gpuEnc ? tr("{0} · в разы быстрее CPU", GPU_NAMES[gpuEnc]) : tr("Аппаратный кодировщик не найден")}
                checked={useGpu && !!gpuEnc} disabled={!gpuEnc} onChange={setUseGpu} />
              <Toggle label={tr("Обрезать тишину")} hint={tr("Убрать мертвое время вокруг фрага")} checked={trim} onChange={setTrim}
                help={tr("Клип начинается и заканчивается рядом с киллами. Поля \"до\" и \"после\" задают, сколько секунд оставить вокруг них.")} />
              <div className={`nums ${trim ? "" : "is-off"}`}>
                <NumField label={tr("до, сек")} value={pad.before} onChange={(v) => setPad({ ...pad, before: v })} />
                <NumField label={tr("после, сек")} value={pad.after} onChange={(v) => setPad({ ...pad, after: v })} />
              </div>
              <Toggle label={tr("Вырезать поиск между киллами")} hint={tr("Перерыв дольше {0} с - перемотка ближе к следующему киллу", GAP_DEFAULTS.gap)}
                checked={cutGaps} onChange={setCutGaps}
                help={tr("Если между киллами одного момента долго бегаешь по карте, середина вырезается: после килла остается {0} с, перед следующим - {1} с. Получается один клип со склейкой, HUD, урон, slow-mo и повторы считаются как обычно.", GAP_DEFAULTS.after, GAP_DEFAULTS.before)} />
              <span className="mono dim sub">viewmodel<Hint text={tr("Положение оружия в руках на экране: угол обзора модели и смещение по осям X, Y, Z. Как viewmodel-настройки в игре.")} /></span>
              <div className="nums nums--4">
                <NumField label="fov" value={vm.fov} onChange={(v) => setVm({ ...vm, fov: v })} />
                <NumField label="x" value={vm.x} onChange={(v) => setVm({ ...vm, x: v })} />
                <NumField label="y" value={vm.y} onChange={(v) => setVm({ ...vm, y: v })} />
                <NumField label="z" value={vm.z} onChange={(v) => setVm({ ...vm, z: v })} />
              </div>
            </div>
          </div>
        )}

        {st === "effects" && (
          <>
            <span className="mono dim sub">{tr("графика")}<Hint text={tr("Как будет выглядеть сама игра в записи. Кино-графика и Мега-качество пишут через ReShade: он скачается при первом рендере (~10 МБ), MSAA в CS2 на время записи выключается и потом возвращается.")} /></span>
            <div className="gfx" role="radiogroup" aria-label={tr("Графика")}>
              {GFX.map((g) => {
                const on = gfxOf(fx) === g.id;
                return (
                  <button key={g.id} type="button" role="radio" aria-checked={on}
                    className={`gfx-card gfx-card--${g.id} ${on ? "is-on" : ""}`}
                    onClick={() => setFx({ ...fx, ...gfxFx(g.id) })}>
                    <span className="gfx-card__pv" aria-hidden="true">
                      {g.shot ? <img src={g.shot} alt="" /> : <><i /><i /><i /></>}
                    </span>
                    <span className="gfx-card__text">
                      <b>{tr(g.label)}{g.badge && <em className="gfx-card__badge mono">{g.badge}</em>}</b>
                      <span className="dim">{tr(g.sub)}</span>
                    </span>
                  </button>
                );
              })}
            </div>
            <GfxInfo mode={gfxOf(fx)} check={ultraCheck} onRecheck={checkUltra}
              rec={[res.width * 2, res.height * 2]}
              out={[stretch && aspect === "4:3" ? Math.round((res.height * 16) / 9 / 2) * 2 : res.width, res.height]} />
            <hr className="sep" />
            <div className="toggles">
              <Toggle label={tr("Slow-motion на фрагах")} hint={tr("Разгон → замедление → разгон вокруг каждого килла")}
                checked={fx.slowmo} onChange={(v) => setFx({ ...fx, slowmo: v })}
                help={tr("Вокруг каждого килла видео плавно замедляется примерно в 3 раза и снова разгоняется. Звук замедляется вместе с картинкой.")}
                preview={<SlowmoCurve />} />
              <Toggle label={tr("Цифры урона")} hint={tr("Всплывают у прицела, хедшоты желтым")}
                checked={fx.damage} onChange={(v) => setFx({ ...fx, damage: v })}
                help={tr("Рядом с прицелом всплывает урон, нанесенный тем, кого ты убил в этом клипе. Попадания в голову желтые. Рисуется поверх готового видео.")}
                preview={
                  <Shot src={shotHudMatch} ratio={CLEAN} crop>
                    <span className="pv-dmg" style={{ left: "57%", top: "38%" }}>27</span>
                    <span className="pv-dmg pv-dmg--head" style={{ left: "61%", top: "58%" }}>100</span>
                  </Shot>
                } />
              <div>
              <Toggle label={tr("Вспышка на килле")} hint={tr("Мягкое свечение кадра в момент фрага")}
                checked={fx.killFlash} onChange={(v) => setFx({ ...fx, killFlash: v })}
                help={tr("На каждом килле кадр за долю секунды мягко засвечивается: картинка будто светится изнутри, с легким оттенком, и плавно гаснет. Совпадает с киллом и при slow-mo.")}
                preview={
                  <Shot src={shotHudMatch} ratio={CLEAN} crop>
                    <span className={`pv-flash pv-flash--${fx.flashColor}`} />
                  </Shot>
                } />
              <div className={`mu-sub ${fx.killFlash ? "is-open" : ""}`}>
                <div className="ratios flash-colors" role="radiogroup" aria-label={tr("Оттенок вспышки")}>
                  {FLASH_COLORS.map(([k, l]) => (
                    <button key={k} type="button" role="radio" aria-checked={fx.flashColor === k}
                      className={fx.flashColor === k ? "is-on" : ""} onClick={() => setFx({ ...fx, flashColor: k })}>
                      <i className={`flash-dot flash-dot--${k}`} />{tr(l)}
                    </button>
                  ))}
                </div>
              </div>
              </div>
              <Toggle label={tr("Зум на хедшот")} hint={tr("Кадр на полсекунды наезжает на цель при килле в голову")}
                checked={fx.hsZoom} onChange={(v) => setFx({ ...fx, hsZoom: v })}
                help={tr("На каждом убийстве в голову картинка быстро приближается к прицелу (там и была голова цели), держится четверть секунды и плавно возвращается. Время считается на готовом клипе, поэтому совпадает и при slow-mo.")}
                preview={<Shot src={shotHudMatch} ratio={CLEAN} crop><span className="pv-hszoom" /></Shot>} />
              <Toggle label="X-ray" hint={tr("Подсветка игроков сквозь стены · spec_show_xray")}
                checked={fx.xray} onChange={(v) => setFx({ ...fx, xray: v })}
                help={tr("Обводка игроков сквозь стены, как у наблюдателя в демке. Выключи, чтобы клип выглядел как обычная игра.")} />
              <Toggle label={tr("Скрыть демо-панель")} hint={tr("Закрыть demoui перед записью")}
                checked={fx.hideDemoUi} onChange={(v) => setFx({ ...fx, hideDemoUi: v })}
                help={tr("Закрывает панель управления демкой (перемотка, скорость), чтобы она не попала в кадр.")} />
            </div>
            <hr className="sep" />
            <span className="mono dim sub">{tr("интерфейс игры")}<Hint text={tr("Что из игрового HUD будет видно в записи.")} /></span>
            <div className="ratios hud-modes" role="radiogroup" aria-label={tr("Интерфейс игры")}>
              {HUD_MODES.map((m) => (
                <button key={m.id} type="button" role="radio" aria-checked={fx.hud === m.id}
                  aria-disabled={m.soon || undefined}
                  className={`${fx.hud === m.id ? "is-on" : ""} ${m.soon ? "is-soon" : ""}`}
                  onClick={() => !m.soon && setFx({ ...fx, hud: m.id })}>
                  {tr(m.label)}{m.soon && <em className="soon">{tr("скоро")}</em>}<Hint text={tr(m.help)} preview={m.preview} />
                </button>
              ))}
            </div>
            <div className="toggles">
              <Toggle label={tr("Клавиши и скорость")} hint={tr("WASD, мышь и скорость игрока слева на экране")}
                checked={!!fx.keys} onChange={(v) => setFx({ ...fx, keys: v })}
                help={tr("Слева по центру кадра видно, какие клавиши зажимает игрок: WASD, Shift, Ctrl, пробел и кнопки мыши. Под ними скорость как пульсометр: линия за последние полторы секунды. Ниже пунктира скорость точная и линия зеленеет. Выстрел отмечен точкой: зеленая - стрелял, остановившись, красная - на бегу. Так видно контрстрейф. Работает с любым интерфейсом игры, на повторах глазами жертв скрыто.")}
                preview={<Shot src={shotHudKeys} ratio="16 / 9" />} />
            </div>
          </>
        )}

        {st === "camera" && (
          <div className="toggles">
            <Toggle label={tr("Повтор от лица убитого")} hint={tr("После клипа - каждый фраг глазами его жертвы")}
              checked={fx.camVictim} onChange={(v) => setFx({ ...fx, camVictim: v })}
              help={tr("Клип идет как обычно - видно, как ты убиваешь. Потом по очереди для каждого килла демка отматывается примерно на 1.2 с назад и показывает его глазами убитого - до смерти и еще немного после, чтобы было видно, как он падает. Повторы дописываются в конец клипа: 4 килла - 4 коротких повтора по ~2 с.")} />
            {fx.camVictim && (
              <Toggle label={tr("Пометка REC на повторе")} hint={tr("Рамка камеры, мигающий REC и VICTIM POV")}
                checked={fx.replayMark !== false} onChange={(v) => setFx({ ...fx, replayMark: v })}
                help={tr("Чтобы на видео сразу было понятно, что пошел повтор от лица убитого: на время повторов по углам кадра появляется рамка видоискателя, слева мигает красная точка REC, справа подпись VICTIM POV (с номером, если повторов несколько), а цвет становится чуть приглушенным.")} />
            )}
            {fx.camVictim && (
              <Toggle label={tr("Голосовой чат на повторе")} hint={tr("Выключен: на повторе слышно только игру")}
                checked={!!fx.replayVoice} onChange={(v) => setFx({ ...fx, replayVoice: v })}
                help={tr("Пока идет сам клип, голосовой чат звучит как выбрано во вкладке \"Звук\". На повторе от лица убитого он по умолчанию выключается, а к следующему клипу включается снова. Включи, если хочешь слышать голоса и на повторе.")} />
            )}
            <Toggle label={tr("Облет после фрага")} hint={tr("Кинокамера от третьего лица · экспериментально")}
              checked={fx.camOrbit} onChange={(v) => setFx({ ...fx, camOrbit: v })}
              help={tr("Сразу после последнего килла клипа камера HLAE (mirv_campath) плавно облетает игрока по дуге: начинает из-за плеча и уходит в сторону, слегка отдаляясь. HUD и руки с оружием на это время прячутся. Стены камера не учитывает - в тесном месте может заглянуть в текстуру.")} />
          </div>
        )}

        {st === "sound" && (
          <>
            <span className="mono dim sub">{tr("голосовой чат")}<Hint text={tr("Чьи голоса из демки попадут в звук клипа: ничьи, всех, только твоей команды или только соперников.")} /></span>
            <div className="ratios" role="radiogroup" aria-label={tr("Голосовой чат")}>
              {VOICE_MODES.map(([k, l]) => (
                <button key={k} type="button" role="radio" aria-checked={voice === k}
                  className={voice === k ? "is-on" : ""} onClick={() => setVoice(k)}>{tr(l)}</button>
              ))}
            </div>
            {!edit && voice !== "none" && (
              <>
                <Toggle label={tr("Реакция после раунда")} hint={tr("Эйс, клатч, последний килл раунда: в конце {0} с на спавне от третьего лица", tailSecs)}
                  checked={fx.voiceTail !== false} onChange={(v) => setFx({ ...fx, voiceTail: v })}
                  help={tr("Если момент закончил раунд (эйс, выигранный клатч, последний килл раунда или разминирование), в самом конце клипа - уже после повторов от лица убитых - демка перематывается к началу следующего раунда, когда все стоят на спавне. Камера от третьего лица облетает игрока столько секунд, сколько выбрано ниже, а в звуке голосовой чат - слышно реакцию команды. В последнем раунде матча этого нет: следующего раунда уже нет.")} />
                <div className={`mu-sub ${fx.voiceTail !== false ? "is-open" : ""}`}>
                  <Slider label={tr("Сколько на спавне")} value={tailSecs} min={TAIL_SECS.min} max={TAIL_SECS.max} unit={tr(" с")}
                    onChange={setTailSecs}
                    help={tr("Длина облета от третьего лица на спавне. Не дольше фризтайма: если раунд начнется раньше, кусок закончится на старте раунда.")} />
                </div>
              </>
            )}
            <hr className="sep" />
            <MusicPanel music={music} setMusic={setMusic} hlae={paths.hlae} clipLen={clipLen} Toggle={Toggle} Hint={Hint} />
          </>
        )}

        {st === "skins" && (
          <SkinsPanel demo={demo} playerId={playerId} ranges={pickedRanges} plan={skinPlan} setPlan={setSkinPlan} />
        )}
      </div>
    </Frame>
    );
  };

  // переключатель режима вкладки «Демо»: клипы из одной демки / эдит из нескольких
  const modeSwitch = (
    <div className="demo-mode span-2" role="tablist" aria-label={tr("Что делаем")}>
      {[
        ["clips", tr("Клипы"), tr("хайлайты из одной или нескольких демок")],
        ["edit", tr("Эдит"), tr("монтаж под трек из нескольких демок")],
      ].map(([k, name, sub]) => (
        <button key={k} type="button" role="tab" aria-selected={demoMode === k} disabled={rendering && demoMode !== k}
          className={`demo-mode__btn ${demoMode === k ? "is-on" : ""}`} onClick={() => setDemoMode(k)}>
          <b>{name}</b>
          <span className="mono dim">{sub}</span>
        </button>
      ))}
    </div>
  );

  return (
    <div className="app" ref={appRef}>
      <div className="hazard" />
      <Updater />
      {setupOpen && (
        <SetupWizard lang={lang} paths={paths} setPaths={setPaths} defaultOut={defaultOut}
          hlae={{ ready: hlaeReady, load: hlLoad, err: hlErr, retry: () => ensureHlae().catch(() => {}) }}
          ff={{ ready: ffReady, load: ffLoad, err: ffErr, gpu: gpuEnc, retry: () => ensureFfmpeg().catch(() => {}) }}
          startKey={startKey} setStartKey={setStartKey} keys={START_KEYS} archive={archive}
          onTest={testRender} onStop={stopRender} rendering={rendering} progress={progress} stage={stage}
          onClose={() => setSetupOpen(false)} onOpenHighlights={() => setTab(HIGHLIGHTS_TAB)} />
      )}
      {/* окно без системной шапки: тянется за пустое место сверху и за шапку/меню */}
      <div className="drag-strip" data-tauri-drag-region />
      <WindowControls />
      <nav className="topbar" data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region><i className="brand__mark" /><span data-tauri-drag-region>clipforge</span><em className="mono dim">cs2</em></div>
        <ul role="tablist" className="tabs">
          {TABS.map((t, i) => (
            <li key={t}>
              <button role="tab" aria-selected={tab === i} className={tab === i ? "is-active" : ""}
                ref={(el) => (tabRefs.current[i] = el)} onClick={() => setTab(i)} title={tr(t)}>
                <svg className="tabs__ico" viewBox="0 0 24 24" aria-hidden="true"><path d={TAB_ICONS[t]} /></svg>
                <span className="tabs__label">{tr(t)}</span>
              </button>
              {tab === i && subNav.length > 0 && (
                <ul className="subnav" ref={subRef} aria-label={tr(t)}>
                  {subNav.map((s, k) => (
                    <li key={k} style={{ "--k": k }}>
                      <button type="button" className={k === subOn ? "is-on" : k < subOn ? "is-past" : ""}
                        aria-current={k === subOn ? "location" : undefined} onClick={() => goSub(k)}><span>{s}</span></button>
                    </li>
                  ))}
                </ul>
              )}
            </li>
          ))}
          {ink && <li className="tabs__ink" aria-hidden="true" style={{ "--x": `${ink.left}px`, width: ink.width }} />}
        </ul>
        <LiveStatus cs2={paths.cs2} rendering={rendering} progress={progress} archiveCount={archive.length}
          onOpen={(path) => { setDemoMode("clips"); setTab(DEMO_TAB); loadPath(path); }} />
      </nav>
      {/* HLAE и ffmpeg качаются сами, если их нет: показываем, сколько осталось, или ошибку с повтором */}
      {(hlLoad || hlErr || ffLoad || ffErr) && (() => {
        const load = hlLoad || ffLoad, err = hlErr || ffErr;
        const label = hlLoad ? "скачиваю HLAE (движок записи): {0} / {1} МБ" : "скачиваю ffmpeg для записи: {0} / {1} МБ";
        return (
          <div className={`ff-bar ${!load && err ? "is-err" : ""}`} role="status">
            {load ? (
              <>
                <span className="mono">{tr(label, Math.round(load[0]), load[1] ? Math.round(load[1]) : "?")}</span>
                <span className="ff-bar__track"><i style={{ width: load[1] ? `${(load[0] / load[1]) * 100}%` : "30%" }} /></span>
              </>
            ) : (
              <>
                <span className="mono">{trError(err)}</span>
                <button type="button" className="chip" onClick={() => (hlErr ? ensureHlae() : ensureFfmpeg()).catch(() => {})}>{tr("Повторить")}</button>
              </>
            )}
          </div>
        );
      })()}

      {tab === HOME_TAB ? (
        <Home cs2={paths.cs2} faceitKey={faceitKey} lobbyMem={lobbyMem} onOpenDemo={openFromArchive}
          onOpenEdit={(demos) => { setEditPreset({ demos, at: Date.now() }); openEdit(); }} />
      ) : tab === PROFILE_TAB ? (
        <Profile faceitKey={faceitKey} onGoSettings={() => setTab(SETTINGS_TAB)} />
      ) : tab === DEMO_TAB && demoMode === "edit" ? (
        <main className="grid" key="demo-edit">
          {modeSwitch}
          <NightEdit Frame={Frame} Hint={Hint} archive={archive} preset={editPreset} cs2={paths.cs2} hlae={paths.hlae} out={paths.out}
            settings={renderStudio(true)}
            music={music} setMusic={setMusic} playerId={playerId} rendering={rendering} progress={progress} stage={stage}
            video={{
              fps, height: res.height, crf: res.crf, gpu: useGpu && gpuEnc ? gpuEnc : null,
              // куски 4:3 уже растянуты до 16:9 той же высоты (как в render.rs) — эдит того же размера
              width: stretch && aspect === "4:3" ? Math.round((res.height * 16) / 9 / 2) * 2 : res.width,
            }}
            renderPart={(o) => startRender(false, o)}
            onDone={(file, show) => { if (show) { setOpenClip(file); setTab(HIGHLIGHTS_TAB); } }}
            onGoSound={() => {
              setStudioTab("sound");
              requestAnimationFrame(() => document.querySelector(".studio--edit")?.scrollIntoView({ behavior: "smooth", block: "start" }));
            }} />
        </main>
      ) : tab === BODYCAM_TAB ? (
        <main className="grid" key="bodycam">
          <Bodycam Frame={Frame} Slider={Slider}
            demo={demo} info={info || (demo && cachedInfo(demo.path)) || null} players={players} playerId={playerId} setPlayerId={setPlayerId}
            clips={myClips} archive={archive} onOpenDemo={loadPath} onPickFile={pickFile} paths={paths} fov={fov}
            demoTitle={demoTitle} opening={switching || parsing}
            onOpenClip={(file) => { setOpenClip(file); setTab(HIGHLIGHTS_TAB); }} />
        </main>
      ) : tab === HIGHLIGHTS_TAB ? (
        <main className="grid" key={tab}>
          <Gallery hlae={paths.hlae} out={paths.out} refreshKey={`${rendering}${openClip}`} openPath={openClip} onOpened={() => setOpenClip(null)} />
        </main>
      ) : tab === ARCHIVE_TAB ? (
        <main className="grid" key={tab}>
          <Frame title={tr("Архив демок")} meta={tr("{0} файлов", archive.length)} className="span-2">
            <div className="arc-add">
              <button type="button" className="chip" disabled={!!importing} onClick={pickFile}>{tr("+ добавить демки")}</button>
              <span className="mono dim">{tr("можно выбрать сразу несколько или перетащить пачку в окно")}</span>
            </div>
            {importing && (
              <div className="arc-import">
                <span className="mono accent pulse">{tr("добавляю {0}/{1}: {2}", importing.i, importing.n, importing.file)}</span>
                <span className="ff-bar__track"><i style={{ width: `${(importing.i / importing.n) * 100}%` }} /></span>
              </div>
            )}
            {importMsg && (
              <div className="arc-msg">
                <b>{tr("Добавлено в архив: {0}", importMsg.added)}</b>
                {importMsg.fixed.map((f) => <span key={f} className="demo-fixed">{f}</span>)}
                {importMsg.bad.map((b) => <span key={b} className="err">{b}</span>)}
              </div>
            )}
            {archive.length === 0 ? (
              <p className="empty dim">{tr("Здесь появятся все демки, которые ты когда-либо открывал.")}</p>
            ) : (
              <ul className="archive">
                {archive.map((d) => (
                  <li key={d.path} className={demo?.path === d.path ? "is-current" : ""}>
                    {renaming === d.path ? (
                      <input className="archive__input mono" autoFocus defaultValue={d.title || d.file}
                        onFocus={(e) => e.target.select()}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") e.currentTarget.blur();
                          if (e.key === "Escape") { e.currentTarget.dataset.cancel = "1"; e.currentTarget.blur(); }
                        }}
                        onBlur={(e) => {
                          if (!e.currentTarget.dataset.cancel) {
                            const v = e.currentTarget.value.trim();
                            renameDemo(d.path, v === d.file ? "" : v);
                          }
                          setRenaming(null);
                        }} />
                    ) : (
                      <button type="button" className="archive__open" onClick={() => openFromArchive(d.path)}
                        title={tr("Открыть демку")}>
                        <b>
                          {d.info?.map && <span className="ar-map" style={{ "--map": mapTint(d.info.map) }}>{mapName(d.info.map)}</span>}
                          {d.title || d.file}
                          {d.info?.score && <span className="ar-score mono">{d.info.score}</span>}
                        </b>
                        <span className="mono dim">
                          {d.title && `${d.file} · `}{d.info?.source && `${d.info.source} · `}{d.info?.matchSec ? tr("{0} мин · ", Math.round(d.info.matchSec / 60)) : ""}
                          {fmtSize(d.size)} · {d.clips} {tr("хайлайтов ·")} {fmtDate(d.openedAt)}
                        </span>
                        <span className="mono dim archive__path">{d.path}</span>
                      </button>
                    )}
                    <div className="archive__acts">
                      {cachedInfo(d.path) && (
                        <button type="button" className={`chip ${archiveOpen === d.path ? "is-on" : ""}`}
                          onClick={() => setArchiveOpen((o) => (o === d.path ? null : d.path))}>{tr("Досье")}</button>
                      )}
                      <button type="button" className="chip" onClick={() => setRenaming(d.path)}>{tr("Переименовать")}</button>
                      <button type="button" className="chip chip--del" onClick={() => removeDemo(d.path)}
                        title={tr("Убрать из архива. Файл на диске останется")}>{tr("Убрать")}</button>
                    </div>
                    {archiveOpen === d.path && (
                      <div className="archive__dz">
                        <MatchDossier info={cachedInfo(d.path)} faceit={cachedInfo(d.path)?.faceit} faceitKey={faceitKey} Hint={Hint} />
                      </div>
                    )}
                  </li>
                ))}
              </ul>
            )}
            {error && <p className="mono err">{trError(error)}</p>}
          </Frame>
        </main>
      ) : tab === FPS_TAB ? (
        <main className="grid" key={tab}>
          <FpsOptimizer Frame={Frame} cs2={paths.cs2} archive={archive} />
        </main>
      ) : tab === SETTINGS_TAB ? (
        <main className="grid" key={tab}>
          <Frame title={tr("Пути")} meta="HLAE + CS2" className="span-2">
            <div className="nums">
              {[["hlae", "HLAE.exe"], ["cs2", "cs2.exe"]].map(([k, l]) => (
                <label className="num" key={k}>
                  <span className="mono dim">{l}</span>
                  <input className="mono" value={paths[k]} onChange={(e) => setPaths({ ...paths, [k]: e.target.value })} />
                </label>
              ))}
            </div>
            <label className="num">
              <span className="mono dim">{tr("куда сохранять хайлайты")}</span>
              <span className="path-pick">
                <input className="mono" value={paths.out} onChange={(e) => setPaths({ ...paths, out: e.target.value })} />
                <button type="button" className="chip" onClick={pickOutDir}>{tr("Выбрать...")}</button>
              </span>
            </label>
            {error && <p className="mono err">{trError(error)}</p>}
          </Frame>

          <Frame title={tr("Оформление")} meta={tr(THEMES.find((t) => t.id === theme)?.name ?? "")} className="span-2"
            help={tr("Меняется сразу и запоминается: при следующем запуске окно откроется в том же виде.")}>
            <div className="theme-pick" role="radiogroup" aria-label={tr("Оформление")}>
              {THEMES.map((t) => (
                <button key={t.id} type="button" role="radio" aria-checked={theme === t.id}
                  className={`theme-card ${theme === t.id ? "is-on" : ""}`} onClick={() => setTheme(t.id)}>
                  {t.id === "lumen" ? (
                    <span className="theme-pv theme-pv--lumen" aria-hidden="true">
                      <span className="pv-side"><i /><i /><i /><i /><i /></span>
                      <span className="pv-body"><i /><i /><i /></span>
                    </span>
                  ) : (
                    <span className="theme-pv theme-pv--hud" aria-hidden="true">
                      <i className="pv-hz" /><span className="pv-top" />
                      <span className="pv-body"><i /><i /></span>
                    </span>
                  )}
                  <span className="theme-card__text"><b>{tr(t.name)}</b><span className="dim">{tr(t.desc)}</span></span>
                  <span className="theme-card__check" aria-hidden="true" />
                </button>
              ))}
            </div>
          </Frame>

          <Frame title={tr("Язык")} meta={lang === "ru" ? "Русский" : "English"} className="span-2"
            help={tr("При первом запуске язык берется из системы. Переключается сразу, без перезапуска.")}>
            <div className="ratios lang-pick" role="radiogroup" aria-label={tr("Язык")}>
              {[["ru", "Русский"], ["en", "English"]].map(([k, l]) => (
                <button key={k} type="button" role="radio" aria-checked={lang === k} className={lang === k ? "is-on" : ""}
                  onClick={() => setLang(k)}>{l}</button>
              ))}
            </div>
          </Frame>

          <Frame title={tr("Видео по умолчанию")} className="span-2"
            meta={`${videoDefault.aspect} · ${RESOLUTIONS.find((r) => r.id === videoDefault.resId)?.label ?? ""}${videoDefault.aspect === "4:3" && videoDefault.stretch ? tr(" · растянуто") : ""}`}
            help={tr("С этого формата начинается каждый клип после запуска программы. В \"Настройках клипа\" его можно поменять для конкретного рендера - по умолчанию останется этот.")}>
            <span className="mono dim sub">{tr("пропорции")}</span>
            <div className="ratios" role="radiogroup" aria-label={tr("Пропорции по умолчанию")}>
              {RATIOS.map((r) => (
                <button key={r} type="button" role="radio" aria-checked={videoDefault.aspect === r}
                  className={videoDefault.aspect === r ? "is-on" : ""} onClick={() => applyVideoDefault({ aspect: r })}>{r}</button>
              ))}
            </div>
            <span className="mono dim sub">{tr("разрешение")}</span>
            <div className="presets" role="radiogroup" aria-label={tr("Разрешение по умолчанию")}>
              {RESOLUTIONS.filter((r) => r.ratio === videoDefault.aspect).map((r) => (
                <button key={r.id} role="radio" aria-checked={videoDefault.resId === r.id} type="button"
                  className={videoDefault.resId === r.id ? "is-on" : ""} onClick={() => applyVideoDefault({ resId: r.id })}>
                  <b className="mono">{r.label}</b>
                  <small className="mono dim">{r.width}×{r.height}</small>
                </button>
              ))}
            </div>
            <div className={`mu-sub ${videoDefault.aspect === "4:3" ? "is-open" : ""}`}>
              <Toggle label={tr("Растягивать 4:3 до 16:9")} hint={tr("Stretched, как в игре - без черных полос")}
                checked={videoDefault.stretch} disabled={videoDefault.aspect !== "4:3"} onChange={(v) => applyVideoDefault({ stretch: v })} />
            </div>
          </Frame>

          <Frame title={tr("Запуск записи")} meta={tr("клавиша {0}", START_KEYS.find(([k]) => k === startKey)?.[1])} className="span-2"
            help={tr("После запуска рендера игра открывает демку, и ничего не пишется, пока ты не нажмешь эту клавишу: можно спокойно досмотреть демку. Поверх игры висит подсказка с клавишей - в запись она не попадает.")}>
            <div className="ratios start-keys" role="radiogroup" aria-label={tr("Клавиша запуска записи")}>
              {START_KEYS.map(([k, l]) => (
                <button key={k} type="button" role="radio" aria-checked={startKey === k} className={startKey === k ? "is-on" : ""}
                  onClick={() => setStartKey(k)}>{l}</button>
              ))}
            </div>
            <p className="mono dim" style={{ margin: 0, fontSize: ".75rem" }}>
              {tr("выбери клавишу, которая в CS2 ни на что не назначена - иначе вместе с записью сработает и ее действие")}
            </p>
          </Frame>

          <Frame title="FACEIT" meta={faceitKey.trim() ? tr("ключ указан") : tr("необязательно")} className="span-2"
            help={tr("В самой демке уровней FACEIT нет - их отдает только FACEIT по ключу API. Ключ бесплатный: developers.faceit.com → App Studio → создать приложение → API Keys → Server side. Ключ хранится только на этом компьютере.")}>
            <label className="num">
              <span className="mono dim">{tr("ключ FACEIT Data API - для уровней и эло игроков в \"Досье матча\"")}</span>
              <input className="mono" value={faceitKey} placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx" spellCheck={false}
                onChange={(e) => setFaceitKey(e.target.value)} />
            </label>
            <Toggle label={tr("Игроки матча в ММ и Premier (эксперимент)")}
              hint={tr("читает ники и SteamID игроков из памяти CS2. Риск VAC-бана: Valve может принять это за чит. Включаешь на свой страх и риск")}
              checked={lobbyMem} onChange={setLobbyMem} />
          </Frame>

          <Frame title={tr("Трей и автозапуск")} meta={closeToTray ? tr("крестик сворачивает в трей") : tr("крестик закрывает программу")} className="span-2"
            help={tr("В трее clipforge почти не тратит ресурсы: окно ничего не рисует, а статистика матчей и закладки хайлайтов пишутся дальше. Открыть — кликом по значку, выйти — правой кнопкой по значку.")}>
            <Toggle label={tr("Сворачивать в трей при закрытии")} hint={tr("крестик прячет окно, а не закрывает программу")}
              checked={closeToTray} onChange={setCloseToTray} />
            <Toggle label={tr("Запускать вместе с Windows")} hint={tr("сразу в трей, без окна - чтобы не пропустить ни одного матча")}
              checked={autostart} onChange={toggleAutostart} />
          </Frame>

          <Frame title={tr("Курица")} meta={chickPrefs.on ? tr("гуляет внизу окна") : tr("спит дома")} className="span-2"
            help={tr("Живёт внизу окна. Её можно гладить курсором, тыкать (только не перестарайся), хватать и бросать. Во время рендера слушает музыку, на готовом рендере радуется, на ошибке паникует. Иногда несёт яйца. На кнопках никогда не стоит.")}>
            <Toggle label={tr("Показывать курицу")} hint={tr("гуляет по низу окна и реагирует на рендер")}
              checked={chickPrefs.on} onChange={(v) => setChickenPrefs({ on: v })} />
            <Toggle label={tr("Звуки курицы")} hint={tr("тихое кудахтанье, только когда окно в фокусе")}
              checked={chickPrefs.sound} disabled={!chickPrefs.on} onChange={(v) => setChickenPrefs({ sound: v })} />
          </Frame>

          <Frame title={tr("Проверка системы")} meta={tr("перед каждым рендером")} className="span-2"
            help={tr("Перед рендером clipforge сам проверяет место на диске, пути к игре и HLAE, драйвер видеокарты и питание ноутбука. Здесь можно посмотреть сводку заранее.")}>
            {sysInfo ? (
              <div className="about">
                {sysInfo.gpus.map(([name, date]) => (
                  <div className="about__row" key={name}><span className="mono dim">{name}</span>
                    <span className="mono">{date ? tr("драйвер от {0}", date) : tr("драйвер не найден")}</span></div>
                ))}
                <div className="about__row"><span className="mono dim">{tr("свободно в папке хайлайтов")}</span>
                  <span className="mono">{sysInfo.free_gb ? tr("{0} ГБ", sysInfo.free_gb) : "—"}</span></div>
                <div className="about__row"><span className="mono dim">{tr("питание")}</span>
                  <span className="mono">{sysInfo.battery ? tr("от батареи") : tr("от сети")}</span></div>
              </div>
            ) : null}
            <button type="button" className="go go--ghost"
              onClick={() => { setSysInfo(null); invoke("system_info", { out: paths.out }).then(setSysInfo).catch(() => {}); }}>
              {tr("Проверить систему")}
            </button>
          </Frame>

          <Frame title={tr("О приложении")} meta="clipforge">
            <div className="about">
              <div className="about__row"><span className="mono dim">{tr("версия")}</span>
                <span className="about__ver">
                  <span className="mono">{APP_VERSION}</span>
                  <button type="button" className="chip" onClick={() => window.dispatchEvent(new Event(UPDATE_CHECK))}>{tr("проверить обновления")}</button>
                </span>
              </div>
              <div className="about__row"><span className="mono dim">{tr("движок записи")}</span><span className="mono">HLAE + ffmpeg</span></div>
              <div className="about__row"><span className="mono dim">{tr("парсер демок")}</span><span className="mono">demoparser2</span></div>
            </div>
          </Frame>

          {/* мастер и сброс — в одном блоке справа от «О приложении», по строке на действие */}
          <Frame title={tr("Мастер настройки")} meta={tr("игра · запись · тест")}>
            <div className="about svc">
              <div className="about__row">
                <span className="dim">{tr("Пройти первую настройку заново: найти CS2, проверить HLAE и папку, записать тестовые 5 секунд.")}</span>
                <button type="button" className="chip svc__btn" disabled={rendering} onClick={() => setSetupOpen(true)}>{tr("Открыть мастер")}</button>
              </div>
              <div className="about__row">
                <span className="dim">{tr("Вернуть пути к HLAE, CS2 и папке вывода к значениям по умолчанию.")}</span>
                <button type="button" className="chip svc__btn" onClick={resetPaths}>{tr("Сбросить пути")}</button>
              </div>
            </div>
          </Frame>

          <RenderCounter Frame={Frame} />
        </main>
      ) : (
        <main className={`grid ${wizard ? "grid--wizard" : ""}`} key="demo-clips">
          {modeSwitch}
          {wizard && (
            <nav className="wz span-2" aria-label={tr("Шаги")}>
              <ol className="wz__steps">
                {wzSteps.map((s, i) => (
                  <li key={s.id}>
                    <button type="button" className={`wz__step ${i === wzStep ? "is-on" : ""} ${i < wzStep ? "is-done" : ""}`}
                      aria-current={i === wzStep ? "step" : undefined} disabled={i > 0 && !wzReady} onClick={() => goStep(i)}>
                      <span className="wz__num">{i < wzStep ? "✓" : i + 1}</span>
                      <span className="wz__text"><b>{tr(s.label)}</b><small>{s.sum}</small></span>
                    </button>
                  </li>
                ))}
              </ol>
              <span className="wz__bar" aria-hidden="true"><i style={{ width: `${(wzStep / (wzSteps.length - 1)) * 100}%` }} /></span>
            </nav>
          )}
          {wzIs("moments") && <>
          <Frame title={tr("Демо-файл")} meta={demo ? tr("загружено") : tr("ожидание")} className="span-2">
            <div
              className={`drop ${over ? "is-over" : ""} ${demo ? "is-loaded" : ""}`}
              onClick={pickFile}
              role="button" tabIndex={0}
              onKeyDown={(e) => e.key === "Enter" && pickFile()}
            >
              <span className="corner tl" /><span className="corner tr" /><span className="corner bl" /><span className="corner br" />
              {switching ? (
                <div className="drop__file drop__file--opening">
                  <b className="mono">{openingTitle}</b>
                  <span className="mono dim"><i className="dz-skel__dot" />{openingMap ? `${mapName(openingMap)} · ` : ""}{tr("открываю...")}</span>
                </div>
              ) : demo ? (
                <div className="drop__file">
                  <b className="mono">{demoTitle}</b>
                  <span className="mono dim">
                    {info && `${mapName(info.map)} · ${info.teams?.map((t) => t.score).join(":") || ""} · `}
                    {fmtSize(demo.size)} · {players.length} {tr("игроков ·")} {clips.length} {tr("моментов")}
                  </span>
                  <span className="drop__hint mono">{tr("нажми или перетащи файл, чтобы открыть другую демку")}</span>
                </div>
              ) : (
                <div className="drop__empty">
                  <b>{parsing ? tr("Анализирую демку...") : tr("Перетащи .dem сюда")}</b>
                  <span className="dim">{tr("или нажми, чтобы выбрать файл. Хайлайты найдутся автоматически.")}</span>
                </div>
              )}
            </div>
            {fixNote && demo && !switching && <p className="demo-fixed">{fixNote}</p>}
            {error && <p className="mono err">{trError(error)}</p>}
          </Frame>

          {(demo || switching) && (
            <Frame title={tr("Досье матча")} meta={switching || infoBusy ? tr("разбираю...") : info ? tr("{0} игроков · {1} киллов", info.players.length, info.facts?.kills ?? 0) : ""} className="span-2"
              help={tr("Все, что можно вытащить из демки сверх обычного: прицелы игроков, точность, контрстрейф, время до убийства, пробежка, чат, настройки сервера. Уровни FACEIT - если в \"Настройках\" указан ключ API.")}>
              <MatchDossier info={switching ? null : info} busy={switching || infoBusy} pendingMap={switching ? openingMap : info?.map || archive.find((d) => d.path === demo?.path)?.info?.map || ""} playerId={playerId} faceit={faceit} faceitErr={faceitErr} faceitKey={faceitKey} Hint={Hint}
                clipCount={clipCount} onPick={(id) => players.some((p) => p.id === id) && setPlayerId(id)}
                onCard={() => makeCard()} />
            </Frame>
          )}

          {/* пока досье считается, анализ не показываем: появится под готовым досье */}
          {!switching && !(demo && infoBusy && !info) && (
          <Frame title={tr("Анализ матча")} meta={tr("{0} событий", events.length)} className="span-2 an-reveal"
            help={tr("Кликай по моментам, чтобы выбрать их для рендера. Ролик можно собрать из нескольких матчей: ниже в блоке \"Ролик\" нажми \"+ моменты из другой демки\" и выбери моменты там - в рендер попадет все выбранное из всех демок.")}>
            {/* игрок выбирается кликом по нику в «Досье матча»; пока досье считается — здесь */}
            {players.length > 0 && !info && (
              <div className="players" role="radiogroup" aria-label={tr("Игрок")}>
                {players.map((p) => (
                  <button key={p.id} type="button" role="radio" aria-checked={playerId === p.id}
                    className={playerId === p.id ? "is-on" : ""} onClick={() => setPlayerId(p.id)}>
                    <b>{p.name}</b>
                    <span className="mono dim">{p.kills} K · {clips.filter((c) => c.steamid === p.id).length} {tr("клипов")}</span>
                  </button>
                ))}
              </div>
            )}

            {info && playerId && (
              <p className="an-player mono dim">
                {tr("игрок")} <b>{players.find((p) => p.id === playerId)?.name}</b> · {myClips.length} {tr("клип. · сменить - клик по нику в досье")}
                <SwarmButton demoPath={demo?.path} steamid={playerId} name={players.find((p) => p.id === playerId)?.name || ""}
                  map={info?.map || (demo && cachedInfo(demo.path)?.map) || ""} cs2={paths.cs2} />
              </p>
            )}
            <div className="chips">
              {[["ace", tr("Эйсы"), stats.ace], ["clutch", tr("Клатчи"), stats.clutch], ["multi", tr("2-4 килла"), stats.multi], ["skill", tr("Красивые фраги"), stats.skill]].map(([k, l, n]) => (
                <button key={k} type="button" className={`chip chip--${k} ${filter[k] ? "is-on" : ""}`}
                  onClick={() => setFilter((f) => ({ ...f, [k]: !f[k] }))}>
                  {l} <b className="mono">{n}</b>
                </button>
              ))}
              <span className="chips__spacer" />
              <span className="mono dim">{tr("выбрано")} {picked.size}{others.length > 0 && tr(" · еще {0} из других демок", others.length)}</span>
            </div>
            {rounds.some((r) => r.kind) && (
              <div className="mo-bar">
                <div className="ratios mo-sort" role="radiogroup" aria-label={tr("Порядок моментов")}>
                  {[["score", tr("По крутости")], ["round", tr("По раундам")]].map(([k, l]) => (
                    <button key={k} type="button" role="radio" aria-checked={momentSort === k} className={momentSort === k ? "is-on" : ""}
                      onClick={() => setMomentSort(k)}>{l}</button>
                  ))}
                </div>
                <span className="chips__spacer" />
                <button type="button" className="chip" onClick={() => pickRounds(new Set(bestRounds()))}
                  title={tr("Эйсы, клатчи и все моменты от \"Топ\" и выше")}>{tr("✦ Лучшие")}</button>
                <button type="button" className="chip" onClick={() => pickRounds(new Set(events.map((r) => r.round)))}>{tr("Все показанные")}</button>
                <button type="button" className="chip" onClick={() => pickRounds(new Set())}>{tr("Снять")}</button>
              </div>
            )}

            {rounds.length === 0 ? (
              <p className="empty dim">{tr("Загрузи демку, и здесь появится шкала раундов с найденными моментами.")}</p>
            ) : (
              <>
                <div className="scale" style={{ gridTemplateColumns: `repeat(${rounds.length}, 1fr)` }} role="group" aria-label={tr("Раунды матча")}>
                  {rounds.map((r, i) => {
                    const hit = shown(r);
                    const type = r.kind || "none";
                    return (
                      <button key={r.round} type="button"
                        className={`bar bar--${hit ? type : "none"} ${picked.has(r.round) && hit ? "is-picked" : ""}`}
                        style={{ "--h": `${r.kind ? 14 + (r.score / topScore) * 86 : 8}%`, "--i": i }}
                        disabled={!hit} onClick={() => toggleRound(r.round)}
                        title={r.kind ? tr("Раунд {0} · {1} баллов · {2}", r.round, r.score, r.tags.map(tagLabel).join(", ")) : tr("Раунд {0}", r.round)}>
                        <span className="bar__fill" />
                      </button>
                    );
                  })}
                </div>
                <div className="scale__axis mono dim"><span>R1</span><span>R12</span><span>R24</span></div>

                <ul className="events mo-list">
                  {events.map((r, i) => {
                    const [, tier, tierName] = tierOf(r.score);
                    const lead = r.clutch ? `1v${r.clutch}` : r.tags[0];
                    const rest = r.tags.filter((t) => t !== lead && !t.startsWith("клатч"));
                    return (
                      <li key={r.round} style={{ "--i": i }}>
                        <button type="button" className={`mo mo--${tier} ${picked.has(r.round) ? "is-picked" : ""}`} onClick={() => toggleRound(r.round)}>
                          <span className="mo-head">
                            <span className="mono dim">R{String(r.round).padStart(2, "0")}</span>
                            <span className={`tag tag--${r.kind}`}>{tagLabel(lead)}</span>
                            <span className={`mo-tier mo-tier--${tier}`}>{tr(tierName)}</span>
                            <b className="mo-score mono">{r.score}</b>
                            <i className="check" />
                          </span>
                          <span className="mo-meter"><i style={{ width: `${Math.min(100, (r.score / topScore) * 100)}%` }} /></span>
                          {rest.length > 0 && (
                            <span className="mo-tags">{rest.slice(0, 5).map((t) => <em key={t}>{tagLabel(t)}</em>)}</span>
                          )}
                        </button>
                        <Scene3DButton clip={myClips.find((c) => c.round === r.round)} demoPath={demo?.path} steamid={playerId}
                          map={info?.map || (demo && cachedInfo(demo.path)?.map) || ""} cs2={paths.cs2} fov={fov} orbitOn={!!fx.camOrbit} />
                      </li>
                    );
                  })}
                </ul>
              </>
            )}
          </Frame>
          )}

          {(demo || others.length > 0) && (
            <ReelPanel archive={archive} mine={mine} others={others} busy={rendering || parsing}
              current={demo && {
                path: demo.path, title: demoTitle,
                map: info?.map || cachedInfo(demo.path)?.map || archive.find((d) => d.path === demo.path)?.info?.map,
              }}
              // явное «добавить из другой демки»: выбор открытой уходит в ролик, даже если это автовыбор
              onAdd={(path) => { touchedRef.current = true; loadPath(path); }}
              onPickFile={() => { touchedRef.current = true; pickFile(); }}
              onOpen={loadPath}
              onRemove={(path) => setReel((l) => l.filter((e) => e.demo !== path))}
              onClear={() => setReel((l) => l.filter((e) => e.demo === demo?.path))} />
          )}
          </>}

          {!wizard ? renderStudio() : STUDIO_TABS.some((t) => t.id === wzId) && renderStudio(false, wzId)}

          {wzIs("render") && wizard && (
            <section className="wz-review span-2" aria-label={tr("Что попадет в рендер")}>
              <button type="button" className="wz-review__item" onClick={() => goStep(0)}>
                <span className="wz-review__ico" aria-hidden="true">★</span>
                <b>{tr("Моменты")}</b>
                <small className="mono dim">{nClips} {tr("клипов")}{multi ? tr(" из {0} демок", nDemos) : ""}</small>
                <span className="wz-review__edit">{tr("изменить")}</span>
              </button>
              {STUDIO_TABS.map((t, i) => (
                <button key={t.id} type="button" className="wz-review__item" onClick={() => goStep(i + 1)}>
                  <span className="wz-review__ico" aria-hidden="true">{t.icon}</span>
                  <b>{tr(t.label)}</b>
                  <small className="mono dim">{studioSummary[t.id]}</small>
                  <span className="wz-review__edit">{tr("изменить")}</span>
                </button>
              ))}
            </section>
          )}

          {wizard && wzId !== "render" && (
            <div className="wz-nav span-2">
              <button type="button" className="go go--ghost wz-nav__back" disabled={wzStep === 0} onClick={() => goStep(wzStep - 1)}>← {tr("Назад")}</button>
              <span className="wz-nav__hint mono dim">
                {wzReady ? tr("шаг {0} из {1}", wzStep + 1, wzSteps.length) : tr("выбери хотя бы один момент, чтобы идти дальше")}
              </span>
              <button type="button" className="go wz-nav__next" disabled={!wzReady} onClick={() => goStep(wzStep + 1)}>
                {tr("Далее: {0}", tr(wzSteps[wzStep + 1].label))} →
              </button>
            </div>
          )}

          {wzIs("render") && <section className="launch span-2">
            <div className="launch__info mono">
              <span>{nClips} {tr("клипов")}{multi && tr(" из {0} демок", nDemos)}</span>
              <span className="dim">≈ {estSize} MB</span>
              <span className={`accent ${rendering ? "pulse" : ""}`}>{stage || (rendering ? tr("рендер...") : progress >= 100 ? tr("готово") : tr("ожидание"))}</span>
            </div>
            <div className={`meter ${rendering ? "is-running" : ""}`} role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(progress)}>
              <div className="meter__track">
                <div className="meter__fill" style={{ width: `${progress}%` }} />
                {Array.from({ length: 19 }, (_, i) => <i key={i} style={{ left: `${(i + 1) * 5}%` }} />)}
              </div>
              <div className="meter__legend mono">
                <span className="y">{progress.toFixed(1)}%</span>
                <span className="dim">{Math.round((progress / 100) * nClips)} / {nClips}</span>
              </div>
            </div>
            {rendering ? (
              <button type="button" className="go go--stop" onClick={stopRender}>{tr("Остановить")}</button>
            ) : (
              <div className="launch__btns">
                {reuseFits && (
                  <button type="button" className="go go--ghost go--reuse" disabled={!canRender} onClick={() => startRender(true, null, multi ? allPicked : null).catch(() => {})}
                    title={tr("Заново наложить музыку, текст, замедления, цифры урона и HUD на запись прошлого рендера - без запуска CS2. Клипы и разрешение должны совпадать; скины, X-ray, FOV и viewmodel остаются как были записаны.")}>
                    {tr("Пересобрать без игры")}
                    <small className="mono">{lastRender.moments || lastRender.clips.length} {tr("клип. ·")} {lastRender.width}×{lastRender.height}</small>
                  </button>
                )}
                {compareList.length > 0 && (
                  <button type="button" className="go go--ghost" onClick={() => setCompareOpen(true)}
                    title={tr("Шторка: слева сырая запись из демки, справа готовый клип с эффектами - тот же момент")}>
                    {tr("До / после")}
                  </button>
                )}
                <button type="button" className="go" disabled={!canRender} onClick={() => startRender(false, null, multi ? allPicked : null).catch(() => {})}>{tr("Запустить рендер")}</button>
              </div>
            )}
          </section>}
          {wizard && wzId === "render" && (
            <div className="wz-nav span-2">
              <button type="button" className="go go--ghost wz-nav__back" onClick={() => goStep(wzStep - 1)}>← {tr("Назад")}</button>
              <span className="wz-nav__hint mono dim">{tr("все готово: проверь и запускай")}</span>
            </div>
          )}
        </main>
      )}

      {compareOpen && compareList.length > 0 && (
        <CompareModal hlae={paths.hlae} list={compareList} onClose={() => setCompareOpen(false)} />
      )}
      {card && (
        <div className="card-modal" onClick={() => setCard(null)}>
          <div className="card-modal__box" onClick={(e) => e.stopPropagation()}>
            <img src={card.url} alt={tr("Карточка игрока")} />
            <div className="card-modal__acts">
              <span className="mono dim">{cardMsg || "1080 × 1920 · PNG"}</span>
              <span className="chips__spacer" />
              <button type="button" className="chip" onClick={() => setCard(null)}>{tr("Закрыть")}</button>
              <button type="button" className="chip" onClick={copyCard}>{tr("Копировать")}</button>
              <button type="button" className="go" onClick={saveCard}>{tr("Сохранить PNG")}</button>
            </div>
          </div>
        </div>
      )}
      <Chicken rendering={rendering} progress={progress} over={over} error={error}
        guide={chickGuide} guideStep={wzStep} onGuide={() => setTab(SETTINGS_TAB)} />
    </div>
  );
}