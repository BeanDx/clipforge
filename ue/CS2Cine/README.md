# CS2Cine — проект Unreal Engine для бодикама

Своя часть проекта UE 5.8, на котором clipforge рендерит бодикам. Контента Valve (карта, руки, оружие, модели
игроков) здесь нет и не будет: его нельзя распространять. Установщик бодикама в приложении копирует эту папку
на выбранный диск и собирает недостающее из CS2 самого пользователя.

## Что лежит

- `CS2Cine.uproject`, `Config/` — проект и настройки рендера (Lumen + аппаратные лучи, DX12 SM6).
- `Content/Bodycam` — линза-фишай `M_BC_Lens`, `M_Invisible`, `M_Tracer`, `RT_BC_Shot`.
- `Content/Materials` — `M_CS2Blend` (двухслойные материалы карты), смоки `M_CS2SmokeVDB`, `M_CS2Smoke`, `MPC_Smoke`.
- `Content/Smoke` — облако VDB (JangaFX Cloud Pack, CC0).
- `Scripts/scene.py` — сборка сцены и секвенции по данным из демки; `look_bodycam.env`, `comp_bodycam.txt` — вид и
  надписи. `/Game/Seq` (Shot, RenderCfg) и `MI_Smoke_*` scene.py создаёт сам.
- `Scripts/import_map.py`, `blend_mats.py` — карта в `/Game/Maps/<уровень>` (`CF_MAP=de_mirage CF_MAPLEVEL=Mirage`, по умолчанию Dust2).
- `Scripts/vm_import_batch.py`, `vm_import_any.py`, `vm_fixmat.py`, `anim_precise.py` — руки и оружие.
- `Scripts/agent_import.py` — модель соперника.
- `Scripts/build/vm` — выгрузка viewmodel из CS2: `build_all.sh` (Source 2 Viewer → `merge.cjs` → Blender `to_fbx2.py`),
  список пушек `weapons_plan.json`.
- `Scripts/build/agent` — модель соперника: `merge2.cjs` → Blender `agent_fbx.py`.

Пути берутся от папки проекта и из переменных окружения (`CF_OUT`, `CF_VMSRC`, `CF_CS2`, `CF_BLENDER`, `CF_S2V`).
