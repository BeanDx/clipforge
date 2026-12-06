# Пакетный импорт viewmodel пушек за один запуск редактора. CF_VMLIST="vm_m4a4,vm_awp,..."
# Для каждой: glTF (PBR-материалы) -> /Game/VM_<имя>_GL, FBX (меш + анимация) -> /Game/VM_<имя>;
# в слоты оружия ставится полный материал из glTF (руки и перчатки остаются как у AK/ножа — из FBX);
# анимация без сжатия с потерями (иначе дрожь у рук в 30 см от камеры).
import unreal, os
D = os.environ.get("CF_VMSRC") or (unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_dir()).rstrip("/") + "/Saved/viewmodel_src")  # исходники viewmodel (glTF/FBX)
lib = unreal.EditorAssetLibrary; tools = unreal.AssetToolsHelpers.get_asset_tools()
bcs = unreal.load_asset("/Engine/Animation/DefaultRecorderBoneCompression")
ARMS = ("glove_", "bare_arm", "sticker")
for N in [x.strip() for x in os.environ["CF_VMLIST"].split(",") if x.strip()]:
    try:
        GL, FB = f"/Game/VM_{N}_GL", f"/Game/VM_{N}"
        for src, dest in ((f"{D}/{N}.gltf", GL), (f"{D}/{N}.fbx", FB)):
            if lib.does_directory_exist(dest): lib.delete_directory(dest)
            t = unreal.AssetImportTask(); t.filename = src; t.destination_path = dest; t.automated = True; t.replace_existing = True; t.save = True
            tools.import_asset_tasks([t])
        sm = lib.load_asset(f"{FB}/{N}")
        if not sm:
            unreal.log_warning(f"CF VMB {N}: нет меша после импорта"); continue
        gl = {}
        for p in lib.list_assets(GL, recursive=True):
            if "/Materials/" in p: gl[p.rsplit(".", 1)[-1]] = p
        sm.modify()
        mats = list(sm.get_editor_property("materials")); swapped = []
        for m in mats:
            name = str(m.material_slot_name)
            if name.startswith(ARMS): continue
            key = name if name in gl else name.replace("_001", "1")
            if key in gl:
                m.set_editor_property("material_interface", lib.load_asset(gl[key])); swapped.append(name)
        sm.set_editor_property("materials", mats)
        lib.save_loaded_asset(sm, False)
        an = lib.load_asset(f"{FB}/{N}_Anim")
        if an:
            an.modify(); an.set_editor_property("bone_compression_settings", bcs)
            try: an.set_editor_property("allow_frame_stripping", False)
            except Exception: pass
            lib.save_loaded_asset(an, False)
        unreal.log(f"CF VMB {N}: ok, anim {bool(an)}, weapon slots {swapped}")
    except Exception as e:
        unreal.log_warning(f"CF VMB {N}: {e}")
