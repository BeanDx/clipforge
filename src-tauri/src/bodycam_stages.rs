// Этапы установки бодикама, которые собирают ассеты из CS2 самого пользователя (bodycam_install.rs решает, что запускать).
// Инструменты: Source 2 Viewer CLI (выгрузка из pak01), node (склейка glTF), portable Blender (glTF -> FBX),
// UnrealEditor-Cmd с python-скриптами проекта (импорт). Тяжёлые исходники лежат в <проект>/Saved/*_src,
// маленькие файлы, которые читает scene.py (смещения клипов), — в <проект>/Saved/clips/{viewmodel,agent}.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::render::no_window;

pub(crate) const BLENDER_VER: &str = "5.3.0";
const BLENDER_URL: &str = "https://download.blender.org/release/Blender5.3/blender-5.3.0-windows-x64.zip";
// CC0-текстуры Poly Haven для стиля «Кино / после дождя» (hq_mats.py: земля и штукатурка)
const CC0: &[&str] = &["dense_sand", "beige_wall_002"];
const CC0_MAPS: &[&str] = &["diff", "nor_gl", "arm"];
// модели соперников: агент T + P90 в руках и клипы движения (scene.py выбирает по скорости и направлению)
const AGENT_MODELS: &[&str] = &["agents/models/tm_leet/tm_leet_varianta.vmdl_c", "weapons/models/p90/weapon_smg_p90.vmdl_c"];
const AGENT_CLIPS: &[(&str, &str)] = &[
    ("idle_p90_na", "animation/anims/world/rifle/rifle_p90/idle_p90.vnmclip+non_additive.vnmclip_c"),
    ("idle_rifle", "animation/anims/world/rifle/_default_rifle/idle_rifle.vnmclip_c"),
    ("run_n_rifle", "animation/anims/world/rifle/_default_rifle/run_n_rifle.vnmclip_c"),
    ("run_ne_rifle", "animation/anims/world/rifle/_default_rifle/run_ne_rifle.vnmclip_c"),
    ("run_e_rifle", "animation/anims/world/rifle/_default_rifle/run_e_rifle.vnmclip_c"),
    ("run_se_rifle", "animation/anims/world/rifle/_default_rifle/run_se_rifle.vnmclip_c"),
    ("run_s_rifle", "animation/anims/world/rifle/_default_rifle/run_s_rifle.vnmclip_c"),
    ("run_sw_rifle", "animation/anims/world/rifle/_default_rifle/run_sw_rifle.vnmclip_c"),
    ("run_w_rifle", "animation/anims/world/rifle/_default_rifle/run_w_rifle.vnmclip_c"),
    ("run_nw_rifle", "animation/anims/world/rifle/_default_rifle/run_nw_rifle.vnmclip_c"),
    ("walk_n_rifle", "animation/anims/world/rifle/_default_rifle/walk_n_rifle.vnmclip_c"),
    ("walk_ne_rifle", "animation/anims/world/rifle/_default_rifle/walk_ne_rifle.vnmclip_c"),
    ("walk_e_rifle", "animation/anims/world/rifle/_default_rifle/walk_e_rifle.vnmclip_c"),
    ("walk_se_rifle", "animation/anims/world/rifle/_default_rifle/walk_se_rifle.vnmclip_c"),
    ("walk_s_rifle", "animation/anims/world/rifle/_default_rifle/walk_s_rifle.vnmclip_c"),
    ("walk_sw_rifle", "animation/anims/world/rifle/_default_rifle/walk_sw_rifle.vnmclip_c"),
    ("walk_w_rifle", "animation/anims/world/rifle/_default_rifle/walk_w_rifle.vnmclip_c"),
    ("walk_nw_rifle", "animation/anims/world/rifle/_default_rifle/walk_nw_rifle.vnmclip_c"),
    ("shoot_p90_na", "animation/anims/world/rifle/rifle_p90/shoot_p90.vnmclip+non_additive.vnmclip_c"),
    ("death_chest_a", "animation/anims/world/shared/death_chest_a.vnmclip_c"),
];
// импорт viewmodel в UE — пачками: на 30+ пушках за один запуск редактор упирается в память
const VM_BATCH: usize = 5;

// Всё, что нужно этапам: пути и способ сообщить о ходе работы
pub(crate) struct Ctx<'a> {
    pub proj: PathBuf,
    pub tools: PathBuf,
    pub csgo: PathBuf,
    pub engine: PathBuf,
    pub s2v: PathBuf,
    pub cancel: &'a AtomicBool,
    pub progress: &'a dyn Fn(u64, u64),
}

// смещения клипов рук и агента, которые читает scene.py (Saved/clips/{viewmodel,agent} — у каждого проекта свои)
pub(crate) fn clips_dir(proj: &Path, kind: &str) -> PathBuf {
    proj.join("Saved").join("clips").join(kind)
}

pub(crate) fn blender_exe(tools: &Path) -> PathBuf {
    tools.join(format!("blender-{BLENDER_VER}-windows-x64")).join("blender.exe")
}

impl Ctx<'_> {
    fn logs(&self) -> PathBuf {
        let d = self.proj.join("Saved").join("install_logs");
        let _ = fs::create_dir_all(&d);
        d
    }

    fn stopped(&self) -> Result<(), String> {
        if self.cancel.load(Ordering::SeqCst) { Err("установка остановлена".into()) } else { Ok(()) }
    }

    // Процесс с логом в install_logs/<log>.log; ждёт конца и следит за отменой
    fn run(&self, mut cmd: Command, log: &str) -> Result<PathBuf, String> {
        self.stopped()?;
        let path = self.logs().join(format!("{log}.log"));
        let f = fs::File::create(&path).map_err(|e| e.to_string())?;
        cmd.stdout(Stdio::from(f.try_clone().map_err(|e| e.to_string())?)).stderr(Stdio::from(f));
        no_window(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| format!("не удалось запустить {log}: {e}"))?;
        loop {
            if self.cancel.load(Ordering::SeqCst) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("установка остановлена".into());
            }
            match child.try_wait() {
                Ok(Some(_)) => return Ok(path),
                Ok(None) => std::thread::sleep(Duration::from_millis(500)),
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    // Выгрузка одного ресурса из pak01 (или vpk карты) в glTF
    fn s2v(&self, vpk: &Path, file: &str, out: &Path, flags: &[&str], log: &str) -> Result<(), String> {
        let mut c = Command::new(&self.s2v);
        c.arg("-i").arg(vpk).arg("-f").arg(file).arg("-o").arg(out).arg("-d")
            .args(["--gltf_export_format", "gltf"]).args(flags)
            .arg("--game").arg(self.csgo.join("gameinfo.gi"));
        self.run(c, log).map(|_| ())
    }

    fn node(&self, script: &Path, args: &[&str], log: &str) -> Result<String, String> {
        let mut c = crate::render::node_exe();
        c.arg(script).args(args);
        let p = self.run(c, log)?;
        Ok(fs::read_to_string(p).unwrap_or_default())
    }

    fn blender(&self, script: &Path, env: &[(&str, String)], log: &str) -> Result<(), String> {
        let exe = blender_exe(&self.tools);
        if !exe.exists() { return Err("нет Blender: сначала этап «Скачиваю Blender»".into()); }
        let mut c = Command::new(exe);
        c.arg("-b").arg("-P").arg(script).envs(env.iter().map(|(k, v)| (*k, v.as_str())));
        self.run(c, log).map(|_| ())
    }

    // python-скрипт проекта в UnrealEditor-Cmd; ошибка Python в логе — ошибка этапа
    fn ue(&self, script: &str, env: &[(&str, String)], log: &str) -> Result<String, String> {
        if crate::render::process_running("UnrealEditor.exe") {
            return Err("закрой редактор Unreal Engine: установка открывает проект сама".into());
        }
        let mut c = Command::new(crate::bodycam::cmd_exe(&self.engine));
        c.arg(self.proj.join("CS2Cine.uproject"))
            .arg(format!("-ExecutePythonScript={}", self.proj.join("Scripts").join(script).display()))
            .args(["-unattended", "-nosplash", "-nopause", "-stdout", "-FullStdOutLogOutput"])
            .env("UE-LocalDataCachePath", self.proj.join("DerivedDataCache"))
            .envs(env.iter().map(|(k, v)| (*k, v.as_str())));
        let p = self.run(c, log)?;
        let text = fs::read(&p).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
        if text.contains("Traceback (most recent call last)") {
            return Err(format!("{script}: {}", crate::bodycam::log_errors(&p)));
        }
        Ok(text)
    }

    fn content(&self, rel: &str) -> PathBuf {
        self.proj.join("Content").join(rel)
    }
}

fn name_of(res: &str) -> String {
    // weapons/.../weapon_rif_ak47.vmdl_c -> weapon_rif_ak47; idle_p90.vnmclip+non_additive.vnmclip_c -> как задано отдельно
    let b = res.rsplit('/').next().unwrap_or(res);
    b.rsplit_once('.').map(|x| x.0).unwrap_or(b).to_string()
}

fn path_str(p: &Path) -> String {
    p.display().to_string().replace('\\', "/")
}

// ---- Blender: portable-архив с blender.org в <папка установки>/tools ----
pub(crate) fn blender(c: &Ctx) -> Result<(), String> {
    if blender_exe(&c.tools).exists() { return Ok(()); }
    fs::create_dir_all(&c.tools).map_err(|e| e.to_string())?;
    let zip = c.tools.join("blender.zip");
    let on = |d: f64, t: f64| (c.progress)(d as u64, t as u64);
    crate::ffmpeg::download(BLENDER_URL, &zip, &on).map_err(|e| format!("не удалось скачать Blender: {e}"))?;
    c.stopped()?;
    let mut cmd = Command::new("tar");
    cmd.arg("-xf").arg(&zip).arg("-C").arg(&c.tools);
    c.run(cmd, "blender_unzip")?;
    let _ = fs::remove_file(&zip);
    if blender_exe(&c.tools).exists() { Ok(()) } else { Err("не удалось распаковать Blender".into()) }
}

// ---- карта: выгрузка карты, текстуры слоёв, чистка glTF, импорт уровня /Game/Maps/<lvl> и двухслойные материалы ----
// map — карта CS2 (de_dust2), lvl — уровень в UE (Dust2); шаги прогресса: 5
pub(crate) fn map(c: &Ctx, map: &str, lvl: &str) -> Result<(), String> {
    let src = c.proj.join("Saved").join("map_src").join(map);
    fs::create_dir_all(&src).map_err(|e| e.to_string())?;
    let gltf = src.join(format!("{map}.gltf"));
    let prep = c.proj.join("Scripts").join("build").join("map").join("map_prep.cjs");
    (c.progress)(0, 5);
    if !gltf.exists() {
        let vpk = c.csgo.join("maps").join(format!("{map}.vpk"));
        if !vpk.exists() { return Err(format!("в CS2 нет карты {map}: проверь файлы игры в Steam")); }
        c.s2v(&vpk, &format!("maps/{map}.vmap_c"), &gltf,
              &["--gltf_export_materials", "--gltf_textures_adapt"], &format!("{map}_s2v"))?;
        if !gltf.exists() { return Err(format!("Source 2 Viewer не выгрузил карту {map} (лог: install_logs/{map}_s2v.log)")); }
    }
    (c.progress)(1, 5);
    c.node(&prep, &["need", &path_str(&src), map], &format!("{map}_need"))?;
    let need = fs::read_to_string(src.join("need_textures.txt")).unwrap_or_default();
    if !need.trim().is_empty() {
        let mut cmd = Command::new(&c.s2v);
        cmd.arg("-i").arg(c.csgo.join("pak01_dir.vpk")).arg("-f").arg(need.trim()).arg("-d").arg("-o").arg(src.join("layers"));
        c.run(cmd, &format!("{map}_layers"))?;
    }
    (c.progress)(2, 5);
    let out = c.node(&prep, &["prep", &path_str(&src), map], &format!("{map}_prep"))?;
    if !src.join(format!("{map}_ue.gltf")).exists() { return Err(format!("не подготовилась карта {map}: {}", out.trim())); }
    (c.progress)(3, 5);
    // повторная сборка — с чистого места: старый уровень и меши карты UE переиспользует, а не заменяет
    let _ = fs::remove_file(c.content(&format!("Maps/{lvl}.umap")));
    let _ = fs::remove_dir_all(c.content(lvl));
    let env = [("CF_MAPSRC", path_str(&src)), ("CF_MAP", map.to_string()), ("CF_MAPLEVEL", lvl.to_string())];
    c.ue("import_map.py", &env, &format!("{map}_import"))?;
    if !c.content(&format!("Maps/{lvl}.umap")).exists() { return Err(format!("уровень {lvl} не создался (лог: install_logs/{map}_import.log)")); }
    (c.progress)(4, 5);
    c.ue("blend_mats.py", &env, &format!("{map}_blend"))?;
    (c.progress)(5, 5);
    Ok(())
}

// ---- руки с оружием (viewmodel): S2V -> merge.cjs -> Blender -> FBX -> UE; nades = гранаты и C4 ----
fn plan(c: &Ctx) -> Result<Vec<serde_json::Value>, String> {
    let f = c.proj.join("Scripts").join("build").join("vm").join("weapons_plan.json");
    let v: serde_json::Value = serde_json::from_str(&fs::read_to_string(&f).map_err(|e| format!("нет {}: {e}", f.display()))?)
        .map_err(|e| e.to_string())?;
    Ok(v["plan"].as_array().cloned().unwrap_or_default())
}

pub(crate) fn viewmodels(c: &Ctx, nades: bool) -> Result<(), String> {
    let vdir = c.proj.join("Saved").join("viewmodel_src");
    let run = clips_dir(&c.proj, "viewmodel");
    fs::create_dir_all(&vdir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&run).map_err(|e| e.to_string())?;
    let build = c.proj.join("Scripts").join("build").join("vm");
    let plan_file = build.join("weapons_plan.json");
    // план рядом с клипами: по нему scene.py знает, какие пушки есть
    fs::copy(&plan_file, run.join("weapons_plan.json")).map_err(|e| e.to_string())?;
    let list: Vec<serde_json::Value> = plan(c)?.into_iter()
        .filter(|w| matches!(w["cls"].as_str(), Some("nade" | "c4")) == nades).collect();
    let pak = c.csgo.join("pak01_dir.vpk");
    // общие для всех пушек руки со скелетом и перчатки — merge.cjs склеивает с ними каждое оружие
    for (n, r) in [("weapon_arms", "weapons/models/shared/arms/weapon_arms.vmdl_c"),
                   ("glove_fullfinger", "agents/models/shared/arms/glove_fullfinger/glove_fullfinger.vmdl_c")] {
        let out = vdir.join(format!("{n}.gltf"));
        if !out.exists() { c.s2v(&pak, r, &out, &["--gltf_export_materials", "--gltf_export_animations", "--gltf_textures_adapt"], &format!("vm_{n}"))?; }
        if !out.exists() { return Err(format!("Source 2 Viewer не выгрузил {r}")); }
    }
    let total = list.len() as u64 * 2;
    let (mut built, mut failed) = (vec![], vec![]);
    for (i, w) in list.iter().enumerate() {
        c.stopped()?;
        (c.progress)(i as u64, total);
        let key = w["key"].as_str().unwrap_or("");
        let model = w["model"].as_str().unwrap_or("");
        let vm = format!("vm_{key}");
        if vdir.join(format!("{vm}.fbx")).exists() && vdir.join(format!("{vm}_clips.json")).exists() {
            let _ = fs::copy(vdir.join(format!("{vm}_clips.json")), run.join(format!("{vm}_clips.json")));
            built.push(vm); continue;
        }
        let mut res = vec![model.to_string()];
        for k in ["idle", "draw", "shoot", "reload"] {
            if let Some(p) = w["paths"][k].as_str() { res.push(p.to_string()); }
        }
        let mut ok = true;
        for r in &res {
            let n = name_of(r);
            let out = vdir.join(format!("{n}.gltf"));
            if !out.exists() {
                c.s2v(&pak, r, &out, &["--gltf_export_materials", "--gltf_export_animations", "--gltf_textures_adapt"], &format!("vm_{n}"))?;
            }
            if !out.exists() { ok = false; break; }
        }
        if !ok { failed.push(key.to_string()); continue; }
        let wpn = name_of(model);
        let clips: Vec<String> = res[1..].iter().map(|r| name_of(r)).collect();
        let mut args = vec![path_str(&vdir), format!("{vm}.gltf"), "glove_fullfinger".into(), wpn.clone()];
        args.extend(clips.iter().cloned());
        let a: Vec<&str> = args.iter().map(String::as_str).collect();
        c.node(&build.join("merge.cjs"), &a, &format!("{vm}.merge"))?;
        if !vdir.join(format!("{vm}.gltf")).exists() {
            if key == "ak47" { return Err(format!("не склеились руки с AK (лог: install_logs/{vm}.merge.log)")); }
            failed.push(key.to_string()); continue;
        }
        // у старых моделей нет body_hd — тогда оставляем body_legacy
        let keep = if fs::read_to_string(vdir.join(format!("{wpn}.gltf"))).unwrap_or_default().contains("body_hd") { "" } else { "1" };
        c.blender(&build.join("to_fbx2.py"), &[("VMD", path_str(&vdir)), ("VMN", vm.clone()), ("VMCLIPS", clips.join(",")), ("VMKEEP", keep.into())], &format!("{vm}.fbx"))?;
        if !vdir.join(format!("{vm}.fbx")).exists() {
            if key == "ak47" { return Err(format!("Blender не собрал руки с AK (лог: install_logs/{vm}.fbx.log)")); }
            failed.push(key.to_string()); continue;
        }
        let _ = fs::copy(vdir.join(format!("{vm}_clips.json")), run.join(format!("{vm}_clips.json")));
        built.push(vm);
    }
    // импорт пачками
    let n = list.len() as u64;
    for (bi, chunk) in built.chunks(VM_BATCH).enumerate() {
        (c.progress)(n + (bi * VM_BATCH) as u64, total);
        c.ue("vm_import_batch.py", &[("CF_VMSRC", path_str(&vdir)), ("CF_VMLIST", chunk.join(","))], &format!("vm_import_{}{bi}", if nades { "n" } else { "w" }))?;
    }
    if nades {
        c.ue("nades_import.py", &[("CF_VMSRC", path_str(&vdir))], "nades_import")?;
    }
    let missing: Vec<&String> = built.iter().filter(|vm| !c.content(&format!("VM_{vm}/{vm}_Anim.uasset")).exists()).collect();
    if !nades && (failed.iter().any(|k| k == "ak47" || k == "knife") || missing.iter().any(|m| *m == "vm_ak47" || *m == "vm_knife")) {
        return Err("не собрались руки с AK или ножом (логи: Saved/install_logs)".into());
    }
    if !failed.is_empty() || !missing.is_empty() {
        log::warn!("bodycam install: не собрались {failed:?}, не импортировались {missing:?}");
    }
    (c.progress)(total, total);
    Ok(())
}

// ---- модели соперников ----
pub(crate) fn agents(c: &Ctx) -> Result<(), String> {
    let adir = c.proj.join("Saved").join("agent_src");
    fs::create_dir_all(&adir).map_err(|e| e.to_string())?;
    let pak = c.csgo.join("pak01_dir.vpk");
    let total = (AGENT_MODELS.len() + AGENT_CLIPS.len() + 3) as u64;
    let mut step = 0u64;
    for m in AGENT_MODELS {
        let n = name_of(m);
        let out = adir.join(format!("{n}.gltf"));
        if !out.exists() { c.s2v(&pak, m, &out, &["--gltf_export_materials", "--gltf_export_animations", "--gltf_textures_adapt"], &format!("ag_{n}"))?; }
        if !out.exists() { return Err(format!("Source 2 Viewer не выгрузил {m}")); }
        step += 1; (c.progress)(step, total);
    }
    for (n, p) in AGENT_CLIPS {
        let out = adir.join(format!("{n}.gltf"));
        if !out.exists() { c.s2v(&pak, p, &out, &["--gltf_export_animations"], &format!("ag_{n}"))?; }
        if !out.exists() { return Err(format!("Source 2 Viewer не выгрузил клип {n}")); }
        step += 1; (c.progress)(step, total);
    }
    let build = c.proj.join("Scripts").join("build").join("agent");
    let mut args = vec![path_str(&adir), "agent_t.gltf".into(), name_of(AGENT_MODELS[0]), "-".into(), name_of(AGENT_MODELS[1]), "thirdperson".into()];
    args.extend(AGENT_CLIPS.iter().map(|(n, _)| n.to_string()));
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    c.node(&build.join("merge2.cjs"), &a, "ag_merge")?;
    if !adir.join("agent_t.gltf").exists() { return Err("не склеилась модель соперника (лог: install_logs/ag_merge.log)".into()); }
    step += 1; (c.progress)(step, total);
    c.blender(&build.join("agent_fbx.py"), &[("AGD", path_str(&adir))], "ag_fbx")?;
    if !adir.join("agent_t.fbx").exists() { return Err("Blender не собрал FBX соперника (лог: install_logs/ag_fbx.log)".into()); }
    step += 1; (c.progress)(step, total);
    c.ue("agent_import.py", &[("CF_AGSRC", path_str(&adir))], "ag_import")?;
    if !c.content("AgentT/agent_t_Anim.uasset").exists() { return Err("модель соперника не импортировалась (лог: install_logs/ag_import.log)".into()); }
    let run = clips_dir(&c.proj, "agent");
    fs::create_dir_all(&run).map_err(|e| e.to_string())?;
    fs::copy(adir.join("agent_t_clips.json"), run.join("agent_t_clips.json")).map_err(|e| e.to_string())?;
    (c.progress)(total, total);
    Ok(())
}

// CC0-текстуры Poly Haven для стиля «после дождя» (уже скачанные не трогаем); прогресс — шагами 0..total
fn cc0_textures(c: &Ctx, total: u64) -> Result<PathBuf, String> {
    let tex = c.proj.join("Saved").join("cc0_tex");
    fs::create_dir_all(&tex).map_err(|e| e.to_string())?;
    let mut i = 0u64;
    for set in CC0 {
        for m in CC0_MAPS {
            c.stopped()?;
            let f = format!("{set}_{m}_2k.png");
            let dst = tex.join(&f);
            if !dst.exists() {
                let tmp = tex.join(format!("{f}.part"));
                let url = format!("https://dl.polyhaven.org/file/ph-assets/Textures/png/2k/{set}/{f}");
                crate::ffmpeg::download(&url, &tmp, &|_, _| {}).map_err(|e| format!("не удалось скачать {f} с Poly Haven: {e}"))?;
                fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
            }
            i += 1; (c.progress)(i, total);
        }
    }
    Ok(tex)
}

// копия уровня <lvl>_HQ с CC0-рельефом, мокрой землёй и светом «после дождя»
fn rain_copy(c: &Ctx, tex: &Path, map: &str, lvl: &str) -> Result<(), String> {
    let hq = crate::bodycam::rain_level(lvl);
    fs::copy(c.content(&format!("Maps/{lvl}.umap")), c.content(&format!("Maps/{hq}.umap"))).map_err(|e| format!("не удалось скопировать уровень {lvl}: {e}"))?;
    let log = c.ue("hq_setup.py", &[("CF_CC0_TEX", path_str(tex)), ("CF_HQLEVEL", hq.clone()), ("CF_MAP", map.to_string())], &format!("{map}_rain"))?;
    if !log.contains("CF HQ done") { return Err(format!("не собрался стиль «после дождя» для {lvl} (лог: install_logs/{map}_rain.log)")); }
    Ok(())
}

// ---- стиль «Кино / после дождя» для Dust2: CC0-текстуры, копия уровня Dust2_HQ, материалы и свет ----
pub(crate) fn rain(c: &Ctx) -> Result<(), String> {
    let total = (CC0.len() * CC0_MAPS.len()) as u64 + 1;
    let tex = cc0_textures(c, total)?;
    rain_copy(c, &tex, "de_dust2", "Dust2")?;
    (c.progress)(total, total);
    Ok(())
}

// ---- отдельная карта целиком (этап "mirage"): уровень из CS2 + его копия «после дождя» ----
// Отдельным этапом, чтобы у тех, у кого бодикам уже стоит, докачалась только новая карта.
pub(crate) fn extra_map(c: &Ctx, map: &str, lvl: &str) -> Result<(), String> {
    let total = 7u64;
    let p5 = |d: u64, t: u64| (c.progress)(d.min(t), total);
    let sub = Ctx { proj: c.proj.clone(), tools: c.tools.clone(), csgo: c.csgo.clone(), engine: c.engine.clone(), s2v: c.s2v.clone(), cancel: c.cancel, progress: &p5 };
    self::map(&sub, map, lvl)?;
    let tex = cc0_textures(&Ctx { progress: &|_, _| {}, ..sub }, 1)?;
    (c.progress)(6, total);
    rain_copy(c, &tex, map, lvl)?;
    (c.progress)(total, total);
    Ok(())
}

// ---- прогрев шейдеров: пробный рендер пары кадров по искусственной камере на Dust2 ----
// Заодно проверяет, что всё собранное вместе работает: сцена, руки, уровень и рендер MRQ.
pub(crate) fn shaders(c: &Ctx) -> Result<(), String> {
    let base = c.proj.join("Saved").join("install_warmup");
    let data = base.join("data");
    let frames = base.join("frames");
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    fs::create_dir_all(&frames).map_err(|e| e.to_string())?;
    let (t0, t1) = (1000i64, 1064i64);
    // середина Dust2 (у выхода на мид), взгляд на мид
    let cam: Vec<serde_json::Value> = (t0..=t1).map(|t| serde_json::json!({"tick": t, "x": 1335.0, "y": 1362.0, "z": 60.0, "pitch": 2.0, "yaw": 97.0 + (t - t0) as f64 * 0.2, "zfov": 0})).collect();
    let ev = serde_json::json!({"weapon": (t0..=t1).map(|t| serde_json::json!([t, "AK-47"])).collect::<Vec<_>>(), "fires": [], "reloads": [], "throws": [], "plants": []});
    let w = |f: &str, v: &serde_json::Value| fs::write(data.join(f), v.to_string()).map_err(|e| e.to_string());
    w("cam.json", &serde_json::json!(cam))?;
    w("vm_events.json", &ev)?;
    w("players.json", &serde_json::json!([]))?;
    let scripts = c.proj.join("Scripts");
    let mut env = crate::bodycam::read_env(&scripts.join("look_bodycam.env"));
    let rain = c.content(&format!("Maps/{}.umap", crate::bodycam::rain_level("Dust2"))).exists() && scripts.join("look_rain.env").exists();
    if rain {
        for (k, v) in crate::bodycam::read_env(&scripts.join("look_rain.env")) { env.retain(|(a, _)| *a != k); env.push((k, v)); }
    }
    let d = |f: &str| path_str(&data.join(f));
    for (k, v) in [("CF_CAM", d("cam.json")), ("CF_VMEV", d("vm_events.json")), ("CF_PLAYERS", d("players.json")),
                   ("CF_T0", t0.to_string()), ("CF_T1", t1.to_string()), ("CF_FPS", "30".into()), ("CF_AGBAKE", "0".into()),
                   ("CF_OUT", path_str(&frames)), ("CF_RANGE", "10-13".into()), ("CF_RES", "1920x1080".into()), ("CF_SPATIAL", "1".into())] {
        env.retain(|(a, _)| a != k); env.push((k.into(), v));
    }
    let envr: Vec<(&str, String)> = env.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    (c.progress)(0, 2);
    let log = c.ue("scene.py", &envr, "warmup_scene")?;
    if !log.contains("CF scene done") { return Err("пробная сцена не собралась (лог: install_logs/warmup_scene.log)".into()); }
    (c.progress)(1, 2);
    let lvl = if rain { crate::bodycam::rain_level("Dust2") } else { "Dust2".to_string() };
    let mut cmd = Command::new(crate::bodycam::cmd_exe(&c.engine));
    cmd.arg(c.proj.join("CS2Cine.uproject")).arg(format!("/Game/Maps/{lvl}"))
        .args(["-game", "-MoviePipelineConfig=/Game/Seq/RenderCfg", "-LevelSequence=/Game/Seq/Shot", "-windowed", "-resX=1280", "-resY=720",
               "-RenderOffscreen", "-unattended", "-nosplash", "-NoTextureStreaming", "-log", "-stdout", "-FullStdOutLogOutput"])
        .env("UE-LocalDataCachePath", c.proj.join("DerivedDataCache"))
        .envs(envr.iter().map(|(k, v)| (*k, v.as_str())));
    c.run(cmd, "warmup_render")?;
    let n = fs::read_dir(&frames).map(|it| it.filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "png")).count()).unwrap_or(0);
    if n == 0 { return Err("пробный рендер не записал кадров (лог: install_logs/warmup_render.log)".into()); }
    (c.progress)(2, 2);
    Ok(())
}
