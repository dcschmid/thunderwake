"""One-off asset preparation. Not needed to build or run the game.

    blender -b --factory-startup -P tools/prepare_models.py -- <carrier.glb> <out_dir>

Converts the carrier to metres and exports a GLB. The flying aircraft are built by `build_f14.py` and `build_f16.py`,
the parked ones by `build_parked.py`.
"""
import bpy, sys
from mathutils import Matrix, Vector

SRC_CARRIER, OUT = sys.argv[sys.argv.index("--") + 1:][:2]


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


carrier()
