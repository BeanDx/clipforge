# Импорт карты CS2 (glTF из Source 2 Viewer, уже без служебных мешей) в новый уровень /Game/Maps/<уровень>.
# Запуск: UnrealEditor-Cmd.exe CS2Cine.uproject -ExecutePythonScript="Scripts/import_map.py" -unattended
import unreal, time, os

# CF_MAP — карта CS2 (de_dust2, de_mirage), CF_MAPLEVEL — имя уровня в UE (Dust2, Mirage)
# CF_MAPSRC — папка выгрузки карты (установка: <проект>/Saved/map_src/<карта>)
MAP = os.environ.get("CF_MAP", "de_dust2")
LVL = os.environ.get("CF_MAPLEVEL", "Dust2")
MAP_DIR = os.environ.get("CF_MAPSRC") or os.path.join(os.environ["LOCALAPPDATA"], "clipforge", "maps", MAP)
GLTF = os.path.join(MAP_DIR, os.environ.get("CF_GLTF", MAP + "_ue.gltf"))
LEVEL = "/Game/Maps/" + LVL
DEST = "/Game/" + LVL

t0 = time.time()
les = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
# повторный импорт делается с чистой папкой Content (старый уровень UE не удаляет, а переиспользует)
les.new_level(LEVEL)
unreal.log(f"CF level ready {time.time() - t0:.1f}s")

src = unreal.InterchangeManager.create_source_data(GLTF)
params = unreal.ImportAssetParameters()
params.is_automated = True
mgr = unreal.InterchangeManager.get_interchange_manager_scripted()
ok = mgr.import_scene(DEST, src, params)
unreal.log(f"CF import_scene ok={ok} {time.time() - t0:.1f}s")

eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
actors = eas.get_all_level_actors()
by_class = {}
for a in actors:
    by_class[a.get_class().get_name()] = by_class.get(a.get_class().get_name(), 0) + 1
unreal.log(f"CF actors {len(actors)} {by_class}")

les.save_current_level()
unreal.EditorAssetLibrary.save_directory("/Game", only_if_is_dirty=True, recursive=True)
unreal.log(f"CF saved {time.time() - t0:.1f}s")
