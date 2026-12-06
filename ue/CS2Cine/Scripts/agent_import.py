import unreal, os
SRC = os.path.join(os.environ.get("CF_AGSRC") or os.path.join(os.environ["LOCALAPPDATA"], "clipforge", "agent"), "agent_t.fbx")
DEST = "/Game/AgentT"
lib = unreal.EditorAssetLibrary
if lib.does_directory_exist(DEST): lib.delete_directory(DEST)
t = unreal.AssetImportTask(); t.filename = SRC; t.destination_path = DEST; t.automated = True; t.replace_existing = True; t.save = True
unreal.AssetToolsHelpers.get_asset_tools().import_asset_tasks([t])
for a in unreal.AssetRegistryHelpers.get_asset_registry().get_assets_by_path(DEST, recursive=True):
    c = str(a.asset_class_path.asset_name)
    if c in ("SkeletalMesh", "AnimSequence"):
        x = f" len={unreal.load_asset(str(a.package_name)).get_play_length():.2f}" if c == "AnimSequence" else ""
        unreal.log(f"CF AG {c} {a.package_name}{x}")
