# CC0-материалы (Poly Haven) на копии карты <уровень>_HQ (Dust2_HQ, Mirage_HQ). Оригинальные материалы и карта не меняются:
# мастер M_CS2Blend копируется в /Game/<уровень>HQ/M_CS2Blend_HQ и получает детальный слой (цвет, normal, ARM),
# инстансы земли и стен копируются в /Game/<уровень>HQ/MI и ставятся override'ом только на компоненты в копии.
# CF_MAP — карта CS2 (de_dust2), по ней ищутся исходные инстансы /Game/<уровень>/<карта>_ue/Materials.
# py "<проект>/Scripts/hq_mats.py" [strength] [colormix]
import unreal, os, re, sys

TEX_SRC = os.environ.get("CF_CC0_TEX") or unreal.Paths.convert_relative_path_to_full(unreal.Paths.project_dir()).rstrip("/") + "/Saved/cc0_tex"
world = unreal.get_editor_subsystem(unreal.UnrealEditorSubsystem).get_editor_world()
assert world.get_name().endswith("_HQ"), "открыта не копия карты: " + world.get_name()
BASE = world.get_name()[:-3]
MAP = os.environ.get("CF_MAP", "de_dust2")
ROOT = f"/Game/{BASE}HQ"
MASTER_SRC, MASTER = "/Game/Materials/M_CS2Blend", ROOT + "/M_CS2Blend_HQ6"
STRENGTH = float(sys.argv[1]) if len(sys.argv) > 1 else 1.0
COLORMIX = float(sys.argv[2]) if len(sys.argv) > 2 else 0.0
TILE = float(sys.argv[3]) if len(sys.argv) > 3 else 1.0  # множитель тайлинга детали
NSTR = float(sys.argv[4]) if len(sys.argv) > 4 else 1.0  # сила детального normal
RSTR = float(sys.argv[5]) if len(sys.argv) > 5 else 0.0  # доля шероховатости/AO детали (0 = родная CS2)
WET = float(sys.argv[6]) if len(sys.argv) > 6 else 0.0  # мокрость земли (0..1)
# набор: (префикс файлов, тайлинг UV, усиление яркости = 1 / средняя линейная яркость диффуза)
SETS = {"G": ("dense_sand", (1.0, 1.0), 4.1), "W": ("beige_wall_002", (1.0, 4.0), 5.8)}
GROUND = re.compile(r"ground|sand|asphalt|stone_ground|floortile|tile_")
WALL = re.compile(r"plaster")
lib = unreal.EditorAssetLibrary
mel = unreal.MaterialEditingLibrary
tools = unreal.AssetToolsHelpers.get_asset_tools()

def import_tex(fname, kind):
    name = "T_" + os.path.splitext(fname)[0]
    dest = f"{ROOT}/Tex/{name}"
    if not lib.does_asset_exist(dest):
        t = unreal.AssetImportTask()
        t.filename = f"{TEX_SRC}/{fname}"; t.destination_path = ROOT + "/Tex"; t.destination_name = name
        t.automated = True; t.replace_existing = True; t.save = False
        tools.import_asset_tasks([t])
        tex = unreal.load_asset(dest)
        if kind == "normal":
            tex.set_editor_property("srgb", False); tex.set_editor_property("flip_green_channel", True)  # GL -> DX
            tex.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_NORMALMAP)
        elif kind == "mask":
            tex.set_editor_property("srgb", False)
            tex.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_MASKS)
        else:
            tex.set_editor_property("compression_settings", unreal.TextureCompressionSettings.TC_DEFAULT)
        lib.save_asset(dest)
    tx = unreal.load_asset(dest)
    if kind == "color" and not tx.get_editor_property("srgb"):  # 16-битный PNG импортируется линейным — цвет нужен в sRGB
        tx.set_editor_property("srgb", True); lib.save_asset(dest)
    unreal.log(f"HQ tex {name} srgb={tx.get_editor_property('srgb')} comp={tx.get_editor_property('compression_settings')}")
    return tx

tex = {}
for k, (pre, _, _) in SETS.items():
    tex[k] = (import_tex(f"{pre}_diff_2k.png", "color"), import_tex(f"{pre}_nor_gl_2k.png", "normal"), import_tex(f"{pre}_arm_2k.png", "mask"))

def build_master():
    m = lib.duplicate_asset(MASTER_SRC, MASTER)
    P = unreal.MaterialProperty
    base = mel.get_material_property_input_node(m, P.MP_BASE_COLOR)
    nrm = mel.get_material_property_input_node(m, P.MP_NORMAL)
    orm = mel.get_material_property_input_node(m, P.MP_ROUGHNESS)
    def node(cls, x, y): return mel.create_material_expression(m, cls, x, y)
    def scalar(name, v, x, y):
        n = node(unreal.MaterialExpressionScalarParameter, x, y); n.set_editor_property("parameter_name", name); n.set_editor_property("default_value", v); return n
    def con(a, ao, b, bi): assert mel.connect_material_expressions(a, ao, b, bi), f"connect {ao}->{bi}"
    def mask(src, out, chans, x, y):
        n = node(unreal.MaterialExpressionComponentMask, x, y)
        for ch in "rgba": n.set_editor_property(ch, ch in chans)
        con(src, out, n, ""); return n
    # UV детального слоя = TexCoord * DetailTilingUV.xy
    tc = node(unreal.MaterialExpressionTextureCoordinate, -2200, 1600)
    til = node(unreal.MaterialExpressionVectorParameter, -2200, 1700); til.set_editor_property("parameter_name", "DetailTilingUV"); til.set_editor_property("default_value", unreal.LinearColor(1, 1, 0, 0))
    tilrg = mask(til, "", "rg", -2000, 1700)
    uv = node(unreal.MaterialExpressionMultiply, -1850, 1650); con(tc, "", uv, "A"); con(tilrg, "", uv, "B")
    def samp(name, st, t, y):
        n = node(unreal.MaterialExpressionTextureSampleParameter2D, -1650, y)
        n.set_editor_property("parameter_name", name); n.set_editor_property("sampler_type", st); n.set_editor_property("texture", t)
        con(uv, "", n, "UVs"); return n
    S = unreal.MaterialSamplerType
    dD = samp("DetailDiffuse", S.SAMPLERTYPE_COLOR, tex["G"][0], 1500)
    dN = samp("DetailNormal", S.SAMPLERTYPE_NORMAL, tex["G"][1], 1800)
    dA = samp("DetailARM", S.SAMPLERTYPE_MASKS, tex["G"][2], 2100)
    st = scalar("DetailStrength", 1.0, -1650, 2400); cm = scalar("DetailColorMix", 0.0, -1650, 2500)
    gain = scalar("DetailGain", 4.0, -1650, 2600); ns = scalar("DetailNormalStrength", 1.0, -1650, 2700)
    rs = scalar("DetailRoughStrength", 0.0, -1650, 2800)
    # цвет: родной цвет CS2 * (яркость детали / средняя), затем при ColorMix > 0 — к чистому цвету CC0
    lum = node(unreal.MaterialExpressionConstant3Vector, -1400, 1400); lum.set_editor_property("constant", unreal.LinearColor(0.2126, 0.7152, 0.0722, 0))
    dot = node(unreal.MaterialExpressionDotProduct, -1250, 1450); con(dD, "RGB", dot, "A"); con(lum, "", dot, "B")
    mg = node(unreal.MaterialExpressionMultiply, -1100, 1450); con(dot, "", mg, "A"); con(gain, "", mg, "B")
    one = node(unreal.MaterialExpressionConstant, -1100, 1350); one.set_editor_property("r", 1.0)
    ml = node(unreal.MaterialExpressionLinearInterpolate, -950, 1400); con(one, "", ml, "A"); con(mg, "", ml, "B"); con(st, "", ml, "Alpha")
    hyb = node(unreal.MaterialExpressionMultiply, -800, 1300); con(base, "", hyb, "A"); con(ml, "", hyb, "B")
    col = node(unreal.MaterialExpressionLinearInterpolate, -600, 1300); con(hyb, "", col, "A"); con(dD, "RGB", col, "B"); con(cm, "", col, "Alpha")
    # normal: whiteout-смешивание родного normal и детального (xy складываются, z перемножается)
    a_xy = mask(nrm, "RGB", "rg", -1250, 1750); a_z = mask(nrm, "RGB", "b", -1250, 1850)
    b_xy = mask(dN, "RGB", "rg", -1250, 1950); b_z = mask(dN, "RGB", "b", -1250, 2050)
    k = node(unreal.MaterialExpressionMultiply, -1100, 2700); con(ns, "", k, "A"); con(st, "", k, "B")
    bxy = node(unreal.MaterialExpressionMultiply, -1050, 1950); con(b_xy, "", bxy, "A"); con(k, "", bxy, "B")
    xy = node(unreal.MaterialExpressionAdd, -900, 1800); con(a_xy, "", xy, "A"); con(bxy, "", xy, "B")
    z = node(unreal.MaterialExpressionMultiply, -900, 1950); con(a_z, "", z, "A"); con(b_z, "", z, "B")
    ap = node(unreal.MaterialExpressionAppendVector, -750, 1850); con(xy, "", ap, "A"); con(z, "", ap, "B")
    nn = node(unreal.MaterialExpressionNormalize, -600, 1850); con(ap, "", nn, "")
    # шероховатость и AO из ARM детали
    rg = node(unreal.MaterialExpressionLinearInterpolate, -600, 2150); con(orm, "G", rg, "A"); con(dA, "G", rg, "B"); con(rs, "", rg, "Alpha")
    ao = node(unreal.MaterialExpressionLinearInterpolate, -600, 2300); con(one, "", ao, "A"); con(dA, "R", ao, "B"); con(rs, "", ao, "Alpha")
    wet0 = scalar("Wetness", 0.0, -1650, 2900)
    # лужи: мировой шум ~4–6 м; везде сырость 35 %, в пятнах — полная вода
    nz = node(unreal.MaterialExpressionNoise, -1000, 2950)
    for k_, v_ in [("scale", 0.0015), ("levels", 4), ("output_min", 0.0), ("output_max", 1.0), ("quality", 1)]:
        nz.set_editor_property(k_, v_)
    lo_ = scalar("PuddleLo", 0.6, -900, 3050)
    hi_ = scalar("PuddleHi", 0.8, -900, 3120)
    pm = node(unreal.MaterialExpressionSmoothStep, -800, 2950); con(lo_, "", pm, "Min"); con(hi_, "", pm, "Max"); con(nz, "", pm, "Value")
    damp = scalar("Damp", 0.25, -800, 3150)
    pmix = node(unreal.MaterialExpressionLinearInterpolate, -650, 3000); con(damp, "", pmix, "A"); con(one, "", pmix, "B"); con(pm, "", pmix, "Alpha")
    wet = node(unreal.MaterialExpressionMultiply, -550, 2950); con(wet0, "", wet, "A"); con(pmix, "", wet, "B")
    dark = node(unreal.MaterialExpressionConstant, -450, 1200); dark.set_editor_property("r", 0.5)
    wd = node(unreal.MaterialExpressionLinearInterpolate, -450, 1300); con(one, "", wd, "A"); con(dark, "", wd, "B"); con(wet, "", wd, "Alpha")
    colw = node(unreal.MaterialExpressionMultiply, -300, 1300); con(col, "", colw, "A"); con(wd, "", colw, "B")
    wr = node(unreal.MaterialExpressionConstant, -450, 2100); wr.set_editor_property("r", 0.05)
    rgw = node(unreal.MaterialExpressionLinearInterpolate, -300, 2150); con(rg, "", rgw, "A"); con(wr, "", rgw, "B"); con(wet, "", rgw, "Alpha")
    up = node(unreal.MaterialExpressionConstant3Vector, -450, 1950); up.set_editor_property("constant", unreal.LinearColor(0, 0, 1, 0))
    wn = node(unreal.MaterialExpressionMultiply, -450, 2000); con(wet, "", wn, "A"); k8 = node(unreal.MaterialExpressionConstant, -550, 2050); k8.set_editor_property("r", 0.7); con(k8, "", wn, "B")
    nw = node(unreal.MaterialExpressionLinearInterpolate, -300, 1850); con(nn, "", nw, "A"); con(up, "", nw, "B"); con(wn, "", nw, "Alpha")
    mel.connect_material_property(colw, "", P.MP_BASE_COLOR)
    mel.connect_material_property(nw, "", P.MP_NORMAL)
    mel.connect_material_property(rgw, "", P.MP_ROUGHNESS)
    mel.connect_material_property(ao, "", P.MP_AMBIENT_OCCLUSION)
    mel.recompile_material(m)
    lib.save_asset(MASTER)
    errs = [str(e) for e in (m.get_editor_property("compile_errors") if hasattr(m, "compile_errors") else [])]
    if errs: unreal.log_warning("HQ master errors: " + " | ".join(errs))
    return m

# удалять ассеты, на которые есть ссылки, нельзя (модальный диалог вешает MCP): при повторном запуске мастер не трогаем
master = unreal.load_asset(MASTER) if lib.does_asset_exist(MASTER) else build_master()

eas = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
mapping = {}; kinds = {}
def hq_mi(orig):
    p = orig.get_path_name()
    if p in mapping: return mapping[p]
    mapping[p] = None
    if not isinstance(orig, unreal.MaterialInstance): return None
    par = orig.get_editor_property("parent")
    if not par or par.get_name() != "M_CS2Blend": return None  # исходники карты; HQ-инстансы сюда приходят через исходник
    n = orig.get_name()
    kind = "G" if GROUND.search(n) else ("W" if WALL.search(n) else None)
    if not kind: return None
    dest = f"{ROOT}/MI/{n}_HQ"
    mi = unreal.load_asset(dest) if lib.does_asset_exist(dest) else lib.duplicate_asset(p, dest)
    mel.set_material_instance_parent(mi, master)
    d, nr, arm = tex[kind]; _, til, gn = SETS[kind]
    mel.set_material_instance_texture_parameter_value(mi, "DetailDiffuse", d)
    mel.set_material_instance_texture_parameter_value(mi, "DetailNormal", nr)
    mel.set_material_instance_texture_parameter_value(mi, "DetailARM", arm)
    mel.set_material_instance_vector_parameter_value(mi, "DetailTilingUV", unreal.LinearColor(til[0] * TILE, til[1] * TILE, 0, 0))
    mel.set_material_instance_scalar_parameter_value(mi, "DetailGain", gn)
    mel.set_material_instance_scalar_parameter_value(mi, "DetailStrength", STRENGTH)
    mel.set_material_instance_scalar_parameter_value(mi, "DetailColorMix", COLORMIX)
    mel.set_material_instance_scalar_parameter_value(mi, "DetailNormalStrength", NSTR)
    mel.set_material_instance_scalar_parameter_value(mi, "DetailRoughStrength", RSTR)
    mel.set_material_instance_scalar_parameter_value(mi, "Wetness", WET if kind == "G" else 0.0)
    mel.update_material_instance(mi)
    lib.save_asset(dest)
    mapping[p] = mi; kinds[kind] = kinds.get(kind, 0) + 1
    return mi

slots = 0
for a in eas.get_all_level_actors():
    for c in a.get_components_by_class(unreal.StaticMeshComponent):
        if type(c).__name__ != "StaticMeshComponent": continue
        for i in range(c.get_num_materials()):
            m = c.get_material(i)
            if not m: continue
            if m.get_path_name().startswith(ROOT + "/MI/"):  # повторный запуск: берём исходный инстанс карты
                m = unreal.load_asset(f"/Game/{BASE}/{MAP}_ue/Materials/" + m.get_name()[:-3])
            new = hq_mi(m)
            if new:
                c.set_material(i, new); slots += 1
unreal.get_editor_subsystem(unreal.LevelEditorSubsystem).save_current_level()
unreal.log(f"HQ mats: instances {kinds}, slots overridden {slots}, strength {STRENGTH}, colormix {COLORMIX}, tile {TILE}")
