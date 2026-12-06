# Импорт любого viewmodel: glTF (ради PBR-материалов) в /Game/VM_<имя>_GL, FBX (меш + анимация) в /Game/VM_<имя>,
# затем материалы glTF подставляются в слоты FBX-меша. CF_VMN=vm_knife
import unreal, os
N = os.environ["CF_VMN"]
D = os.environ.get("CF_VMSRC") or (unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_dir()).rstrip("/") + "/Saved/viewmodel_src")  # исходники viewmodel (glTF/FBX)
lib = unreal.EditorAssetLibrary; tools = unreal.AssetToolsHelpers.get_asset_tools()
reg = unreal.AssetRegistryHelpers.get_asset_registry()
GL, FB = f"/Game/VM_{N}_GL", f"/Game/VM_{N}"
for src, dest in ((f"{D}/{N}.gltf", GL), (f"{D}/{N}.fbx", FB)):
    if lib.does_directory_exist(dest): lib.delete_directory(dest)
    t = unreal.AssetImportTask(); t.filename = src; t.destination_path = dest; t.automated = True; t.replace_existing = True; t.save = True
    tools.import_asset_tasks([t])
assets = {str(a.asset_class_path.asset_name) + ":" + str(a.asset_name): str(a.package_name) for a in reg.get_assets_by_path(FB, recursive=True)}
for k, v in assets.items():
    if k.split(":")[0] in ("SkeletalMesh", "AnimSequence"): unreal.log(f"CF VMI {k} {v}")
gl = {str(a.asset_name): str(a.package_name) for a in reg.get_assets_by_path(GL, recursive=True) if str(a.asset_class_path.asset_name) == "MaterialInstanceConstant"}
smp = next(v for k, v in assets.items() if k.startswith("SkeletalMesh:"))
sm = unreal.load_asset(smp); sm.modify()  # без modify замена материалов не сохраняется
mats = sm.get_editor_property("materials")
for m in mats:
    name = str(m.material_slot_name)
    key = name if name in gl else name.replace("_001", "1")
    if key in gl:
        m.set_editor_property("material_interface", unreal.load_asset(gl[key])); unreal.log(f"CF VMI slot {name} -> {key}")
    else: unreal.log_warning(f"CF VMI slot {name} no glTF material")
sm.set_editor_property("materials", mats)
lib.save_asset(smp)
