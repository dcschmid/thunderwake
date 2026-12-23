"""One-off asset preparation. Not needed to build or run the game.

    blender -b --factory-startup -P tools/prepare_models.py -- <f14_gear_down.glb> <carrier.glb> <out_dir>

Converts the parked F-14 and the carrier to metres and exports GLBs. The flying aircraft are built by
`build_f14.py` and `build_f16.py`.
"""
import bpy, sys, math
from mathutils import Matrix, Vector

SRC_GEAR, SRC_CARRIER, OUT = sys.argv[sys.argv.index("--") + 1:][:3]


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def load(path):
    bpy.ops.import_scene.gltf(filepath=path)
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    for o in meshes:
        o.data = o.data.copy()
        o.data.transform(o.matrix_world)
        o.parent = None
        o.matrix_world = Matrix()
    for o in [o for o in bpy.context.scene.objects if o.type != "MESH"]:
        bpy.data.objects.remove(o)
    return meshes


def join(objs, name):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    if len(objs) > 1:
        bpy.ops.object.join()
    objs[0].name = objs[0].data.name = name
    return objs[0]


def export(path):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True,
                              export_apply=False, export_animations=False)
    print("EXPORTED", path)


def f14_parked():
    reset()
    obj = join(load(SRC_GEAR), "f14_parked")
    mod = obj.modifiers.new("d", "DECIMATE")
    mod.ratio = 0.25
    bpy.ops.object.modifier_apply(modifier="d")
    lo = [min(v.co[i] for v in obj.data.vertices) for i in range(3)]
    hi = [max(v.co[i] for v in obj.data.vertices) for i in range(3)]
    print("GEAR BBOX", lo, hi, len(obj.data.polygons))
    s = 19.1 / (hi[0] - lo[0])
    c = Vector(((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, lo[2]))
    obj.data.transform(Matrix.Rotation(math.radians(90), 4, "Z") @ Matrix.Scale(s, 4) @ Matrix.Translation(-c))
    for m in obj.data.materials:
        for n in m.node_tree.nodes:
            if n.type == "TEX_IMAGE" and n.image.size[0] > 512:
                n.image.scale(512, 512)
    export(OUT + "/f14_parked.glb")


def carrier():
    reset()
    obj = join(load(SRC_CARRIER), "carrier")
    lo = [min(v.co[i] for v in obj.data.vertices) for i in range(3)]
    hi = [max(v.co[i] for v in obj.data.vertices) for i in range(3)]
    print("CARRIER BBOX", lo, hi)
    s = 333.0 / (hi[1] - lo[1])
    c = Vector(((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, lo[2]))
    obj.data.transform(Matrix.Scale(s, 4) @ Matrix.Translation(-c))
    zs = sorted(v.co.z for v in obj.data.vertices)
    print("CARRIER Z", zs[0], zs[len(zs) // 2], zs[-1])
    export(OUT + "/carrier.glb")


f14_parked()
carrier()
