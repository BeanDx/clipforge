# Агент CS2 (glTF после merge2.js) -> FBX для UE: все клипы подряд в одной анимации (смещения в agent_clips.json),
# 30 кадров/с. Плюс превью нескольких поз для проверки.
import bpy, os, json, math
from mathutils import Vector
D = os.environ["AGD"]; NAME = os.environ.get("AGN", "agent_t")
FPS, GAP = 30, 4
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene; sc.render.fps = FPS; sc.render.fps_base = 1
bpy.ops.import_scene.gltf(filepath=f"{D}/{NAME}.gltf")
arm = max((o for o in bpy.data.objects if o.type == "ARMATURE"), key=lambda o: len(o.data.bones))
arm.name = "Agent"
for o in list(bpy.data.objects):
    if o.type == "MESH" and ("empty_mesh" in o.name or "body_legacy" in o.name or o.name.startswith("Icosphere")):
        bpy.data.objects.remove(o, do_unlink=True)
    elif o.type == "ARMATURE" and o is not arm:
        bpy.data.objects.remove(o, do_unlink=True)
arm.animation_data_create()
def use(act):
    arm.animation_data.action = act
    if getattr(act, "slots", None) and hasattr(arm.animation_data, "action_slot"): arm.animation_data.action_slot = act.slots[0]
acts = [a for a in bpy.data.actions]
order = sorted(acts, key=lambda a: a.name)
offsets, lengths, poses, cur = {}, {}, {}, 0
for act in order:
    use(act)
    n = int(round(act.frame_range[1])) + 1
    frames = []
    for f in range(n):
        sc.frame_set(f)
        frames.append({b.name: (tuple(b.location), tuple(b.rotation_quaternion), tuple(b.scale)) for b in arm.pose.bones})
    key = act.name.split("|")[0]
    offsets[key], lengths[key], poses[key] = cur, n, frames
    cur += n + GAP
print("AG clips", {k: (offsets[k], lengths[k]) for k in offsets})
# превью: бег вперёд и выстрел, камера сбоку
if os.environ.get("AG_PREVIEW"):
    cd = bpy.data.cameras.new("c"); cam = bpy.data.objects.new("c", cd); sc.collection.objects.link(cam); sc.camera = cam
    cd.lens = 50; cam.location = (3.2, -3.2, 1.1); cam.rotation_euler = (math.radians(85), 0, math.radians(45))
    sd = bpy.data.lights.new("s", "SUN"); sd.energy = 4; s = bpy.data.objects.new("s", sd); sc.collection.objects.link(s); s.rotation_euler = (0.7, 0.2, 0.5)
    w = bpy.data.worlds.new("w"); sc.world = w; w.use_nodes = True; w.node_tree.nodes["Background"].inputs[1].default_value = 0.7
    sc.render.engine = "BLENDER_EEVEE_NEXT" if "BLENDER_EEVEE_NEXT" in bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items.keys() else "BLENDER_EEVEE"
    sc.render.resolution_x, sc.render.resolution_y = 480, 480
    for key, f in (("run_n_rifle", 5), ("run_e_rifle", 5), ("shoot_p90_na", 3), ("death_chest_a", 60)):
        a = next(x for x in bpy.data.actions if x.name.startswith(key)); use(a); sc.frame_set(min(f, lengths[key] - 1))
        sc.render.filepath = f"{D}/pv_{key}.png"; bpy.ops.render.render(write_still=True)
# одна анимация со всеми клипами
allact = bpy.data.actions.new("all"); allact.use_fake_user = True; use(allact)
for key, frames in poses.items():
    for f, pose in enumerate(frames):
        fr = offsets[key] + f
        for b in arm.pose.bones:
            b.rotation_mode = "QUATERNION"
            b.location, b.rotation_quaternion, b.scale = pose[b.name]
            b.keyframe_insert("location", frame=fr); b.keyframe_insert("rotation_quaternion", frame=fr); b.keyframe_insert("scale", frame=fr)
for a in list(bpy.data.actions):
    if a is not allact: bpy.data.actions.remove(a)
sc.frame_start, sc.frame_end = 0, cur
json.dump({"fps": FPS, "offsets": offsets, "lengths": lengths}, open(f"{D}/{NAME}_clips.json", "w"))
bpy.ops.export_scene.fbx(filepath=f"{D}/{NAME}.fbx", use_selection=False, object_types={"ARMATURE", "MESH"},
    add_leaf_bones=False, bake_anim=True, bake_anim_use_all_actions=False, bake_anim_use_nla_strips=False,
    bake_anim_force_startend_keying=True, bake_anim_simplify_factor=0.0, apply_unit_scale=True,
    use_armature_deform_only=False, path_mode="COPY", embed_textures=True)
print("AG fbx", os.path.getsize(f"{D}/{NAME}.fbx"), "frames", cur)
