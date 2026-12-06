#!/bin/bash
# Сборка viewmodel всех пушек из weapons_plan.json: выгрузка из CS2 (Source 2 Viewer) -> merge.cjs -> Blender -> vm_<key>.fbx
# Повторный запуск пропускает уже собранное (есть vm_<key>.fbx). bash build_all.sh [key ...]
# Тяжёлые исходники (PNG, glTF, FBX) пишутся в CF_VMSRC (по умолчанию <проект>/Saved/viewmodel_src); рендеру нужны
# только vm_*_clips.json, они копируются в %LOCALAPPDATA%/clipforge/viewmodel (оттуда их читает scene.py).
# Окружение: CF_CS2 — папка game/csgo, CF_BLENDER — blender.exe, CF_S2V — Source2Viewer-CLI.exe.
HERE="$(cd "$(dirname "$0")" && pwd)"
V="${CF_VMSRC:-$(cd "$HERE/../../.." && pwd)/Saved/viewmodel_src}"; mkdir -p "$V"; cd "$V"
RUN="$LOCALAPPDATA/clipforge/viewmodel"; mkdir -p "$RUN"; cp -f "$HERE/weapons_plan.json" "$V/"; cp -f "$HERE/weapons_plan.json" "$RUN/"
S="${CF_S2V:-$LOCALAPPDATA/clipforge/s2v/20.1/Source2Viewer-CLI.exe}"
CS="${CF_CS2:?CF_CS2 = папка Counter-Strike Global Offensive/game/csgo}"
B="${CF_BLENDER:?CF_BLENDER = путь к blender.exe}"
ONLY="$*"
node -e 'const p=require("./weapons_plan.json").plan;for(const w of p)console.log([w.key,w.model,w.paths.idle,w.paths.draw,w.paths.shoot,w.paths.reload].join("|"))' | tr -d '\r' |
while IFS='|' read -r key model pi pd ps pr; do
  [ -n "$ONLY" ] && [[ " $ONLY " != *" $key "* ]] && continue
  [ -f "vm_$key.fbx" ] && { echo "$key: уже есть"; continue; }
  clips=""
  for p in "$model" "$pi" "$pd" "$ps" "$pr"; do
    n=$(basename "$p" | sed 's/\.[^.]*$//')
    [ -f "$n.gltf" ] || "$S" -i "$CS/pak01_dir.vpk" -f "$p" -o "$V/$n.gltf" -d --gltf_export_format gltf --gltf_export_materials --gltf_export_animations --gltf_textures_adapt --game "$CS/gameinfo.gi" > "$V/$n.log" 2>&1
    [ -f "$n.gltf" ] || { echo "$key: НЕ выгрузился $p"; continue 2; }
    [ "$p" != "$model" ] && clips="$clips $n"
  done
  wpn=$(basename "$model" .vmdl_c)
  node "$HERE/merge.cjs" "$V" "vm_$key.gltf" glove_fullfinger "$wpn" $clips > "vm_$key.merge.log" 2>&1 || { echo "$key: merge упал"; tail -3 "vm_$key.merge.log"; continue; }
  keep=""; grep -q "body_hd" "$wpn.gltf" || keep=1
  VMD="$V" VMN="vm_$key" VMCLIPS=$(echo $clips | tr ' ' ',') VMKEEP=$keep "$B" -b -P "$HERE/to_fbx2.py" > "vm_$key.fbx.log" 2>&1
  [ -f "vm_${key}_clips.json" ] && cp -f "vm_${key}_clips.json" "$RUN/"
  if [ -f "vm_$key.fbx" ]; then echo "$key: ok $(grep -o 'FBX written.*' "vm_$key.fbx.log" | cut -c1-160)"; else echo "$key: FBX не собрался"; grep -E "Error|Traceback" "vm_$key.fbx.log" | head -3; fi
done
echo "ГОТОВО"
