# Подставить PBR-материал из glTF-импорта (цвет + металл/шероховатость + нормали + AO) в слот оружия FBX-меша viewmodel.
# vm_import_any.py это делает, но в UE 5.8 замена не сохраняется — тут слот пересобирается целиком.
# CF_VMN=vm_deagle CF_SLOT=weapon_pist_deagle
import unreal, os
L = unreal.EditorAssetLibrary
N, SLOT = os.environ["CF_VMN"], os.environ["CF_SLOT"]
smp = f"/Game/VM_{N}/{N}"
sm = L.load_asset(smp)
gl = L.load_asset(f"/Game/VM_{N}_GL/{N}/Materials/{SLOT}.{SLOT}")
mats = list(sm.get_editor_property("materials"))
out = []
for m in mats:
    if str(m.material_slot_name) == SLOT and gl: m.set_editor_property("material_interface", gl)
    out.append(m)
sm.modify()  # без этого пакет не помечается изменённым и save_asset его не пишет
sm.set_editor_property("materials", out)
L.save_loaded_asset(sm, False)
for m in sm.get_editor_property("materials"):
    unreal.log(f"CF FIXMAT {m.material_slot_name} -> {m.material_interface.get_path_name() if m.material_interface else None}")
