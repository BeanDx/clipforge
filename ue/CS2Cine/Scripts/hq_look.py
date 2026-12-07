# "Кино"-свет в копии карты <уровень>_HQ: объёмный туман, лучи солнца, bloom, хроматическая аберрация. Только в копии карты.
# py ".../hq_look.py" [sun_pitch] [sun_yaw] [fog_density] [vol_scatter] [fringe]
import unreal, sys
world = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_editor_world()
assert world.get_name().endswith("_HQ"), "открыта не копия карты"
a = [float(x) for x in sys.argv[1:]] + [None] * 5
SUN_P = a[0] if a[0] is not None else -50.0
SUN_Y = a[1] if a[1] is not None else 47.0
FOG = a[2] if a[2] is not None else 0.02
VOL = a[3] if a[3] is not None else 4.0
FRINGE = a[4] if a[4] is not None else 3.0
eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
for act in eas.get_all_level_actors():
    t = type(act).__name__
    if t == "DirectionalLight":
        act.set_actor_rotation(unreal.Rotator(roll=0, pitch=SUN_P, yaw=SUN_Y), False)
        c = act.light_component
        c.set_editor_property("volumetric_scattering_intensity", VOL)
        c.set_editor_property("enable_light_shaft_bloom", True)
        c.set_editor_property("bloom_scale", 0.4)
        c.set_editor_property("bloom_threshold", 0.1)
        c.set_editor_property("enable_light_shaft_occlusion", True)
    elif t == "ExponentialHeightFog":
        c = act.component
        c.set_editor_property("enable_volumetric_fog", True)
        c.set_editor_property("fog_density", FOG)
        c.set_editor_property("fog_height_falloff", 0.05)
        c.set_editor_property("volumetric_fog_scattering_distribution", 0.85)  # рассеяние вперёд: лучи видны против солнца
        c.set_editor_property("volumetric_fog_extinction_scale", 1.0)
        c.set_editor_property("volumetric_fog_distance", 8000.0)
        c.set_editor_property("fog_inscattering_luminance", unreal.LinearColor(0.60, 0.62, 0.65, 1))  # нейтральный, без жёлтого
    elif t == "PostProcessVolume" and act.get_actor_label() == "CF_PostProcess":
        s = act.settings
        for k, v in [("bloom_intensity", 1.6), ("scene_fringe_intensity", FRINGE), ("vignette_intensity", 0.5), ("film_grain_intensity", 0.0)]:
            s.set_editor_property("override_" + k, True); s.set_editor_property(k, v)
        act.settings = s
unreal.get_editor_subsystem(unreal.LevelEditorSubsystem).save_current_level()
unreal.log(f"HQ look sun={SUN_P},{SUN_Y} fog={FOG} vol={VOL} fringe={FRINGE}")
