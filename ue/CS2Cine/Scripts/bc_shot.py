# Проба bodycam: кадр через BC_Cam (её объектив, PostProcess и линзу) в PNG без вьюпорта.
# Запуск из консоли редактора:  py "<проект>/Scripts/bc_shot.py" [имя]
# Камера SceneCapture повторяет BC_Cam; экспозиция успевает сойтись за несколько прогонов.
import unreal, sys

NAME = sys.argv[1] if len(sys.argv) > 1 else "bc_probe"
OUT = unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_dir()).rstrip("/") + "/Scripts"
W, H = 1920, 1080

eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
acts = eas.get_all_level_actors()
CAM = sys.argv[3] if len(sys.argv) > 3 else "BC_Cam"  # [имя] [прогонов] [камера]
cam = [a for a in acts if a.get_actor_label() == CAM][0]
cc = cam.get_cine_camera_component()

cap = next((a for a in acts if a.get_actor_label() == "BC_Capture"), None)
if cap is None:
    cap = eas.spawn_actor_from_class(unreal.SceneCapture2D, unreal.Vector(0, 0, 0))
    cap.set_actor_label("BC_Capture")
cap.set_actor_location_and_rotation(cam.get_actor_location(), cam.get_actor_rotation(), False, False)
sc = cap.capture_component2d

rt_path = "/Game/Bodycam/RT_BC_Shot"
rt = unreal.load_asset(rt_path) if unreal.EditorAssetLibrary.does_asset_exist(rt_path) else None
if rt is None:
    rt = unreal.AssetToolsHelpers.get_asset_tools().create_asset("RT_BC_Shot", "/Game/Bodycam", unreal.TextureRenderTarget2D, unreal.TextureRenderTargetFactoryNew())
rt.set_editor_property("size_x", W); rt.set_editor_property("size_y", H)
rt.set_editor_property("render_target_format", unreal.TextureRenderTargetFormat.RTF_RGBA8_SRGB)

sc.set_editor_property("texture_target", rt)
sc.set_editor_property("capture_source", unreal.SceneCaptureSource.SCS_FINAL_COLOR_LDR)
sc.set_editor_property("fov_angle", cc.get_editor_property("field_of_view"))
sc.set_editor_property("capture_every_frame", False)
sc.set_editor_property("capture_on_movement", False)
sc.set_editor_property("always_persist_rendering_state", True)  # история для автоэкспозиции между прогонами
sc.set_editor_property("post_process_settings", cc.get_editor_property("post_process_settings"))
sc.set_editor_property("post_process_blend_weight", cc.get_editor_property("post_process_blend_weight"))

for _ in range(int(sys.argv[2]) if len(sys.argv) > 2 else 12):
    sc.capture_scene()
unreal.RenderingLibrary.export_render_target(unreal.EditorLevelLibrary.get_editor_world(), rt, OUT, NAME + ".png")
unreal.log(f"BC shot saved {OUT}/{NAME}.png fov={sc.get_editor_property('fov_angle'):.1f}")
