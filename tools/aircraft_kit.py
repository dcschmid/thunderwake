"""Shared helpers of build_f14.py and build_f16.py. Not needed to build or run the game.

Design coordinates, in metres: x = behind the nose, y = right of the centre line, h = above the
water line. Blender: X = y, Y = ORIGIN_X - x, Z = h.
"""
import json
import math
import os
import struct
import sys

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

ARGS = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = next((a for a in ARGS if not a.startswith("--")), None)
SIZE = 2048
ORIGIN_X = 0.0                                              # model origin in metres behind the nose, set by run()


def at(x, y, h):
    return Vector((y, ORIGIN_X - x, h))


def curve(*points):
    """Smooth interpolation through (x, value) pairs without overshoot (monotone cubic)."""
    xs, ys = (np.array(c, float) for c in zip(*points))
    d = np.diff(ys) / np.diff(xs)
    m = np.concatenate(([d[0]], [0 if a * b <= 0 else 2 * a * b / (a + b) for a, b in zip(d, d[1:])], [d[-1]]))

    def f(x):
        x = min(max(x, xs[0]), xs[-1])
        i = min(int(np.searchsorted(xs, x, "right")) - 1, len(d) - 1)
        w = xs[i + 1] - xs[i]
        t = (x - xs[i]) / w
        return float(ys[i] * (1 + 2 * t) * (1 - t) ** 2 + m[i] * w * t * (1 - t) ** 2
                     + ys[i + 1] * t * t * (3 - 2 * t) + m[i + 1] * w * t * t * (t - 1))
    return f


def line(*points):
    xs, ys = zip(*points)
    return lambda x: float(np.interp(x, xs, ys))


def quarter(t, n):
    """Superellipse quarter: (sideways, upwards) for t = 0 (side) .. 1 (top)."""
    a = t * math.pi / 2
    return max(math.cos(a), 0) ** (2 / n), max(math.sin(a), 0) ** (2 / n)


# ---------------------------------------------------------------------------------------- meshes

class Part:
    """Mesh under construction. Every face carries the number of its texture chart."""

    def __init__(self):
        self.bm = bmesh.new()
        self.chart = self.bm.faces.layers.int.new("chart")
        self.uv = self.bm.loops.layers.uv.new("UVMap")

    def grid(self, rows, chart, uvs, flip=False, loop=False):
        """Quads between rows of points. `uvs` has the same layout, in metres."""
        verts = [[self.bm.verts.new(p) for p in row] for row in rows]
        for i in range(len(rows) - 1):
            n = len(rows[i])
            for j in range(n if loop else n - 1):
                k = (j + 1) % n
                q = [(i, j), (i + 1, j), (i + 1, k), (i, k)]
                if flip:
                    q.reverse()
                try:
                    f = self.bm.faces.new([verts[a][b] for a, b in q])
                except ValueError:
                    continue
                f[self.chart] = chart
                f.smooth = True
                for l, (a, b) in zip(f.loops, q):
                    l[self.uv].uv = uvs[a][j + 1 if loop and b == 0 and j == n - 1 else b]
        return verts

    def fan(self, ring, chart, uvs, flip=False):
        f = self.bm.faces.new([self.bm.verts.new(p) for p in (reversed(ring) if flip else ring)])
        f[self.chart] = chart
        for l, uv in zip(f.loops, reversed(uvs) if flip else uvs):
            l[self.uv].uv = uv

    def finish(self, name, collection, pivot=Vector(), sharp=38, buried=None, axis=None, lateral=False):
        """axis: hinge line that becomes the local vertical axis of the part, or its local X axis if `lateral`."""
        bm = self.bm
        if buried:                                          # faces that lie completely inside another part
            gone = [f for f in bm.faces if any(all(test(v.co) for v in f.verts) for test in buried(f[self.chart]))]
            bmesh.ops.delete(bm, geom=gone, context="FACES")
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=2e-4)
        bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=1e-4)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 4])
        mesh = bpy.data.meshes.new(name)
        bm.to_mesh(mesh)
        bm.free()
        rest = Matrix.Translation(pivot)
        if axis and lateral:
            x = axis.normalized()
            z = (Vector((0, 0, 1)) - x * x.z).normalized()
            rest @= Matrix((x, z.cross(x), z)).transposed().to_4x4()
        elif axis:
            z = axis.normalized()
            y = (Vector((0, 1, 0)) - z * z.y).normalized()
            rest @= Matrix((y.cross(z), y, z)).transposed().to_4x4()
        mesh.transform(rest.inverted())
        mesh.set_sharp_from_angle(angle=math.radians(sharp))
        obj = bpy.data.objects.new(name, mesh)
        obj.matrix_world = rest
        collection.objects.link(obj)
        return obj


CHARTS = {}


def chart(name):
    return CHARTS.setdefault(name, len(CHARTS) + 1)


def arc(points):
    """Running length along a row of points."""
    s = [0.0]
    for a, b in zip(points, points[1:]):
        s.append(s[-1] + (b - a).length)
    return s


def foil(c, thickness):
    """Half thickness of a symmetric airfoil at chord fraction c, with a closed trailing edge."""
    return 5 * thickness * (0.2969 * math.sqrt(c) - 0.126 * c - 0.3516 * c * c + 0.2843 * c ** 3 - 0.1036 * c ** 4)


def chord_points(n, start=0.0, end=1.0):
    return [start + (end - start) * (1 - math.cos(math.pi * i / n)) / 2 for i in range(n + 1)]


def surface(part, sections, place, names, cap_start=True, cap_end=True, turn=False):
    """Thin lifting surface.

    sections: (span, x_front, x_rear, thickness, chord fractions, chord x range of the whole foil)
    place(x, span, offset) returns the point, names = chart names of the + and the - side.
    turn: set for surfaces that extend sideways.
    """
    for sign, name in ((1, names[0]), (-1, names[1])):
        rows, uvs = [], []
        for span, front, rear, thick, cs, (x0, x1) in sections:
            row = []
            for c in cs:
                x = front + (rear - front) * c
                full = min(max((x - x0) / (x1 - x0), 0), 1)
                row.append(place(x, span, sign * (foil(full, thick) * (x1 - x0) + (0.004 if full > 0.02 else 0))))
            rows.append(row)
            uvs.append([(front + (rear - front) * c, span) for c in cs])
        part.grid(rows, chart(name), uvs, flip=(sign < 0) != turn)
        ends = ([0] if cap_start else []) + ([-1] if cap_end else [])
        for e in ends:                                             # close the ends towards the middle plane
            span, front, rear, *_ = sections[e]
            mid = [place(front + (rear - front) * c, span, 0) for c in sections[e][4]]
            part.grid([rows[e], mid], chart(name), [uvs[e], uvs[e]], flip=((sign < 0) == (e == -1)) != turn)
        for j in (0, -1):                                          # close front and rear edge
            mid = [place(s[1] + (s[2] - s[1]) * s[4][j], s[0], 0) for s in sections]
            col, cuv = [r[j] for r in rows], [u[j] for u in uvs]
            part.grid([col, mid], chart(name), [cuv, cuv], flip=((sign < 0) == (j == 0)) != turn)


def blade(part, x, base, height, length, y=0.0, down=False, thick=0.09):
    """Antenna blade that stands on the surface, or hangs below it."""
    sections = [(h, x + 0.55 * h, x + length + 0.25 * h, thick, chord_points(4), (x + 0.55 * h, x + length + 0.25 * h)) for h in (-0.05, height * 0.9, height)]
    surface(part, sections, lambda px, h, d: at(px, y + d, base - h if down else base + h), ("blade", "blade"), turn=down)


def rod(part, name, y0, stations, n=12, corner=3):
    """Rounded bar along the aircraft: (x, half width, height, half height) per station, right side or centre."""
    def ring(x, w, h, b):
        out = []
        for i in range(n):
            c, s = quarter(4 * (i % (n // 4)) / n, corner)
            a, d = [(c, s), (-s, c), (-c, -s), (s, -c)][4 * i // n]
            out.append(at(x, y0 + a * w, h + d * b))
        return out
    rows = [ring(*s) for s in stations]
    part.grid(rows, chart(name), [[(s[0], v) for v in arc(r + r[:1])] for s, r in zip(stations, rows)], loop=True, flip=True)
    for r, s, flip in ((rows[0], stations[0], True), (rows[-1], stations[-1], False)):
        part.fan(r, chart(name), [(s[0] + (-0.2 if flip else 0.2) + p.x - y0, p.z) for p in r], flip=flip)


def knuckle(part, place, hinge, radius, spans, n=12):
    """Round core along a hinge line. It fills the gap between wing and flap and stays inside both when the flap turns."""
    rows = [[place(hinge(y) + radius(y) * math.cos(2 * math.pi * i / n), y, radius(y) * math.sin(2 * math.pi * i / n)) for i in range(n)] for y in spans]
    part.grid(rows, chart("knuckle"), [[(0.03 * i, y) for i in range(n + 1)] for y in spans], loop=True)
    for row, y, flip in ((rows[0], spans[0], False), (rows[-1], spans[-1], True)):
        r = radius(y)
        part.fan(row, chart("knuckle"), [(0.6 + r * math.cos(2 * math.pi * i / n), y + r * math.sin(2 * math.pi * i / n)) for i in range(n)], flip=flip)


def compressor(part, ring, tip, flip=False):
    """Front of the engine at the end of the intake: a disc with blades (painted) and a round hub. ring: closed row of points."""
    centre = sum(ring, Vector()) / len(ring)
    rows = [ring, [centre + (p - centre) * 0.36 for p in ring], [centre + (p - centre) * 0.2 + tip * 0.75 for p in ring], [centre + (p - centre) * 0.02 + tip for p in ring]]
    part.grid(rows, chart("fan"), [[(p.x, p.z) for p in r + r[:1]] for r in rows], loop=True, flip=flip)


def mirror(obj, name, collection, own=()):
    """Real mirrored copy (no negative scale). own: beginnings of the charts that get their own texture on the left."""
    flip = Matrix.Scale(-1, 4, (1, 0, 0))
    mesh = obj.data.copy()
    mesh.name = name
    mesh.transform(flip)
    mesh.flip_normals()
    names = {v: k for k, v in CHARTS.items()}
    for tag in mesh.attributes["chart"].data if own else ():
        if names[tag.value].startswith(own):
            tag.value = chart(names[tag.value] + "_l")
    copy = bpy.data.objects.new(name, mesh)
    copy.matrix_world = flip @ obj.matrix_world @ flip
    collection.objects.link(copy)
    return copy


def rounded(straight, *tip):
    """A straight edge that ends in a smooth tip."""
    bow = curve(*tip)
    return lambda v: bow(v) if v > tip[0][0] else straight(v)


def empty(name, position, parent, collection):
    e = bpy.data.objects.new(name, None)
    e.empty_display_size = 0.3
    collection.objects.link(e)
    e.parent = parent
    e.location = position - (parent.location if parent.name != "body" else Vector())
    return e


def join(first, others, children, below=()):
    """Joins the fixed parts into one body and hangs the moving parts below it. below: (part, moving part that carries it)."""
    bpy.ops.object.select_all(action="DESELECT")
    for o in (first, *others):
        o.select_set(True)
    bpy.context.view_layer.objects.active = first
    bpy.ops.object.join()
    for o in children:
        o.parent = first
    for o, carrier in below:                                # carriers are only moved, not turned, in the rest pose
        o.parent = carrier
        o.location = o.location - carrier.location


# -------------------------------------------------------------------------------------------- UV map

def pack(objects, density, unique):
    """Packs all charts into one square. Left and right share their texture, except charts in `unique`."""
    names = {v: k for k, v in CHARTS.items()}
    for o in objects:                                       # charts in metres -> relative density
        ids = o.data.attributes["chart"].data
        uv = o.data.uv_layers.active.data
        for f in o.data.polygons:
            d = density.get(names[ids[f.index].value], 1)
            for i in f.loop_indices:
                uv[i].uv = uv[i].uv * d
    bm = bmesh.new()
    layer, tag = bm.loops.layers.uv.new("UVMap"), bm.faces.layers.int.new("chart")
    for o in objects:
        ids, uv = o.data.attributes["chart"].data, o.data.uv_layers.active.data
        for f in o.data.polygons:
            name = names[ids[f.index].value]
            if (o.matrix_world @ f.center).x < 0 and not name.startswith(unique):
                continue
            face = bm.faces.new([bm.verts.new(o.matrix_world @ o.data.vertices[v].co) for v in f.vertices])
            face[tag] = ids[f.index].value
            for l, i in zip(face.loops, f.loop_indices):
                l[layer].uv = uv[i].uv
    before = {(f[tag], round(l[layer].uv.x, 3), round(l[layer].uv.y, 3)): None for f in bm.faces for l in f.loops}
    # one vertex per chart position, so that the packer sees connected islands
    flat = bmesh.new()
    fl, ft = flat.loops.layers.uv.new("UVMap"), flat.faces.layers.int.new("chart")
    verts = {k: flat.verts.new((k[1], k[2], k[0])) for k in before}
    for f in bm.faces:
        keys = [(f[tag], round(l[layer].uv.x, 3), round(l[layer].uv.y, 3)) for l in f.loops]
        if len(set(keys)) < 3 or flat.faces.get([verts[k] for k in dict.fromkeys(keys)]):
            continue
        nf = flat.faces.new([verts[k] for k in dict.fromkeys(keys)])
        nf[ft] = f[tag]
        for l, k in zip(nf.loops, dict.fromkeys(keys)):
            l[fl].uv = (k[1] + 40 * k[0], k[2])              # charts apart, or they would be packed as one
    mesh = bpy.data.meshes.new("pack")
    flat.to_mesh(mesh)
    flat.free()
    tmp = bpy.data.objects.new("pack", mesh)
    bpy.context.scene.collection.objects.link(tmp)
    bpy.ops.object.select_all(action="DESELECT")
    tmp.select_set(True)
    bpy.context.view_layer.objects.active = tmp
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="ANY", scale=True, merge_overlap=True, margin_method="FRACTION", margin=0.004, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")
    after = {}
    uv = mesh.uv_layers.active.data
    for l in mesh.loops:
        x, y, c = mesh.vertices[l.vertex_index].co
        after[(round(c), round(x, 3), round(y, 3))] = tuple(uv[l.index].uv)
    bpy.data.objects.remove(tmp)
    lost = {}
    for o in objects:
        ids, uv = o.data.attributes["chart"].data, o.data.uv_layers.active.data
        for f in o.data.polygons:
            for i in f.loop_indices:
                key = (ids[f.index].value, round(uv[i].uv.x, 3), round(uv[i].uv.y, 3))
                if key not in after:                        # corner of a face that is flat in the chart
                    away = lambda k: abs(k[1] - key[1]) + abs(k[2] - key[2])
                    near = min((k for k in after if k[0] == key[0]), key=away)
                    lost[names[key[0]]] = max(lost.get(names[key[0]], 0), round(away(near), 3))
                    key = near
                uv[i].uv = after[key]
    print("UV corners moved to a neighbour, largest distance per chart in metres:", lost)   # more than a few mm tears the texture


def rasterise(objects, density, unique):
    """Position (with the side: 1 right, -1 left), normal and chart for every texel, and which texels belong to the first object."""
    pos, nor, ids = np.zeros((SIZE, SIZE, 4), np.float32), np.zeros((SIZE, SIZE, 3), np.float32), np.zeros((SIZE, SIZE), np.int16)
    fixed = np.zeros((SIZE, SIZE), bool)
    names = {v: k for k, v in CHARTS.items()}
    area_m = area_px = 0
    clash = {}
    for o in objects:
        m = o.data
        m.calc_loop_triangles()
        tags, uv = m.attributes["chart"].data, m.uv_layers.active.data
        normals = m.corner_normals
        for t in m.loop_triangles:
            c = tags[t.polygon_index].value
            world = [o.matrix_world @ m.vertices[v].co for v in t.vertices]
            if sum(p.x for p in world) < 0 and not names[c].startswith(unique):
                continue
            q = np.array([uv[i].uv for i in t.loops]) * SIZE - 0.5
            det = (q[1, 0] - q[0, 0]) * (q[2, 1] - q[0, 1]) - (q[2, 0] - q[0, 0]) * (q[1, 1] - q[0, 1])
            if abs(det) < 1e-6:
                continue
            area_m += t.area * density.get(names[c], 1) ** 2
            area_px += abs(det) / 2
            x0, y0 = np.maximum(np.floor(q.min(0)).astype(int) - 1, 0)
            x1, y1 = np.minimum(np.ceil(q.max(0)).astype(int) + 2, SIZE)
            gx, gy = np.meshgrid(np.arange(x0, x1), np.arange(y0, y1))
            b1 = ((gx - q[0, 0]) * (q[2, 1] - q[0, 1]) - (q[2, 0] - q[0, 0]) * (gy - q[0, 1])) / det
            b2 = ((q[1, 0] - q[0, 0]) * (gy - q[0, 1]) - (gx - q[0, 0]) * (q[1, 1] - q[0, 1])) / det
            b0 = 1 - b1 - b2
            e = 0.02
            hit = (b0 >= -e) & (b1 >= -e) & (b2 >= -e)
            if not hit.any():
                continue
            before = ids[gy[hit], gx[hit]]
            for other in np.unique(before[(before > 0) & (before != c)]):
                pair = tuple(sorted((names[c], names[other])))
                clash[pair] = clash.get(pair, 0) + int(np.count_nonzero(before == other))
            w = np.stack((b0[hit], b1[hit], b2[hit]), 1)
            side = -1 if sum(p.x for p in world) < 0 else 1
            pos[gy[hit], gx[hit]] = w @ np.array([(ORIGIN_X - p.y, abs(p.x), p.z, side) for p in world])
            n = np.array([o.matrix_world.to_3x3() @ Vector(normals[i].vector) for i in t.loops])
            nor[gy[hit], gx[hit]] = w @ np.stack((-n[:, 1], np.sign(sum(p.x for p in world)) * n[:, 0], n[:, 2]), 1)
            ids[gy[hit], gx[hit]] = c
            fixed[gy[hit], gx[hit]] = o is objects[0]
    print("texels painted by two charts:", clash or "none")
    print(f"texel density {math.sqrt(area_px / area_m):.0f} px/m, covered {np.count_nonzero(ids) / SIZE ** 2:.0%}")
    return pos, nor, ids, fixed, math.sqrt(area_px / area_m)


# ------------------------------------------------------------------------------------------ painting

# The game's sunlight shows a surface about twice as bright as its paint. All paint is darkened by this factor (on the sRGB
# value), so that the greys look right in the game and not almost white.
SUNLIT = 0.72


def rgb(code):
    return np.array([int(code[i:i + 2], 16) / 255 for i in (0, 2, 4)], np.float32)


def segments(a, b, points):
    """Distance of (a, b) to a polyline."""
    best = np.full(a.shape, 9.0, np.float32)
    for (x0, y0), (x1, y1) in zip(points, points[1:]):
        dx, dy = x1 - x0, y1 - y0
        t = np.clip(((a - x0) * dx + (b - y0) * dy) / (dx * dx + dy * dy), 0, 1)
        best = np.minimum(best, np.hypot(a - x0 - t * dx, b - y0 - t * dy))
    return best


def box(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]


def text_mask(text, size):
    """Raster of a number in B612 Mono Bold: (mask, metres per cell), centred."""
    c = bpy.data.curves.new("number", "FONT")
    c.body, c.size, c.align_x, c.align_y = text, size, "CENTER", "CENTER"
    c.font = bpy.data.fonts.load(os.path.join(REPO, "assets/fonts/B612Mono-Bold.ttf"))
    o = bpy.data.objects.new("number", c)
    bpy.context.scene.collection.objects.link(o)
    bpy.context.view_layer.update()
    mesh = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    mesh.calc_loop_triangles()
    n, cell = 700, 0.002
    mask = np.zeros((n, n), np.float32)
    gx, gy = np.meshgrid(np.arange(n), np.arange(n))
    for t in mesh.loop_triangles:
        q = np.array([mesh.vertices[v].co[:2] for v in t.vertices]) / cell + n / 2
        det = (q[1, 0] - q[0, 0]) * (q[2, 1] - q[0, 1]) - (q[2, 0] - q[0, 0]) * (q[1, 1] - q[0, 1])
        if abs(det) < 1e-9:
            continue
        b1 = ((gx - q[0, 0]) * (q[2, 1] - q[0, 1]) - (q[2, 0] - q[0, 0]) * (gy - q[0, 1])) / det
        b2 = ((q[1, 0] - q[0, 0]) * (gy - q[0, 1]) - (gx - q[0, 0]) * (q[1, 1] - q[0, 1])) / det
        mask[(b1 >= 0) & (b2 >= 0) & (b1 + b2 <= 1)] = 1
    bpy.data.objects.remove(o)
    return mask, cell


def noise(a, b, seed):
    """Smooth value noise between -1 and 1, one cell per unit."""
    table = np.random.default_rng(seed).uniform(-1, 1, (64, 64)).astype(np.float32)
    i, j = np.floor(a).astype(int), np.floor(b).astype(int)
    u, v = a - i, b - j
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    g = lambda p, q: table[p % 64, q % 64]
    return (g(i, j) * (1 - u) + g(i + 1, j) * u) * (1 - v) + (g(i, j + 1) * (1 - u) + g(i + 1, j + 1) * u) * v


class Canvas:
    """The texture set while it is painted. x, y, h: design position of every texel."""

    def __init__(self, pos, nor, ids, density, ao, base):
        self.nor, self.ids, self.ao, self.density, self.px = nor, ids, ao, density, 1 / density
        self.x, self.y, self.h, self.side = pos[..., 0], pos[..., 1], pos[..., 2], pos[..., 3]
        self.color = np.zeros((SIZE, SIZE, 3), np.float32) + rgb(base)
        self.rough, self.metal = np.full((SIZE, SIZE), 0.5, np.float32), np.zeros((SIZE, SIZE), np.float32)
        self.height, self.dirt, self.halo, self.clear = (np.zeros((SIZE, SIZE), np.float32) for _ in range(4))   # clear: no panel lines here

    def soft(self, d):
        """One-pixel edge, 1 where d > 0."""
        return np.clip(d / self.px + 0.5, 0, 1)

    def on(self, *keys):
        return np.isin(self.ids, [v for k, v in CHARTS.items() if k.startswith(keys)])

    def fill(self, mask, amount, code, r=None, m=None):
        k = amount[mask] if isinstance(amount, np.ndarray) else np.full(np.count_nonzero(mask), amount, np.float32)
        self.color[mask] = self.color[mask] * (1 - k[:, None]) + rgb(code) * k[:, None]
        if r is not None:
            self.rough[mask] = self.rough[mask] * (1 - k) + r * k
        if m is not None:
            self.metal[mask] = self.metal[mask] * (1 - k) + m * k

    def across(self, scale, seed):
        """Fine streaks along the air flow, with even width on level and on upright surfaces."""
        level = np.clip((np.abs(self.nor[..., 2]) - 0.45) / 0.2, 0, 1)
        t = self.y * self.side
        return noise(self.x * 0.45, t * scale, seed) * level + noise(self.x * 0.45, self.h * scale + 20 * self.side, seed) * (1 - level)

    def camouflage(self, mask, upper, lower, above, below, start=None):
        """Upper and lower colour by the slope of the surface, with soft borders; the base colour stays in between.

        start: the upper colour begins at this distance behind the nose, as a function of y and h.
        """
        up = self.nor[..., 2] / np.maximum(np.linalg.norm(self.nor, axis=-1), 1e-6)
        k = np.clip((up - above) / 0.12 + 0.5, 0, 1)
        if start:
            k = k * np.clip((self.x - start(self.y, self.h)) / 0.25 + 0.5, 0, 1)
        self.fill(mask, k.astype(np.float32), upper)
        self.fill(mask, np.clip((below - up) / 0.12 + 0.5, 0, 1).astype(np.float32), lower)

    def groove(self, mask, d, width=0.007, depth=0.004, shade=0.40):
        old = 0.72 + 0.28 * noise(self.x[mask] * 1.7, self.y[mask] * 1.7 + self.h[mask] * 1.3 + self.side[mask] * 9, 33)   # some lines are dirtier than others
        keep = (1 - self.clear[mask]) * old
        g = np.exp(-(d / max(width, self.px * 0.75)) ** 2) * keep
        self.height[mask] -= depth * g
        self.dirt[mask] = np.maximum(self.dirt[mask], shade * g)
        self.halo[mask] = np.maximum(self.halo[mask], np.exp(-(d / 0.055) ** 2) * keep)   # dirt that collects along the line

    def panel_lines(self, lines, rings, freehand=(), calm=()):
        """lines: chart -> (plane, polylines); rings: chart -> positions behind the nose. calm: charts with fine lines close together."""
        look = lambda name: dict(depth=0.001, shade=0.27) if name in calm else {}
        for name, (plane, polylines) in lines.items():
            m = self.on(name)
            if plane == "xh" and name not in freehand:
                m &= np.abs(self.nor[..., 1]) > 0.45                              # only where the side is seen
            other = self.y if plane == "xy" else self.h
            for pts in polylines:
                self.groove(m, segments(self.x[m], other[m], pts), **look(name))
        for name, positions in rings.items():
            m = self.on(name)
            for q in positions:
                self.groove(m, np.abs(self.x[m] - q), 0.009 if q == 2.1 else 0.007, **look(name))

    def number(self, chart_name, text, size, x, h, facing, code):
        """facing 1: the viewer stands right of the aircraft, so reading direction is forward (-x)."""
        mask, cell = text_mask(text, size)
        m = self.on(chart_name)
        i = np.clip(((x - self.x[m]) * facing) / cell + mask.shape[1] / 2, 0, mask.shape[1] - 1).astype(int)
        j = np.clip((self.h[m] - h) / cell + mask.shape[0] / 2, 0, mask.shape[0] - 1).astype(int)
        for axis in (0, 1):                                                       # blur to the texel size
            mask = sum(np.roll(mask, o, axis) for o in (-2, -1, 0, 1, 2)) / 5
        k = np.zeros(self.ids.shape, np.float32)
        k[m] = mask[j, i]
        self.fill(m, k, code)
        self.clear[m] = np.maximum(self.clear[m], np.clip(1.25 - 2.2 * np.maximum(np.abs(self.x[m] - x), np.abs(self.h[m] - h)) / size, 0, 1))

    def edges(self, fronts, width=0.045):
        """Bare metal along front edges. fronts: chart -> (plane, polyline)."""
        for name, (plane, pts) in fronts.items():
            m = self.on(name)
            k = np.zeros(self.ids.shape, np.float32)
            along = (self.y if plane == "xy" else self.h)[m]
            chipped = 0.5 * noise(along * 9, self.x[m] * 5 + self.side[m] * 7, 31) + 0.5 * noise(along * 31, self.x[m] * 17, 32)
            k[m] = 0.55 * self.soft(width * (1 + 0.22 * chipped) - segments(self.x[m], along, pts))
            self.fill(m, k, "6E7072", 0.36, 0.45)

    def plates(self, plates):
        """Single plates in slightly different shades: (chart, x0, y0, x1, y1, tone)."""
        for name, x0, y0, x1, y1, t in plates:
            m = self.on(name)
            inside = np.minimum(np.minimum(self.x - x0, x1 - self.x), np.minimum(self.y - y0, y1 - self.y))
            self.color[m] *= 1 + t * self.soft(inside)[m][:, None]

    def spots(self, mask, count, seed):
        """Random places on the masked surfaces: (texels of the same chart nearby, distance behind, distance across, random numbers)."""
        rng = np.random.default_rng(seed)
        flat = np.flatnonzero(mask)
        across = np.where(np.abs(self.nor[..., 2]) > 0.55, self.y, self.h)
        for i in rng.choice(flat, count):
            j, k = divmod(int(i), SIZE)
            reach = int(1.7 * self.density)                                       # texels, more than the largest mark
            part = np.s_[max(j - reach, 0):j + reach, max(k - reach, 0):k + reach]
            near = mask[part] & (self.ids[part] == self.ids[j, k])
            yield part, near, self.x[part] - self.x[j, k], across[part] - across[j, k], rng.random(6)

    def touch_ups(self, mask, count, seed, tone=0.08):
        """Repainted or faded panels."""
        for part, near, dx, dy, r in self.spots(mask, count, seed):
            a, b = 0.14 + 0.42 * r[0] ** 1.5, 0.08 + 0.26 * r[1] ** 1.5
            k = np.clip(np.minimum(a - np.abs(dx), b - np.abs(dy)) / 0.05, 0, 1) * near * tone * (0.35 + 0.65 * r[2]) * (1 if r[3] < 0.45 else -1)
            self.color[part] *= (1 + k)[..., None]
            self.rough[part] += 0.6 * k

    def stains(self, mask, count, seed, strength=0.30):
        """Fluids that the air flow has drawn backwards. They start at panel lines."""
        for part, near, dx, dy, r in self.spots(mask & (self.dirt > 0.2), count, seed):
            length, width = 0.25 + 1.25 * r[0] ** 1.5, 0.012 + 0.03 * r[1] ** 2
            t = dx / length
            wide = width * (1 + 1.5 * np.clip(t, 0, 1)) + self.px * 0.4
            k = np.exp(-((dy + 0.02 * noise(self.x[part] * 3, dy * 0 + seed + r[2] * 40, seed)) / wide) ** 2) * np.clip(dx / 0.02 + 0.5, 0, 1) * np.clip(1 - t, 0, 1)
            self.color[part] *= (1 - strength * (0.35 + 0.65 * r[3]) * k * near)[..., None]

    def box(self, mask, x0, x1, a0, a1, plane="xy"):
        """Soft-edged rectangle on these surfaces, 1 inside."""
        a = self.y if plane == "xy" else self.h
        return self.soft(np.minimum(np.minimum(self.x - x0, x1 - self.x), np.minimum(a - a0, a1 - a))) * mask

    def heat(self, mask, along, around, petals):
        """Tempering colours of a nozzle. along: 0 front .. 1 rear; around: angle; petals: number of segments."""
        k = around / (2 * math.pi) * petals
        tone = np.random.default_rng(5).uniform(-1, 1, petals)[np.floor(k).astype(int) % petals]
        for code, centre, width, amount in (("46505E", 0.34, 0.16, 0.55), ("7C6748", 0.62, 0.15, 0.50), ("2C2928", 1.0, 0.26, 0.75)):
            self.fill(mask, (amount * np.exp(-((along + 0.05 * tone - centre) / width) ** 2)).astype(np.float32), code, 0.46, 0.75)
        self.color[mask] *= (1 + 0.13 * tone)[mask][:, None]
        self.rough[mask] += 0.06 * tone[mask]

    def finish(self, glass):
        """Base colour, ORM and normal map."""
        color, ao, ids = self.color, self.ao, self.ids
        color *= (1 - self.dirt)[..., None]
        color *= np.where(self.on("nozzle_in", "burner"), 0.8 + 0.2 * ao, 0.55 + 0.45 * ao)[..., None]   # contact shadows also in direct light
        gy, gx = np.gradient(self.height * self.density)
        inside = ids > 0
        for axis in (0, 1):
            for step in (-1, 1):
                inside &= np.roll(ids, step, axis) == ids                         # no slope across chart borders
        inside &= glass < 0.01                                                    # smooth glass
        n = np.stack((np.where(inside, -gx, 0) * 1.5, np.where(inside, -gy, 0) * 1.5, np.ones_like(gx)), 2)
        n /= np.linalg.norm(n, axis=2, keepdims=True)
        return np.clip(color, 0, 1), np.stack((ao, np.clip(self.rough, 0.05, 1), np.clip(self.metal, 0, 1)), 2), n * 0.5 + 0.5


def spread(images, filled, rounds=10):
    """Extends the charts outwards, so that mipmaps do not pick up the background."""
    for _ in range(rounds):
        total, count = [np.zeros_like(i) for i in images], np.zeros(filled.shape, np.float32)
        for axis in (0, 1):
            for step in (-1, 1):
                near = np.roll(filled, step, axis)
                count += near
                for t, i in zip(total, images):
                    t += np.roll(i, step, axis) * near[..., None]
        new = ~filled & (count > 0)
        for i, t in zip(images, total):
            i[new] = t[new] / count[new][:, None]
        filled = filled | new
    return images


def save_image(name, data, path, color):
    img = bpy.data.images.new(name, SIZE, SIZE, alpha=False)
    img.colorspace_settings.name = "sRGB" if color else "Non-Color"
    img.pixels.foreach_set(np.dstack((data, np.ones((SIZE, SIZE), np.float32))).astype(np.float32).ravel())
    img.filepath_raw = path
    img.file_format = "JPEG" if path.endswith(".jpg") else "PNG"
    img.save(quality=92) if path.endswith(".jpg") else img.save()
    return img


def bake_shadows(body, others):
    """Ambient occlusion of the fixed airframe; moving parts stay free of baked shadows."""
    fixed, body = body, body.copy()
    body.data = body.data.copy()
    bpy.context.scene.collection.objects.link(body)
    others = [*others, fixed]
    bm = bmesh.new()                                                              # closing strips have no area in the texture and would leave marks
    bm.from_mesh(body.data)
    uv = bm.loops.layers.uv.active
    area = lambda f: abs(sum(a[uv].uv.cross(b[uv].uv) for a, b in zip(f.loops, [*f.loops[1:], f.loops[0]])))
    bmesh.ops.delete(bm, geom=[f for f in bm.faces if area(f) < 1e-9], context="FACES")
    bm.to_mesh(body.data)
    bm.free()
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 24
    size = SIZE // 2
    img = bpy.data.images.new("ao", size, size, float_buffer=True)
    mat = bpy.data.materials.new("bake")
    mat.use_nodes = True
    tree = mat.node_tree
    tree.nodes.clear()
    out, emit, node, tex = (tree.nodes.new(t) for t in ("ShaderNodeOutputMaterial", "ShaderNodeEmission", "ShaderNodeAmbientOcclusion", "ShaderNodeTexImage"))
    node.inputs["Distance"].default_value = 1.1
    node.samples = 8
    tree.links.new(node.outputs["AO"], emit.inputs["Strength"])
    tree.links.new(emit.outputs[0], out.inputs[0])
    tex.image = img
    tree.nodes.active = tex
    body.data.materials.clear()
    body.data.materials.append(mat)
    for o in others:
        o.hide_render = True
    bpy.ops.object.select_all(action="DESELECT")
    body.select_set(True)
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.bake(type="EMIT", margin=6)
    for o in others:
        o.hide_render = False
    bpy.data.objects.remove(body)
    a = np.empty(size * size * 4, np.float32)
    img.pixels.foreach_get(a)
    a = a.reshape(size, size, 4)[..., 0]
    for axis in (0, 1):                                                           # remove the sampling noise
        a = (np.roll(a, 1, axis) + 2 * a + np.roll(a, -1, axis)) / 4
    bpy.data.materials.remove(mat)
    bpy.data.images.remove(img)
    return np.clip(np.repeat(np.repeat(a, 2, 0), 2, 1), 0, 1)


def material(name, base, orm, normal):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    mat.use_backface_culling = True
    tree, links = mat.node_tree, mat.node_tree.links
    shader = next(n for n in tree.nodes if n.type == "BSDF_PRINCIPLED")
    group = bpy.data.node_groups.get("glTF Material Output")
    if not group:                                                                 # name and socket are read by the exporter
        group = bpy.data.node_groups.new("glTF Material Output", "ShaderNodeTree")
        group.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
    images = []
    for i, img in enumerate((base, orm, normal)):
        t = tree.nodes.new("ShaderNodeTexImage")
        t.image, t.location = img, (-900, 300 - 320 * i)
        images.append(t)
    split, bump, occ = (tree.nodes.new(t) for t in ("ShaderNodeSeparateColor", "ShaderNodeNormalMap", "ShaderNodeGroup"))
    occ.node_tree = group
    split.location, bump.location, occ.location = (-500, 0), (-500, -320), (-200, 260)
    links.new(images[0].outputs["Color"], shader.inputs["Base Color"])
    links.new(images[1].outputs["Color"], split.inputs[0])
    links.new(split.outputs["Red"], occ.inputs["Occlusion"])
    links.new(split.outputs["Green"], shader.inputs["Roughness"])
    links.new(split.outputs["Blue"], shader.inputs["Metallic"])
    links.new(images[2].outputs["Color"], bump.inputs["Color"])
    links.new(bump.outputs["Normal"], shader.inputs["Normal"])
    return mat


def texture(name, body, parts, paint, density, unique):
    """paint(pos, nor, ids, texels per metre, ao) returns base colour, ORM and normal map."""
    objects = [body, *parts]
    pack(objects, density, unique)
    ao = bake_shadows(body, parts)
    pos, nor, ids, fixed, scale = rasterise(objects, density, unique)
    ao = np.where(fixed, ao, 1).astype(np.float32)                                # moving parts carry no fixed shadows
    images = spread(list(paint(pos, nor, ids, scale, ao)), ids > 0)
    files = [save_image(n, d, os.path.join(OUT, n + e), c) for n, d, e, c in
             ((f"{name}_basecolor", images[0], ".jpg", True), (f"{name}_orm", images[1], ".jpg", False), (f"{name}_normal", images[2], ".png", False))]
    mats = [material(f"{name}_hull", *files), material(f"{name}_nozzle", *files)]
    hot = {v for k, v in CHARTS.items() if k.startswith(("nozzle", "burner"))}
    for o in objects:
        o.data.materials.clear()
        o.data.materials.append(mats[0])
        ids = o.data.attributes["chart"].data
        if o is body:
            o.data.materials.append(mats[1])
            for f in o.data.polygons:
                f.material_index = int(ids[f.index].value in hot)
        o.data.attributes.remove(o.data.attributes["chart"])


def share_textures(path):
    """The exporter lists every texture once per material; the game would load each entry on its own."""
    with open(path, "rb") as f:
        data = f.read()
    size = struct.unpack("<I", data[12:16])[0]
    doc, rest = json.loads(data[20:20 + size]), data[20 + size:]
    unique = []
    for t in doc["textures"]:
        if t not in unique:
            unique.append(t)
    for m in doc["materials"]:
        for slot in (*m.values(), *m["pbrMetallicRoughness"].values()):
            if isinstance(slot, dict) and "index" in slot:
                slot["index"] = unique.index(doc["textures"][slot["index"]])
    doc["textures"] = unique
    head = json.dumps(doc, separators=(",", ":")).encode()
    head += b" " * (-len(head) % 4)
    with open(path, "wb") as f:
        f.write(data[:8] + struct.pack("<II", 20 + len(head) + len(rest), len(head)) + data[16:20] + head + rest)


# --------------------------------------------------------------------------------------- movement

def angle(node, sweep=0, pitch=0, roll=0, yaw=0):
    """Angle of a moving part about its hinge, in radians: the formulas of docs/aircraft/animation-contract.md.

    sweep 0..1; pitch (nose up), roll (to the right) and yaw (to the right) -1..1.
    """
    side = -1 if node.endswith("_l") else 1
    return {"wing": -side * math.radians(48) * sweep,
            "spoiler": -0.8 * max(side * roll, 0) * (1 - sweep),
            "slat": -0.44 * max(pitch, 0),
            "stab": -(0.25 * pitch + side * 0.15 * roll) * (1 - 0.5 * sweep),
            "flaperon": -side * 0.35 * roll,
            "rudder": 0.35 * yaw}[node.split("_")[0]]


def turn(node, **pose):
    """The same as a matrix. It always follows the rest pose: rest @ turn(...)."""
    return Matrix.Rotation(angle(node, **pose), 4, "X" if node.startswith(("stab", "flaperon", "spoiler", "slat")) else "Z")


def preview(name, parts):
    """Clip for looking at the movement in Blender: one action, rotations of the moving parts only. The GLB does not contain it."""
    steps = [{}, dict(pitch=1), dict(pitch=-1), dict(roll=1), dict(roll=-1), dict(yaw=1), dict(yaw=-1), {}]
    if any(o.name.startswith("wing") for o in parts):
        steps[1:1] = [dict(sweep=1), dict(sweep=1, pitch=1), dict(sweep=1, pitch=-1), {}]
    scene = bpy.context.scene
    scene.render.fps = 24
    action = bpy.data.actions.new(f"{name}_preview")
    for o in parts:
        o.rotation_mode = "QUATERNION"
        o.animation_data_create().action = action
        o.animation_data.action_slot = action.slots.new("OBJECT", o.name)
    rest = {o: o.rotation_quaternion.copy() for o in parts}
    frame, before = 1, steps[0]
    for step in steps:
        if step != before:
            frame += 36 if step.get("sweep") != before.get("sweep") else 16
        scene.timeline_markers.new(" ".join(f"{k} {v:+d}" for k, v in step.items()) or "neutral", frame=frame)
        for f in (frame, frame + 10):                                             # reach the pose and hold it
            for o in parts:
                o.rotation_quaternion = rest[o] @ turn(o.name, **step).to_quaternion()
                o.keyframe_insert("rotation_quaternion", frame=f)
        frame, before = frame + 10, step
    scene.frame_start, scene.frame_end = 1, frame
    scene.frame_set(1)


def export(path):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True, export_animations=False,
                              export_cameras=False, export_lights=False, export_tangents=True, export_image_format="AUTO", export_extras=False)
    share_textures(path)


def run(name, origin_x, build, paint, density, unique):
    """Builds, paints, saves and exports one aircraft. unique: beginnings of chart names."""
    global ORIGIN_X, OUT
    ORIGIN_X = origin_x
    OUT = OUT or os.path.join(REPO, "art/aircraft", name)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0                            # no .blend1 beside the file
    cols = {}
    for c in ("airframe", "moving_parts", "anchors"):
        cols[c] = bpy.data.collections.new(c)
        bpy.context.scene.collection.children.link(cols[c])
    body, parts = build(*cols.values())
    bpy.context.view_layer.update()
    if "--geometry-only" in ARGS:
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, "blockout.blend"))
    else:
        texture(name, body, parts, paint, density, unique)
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, f"{name}.blend"), compress=True)
        bpy.ops.file.make_paths_relative()
        export(os.path.join(OUT, f"{name}.glb"))
        preview(name, parts)
        bpy.ops.wm.save_mainfile(compress=True)
    total = 0
    for o in (body, *parts):
        o.data.calc_loop_triangles()
        total += len(o.data.loop_triangles)
        print("MESH", o.name, len(o.data.loop_triangles))
    print("TOTAL", total)
