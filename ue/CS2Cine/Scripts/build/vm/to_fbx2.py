# Любой viewmodel (glTF после merge.js) -> FBX для UE: все клипы подряд в одной анимации, 30 кадров/с.
# VMD=папка VMN=vm_knife VMCLIPS="idle_knife,draw_knife,light_miss1_knife" [VMKEEP=body_legacy]
import bpy, os, json
D, NAME = os.environ["VMD"], os.environ["VMN"]
CLIPS = os.environ["VMCLIPS"].split(",")
KEEP = os.environ.get("VMKEEP", "")
FPS, GAP = 30, 4
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene; sc.render.fps = FPS; sc.render.fps_base = 1
bpy.ops.import_scene.gltf(filepath=f"{D}/{NAME}.gltf")
arm = max((o for o in bpy.data.objects if o.type == "ARMATURE"), key=lambda o: len(o.data.bones)); arm.name = "VM"
for o in list(bpy.data.objects):
    if o.type == "MESH" and (o.name.startswith("Icosphere") or "worldmodel" in o.name or ("body_legacy" in o.name and not KEEP)):
        bpy.data.objects.remove(o, do_unlink=True)
print("FBX meshes", [o.name for o in bpy.data.objects if o.type == "MESH"])
arm.animation_data_create()
def use(act):
    arm.animation_data.action = act
    if getattr(act, "slots", None) and hasattr(arm.animation_data, "action_slot"): arm.animation_data.action_slot = act.slots[0]
poses, lengths, offsets, cur = {}, {}, {}, 0
for name in CLIPS:
    act = next(a for a in bpy.data.actions if a.name.startswith(name))
    use(act); n = int(round(act.frame_range[1])) + 1
    frames = []
    for f in range(n):
        sc.frame_set(f)
        frames.append({b.name: (tuple(b.location), tuple(b.rotation_quaternion), tuple(b.scale)) for b in arm.pose.bones})
    poses[name], lengths[name], offsets[name] = frames, n, cur
    cur += n + GAP
allact = bpy.data.actions.new("all"); allact.use_fake_user = True; use(allact)
for name, frames in poses.items():
    for f, pose in enumerate(frames):
        fr = offsets[name] + f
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
print("FBX written", NAME, offsets, lengths)
