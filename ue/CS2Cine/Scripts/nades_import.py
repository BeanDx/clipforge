# Модели гранат и бомбы для мира: летящая граната и C4 на точке. glTF из Source 2 Viewer (build_all.sh выгружает их
# вместе с руками: weapon_<модель>.gltf) -> /Game/Nades/<ключ>. scene.py берёт первый меш из папки.
# Запуск: UnrealEditor-Cmd.exe CS2Cine.uproject -ExecutePythonScript="Scripts/nades_import.py" -unattended
import unreal, os

D = os.environ.get("CF_VMSRC") or (unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_dir()).rstrip("/") + "/Saved/viewmodel_src")
MODELS = {
    "hegrenade": "weapon_hegrenade", "flashbang": "weapon_flashbang", "smokegrenade": "weapon_smokegrenade",
    "molotov": "weapon_molotov", "incgrenade": "weapon_incendiarygrenade", "decoy": "weapon_decoy", "c4": "weapon_c4",
}
lib = unreal.EditorAssetLibrary
tools = unreal.AssetToolsHelpers.get_asset_tools()
reg = unreal.AssetRegistryHelpers.get_asset_registry()
for key, f in MODELS.items():
    src = f"{D}/{f}.gltf"
    dest = f"/Game/Nades/{key}"
    if not os.path.exists(src):
        unreal.log_warning(f"CF NADE {key}: нет {src}"); continue
    if lib.does_directory_exist(dest): lib.delete_directory(dest)
    t = unreal.AssetImportTask(); t.filename = src; t.destination_path = dest; t.automated = True; t.replace_existing = True; t.save = True
    tools.import_asset_tasks([t])
    meshes = [f"{a.package_name} {a.asset_class_path.asset_name}" for a in reg.get_assets_by_path(dest, recursive=True)
              if str(a.asset_class_path.asset_name) in ("StaticMesh", "SkeletalMesh")]
    unreal.log(f"CF NADE {key}: {meshes}")
unreal.EditorAssetLibrary.save_directory("/Game/Nades", only_if_is_dirty=True, recursive=True)
