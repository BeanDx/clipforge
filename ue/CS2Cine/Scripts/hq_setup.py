# Этап установки "rain": стиль «Кино / после дождя» на копии карты Dust2_HQ (копию .umap кладёт программа,
# редактор при этом закрыт). Открывает Dust2_HQ и запускает hq_mats.py (CC0-рельеф, мокрая земля) и hq_look.py (свет).
# Текстуры Poly Haven — в <проект>/Saved/cc0_tex (или CF_CC0_TEX).
import unreal, runpy, sys, os
HERE = os.path.dirname(os.path.abspath(__file__))
les = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
les.load_level("/Game/Maps/Dust2_HQ")
w = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_editor_world()
if w is None or w.get_name() != "Dust2_HQ":
    raise RuntimeError("CF HQ: не открылась Dust2_HQ")
for script, args in (("hq_mats.py", "0.4 0 0.15 2.5 0 1"), ("hq_look.py", "-16 163 0.005 4 3")):
    sys.argv = [script] + args.split()
    runpy.run_path(os.path.join(HERE, script), run_name="__main__")
unreal.log("CF HQ done")
