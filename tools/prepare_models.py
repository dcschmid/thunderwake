"""One-off asset preparation. Not needed to build or run the game.

    blender -b --factory-startup -P tools/prepare_models.py -- <f14.glb> <f14_gear_down.glb> <carrier.glb> <out_dir>

Cuts the swing wings and stabilators of the CC-BY F-14 into separate nodes with pivots at their
hinges, converts everything to metres with the nose pointing to -Z (glTF), and exports GLBs.
"""
import bpy, bmesh, sys, math
from mathutils import Matrix, Vector

SRC, SRC_GEAR, SRC_CARRIER, OUT = sys.argv[sys.argv.index("--") + 1:][:4]

# Source model: nose along +X, 250 units long, centreline at y = CL.
CL = -29.695
SCALE = 19.1 / 250.0
ORIGIN = Vector((125.0, CL, 88.0))
PIVOT = Vector((125.0, 4.0, 91.0))      # left wing hinge
STAB_PIVOT = Vector((66.0, 0.0, 81.0))  # left stabilator hinge
CUT_A, CUT_B = Vector((107.0, -15.0, 0)), Vector((138.0, 17.0, 0))  # wing/glove line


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


def to_game(point):
    """Source units -> metres, nose along Blender +Y (= glTF -Z)."""
    p = (point - ORIGIN) * SCALE
    return Vector((-p.y, p.x, p.z))


GAME = Matrix.Rotation(math.radians(90), 4, "Z") @ Matrix.Scale(SCALE, 4) @ Matrix.Translation(-ORIGIN)


def split(obj, name, planes, region, inside):
    """Cut `obj` along vertical planes (within `region`) and move faces matching `inside` to a new object."""
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    for co, no in planes:
        faces = [f for f in bm.faces if region(f.calc_center_median())]
        geom = faces + list({e for f in faces for e in f.edges}) + list({v for f in faces for v in f.verts})
        bmesh.ops.bisect_plane(bm, geom=geom, plane_co=co, plane_no=no, dist=1e-4)
    pick = [f for f in bm.faces if inside(f.calc_center_median())]
    part = bm.copy()
    keep = {f.index for f in pick}
    bm.faces.index_update()
    keep = {f.index for f in pick}
    part.faces.ensure_lookup_table()
    part.faces.index_update()
    bmesh.ops.delete(part, geom=[f for f in part.faces if f.index not in keep], context="FACES")
    bmesh.ops.delete(bm, geom=pick, context="FACES")
    bm.to_mesh(obj.data)
    mesh = bpy.data.meshes.new(name)
    part.to_mesh(mesh)
    for m in obj.data.materials:
        mesh.materials.append(m)
    new = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(new)
    print("SPLIT", name, len(pick))
    return new


def add_wing_plate(wing, side):
    """Hidden root plate: fills the glove opening when the wing swings forward."""
    outline = [(102.7, -10.8), (134, 14.5), (148, 9), (138, -8), (109, -14)]
    bm = bmesh.new()
    bm.from_mesh(wing.data)
    uv = bm.loops.layers.uv.active
    root = min(bm.faces, key=lambda f: (f.calc_center_median() - Vector((112, my(-5, side), 91))).length)
    tex = root.loops[0][uv].uv.copy()
    rings = [[bm.verts.new((x, my(y, side), z)) for x, y in outline] for z in (90.1, 91.5)]
    faces = [bm.faces.new(rings[1]), bm.faces.new(rings[0][::-1])]
    n = len(outline)
    for i in range(n):
        j = (i + 1) % n
        faces.append(bm.faces.new((rings[0][i], rings[0][j], rings[1][j], rings[1][i])))
    bmesh.ops.recalc_face_normals(bm, faces=faces)
    for f in faces:
        f.material_index = root.material_index
        for l in f.loops:
            l[uv].uv = tex
    bm.to_mesh(wing.data)


def my(y, side):
    return y if side > 0 else 2 * CL - y


def place(obj, pivot):
    """Bake to game space with the object origin at `pivot`."""
    obj.data.transform(Matrix.Translation(-to_game(pivot)) @ GAME)
    obj.location = to_game(pivot)


def export(path):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True,
                              export_apply=False, export_animations=False)
    print("EXPORTED", path)


def f14():
    reset()
    body = join(load(SRC), "body")
    for side, tag in ((1, "l"), (-1, "r")):
        a = Vector((CUT_A.x, my(CUT_A.y, side), 0))
        b = Vector((CUT_B.x, my(CUT_B.y, side), 0))
        d = b - a
        normal = Vector((-d.y, d.x, 0)) * side
        normal.normalize()
        outboard = lambda c, s=side: (c.y - CL) * s
        wing = split(
            body, "wing_" + tag, [(a, normal)],
            lambda c: 86.5 < c.z < 95.0 and outboard(c) > 12 and c.x < 150,
            lambda c: (c - a).dot(normal) > 0 and in_wing(c, side)
            and (86.5 < c.z < 95.0 if outboard(c) > 26 else 88.9 < c.z < 92.5 and outboard(c) > 14),
        )
        add_wing_plate(wing, side)
        place(wing, Vector((PIVOT.x, my(PIVOT.y, side), PIVOT.z)))
        edge = Vector((0, my(0.8, side), 0))
        stab = split(
            body, "stab_" + tag, [(edge, Vector((0, side, 0)))],
            lambda c: 79.0 < c.z < 83.0 and c.x < 88 and outboard(c) > 28,
            lambda c: 79.0 < c.z < 83.0 and c.x < 88 and (c.y - edge.y) * side > 0,
        )
        place(stab, Vector((STAB_PIVOT.x, my(STAB_PIVOT.y, side), STAB_PIVOT.z)))
    place(body, ORIGIN)
    export(OUT + "/f14.glb")


def in_wing(c, side):
    """Outboard of the trailing edge line, so nacelle and glove-seal faces stay on the body."""
    y = c.y if side > 0 else 2 * CL - c.y
    # trailing edge runs from (109,-14) to (45,38); next to it, inboard of y = 2, sits the glove seal
    return (c.x - 109) * 53 + (y + 14) * 65 > (-700 if y > 2 else -30)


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


f14()
f14_parked()
carrier()
