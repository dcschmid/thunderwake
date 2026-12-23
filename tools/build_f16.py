"""Builds the F-16 model of Sprint 03.3. Not needed to build or run the game.

    blender -b --factory-startup -P tools/build_f16.py -- [out_dir] [--geometry-only]

Writes f16.blend, f16.glb and the textures to `out_dir` (default: art/aircraft/f16).
Helpers shared with the F-14 are in aircraft_kit.py. The shape comes from outlines measured in a
CC0 drawing, see docs/aircraft/references.md.

Design coordinates, in metres: x = behind the probe tip of the drawing, y = right of the centre line,
h = above the wing. The model origin lies at the reference centre of gravity.
"""
import math
import os
import sys

import numpy as np

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from aircraft_kit import (CHARTS, SUNLIT, Canvas, Part, Vector, arc, at, blade, box, chart, chord_points, curve, empty, join, line, mirror, noise,
                          quarter, run, surface)

ORIGIN = 8.6
STAB_PIVOT = (13.35, 1.04, -0.02)


def halves(part, name, rows, uvs, flip=False):
    """A shape on the centre line: the right half and its mirror image, with one shared texture."""
    for side in (1, -1):
        part.grid([[Vector((side * p.x, p.y, p.z)) for p in row] for row in rows], chart(name), uvs, flip=flip == (side > 0))


def unrolled(rows, us, centre=None):
    """UVs along the length and around the section; v = 0 at point `centre` or at the first point."""
    uvs = []
    for row, u in zip(rows, us):
        s = arc(row)
        uvs.append([(u, v - (s[centre] if centre else 0)) for v in s])
    return uvs


# ------------------------------------------------------------------------------- blended body

# One body from the probe to the engine, including the strakes. Sections go from the outer edge to the
# centre line and are a mix of an ellipse (nose), a bell (strakes, wing root) and a shelf (engine).
BODY_W = curve((-0.12, 0.008), (0.38, 0.03), (0.47, 0.05), (0.7, 0.14), (1, 0.26), (1.35, 0.36), (1.7, 0.44), (2.2, 0.51), (2.7, 0.555), (2.95, 0.62), (3.4, 0.70), (4.4, 0.78), (5, 0.88),
               (5.7, 1.06), (6.2, 1.20), (6.7, 1.32), (7.03, 1.35), (7.3, 1.33), (8.5, 1.30), (9.1, 1.25), (9.5, 1.15), (9.86, 1.04), (13, 1.04))
BODY_TOP = curve((-0.12, -0.242), (0.38, -0.215), (0.47, -0.19), (0.8, -0.05), (1.3, 0.15), (2, 0.36), (2.7, 0.51), (3.3, 0.62), (4.1, 0.80), (4.8, 0.93), (5.6, 0.97), (6.2, 0.91), (7.2, 0.80), (8, 0.765),
                 (9.2, 0.76), (12.3, 0.76), (13, 0.70))
BODY_LOW = curve((-0.12, -0.258), (0.38, -0.27), (0.6, -0.305), (1, -0.365), (1.6, -0.40), (2.2, -0.39), (3.2, -0.335), (5.2, -0.335), (6, -0.30), (7.3, -0.30), (8, -0.45), (11.8, -0.58), (12.4, -0.65), (13, -0.66))
BODY_MID = curve((-0.12, -0.25), (0.47, -0.245), (1, -0.18), (2, -0.07), (2.9, -0.02), (5, 0.0), (7, 0.02), (9.9, 0.02), (13, 0.02))
BODY_RIM = curve((-0.12, 0), (2.9, 0.0), (4, 0.015), (8.6, 0.025), (9.8, 0.07), (11, 0.09), (13, 0.09))        # half thickness of the outer edge
MIX_TOP = curve((-0.12, 0), (3, 0), (3.6, 0.05), (4.1, 0.18), (4.8, 0.40), (5.2, 0.52), (5.7, 0.82), (6.2, 1), (13, 1))
MIX_LOW = curve((-0.12, 0), (2.9, 0), (4.4, 0.5), (5.5, 1), (13, 1))
MIX_ENGINE = curve((-0.12, 0), (10.2, 0), (12.2, 1), (13, 1))
STEPS = 16


def profile(*points):
    """Section given as (sideways, upwards) pairs at equal steps from the edge to the centre line."""
    ts = [i / (len(points) - 1) for i in range(len(points))]
    us, vs = (curve(*zip(ts, c)) for c in zip(*points))
    return [(us(i / STEPS), vs(i / STEPS)) for i in range(STEPS + 1)]


ELLIPSE = [quarter(i / STEPS, 2) for i in range(STEPS + 1)]
BELL = profile((1, 0), (0.87, 0.12), (0.74, 0.215), (0.61, 0.32), (0.50, 0.44), (0.40, 0.58), (0.29, 0.76), (0.155, 0.93), (0, 1))
CUT = profile((1, 0.07), (0.87, 0.18), (0.74, 0.27), (0.62, 0.39), (0.50, 0.54), (0.385, 0.71), (0.27, 0.86), (0.14, 0.965), (0, 1))   # the bell behind the wing, cut off at the side
SHELF = profile((1, 0), (0.86, 0.03), (0.74, 0.055), (0.65, 0.11), (0.585, 0.31), (0.48, 0.585), (0.34, 0.80), (0.175, 0.945), (0, 1))


def body_section(x):
    """Upper and lower half section on the right side, from the outer edge to the centre line."""
    w, mid, rim, engine = BODY_W(x), BODY_MID(x), BODY_RIM(x), MIX_ENGINE(x)
    cut = min(max((1.30 - w) / 0.26, 0), 1) if x > 8.4 else 0
    halves_ = []
    for end, mix, sign in ((BODY_TOP(x), MIX_TOP(x), 1), (BODY_LOW(x), MIX_LOW(x), -1)):
        start = mid + sign * rim
        row = [at(x, w, mid)]
        for e, b, k, s in zip(ELLIPSE, BELL, CUT, SHELF):
            u, v = (e[i] * (1 - mix) + ((b[i] * (1 - cut) + k[i] * cut) * (1 - engine) + s[i] * engine) * mix for i in (0, 1))
            row.append(at(x, u * w, start + v * (end - start)))
        halves_.append(row)
    return halves_


def body_height(x, y):
    """Height of the upper surface at sideways position y."""
    up = body_section(x)[0]
    return float(np.interp(y, [p.x for p in reversed(up)], [p.z for p in reversed(up)]))


def body(part):
    xs = [-0.12, 0.1, 0.38, 0.44, 0.5, 0.6, 0.72, 0.86, 1.02, 1.2, 1.4, 1.62, 1.86, 2.1, 2.35, 2.6, 2.8, 2.95, 3.15, 3.4, 3.7, 4.0, 4.3, 4.6, 4.9, 5.2, 5.5, 5.8, 6.1, 6.4, 6.7,
          6.95, 7.2, 7.6, 8.1, 8.5, 8.8, 9.1, 9.3, 9.5, 9.7, 9.86, 10.1, 10.5, 11, 11.5, 12, 12.5, 13]
    ups, lows = zip(*(body_section(x) for x in xs))
    halves(part, "hull", ups, unrolled(ups, xs), flip=True)
    halves(part, "belly", lows, unrolled(lows, xs))
    for row, flip in ((ups[-1], True), (lows[-1], False)):                       # rear wall around the engine
        ring = [at(13, 0.6 * d.x, 0.02 + 0.6 * d.y) for d in (Vector((p.x, p.z - 0.02)).normalized() for p in row)]
        halves(part, "wall", [row, ring], [[(p.x, p.z) for p in q] for q in (row, ring)], flip=flip)


CANOPY_W = curve((2.70, 0.02), (2.76, 0.13), (2.9, 0.24), (3.1, 0.325), (3.3, 0.375), (3.7, 0.425), (4.1, 0.44), (4.6, 0.405), (5, 0.335), (5.5, 0.23), (5.9, 0.125), (6.2, 0.02))
CANOPY_TOP = curve((2.70, 0.52), (2.8, 0.595), (3, 0.75), (3.4, 0.98), (3.7, 1.09), (4, 1.165), (4.4, 1.20), (4.9, 1.17), (5.6, 1.05), (6.2, 0.915))


def canopy(part):
    xs = [2.70, 2.73, 2.78, 2.85, 2.94, 3.05, 3.18, 3.33, 3.5, 3.7, 3.9, 4.1, 4.3, 4.5, 4.7, 4.9, 5.1, 5.3, 5.5, 5.7, 5.9, 6.05, 6.2]
    rows = []
    for x in xs:
        w, top = CANOPY_W(x), CANOPY_TOP(x)
        foot = min(body_height(x, w), top)
        rows.append([at(x, w, foot - 0.07)] + [at(x, a * w, foot + b * (top - foot)) for a, b in (quarter(i / 14, 2.15) for i in range(15))])
    halves(part, "canopy", rows, unrolled(rows, xs, centre=-1), flip=True)


# --------------------------------------------------------------------- intake and lower fuselage

# x is the position of the lower lip; the upper lip reaches 0.25 m further forward
TRUNK_A = curve((4.52, 0.71), (4.62, 0.75), (5.2, 0.765), (7, 0.765), (9, 0.75), (11, 0.71), (12.2, 0.64), (12.8, 0.55))
TRUNK_TOP = curve((4.52, -0.25), (5.2, -0.20), (5.9, -0.05), (6.6, 0.0), (12.8, 0.05))
TRUNK_LOW = curve((4.52, -0.80), (4.62, -0.87), (4.85, -0.905), (5.7, -0.94), (7.5, -0.87), (10.5, -0.82), (11.8, -0.76), (12.4, -0.69), (12.8, -0.58))
TRUNK_MID = curve((4.52, -0.43), (7, -0.32), (12.8, -0.1))
TRUNK_N = curve((4.52, 2.6), (7, 2.35), (11, 2.2), (12.8, 2.0))
TRUNK_SAG = curve((4.52, 0.13), (5.0, 0.12), (6.2, 0), (12.8, 0))                # the upper lip follows the round belly
TRUNK_RAKE = curve((4.52, 0.25), (4.8, 0.2), (5.6, 0), (12.8, 0))


def trunk_ring(x, n=26, shrink=0.0, push=0.0):
    """Half ring on the right side from the upper to the lower centre line."""
    a, mid, exp = TRUNK_A(x) - shrink, TRUNK_MID(x), TRUNK_N(x)
    top, low = TRUNK_TOP(x) - shrink, TRUNK_LOW(x) + shrink
    if shrink > 0.06:                                                            # the duct must stay below the fuselage
        top = min(top, BODY_LOW(x) - 0.05 + TRUNK_SAG(x))
        mid = min(mid, (top + low) / 2)
    pts = []
    for i in range(n + 1):
        ang = math.pi * (0.5 - i / n)
        y = a * max(math.cos(ang), 0) ** (2 / exp)
        s = math.copysign(abs(math.sin(ang)) ** (2 / exp), ang)
        h = mid + s * (top - mid if s > 0 else mid - low)
        lip = min(max((h + 0.52) / 0.24, 0), 1)
        if s > 0:
            h -= TRUNK_SAG(x) * max(1 - (y / 0.58) ** 2, 0) * s
        pts.append(at(x + push - TRUNK_RAKE(x) * lip * lip * (3 - 2 * lip), y, h))
    return pts


def around(rows):
    """UVs of the raked rings: length along the aircraft, v = 0 on the lower centre line."""
    return [[(ORIGIN - p.y, v - s[-1]) for p, v in zip(row, s)] for row, s in ((row, arc(row)) for row in rows)]


def trunk(part):
    xs = [4.52, 4.55, 4.62, 4.75, 4.95, 5.2, 5.6, 6.0, 6.5, 7.2, 8, 9, 10, 11, 11.8, 12.4, 12.8]
    rows = [trunk_ring(x) for x in xs]
    halves(part, "trunk", rows, around(rows), flip=False)
    rows = [trunk_ring(x, shrink=s, push=p) for x, s, p in
            ((4.52, 0, 0), (4.52, 0.02, -0.012), (4.52, 0.045, 0.01), (4.6, 0.07, 0.03), (4.9, 0.09, 0), (5.5, 0.11, 0), (6.3, 0.13, 0), (7.3, 0.13, 0))]
    halves(part, "duct", rows, around(rows), flip=True)
    end = rows[-1]
    halves(part, "duct", [end, [at(7.3, 0, -0.55)] * len(end)], [[(7.5 + p.x, p.z) for p in end], [(7.5, -0.55)] * len(end)], flip=True)


# ----------------------------------------------------------------------------------- engine

NOZZLE_X, NOZZLE_H = 14.48, 0.02


def engine(part):
    petals = 7                                                                    # per half

    def ring(x, r, groove=0.0):
        n = petals * 4
        return [at(x, max((r - (groove if i % 4 == 0 else 0)) * math.sin(math.pi * i / n), 0),
                   NOZZLE_H + (r - (groove if i % 4 == 0 else 0)) * math.cos(math.pi * i / n)) for i in range(n + 1)]

    def loft(name, spec, flip):
        rows = [ring(*s) for s in spec]
        u, us = spec[0][0], []
        for a, b in zip([spec[0], *spec], spec):                                  # running length, also across steps
            u += math.hypot(b[0] - a[0], b[1] - a[1])
            us.append(u)
        halves(part, name, rows, unrolled(rows, us, centre=petals * 2), flip=flip)
    loft("shroud", [(12.95, 0.64), (13.02, 0.655), (13.2, 0.64), (13.45, 0.607), (13.68, 0.567), (13.68, 0.53)], False)
    loft("nozzle", [(13.64, 0.548), (13.72, 0.548), (13.75, 0.542, 0.012), (14.0, 0.515, 0.016), (14.25, 0.478, 0.018), (14.48, 0.438, 0.018)], False)
    loft("nozzle_in", [(14.48, 0.438, 0.018), (14.48, 0.418, 0.01), (14.2, 0.432, 0.01), (13.8, 0.42), (13.3, 0.39), (13.0, 0.38)], False)
    rows = [ring(*s) for s in ((13.0, 0.38), (13.0, 0.30), (13.06, 0.28), (13.06, 0.19), (13.0, 0.17), (12.95, 0.06), (12.9, 0.004))]
    halves(part, "burner", rows, [[(p.x, p.z - NOZZLE_H) for p in r] for r in rows], flip=False)


def shelf(part):
    """Closed air brake beside the nozzle, right side."""
    rows = []
    for x, inner, outer, mid in ((12.95, 0.12, 0.065, 0.015), (13.02, 0.12, 0.065, 0.01), (13.4, 0.095, 0.06, -0.01), (13.9, 0.045, 0.035, -0.01), (14.17, 0.012, 0.012, -0.01)):
        y0, half = 0.60 if x < 13.1 else 0.655, (inner + outer) / 2 * 0.92
        rows.append([at(x, y, mid + b) for y, b in ((y0, inner), (0.8, half), (1.04, outer), (1.04, -outer), (0.8, -half), (y0, -inner))])
    s = [arc(r + r[:1]) for r in rows]
    part.grid(rows, chart("shelf"), [[(ORIGIN - r[0].y, v) for v in a] for r, a in zip(rows, s)], loop=True, flip=False)
    part.fan(rows[-1], chart("shelf"), [(14.3 + p.z, p.x) for p in rows[-1]], flip=True)


# ------------------------------------------------------------------------------------- surfaces

WING_LE = line((0.75, 7.25), (1.2, 7.1), (1.35, 7.03), (4.6, 9.66))
WING_TE = 10.81
FLAP = line((0.75, 9.9), (1.04, 9.9), (3.6, 10.34))
FLAP_IN, FLAP_OUT = 1.052, 3.588
WING_H = line((0.75, 0.047), (4.6, 0.025))
THICK = 0.04


def wing_place(x, y, d):
    return at(x, y, WING_H(y) + d)


def wing(part):
    front, rest = chord_points(12), chord_points(5)[1:]
    names = ("wing_top", "wing_low")
    inner = [(y, WING_LE(y), FLAP(y) - 0.012, THICK, front, (WING_LE(y), WING_TE)) for y in (0.75, 1.04, 1.2, 1.35, 1.8, 2.4, 3.0, 3.6)]
    surface(part, inner, wing_place, names, cap_end=False, turn=True)
    outer = []
    k = (FLAP(3.6) - 0.012 - WING_LE(3.6)) / (WING_TE - WING_LE(3.6))
    for y in (3.6, 4.1, 4.6, 4.64):
        x0 = WING_LE(min(y, 4.6))
        outer.append((y, x0, WING_TE, THICK, [c * k for c in front] + [k + (1 - k) * c for c in rest], (x0, WING_TE)))
    surface(part, outer, wing_place, names, turn=True)


def flaperon(part):
    sections = [(y, FLAP(y), WING_TE, THICK * 0.97, chord_points(7), (WING_LE(y), WING_TE)) for y in (FLAP_IN, 1.7, 2.3, 2.9, FLAP_OUT)]
    surface(part, sections, wing_place, ("wing_top", "wing_low"), turn=True)


def rod(part, name, y0, stations, n=12):
    """Rounded bar along the aircraft: (x, half width, height, half height) per station, right side."""
    def ring(x, w, h, b):
        pts = [quarter(4 * (i % (n // 4)) / n, 3) for i in range(n)]
        out = []
        for i, (c, s) in enumerate(pts):
            q = 4 * i // n
            a, d = [(c, s), (-s, c), (-c, -s), (s, -c)][q]
            out.append(at(x, y0 + a * w, h + d * b))
        return out
    rows = [ring(*s) for s in stations]
    part.grid(rows, chart(name), [[(s[0], v) for v in arc(r + r[:1])] for s, r in zip(stations, rows)], loop=True, flip=True)
    for r, s, flip in ((rows[0], stations[0], True), (rows[-1], stations[-1], False)):
        part.fan(r, chart(name), [(s[0] + (-0.2 if flip else 0.2) + p.x - y0, p.z) for p in r], flip=flip)


def rail(part):
    rod(part, "rail", 4.66, [(8.38, 0.008, -0.05, 0.006), (8.48, 0.03, -0.045, 0.035), (8.62, 0.045, -0.035, 0.058), (8.75, 0.05, -0.03, 0.055), (9.25, 0.065, -0.015, 0.045), (10.3, 0.065, 0.02, 0.04),
                             (10.92, 0.06, 0.045, 0.035), (11.02, 0.04, 0.05, 0.015)])


STAB_LE = line((1.05, 12.05), (2.74, 13.567), (2.8, 13.64))
STAB_TE = line((1.05, 14.48), (2.52, 14.48), (2.8, 14.26))


def stab(part):
    sections = [(y, STAB_LE(y), STAB_TE(y), 0.042, chord_points(10), (STAB_LE(y), STAB_TE(y))) for y in (1.05, 1.4, 1.8, 2.2, 2.52, 2.66, 2.74, 2.78, 2.8)]
    surface(part, sections, lambda x, y, d: at(x, y, STAB_PIVOT[2] - 0.155 * (y - 1.04) + d), ("stab_top", "stab_low"), turn=True)
    n = 12                                                                        # spindle into the fuselage
    rows = [[at(STAB_PIVOT[0] + 0.045 * math.cos(2 * math.pi * i / n), y, STAB_PIVOT[2] + 0.045 * math.sin(2 * math.pi * i / n)) for i in range(n)] for y in (0.9, 1.08)]
    part.grid(rows, chart("stab_low"), [[(13.35, 1.3)] * (n + 1)] * 2, loop=True)


FIN_LE = line((1.05, 11.17), (1.19, 11.33), (3.15, 13.55), (3.2, 13.61))
FIN_TE = line((1.05, 13.83), (1.19, 13.90), (3.15, 14.87))
HINGE = line((1.05, 12.93), (1.19, 13.03), (3.15, 14.38))
RUDDER_LOW, RUDDER_TOP = 1.205, 3.14


def fin_place(x, h, d):
    return at(x, d, h)


def fin(part):
    sections = [(h, FIN_LE(h), HINGE(h) - 0.012, 0.045, chord_points(10), (FIN_LE(h), FIN_TE(h))) for h in (1.05, 1.19, 1.6, 2.0, 2.4, 2.8, 3.15, 3.2)]   # 3.15: the hinge line ends there
    surface(part, sections, fin_place, ("fin_r", "fin_l"))


def rudder(part):
    sections = [(h, HINGE(h), FIN_TE(h), 0.0437, chord_points(6), (FIN_LE(h), FIN_TE(h))) for h in (RUDDER_LOW, 1.6, 2.0, 2.4, 2.8, RUDDER_TOP)]
    surface(part, sections, fin_place, ("fin_r", "fin_l"))


BASE_W = curve((9.15, 0.012), (9.6, 0.07), (10, 0.10), (11, 0.13), (12.5, 0.135), (13.4, 0.11), (13.9, 0.085))
BASE_TOP = line((9.15, 0.755), (11.33, 1.19), (13.9, 1.19))
BASE_LOW = line((9.15, 0.55), (12.9, 0.60), (13.03, 0.70), (13.9, 0.76))


def half_bar(part, name, spec):
    """Centred bar with rounded upper edges: (x, half width, lower side, upper side) per station."""
    rows = []
    for x, w, low, top in spec:
        r = min(w, (top - low) / 2) * 0.8
        rows.append([at(x, 0, top)] + [at(x, w - r + r * math.sin(a), top - r + r * math.cos(a)) for a in (0, math.pi / 6, math.pi / 3, math.pi / 2)]
                    + [at(x, w, low + r * 0.3), at(x, w - r * 0.3, low), at(x, 0, low)])
    halves(part, name, rows, unrolled(rows, [s[0] for s in spec]), flip=False)
    for row, flip, u in ((rows[0], True, spec[0][0] - 0.3), (rows[-1], False, spec[-1][0] + 0.3)):
        mid = [Vector((0, p.y, p.z)) for p in row]
        halves(part, name, [row, mid], [[(u + p.x, p.z) for p in q] for q in (row, mid)], flip=flip)


def fin_base(part):
    half_bar(part, "base", [(x, BASE_W(x), BASE_LOW(x), BASE_TOP(x)) for x in (9.15, 9.4, 9.7, 10.1, 10.6, 11, 11.33, 11.8, 12.4, 12.9, 13.03, 13.5, 13.9)])


def fin_cap(part):
    half_bar(part, "cap", [(13.55, 0.012, 3.145, 3.16), (13.65, 0.035, 3.145, 3.25), (13.76, 0.055, 3.145, 3.32), (14.0, 0.07, 3.145, 3.325), (14.8, 0.07, 3.145, 3.325), (14.97, 0.05, 3.16, 3.31)])


def ventral(part):
    le = line((-1.32, 10.77), (-0.55, 10.33))
    te = line((-1.32, 10.90), (-1.28, 11.0), (-1.1, 11.8), (-0.55, 11.8))
    sections = [(h, le(h), te(h), 0.03, chord_points(6), (le(h), te(h))) for h in (-1.32, -1.28, -1.1, -0.85, -0.55)]
    surface(part, sections, lambda x, h, d: at(x, 0.50 - (h + 0.72) * 0.26 + d, h), ("ventral", "ventral"))


# ------------------------------------------------------------------------------------ hidden faces

def in_body(p):
    x, y, h = ORIGIN - p.y, abs(p.x), p.z
    if not 0.8 < x < 12.9 or y > BODY_W(x) - 0.03:
        return False
    up, low = body_section(x)
    top, bottom = (float(np.interp(y, [q.x for q in reversed(r)], [q.z for q in reversed(r)])) for r in (up, low))
    return bottom + 0.03 < h < top - 0.03


def in_trunk(p):
    x, y, h = ORIGIN - p.y, abs(p.x), p.z
    if not 5.7 < x < 12.7:
        return False
    mid = TRUNK_MID(x)
    half = (TRUNK_TOP(x) - mid if h > mid else mid - TRUNK_LOW(x)) - 0.03
    return (y / (TRUNK_A(x) - 0.03)) ** TRUNK_N(x) + (abs(h - mid) / half) ** TRUNK_N(x) < 1


def buried(chart_id):
    name = next(k for k, v in CHARTS.items() if v == chart_id)
    return {"belly": (in_trunk,), "trunk": (in_body,), "canopy": (in_body,), "base": (in_body,), "wing_top": (in_body,), "wing_low": (in_body, in_trunk), "ventral": (in_trunk,)}.get(name, ())


# ------------------------------------------------------------------------------------- assembly

def build(fixed, moving, anchors):
    p = Part()
    body(p); canopy(p); trunk(p); engine(p); fin_base(p); fin(p); fin_cap(p); blade(p, 8.3, 0.74, 0.15, 0.2)
    centre = p.finish("body", fixed, buried=buried)
    p = Part(); wing(p); rail(p); shelf(p); ventral(p); side_r = p.finish("side_r", fixed, buried=buried)
    side_l = mirror(side_r, "side_l", fixed)

    hinge = [wing_place(FLAP(y), y, 0) for y in (FLAP_IN, FLAP_OUT)]
    p = Part(); flaperon(p); flaperon_r = p.finish("flaperon_r", moving, hinge[0], axis=hinge[1] - hinge[0], lateral=True)
    p = Part(); stab(p); stab_r = p.finish("stab_r", moving, at(*STAB_PIVOT))
    foot, head = (fin_place(HINGE(h), h, 0) for h in (RUDDER_LOW, RUDDER_TOP))
    p = Part(); rudder(p); tail = p.finish("rudder", moving, foot, axis=head - foot)
    parts = [flaperon_r, stab_r, tail, mirror(flaperon_r, "flaperon_l", moving), mirror(stab_r, "stab_l", moving)]
    join(centre, (side_r, side_l), parts)

    empty("anchor_nozzle", at(NOZZLE_X, 0, NOZZLE_H), centre, anchors)
    for side, s in (("r", 1), ("l", -1)):
        empty(f"anchor_wingtip_{side}", at(11.02, s * 4.66, 0.05), centre, anchors)
    empty("anchor_light_fin", at(14.9, 0, 3.35), centre, anchors)
    empty("anchor_light_spine", at(7.4, 0, 0.81), centre, anchors)
    return centre, parts


# --------------------------------------------------------------------------------------- painting

# US Air Force three-tone scheme of the F-16: FS 36118 above, FS 36270 on nose and tail, FS 36375 below
UPPER, SIDE, LOWER = "595F66", "82888B", "9BA3AA"
GLASS, METAL, SOOT = "10161C", "5A5652", "14171A"

SLAT = [(7.62, 1.35), (9.9, 4.6)]
# Panel lines per chart: plane ("xy" from above, "xh" from the side) and polylines, taken from the drawing
LINES = {
    "hull": ("xy", [[(5.95, 1.02), (7.15, 1.33)], [(5.95, 0.44), (7.9, 0.44)], [(6.65, 1.04), (9.86, 1.04)], [(5.95, 0.74), (6.65, 0.74)],
                    box(6.25, 0.08, 6.57, 0.36), *[box(a, 0.50, a + 0.29, 0.95) for a in (7.97, 8.36, 8.75, 9.18, 9.56)], *[box(a, 0.24, a + 0.29, 0.44) for a in (7.97, 8.36, 8.75, 9.18)],
                    box(9.97, 0.47, 10.78, 0.74), box(10.86, 0.47, 11.72, 0.74), [(9.9, 0.79), (12.3, 0.79)], [(12.3, 0.79), (12.36, 0.73), (13, 0.73)]]),
    "trunk": ("xh", [box(7.5, -0.80, 9.2, -0.41), [(9.2, -0.41), (11.8, -0.41)], [(6.62, -0.34), (7.65, -0.34), (7.65, -0.1)], [(5.95, -0.59), (6.62, -0.59)], [(5.95, -0.59), (5.95, -0.9)]]),
    "wing_top": ("xy", [SLAT, [(10.34, 3.6), (10.51, 4.6)], [(7.85, 1.35), (10.05, 4.6)], [(8.68, 2.41), (10.13, 2.41)], [(9.36, 3.62), (10.3, 3.62)], [(9.0, 1.82), (10.0, 1.82)]]),
    "wing_low": ("xy", [SLAT, [(10.34, 3.6), (10.51, 4.6)], [(8.68, 2.41), (10.13, 2.41)]]),
    "stab_top": ("xy", [[(12.70, 1.04), (13.78, 2.8)]]),
    "stab_low": ("xy", [[(12.70, 1.04), (13.78, 2.8)]]),
    "fin": ("xh", [[(11.76, 1.19), (13.99, 3.3)], [(13.13, 1.19), (14.47, 3.15)], [(12.1, 1.55), (13.2, 1.55)]]),
    "base": ("xh", [[(9.95, 0.7), (9.95, 1.0)], [(10.85, 0.7), (10.85, 1.2)], [(11.76, 0.7), (11.76, 1.2)], [(13.65, 0.7), (13.65, 1.2)], [(10.85, 1.0), (11.38, 1.10), (11.76, 1.10)]]),
}
RINGS = {"hull": (2.1, 2.6, 5.27, 5.95, 6.65, 7.2, 7.9, 9.1, 9.9, 11.8, 12.3), "belly": (2.1, 2.6, 5.27, 11.8, 12.3), "trunk": (5.2, 6.62, 10.35, 11.8), "shroud": (13.45,)}


def paint(pos, nor, ids, density, ao):
    c = Canvas(pos, nor, ids, density, ao, SIDE)
    x, y, h, color, rough, metal, soft, on, fill = c.x, c.y, c.h, c.color, c.rough, c.metal, c.soft, c.on, c.fill
    tone = 0.034 * noise(x * 0.9, y * 0.9 + h * 0.7, 11) + 0.020 * noise(x * 3.1, y * 3.1 + h * 2.3, 12)
    streak = noise(x * 0.45, (y + h * 0.8) * 9, 13) * 0.028

    # camouflage with sprayed, soft borders; the dark grey starts beside the cockpit
    c.camouflage(on("hull", "shroud"), UPPER, LOWER, 0.25, -0.30, start=lambda y: 4.1 - 0.5 * y)
    c.camouflage(on("trunk"), SIDE, LOWER, 0.25, 0.0)
    fill(on("wing_top", "rail"), 1.0, UPPER)
    fill(on("belly", "wing_low", "stab_low", "ventral"), 1.0, LOWER)
    rough[:] = 0.6
    m = on("hull", "belly")
    color[m] *= 1 - 0.07 * soft(2.1 - x)[m][:, None]                              # radome, slightly darker material
    # canopy: one bubble with a single frame behind the seat
    m = on("canopy")
    xs = np.linspace(2.7, 6.2, 150)
    up = h[m] - np.interp(x[m], xs, [min(body_height(q, CANOPY_W(q)), CANOPY_TOP(q)) for q in xs])
    frame = np.minimum.reduce([up - 0.035, np.abs(x[m] - 4.98 - 0.39 * (h[m] - 0.74)) - 0.04, 6.02 - x[m]])
    glass = np.zeros(ids.shape, np.float32)
    glass[m] = soft(frame)
    fill(m, glass, GLASS, 0.09)
    for name, facing in (("fin_r", 1), ("fin_l", -1)):
        c.number(name, "16", 0.78, 12.98, 1.92, facing, UPPER)
    # engine
    fill(on("shroud"), 0.55 * np.clip((x - 13.0) / 0.65, 0, 1) ** 1.3, METAL, 0.42, 0.7)
    fill(on("wall"), 0.25, SOOT, 0.7)
    fill(on("duct"), np.clip((x - 4.62 + 0.25 * np.clip((h + 0.52) / 0.2, 0, 1)) / 1.1, 0, 1) ** 0.7, SOOT, 0.9)
    m = on("nozzle")
    fill(m, 1.0, METAL, 0.42, 0.75)
    fill(m, 0.45 * np.clip((x - 13.9) / 0.58, 0, 1), "3A3634", 0.5, 0.7)
    m = on("nozzle_in", "burner")
    fill(m, 1.0, "4A443F", 0.7, 0.3)
    fill(on("nozzle_in"), 0.7 * np.clip((14.2 - x) / 0.8, 0, 1), "1E1B1A", 0.8, 0.2)
    fill(on("burner"), np.clip(1 - np.abs(np.hypot(y, h - NOZZLE_H) - 0.235) / 0.05, 0, 1) * 0.6, METAL, 0.5, 0.6)

    c.edges({"wing_": ("xy", [(WING_LE(q), q) for q in (1.36, 4.6)]), "stab_": ("xy", [(STAB_LE(q), q) for q in (1.05, 2.74, 2.8)]), "fin_": ("xh", [(FIN_LE(q), q) for q in (1.2, 3.2)])}, width=0.04)
    c.plates((("hull", 9.97, 0, 11.72, 0.44, -0.035), ("hull", 5.95, 0.44, 7.9, 1.04, -0.02), ("hull", 7.2, 0, 7.9, 0.44, 0.02), ("wing_", 8.68, 2.41, 10.3, 3.62, -0.02)))
    c.panel_lines(LINES, RINGS, freehand=("fin",))

    # wear: darker towards the engine and along the air flow, only on painted surfaces
    painted = (metal < 0.3) & ~on("duct", "burner", "nozzle") & (glass < 0.5)
    aft = np.clip((x - 9.5) / 4.5, 0, 1)
    wear = tone + streak * (0.6 + aft) - 0.03 * aft * on("trunk", "belly", "shroud")
    color *= np.where(painted, SUNLIT * (1 + wear), 1)[..., None]
    rough += np.where(painted, 0.05 * noise(x * 2.3, y * 2.3 + h * 1.9, 15), 0)
    return c.finish(glass)


if __name__ == "__main__":
    run("f16", ORIGIN, build, paint, unique=("fin_l",),
        density={"duct": 0.35, "nozzle_in": 0.7, "belly": 0.8, "trunk": 0.9, "wing_low": 0.8, "stab_low": 0.8, "ventral": 0.8, "wall": 0.5})
