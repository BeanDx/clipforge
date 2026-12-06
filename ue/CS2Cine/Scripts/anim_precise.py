# Анимации viewmodel и агентов без сжатия с потерями: у рук в 30 см от камеры ошибки ACL видны как дрожь
import unreal
bcs = unreal.load_asset("/Engine/Animation/DefaultRecorderBoneCompression")
for p in ("/Game/ViewmodelFBX/vm_ak47_Anim", "/Game/VM_vm_ak47/vm_ak47_Anim", "/Game/VM_vm_knife/vm_knife_Anim", "/Game/VM_vm_deagle/vm_deagle_Anim", "/Game/AgentBake/agent_bake_Anim"):
    if not unreal.EditorAssetLibrary.does_asset_exist(p): continue
    a = unreal.load_asset(p)
    a.set_editor_property("bone_compression_settings", bcs)
    try: a.set_editor_property("allow_frame_stripping", False)
    except Exception as e: unreal.log_warning(f"CF strip {e}")
    unreal.EditorAssetLibrary.save_asset(p)
    unreal.log(f"CF precise {p} -> {a.get_editor_property('bone_compression_settings').get_name()}")
