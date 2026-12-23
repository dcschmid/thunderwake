"""Builds the F-14 model of Sprint 03.2. Not needed to build or run the game.

    blender -b --factory-startup -P tools/build_f14.py -- [out_dir] [--geometry-only]

Writes f14.blend, f14.glb and the textures to `out_dir` (default: art/aircraft/f14).
The shape comes from outlines measured in public NASA drawings, see docs/aircraft/references.md.

Design coordinates, in metres: x = behind the nose, y = right of the centre line, h = above the
water line. Blender: X = y, Y = HINGE_X - x, Z = h, so the origin lies between the wing hinges.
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
OUT = next((a for a in ARGS if not a.startswith("--")), os.path.join(REPO, "art/aircraft/f14"))

HINGE_X, HINGE_Y = 10.95, 2.72
STAB_PIVOT = (16.6, 2.0, -0.42)
FIN_CANT = math.radians(5)
FIN_ROOT_Y = 1.47


def at(x, y, h):
    return Vector((y, HINGE_X - x, h))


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

    def finish(self, name, collection, pivot=Vector(), sharp=38, buried=None, axis=None):
        """axis: hinge line that becomes the local vertical axis of the part."""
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
        if axis:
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


def mirror(obj, name, collection):
    """Real mirrored copy (no negative scale)."""
    flip = Matrix.Scale(-1, 4, (1, 0, 0))
    mesh = obj.data.copy()
    mesh.name = name
    mesh.transform(flip)
    mesh.flip_normals()
    copy = bpy.data.objects.new(name, mesh)
    copy.matrix_world = flip @ obj.matrix_world @ flip
    collection.objects.link(copy)
    return copy


# ------------------------------------------------------------------------------------- fuselage

HULL_W = curve((0, 0), (0.1, 0.06), (0.25, 0.13), (0.5, 0.225), (1, 0.36), (1.5, 0.47), (2.1, 0.58), (3, 0.70), (4, 0.77),
               (5, 0.79), (6.1, 0.78), (8, 0.75), (10, 0.61), (11.5, 0.42), (13, 0.17), (13.9, 0.03))
HULL_TOP = curve((0, -0.57), (0.1, -0.51), (0.25, -0.44), (0.5, -0.32), (1.2, 0), (2.1, 0.25), (2.85, 0.36), (3.4, 0.40), (4.1, 0.47),
                 (5.6, 0.61), (7.1, 0.70), (8.5, 0.66), (10, 0.57), (11.3, 0.575), (12.5, 0.55), (13.4, 0.46), (13.9, 0.36))
HULL_LOW = curve((0, -0.57), (0.1, -0.625), (0.25, -0.68), (0.5, -0.745), (1.2, -0.865), (2.1, -0.93), (3, -0.955), (5, -0.95), (8.6, -0.975),
                 (9.6, -0.9), (11, -0.62), (12.5, -0.2), (13.9, 0.3))
HULL_MID = curve((0, -0.57), (2.1, -0.34), (4, -0.28), (6, -0.18), (8, -0.05), (10, 0.12), (13.9, 0.33))
HULL_NU = curve((0, 2), (2.1, 2), (4, 2.5), (7, 2.5), (10, 2.0), (13.9, 2))
HULL_NL = curve((0, 2), (2.1, 2), (4, 2.5), (8, 2.6), (13.9, 2))


def hull_height(x, y):
    """Height of the upper hull surface at sideways position y."""
    n, w = HULL_NU(x), max(HULL_W(x), 1e-6)
    return HULL_MID(x) + (HULL_TOP(x) - HULL_MID(x)) * max(1 - min(abs(y) / w, 1) ** n, 0) ** (1 / n)


def hull(part):
    stations = [0, 0.03, 0.09, 0.18, 0.3, 0.45, 0.62, 0.8, 1.0, 1.2, 1.4, 1.63, 1.86, 2.1, 2.35, 2.6, 2.85, 3.2, 3.6, 4.1, 4.7, 5.3, 5.9, 6.5, 7.1, 7.7, 8.3,
                8.9, 9.5, 10.1, 10.7, 11.3, 11.9, 12.5, 13.0, 13.5, 13.9]
    low, up = 12, 12
    for side in (1, -1):
        rows, uvs = [], []
        for x in stations:
            w, top, bottom, mid = HULL_W(x), HULL_TOP(x), HULL_LOW(x), HULL_MID(x)
            pts = []
            for i in range(low + 1):
                a, b = quarter(1 - i / low, HULL_NL(x))
                pts.append(at(x, side * a * w, mid - b * (mid - bottom)))
            for i in range(1, up + 1):
                a, b = quarter(i / up, HULL_NU(x))
                pts.append(at(x, side * a * w, mid + b * (top - mid)))
            s = arc(pts)
            rows.append(pts)
            uvs.append([(x, v - s[low]) for v in s])
        part.grid(rows, chart("hull"), uvs, flip=side > 0)


CANOPY_W = curve((2.8, 0.02), (2.87, 0.14), (3.0, 0.25), (3.2, 0.34), (3.6, 0.43), (4.5, 0.51), (5.5, 0.535), (6.5, 0.515), (7.35, 0.47),
                 (8.5, 0.345), (9.5, 0.19), (10.4, 0.04))
CANOPY_TOP = curve((2.8, 0.36), (2.95, 0.43), (3.4, 0.69), (4, 1.0), (4.5, 1.14), (5, 1.195), (5.6, 1.21), (6.2, 1.18), (7, 1.07), (7.55, 0.98), (8.5, 0.81),
                   (9.5, 0.65), (10.4, 0.52))


def canopy(part):
    """Canopy and the dorsal fairing behind it, one continuous outline."""
    stations = [2.8, 2.84, 2.9, 2.97, 3.07, 3.2, 3.35, 3.5, 3.67, 3.84, 4.0, 4.17, 4.35, 4.55, 4.75, 5.0, 5.25, 5.5, 5.75, 6.0, 6.3, 6.6, 6.9, 7.15, 7.35, 7.6, 7.9,
                8.3, 8.8, 9.4, 10.0, 10.4]
    n = 14
    for side in (1, -1):
        rows, uvs = [], []
        for x in stations:
            w, top = CANOPY_W(x), CANOPY_TOP(x)
            foot = hull_height(x, w)
            pts = [at(x, side * w, foot - 0.07)]
            for i in range(n + 1):
                a, b = quarter(i / n, 2.15)
                pts.append(at(x, side * a * w, foot + b * (top - foot)))
            s = arc(pts)
            rows.append(pts)
            uvs.append([(x, v - s[-1]) for v in s])
        part.grid(rows, chart("canopy"), uvs, flip=side > 0)


# Upper deck: the flat body between and above the engines, with the fixed wing gloves
DECK_W = curve((6.15, 1.70), (6.4, 1.74), (6.9, 1.76), (7.15, 1.84), (7.6, 2.02), (8.6, 2.425), (10.4, 3.13), (10.75, 3.24), (11.1, 3.23), (11.45, 3.10), (11.8, 2.88), (12.3, 2.5),
               (12.7, 2.22), (13.0, 2.12), (14, 2.11), (15.3, 2.10), (15.9, 2.0), (16.4, 1.75), (16.9, 1.33), (17.4, 0.92), (17.9, 0.69), (18.5, 0.46), (18.86, 0.36))
DECK_TOP = curve((6.15, 0.10), (6.3, 0.15), (6.6, 0.21), (7.2, 0.30), (8, 0.38), (9, 0.44), (10, 0.47), (12, 0.47), (13, 0.42), (14, 0.33), (15, 0.25),
                 (16, 0.18), (17, 0.10), (17.4, 0.07), (18, 0.02), (18.5, -0.04), (18.86, -0.08))
DECK_EDGE = curve((6.15, 0.08), (8, 0.13), (10.5, 0.22), (12.7, 0.22), (15.5, 0.15), (17.4, -0.08), (18.86, -0.16))
DECK_GLOVE = curve((6.15, 0.06), (8.6, 0.065), (9.5, 0.055), (10.4, 0.03), (10.9, 0.03), (12.4, 0.03), (13, -0.06), (15.5, -0.1), (17, -0.3), (18.86, -0.25))  # underside outside the engines
DECK_LOW = curve((6.15, 0.05), (7, 0.0), (8.6, -0.25), (10, -0.5), (15.8, -0.52), (17.4, -0.44), (18.86, -0.26))                # underside between the engines
DECK_SHOULDER = curve((6.15, 0.09), (6.6, 0.20), (7.2, 0.29), (8, 0.36), (9, 0.41), (10, 0.445), (12.7, 0.445), (13.6, 0.43), (14.6, 0.40), (15.5, 0.34), (16.2, 0.24), (17, 0.08),
                      (17.4, 0.03), (18, -0.01), (18.5, -0.06), (18.86, -0.10))        # top at the start of the rounded border
DECK_BORDER = curve((6.15, 0.05), (6.6, 0.12), (7.2, 0.3), (8, 0.55), (8.6, 0.65), (9.8, 0.62), (10.4, 0.4), (10.7, 0.12), (10.9, 0.05), (12.7, 0.05), (13.5, 0.07), (15, 0.14),
                    (16.2, 0.45), (17.4, 0.32), (18.5, 0.2), (18.86, 0.12))            # width of the rounded border


def deck_section(x, side):
    """Points of the upper and the lower half, from the edge to the centre line."""
    w, border, edge = DECK_W(x), DECK_BORDER(x), DECK_EDGE(x)
    top, shoulder, low, glove = DECK_TOP(x), DECK_SHOULDER(x), DECK_LOW(x), DECK_GLOVE(x)
    flat = w - border
    start = float(np.interp(x, (9.5, 11.5), (1.02, 2.0)))                       # the intake roof must stay clear of the underside
    wide = float(np.interp(x, (9.5, 11.5), (0.25, 1.1)))

    def upper(y):
        return top + (shoulder - top) * (y / flat) ** 2

    def lower(y):
        mix = min(max((start - y) / wide, 0), 1)
        return glove + (low - glove) * mix * mix * (3 - 2 * mix)
    up, down = [], []
    for t in (0, 0.16, 0.34, 0.55, 0.78, 1.0):                                  # rounded border
        a, b = quarter(t, 2)
        y = flat + a * border
        up.append(at(x, side * y, edge + b * (upper(flat) - edge)))
        down.append(at(x, side * y, edge + b * (lower(flat) - edge)))
    for k in (0.9, 0.78, 0.64, 0.5, 0.36, 0.22, 0.1, 0):                        # flat part
        up.append(at(x, side * flat * k, upper(flat * k)))
        down.append(at(x, side * flat * k, lower(flat * k)))
    return up, down


def deck(part):
    stations = [6.15, 6.22, 6.35, 6.6, 6.9, 7.4, 8.0, 8.6, 9.2, 9.8, 10.4, 10.6, 10.75, 10.9, 11.1, 11.3, 11.5, 11.8, 12.1, 12.4, 12.7, 12.95, 13.3,
                13.9, 14.6, 15.2, 15.7, 16.2, 16.6, 17.0, 17.4, 17.7, 18.0, 18.3, 18.6, 18.8, 18.86]
    for side in (1, -1):
        tops, lows = zip(*(deck_section(x, side) for x in stations))
        tuv, luv = ([[(x, abs(p.x)) for p in row] for x, row in zip(stations, rows)] for rows in (tops, lows))
        part.grid(tops, chart("deck_top"), tuv, flip=side > 0)
        part.grid(lows, chart("deck_low"), luv, flip=side < 0)
        part.grid([tops[0], lows[0]], chart("deck_low"), [tuv[0], luv[0]], flip=side < 0)
        part.grid([tops[-1], lows[-1]], chart("tail_end"), [[(abs(q.x), q.z) for q in row] for row in (tops[-1], lows[-1])], flip=side > 0)


# Engine housings; the key is the position of the lower lip because the intake is raked
NAC_A = curve((8.6, 0.355), (9.4, 0.44), (10.5, 0.57), (12, 0.655), (13.5, 0.665), (15.5, 0.665), (16.7, 0.625), (17.4, 0.60))
NAC_Y = curve((8.6, 1.475), (11, 1.46), (15.5, 1.45), (17.4, 1.42))
NAC_TOP = curve((8.6, 0.09), (9.4, 0.16), (10.5, 0.27), (12, 0.38), (14.6, 0.38), (16, 0.30), (17.4, 0.17))
NAC_LOW = curve((8.6, -0.97), (9.4, -1.05), (10.5, -1.16), (12, -1.25), (13.5, -1.28), (15.5, -1.2), (16.7, -1.12), (17.4, -1.03))
NAC_N = curve((8.6, 9), (9.4, 6), (10.5, 3.8), (12, 2.7), (14, 2.3), (17.4, 2.0))
NAC_RAKE = curve((8.6, 2.42), (8.9, 2.25), (9.4, 1.9), (10.0, 1.4), (10.8, 0.75), (11.6, 0.2), (12.2, 0))
NAC_CANT = curve((8.6, 0.19), (10, 0.11), (11.5, 0), (17.4, 0))


def nacelle_ring(x, n=32, shrink=0.0, push=0.0):
    a, top, low, exp = NAC_A(x) - shrink, NAC_TOP(x) - shrink, NAC_LOW(x) + shrink, NAC_N(x)
    c, b = (top + low) / 2, (top - low) / 2
    pts = []
    for i in range(n):
        ang = 2 * math.pi * (i + 0.5) / n + math.pi / 2
        cs, sn = math.cos(ang), math.sin(ang)
        y = math.copysign(abs(cs) ** (2 / exp), cs) * a
        h = math.copysign(abs(sn) ** (2 / exp), sn) * b
        pts.append(at(x + push - NAC_RAKE(x) * (h + b) / (2 * b), NAC_Y(x) + y - NAC_CANT(x) * h / 1.05, c + h))
    return pts


def unrolled(rings, xs):
    uvs = []
    for ring, x in zip(rings, xs):
        s = arc(ring + ring[:1])
        uvs.append([(HINGE_X - p.y, v - s[-1] / 2) for p, v in zip(ring + ring[:1], s)])
    return uvs


def nacelle(part):
    xs = [8.6, 8.72, 9.0, 9.4, 9.9, 10.5, 11.1, 11.7, 12.3, 13.0, 13.8, 14.6, 15.4, 16.1, 16.7, 17.1, 17.4]
    rings = [nacelle_ring(x) for x in xs]
    part.grid(rings, chart("nacelle"), unrolled(rings, xs), loop=True, flip=True)
    end = [rings[-1], nacelle_ring(17.4, shrink=0.05)]                          # closes the gap around the nozzle
    part.grid(end, chart("nozzle"), [[(17.26 + 0.05 * i, q[1]) for q in unrolled([r], [0])[0]] for i, r in enumerate(end)], loop=True, flip=True)
    inner = [(8.6, 0.0, 0.0), (8.6, 0.022, -0.01), (8.6, 0.04, 0.03), (8.9, 0.06, 0.05), (9.6, 0.1, 0.1), (10.5, 0.16, 0.1), (11.6, 0.2, 0.1)]
    duct = [nacelle_ring(x, shrink=s, push=p) for x, s, p in inner]
    part.grid(duct, chart("duct"), unrolled(duct, inner), loop=True)
    part.fan(duct[-1], chart("duct"), [(11.7 + p.x * 0.2, p.z * 0.2) for p in duct[-1]], flip=True)


NOZZLE_X, NOZZLE_Y, NOZZLE_H = 18.3, 1.40, -0.43


def nozzle(part):
    petals, per = 14, 4
    n = petals * per

    def ring(x, r, groove=0.0, wide=1.0):
        y = 1.42 + (NOZZLE_Y - 1.42) * (x - 17.4) / 0.9
        return [at(x, y + wide * (r - (groove if i % per == 0 else 0)) * math.cos(2 * math.pi * i / n + math.pi / 2),
                   NOZZLE_H + (r - (groove if i % per == 0 else 0)) * math.sin(2 * math.pi * i / n + math.pi / 2)) for i in range(n)]
    outer = [(17.36, 0.575, 0), (17.42, 0.578, 0), (17.55, 0.57, 0), (17.57, 0.555, 0.012), (17.8, 0.545, 0.016), (18.05, 0.505, 0.018), (18.3, 0.455, 0.018)]
    rings = [ring(*o) for o in outer]
    part.grid(rings, chart("nozzle"), unrolled(rings, outer), loop=True, flip=True)
    inner = [(18.3, 0.455, 0.018), (18.3, 0.435, 0.01), (18.05, 0.45, 0.01), (17.7, 0.44, 0), (17.35, 0.41, 0), (17.0, 0.40, 0)]
    rings = [ring(*o) for o in inner]
    part.grid(rings, chart("nozzle_in"), unrolled(rings, inner), loop=True, flip=True)
    # burner face: concentric rings, seen only through the nozzle
    rings = [ring(17.0, 0.40), ring(17.0, 0.31), ring(17.06, 0.29), ring(17.06, 0.2), ring(17.0, 0.18), ring(16.95, 0.06), ring(16.9, 0.004)]
    uvs = [[(p.x - 1.4, p.z - NOZZLE_H) for p in r + r[:1]] for r in rings]
    part.grid(rings, chart("burner"), uvs, loop=True, flip=True)


# ------------------------------------------------------------------------------------- surfaces

def rounded(straight, *tip):
    """A straight edge that ends in a smooth tip."""
    bow = curve(*tip)
    return lambda v: bow(v) if v > tip[0][0] else straight(v)


WING_LE = rounded(line((1.95, 11.05), (2.3, 10.6), (2.7, 10.45), (3.2, 10.55), (8.9, 12.65)),
                  (8.8, 12.613), (8.9, 12.65), (9.2, 12.82), (9.45, 13.05), (9.63, 13.4), (9.74, 13.8), (9.77, 14.0))
WING_TE = line((1.95, 13.3), (2.45, 13.64), (3.3, 13.70), (9.77, 14.1))


def wing(part):
    spans = [1.95, 2.3, 2.7, 3.2, 3.9, 4.7, 5.5, 6.3, 7.1, 7.9, 8.4, 8.8, 9.0, 9.2, 9.33, 9.45, 9.55, 9.63, 9.69, 9.74, 9.77]
    sections = []
    for y in spans:
        x0, x1 = WING_LE(y), WING_TE(y)
        thick = np.interp(y, (1.95, 3.2, 8.9, 9.45, 9.77), (0.095, 0.098, 0.075, 0.07, 0.04))
        sections.append((y, x0, x1, thick, chord_points(14), (x0, x1)))
    height = line((1.95, 0.235), (9.77, 0.25))

    def place(x, y, d):
        x0, x1 = WING_LE(y), WING_TE(y)
        c = (x - x0) / (x1 - x0)
        return at(x, y, height(y) + d + 0.045 * c * (1 - c) * (x1 - x0) * 0.5)
    surface(part, sections, place, ("wing_top", "wing_low"), turn=True)


STAB_LE = rounded(line((1.98, 14.75), (2.12, 14.75), (4.72, 17.68)), (4.6, 17.545), (4.72, 17.68), (4.86, 17.88), (4.95, 18.15), (4.985, 18.4))
STAB_TE = line((1.98, 17.85), (2.25, 18.42), (4.55, 18.86), (4.8, 18.62), (4.985, 18.42))


def stab(part):
    sections = [(y, STAB_LE(y), STAB_TE(y), 0.045, chord_points(10), (STAB_LE(y), STAB_TE(y)))
                for y in (1.98, 2.12, 2.25, 2.7, 3.2, 3.7, 4.2, 4.55, 4.65, 4.72, 4.8, 4.86, 4.91, 4.95, 4.972, 4.983)]
    surface(part, sections, lambda x, y, d: at(x, y, STAB_PIVOT[2] - 0.012 * (y - 2) + d), ("stab_top", "stab_low"), turn=True)
    # spindle into the engine housing
    n = 12
    ring = lambda y, r: [at(STAB_PIVOT[0] + r * math.cos(2 * math.pi * i / n), y, STAB_PIVOT[2] + r * math.sin(2 * math.pi * i / n)) for i in range(n)]
    rings = [ring(1.7, 0.075), ring(2.02, 0.075)]
    part.grid(rings, chart("stab_low"), [[(16.6, 2.3)] * (n + 1)] * 2, loop=True)


FIN_LE = rounded(line((0.05, 14.3), (0.3, 14.55), (0.46, 15.2), (2.6, 17.457)), (2.56, 17.415), (2.62, 17.478), (2.7, 17.585), (2.77, 17.72), (2.82, 17.95))
FIN_TE = line((0.05, 18.05), (0.18, 18.12), (2.68, 18.84), (2.76, 18.78), (2.82, 18.6))
HINGE = line((0.05, 16.9), (0.2, 17.0), (2.35, 18.2))
RUDDER_TOP, RUDDER_LOW = 2.35, 0.2


def fin_place(side_y=FIN_ROOT_Y):
    return lambda x, h, d: at(x, side_y + (h - 0.3) * math.tan(FIN_CANT) + d, h)


def fin(part, tag):
    thick = lambda h: np.interp(h, (0.05, 2.82), (0.046, 0.036))
    front, rest = chord_points(9), chord_points(5)[1:]
    names = (f"fin_{tag}_out", f"fin_{tag}_in")
    low = []
    for h in (0.05, 0.3, 0.46, 0.8, 1.2, 1.6, 2.0, 2.35):
        low.append((h, FIN_LE(h), HINGE(h) - 0.012, thick(h), front, (FIN_LE(h), FIN_TE(h))))
    surface(part, low, fin_place(), names, cap_end=False)
    high = []
    for h in (2.35, 2.55, 2.62, 2.68, 2.73, 2.77, 2.8, 2.82):
        f, r = FIN_LE(h), FIN_TE(h)
        k = (HINGE(2.35) - 0.012 - FIN_LE(2.35)) / (FIN_TE(2.35) - FIN_LE(2.35))
        high.append((h, f, r, thick(h), [c * k for c in front] + [k + (1 - k) * c for c in rest], (f, r)))
    surface(part, high, fin_place(), names, cap_start=True)


def rudder(part, tag):
    sections = []
    for h in (RUDDER_LOW, 0.6, 1.0, 1.4, 1.9, RUDDER_TOP - 0.01):
        f, r = HINGE(h), FIN_TE(h)
        sections.append((h, f, r, np.interp(h, (0.05, 2.82), (0.046, 0.036)) * 0.97, chord_points(6), (FIN_LE(h), r)))
    surface(part, sections, fin_place(), (f"fin_{tag}_out", f"fin_{tag}_in"))


def ventral(part):
    le = line((-1.75, 14.2), (-1.7, 13.98), (-1.28, 13.5), (-1.05, 13.4))
    te = line((-1.75, 14.5), (-1.7, 14.75), (-1.32, 16.6), (-1.05, 16.75))
    sections = [(h, le(h), te(h), 0.03, chord_points(6), (le(h), te(h))) for h in (-1.75, -1.7, -1.5, -1.3, -1.05)]
    # outer side is +y, so the sections run upwards like the fins
    surface(part, sections, lambda x, h, d: at(x, 1.50 - (h + 1.05) * 0.12 + d, h), ("ventral", "ventral"))


def blade(part, x, base, height, length):
    sections = [(h, x + 0.55 * h, x + length + 0.25 * h, 0.09, chord_points(4), (x + 0.55 * h, x + length + 0.25 * h)) for h in (-0.05, height * 0.9, height)]
    surface(part, sections, lambda px, h, d: at(px, d, base + h), ("blade", "blade"))


# ------------------------------------------------------------------------------------ hidden faces

def in_hull(p):
    x, y, h = HINGE_X - p.y, abs(p.x) + 0.03, p.z
    if not 0.5 < x < 13.7 or y >= HULL_W(x):
        return False
    up = h > HULL_MID(x)
    n = HULL_NU(x) if up else HULL_NL(x)
    half = (HULL_TOP(x) - HULL_MID(x) if up else HULL_MID(x) - HULL_LOW(x)) - 0.03
    return half > 0 and (y / HULL_W(x)) ** n + (abs(h - HULL_MID(x)) / half) ** n < 1


def in_deck(p):
    x, y, h = HINGE_X - p.y, abs(p.x), p.z
    if not 6.3 < x < 18.7 or y > DECK_W(x) - DECK_BORDER(x) - 0.02:
        return False
    up, down = deck_section(x, 1)
    top = np.interp(y, [q.x for q in reversed(up)], [q.z for q in reversed(up)])
    low = np.interp(y, [q.x for q in reversed(down)], [q.z for q in reversed(down)])
    return low + 0.03 < h < top - 0.03


def in_engine(p):
    x, h = HINGE_X - p.y, p.z
    key = x
    for _ in range(12):                                     # undo the rake of the intake
        top, low = NAC_TOP(key), NAC_LOW(key)
        key = x + NAC_RAKE(key) * min(max((h - low) / (top - low), 0), 1)
    if not 8.75 < key < 17.3:
        return False
    top, low, n = NAC_TOP(key) - 0.03, NAC_LOW(key) + 0.03, NAC_N(key)
    c, b = (top + low) / 2, (top - low) / 2
    y = abs(p.x) - NAC_Y(key) + NAC_CANT(key) * (h - c) / 1.05
    return (abs(y) / (NAC_A(key) - 0.03)) ** n + (abs(h - c) / b) ** n < 1


def buried(chart_id):
    name = next(k for k, v in CHARTS.items() if v == chart_id)
    return {"hull": (in_deck,), "canopy": (in_hull, in_deck), "deck_top": (in_hull, in_engine), "deck_low": (in_hull, in_engine), "nacelle": (in_deck, in_hull),
            "ventral": (in_engine,)}.get(name, (in_deck, in_engine) if name.startswith("fin") else ())


# ------------------------------------------------------------------------------------- assembly

def empty(name, position, parent, collection):
    e = bpy.data.objects.new(name, None)
    e.empty_display_size = 0.3
    collection.objects.link(e)
    e.parent = parent
    e.location = position - (parent.location if parent.name != "body" else Vector())
    return e


def build():
    scene = bpy.context.scene
    cols = {}
    for name in ("airframe", "moving_parts", "anchors"):
        cols[name] = bpy.data.collections.new(name)
        scene.collection.children.link(cols[name])
    fixed, moving, anchors = cols["airframe"], cols["moving_parts"], cols["anchors"]

    p = Part()
    hull(p); canopy(p); deck(p); blade(p, 8.6, 0.78, 0.16, 0.24)
    centre = p.finish("body", fixed, buried=buried)
    p = Part(); nacelle(p); nozzle(p); ventral(p); engine_r = p.finish("engine_r", fixed, buried=buried)
    p = Part(); fin(p, "r"); fin_r = p.finish("fin_r", fixed, buried=buried)
    p = Part(); fin(p, "l"); fin_l = p.finish("fin_l_source", fixed, buried=buried)
    mirrored = [mirror(engine_r, "engine_l", fixed), mirror(fin_l, "fin_l", fixed)]
    bpy.data.objects.remove(fin_l)

    hinge = at(HINGE_X, HINGE_Y, 0.24)
    p = Part(); wing(p); wing_r = p.finish("wing_r", moving, hinge)
    p = Part(); stab(p); stab_r = p.finish("stab_r", moving, at(*STAB_PIVOT))
    rudder_foot = fin_place()(HINGE(RUDDER_LOW), RUDDER_LOW, 0)
    rudder_axis = fin_place()(HINGE(RUDDER_TOP), RUDDER_TOP, 0) - rudder_foot
    p = Part(); rudder(p, "r"); rudder_r = p.finish("rudder_r", moving, rudder_foot, axis=rudder_axis)
    p = Part(); rudder(p, "l"); tmp = p.finish("rudder_l_source", moving, rudder_foot, axis=rudder_axis)
    parts = [wing_r, stab_r, rudder_r, mirror(wing_r, "wing_l", moving), mirror(stab_r, "stab_l", moving), mirror(tmp, "rudder_l", moving)]
    bpy.data.objects.remove(tmp)

    bpy.ops.object.select_all(action="DESELECT")
    for o in (centre, engine_r, fin_r, *mirrored):
        o.select_set(True)
    bpy.context.view_layer.objects.active = centre
    bpy.ops.object.join()
    for o in parts:
        o.parent = centre
    for side, s in (("r", 1), ("l", -1)):
        wing_obj = bpy.data.objects[f"wing_{side}"]
        empty(f"anchor_nozzle_{side}", at(NOZZLE_X, s * NOZZLE_Y, NOZZLE_H), centre, anchors)
        empty(f"anchor_light_fin_{side}", at(18.6, s * (FIN_ROOT_Y + 2.56 * math.tan(FIN_CANT)), 2.86), centre, anchors)
        empty(f"anchor_wingtip_{side}", at(14.1, s * 9.77, 0.25), wing_obj, anchors)
    empty("anchor_light_spine", at(11.4, 0, 0.62), centre, anchors)
    return centre, parts


# ------------------------------------------------------------------------------------------ UV map

SIZE = 2048
DENSITY = {"duct": 0.35, "nozzle_in": 0.7, "deck_low": 0.8, "wing_low": 0.8, "stab_low": 0.8, "ventral": 0.8}
# Left and right share their texture, only the fins with the numbers have their own.
MOVING_CHARTS = ("wing_", "stab_")


def pack(objects):
    """Packs all charts into one square. Returns the triangles of one side for painting."""
    names = {v: k for k, v in CHARTS.items()}
    for o in objects:                                       # charts in metres -> relative density
        ids = o.data.attributes["chart"].data
        uv = o.data.uv_layers.active.data
        for f in o.data.polygons:
            d = DENSITY.get(names[ids[f.index].value], 1)
            for i in f.loop_indices:
                uv[i].uv = uv[i].uv * d
    bm = bmesh.new()
    layer, tag = bm.loops.layers.uv.new("UVMap"), bm.faces.layers.int.new("chart")
    for o in objects:
        ids, uv = o.data.attributes["chart"].data, o.data.uv_layers.active.data
        for f in o.data.polygons:
            name = names[ids[f.index].value]
            if (o.matrix_world @ f.center).x < 0 and not name.startswith("fin_l"):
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
    lost = 0
    for o in objects:
        ids, uv = o.data.attributes["chart"].data, o.data.uv_layers.active.data
        for f in o.data.polygons:
            for i in f.loop_indices:
                key = (ids[f.index].value, round(uv[i].uv.x, 3), round(uv[i].uv.y, 3))
                if key not in after:                        # corner of a face that is flat in the chart
                    lost += 1
                    key = min((k for k in after if k[0] == key[0]), key=lambda k: abs(k[1] - key[1]) + abs(k[2] - key[2]))
                uv[i].uv = after[key]
    print("UV corners snapped:", lost)


def rasterise(objects):
    """Position, normal and chart for every texel."""
    pos, nor, ids = np.zeros((SIZE, SIZE, 3), np.float32), np.zeros((SIZE, SIZE, 3), np.float32), np.zeros((SIZE, SIZE), np.int16)
    names = {v: k for k, v in CHARTS.items()}
    area_m = area_px = 0
    for o in objects:
        m = o.data
        m.calc_loop_triangles()
        tags, uv = m.attributes["chart"].data, m.uv_layers.active.data
        normals = m.corner_normals
        for t in m.loop_triangles:
            c = tags[t.polygon_index].value
            world = [o.matrix_world @ m.vertices[v].co for v in t.vertices]
            if sum(p.x for p in world) < 0 and not names[c].startswith("fin_l"):
                continue
            q = np.array([uv[i].uv for i in t.loops]) * SIZE - 0.5
            det = (q[1, 0] - q[0, 0]) * (q[2, 1] - q[0, 1]) - (q[2, 0] - q[0, 0]) * (q[1, 1] - q[0, 1])
            if abs(det) < 1e-6:
                continue
            area_m += t.area * DENSITY.get(names[c], 1) ** 2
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
            w = np.stack((b0[hit], b1[hit], b2[hit]), 1)
            pos[gy[hit], gx[hit]] = w @ np.array([(HINGE_X - p.y, abs(p.x), p.z) for p in world])
            n = np.array([o.matrix_world.to_3x3() @ Vector(normals[i].vector) for i in t.loops])
            nor[gy[hit], gx[hit]] = w @ np.stack((-n[:, 1], np.sign(sum(p.x for p in world)) * n[:, 0], n[:, 2]), 1)
            ids[gy[hit], gx[hit]] = c
    print(f"texel density {math.sqrt(area_px / area_m):.0f} px/m, covered {np.count_nonzero(ids) / SIZE ** 2:.0%}")
    return pos, nor, ids, math.sqrt(area_px / area_m)


# --------------------------------------------------------------------------------------- painting

HULL, SLATE, ORANGE, LIGHT, GLASS, METAL, SOOT = "9A9FA1", "2A3038", "F97316", "E9E6DD", "10161C", "5A5652", "14171A"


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


SLAT = [(11.13, 3.45), (12.98, 8.85), (12.66, 8.93)]
FLAP = [(12.62, 2.2), (13.66, 8.72), (14.05, 8.75)]
# Panel lines per chart: plane ("xy" from above, "xh" from the side) and polylines, taken from the drawing
LINES = {
    "deck_top": ("xy", [[(6.9, 1.68), (10.5, 1.52)], box(11.3, 0.92, 13.8, 2.03), [(13.4, 0), (13.4, 0.42)], [(11.3, 0.42), (12.7, 0.42), (13.3, 0.62), (13.8, 1.0)], [(15.45, 0.66), (15.45, 2.1)],
                        [(13.4, 0.11), (16.7, 0.11)], [(13.4, 0.42), (16.7, 0.42), (16.7, 0)], [(16.75, 0.5), (17.2, 0.36), (17.2, 0)], [(17.62, 0.3), (17.62, 0)],
                        [(17.62, 0.3), (17.95, 0.62)], [(7.35, 1.72), (10.35, 2.92)], [(9.0, 0.75), (9.0, 2.35)], [(10.35, 1.55), (10.35, 2.92)], box(9.72, 0.86, 10.32, 1.4),
                        [(10.12, 0.86), (10.12, 1.4)], [(7.6, 0.8), (7.6, 1.68)]]),
    "deck_low": ("xy", [[(9.8, 0.7), (9.8, 0)], [(11.2, 0.75), (11.2, 0)], [(12.6, 0.75), (12.6, 0)], [(14.2, 0.8), (14.2, 0)], [(15.8, 0.8), (15.8, 0)],
                        [(9.8, 0.35), (16.7, 0.35)], [(16.9, 0.8), (16.9, 0)], [(8.2, 2.1), (10.4, 2.95)], [(10.4, 2.1), (10.4, 2.95)]]),
    "wing_top": ("xy", [SLAT, [(11.87, 5.58), (11.55, 5.7)], FLAP, [(12.38, 2.6), (13.03, 6.02), (13.4, 8.32), (13.6, 8.32)], [(12.5, 3.42), (13.72, 3.27)],
                        [(13.03, 6.02), (13.95, 5.95)], [(12.7, 4.3), (12.95, 4.26)], [(12.86, 5.15), (13.1, 5.12)], [(13.2, 7.1), (13.42, 7.07)], [(11.5, 3.3), (12.6, 8.6)],
                        [(12.0, 6.6), (13.1, 6.45)]]),
    "wing_low": ("xy", [SLAT, [(11.87, 5.58), (11.55, 5.7)], FLAP, [(12.5, 3.42), (13.72, 3.27)], [(13.03, 6.02), (13.95, 5.95)], [(11.6, 4.5), (12.8, 4.4)], [(12.2, 7.2), (13.35, 7.1)]]),
    "stab_top": ("xy", [[(15.25, 2.0), (17.72, 4.42), (17.86, 4.72)], [(16.2, 2.0), (17.0, 3.1), (18.65, 3.35)], [(17.4, 2.0), (18.0, 3.2)]]),
    "stab_low": ("xy", [[(15.25, 2.0), (17.72, 4.42), (17.86, 4.72)], [(16.2, 2.0), (17.0, 3.1), (18.65, 3.35)]]),
    "fin": ("xh", [[(15.5, 0.45), (17.78, 2.62), (18.8, 2.62)], [(16.2, 0.58), (17.45, 2.0), (18.0, 2.0)], [(16.6, 0.58), (16.6, 1.02)], [(17.35, 1.4), (18.4, 1.4)]]),
    "hull": ("xh", [box(4.62, -0.8, 5.2, -0.22), box(4.18, -0.2, 4.34, -0.08), box(5.35, -0.24, 5.62, -0.1), box(2.6, -0.62, 3.6, -0.18), [(2.1, 0.02), (7.8, 0.3)], [(5.2, -0.55), (8.4, -0.5)],
                    box(6.3, -0.42, 7.1, -0.02)]),
    "nacelle": ("xh", [box(12.95, -1.02, 13.6, -0.5), [(9.05, -0.4), (12.3, -0.36), (16.7, -0.42)], box(10.2, -0.95, 11.6, -0.5), box(14.1, -1.0, 15.2, -0.55)]),
}
RINGS = {"hull": (2.1, 2.95, 4.05, 5.9, 7.3, 8.4, 9.6), "canopy": (7.42, 8.6), "nacelle": (9.05, 11.0, 12.3, 13.8, 15.45, 16.7, 17.2)}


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


def paint(pos, nor, ids, density, ao):
    names = {k: v for k, v in CHARTS.items()}
    color = np.zeros((SIZE, SIZE, 3), np.float32) + rgb(HULL)
    rough, metal = np.full((SIZE, SIZE), 0.5, np.float32), np.zeros((SIZE, SIZE), np.float32)
    height, dirt = np.zeros((SIZE, SIZE), np.float32), np.zeros((SIZE, SIZE), np.float32)
    x, y, h = pos[..., 0], pos[..., 1], pos[..., 2]
    px = 1 / density
    soft = lambda d: np.clip(d / px + 0.5, 0, 1)                                 # one-pixel edge, 1 where d > 0

    def fill(mask, amount, code, r=None, m=None):
        k = amount[mask] if isinstance(amount, np.ndarray) else np.full(np.count_nonzero(mask), amount, np.float32)
        color[mask] = color[mask] * (1 - k[:, None]) + rgb(code) * k[:, None]
        if r is not None:
            rough[mask] = rough[mask] * (1 - k) + r * k
        if m is not None:
            metal[mask] = metal[mask] * (1 - k) + m * k

    def groove(mask, d, width=0.007, depth=0.004, shade=0.42):
        g = np.exp(-(d / max(width, px * 0.75)) ** 2)
        height[mask] -= depth * g
        dirt[mask] = np.maximum(dirt[mask], shade * g)

    on = lambda *keys: np.isin(ids, [v for k, v in names.items() if k.startswith(keys)])

    # large tone differences between panels and general wear, before the colour areas
    tone = 0.022 * noise(x * 0.9, y * 0.9 + h * 0.7, 1) + 0.014 * noise(x * 3.1, y * 3.1 + h * 2.3, 2)
    streak = noise(x * 0.45, (y + h * 0.8) * 9, 3) * 0.018

    m = on("hull")
    fill(m, soft(2.1 - x), SLATE, 0.45)
    # canopy: glass with frames
    m = on("canopy")
    foot = np.interp(x[m], np.linspace(2.8, 10.4, 200), [hull_height(q, CANOPY_W(q)) for q in np.linspace(2.8, 10.4, 200)])
    up = h[m] - foot
    cx, cy = x[m], y[m]
    frame = np.minimum.reduce([up - 0.045, np.abs(cx - 3.98 - 0.12 * up) - 0.04, np.abs(cx - 5.52) - 0.022, 7.33 - cx, np.where(cx < 3.98, np.abs(cy - 0.215 - 0.06 * (cx - 3)) - 0.018, 9)])
    glass = np.zeros(ids.shape, np.float32)
    glass[m] = soft(frame)
    fill(m, glass, GLASS, 0.09)
    edge = np.zeros(ids.shape, np.float32) + 9
    edge[m] = np.abs(frame)
    # wing tips, stabilator tips, fins
    m = on("wing_")
    fill(m, soft(y - 8.62), ORANGE)
    m = on("stab_")
    fill(m, soft(y - 4.0), SLATE)
    number, cell = text_mask("14", 0.95)
    for name, facing in (("fin_r_out", 1), ("fin_l_in", 1), ("fin_r_in", -1), ("fin_l_out", -1)):
        m = on(name)
        fill(m, soft(h - 0.58), SLATE)
        fill(m, soft(h - 2.46), ORANGE)
        # facing 1: the viewer stands right of the aircraft, so reading direction is forward (-x)
        i = np.clip(((16.99 - x[m]) * facing) / cell + number.shape[1] / 2, 0, number.shape[1] - 1).astype(int)
        j = np.clip((h[m] - 1.41) / cell + number.shape[0] / 2, 0, number.shape[0] - 1).astype(int)
        k = np.zeros(ids.shape, np.float32)
        smooth = number
        for axis in (0, 1):                                                       # blur to the texel size
            smooth = sum(np.roll(smooth, o, axis) for o in (-2, -1, 0, 1, 2)) / 5
        k[m] = smooth[j, i]
        fill(m, k, LIGHT)
    # engine parts
    m = on("nacelle")
    fill(m, 0.55 * np.clip((x - 16.75) / 0.65, 0, 1) ** 1.3, METAL, 0.42, 0.7)
    m = on("duct")
    depth = np.clip((x - 6.4 - np.clip(-h + 0.09, 0, 1.1) * 2.2) / 1.3, 0, 1) ** 0.7
    fill(m, depth, SOOT, 0.9)
    m = on("nozzle")
    fill(m, 1.0, METAL, 0.42, 0.75)
    fill(m, 0.45 * np.clip((x - 17.7) / 0.6, 0, 1), "3A3634", 0.5, 0.7)
    m = on("nozzle_in", "burner")
    fill(m, 1.0, "4A443F", 0.7, 0.3)
    fill(m & on("nozzle_in"), 0.7 * np.clip((18.0 - x) / 0.8, 0, 1), "1E1B1A", 0.8, 0.2)
    m = on("burner")
    ring = np.abs(np.hypot(y - 1.4, h - NOZZLE_H) - 0.24)
    fill(m, np.clip(1 - ring / 0.05, 0, 1) * 0.6, METAL, 0.5, 0.6)
    m = on("deck_top")                                                            # bleed air door behind the intake
    slot = np.minimum(np.minimum(x - 9.74, 10.30 - x), np.minimum(y - 0.88, 1.38 - y))
    bars = np.minimum.reduce([np.abs(x - q) for q in (9.83, 9.92, 10.01)])
    fill(m, soft(slot) * np.where(x > 10.12, 0.95, 0.1 + 0.6 * soft(0.016 - bars)).astype(np.float32), SOOT, 0.8)
    fill(on("tail_end"), 1.0, METAL, 0.5, 0.6)
    # bare metal along the front edges
    fronts = {"wing_": ("xy", [(WING_LE(q), q) for q in np.linspace(3.2, 9.77, 40)]), "stab_": ("xy", [(STAB_LE(q), q) for q in np.linspace(1.98, 4.98, 30)]),
              "fin_": ("xh", [(FIN_LE(q), q) for q in np.linspace(0.3, 2.82, 30)]), "deck_": ("xy", [(q, DECK_W(q)) for q in np.linspace(6.9, 10.6, 30)])}
    for name, (plane, pts) in fronts.items():
        m = on(name)
        k = np.zeros(ids.shape, np.float32)
        k[m] = 0.55 * soft(0.045 - segments(x[m], (y if plane == "xy" else h)[m], pts))
        fill(m, k, "6E7072", 0.36, 0.45)
    # single plates in slightly different shades
    for name, x0, y0, x1, y1, t in (("deck_top", 11.3, 0.92, 13.8, 2.03, -0.05), ("deck_top", 6.0, 1.68, 10.35, 3.3, -0.025), ("deck_top", 13.4, 0, 16.7, 0.42, -0.04),
                                    ("deck_top", 7.6, 0.7, 9.0, 1.6, 0.025)):
        m = on(name)
        color[m] *= 1 + t * (soft(np.minimum(np.minimum(x - x0, x1 - x), np.minimum(y - y0, y1 - y)))[m])[:, None]

    for name, (plane, lines) in LINES.items():
        m = on(name)
        if plane == "xh" and name != "fin":
            m &= np.abs(nor[..., 1]) > 0.45                                       # only where the side is seen
        other = y if plane == "xy" else h
        for pts in lines:
            groove(m, segments(x[m], other[m], pts))
    for name, rings in RINGS.items():
        m = on(name)
        for q in rings:
            groove(m, np.abs(x[m] - q), 0.009 if q == 2.1 else 0.007)
    m = on("nacelle")
    groove(m & (h < -0.6), np.abs(y - 1.45)[m & (h < -0.6)])

    # wear: darker towards the engines and along the air flow, only on painted surfaces
    painted = (metal < 0.3) & ~on("duct", "burner", "nozzle") & (glass < 0.5)
    aft = np.clip((x - 12.5) / 6, 0, 1)
    wear = tone + streak * (0.6 + aft) - 0.03 * aft * on("nacelle", "deck_low")
    color *= 1 + np.where(painted, wear, 0)[..., None]
    rough += np.where(painted, 0.05 * noise(x * 2.3, y * 2.3 + h * 1.9, 5), 0)
    color *= (1 - dirt)[..., None]
    color *= np.where(on("nozzle_in", "burner"), 0.8 + 0.2 * ao, 0.55 + 0.45 * ao)[..., None]                                        # contact shadows also in direct light
    gy, gx = np.gradient(height * density)
    inside = ids > 0
    for axis in (0, 1):
        for step in (-1, 1):
            inside &= np.roll(ids, step, axis) == ids                             # no slope across chart borders
    inside &= glass < 0.01                                                        # smooth glass
    n = np.stack((np.where(inside, -gx, 0) * 1.5, np.where(inside, -gy, 0) * 1.5, np.ones_like(gx)), 2)
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    return np.clip(color, 0, 1), np.stack((ao, np.clip(rough, 0.05, 1), np.clip(metal, 0, 1)), 2), n * 0.5 + 0.5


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
    a = np.empty(size * size * 4, np.float32)
    img.pixels.foreach_get(a)
    a = a.reshape(size, size, 4)[..., 0]
    for axis in (0, 1):                                                           # remove the sampling noise
        a = (np.roll(a, 1, axis) + 2 * a + np.roll(a, -1, axis)) / 4
    body.data.materials.clear()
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


def texture(body, parts):
    objects = [body, *parts]
    pack(objects)
    ao = bake_shadows(body, parts)
    pos, nor, ids, density = rasterise(objects)
    moving = np.isin(ids, [v for k, v in CHARTS.items() if k.startswith(MOVING_CHARTS)])
    ao = np.where(moving | (ids == 0), 1, ao).astype(np.float32)
    images = spread(list(paint(pos, nor, ids, density, ao)), ids > 0)
    files = [save_image(n, d, os.path.join(OUT, n + e), c) for n, d, e, c in
             (("f14_basecolor", images[0], ".jpg", True), ("f14_orm", images[1], ".jpg", False), ("f14_normal", images[2], ".png", False))]
    mats = [material("f14_hull", *files), material("f14_nozzle", *files)]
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


def export(path):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_yup=True, export_apply=True, export_animations=False,
                              export_cameras=False, export_lights=False, export_tangents=True, export_image_format="AUTO", export_extras=False)
    share_textures(path)


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.preferences.filepaths.save_version = 0                            # no .blend1 beside the file
    body, parts = build()
    bpy.context.view_layer.update()
    if "--geometry-only" in ARGS:
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, "blockout.blend"))
    else:
        texture(body, parts)
        bpy.ops.wm.save_as_mainfile(filepath=os.path.join(OUT, "f14.blend"), compress=True)
        bpy.ops.file.make_paths_relative()
        bpy.ops.wm.save_mainfile(compress=True)
        export(os.path.join(OUT, "f14.glb"))
    total = 0
    for o in (body, *parts):
        o.data.calc_loop_triangles()
        total += len(o.data.loop_triangles)
        print("MESH", o.name, len(o.data.loop_triangles))
    print("TOTAL", total)


if __name__ == "__main__":
    main()
