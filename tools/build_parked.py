"""Builds the parked jets of the airfield and the carrier from our own aircraft. Not needed to build or run the game.

    blender -b --factory-startup -P tools/build_parked.py -- <f14|f16> [out_dir]

Reads art/aircraft/<id>/<id>.blend, sweeps the wings of the F-14 back as on a full deck, puts the aircraft on a simple landing gear, joins and
reduces everything to one mesh with one material and writes <id>_parked.glb to `out_dir` (default: assets/models). Nobody comes
closer than some 30 m, so 5000 triangles and 512 px are enough. The origin lies on the ground below the origin of the aircraft.
"""
import math
import os
import sys

import bpy
from mathutils import Matrix, Vector

ARGS = sys.argv[sys.argv.index("--") + 1:]
NAME = ARGS[0]
REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = ARGS[1] if len(ARGS) > 1 else os.path.join(REPO, "assets/models")
TRIANGLES, PIXELS = 5000, 512
# Height of the ground below the origin; for each leg: sideways, forwards, top of the strut, radius and width of the wheel. Metres,
# from the published height, wheelbase and track.
GROUND, LEGS = {
    "f14": (-2.05, [(0, 5.7, -0.7, 0.28, 0.42), (-2.5, -1.3, -0.5, 0.47, 0.3), (2.5, -1.3, -0.5, 0.47, 0.3)]),
    "f16": (-1.68, [(0, 3.3, -0.8, 0.23, 0.16), (-1.18, -0.65, -0.5, 0.35, 0.24), (1.18, -0.65, -0.5, 0.35, 0.24)]),
}[NAME]


def cylinder(a, b, radius, sides):
    """Mesh data of a closed cylinder from a to b."""
    axis = (b - a).normalized()
    u = axis.orthogonal().normalized()
    v = axis.cross(u)
    ring = [(u * math.cos(t) + v * math.sin(t)) * radius for t in (2 * math.pi * i / sides for i in range(sides))]
    points = [a + r for r in ring] + [b + r for r in ring]
    faces = [(i, (i + 1) % sides, sides + (i + 1) % sides, sides + i) for i in range(sides)]
    return points, faces + [tuple(reversed(range(sides))), tuple(range(sides, 2 * sides))]


def main():
    bpy.ops.wm.open_mainfile(filepath=os.path.join(REPO, "art/aircraft", NAME, f"{NAME}.blend"))
    bpy.context.scene.frame_set(1)
    meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    for o in bpy.data.objects:
        o.animation_data_clear()
        if o.name in ("wing_l", "wing_r"):
            side = -1 if o.name.endswith("_l") else 1
            o.matrix_basis = o.matrix_basis @ Matrix.Rotation(-side * math.radians(48), 4, "Z")
    bpy.context.view_layer.update()
    for o in meshes:
        o.data = o.data.copy()
        o.data.transform(o.matrix_world)
    for o in meshes:
        o.parent = None
        o.matrix_world = Matrix()
    # The nozzle has the darkest paint. Struts and wheels are one spot of it, so they need no material of their own.
    body = next(o for o in meshes if o.name == "body")
    layer = body.data.uv_layers.active
    dark = next(layer.data[f.loop_start].uv.copy() for f in body.data.polygons if f.material_index == 1)

    points, faces = [], []
    for x, y, top, radius, width in LEGS:
        for a, b, r, sides in ((Vector((x, y, top)), Vector((x, y, GROUND + radius)), 0.09, 6),
                               (Vector((x - width / 2, y, GROUND + radius)), Vector((x + width / 2, y, GROUND + radius)), radius, 12)):
            p, f = cylinder(a, b, r, sides)
            faces += [tuple(i + len(points) for i in face) for face in f]
            points += p
    data = bpy.data.meshes.new("gear")
    data.from_pydata(points, [], faces)
    uv = data.uv_layers.new(name=layer.name)
    for corner in uv.data:
        corner.uv = dark
    gear = bpy.data.objects.new("gear", data)
    bpy.context.scene.collection.objects.link(gear)

    hull = body.data.materials[0]
    bpy.ops.object.select_all(action="DESELECT")
    for o in meshes:
        o.hide_set(False)
        o.select_set(True)
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.join()
    body.data.calc_loop_triangles()
    reduce = body.modifiers.new("reduce", "DECIMATE")
    reduce.ratio = TRIANGLES / len(body.data.loop_triangles)
    bpy.ops.object.modifier_apply(modifier="reduce")
    gear.select_set(True)
    bpy.ops.object.join()
    body.data.materials.clear()
    body.data.materials.append(hull)
    for f in body.data.polygons:
        f.material_index = 0
    body.data.transform(Matrix.Translation((0, 0, -GROUND)))
    body.name = body.data.name = f"{NAME}_parked"

    # Colour and roughness are enough, the relief of the panels cannot be seen.
    nodes = hull.node_tree
    for link in [l for l in nodes.links if l.to_node.type == "BSDF_PRINCIPLED" and l.to_socket.identifier == "Normal"]:
        nodes.links.remove(link)
    for image in {n.image for n in nodes.nodes if n.type == "TEX_IMAGE" and n.image}:
        image.scale(PIXELS, PIXELS)
    for o in [o for o in bpy.data.objects if o is not body]:
        bpy.data.objects.remove(o)
    bpy.ops.object.select_all(action="SELECT")
    path = os.path.join(OUT, f"{NAME}_parked.glb")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_animations=False, export_cameras=False,
                              export_lights=False, export_image_format="JPEG", export_extras=False)
    body.data.calc_loop_triangles()
    box = [Vector(c) for c in body.bound_box]
    print("PARKED", path, len(body.data.loop_triangles), "triangles", [tuple(round(f(c[i] for c in box), 2) for i in range(3)) for f in (min, max)])


main()
