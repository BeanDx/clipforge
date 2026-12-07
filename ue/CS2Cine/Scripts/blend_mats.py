# Двухслойные материалы CS2 в UE: мастер-материал M_CS2Blend (первый слой + второй слой с оттенком, вес смешивания —
# цвет вершин R (1 = первый слой), неровный край по маске g_tBlendModulation с мягкостью g_flBlendSoftness) и
# перепривязка двухслойных материалов карты на него. Текстуры второго слоя и маски импортируются в /Game/<уровень>/Layers.
# Мастер общий для всех карт: создаётся один раз (пересоздание отвязало бы материалы уже собранных карт).
import unreal, json, os

MAP = os.environ.get("CF_MAP", "de_dust2")
LVL = os.environ.get("CF_MAPLEVEL", "Dust2")
MAP_DIR = os.environ.get("CF_MAPSRC") or os.path.join(os.environ["LOCALAPPDATA"], "clipforge", "maps", MAP)
MASTER = "/Game/Materials/M_CS2Blend"
LAYERS = f"/Game/{LVL}/Layers"
lib = unreal.EditorAssetLibrary
mel = unreal.MaterialEditingLibrary
tools = unreal.AssetToolsHelpers.get_asset_tools()

def build_master(defaults):
    if lib.does_asset_exist(MASTER) and os.environ.get("CF_BLEND_REBUILD", "0") in ("0", ""):
        return unreal.load_asset(MASTER)
    if lib.does_asset_exist(MASTER): lib.delete_asset(MASTER)
    m = tools.create_asset("M_CS2Blend", "/Game/Materials", unreal.Material, unreal.MaterialFactoryNew())
    def node(cls, x, y): return mel.create_material_expression(m, cls, x, y)
    def tex(name, x, y, sampler):
        n = node(unreal.MaterialExpressionTextureSampleParameter2D, x, y)
        n.set_editor_property("parameter_name", name); n.set_editor_property("sampler_type", sampler)
        # текстура по умолчанию того же типа, что и выборка (иначе материал не компилируется)
        if defaults.get(name): n.set_editor_property("texture", defaults[name])
        return n
    base = tex("BaseColorTexture", -1200, -400, unreal.MaterialSamplerType.SAMPLERTYPE_COLOR)
    factor = node(unreal.MaterialExpressionVectorParameter, -1200, -200); factor.set_editor_property("parameter_name", "BaseColorFactor"); factor.set_editor_property("default_value", unreal.LinearColor(1, 1, 1, 1))
    l2 = tex("Layer2Texture", -1200, 0, unreal.MaterialSamplerType.SAMPLERTYPE_COLOR)
    tint = node(unreal.MaterialExpressionVectorParameter, -1200, 200); tint.set_editor_property("parameter_name", "Layer2Tint"); tint.set_editor_property("default_value", unreal.LinearColor(1, 1, 1, 1))
    mod = tex("BlendModTexture", -1200, 400, unreal.MaterialSamplerType.SAMPLERTYPE_LINEAR_COLOR)
    soft = node(unreal.MaterialExpressionScalarParameter, -1200, 600); soft.set_editor_property("parameter_name", "BlendSoftness"); soft.set_editor_property("default_value", 0.2)
    vc = node(unreal.MaterialExpressionVertexColor, -1200, 750)
    nrm = tex("NormalTexture", -1200, 950, unreal.MaterialSamplerType.SAMPLERTYPE_NORMAL)
    orm = tex("MetallicRoughnessTexture", -1200, 1200, unreal.MaterialSamplerType.SAMPLERTYPE_LINEAR_COLOR)
    # первый слой с множителем цвета, второй с оттенком
    mul1 = node(unreal.MaterialExpressionMultiply, -800, -300); mel.connect_material_expressions(base, "RGB", mul1, "A"); mel.connect_material_expressions(factor, "", mul1, "B")
    mul2 = node(unreal.MaterialExpressionMultiply, -800, 100); mel.connect_material_expressions(l2, "RGB", mul2, "A"); mel.connect_material_expressions(tint, "", mul2, "B")
    # вес второго слоя: 1 - R цвета вершин; край: smoothstep(маска - мягкость, маска + мягкость, вес)
    inv = node(unreal.MaterialExpressionOneMinus, -800, 750); mel.connect_material_expressions(vc, "R", inv, "")
    lo = node(unreal.MaterialExpressionSubtract, -800, 450); mel.connect_material_expressions(mod, "R", lo, "A"); mel.connect_material_expressions(soft, "", lo, "B")
    hi = node(unreal.MaterialExpressionAdd, -800, 600); mel.connect_material_expressions(mod, "R", hi, "A"); mel.connect_material_expressions(soft, "", hi, "B")
    ss = node(unreal.MaterialExpressionSmoothStep, -500, 600)
    mel.connect_material_expressions(lo, "", ss, "Min"); mel.connect_material_expressions(hi, "", ss, "Max"); mel.connect_material_expressions(inv, "", ss, "Value")
    lerp = node(unreal.MaterialExpressionLinearInterpolate, -300, 0)
    mel.connect_material_expressions(mul1, "", lerp, "A"); mel.connect_material_expressions(mul2, "", lerp, "B"); mel.connect_material_expressions(ss, "", lerp, "Alpha")
    mel.connect_material_property(lerp, "", unreal.MaterialProperty.MP_BASE_COLOR)
    mel.connect_material_property(nrm, "RGB", unreal.MaterialProperty.MP_NORMAL)
    mel.connect_material_property(orm, "G", unreal.MaterialProperty.MP_ROUGHNESS)
    mel.connect_material_property(orm, "B", unreal.MaterialProperty.MP_METALLIC)
    mel.recompile_material(m)
    lib.save_asset(MASTER)
    return m

def import_tex(path, srgb):
    name = os.path.splitext(os.path.basename(path))[0].replace(".", "_")
    dest = f"{LAYERS}/{name}"
    if not lib.does_asset_exist(dest):
        t = unreal.AssetImportTask()
        t.filename = path; t.destination_path = LAYERS; t.destination_name = name
        t.automated = True; t.replace_existing = True; t.save = True
        tools.import_asset_tasks([t])
    tex = unreal.load_asset(dest)
    if tex and not srgb:
        tex.set_editor_property("srgb", False)
        lib.save_asset(dest)
    return tex

blend = json.load(open(os.path.join(MAP_DIR, "blend_materials.json")))
reg = unreal.AssetRegistryHelpers.get_asset_registry()
mis = {str(a.asset_name): str(a.package_name) for a in reg.get_assets_by_path("/Game/" + LVL, recursive=True) if str(a.asset_class_path.asset_name) == "MaterialInstanceConstant"}
def master_defaults():
    # текстуры по умолчанию для мастер-материала — настоящие текстуры карты нужного типа
    first = unreal.load_asset(mis[blend[0]["name"]])
    defaults = {p.parameter_info.name: p.parameter_value for p in first.get_editor_property("texture_parameter_values")}
    defaults = {str(k): v for k, v in defaults.items()}
    defaults["NormalTexture"] = unreal.load_asset("/Engine/EngineMaterials/DefaultNormal")
    defaults["Layer2Texture"] = import_tex(blend[0]["layer2"], True)
    defaults["BlendModTexture"] = import_tex(blend[0]["blendmod"], False)
    unreal.log("CF defaults " + ", ".join(f"{k}={v.get_name() if v else None}" for k, v in defaults.items()))
    return defaults

# без двухслойных материалов на карте мастер не нужен (цикл ниже пустой)
rebuild = not lib.does_asset_exist(MASTER) or os.environ.get("CF_BLEND_REBUILD", "0") not in ("0", "")
master = build_master(master_defaults() if rebuild else {}) if blend else None
done = missing = 0
for b in blend:
    # Interchange называет материалы как в glTF; одинаковые имена получают суффиксы — берём все варианты
    keys = [k for k in mis if k == b["name"] or (k.startswith(b["name"]) and k[len(b["name"]):].isdigit())]
    if not keys: missing += 1; continue
    l2 = import_tex(b["layer2"], True); md = import_tex(b["blendmod"], False)
    for k in keys:
        mi = unreal.load_asset(mis[k])
        mel.set_material_instance_parent(mi, master)
        mel.set_material_instance_texture_parameter_value(mi, "Layer2Texture", l2)
        mel.set_material_instance_texture_parameter_value(mi, "BlendModTexture", md)
        mel.set_material_instance_scalar_parameter_value(mi, "BlendSoftness", float(b["soft"]))
        mel.set_material_instance_vector_parameter_value(mi, "Layer2Tint", unreal.LinearColor(*b["tint"], 1.0))
        mel.update_material_instance(mi)
        lib.save_asset(mis[k])
        done += 1
unreal.log(f"CF BLEND master ok, instances reparented {done}, materials not found {missing}")
