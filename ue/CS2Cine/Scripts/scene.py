# Сцена для рендера куска демки в UE5: свет Lumen, небо, туман, камера по тикам демки, конфиг Movie Render Queue.
# Запуск: UnrealEditor-Cmd.exe CS2Cine.uproject -ExecutePythonScript="Scripts/scene.py" -unattended -FullStdOutLogOutput
import unreal, json, math, os, time, random

# карта: имя уровня в /Game/Maps (стиль «Кино / после дождя» — копия Dust2_HQ с CC0-рельефом и мокрой землёй).
# Имя без слеша: Git Bash переписывает «/Game/...» в переменных окружения в путь на диске.
LEVEL = "/Game/Maps/" + os.environ.get("CF_LEVEL", "Dust2").split("/")[-1]
SEQ_DIR = "/Game/Seq"
CAM_JSON = os.environ.get("CF_CAM") or os.path.join(os.environ["LOCALAPPDATA"], "clipforge", "blender_test", "cam2.json")
T_FROM, T_TO, FPS, TICK = int(os.environ.get("CF_T0", "53860")), int(os.environ.get("CF_T1", "53990")), int(os.environ.get("CF_FPS", "30")), 64.0
S = 2.54  # юнит Source = 2.54 см
OUT_DIR = os.environ.get("CF_OUT") or (unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_dir()).rstrip("/") + "/Render")  # приложение кладёт кадры в папку задания

t0 = time.time()
les = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
tools = unreal.AssetToolsHelpers.get_asset_tools()
lib = unreal.EditorAssetLibrary
les.load_level(LEVEL)
# не та карта открылась — падаем, а не пересобираем сцену в чужом уровне
_w = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_editor_world()
if _w is None or _w.get_name() != LEVEL.split("/")[-1]:
    raise RuntimeError(f"CF level: открылась {_w.get_name() if _w else None}, нужна {LEVEL}")

def setp(obj, name, value):
    # имена свойств в UE меняются от версии к версии: не падаем, а пишем в лог
    try: obj.set_editor_property(name, value)
    except Exception as e: unreal.log_warning(f"CF skip {name}: {e}")

def all_of(cls):
    return [a for a in eas.get_all_level_actors() if isinstance(a, cls)]

def tagged(label):
    return [a for a in eas.get_all_level_actors() if a.get_actor_label().startswith("CF_" + label)]

# прошлые запуски скрипта: свои актёры удаляем, чтобы не плодить копии
for a in eas.get_all_level_actors():
    if a.get_actor_label().startswith("CF_"):
        eas.destroy_actor(a)

# ---- декали карты: glTF-импорт делает их полупрозрачными (MI_Default_Blend), а полупрозрачное почти не ловит
# объёмную дымку — против солнца пятна, граффити и буквы точек торчат тёмными прямоугольниками.
# Переводим их в Masked по альфе: рисуются как поверхность, туман и свет как у стены. Стекло остаётся прозрачным.
DECAL_ACTORS = set()  # меши-наклейки: без теней (иначе «висят» над полом) и не ловят лучи пуль
def fix_decals():
    done, seen, shad = 0, set(), 0
    is_decal = lambda m_: isinstance(m_, unreal.MaterialInstanceConstant) and m_.get_editor_property("parent") is not None         and m_.get_editor_property("parent").get_path_name().endswith("MI_Default_Blend") and "glass" not in m_.get_name().lower()
    for a_ in eas.get_all_level_actors():
        for c_ in a_.get_components_by_class(unreal.StaticMeshComponent):
            mats = [m_ for m_ in c_.get_materials() if m_]
            if not mats or not all(is_decal(m_) for m_ in mats): continue
            DECAL_ACTORS.add(a_.get_path_name())
            if c_.get_editor_property("cast_shadow"): c_.set_editor_property("cast_shadow", False); shad += 1
            for m_ in mats:
                if m_.get_path_name() in seen: continue
                seen.add(m_.get_path_name())
                o = m_.get_editor_property("base_property_overrides")
                if o.get_editor_property("override_blend_mode") and o.get_editor_property("blend_mode") == unreal.BlendMode.BLEND_MASKED: continue
                o.set_editor_property("override_blend_mode", True); o.set_editor_property("blend_mode", unreal.BlendMode.BLEND_MASKED)
                o.set_editor_property("override_opacity_mask_clip_value", True)
                o.set_editor_property("opacity_mask_clip_value", float(os.environ.get("CF_DECAL_CLIP", "0.4")))
                m_.set_editor_property("base_property_overrides", o)
                unreal.MaterialEditingLibrary.update_material_instance(m_)
                lib.save_loaded_asset(m_, False); done += 1
    unreal.log(f"CF decals: {len(DECAL_ACTORS)} meshes, {done} materials -> masked, {shad} shadows off")
if os.environ.get("CF_DECAL_MASK", "1") == "1":
    try: fix_decals()
    except Exception as e: unreal.log_warning(f"CF decals: {e}")

# ---- солнце: из карты (glTF light_environment), тёплое, мягкие тени ----
suns = all_of(unreal.DirectionalLight)
sun = suns[0] if suns else eas.spawn_actor_from_class(unreal.DirectionalLight, unreal.Vector(0, 0, 5000))
lc = sun.light_component
setp(lc, "intensity", float(os.environ.get("CF_SUN", "10.0")))
setp(lc, "light_color", unreal.Color(a=255, **dict(zip("rgb", [int(x) for x in os.environ.get("CF_SUNCOL", "255,200,150").split(",")]))))
setp(lc, "atmosphere_sun_light", True)
# угловой размер солнца = ширина полутени: настоящее ~0.53°, 1.0 давало «пушистые» края теней
setp(lc, "light_source_angle", float(os.environ.get("CF_SUNANGLE", "0.25")))
setp(lc, "cast_shadows", True)
setp(lc, "mobility", unreal.ComponentMobility.MOVABLE)
# лучи солнца в пыльном воздухе
setp(lc, "volumetric_scattering_intensity", float(os.environ.get("CF_SHAFTS", "1")))
# стиль может задать положение солнца: «pitch,yaw» (низкое солнце — длинные тени и лучи)
if os.environ.get("CF_SUNROT"):
    sp_, sy_ = [float(x) for x in os.environ["CF_SUNROT"].split(",")]
    sun.set_actor_rotation(unreal.Rotator(roll=0, pitch=sp_, yaw=sy_), False)
if os.environ.get("CF_SHAFTBLOOM", "0") not in ("0", ""):
    setp(lc, "enable_light_shaft_bloom", True); setp(lc, "bloom_scale", 0.4); setp(lc, "bloom_threshold", 0.1)
    setp(lc, "enable_light_shaft_occlusion", True)
unreal.log(f"CF sun rot {sun.get_actor_rotation()}")

# ---- небо и рассеянный свет ----
sky = eas.spawn_actor_from_class(unreal.SkyAtmosphere, unreal.Vector(0, 0, 0)); sky.set_actor_label("CF_SkyAtmosphere")
sl = eas.spawn_actor_from_class(unreal.SkyLight, unreal.Vector(0, 0, 500)); sl.set_actor_label("CF_SkyLight")
slc = sl.light_component
setp(slc, "real_time_capture", True)
setp(slc, "mobility", unreal.ComponentMobility.MOVABLE)
setp(slc, "intensity", float(os.environ.get("CF_SKY", "0.55")))

# ---- лёгкая пустынная дымка (объёмный туман) ----
USE_FOG = os.environ.get("CF_FOG", "0") not in ("0", "")
fog = eas.spawn_actor_from_class(unreal.ExponentialHeightFog, unreal.Vector(0, 0, -200)); fog.set_actor_label("CF_Fog")
fc = fog.component
setp(fc, "fog_density", float(os.environ.get("CF_FOG", "0")) or 0.0)
setp(fc, "fog_height_falloff", 0.08)
setp(fc, "fog_inscattering_luminance", unreal.LinearColor(0.55, 0.45, 0.35, 1))
setp(fc, "enable_volumetric_fog", USE_FOG)  # пыль выключена по умолчанию: шумит и мылит кадр
setp(fc, "volumetric_fog_scattering_distribution", 0.6)
setp(fc, "volumetric_fog_extinction_scale", 0.6)
# пыль: тёплое рассеяние, плотнее у земли
setp(fc, "volumetric_fog_albedo", unreal.Color(r=255, g=226, b=190, a=255))
setp(fc, "volumetric_fog_distance", 6000.0)
setp(fc, "fog_max_opacity", 0.85)
# нейтральная дымка стиля (без жёлтого) и рассеяние вперёд, чтобы лучи были видны против солнца
if os.environ.get("CF_FOGNEUTRAL", "0") not in ("0", ""):
    setp(fc, "fog_inscattering_luminance", unreal.LinearColor(*[float(x) for x in os.environ.get("CF_FOGCOL", "0.60,0.62,0.65").split(",")], 1))
    setp(fc, "volumetric_fog_albedo", unreal.Color(r=250, g=250, b=250, a=255))
    setp(fc, "volumetric_fog_scattering_distribution", float(os.environ.get("CF_FOGSCAT", "0.85")))
    setp(fc, "volumetric_fog_extinction_scale", 1.0)
    setp(fc, "fog_height_falloff", 0.05)
    setp(fc, "volumetric_fog_distance", 8000.0)

# ---- пост-обработка: Lumen, экспозиция, лёгкая цветокоррекция ----
ppv = eas.spawn_actor_from_class(unreal.PostProcessVolume, unreal.Vector(0, 0, 0)); ppv.set_actor_label("CF_PostProcess")
setp(ppv, "unbound", True)
pp = ppv.settings
def ov(name, value):
    pp.set_editor_property("override_" + name, True); pp.set_editor_property(name, value)
ov("dynamic_global_illumination_method", unreal.DynamicGlobalIlluminationMethod.LUMEN)
ov("reflection_method", unreal.ReflectionMethod.LUMEN)
ov("lumen_final_gather_quality", 2.0)
ov("lumen_scene_lighting_quality", 2.0)
ov("lumen_reflection_quality", 2.0)
# тени и закрытые места светлее: больше отражённого света и немного неба «внутрь»
for name, val in (("indirect_lighting_intensity", float(os.environ.get("CF_GI", "1.0"))),
                  ("lumen_skylight_leaking", float(os.environ.get("CF_LEAK", "0.0")))):
    try: ov(name, val)
    except Exception as e: unreal.log_warning(f"CF skip pp {name}: {e}")
# локальная экспозиция: тени вытягиваются, солнце не выбивается (как глаз/хорошая камера)
for name, val in (("local_exposure_shadow_contrast_scale", float(os.environ.get("CF_LSH", "1.0"))),
                  ("local_exposure_highlight_contrast_scale", float(os.environ.get("CF_LHI", "1.0")))):
    try: ov(name, val)
    except Exception as e: unreal.log_warning(f"CF skip pp {name}: {e}")
setp(slc, "light_color", unreal.Color(a=255, **dict(zip("rgb", [int(x) for x in os.environ.get("CF_SKYCOL", "255,236,210").split(",")]))))  # небесный свет теплее: тени не синие
if os.environ.get("CF_WARMSH", "0") == "1":
    ov("color_gain_shadows", unreal.Vector4(1.18, 1.02, 0.78, 1.0))
    ov("color_saturation_shadows", unreal.Vector4(1.0, 1.0, 1.0, 0.75))
# ручная экспозиция без «физической камеры» (иначе CineCamera даёт ~EV 9 и кадр чёрный): EV100 из аргумента
EV = float(os.environ.get("CF_EV", "2.0"))
ov("auto_exposure_method", unreal.AutoExposureMethod.AEM_MANUAL)
ov("auto_exposure_apply_physical_camera_exposure", False)
ov("auto_exposure_bias", EV)
ov("bloom_intensity", 0.35)
ov("vignette_intensity", 0.3)
ov("film_slope", 0.82)
ov("film_toe", 0.55)
ov("color_saturation", unreal.Vector4(1.0, 1.0, 1.0, float(os.environ.get("CF_SAT", "1.18"))))
ov("color_contrast", unreal.Vector4(1.0, 1.0, 1.0, float(os.environ.get("CF_CON", "1.08"))))
# для склейки со слоями из игры: без смаза (слои из игры резкие)
if os.environ.get("CF_NOMB") == "1":
    ov("motion_blur_amount", 0.0)
# тёплый пустынный баланс белого (выше температура — теплее картинка)
ov("white_temp", float(os.environ.get("CF_WB", "8200")))
ov("white_tint", float(os.environ.get("CF_TINT", "0.0")))
ov("color_gain", unreal.Vector4(*[float(x) for x in os.environ.get("CF_GAIN", "1.1,1.0,0.82").split(",")], 1.0))
# «плёнка» как в роликах «CS2 с RTX»: зерно, хроматическая аберрация, ореол от ярких мест, блики линзы
if os.environ.get("CF_FILM", "1") == "1":
    for name, val in (("film_grain_intensity", float(os.environ.get("CF_GRAIN", "0.45"))), ("film_grain_intensity_shadows", 1.0),
                      ("film_grain_texel_size", 1.6), ("scene_fringe_intensity", float(os.environ.get("CF_FRINGE", "2.2"))),
                      ("bloom_intensity", float(os.environ.get("CF_BLOOM", "1.1"))), ("bloom_threshold", 0.6),
                      ("lens_flare_intensity", 0.35), ("lens_flare_bokeh_size", 2.5), ("vignette_intensity", 0.45),
                      ("color_offset_shadows", unreal.Vector4(0.012, 0.006, 0.0, 0.0))):
        try: ov(name, val)
        except Exception as e: unreal.log_warning(f"CF skip pp {name}: {e}")
# ---- вид «как в ролике CS2 with RTX» (CF_LOOK=rtx): длинная выдержка, свечение, дымка в воздухе, мягкий контраст ----
# Молочные тени, персиковые света и мягкие края кадра доделываются после UE в ffmpeg (comp_rtx.txt).
LOOK = os.environ.get("CF_LOOK", "")
if LOOK == "rtx":
    for name, val in (("motion_blur_amount", float(os.environ.get("CF_MB", "0.9"))),  # доля кадра, пока открыт затвор: 0.5 = 180°
                      ("motion_blur_max", 100.0), ("motion_blur_per_object_size", 0.0),
                      ("bloom_intensity", float(os.environ.get("CF_BLOOM", "1.6"))), ("bloom_threshold", -1.0), ("bloom_size_scale", 6.0),
                      ("scene_fringe_intensity", float(os.environ.get("CF_FRINGE", "3.0"))), ("chromatic_aberration_start_offset", 0.25),
                      ("film_grain_intensity", float(os.environ.get("CF_GRAIN", "0.25"))),
                      ("vignette_intensity", 0.55), ("lens_flare_intensity", 0.5),
                      ("film_slope", float(os.environ.get("CF_SLOPE", "0.72"))), ("film_toe", float(os.environ.get("CF_TOE", "0.42"))), ("film_shoulder", 0.3)):
        try: ov(name, val)
        except Exception as e: unreal.log_warning(f"CF skip pp {name}: {e}")
    # автоэкспозиция как у камеры: CF_AE="мин EV,макс EV" — в тени светлее, на солнце темнее (иначе улица выгорает в белое)
    if os.environ.get("CF_AE"):
        ae_min, ae_max = [float(x) for x in os.environ["CF_AE"].split(",")]
        ov("auto_exposure_method", unreal.AutoExposureMethod.AEM_HISTOGRAM)
        for name, val in (("auto_exposure_min_brightness", ae_min), ("auto_exposure_max_brightness", ae_max),
                          ("auto_exposure_bias", float(os.environ.get("CF_AEBIAS", "0.0"))),
                          ("auto_exposure_speed_up", 2.5), ("auto_exposure_speed_down", 2.5),
                          ("auto_exposure_low_percent", 50.0), ("auto_exposure_high_percent", 92.0)):
            try: ov(name, val)
            except Exception as e: unreal.log_warning(f"CF skip pp {name}: {e}")
    # дымка: светлая, держит лучи солнца и засвечивает даль
    setp(fc, "volumetric_fog_albedo", unreal.Color(r=255, g=250, b=242, a=255))
    setp(fc, "fog_inscattering_luminance", unreal.LinearColor(*[float(x) for x in os.environ.get("CF_FOGCOL", "0.62,0.60,0.56").split(",")], 1))
    setp(fc, "volumetric_fog_scattering_distribution", 0.75)
    setp(fc, "volumetric_fog_extinction_scale", float(os.environ.get("CF_FOGEXT", "1.0")))
    setp(fc, "volumetric_fog_distance", 12000.0)
    setp(fc, "fog_height_falloff", float(os.environ.get("CF_FOGFALL", "0.05")))
    setp(slc, "volumetric_scattering_intensity", float(os.environ.get("CF_SKYSHAFTS", "1.0")))
# ---- вид «нательная камера» (CF_LOOK=bodycam): сенсор с быстрой экспозицией, жёсткий контраст, цифровая резкость ----
# Фишай — пост-процесс материал /Game/Bodycam/M_BC_Lens (бочка, углы кадра на месте; сила — параметр K).
# Таймстамп накладывается после UE в ffmpeg (comp_bodycam.txt).
if LOOK == "bodycam":
    for name, val in (("auto_exposure_method", unreal.AutoExposureMethod.AEM_HISTOGRAM),
                      ("auto_exposure_min_brightness", -10.0), ("auto_exposure_max_brightness", 20.0),
                      ("auto_exposure_bias", float(os.environ.get("CF_AEBIAS", "0.5"))),
                      ("auto_exposure_speed_up", 4.0), ("auto_exposure_speed_down", 3.0),
                      ("auto_exposure_low_percent", 50.0), ("auto_exposure_high_percent", 90.0),
                      ("local_exposure_highlight_contrast_scale", 1.0), ("local_exposure_shadow_contrast_scale", 0.85),
                      ("film_slope", 0.95), ("film_toe", 0.58), ("film_shoulder", 0.18), ("film_white_clip", 0.07),
                      ("white_temp", float(os.environ.get("CF_WB", "6700"))),
                      ("color_saturation", unreal.Vector4(1.0, 1.0, 1.0, float(os.environ.get("CF_SAT", "0.92")))),
                      ("color_contrast", unreal.Vector4(1.0, 1.0, 1.0, float(os.environ.get("CF_CON", "1.08")))),
                      ("sharpen", float(os.environ.get("CF_SHARP", "1.3"))),
                      ("scene_fringe_intensity", float(os.environ.get("CF_FRINGE", "1.6"))), ("chromatic_aberration_start_offset", 0.35),
                      ("bloom_intensity", float(os.environ.get("CF_BLOOM", "0.9"))), ("lens_flare_intensity", 0.0),
                      ("vignette_intensity", 0.6), ("film_grain_intensity", float(os.environ.get("CF_GRAIN", "0.1"))),
                      ("motion_blur_amount", float(os.environ.get("CF_MB", "0.2")))):  # короткая выдержка сенсора
        try: ov(name, val)
        except Exception as e: unreal.log_warning(f"CF skip pp {name}: {e}")
    LENS = "/Game/Bodycam/M_BC_Lens"
    if lib.does_asset_exist(LENS):
        lens = unreal.load_asset(LENS)
        K = os.environ.get("CF_BC_K")
        if K:  # своя сила фишая: экземпляр материала с другим K
            mi = unreal.load_asset(LENS + "_MI") if lib.does_asset_exist(LENS + "_MI") else tools.create_asset("M_BC_Lens_MI", "/Game/Bodycam", unreal.MaterialInstanceConstant, unreal.MaterialInstanceConstantFactoryNew())
            unreal.MaterialEditingLibrary.set_material_instance_parent(mi, lens)
            unreal.MaterialEditingLibrary.set_material_instance_scalar_parameter_value(mi, "K", float(K))
            lens = mi
        pp.weighted_blendables = unreal.WeightedBlendables(array=[unreal.WeightedBlendable(weight=1.0, object=lens)])
    else:
        unreal.log_warning("CF bodycam: нет " + LENS + " — кадр без фишая")
setp(ppv, "settings", pp)

# ---- камера по демке ----
rows = sorted(json.load(open(CAM_JSON)), key=lambda q: q["tick"])
rows = [q for q in rows if T_FROM - 2 <= q["tick"] <= T_TO + 2]
for a, b in zip(rows, rows[1:]):
    while b["yaw"] - a["yaw"] > 180: b["yaw"] -= 360
    while b["yaw"] - a["yaw"] < -180: b["yaw"] += 360
def at(t):
    for a, b in zip(rows, rows[1:]):
        if a["tick"] <= t <= b["tick"]:
            k = (t - a["tick"]) / max(1e-6, b["tick"] - a["tick"])
            return {f: a[f] + (b[f] - a[f]) * k for f in ("x", "y", "z", "pitch", "yaw")}
    return rows[-1]
frames = int((T_TO - T_FROM) / TICK * FPS) + 1
# снайперский прицел: zfov из cam.json (угол зума CS2, 0 — без прицела) по кадрам; берётся последний тик не позже кадра
def _zfov(t):
    z = 0
    for q in rows:
        if q["tick"] > t: break
        z = q.get("zfov", 0) or 0
    return z
ZF = [_zfov(T_FROM + f * TICK / FPS) for f in range(frames)]

# Старую секвенцию удаляем. Файл бывает ещё занят (только что закрылся прошлый рендер, антивирус): тогда ждём,
# а если так и не отпустило — очищаем её саму, иначе рендер возьмёт старую сцену.
seq = None
for _ in range(10):
    if not lib.does_asset_exist(SEQ_DIR + "/Shot"): break
    if lib.delete_asset(SEQ_DIR + "/Shot"): break
    time.sleep(1.0)
if lib.does_asset_exist(SEQ_DIR + "/Shot"):
    seq = unreal.load_asset(SEQ_DIR + "/Shot")
    for b in list(seq.get_bindings()): b.remove()
    for t in list(seq.get_tracks()): seq.remove_track(t)
    unreal.log_warning("CF Shot: файл занят - секвенция очищена вместо пересоздания")
else:
    seq = tools.create_asset("Shot", SEQ_DIR, unreal.LevelSequence, unreal.LevelSequenceFactoryNew())
if seq is None: raise RuntimeError("CF Shot: не удалось создать секвенцию")
seq.set_display_rate(unreal.FrameRate(FPS, 1))
seq.set_playback_start(0); seq.set_playback_end(frames)

cam = eas.spawn_actor_from_class(unreal.CineCameraActor, unreal.Vector(0, 0, 0)); cam.set_actor_label("CF_DemoCam")
cc = cam.get_cine_camera_component()
# CF_RES="1920x804" — широкий кадр 2.39:1: угол по горизонтали тот же, срезаются верх и низ
RES_W, RES_H = [int(x) for x in os.environ.get("CF_RES", "1920x1080").split("x")]
fb = cc.filmback; fb.sensor_width = 36.0; fb.sensor_height = 36.0 * RES_H / RES_W; setp(cc, "filmback", fb)
setp(cc, "current_focal_length", 18.0 / math.tan(math.radians(106.26 / 2)))  # fov 90 (4:3) в CS2 = 106.26° по горизонтали для 16:9
if LOOK == "bodycam":  # широкий объектив нательной камеры: CF_BC_FOV° по горизонтали до фишая
    ls = cc.lens_settings; ls.min_focal_length = 4.0; setp(cc, "lens_settings", ls)
    setp(cc, "current_focal_length", 18.0 / math.tan(math.radians(float(os.environ.get("CF_BC_FOV", "120")) / 2)))
fs = cc.focus_settings; fs.focus_method = unreal.CameraFocusMethod.DISABLE
# глубина резкости: CF_DOF="диафрагма,дистанция фокуса в см" — оружие у камеры и даль слегка размыты
if os.environ.get("CF_DOF"):
    fstop, fdist = [float(x) for x in os.environ["CF_DOF"].split(",")]
    ls = cc.lens_settings; ls.min_f_stop = 0.5; ls.min_focal_length = 4.0; setp(cc, "lens_settings", ls)
    setp(cc, "current_aperture", fstop)
    fs.focus_method = unreal.CameraFocusMethod.MANUAL; fs.manual_focus_distance = fdist
setp(cc, "focus_settings", fs)

binding = seq.add_possessable(cam)
tr = binding.add_track(unreal.MovieScene3DTransformTrack)
sec = tr.add_section(); sec.set_range(0, frames)
ch = sec.get_all_channels()  # loc x, y, z, rot x(roll), y(pitch), z(yaw), scale x, y, z
def bodycam_pose():
    """Камера на груди: корпус догоняет взгляд с задержкой, наклон слабее головы, раскачка от шагов и дрожь тела.
    CF_BC_SHAKE — сила тряски (0 — без неё), CF_BC_DROP — на сколько см грудь ниже глаз, CF_BC_TILT — наклон вниз, °."""
    SH = float(os.environ.get("CF_BC_SHAKE", "1.0"))
    DROP, TILT = float(os.environ.get("CF_BC_DROP", "32")), float(os.environ.get("CF_BC_TILT", "6"))
    out, body_yaw, phase = [], None, 0.0
    BC_MOT.clear()
    kb = 1 - math.exp(-1.0 / (FPS * 0.16))  # корпус поворачивается за ~0.16 с
    for f in range(frames):
        t = T_FROM + f * TICK / FPS
        r = at(t)
        a, b = at(t - 3), at(t + 3)
        sp = min(1.0, math.hypot(b["x"] - a["x"], b["y"] - a["y"]) / (6 / TICK) / 250.0)  # доля от скорости бега
        body_yaw = r["yaw"] if body_yaw is None else body_yaw + (r["yaw"] - body_yaw) * kb
        body_yaw = max(r["yaw"] - 35, min(r["yaw"] + 35, body_yaw))  # грудь не отстаёт больше чем на 35°
        phase += sp / FPS / 0.62  # шаг бега ~0.62 с на два шага
        w, s = 2 * math.pi * phase, f / FPS
        # дрожь тела: несколько несоизмеримых синусов, всегда есть, но слабая
        jy = 0.35 * math.sin(s * 7.3) + 0.2 * math.sin(s * 13.1 + 1.7)
        jp = 0.3 * math.sin(s * 8.9 + 0.4) + 0.15 * math.sin(s * 17.3 + 2.2)
        bob = 2.2 * abs(math.sin(w)) * sp  # подскок на каждом шаге, см
        roll = (1.8 * math.sin(w) * sp + 0.25 * math.sin(s * 5.1)) * SH
        yaw_ue = 90.0 - body_yaw + (0.9 * math.sin(w) * sp + jy) * SH
        pitch_ue = -0.35 * r["pitch"] - TILT + (1.2 * math.sin(2 * w) * sp + jp) * SH
        fy = math.radians(90.0 - body_yaw)
        x, y = r["y"] * S + 10 * math.cos(fy), r["x"] * S + 10 * math.sin(fy)  # грудь чуть впереди глаз
        k = BC_KICK[f] if f < len(BC_KICK) else 0.0  # отдача толкает грудь: камера чуть вверх
        BC_MOT.append((sp, w, s, 90.0 - body_yaw))
        out.append((x, y, r["z"] * S - DROP + bob * SH, roll, pitch_ue + 0.7 * k * SH, yaw_ue))
    return out
def bodycam_kick():
    """Отдача по кадрам: на каждый выстрел AK импульс — быстрый подъём за ~35 мс и спад; очередь накапливается (до 1.6)."""
    try: ev = json.load(open(os.environ["CF_VMEV"]))
    except Exception: return []
    shots = sorted(int(round((t - T_FROM) / TICK * FPS)) for t, n in ev.get("fires", []) if "ak" in str(n).lower())
    tau, out = 0.035 * FPS, []
    for f in range(frames):
        v = sum((f - f0 + 0.5) / tau * math.exp(1 - (f - f0 + 0.5) / tau) for f0 in shots if 0 <= f - f0 < 12 * tau)
        out.append(min(1.6, v))
    return out
BC_MOT = []
BC_KICK = bodycam_kick() if LOOK == "bodycam" else []
BC_POSE = bodycam_pose() if LOOK == "bodycam" else None
for f in range(frames):
    r = at(T_FROM + f * TICK / FPS)
    # точка демки (x, y, z) = (y, x, z) * 2.54 см в UE; yaw UE = 90 - yaw демки, pitch вверх положительный
    vals = BC_POSE[f] if BC_POSE and not ZF[f] else (r["y"] * S, r["x"] * S, r["z"] * S, 0.0, -r["pitch"], 90.0 - r["yaw"])
    for i, v in enumerate(vals):
        ch[i].add_key(unreal.FrameNumber(f), v, 0.0, unreal.MovieSceneTimeUnit.DISPLAY_RATE, unreal.MovieSceneKeyInterpolation.LINEAR)
cut = seq.add_track(unreal.MovieSceneCameraCutTrack)
cs = cut.add_section(); cs.set_range(0, frames)
cs.set_camera_binding_id(unreal.MovieSceneSequenceExtensions.get_binding_id(seq, binding))
r0 = at(T_FROM)
cam.set_actor_location_and_rotation(unreal.Vector(r0["y"] * S, r0["x"] * S, r0["z"] * S), unreal.Rotator(0, -r0["pitch"], 90 - r0["yaw"]), False, False)
unreal.log(f"CF camera keyed {frames} frames")
# зум прицела: фокусное расстояние камеры по кадрам (мгновенно, как в CS2). fov CS2 — горизонталь при 4:3 -> 16:9
if any(ZF):
    base_fl = cc.get_editor_property("current_focal_length")
    ls = cc.lens_settings; ls.max_focal_length = max(ls.max_focal_length, 1000.0); setp(cc, "lens_settings", ls)
    cbind = seq.add_possessable(cc)
    ftr = cbind.add_track(unreal.MovieSceneFloatTrack); ftr.set_property_name_and_path("CurrentFocalLength", "CurrentFocalLength")
    fsec = ftr.add_section(); fsec.set_range(0, frames); fch = fsec.get_all_channels()[0]
    prev = None
    for f in range(frames):
        if ZF[f] != prev:
            fl_ = base_fl if not ZF[f] else 18.0 / math.tan(math.atan(math.tan(math.radians(ZF[f] / 2)) * 4 / 3))
            fch.add_key(unreal.FrameNumber(f), fl_, 0.0, unreal.MovieSceneTimeUnit.DISPLAY_RATE, unreal.MovieSceneKeyInterpolation.CONSTANT)
            prev = ZF[f]
    unreal.log(f"CF scope: {sum(1 for z in ZF if z)} frames zoomed")

# ---- 3D-руки с оружием (viewmodel CS2) на камере: смена оружия, доставание, выстрелы, перезарядка — по демке ----
# Каждое оружие — свой скелетный меш (руки + перчатки + оружие) и одна анимация со всеми клипами подряд
# (*_clips.json: смещения в кадрах). Неактивное оружие сжимается в 0 масштабом на дорожке трансформации.
# смещения клипов: проект из установки держит их у себя (Saved/clips), проект разработчика — в %LOCALAPPDATA%\clipforge
_CLIPS = unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_dir()).rstrip("/") + "/Saved/clips"
VMDIR = _CLIPS + "/viewmodel" if os.path.isdir(_CLIPS + "/viewmodel") else os.path.join(os.environ["LOCALAPPDATA"], "clipforge", "viewmodel")
# Руки CS2 со всеми пушками: AK, нож и Deagle собраны вручную, остальные — по weapons_plan.json (build_all.sh -> vm_import_batch.py).
# Все пересобраны со скрутками предплечья (merge.js) в /Game/VM_vm_*; старый AK в /Game/ViewmodelFBX — запасной.
_AK_NEW = lib.does_asset_exist("/Game/VM_vm_ak47/vm_ak47_Anim")
WEAPONS = {
    "ak47": dict(mesh="/Game/VM_vm_ak47/vm_ak47" if _AK_NEW else "/Game/ViewmodelFBX/vm_ak47",
                 anim="/Game/VM_vm_ak47/vm_ak47_Anim" if _AK_NEW else "/Game/ViewmodelFBX/vm_ak47_Anim",
                 clips="vm_ak47_clips.json" if _AK_NEW else "vm_clips.json",
                 idle="idle_ak", shoot="shoot1_ak", reload="reload_ak", draw="draw_ak"),
    "knife": dict(mesh="/Game/VM_vm_knife/vm_knife", anim="/Game/VM_vm_knife/vm_knife_Anim", clips="vm_knife_clips.json",
                  idle="idle_knife", shoot="light_miss1_knife", reload=None, draw="draw_knife"),
    "deagle": dict(mesh="/Game/VM_vm_deagle/vm_deagle", anim="/Game/VM_vm_deagle/vm_deagle_Anim", clips="vm_deagle_clips.json",
                   idle="idle_deagle", shoot="shoot1_deagle", reload="reload_deagle", draw="draw_deagle"),
}
# названия оружия в демке (как пишет демка и как classname weapon_*) -> ключ модели
ALIAS = {"ak-47": "ak47", "ak47": "ak47", "desert eagle": "deagle", "deagle": "deagle"}
# classname в CS2 не всегда совпадает с папкой модели (M4A4 — weapon_m4a1, Glock — weapon_glock)
CLASSNAME = {"glock18": "glock", "m4a4": "m4a1"}
PISTOL_KEYS = {"deagle"}
_plan = os.path.join(VMDIR, "weapons_plan.json")
if os.path.exists(_plan):
    for w in json.load(open(_plan, encoding="utf-8"))["plan"]:
        k = w["key"]
        if not lib.does_asset_exist(f"/Game/VM_vm_{k}/vm_{k}_Anim") or not os.path.exists(os.path.join(VMDIR, f"vm_{k}_clips.json")): continue
        c = w["clips"]
        WEAPONS[k] = dict(mesh=f"/Game/VM_vm_{k}/vm_{k}", anim=f"/Game/VM_vm_{k}/vm_{k}_Anim", clips=f"vm_{k}_clips.json",
                          idle=c["idle"], shoot=c["shoot"], reload=c["reload"], draw=c["draw"], cls=w["cls"])
        for d in w["demo"]: ALIAS[d.lower()] = k
        ALIAS[CLASSNAME.get(k, k)] = k
        if w["cls"] == "pistol": PISTOL_KEYS.add(k)
# гранаты и C4 (cls nade / c4): «выстрел» — бросок / установка бомбы, «перезарядка» — выдернуть чеку
NADE_KEYS = {k for k, W in WEAPONS.items() if W.get("cls") in ("nade", "c4")}
GUNS = tuple(k for k in WEAPONS if k != "knife" and k not in NADE_KEYS)  # из чего летят трассеры и бывает вспышка
# чего нет в WEAPONS — ближайшее по типу: пистолеты как Deagle, прочие пушки как AK, гранаты, C4 и Zeus без моделей — руки с ножом
PISTOLS = ("glock", "usp", "p2000", "hkp2000", "p250", "five-seven", "fiveseven", "tec-9", "tec9",
           "cz75", "elite", "dual berettas", "r8", "revolver")
def wkey(name):
    n = (name or "").lower().replace("weapon_", "")
    if not n or n == "?": return None
    if n in ALIAS and ALIAS[n] in WEAPONS: return ALIAS[n]
    if "knife" in n or "bayonet" in n: return "knife"
    if any(g in n for g in ("grenade", "flashbang", "molotov", "incendiary", "decoy", "c4", "zeus", "taser", "bomb")): return "knife"
    if any(p in n for p in PISTOLS): return "deagle" if lib.does_asset_exist(WEAPONS["deagle"]["anim"]) else "ak47"
    return "ak47"
EVF = os.environ.get("CF_VMEV")
if EVF:
    EV = json.load(open(EVF))
else:  # старый формат: только выстрелы AK
    EV = {"weapon": [], "fires": [[t, "weapon_ak47"] for t in json.load(open(os.environ.get("CF_FIRES") or os.path.join(VMDIR, "fires.json")))], "reloads": []}
fr_of = lambda t: int(round((t - T_FROM) / TICK * FPS))
FLASH = float(os.environ.get("CF_FLASH", "0.8"))  # сила света вспышки, кд (0 — выключено)
def muzzle_light(parent, fire_frames, rel, tag):
    """Точечный свет у дула: горит 2 кадра на каждый выстрел, в остальное время унесён далеко (ключи CONSTANT)."""
    if FLASH <= 0 or not fire_frames: return
    lt = eas.spawn_actor_from_class(unreal.PointLight, unreal.Vector(0, 0, 0)); lt.set_actor_label("CF_Muzzle_" + tag)
    lc_ = lt.point_light_component
    setp(lc_, "intensity_units", unreal.LightUnits.CANDELAS)
    setp(lc_, "intensity", FLASH); setp(lc_, "attenuation_radius", 900.0); setp(lc_, "source_radius", 3.0)
    setp(lc_, "light_color", unreal.Color(r=255, g=160, b=80, a=255)); setp(lc_, "cast_shadows", False)
    setp(lc_, "mobility", unreal.ComponentMobility.MOVABLE)
    lt.attach_to_actor(parent, "", unreal.AttachmentRule.KEEP_RELATIVE, unreal.AttachmentRule.KEEP_RELATIVE, unreal.AttachmentRule.KEEP_RELATIVE, False)
    lb = seq.add_possessable(lt)
    ch_ = lb.add_track(unreal.MovieScene3DTransformTrack).add_section(); ch_.set_range(0, frames); ch_ = ch_.get_all_channels()
    on = set()
    for f in fire_frames: on.update(range(f, f + max(2, FPS // 15)))
    prev = None
    for fi in range(frames):
        st = fi in on
        if st != prev:
            vals = (rel.x, rel.y, rel.z) if st else (0.0, 0.0, -100000.0)
            for i, v in enumerate(vals):
                ch_[i].add_key(unreal.FrameNumber(fi), v, 0.0, unreal.MovieSceneTimeUnit.DISPLAY_RATE, unreal.MovieSceneKeyInterpolation.CONSTANT)
            prev = st
    unreal.log(f"CF muzzle {tag}: {len(fire_frames)} shots")

# ---- трассеры пуль своего AK: CF_TRACER=1 (по умолчанию в bodycam), CF_TRACER_EVERY — каждый N-й выстрел, CF_TRACER_GLOW — яркость ----
# Пуля летит от дула к точке, куда смотрел игрок (луч из глаз по геометрии карты), ~715 м/с; в кадре — отрезок,
# который она прошла за открытый затвор. Каждый трассер — тонкий цилиндр с аддитивным светящимся материалом.
def tracer_material():
    P_ = "/Game/Bodycam/M_Tracer"
    if lib.does_asset_exist(P_): return unreal.load_asset(P_)
    m = tools.create_asset("M_Tracer", "/Game/Bodycam", unreal.Material, unreal.MaterialFactoryNew())
    m.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_UNLIT)
    m.set_editor_property("blend_mode", unreal.BlendMode.BLEND_ADDITIVE)
    MEL = unreal.MaterialEditingLibrary
    col = MEL.create_material_expression(m, unreal.MaterialExpressionConstant3Vector, -500, 0)
    col.set_editor_property("constant", unreal.LinearColor(1.0, 0.45, 0.12, 1.0))
    gl = MEL.create_material_expression(m, unreal.MaterialExpressionScalarParameter, -500, 200)
    gl.set_editor_property("parameter_name", "Glow"); gl.set_editor_property("default_value", 60.0)
    mul = MEL.create_material_expression(m, unreal.MaterialExpressionMultiply, -250, 100)
    MEL.connect_material_expressions(col, "", mul, "A"); MEL.connect_material_expressions(gl, "", mul, "B")
    MEL.connect_material_property(mul, "", unreal.MaterialProperty.MP_EMISSIVE_COLOR)
    MEL.recompile_material(m); lib.save_asset(P_, False)
    return m
# Тела игроков для луча пули: вертикальный цилиндр радиусом 16 юнитов от ног до макушки (72, в приседе 54).
# Без них пуля, попавшая в соперника, пролетала насквозь и трассер упирался в пол за ним.
BODIES = []
if os.environ.get("CF_PLAYERS"):
    for _pl in json.load(open(os.environ["CF_PLAYERS"])):
        BODIES.append((_pl["name"], {q["t"]: q for q in _pl["rows"]}, _pl["rows"]))
def body_hit(o, d, t, skip=None, tmax=1e9):
    best = None
    for name, prow_, rows_ in BODIES:
        if name == skip or not rows_: continue
        q = prow_.get(int(round(t))) or min(rows_, key=lambda x: abs(x["t"] - t))
        if not q.get("alive", True): continue
        cx, cy, z0 = q["y"] * S, q["x"] * S, q["z"] * S
        z1, R = z0 + (72 - 18 * (q.get("duck") or 0)) * S, 16 * S
        ox, oy = o.x - cx, o.y - cy
        a = d.x * d.x + d.y * d.y; b = 2 * (ox * d.x + oy * d.y); c = ox * ox + oy * oy - R * R
        disc = b * b - 4 * a * c
        if a < 1e-9 or disc < 0: continue
        t0 = (-b - math.sqrt(disc)) / (2 * a)
        if t0 < 0 or t0 > tmax or (best is not None and t0 >= best): continue
        if z0 <= o.z + d.z * t0 <= z1: best = t0
    return best
# Отдача: в демке взгляд записан без отдачи (aim punch не пишется), а игрок в очереди тянет прицел вниз, гася её.
# Пули в CS2 летят по взгляду + отдача — почти туда, куда он целился на первом выстреле очереди. Без поправки
# очередь «уходит в пол». Внутри очереди (выстрелы не реже раза в 16 тиков) — pitch первого выстрела + 15% ухода прицела.
SPRAY_KEEP = float(os.environ.get("CF_SPRAY_KEEP", "0.15"))
def spray_pitch(ticks, t, pitch_at):
    ts = sorted(set(ticks)); i = max([k for k, x in enumerate(ts) if x <= t] or [-1])
    if i < 0: return pitch_at(t)
    j = i
    while j > 0 and ts[j] - ts[j - 1] <= 16: j -= 1
    p0, p = pitch_at(ts[j]), pitch_at(t)
    return p0 + SPRAY_KEEP * (p - p0)
# Карта импортирована с Nanite и без данных коллизии — лучи физики UE по ней ничего не находят. Поэтому луч считаем сами:
# по габаритам мешей карты отбираем те, через которые он проходит, и ищем ближайший треугольник (Möller–Trumbore).
_RAY_BOXES, _RAY_TRIS = None, {}
def _ray_boxes():
    global _RAY_BOXES
    if _RAY_BOXES is None:
        _RAY_BOXES = []
        for a_ in eas.get_all_level_actors():
            if type(a_).__name__ != "StaticMeshActor" or a_.get_actor_label().startswith("CF_") or a_.get_path_name() in DECAL_ACTORS: continue
            c_ = a_.static_mesh_component
            if not c_ or not c_.static_mesh: continue
            o_, e_ = a_.get_actor_bounds(False)
            _RAY_BOXES.append(((o_.x - e_.x, o_.y - e_.y, o_.z - e_.z), (o_.x + e_.x, o_.y + e_.y, o_.z + e_.z), a_))
    return _RAY_BOXES
def _ray_tris(a_):
    k_ = a_.get_path_name()
    if k_ not in _RAY_TRIS:
        c_ = a_.static_mesh_component; sm_ = c_.static_mesh; xf = c_.get_world_transform(); out = []
        for si in range(sm_.get_num_sections(0)):
            try: sec_ = unreal.ProceduralMeshLibrary.get_section_from_static_mesh(sm_, 0, si)
            except Exception: continue
            w_ = [xf.transform_location(q) for q in sec_[0]]; w_ = [(q.x, q.y, q.z) for q in w_]; ix = sec_[1]
            for i in range(0, len(ix) - 2, 3):
                p0, p1, p2 = w_[ix[i]], w_[ix[i + 1]], w_[ix[i + 2]]
                out.append((p0, (p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]), (p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2])))
        _RAY_TRIS[k_] = out
    return _RAY_TRIS[k_]
def ray_hit(o, d, tmax):
    """Ближайшее попадание луча o + d*t (UE, см; d единичный) в карту, t ≤ tmax; иначе None."""
    o = (o.x, o.y, o.z); d = (d.x, d.y, d.z)
    inv = [1.0 / x if abs(x) > 1e-9 else None for x in d]
    cand = []
    for lo, hi, a_ in _ray_boxes():
        t0, t1, ok = 0.0, tmax, True
        for i in range(3):
            if inv[i] is None:
                if o[i] < lo[i] or o[i] > hi[i]: ok = False; break
                continue
            u0, u1 = (lo[i] - o[i]) * inv[i], (hi[i] - o[i]) * inv[i]
            if u0 > u1: u0, u1 = u1, u0
            t0, t1 = max(t0, u0), min(t1, u1)
            if t0 > t1: ok = False; break
        if ok: cand.append((t0, a_))
    best = tmax
    for t0, a_ in sorted(cand, key=lambda q: q[0]):
        if t0 >= best: break
        for p0, e1, e2 in _ray_tris(a_):
            px, py, pz = d[1] * e2[2] - d[2] * e2[1], d[2] * e2[0] - d[0] * e2[2], d[0] * e2[1] - d[1] * e2[0]
            det = e1[0] * px + e1[1] * py + e1[2] * pz
            if -1e-7 < det < 1e-7: continue
            f_ = 1.0 / det; sx, sy, sz = o[0] - p0[0], o[1] - p0[1], o[2] - p0[2]
            u = (sx * px + sy * py + sz * pz) * f_
            if u < 0 or u > 1: continue
            qx, qy, qz = sy * e1[2] - sz * e1[1], sz * e1[0] - sx * e1[2], sx * e1[1] - sy * e1[0]
            v = (d[0] * qx + d[1] * qy + d[2] * qz) * f_
            if v < 0 or u + v > 1: continue
            t = (e2[0] * qx + e2[1] * qy + e2[2] * qz) * f_
            if 1.0 < t < best: best = t
    return best if best < tmax else None

# дуло каждой пушки в осях камеры (см, X вперёд, Y вправо, Z вверх): кость wpnTip в первом кадре клипа выстрела,
# повёрнутая как вьюмодель (CF_VM_YAW) и сдвинутая на viewmodel_offset; руки сжаты к объективу (VMK) по тому же лучу,
# поэтому трассер с этой точки в кадре начинается ровно у видимого дула
_MZ = {}
def muzzle_of(k):
    if k in _MZ: return _MZ[k]
    mz = unreal.Vector(55.0, 9.0, -4.0)
    try:
        W_ = WEAPONS[k]; CL_ = json.load(open(os.path.join(VMDIR, W_["clips"])))
        pose = unreal.AnimPoseExtensions.get_anim_pose_at_time(unreal.load_asset(W_["anim"]), (CL_["offsets"][W_["shoot"]] + 1) / CL_["fps"], unreal.AnimPoseEvaluationOptions())
        p = unreal.AnimPoseExtensions.get_bone_pose(pose, "wpnTip", unreal.AnimPoseSpaces.WORLD).translation
        if p.length() > 5:
            yw = math.radians(float(os.environ.get("CF_VM_YAW", "-90")))
            mz = unreal.Vector(p.x * math.cos(yw) - p.y * math.sin(yw), p.x * math.sin(yw) + p.y * math.cos(yw) + 2.5 * 2.54, p.z - 1.5 * 2.54)
    except Exception as e: unreal.log_warning(f"CF muzzle {k}: {e}")
    _MZ[k] = mz
    unreal.log(f"CF muzzle {k}: {mz.x:.1f},{mz.y:.1f},{mz.z:.1f}")
    return mz

# ---- трассеры пуль: свои (CF_TRACER=1, по умолчанию в bodycam) и соперников (CF_TRACER_ENEMY=1, по умолчанию выключены) ----
# Пуля летит от дула к точке, куда смотрел стрелок (луч из глаз по геометрии карты), ~715 м/с; в кадре — отрезок,
# который она прошла за открытый затвор. Каждый трассер — тонкий цилиндр с аддитивным светящимся материалом.
if os.environ.get("CF_TRACER", "1" if LOOK == "bodycam" else "0") == "1":
    EVERY = max(1, int(os.environ.get("CF_TRACER_EVERY", "1")))
    mat = tracer_material()
    V = 71500.0 / FPS            # см за кадр
    SEG = 71500.0 * 0.5 / FPS    # длина штриха: путь за полкадра (затвор 180°)
    W = float(os.environ.get("CF_TRACER_W", "0.35"))  # толщина, см (у объектива фишай раздувает её в разы)
    START = float(os.environ.get("CF_TRACER_START", "150"))  # трассер соперника загорается в стольких см от его дула
    FAR = 8000.0                 # куда летит пуля, если ни во что не попала, см
    cyl = unreal.load_asset("/Engine/BasicShapes/Cylinder")
    aim = lambda yaw_, pit_: unreal.Vector(math.cos(math.radians(-pit_)) * math.cos(math.radians(90.0 - yaw_)), math.cos(math.radians(-pit_)) * math.sin(math.radians(90.0 - yaw_)), math.sin(math.radians(-pit_)))
    cam_at = lambda f_: unreal.Vector(BC_POSE[min(f_, frames - 1)][0], BC_POSE[min(f_, frames - 1)][1], BC_POSE[min(f_, frames - 1)][2]) if BC_POSE else None
    n_tr = {"me": 0, "enemy": 0, "hit": 0}
    PIECES = 7  # на сколько цилиндров делится первый кадр своей пули
    REF = 600.0  # толщина W видна как у штриха в 6 м от камеры: дальше штрих шире, ближе уже — на экране одинаковый
    def tracer(f0, mz, hit, tag):
        path = hit - mz; dist = path.length()
        if dist < 120: return
        u = path / dist
        rot = unreal.MathLibrary.make_rot_from_z(u)
        HIDE = (0.0, 0.0, -100000.0, 0.0, 0.0, 0.0, 0.01, 0.01, 0.01)
        def actor(mesh, suffix):
            a = eas.spawn_actor_from_class(unreal.StaticMeshActor, unreal.Vector(0, 0, -100000)); a.set_actor_label(f"CF_Tracer_{tag}_{f0}{suffix}")
            smc = a.static_mesh_component; smc.set_static_mesh(mesh); smc.set_material(0, mat)
            setp(smc, "mobility", unreal.ComponentMobility.MOVABLE); setp(smc, "cast_shadow", False)
            ch_ = seq.add_possessable(a).add_track(unreal.MovieScene3DTransformTrack).add_section(); ch_.set_range(0, frames); ch_ = ch_.get_all_channels()
            def key(fi, vals):
                for i, v in enumerate(vals):
                    ch_[i].add_key(unreal.FrameNumber(fi), v, 0.0, unreal.MovieSceneTimeUnit.DISPLAY_RATE, unreal.MovieSceneKeyInterpolation.CONSTANT)
            if f0 > 0: key(0, HIDE)
            return key
        mine = tag == "me"
        # свой: первый кадр — штрих от самого дула из нескольких кусков, дальше — по одному цилиндру на кадр
        start = 3.0 if mine else START
        kps = [actor(cyl, f"p{k}") for k in range(PIECES)] if mine else []
        ky = actor(cyl, "")
        i, last_c, last_y = 0, None, None
        while True:
            s0 = start + V * i; s1 = min(dist, s0 + SEG)
            if s0 >= dist or f0 + i >= frames: break
            c = mz + u * ((s0 + s1) / 2)
            ce = cam_at(f0 + i)
            far = (c - ce).length() if ce is not None else (s0 + s1) / 2
            if mine and i == 0:
                # первый кадр своей пули — от самого дула: несколько цилиндров, каждый толщиной по своему расстоянию
                # до объектива, чтобы на экране штрих был ровно тонким от ствола до конца (у ствола он в ~50 см от камеры)
                bnd = [s0 * (s1 / s0) ** (k / PIECES) for k in range(PIECES + 1)]
                for k in range(PIECES):
                    pc = mz + u * ((bnd[k] + bnd[k + 1]) / 2)
                    w = W * ((pc - ce).length() if ce is not None else (bnd[k] + bnd[k + 1]) / 2 + 50) / REF
                    kps[k](f0, (pc.x, pc.y, pc.z, rot.roll, rot.pitch, rot.yaw, w / 100.0, w / 100.0, (bnd[k + 1] - bnd[k]) / 100.0))
                last_c = f0
            elif not mine and ce is not None and far < 250 + (s1 - s0) / 2:
                ky(f0 + i, HIDE)  # чужая пуля рядом с объективом — полоса на весь кадр: этот кадр пропускаем
            else:
                w = W * max(1.0, far / REF)
                ky(f0 + i, (c.x, c.y, c.z, rot.roll, rot.pitch, rot.yaw, w / 100.0, w / 100.0, (s1 - s0) / 100.0)); last_y = f0 + i
            i += 1
        if last_c is not None and last_c + 1 < frames:
            for kp in kps: kp(last_c + 1, HIDE)
        if f0 + i < frames: ky(f0 + i, HIDE)
    t_ray = time.time()
    # свои: из дула пушки в руках, в точку прицела
    wt_ = {t: wkey(n) for t, n in EV["weapon"]}
    def gun_at(t):
        k, best = None, -1
        for tt, kk in wt_.items():
            if tt <= t and tt > best and kk: k, best = kk, tt
        return k
    shots = sorted({(fr_of(t), wkey(wn) or gun_at(t)) for t, wn in EV["fires"] if wkey(wn) in GUNS and 0 <= fr_of(t) < frames})[::EVERY]
    for f0, k in shots:
        t = T_FROM + f0 * TICK / FPS; r = at(t)
        eye = unreal.Vector(r["y"] * S, r["x"] * S, r["z"] * S)
        d = aim(r["yaw"], spray_pitch([tt for tt, _ in EV["fires"]], t, lambda x: at(x)["pitch"]))
        h = ray_hit(eye + d * 20.0, d, FAR)
        hb = body_hit(eye + d * 20.0, d, t, tmax=h if h is not None else FAR)
        if hb is not None: h = hb
        if h is not None: n_tr["hit"] += 1
        hit = eye + d * (20.0 + (h if h is not None else FAR))
        if BC_POSE:
            p = BC_POSE[min(f0, frames - 1)]
            ct = unreal.Transform(unreal.Vector(p[0], p[1], p[2]), unreal.Rotator(roll=p[3], pitch=p[4], yaw=p[5]), unreal.Vector(1, 1, 1))
        else:
            ct = unreal.Transform(eye, unreal.Rotator(roll=0, pitch=-r["pitch"], yaw=90.0 - r["yaw"]), unreal.Vector(1, 1, 1))
        tracer(f0, ct.transform_location(muzzle_of(k if k in WEAPONS else "ak47")), hit, "me"); n_tr["me"] += 1
    # соперники: из ствола у правого плеча, по их взгляду
    if os.environ.get("CF_TRACER_ENEMY", "0") == "1" and os.environ.get("CF_PLAYERS"):
        for pl in json.load(open(os.environ["CF_PLAYERS"])):
            prow = {q["t"]: q for q in pl["rows"]}
            for t in sorted(set(pl.get("fires") or []))[::EVERY]:
                f0 = fr_of(t)
                if not 0 <= f0 < frames: continue
                q = prow.get(t) or min(pl["rows"], key=lambda x: abs(x["t"] - t))
                if not q.get("alive", True) or wkey(q.get("w")) not in GUNS: continue
                eye = unreal.Vector(q["y"] * S, q["x"] * S, (q["z"] + 64 - 18 * (q.get("duck") or 0)) * S)
                d = aim(q["yaw"], spray_pitch(pl.get("fires") or [], t, lambda x: (prow.get(x) or q).get("pitch", 0)))
                right = unreal.Vector(-d.y, d.x, 0.0); right = right / max(1e-6, right.length())
                mz = eye + d * 40.0 + right * 12.0 - unreal.Vector(0, 0, 12.0)
                h = ray_hit(eye + d * 20.0, d, FAR)
                hb = body_hit(eye + d * 20.0, d, t, skip=pl["name"], tmax=h if h is not None else FAR)
                if hb is not None: h = hb
                if h is not None: n_tr["hit"] += 1
                tracer(f0, mz, eye + d * (20.0 + (h if h is not None else FAR)), "en"); n_tr["enemy"] += 1
    unreal.log(f"CF tracers: mine {n_tr['me']}, enemies {n_tr['enemy']}, hit map {n_tr['hit']}, ray {time.time() - t_ray:.1f}s, meshes {len(_RAY_TRIS)}")
# ---- для звука (scripts/bodycam_audio.cjs): куда летят пули рядом с камерой и насколько закрыто место вокруг ----
# shots — выстрелы (свои и соперников, чьи пули проходят ближе 10 м от камеры): откуда, докуда долетели по карте;
# space — каждые 16 тиков дальность до стен по 8 направлениям и до потолка (см; null — дальше предела): эхо в миксе.
# Координаты — как в демке (юниты CS). Файл кладётся рядом с cam.json.
if os.environ.get("CF_AUDIO_PROBE", "1") == "1":
    t_au = time.time()
    AU_FAR = 8000.0
    aim_ = lambda yaw_, pit_: unreal.Vector(math.cos(math.radians(-pit_)) * math.cos(math.radians(90.0 - yaw_)), math.cos(math.radians(-pit_)) * math.sin(math.radians(90.0 - yaw_)), math.sin(math.radians(-pit_)))
    ue2cs = lambda v: [round(v.y / S, 1), round(v.x / S, 1), round(v.z / S, 1)]
    cam_ue = lambda t: (lambda r: unreal.Vector(r["y"] * S, r["x"] * S, r["z"] * S))(at(t))
    au = {"shots": [], "space": []}
    def au_shot(t, who, w, eye, d):
        c = cam_ue(t); v = c - eye
        s = v.x * d.x + v.y * d.y + v.z * d.z
        if who != "me" and (s < 0 or (c - (eye + d * s)).length() > 1000): return
        h = ray_hit(eye + d * 20.0, d, AU_FAR)
        hb = body_hit(eye + d * 20.0, d, t, skip=who, tmax=h if h is not None else AU_FAR)
        if hb is not None: h = hb
        au["shots"].append({"t": t, "who": who, "w": w, "from": ue2cs(eye), "to": ue2cs(eye + d * (20.0 + (h if h is not None else AU_FAR))), "hit": h is not None, "body": hb is not None})
    try:
        for t, wn in EV["fires"]:
            if T_FROM - 8 <= t <= T_TO and wkey(wn) in GUNS:
                r = at(t); au_shot(t, "me", wn, unreal.Vector(r["y"] * S, r["x"] * S, r["z"] * S), aim_(r["yaw"], spray_pitch([tt for tt, _ in EV["fires"]], t, lambda x: at(x)["pitch"])))
        if os.environ.get("CF_PLAYERS"):
            for pl in json.load(open(os.environ["CF_PLAYERS"])):
                prow = {q["t"]: q for q in pl["rows"]}
                for t in sorted(set(pl.get("fires") or [])):
                    if not T_FROM - 64 <= t <= T_TO: continue
                    q = prow.get(t) or min(pl["rows"], key=lambda x: abs(x["t"] - t))
                    if not q.get("alive", True): continue
                    au_shot(t, pl["name"], q.get("w"), unreal.Vector(q["y"] * S, q["x"] * S, (q["z"] + 64 - 18 * (q.get("duck") or 0)) * S), aim_(q["yaw"], spray_pitch(pl.get("fires") or [], t, lambda x: (prow.get(x) or q).get("pitch", 0))))
        AU_DIRS = [unreal.Vector(math.cos(i * math.pi / 4), math.sin(i * math.pi / 4), 0.0) for i in range(8)] + [unreal.Vector(0.0, 0.0, 1.0)]
        t = T_FROM
        while t <= T_TO:
            c = cam_ue(t)
            au["space"].append([t] + [(lambda h: round(h) if h is not None else None)(ray_hit(c, d, 4000.0 if d.z == 0 else 2000.0)) for d in AU_DIRS])
            t += 16
        json.dump(au, open(os.path.join(os.path.dirname(CAM_JSON), "audio_space.json"), "w"))
        unreal.log(f"CF audio probe: shots {len(au['shots'])}, space {len(au['space'])}, {time.time() - t_au:.1f}s, meshes {len(_RAY_TRIS)}")
    except Exception as e: unreal.log_warning(f"CF audio probe: {e}")
if os.environ.get("CF_VM", "1") == "1" and lib.does_asset_exist(WEAPONS["ak47"]["anim"]):
    cc.set_enable_first_person_field_of_view(True)
    cc.set_first_person_field_of_view(float(os.environ.get("CF_VM_FOV") or 2 * math.degrees(math.atan(math.tan(math.radians(34)) * 4 / 3))))  # viewmodel_fov 68
    # руки и оружие не уходят в стены: UE сжимает их к объективу в FirstPersonScale раз (как отдельный слой в CS2)
    try:
        cc.set_editor_property("enable_first_person_scale", True)
        cc.set_editor_property("first_person_scale", float(os.environ.get("CF_VM_FPSCALE", "0.1")))
        unreal.log(f"CF viewmodel first person scale {cc.get_editor_property('first_person_scale')}")
    except Exception as e: unreal.log_warning(f"CF viewmodel first person scale: {e}")
    # оружие в руках по кадрам
    wt = {t: wkey(n) for t, n in EV["weapon"]}
    cur_w, wframe = "ak47", []
    for fi in range(frames):
        k = wt.get(int(round(T_FROM + fi * TICK / FPS)))
        if k: cur_w = k
        wframe.append(cur_w)
    # события по оружию: (кадр, клип)
    events = {k: [] for k in WEAPONS}
    for fi in range(1, frames):
        if wframe[fi] != wframe[fi - 1]: events[wframe[fi]].append((fi, WEAPONS[wframe[fi]]["draw"]))
    for t, wn in EV["fires"]:
        f = fr_of(t); k = wkey(wn)
        if 0 <= f < frames and k in WEAPONS: events[k].append((f, WEAPONS[k]["shoot"]))
    for t in EV["reloads"]:
        f = fr_of(t)
        if 0 <= f < frames and WEAPONS[wframe[f]]["reload"] and wframe[f] not in NADE_KEYS: events[wframe[f]].append((f, WEAPONS[wframe[f]]["reload"]))
    # бросок гранаты: чека выдёргивается заранее (длина клипа), бросок — на тике weapon_fire
    for t, wn in EV.get("throws", []):
        f = fr_of(t); k = wkey(wn)
        if k not in NADE_KEYS or not 0 <= f < frames: continue
        cl_ = json.load(open(os.path.join(VMDIR, WEAPONS[k]["clips"])))
        pull = int(round(cl_["lengths"].get(WEAPONS[k]["reload"], 0) * FPS / cl_["fps"]))
        if pull and f - pull >= 0 and wframe[f - pull] == k: events[k].append((f - pull, WEAPONS[k]["reload"]))
        events[k].append((f, WEAPONS[k]["shoot"]))
    # установка бомбы: клип plant_c4 с тика bomb_beginplant
    for t in EV.get("plants", []):
        f = fr_of(t)
        if "c4" in NADE_KEYS and 0 <= f < frames: events["c4"].append((f, WEAPONS["c4"]["shoot"]))
    vm_rot = unreal.Rotator(roll=0.0, pitch=0.0, yaw=float(os.environ.get("CF_VM_YAW", "-90")))
    tick_res = seq.get_tick_resolution().numerator / max(1, seq.get_tick_resolution().denominator)
    vm_bind = {}
    for key, W in WEAPONS.items():
        if key not in set(wframe) or not lib.does_asset_exist(W["anim"]): continue
        CL = json.load(open(os.path.join(VMDIR, W["clips"])))
        anim = unreal.load_asset(W["anim"]); total = round(anim.get_play_length() * CL["fps"])
        a = eas.spawn_actor_from_class(unreal.SkeletalMeshActor, unreal.Vector(0, 0, 0)); a.set_actor_label("CF_Viewmodel_" + key)
        comp = a.skeletal_mesh_component
        comp.set_skinned_asset_and_update(unreal.load_asset(W["mesh"]), True)
        if os.environ.get("CF_VM_FP", "1") == "1":
            comp.set_first_person_primitive_type(unreal.FirstPersonPrimitiveType.FIRST_PERSON)
        setp(comp, "visibility_based_anim_tick_option", unreal.VisibilityBasedAnimTickOption.ALWAYS_TICK_POSE_AND_REFRESH_BONES)
        setp(comp, "cast_shadow", False)
        a.attach_to_actor(cam, "", unreal.AttachmentRule.SNAP_TO_TARGET, unreal.AttachmentRule.SNAP_TO_TARGET, unreal.AttachmentRule.KEEP_WORLD, False)
        a.set_actor_relative_location(unreal.Vector(0.0, 2.5 * 2.54, -1.5 * 2.54), False, False)
        a.set_actor_relative_rotation(vm_rot, False, False)
        b = seq.add_possessable(a); vm_bind[key] = b
        trk = b.add_track(unreal.MovieSceneSkeletalAnimationTrack)
        def tk(fr, CL=CL): return unreal.FrameNumber(int(round(fr / CL["fps"] * tick_res)))
        # клип события играется один раз (до следующего события), дальше — idle
        evs = sorted(set(events[key]))
        cuts, pos = [], 0
        for i, (f, clip) in enumerate(evs):
            if f > pos: cuts.append((pos, f, W["idle"]))
            nxt = evs[i + 1][0] if i + 1 < len(evs) else frames
            end = min(nxt, f + int(round(CL["lengths"][clip] * FPS / CL["fps"])))
            cuts.append((max(f, pos), end, clip)); pos = end
        if pos < frames: cuts.append((pos, frames, W["idle"]))
        for (s0, s1, clip) in cuts:
            if s1 <= s0: continue
            sec = trk.add_section(); sec.set_range(s0, s1)
            prm = sec.get_editor_property("params"); prm.set_editor_property("animation", anim)
            off, ln = CL["offsets"][clip], CL["lengths"][clip]
            if clip == W["idle"] and key not in ("ak47", "knife") and key not in NADE_KEYS and W["shoot"] in CL["offsets"] and os.environ.get("CF_VM_IDLE_SHOOT", "1") == "1":
                off, ln = CL["offsets"][W["shoot"]], 1  # первый кадр выстрела = оружие в покое, обе руки на месте
                if key in os.environ.get("CF_VM_IDLE_DRAW", "glock18").split(","):  # у глока выстрел начинается со ствола вверх
                    off, ln = CL["offsets"][W["draw"]] + CL["lengths"][W["draw"]] - 1, 1  # последний кадр доставания
            prm.set_editor_property("start_frame_offset", tk(off))
            prm.set_editor_property("end_frame_offset", tk(max(0, total - off - ln)))
            sec.set_editor_property("params", prm)
        unreal.log(f"CF viewmodel {key}: active frames {wframe.count(key)}, events {[c for c in cuts if c[2] != W['idle']]}")
    # ---- покачивание при ходьбе и запаздывание при поворотах (в CS2 это считает код, а не анимации) ----
    # скорость игрока и поворот камеры — из демки; смещения в дюймах в осях камеры: X вперёд, Y вправо, Z вверх
    BOB = float(os.environ.get("CF_BOB", "1.0"))
    # руки и оружие не уходят в стены: уменьшены в VMK раз и придвинуты к объективу во столько же раз —
    # из камеры выглядят точно так же (та же перспектива), но целиком лежат в паре сантиметров от линзы,
    # ближе любой стены (хитбокс игрока не подпускает камеру к стене ближе ~16 юнитов). first person scale в MRQ не работает
    VMK = float(os.environ.get("CF_VM_SHRINK", "0.15"))
    def vel(t, dt=3):
        a, b = at(t - dt), at(t + dt)
        return math.hypot(b["x"] - a["x"], b["y"] - a["y"]) / (2 * dt / TICK)  # юнитов/с по горизонтали
    def ang_vel(t, dt=2):
        a, b = at(t - dt), at(t + dt)
        return (b["yaw"] - a["yaw"]) / (2 * dt / TICK), (b["pitch"] - a["pitch"]) / (2 * dt / TICK)
    chans = {}
    for key, b in vm_bind.items():
        vsec = b.add_track(unreal.MovieScene3DTransformTrack).add_section(); vsec.set_range(0, frames)
        chans[key] = vsec.get_all_channels()
    phase, lag_y, lag_p = 0.0, 0.0, 0.0
    base = (0.0, 2.5, -1.5)  # viewmodel_offset_y (вперёд), _x (вправо), _z (вверх)
    for fi in range(frames):
        t = T_FROM + fi * TICK / FPS
        sp = min(1.0, vel(t) / 250.0)  # доля от скорости бега
        phase += (1.0 / FPS) / 0.98 * sp  # цикл шага ~0.98 с (cl_bobcycle)
        w = 2 * math.pi * phase
        up = (0.42 * math.sin(2 * w) - 0.9 * sp) * BOB
        side = 0.55 * math.sin(w) * sp * BOB
        roll = 1.2 * math.sin(w) * sp * BOB
        yr, pr = ang_vel(t)
        k = 1 - 0.75 ** (30.0 / FPS)  # руки отстают от взгляда и плавно догоняют (одинаково при 30 и 60 к/с)
        lag_y += (max(-6, min(6, -yr * 0.012)) - lag_y) * k
        lag_p += (max(-4, min(4, pr * 0.010)) - lag_p) * k
        loc = (base[0] * 2.54 * VMK, (base[1] + side) * 2.54 * VMK, (base[2] + up * sp) * 2.54 * VMK)
        rot = unreal.MathLibrary.compose_rotators(vm_rot, unreal.Rotator(roll=roll, pitch=-lag_p * BOB, yaw=lag_y * BOB))
        for key, vch in chans.items():
            for i, v in enumerate((loc[0], loc[1], loc[2], rot.roll, rot.pitch, rot.yaw)):
                vch[i].add_key(unreal.FrameNumber(fi), v, 0.0, unreal.MovieSceneTimeUnit.DISPLAY_RATE, unreal.MovieSceneKeyInterpolation.AUTO)
            # видно только оружие в руках; в снайперском прицеле рук не видно, как в CS2
            if fi == 0 or wframe[fi] != wframe[fi - 1] or bool(ZF[fi]) != bool(ZF[fi - 1]):
                s = VMK if wframe[fi] == key and not ZF[fi] else 0.0
                for i in (6, 7, 8):
                    vch[i].add_key(unreal.FrameNumber(fi), s, 0.0, unreal.MovieSceneTimeUnit.DISPLAY_RATE, unreal.MovieSceneKeyInterpolation.CONSTANT)
    # вспышка выстрела — настоящий свет в сцене (освещает руки, оружие и стены), а не наклейка из игры
    my_fires = sorted({fr_of(t) for t, wn in EV["fires"] if wkey(wn) in GUNS and 0 <= fr_of(t) < frames})
    muzzle_light(cam, my_fires, unreal.Vector(55.0, 9.0, -4.0), "me")
    # бодикам: мягкая подсветка спереди только на руки и оружие — в тени у самой камеры Lumen недобирает отражённого света
    FILL = float(os.environ.get("CF_BC_FILL", "0.4"))
    if LOOK == "bodycam" and FILL > 0 and vm_bind:
        for a_ in eas.get_all_level_actors():
            if a_.get_actor_label().startswith("CF_Viewmodel_"): a_.skeletal_mesh_component.set_lighting_channels(True, True, False)
        fl = eas.spawn_actor_from_class(unreal.PointLight, unreal.Vector(0, 0, 0)); fl.set_actor_label("CF_BC_Fill")
        flc = fl.point_light_component
        setp(flc, "mobility", unreal.ComponentMobility.MOVABLE)
        setp(flc, "intensity_units", unreal.LightUnits.CANDELAS); setp(flc, "intensity", FILL)
        setp(flc, "attenuation_radius", 400.0); setp(flc, "source_radius", 40.0); setp(flc, "soft_source_radius", 40.0)
        setp(flc, "light_color", unreal.Color(r=255, g=240, b=222, a=255))
        flc.set_lighting_channels(False, True, False)
        fl.attach_to_actor(cam, "", unreal.AttachmentRule.KEEP_RELATIVE, unreal.AttachmentRule.KEEP_RELATIVE, unreal.AttachmentRule.KEEP_RELATIVE, False)
        fl.set_actor_relative_location(unreal.Vector(80, 0, 40), False, False)
        unreal.log(f"CF bodycam CS hands: fill {FILL} cd")

# ядро смока в юнитах Source (как объём выше: полуширина ~170, полувысота ~85, центр на 48 над точкой разрыва),
# с запасом внутрь: край VDB полупрозрачный, а в CS2 смок непрозрачный
SMK_CORE = []
_SMF = os.environ.get("CF_SMOKES")
if _SMF and os.path.exists(_SMF) and lib.does_asset_exist("/Game/Materials/" + os.environ.get("CF_SMOKE_MAT", "M_CS2SmokeVDB")):
    _kr = float(os.environ.get("CF_SMOKE_HIDE_K", "0.9"))
    for s_ in json.load(open(_SMF)):
        SMK_CORE.append((s_["x"], s_["y"], s_["z"] + 48.0, 170.0 * _kr * float(os.environ.get("CF_SMOKE_R", "360")) / 360.0,
                         85.0 * _kr * float(os.environ.get("CF_SMOKE_H", "270")) / 270.0, s_["t0"] + 0.7 * TICK, s_["t1"] - 1.0 * TICK))
def smoke_hides(t, x, y, z):
    """Луч от камеры до точки проходит через ядро активного смока (или точка внутри него)."""
    if not SMK_CORE: return False
    r_ = at(t); cx, cy, cz = r_["x"], r_["y"], r_["z"]
    for sx, sy, sz, rh, rv, ta, tb in SMK_CORE:
        if not ta <= t <= tb: continue
        # в координатах, где ядро — единичная сфера: ближайшая к центру точка отрезка
        ax, ay, az = (cx - sx) / rh, (cy - sy) / rh, (cz - sz) / rv
        bx, by, bz = (x - sx) / rh, (y - sy) / rh, (z - sz) / rv
        dx, dy, dz = bx - ax, by - ay, bz - az
        dd = dx * dx + dy * dy + dz * dz
        q = 0.0 if dd < 1e-9 else max(0.0, min(1.0, -(ax * dx + ay * dy + az * dz) / dd))
        px, py, pz = ax + dx * q, ay + dy * q, az + dz * q
        if px * px + py * py + pz * pz <= 1.0: return True
    return False

# ---- противники: 3D-агенты CS2 по демке (позиция, взгляд, бег/ходьба по 8 направлениям, стойка, смерть) ----
AGDIR = _CLIPS + "/agent" if os.path.isdir(_CLIPS + "/agent") else os.path.join(os.environ["LOCALAPPDATA"], "clipforge", "agent")
AG_BAKE = os.environ.get("CF_AGBAKE") == "1"
if AG_BAKE:  # agent_bake.py: прицел, выстрелы, наклон по pitch — под этот кусок
    AG_MESH, AG_ANIM = "/Game/AgentBake/agent_bake", "/Game/AgentBake/agent_bake_Anim"
    bake = json.load(open(os.path.join(AGDIR, "agent_bake_clips.json")))
else:
    AG_MESH, AG_ANIM = "/Game/AgentT/agent_t", "/Game/AgentT/agent_t_Anim"
if os.environ.get("CF_AGENTS", "1") == "1" and lib.does_asset_exist(AG_ANIM):
    ag_clips = json.load(open(os.path.join(AGDIR, "agent_t_clips.json")))
    ag_anim = unreal.load_asset(AG_ANIM)
    ag_total = round(ag_anim.get_play_length() * ag_clips["fps"])
    tick_res = seq.get_tick_resolution().numerator / max(1, seq.get_tick_resolution().denominator)
    tk = lambda fr: unreal.FrameNumber(int(round(fr / ag_clips["fps"] * tick_res)))
    DIRS = ["n", "nw", "w", "sw", "s", "se", "e", "ne"]  # шаг 45° против часовой (yaw в демке растёт против часовой)
    AG_YAW = float(os.environ.get("CF_AG_YAW", "0"))
    for pl in json.load(open(os.environ.get("CF_PLAYERS") or os.path.join(AGDIR, "players.json"))):
        prow = {r["t"]: r for r in pl["rows"]}
        def pat(t):
            t0 = int(math.floor(t)); a = prow.get(t0) or prow.get(min(prow, key=lambda k: abs(k - t0))); b = prow.get(t0 + 1, a); k = t - t0
            yb = b["yaw"]
            while yb - a["yaw"] > 180: yb -= 360
            while yb - a["yaw"] < -180: yb += 360
            return {"x": a["x"] + (b["x"] - a["x"]) * k, "y": a["y"] + (b["y"] - a["y"]) * k, "z": a["z"] + (b["z"] - a["z"]) * k, "yaw": a["yaw"] + (yb - a["yaw"]) * k, "alive": a["alive"]}
        # тик смерти: первый мёртвый после живого; убит ещё до отрезка — труп уже лежит (а не падает заново в первом кадре)
        rws = pl["rows"]
        death_t = next((r["t"] for i, r in enumerate(rws) if not r["alive"] and i > 0 and rws[i - 1]["alive"]), None)
        if death_t is None and rws and not rws[0]["alive"]: death_t = rws[0]["t"] - 100000
        act = eas.spawn_actor_from_class(unreal.SkeletalMeshActor, unreal.Vector(0, 0, 0)); act.set_actor_label("CF_Agent_" + pl["name"])
        ac = act.skeletal_mesh_component
        ac.set_skinned_asset_and_update(unreal.load_asset(AG_MESH), True)
        setp(ac, "visibility_based_anim_tick_option", unreal.VisibilityBasedAnimTickOption.ALWAYS_TICK_POSE_AND_REFRESH_BONES)
        ab = seq.add_possessable(act)
        atr = ab.add_track(unreal.MovieScene3DTransformTrack); asec = atr.add_section(); asec.set_range(0, frames); ach = asec.get_all_channels()
        states, ag_hid = [], []
        for fi in range(frames):
            t = T_FROM + fi * TICK / FPS
            r = pat(t)
            if death_t is not None and t >= death_t:
                r = pat(death_t - 1); clip = "death_chest_a"
            else:
                a0, a1 = pat(t - 4), pat(t + 4)
                dx, dy = a1["x"] - a0["x"], a1["y"] - a0["y"]
                sp = math.hypot(dx, dy) / (8 / TICK)
                if sp < 40: clip = "idle_p90_na"
                else:
                    rel = (math.degrees(math.atan2(dy, dx)) - r["yaw"] + 360 + 22.5) % 360
                    clip = ("run_" if sp > 150 else "walk_") + DIRS[int(rel // 45)] + "_rifle"
            states.append(clip)
            # модель смотрит вдоль +Y (как viewmodel) -> yaw актёра = -yaw демки
            # за плотным смоком игрока не видно (в CS2 смок непрозрачный): грудь и голова закрыты — масштаб в ноль
            hid = smoke_hides(t, r["x"], r["y"], r["z"] + 40) and smoke_hides(t, r["x"], r["y"], r["z"] + 66)
            ag_hid.append(hid)
            vals = (r["y"] * S, r["x"] * S, r["z"] * S, 0.0, 0.0, -r["yaw"] + AG_YAW)
            for i, v in enumerate(vals):
                ach[i].add_key(unreal.FrameNumber(fi), v, 0.0, unreal.MovieSceneTimeUnit.DISPLAY_RATE, unreal.MovieSceneKeyInterpolation.LINEAR)
        if any(ag_hid):
            for fi, hid in enumerate(ag_hid):
                if fi == 0 or hid != ag_hid[fi - 1]:
                    for i in (6, 7, 8):
                        ach[i].add_key(unreal.FrameNumber(fi), 0.001 if hid else 1.0, 0.0, unreal.MovieSceneTimeUnit.DISPLAY_RATE, unreal.MovieSceneKeyInterpolation.CONSTANT)
            unreal.log(f"CF agent {pl['name']}: hidden behind smoke {sum(ag_hid)} frames")
        atrk = ab.add_track(unreal.MovieSceneSkeletalAnimationTrack)
        if AG_BAKE:
            # анимация запечена в Blender под этот кусок: один отрезок со смещением игрока
            off = bake["offsets"][pl["name"]]
            sec = atrk.add_section(); sec.set_range(0, frames)
            prm = sec.get_editor_property("params"); prm.set_editor_property("animation", ag_anim)
            prm.set_editor_property("start_frame_offset", tk(off))
            prm.set_editor_property("end_frame_offset", tk(max(0, ag_total - off - bake["frames"])))
            sec.set_editor_property("params", prm)
            unreal.log(f"CF agent {pl['name']}: baked offset {off}, death {death_t}")
            muzzle_light(act, sorted({fr_of(t) for t in pl.get("fires", []) if 0 <= fr_of(t) < frames}), unreal.Vector(0.0, 60.0, 140.0), pl["name"])
            continue
        s0 = 0
        for fi in range(1, frames + 1):
            if fi == frames or states[fi] != states[s0]:
                clip = states[s0]
                off, ln = ag_clips["offsets"][clip], ag_clips["lengths"][clip]
                # смерть играется один раз, дальше держится последний кадр (иначе клип зацикливается)
                parts = [(s0, fi, off, ln)]
                if clip.startswith("death"):
                    # умер до начала отрезка — часть анимации уже прошла
                    done = min(ln - 1, max(0, -fr_of(death_t))) if s0 == 0 else 0
                    rest = ln - done
                    parts = [(s0, min(fi, s0 + rest), off + done, rest)]
                    if fi - s0 > rest: parts.append((s0 + rest, fi, off + ln - 1, 1))
                for (p0, p1, po, pl_) in parts:
                    sec = atrk.add_section(); sec.set_range(p0, p1)
                    prm = sec.get_editor_property("params"); prm.set_editor_property("animation", ag_anim)
                    prm.set_editor_property("start_frame_offset", tk(po))
                    prm.set_editor_property("end_frame_offset", tk(max(0, ag_total - po - pl_)))
                    sec.set_editor_property("params", prm)
                s0 = fi
        from collections import Counter
        unreal.log(f"CF agent {pl['name']}: death {death_t}, states {dict(Counter(states))}")

# ---- смоки: объёмный дым в сцене (Heterogeneous Volume, освещается солнцем, отбрасывает тень) по демке ----
# Облако — готовый VDB в материале (локальные координаты объёма), плотность и срез края — параметры экземпляра.
# Анимировать параметры материала у объёма нельзя (объём пропадает), поэтому рассеивание — это набор копий
# с заранее уменьшенной плотностью, которые по очереди «включаются» масштабом (масштаб анимируется нормально).
SMOKES = os.environ.get("CF_SMOKES")
SMOKE_MAT = "/Game/Materials/" + os.environ.get("CF_SMOKE_MAT", "M_CS2SmokeVDB")  # M_CS2Smoke (шум) в рендере не виден
if SMOKES and lib.does_asset_exist(SMOKE_MAT):
    RXY, RZ = float(os.environ.get("CF_SMOKE_R", "360")), float(os.environ.get("CF_SMOKE_H", "270"))
    D0 = float(os.environ.get("CF_SMOKE_D", "0.25"))
    LEVELS = int(os.environ.get("CF_SMOKE_LEVELS", "14"))
    mel = unreal.MaterialEditingLibrary
    base_mat = unreal.load_asset(SMOKE_MAT)
    def make_mi(i, dens, cut):
        p = f"/Game/Materials/MI_Smoke_{i:02d}"
        if lib.does_asset_exist(p): lib.delete_asset(p)
        mi = tools.create_asset(f"MI_Smoke_{i:02d}", "/Game/Materials", unreal.MaterialInstanceConstant, unreal.MaterialInstanceConstantFactoryNew())
        mel.set_material_instance_parent(mi, base_mat)
        mel.set_material_instance_scalar_parameter_value(mi, "Density", dens)
        mel.set_material_instance_scalar_parameter_value(mi, "EdgeCut", cut)
        mel.set_material_instance_scalar_parameter_value(mi, "Ambient", float(os.environ.get("CF_SMOKE_AMB", "0.3")))
        lib.save_asset(p); return mi
    # уровень 0 — полный смок; дальше по мере рассеивания: плотность к нулю, срез края растёт (сначала тают края)
    mis = [make_mi(i, D0 * (1 - i / LEVELS) ** 1.2, 0.016 + 0.05 * (i / LEVELS) ** 2) for i in range(LEVELS)]
    ZK = float(os.environ.get("CF_SMOKE_ZK", "0.45"))
    for si, s in enumerate(json.load(open(SMOKES))):
        c = unreal.Vector(s["y"] * S, s["x"] * S, s["z"] * S)
        if os.environ.get("CF_SMOKE_TEST"):  # проверка: смок перед камерой в заданном кадре
            r_ = at(T_FROM + int(os.environ["CF_SMOKE_TEST"]) * TICK / FPS); yw = math.radians(r_["yaw"] + float(os.environ.get("CF_SMOKE_SIDE", "0"))); DIST_ = float(os.environ.get("CF_SMOKE_DIST", "280"))
            c = unreal.Vector((r_["y"] + math.sin(yw) * DIST_) * S, (r_["x"] + math.cos(yw) * DIST_) * S, (r_["z"] - 64) * S)
            s = dict(s, t0=T_FROM - 200, t1=(T_FROM + int(os.environ["CF_SMOKE_TEST_END"]) * TICK / FPS) if os.environ.get("CF_SMOKE_TEST_END") else T_TO + 200)
        f0, f1 = fr_of(s["t0"]), fr_of(s["t1"])
        GROW, FADE = int(1.5 * FPS), int(2.2 * FPS)
        fs = f1 - FADE  # начало рассеивания
        def g(f):  # размер: раскрывается ~1.5 с, держится, пока тает — чуть расползается
            if f < f0 + GROW: return 0.3 + 0.7 * (1 - (1 - max(0, f - f0) / GROW) ** 3)
            if f > fs: return 1.0 + 0.12 * (f - fs) / FADE
            return 1.0
        step = max(1, FPS // 10)
        for li, mi in enumerate(mis):
            # окно видимости копии: уровень 0 — от взрыва до начала рассеивания, остальные — свой отрезок рассеивания
            a_, b_ = (f0, fs) if li == 0 else (fs + (li - 1) * FADE // (LEVELS - 1), fs + li * FADE // (LEVELS - 1))
            if li == LEVELS - 1: b_ = f1
            if b_ <= 0 or a_ >= frames or b_ <= a_: continue
            hv = eas.spawn_actor_from_class(unreal.HeterogeneousVolume, c); hv.set_actor_label(f"CF_Smoke{si}_{li:02d}")
            hc = hv.get_components_by_class(unreal.HeterogeneousVolumeComponent)[0]
            hc.set_material(0, mi)
            setp(hc, "cast_shadow", True)
            o, ext = hv.get_actor_bounds(False)
            full = unreal.Vector(RXY * 1.2 / max(1e-3, ext.x), RXY * 1.2 / max(1e-3, ext.y), RZ * 0.8 / max(1e-3, ext.z))
            b = seq.add_possessable(hv)
            ch = b.add_track(unreal.MovieScene3DTransformTrack).add_section(); ch.set_range(0, frames); ch = ch.get_all_channels()
            def put(f, k, interp):
                if not 0 <= f < frames: return
                vals = (c.x, c.y, c.z + RZ * ZK * max(k, 1e-3), 0.0, 0.0, 0.0, full.x * k, full.y * k, full.z * k)
                for i, v in enumerate(vals):
                    ch[i].add_key(unreal.FrameNumber(f), max(v, 1e-3) if i >= 6 else v, 0.0, unreal.MovieSceneTimeUnit.DISPLAY_RATE, interp)
            CONST, LIN = unreal.MovieSceneKeyInterpolation.CONSTANT, unreal.MovieSceneKeyInterpolation.LINEAR
            put(0, 0.0, CONST)
            # ключ на b_-1 держит полный размер до самого конца окна (иначе LIN-сегмент к нулю на b_
            # сжимал копию за пару кадров до смены уровня — смок «проседал» каждые ~5 кадров)
            put(max(0, a_), g(max(0, a_)), LIN)
            for f in range(max(0, a_) + step, min(b_ - 1, frames), step):
                put(f, g(f), LIN)
            if b_ - 1 > max(0, a_): put(b_ - 1, g(b_ - 1), CONST)
            else: put(max(0, a_), g(max(0, a_)), CONST)
            put(b_, 0.0, CONST)
        unreal.log(f"CF smoke {si} at {c.x:.0f},{c.y:.0f},{c.z:.0f} frames {f0}..{f1}, fade {LEVELS} levels from {fs}")

# ---- гранаты и бомба по демке: полёт моделей из CS2, разрывы HE, флешки, огонь молотова, C4 на точке ----
# Модели — /Game/Nades/<ключ> (Scripts/nades_import.py), эффекты свои: свет, объёмные облачка (тот же VDB, что у смоков),
# языки пламени — светящиеся карточки. CF_NADES (nades.json), CF_BOMB (bomb.json) — из scripts/bodycam.cjs.
CONST, LIN = unreal.MovieSceneKeyInterpolation.CONSTANT, unreal.MovieSceneKeyInterpolation.LINEAR
DR = unreal.MovieSceneTimeUnit.DISPLAY_RATE
HIDDEN = (0.0, 0.0, -100000.0, 0.0, 0.0, 0.0, 0.001, 0.001, 0.001)
reg = unreal.AssetRegistryHelpers.get_asset_registry()
ue_pt = lambda x, y, z: unreal.Vector(y * S, x * S, z * S)

def tchan(actor):
    b = seq.add_possessable(actor)
    sec = b.add_track(unreal.MovieScene3DTransformTrack).add_section(); sec.set_range(0, frames)
    return sec.get_all_channels()

def tkey(ch, f, vals, interp=CONST):
    if not 0 <= f < frames: return
    for i, v in enumerate(vals): ch[i].add_key(unreal.FrameNumber(f), float(v), 0.0, DR, interp)

def merge(segs):
    out = []
    for a, b in sorted((max(0, a), min(frames, b)) for a, b in segs):
        if b <= a: continue
        if out and a <= out[-1][1]: out[-1] = (out[-1][0], max(out[-1][1], b))
        else: out.append((a, b))
    return out

def light(tag, pos, segs, cd, radius, rgb, shadows=False):
    """Точечный свет, который горит на отрезках кадров segs (остальное время унесён далеко)."""
    segs = merge(segs)
    if not segs: return
    lt = eas.spawn_actor_from_class(unreal.PointLight, unreal.Vector(0, 0, -100000)); lt.set_actor_label("CF_Nade_L_" + tag)
    c_ = lt.point_light_component
    setp(c_, "mobility", unreal.ComponentMobility.MOVABLE)
    setp(c_, "intensity_units", unreal.LightUnits.CANDELAS); setp(c_, "intensity", cd)
    setp(c_, "attenuation_radius", radius); setp(c_, "source_radius", 10.0)
    setp(c_, "light_color", unreal.Color(r=rgb[0], g=rgb[1], b=rgb[2], a=255)); setp(c_, "cast_shadows", shadows)
    ch = tchan(lt)
    on = (pos.x, pos.y, pos.z, 0, 0, 0, 1, 1, 1)
    if segs[0][0] > 0: tkey(ch, 0, HIDDEN)
    for a, b in segs:
        tkey(ch, a, on)
        if b < frames: tkey(ch, b, HIDDEN)

def nade_meshes(key):
    return sorted(str(a.package_name) for a in reg.get_assets_by_path(f"/Game/Nades/{key}", recursive=True)
                  if str(a.asset_class_path.asset_name) in ("SkeletalMesh", "StaticMesh"))

def spawn_model(key, tag, size_cm):
    """Модель из CS2; масштаб — по самой длинной стороне первого меша (единицы glTF из Source 2 Viewer не угадываем)."""
    paths = nade_meshes(key)
    if not paths: return [], 1.0
    acts, k = [], 1.0
    for i, p in enumerate(paths):
        m = unreal.load_asset(p)
        if isinstance(m, unreal.SkeletalMesh):
            a = eas.spawn_actor_from_class(unreal.SkeletalMeshActor, unreal.Vector(0, 0, -100000)); a.skeletal_mesh_component.set_skinned_asset_and_update(m, True)
            comp = a.skeletal_mesh_component
        else:
            a = eas.spawn_actor_from_class(unreal.StaticMeshActor, unreal.Vector(0, 0, -100000)); a.static_mesh_component.set_static_mesh(m)
            comp = a.static_mesh_component
        setp(comp, "mobility", unreal.ComponentMobility.MOVABLE)
        a.set_actor_label(f"CF_Nade_{tag}_{i}")
        if i == 0:
            ext = m.get_bounds().box_extent
            k = size_cm / max(1e-3, 2 * max(ext.x, ext.y, ext.z))
        acts.append(a)
    return acts, k

PUFF_MIS = {}
def puff_mis(name, dens, amb, levels):
    """Копии материала смока с убывающей плотностью: облако тает, переключая копии масштабом (как у смоков)."""
    if name in PUFF_MIS: return PUFF_MIS[name]
    base = "/Game/Materials/M_CS2SmokeVDB"
    if not lib.does_asset_exist(base): PUFF_MIS[name] = []; return []
    mel_ = unreal.MaterialEditingLibrary; out = []
    for i in range(levels):
        p = f"/Game/Materials/MI_{name}_{i:02d}"
        if lib.does_asset_exist(p): lib.delete_asset(p)
        mi = tools.create_asset(f"MI_{name}_{i:02d}", "/Game/Materials", unreal.MaterialInstanceConstant, unreal.MaterialInstanceConstantFactoryNew())
        mel_.set_material_instance_parent(mi, unreal.load_asset(base))
        mel_.set_material_instance_scalar_parameter_value(mi, "Density", dens * (1 - i / levels) ** 1.2)
        mel_.set_material_instance_scalar_parameter_value(mi, "EdgeCut", 0.016 + 0.06 * (i / levels) ** 2)
        mel_.set_material_instance_scalar_parameter_value(mi, "Ambient", amb)
        lib.save_asset(p); out.append(mi)
    PUFF_MIS[name] = out
    return out

def puff(tag, c, f0, grow, hold, fade, rxy, rz, mis):
    """Объёмное облако: раскрывается за grow кадров, держится hold, тает за fade (по копиям mis)."""
    if not mis: return
    L = len(mis); fs = f0 + grow + hold
    for li, mi in enumerate(mis):
        a_, b_ = (f0, fs) if li == 0 else (fs + (li - 1) * fade // max(1, L - 1), fs + li * fade // max(1, L - 1))
        if b_ <= 0 or a_ >= frames or b_ <= a_: continue
        hv = eas.spawn_actor_from_class(unreal.HeterogeneousVolume, c); hv.set_actor_label(f"CF_Nade_P_{tag}_{li:02d}")
        hc = hv.get_components_by_class(unreal.HeterogeneousVolumeComponent)[0]
        hc.set_material(0, mi); setp(hc, "cast_shadow", True)
        o, ext = hv.get_actor_bounds(False)
        full = (rxy / max(1e-3, ext.x), rxy / max(1e-3, ext.y), rz / max(1e-3, ext.z))
        ch = tchan(hv)
        def g(f):
            return 0.35 + 0.65 * (1 - (1 - min(1.0, max(0, f - f0) / max(1, grow))) ** 3) + 0.15 * max(0, f - fs) / max(1, fade)
        def put(f, interp):
            k = g(f); tkey(ch, f, (c.x, c.y, c.z + rz * 0.5 * k, 0, 0, 0, full[0] * k, full[1] * k, full[2] * k), interp)
        tkey(ch, 0, HIDDEN)
        a0 = max(0, a_)
        for f in range(a0, min(b_ - 1, frames), 2): put(f, LIN)
        if b_ - 1 > a0: put(b_ - 1, CONST)
        if b_ < frames: tkey(ch, b_, HIDDEN)

def fire_material():
    P_ = "/Game/Bodycam/M_Fire"
    if lib.does_asset_exist(P_): return unreal.load_asset(P_)
    m = tools.create_asset("M_Fire", "/Game/Bodycam", unreal.Material, unreal.MaterialFactoryNew())
    m.set_editor_property("shading_model", unreal.MaterialShadingModel.MSM_UNLIT)
    m.set_editor_property("blend_mode", unreal.BlendMode.BLEND_ADDITIVE)
    m.set_editor_property("two_sided", True)
    M = unreal.MaterialEditingLibrary
    def node(cls, x, y): return M.create_material_expression(m, cls, x, y)
    def c1(v, x, y): n = node(unreal.MaterialExpressionConstant, x, y); n.set_editor_property("r", v); return n
    def op(cls, a, b, x, y, ia="A", ib="B"):
        n = node(cls, x, y); M.connect_material_expressions(a, "", n, ia); M.connect_material_expressions(b, "", n, ib); return n
    uv = node(unreal.MaterialExpressionTextureCoordinate, -1400, 0)
    u = node(unreal.MaterialExpressionComponentMask, -1200, -60); u.set_editor_property("r", True); u.set_editor_property("g", False); M.connect_material_expressions(uv, "", u, "")
    v = node(unreal.MaterialExpressionComponentMask, -1200, 60); v.set_editor_property("r", False); v.set_editor_property("g", True); M.connect_material_expressions(uv, "", v, "")
    # по ширине — колокол к краям карточки, по высоте — от основания (v=1) к кончику (v=0)
    du = op(unreal.MaterialExpressionSubtract, u, c1(0.5, -1200, -160), -1000, -60)
    au = node(unreal.MaterialExpressionAbs, -850, -60); M.connect_material_expressions(du, "", au, "")
    wu = op(unreal.MaterialExpressionSubtract, c1(1.0, -850, -160), op(unreal.MaterialExpressionMultiply, au, c1(2.0, -850, 120), -700, -40), -550, -60)
    fl = node(unreal.MaterialExpressionScalarParameter, -1200, 200)
    fl.set_editor_property("parameter_name", "Flip"); fl.set_editor_property("default_value", 0.0)
    vv = node(unreal.MaterialExpressionLinearInterpolate, -1000, 100)
    M.connect_material_expressions(v, "", vv, "A")
    M.connect_material_expressions(op(unreal.MaterialExpressionSubtract, c1(1.0, -1150, 300), v, -1050, 260), "", vv, "B")
    M.connect_material_expressions(fl, "", vv, "Alpha")
    shape = op(unreal.MaterialExpressionMultiply, op(unreal.MaterialExpressionPower, wu, c1(1.5, -550, 40), -400, -40, "Base", "Exp"),
               op(unreal.MaterialExpressionPower, vv, c1(1.3, -850, 200), -700, 140, "Base", "Exp"), -250, 0)
    # клубящийся шум, бегущий вверх
    wp = node(unreal.MaterialExpressionWorldPosition, -1400, 450)
    tm = node(unreal.MaterialExpressionTime, -1400, 560)
    up = node(unreal.MaterialExpressionConstant3Vector, -1400, 650); up.set_editor_property("constant", unreal.LinearColor(0.0, 0.0, -120.0, 0.0))
    pos = op(unreal.MaterialExpressionAdd, wp, op(unreal.MaterialExpressionMultiply, tm, up, -1200, 600), -1050, 500)
    nz = node(unreal.MaterialExpressionNoise, -850, 500)
    nz.set_editor_property("scale", 0.035); nz.set_editor_property("levels", 4); nz.set_editor_property("output_min", 0.0); nz.set_editor_property("output_max", 1.0)
    nz.set_editor_property("turbulence", True)
    M.connect_material_expressions(pos, "", nz, "Position")
    mask = op(unreal.MaterialExpressionSubtract, op(unreal.MaterialExpressionMultiply, op(unreal.MaterialExpressionMultiply, shape, nz, -100, 200), c1(2.6, -100, 330), 50, 250), c1(0.35, 50, 380), 200, 300)
    sat = node(unreal.MaterialExpressionSaturate, 350, 300); M.connect_material_expressions(mask, "", sat, "")
    col = node(unreal.MaterialExpressionConstant3Vector, 350, 100); col.set_editor_property("constant", unreal.LinearColor(1.0, 0.38, 0.08, 1.0))
    gl = node(unreal.MaterialExpressionScalarParameter, 350, 450); gl.set_editor_property("parameter_name", "Glow"); gl.set_editor_property("default_value", 25.0)
    em = op(unreal.MaterialExpressionMultiply, op(unreal.MaterialExpressionMultiply, col, sat, 550, 200), gl, 750, 250)
    M.connect_material_property(em, "", unreal.MaterialProperty.MP_EMISSIVE_COLOR)
    M.recompile_material(m); lib.save_asset(P_, False)
    return m

NADE_MODEL = {"he": ("hegrenade", 11.0), "flash": ("flashbang", 13.0), "smoke": ("smokegrenade", 14.0),
              "molotov": ("molotov", 24.0), "incgrenade": ("incgrenade", 13.0), "decoy": ("decoy", 13.0)}
NADES_F = os.environ.get("CF_NADES")
if NADES_F and os.path.exists(NADES_F) and os.environ.get("CF_NADES_ON", "1") == "1":
    rnd = random.Random(7)
    plane = unreal.load_asset("/Engine/BasicShapes/Plane")
    for ni, n in enumerate(json.load(open(NADES_F))):
        k = n["k"]; p = n["p"]
        # 1. полёт: позиция по тикам, вращение в воздухе; дым и декой остаются лежать до конца
        mk, size = NADE_MODEL.get(k, (None, 0))
        acts, sc = spawn_model(mk, f"{ni}_{k}", size) if mk else ([], 1.0)
        if acts:
            fa, fb = fr_of(p[0][0]), fr_of(p[-1][0])
            stay = fr_of(n.get("end", p[-1][0])) if k in ("smoke", "decoy") else fb
            def pos_at(t):
                if t <= p[0][0]: return p[0][1:]
                for (t1, *a), (t2, *b) in zip(p, p[1:]):
                    if t1 <= t <= t2:
                        q = (t - t1) / max(1, t2 - t1); return [a[i] + (b[i] - a[i]) * q for i in range(3)]
                return p[-1][1:]
            # кадры полёта: позиция, вращение и видимость (за плотным смоком гранату не видно, как в игре)
            track, spin, prev = [], 0.0, None
            for f in range(max(0, fa), min(frames, stay + 1)):
                t = T_FROM + f * TICK / FPS
                x, y, z = pos_at(t)
                if prev is not None and f <= fb: spin += math.hypot(x - prev[0], y - prev[1]) * 4.0  # катится/кувыркается по пройденному пути
                prev = (x, y, z); c = ue_pt(x, y, z)
                track.append((f, (c.x, c.y, c.z, 0.0, spin % 360.0, 0.0, sc, sc, sc), smoke_hides(t, x, y, z)))
            nh = sum(1 for _, _, h in track if h)
            if nh: unreal.log(f"CF nade {ni} {k}: hidden behind smoke {nh} frames")
            for a in acts:
                ch = tchan(a)
                if fa > 0: tkey(ch, 0, HIDDEN)
                for i, (f, vals, hid) in enumerate(track):
                    nxt_h = i + 1 < len(track) and track[i + 1][2]
                    tkey(ch, f, HIDDEN if hid else vals, CONST if (hid or nxt_h) else LIN)
                if stay + 1 < frames: tkey(ch, stay + 1, HIDDEN)
        if "det" not in n: continue
        fd = fr_of(n["det"]); fe = fr_of(n["end"]); c = ue_pt(n["x"], n["y"], n["z"])
        if fe < 0 or fd >= frames: continue
        # 2. разрыв
        if k == "he":
            light(f"{ni}_he1", c + unreal.Vector(0, 0, 40), [(fd, fd + 2)], 600.0, 2200.0, (255, 210, 150), True)
            light(f"{ni}_he2", c + unreal.Vector(0, 0, 60), [(fd + 2, fd + 6)], 90.0, 1600.0, (255, 150, 70))
            puff(f"{ni}_he", c, fd, int(0.15 * FPS), int(0.15 * FPS), int(1.0 * FPS), 110.0, 85.0, puff_mis("PuffHE", 0.35, 0.12, 8))
        elif k == "flash":
            light(f"{ni}_fl1", c, [(fd, fd + 2)], 2500.0, 3000.0, (255, 255, 255), True)
            light(f"{ni}_fl2", c, [(fd + 2, fd + 4)], 300.0, 2000.0, (240, 245, 255))
            puff(f"{ni}_fl", c, fd, int(0.15 * FPS), int(0.2 * FPS), int(1.0 * FPS), 90.0, 80.0, puff_mis("PuffFlash", 0.12, 0.45, 5))
        elif k in ("molotov", "incgrenade"):
            mat = fire_material()
            R = 170.0 * S
            grow_f = int(1.2 * FPS)
            NC = int(os.environ.get("CF_FIRE_CARDS", "16"))
            for ci in range(NC):
                r_ = R * math.sqrt(rnd.random()); a_ = rnd.random() * 2 * math.pi
                h = rnd.uniform(70.0, 140.0); w = h * rnd.uniform(0.7, 1.0)
                fa_ = fd + int(grow_f * r_ / R)
                pc = unreal.Vector(c.x + math.cos(a_) * r_, c.y + math.sin(a_) * r_, c.z + h / 2 - 5)
                yw = rnd.uniform(0, 180)
                for cross in (0.0, 90.0):
                    cd_ = eas.spawn_actor_from_class(unreal.StaticMeshActor, unreal.Vector(0, 0, -100000)); cd_.set_actor_label(f"CF_Nade_F_{ni}_{ci}_{int(cross)}")
                    smc = cd_.static_mesh_component; smc.set_static_mesh(plane); smc.set_material(0, mat)
                    setp(smc, "mobility", unreal.ComponentMobility.MOVABLE); setp(smc, "cast_shadow", False)
                    ch = tchan(cd_)
                    rot = (90.0, 0.0, yw + cross)
                    def put(f, kk, interp=LIN):
                        tkey(ch, f, (pc.x, pc.y, c.z + h * kk / 2 - 5, rot[0], rot[1], rot[2], w / 100.0 * max(kk, 0.05), h / 100.0 * max(kk, 0.05), 1.0), interp)
                    tkey(ch, 0, HIDDEN)
                    put(max(0, fa_), 0.2); put(fa_ + 8, 1.0); put(fe - int(1.0 * FPS), 1.0); put(fe, 0.05, CONST)
                    if fe + 1 < frames: tkey(ch, fe + 1, HIDDEN)
            # мерцающий свет: два источника, по очереди
            fl_a = [(f, f + 3) for f in range(fd, fe, 6)]; fl_b = [(f + 3, f + 6) for f in range(fd, fe, 6)]
            light(f"{ni}_fire1", c + unreal.Vector(0, 0, 80), fl_a, 45.0, 1400.0, (255, 140, 50), True)
            light(f"{ni}_fire2", c + unreal.Vector(0, 0, 70), fl_b, 30.0, 1300.0, (255, 120, 40), True)
            puff(f"{ni}_firesm", c + unreal.Vector(0, 0, 150), fd + grow_f, int(0.5 * FPS), max(1, fe - fd - grow_f - int(2 * FPS)), int(2 * FPS), R * 0.8, 260.0, puff_mis("PuffFire", 0.08, 0.2, 6))
        unreal.log(f"CF nade {ni} {k}: flight {fr_of(p[0][0])}..{fr_of(p[-1][0])}, det {fd}..{fe}, model {bool(acts)}")

BOMB_F = os.environ.get("CF_BOMB")
if BOMB_F and os.path.exists(BOMB_F):
    bomb = json.load(open(BOMB_F))
    pl_ = bomb.get("plant")
    if pl_:
        fp = fr_of(pl_["t"])
        fx = fr_of(bomb["explode"]) if bomb.get("explode") else None
        fend = fx if fx is not None else frames
        if fp < frames and fend > 0:
            c = ue_pt(pl_["x"], pl_["y"], pl_["z"])
            acts, sc = spawn_model("c4", "c4", float(os.environ.get("CF_C4_SIZE", "30")))
            # точка установки — пол под ногами, а центр модели посередине корпуса: поднимаем на полвысоты
            lift = 0.0
            if acts:
                bb = unreal.load_asset(nade_meshes("c4")[0]).get_bounds()
                lift = (bb.box_extent.z - bb.origin.z) * sc
            for a in acts:
                ch = tchan(a)
                if fp > 0: tkey(ch, 0, HIDDEN)
                tkey(ch, max(0, fp), (c.x, c.y, c.z + lift + float(os.environ.get("CF_C4_Z", "0")), float(os.environ.get("CF_C4_ROLL", "0")), float(os.environ.get("CF_C4_PITCH", "0")), 90.0 - pl_["yaw"], sc, sc, sc))
                if fend < frames: tkey(ch, fend, HIDDEN)
            # красный диод: пищит всё чаще (таймер 40 с), после дефьюза гаснет
            stop = fr_of(bomb["defuse"]) if bomb.get("defuse") else fend
            beeps, t = [], pl_["t"]
            T_END = pl_["t"] + 40 * TICK
            while t < min(T_END, T_FROM + frames * TICK / FPS + TICK):
                f = fr_of(t)
                if f >= stop: break
                beeps.append((f, f + 2))
                rem = (T_END - t) / TICK
                t += (0.12 + 0.88 * min(1.0, rem / 32.0)) * TICK
            light("c4led", c + unreal.Vector(0, 0, 9), beeps, 3.0, 160.0, (255, 25, 20))
            if fx is not None and 0 <= fx < frames:
                light("c4x1", c + unreal.Vector(0, 0, 150), [(fx, fx + 3)], 6000.0, 7000.0, (255, 220, 170), True)
                light("c4x2", c + unreal.Vector(0, 0, 250), [(fx + 3, fx + 12)], 900.0, 5000.0, (255, 140, 60), True)
                puff("c4x", c, fx, int(0.4 * FPS), int(1.0 * FPS), int(3.0 * FPS), 900.0, 700.0, puff_mis("PuffC4", 0.3, 0.1, 8))
            unreal.log(f"CF bomb: planted frame {fp}, explode {fx}, defuse {bomb.get('defuse')}, beeps {len(beeps)}, model {bool(acts)}")

# ---- конфиг Movie Render Queue ----
# как и с Shot: занятый файл не пересоздать — ждём, потом очищаем имеющийся конфиг
for _ in range(10):
    if not lib.does_asset_exist(SEQ_DIR + "/RenderCfg") or lib.delete_asset(SEQ_DIR + "/RenderCfg"): break
    time.sleep(1.0)
if lib.does_asset_exist(SEQ_DIR + "/RenderCfg"):
    cfg = unreal.load_asset(SEQ_DIR + "/RenderCfg")
    for st_ in list(cfg.get_user_settings()): cfg.remove_setting(st_)
    unreal.log_warning("CF RenderCfg: файл занят - конфиг очищен вместо пересоздания")
else:
    cfg = tools.create_asset("RenderCfg", SEQ_DIR, unreal.MoviePipelinePrimaryConfig, unreal.MoviePipelinePrimaryConfigFactory())
if cfg is None: raise RuntimeError("CF RenderCfg: не удалось создать конфиг")
out = cfg.find_or_add_setting_by_class(unreal.MoviePipelineOutputSetting)
out.output_resolution = unreal.IntPoint(RES_W, RES_H)
out.output_directory = unreal.DirectoryPath(OUT_DIR)
out.file_name_format = "f_{frame_number}"
out.zero_pad_frame_numbers = 4
out.use_custom_frame_rate = True; out.output_frame_rate = unreal.FrameRate(FPS, 1)
# быстрая проверка: только кадры CF_RANGE="44-48"
rng = os.environ.get("CF_RANGE")
if rng:
    a, b = map(int, rng.split("-"))
    out.use_custom_playback_range = True; out.custom_start_frame = a; out.custom_end_frame = b
cfg.find_or_add_setting_by_class(unreal.MoviePipelineDeferredPassBase)
cfg.find_or_add_setting_by_class(unreal.MoviePipelineImageSequenceOutput_PNG)
aa = cfg.find_or_add_setting_by_class(unreal.MoviePipelineAntiAliasingSetting)
aa.spatial_sample_count = int(os.environ.get("CF_SPATIAL", "4")); aa.temporal_sample_count = int(os.environ.get("CF_TEMPORAL", "1"))
# CF_AA=none — без TSR: сглаживание только суперсэмплингом MRQ (CF_SPATIAL сэмплов), кадр резкий как в игре; tsr — мягче
aa.override_anti_aliasing = True
aa.anti_aliasing_method = unreal.AntiAliasingMethod.AAM_NONE if os.environ.get("CF_AA", "tsr") == "none" else unreal.AntiAliasingMethod.AAM_TSR
aa.engine_warm_up_count = 48; aa.render_warm_up_count = 48
cv = cfg.find_or_add_setting_by_class(unreal.MoviePipelineConsoleVariableSetting)
for k, v in (("r.Lumen.HardwareRayTracing", 1), ("r.Lumen.ScreenProbeGather.TemporalFilterProbes", 1), ("r.MotionBlurQuality", 4), ("r.Shadow.Virtual.Enable", 1), ("r.HeterogeneousVolumes", 1), ("r.HeterogeneousVolumes.Shadows", 1),
             ("r.MaxAnisotropy", 16),  # пол и стены под острым углом не мылятся (в игре тоже 16x)
             ("r.Shadow.Virtual.SMRT.RayCountDirectional", 16), ("r.Shadow.Virtual.SMRT.SamplesPerRayDirectional", 8), ("r.Shadow.Virtual.ResolutionLodBiasDirectional", -1.5)):
    cv.add_or_update_console_variable(k, v)
if os.environ.get("CF_VM", "1") == "1" and float(os.environ.get("CF_VM_SHRINK", "0.15")) < 1:  # руки сжаты к объективу (VMK): ближняя плоскость 2 мм
    cv.start_console_commands = list(cv.start_console_commands) + ["r.SetNearClipPlane 0.2"]
elif LOOK == "bodycam":  # предплечье в 5–10 см от объектива: при стандартной ближней плоскости (10 см) его срезает клином
    cv.start_console_commands = list(cv.start_console_commands) + ["r.SetNearClipPlane 2"]
if LOOK == "rtx":  # дымка без шума и ступенек; смаз считается честно по под-кадрам (CF_TEMPORAL)
    for k, v in (("r.VolumetricFog.GridPixelSize", 4), ("r.VolumetricFog.GridSizeZ", 128), ("r.VolumetricFog.HistoryMissSupersampleCount", 16), ("r.MotionBlur.Scale", 1.0)):
        cv.add_or_update_console_variable(k, v)

les.save_current_level()
lib.save_directory("/Game", only_if_is_dirty=True, recursive=True)
unreal.log(f"CF scene done {time.time() - t0:.1f}s")
