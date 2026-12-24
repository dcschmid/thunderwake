"""Checks the moving parts of an exported aircraft. Not needed to build or run the game.

    blender -b --factory-startup -P tools/check_aircraft.py -- art/aircraft/f14/f14.glb

Compares the GLB with its .blend and with docs/aircraft/animation-contract.md, then moves the parts of the
re-imported GLB. Prints one line per check and ends with exit code 1 if one fails.
"""
import itertools
import json
import math
import os
import struct
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from aircraft_kit import turn

PATH = os.path.abspath(sys.argv[-1])
NAME = os.path.splitext(os.path.basename(PATH))[0]
MOVING = {"f14": ("wing_l", "wing_r", "stab_l", "stab_r", "rudder_l", "rudder_r", "spoiler_l", "spoiler_r"),
          "f16": ("flaperon_l", "flaperon_r", "slat_l", "slat_r", "stab_l", "stab_r", "rudder")}[NAME]
CARRIER = {"spoiler_l": "wing_l", "spoiler_r": "wing_r"}                          # moved along by another moving part
ANCHORS = {"f14": ("anchor_nozzle_l", "anchor_nozzle_r", "anchor_light_fin_l", "anchor_light_fin_r"), "f16": ("anchor_nozzle", "anchor_light_fin")}[NAME] + (
    "anchor_light_spine", "anchor_wingtip_l", "anchor_wingtip_r")
MIRROR = Matrix.Scale(-1, 4, (1, 0, 0))
failed = []


def report(title, ok, detail=""):
    print("CHECK", "PASS" if ok else "FAIL", title, detail)
    if not ok:
        failed.append(title)


def close(a, b, limit=1e-5):
    return max(abs(x - y) for p, q in zip(a, b) for x, y in zip(p, q)) < limit


def placed(rest, node, **pose):
    """World matrix of a node in this pose, from the rest poses."""
    m = rest[node] @ turn(node, **pose) if node in MOVING else rest[node]
    if node in CARRIER:
        carrier = rest[CARRIER[node]]
        m = carrier @ turn(CARRIER[node], **pose) @ carrier.inverted() @ m
    return m


# ---------------------------------------------------------------- source file with the preview clip
bpy.ops.wm.open_mainfile(filepath=PATH[:-3] + "blend")
scene, objects = bpy.context.scene, bpy.data.objects
source = {o.name: o.matrix_world.copy() for o in objects}
action = bpy.data.actions.get(f"{NAME}_preview")
animated = [o.name for o in objects if o.animation_data and o.animation_data.action]
channels = {c.data_path for layer in action.layers for strip in layer.strips for bag in strip.channelbags for c in bag.fcurves}
report("preview clip moves only the moving parts, only by rotation", sorted(animated) == sorted(MOVING) and channels == {"rotation_quaternion"}, action.name)
wrong = []
for m in scene.timeline_markers:
    pose = {} if m.name == "neutral" else dict(zip(m.name.split()[::2], map(int, m.name.split()[1::2])))
    scene.frame_set(m.frame)
    wrong += [(m.name, n) for n in MOVING if not close(objects[n].matrix_world, placed(source, n, **pose))]
report("preview clip shows the contract poses", not wrong, wrong or f"{len(scene.timeline_markers)} poses, {scene.frame_end} frames")
ends = []
for f in (scene.frame_start, scene.frame_end):
    scene.frame_set(f)
    ends.append(all(close(o.matrix_world, source[o.name]) for o in objects))
report("preview clip starts and ends neutral", all(ends))
step, last = 0, None
for f in range(scene.frame_start, scene.frame_end + 1):
    scene.frame_set(f)
    now = {n: objects[n].matrix_basis.to_quaternion() for n in MOVING}
    step = max([step] + [now[n].rotation_difference(last[n]).angle for n in MOVING if last])
    last = now
report("preview clip has no jumps", 0 < step < math.radians(6), "largest step %.1f degrees per frame" % math.degrees(step))

# ------------------------------------------------------------------------------------- exported file
with open(PATH, "rb") as f:
    data = f.read()
doc = json.loads(data[20:20 + struct.unpack("<I", data[12:16])[0]])
report("GLB has no animation clips", not doc.get("animations"))
report("GLB has no scaled nodes", not any("scale" in n or "matrix" in n for n in doc["nodes"]))

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=PATH)
objects = bpy.data.objects
REST = {o.name: o.matrix_world.copy() for o in objects}
report("node names", sorted(REST) == sorted(("body", *MOVING, *ANCHORS)), sorted(REST))
parents = {n: (f"wing_{n[-1]}" if NAME == "f14" and "wingtip" in n else CARRIER.get(n, "body")) for n in REST if n != "body"}
report("parents", all(objects[n].parent == objects[p] for n, p in parents.items()) and not objects["body"].parent)
report("same rest pose in .blend and GLB", all(close(REST[n], source[n]) for n in REST))
tilted = {n for n in REST if not close(REST[n].to_3x3(), Matrix.Identity(3))}
report("rest rotation only on parts with a slanted hinge", tilted == {n for n in MOVING if n.startswith(("rudder", "flaperon", "spoiler", "slat"))}, sorted(tilted))

POINTS = {n: [v.co.copy() for v in objects[n].data.vertices] for n in ("body", *MOVING)}
FACES = {n: [p.vertices[:] for p in objects[n].data.polygons] for n in POINTS}


def moved(node, **pose):
    m = placed(REST, node, **pose)
    return [m @ p for p in POINTS[node]]


def rear(node, **pose):
    """The rearmost point of the neutral part, moved."""
    i = min(range(len(POINTS[node])), key=lambda k: (REST[node] @ POINTS[node][k]).y)
    return moved(node, **pose)[i]


def same_shape(a, b):
    tree = BVHTree.FromPolygons(b[0], b[1])
    return max(tree.find_nearest(p)[3] for p in a) < 1e-4


# ---------------------------------------------------------------------------- symmetry and direction
pairs = [n[:-2] for n in MOVING if n.endswith("_l")]
for title, right, left in (("sweep", dict(sweep=1), dict(sweep=1)), ("sweep half", dict(sweep=0.5), dict(sweep=0.5)), ("pitch", dict(pitch=1), dict(pitch=1)),
                           ("roll", dict(roll=1), dict(roll=-1)), ("yaw", dict(yaw=1), dict(yaw=-1))):
    if NAME == "f16" and "sweep" in title:
        continue
    report(f"left is the mirror image of right: {title}",
           all(same_shape([MIRROR @ p for p in moved(f"{n}_l", **left)], (moved(f"{n}_r", **right), FACES[f"{n}_r"])) for n in pairs))
shift = lambda node, axis, **pose: rear(node, **pose)[axis] - rear(node)[axis]
report("nose up: rear edges of both stabilators rise", min(shift(n, 2, pitch=1) for n in ("stab_l", "stab_r")) > 0.1 > -0.1 > max(shift(n, 2, pitch=-1) for n in ("stab_l", "stab_r")))
rolling = [n for n in pairs if n in ("stab", "flaperon")]
report("roll right: right rear edges rise, left ones sink", all(shift(f"{n}_r", 2, roll=1) > 0.1 and shift(f"{n}_l", 2, roll=1) < -0.1 for n in rolling), rolling)
report("nose right: rear edges of the rudders go right", all(shift(n, 0, yaw=1) > 0.1 for n in MOVING if n.startswith("rudder")))
if NAME == "f14":
    report("roll: only the spoiler on the lower wing opens, and it stays closed with swept wings",
           shift("spoiler_r", 2, roll=1) > 0.1 > 0.001 > abs(shift("spoiler_l", 2, roll=1)) and abs(shift("spoiler_r", 2, roll=1, sweep=1) - shift("spoiler_r", 2, sweep=1)) < 0.001)
    span = [2 * max(p.x for p in moved("wing_r", sweep=s)) for s in (0, 0.5, 1)]
    report("sweep: span gets smaller", span[0] > span[1] > span[2], "%.2f / %.2f / %.2f m" % tuple(span))

# ----------------------------------------------------------------------------------------- clearance
if NAME == "f16":
    nose = {n: max(range(len(POINTS[n])), key=lambda k: (REST[n] @ POINTS[n][k]).y) for n in ("slat_l", "slat_r")}
    drop = [moved(n, pitch=p)[i].z - moved(n)[i].z for n, i in nose.items() for p in (1, -1)]
    report("nose up: leading edges sink, they never rise", drop[0] < -0.1 and drop[2] < -0.1 and drop[1] == drop[3] == 0)
tree = lambda node, **pose: BVHTree.FromPolygons(moved(node, **pose), FACES[node])
front, worst, touch = "wing" if NAME == "f14" else "flaperon", 9, 0
for side, sweep, pitch, roll in itertools.product("lr", (0, 0.5, 0.8, 0.9, 1) if NAME == "f14" else (0,), (-1, 0, 1), (-1, 0, 1)):
    pose = dict(sweep=sweep, pitch=pitch, roll=roll)
    a, b = (tree(f"{n}_{side}", **pose) for n in (front, "stab"))
    touch += len(a.overlap(b))
    worst = min(worst, *(a.find_nearest(p)[3] for p in moved(f"stab_{side}", **pose)), *(b.find_nearest(p)[3] for p in moved(f"{front}_{side}", **pose)))
report(f"{front} and stabilator stay apart in all combined poses", not touch and worst > 0.2, "smallest distance %.2f m" % worst)
body = tree("body")


def depth(node, **pose):
    """How deep the part enters the airframe."""
    result = 0
    for p in moved(node, **pose):
        q, normal, _, distance = body.find_nearest(p)
        if (p - q).dot(normal) < -0.2 * distance:           # at an edge the side is undecided; such points are not inside
            result = max(result, distance)
    return result


for n in MOVING:
    if n.startswith(("wing", "spoiler")):                   # the wing root slides inside the wing glove; the spoilers lie on the wing
        continue
    neutral = depth(n)
    deepest = max(depth(n, pitch=p, roll=r, yaw=y) for p, r, y in ((1, 0, 1), (-1, 0, -1), (0, 1, 0), (0, -1, 0), (1, 1, 0), (-1, -1, 0), (1, -1, 0), (-1, 1, 0)))
    report(f"{n} does not cut into the airframe", deepest - neutral < 0.02, "%.3f m deeper than neutral" % (deepest - neutral))


# ------------------------------------------------------------------------------- holes and flickering
def rays(steps=170, **pose):
    points, faces = [], []
    for n in POINTS:
        faces += [[len(points) + i for i in f] for f in FACES[n]]
        points += moved(n, **pose)
    jet = BVHTree.FromPolygons(points, faces)
    seen = holes = double = 0
    for d in itertools.product((-1, 0, 1), repeat=3):
        if d == (0, 0, 0):
            continue
        d = Vector(d).normalized()
        u = d.orthogonal().normalized()
        w = d.cross(u)
        for i, j in itertools.product(range(steps), repeat=2):
            start = Vector((0, 1.5, 0.4)) - d * 40 + u * ((i + 0.37) / steps * 21 - 10.5) + w * ((j + 0.61) / steps * 21 - 10.5)
            hit, normal, _, _ = jet.ray_cast(start, d)
            if hit is None:
                continue
            seen += 1
            if normal.dot(d) > 0.02:                        # a back face; hits exactly on an edge are sorted out by the neighbours
                around = [jet.ray_cast(start + s, d) for s in (u * 3e-4, u * -3e-4, w * 3e-4, w * -3e-4)]
                holes += sum(h is not None and m.dot(d) > 0.02 for h, m, _, _ in around) >= 2
            elif normal.dot(d) < -0.2:
                below, other, _, gap = jet.ray_cast(hit + d * 2e-5, d)
                double += below is not None and other.dot(d) < -0.2 and gap * abs(normal.dot(d)) < 0.004 and normal.dot(other) > 0.9995
    return seen, holes, double


poses = [{}, dict(pitch=1, roll=1, yaw=1), dict(pitch=-1, roll=-1, yaw=-1)]
if NAME == "f14":
    poses += [dict(sweep=0.5), dict(sweep=1), dict(sweep=1, pitch=1, roll=1, yaw=1), dict(sweep=1, pitch=-1, roll=-1, yaw=-1)]
for pose in poses:
    seen, holes, double = rays(**pose)
    report("no holes, no overlapping faces", not holes and not double, f"{pose or 'neutral'}: {seen} hits, {holes} holes, {double} overlaps")

# ------------------------------------------------------------- size of the movement in the chase view
eye = Matrix.Rotation(math.radians(90 - 12), 4, "X")
eye.translation = Vector((0, 34 - 80 * math.cos(math.radians(12)), 80 * math.sin(math.radians(12))))
view = eye.inverted()


def pixel(p):
    q = view @ p
    k = 540 / math.tan(math.radians(30)) / -q.z
    return Vector((q.x * k, q.y * k))


for n, key in [(n, k) for n in MOVING for k in ("sweep", "pitch", "roll", "yaw") if not n.endswith("_l")]:
    low = {} if key == "sweep" else {key: -1}
    travel = max((pixel(a) - pixel(b)).length for a, b in zip(moved(n, **low), moved(n, **{key: 1})))
    if travel > 0.5:
        print("VIEW %s, %s from end to end: %.0f px at 1920x1080" % (n, key, travel))

print("RESULT", NAME, f"{len(failed)} failed", failed or "")
sys.exit(1 if failed else 0)
