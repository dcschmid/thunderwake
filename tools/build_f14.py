"""Builds the F-14 model of Sprint 03.2. Not needed to build or run the game.

    blender -b --factory-startup -P tools/build_f14.py -- [out_dir] [--geometry-only]

Writes f14.blend, f14.glb and the textures to `out_dir` (default: art/aircraft/f14).
Helpers shared with the F-16 are in aircraft_kit.py.
The shape comes from outlines measured in public NASA drawings, see docs/aircraft/references.md.

Design coordinates, in metres: x = behind the nose, y = right of the centre line, h = above the
water line. The model origin lies between the wing hinges.
"""
import math
import os
import sys

import bpy
import numpy as np

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from aircraft_kit import (CHARTS, SUNLIT, Canvas, Part, Vector, arc, at, blade, box, chart, chord_points, compressor, curve, empty, foil, join, line,
                          mirror, noise, quarter, rod, rounded, run, segments, surface)

HINGE_X, HINGE_Y = 10.95, 2.72
STAB_PIVOT = (16.6, 2.0, -0.42)
FIN_CANT = math.radians(5)
FIN_ROOT_Y = 1.47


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
        part.grid(rows, chart("hull" if side > 0 else "hull_l"), uvs, flip=side > 0)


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


FAIRING = curve((10.7, 0), (11.4, 0.05), (12.2, 0.11), (13.0, 0.115), (13.8, 0.08), (14.9, 0.0), (18.86, 0))   # raised covers above the wing roots


def deck_section(x, side):
    """Points of the upper and the lower half, from the edge to the centre line."""
    w, border, edge = DECK_W(x), DECK_BORDER(x), DECK_EDGE(x)
    top, shoulder, low, glove = DECK_TOP(x), DECK_SHOULDER(x), DECK_LOW(x), DECK_GLOVE(x)
    flat = w - border
    start = float(np.interp(x, (9.5, 11.5), (1.02, 2.0)))                       # the intake roof must stay clear of the underside
    wide = float(np.interp(x, (9.5, 11.5), (0.25, 1.1)))

    def upper(y):
        bulge = min(max((0.72 - abs(y - 1.48)) / 0.34, 0), 1)
        return top + (shoulder - top) * (y / flat) ** 2 + FAIRING(x) * bulge * bulge * (3 - 2 * bulge)

    def lower(y):
        mix = min(max((start - y) / wide, 0), 1)
        return glove + (low - glove) * mix * mix * (3 - 2 * mix)
    up, down = [], []
    for t in (0, 0.16, 0.34, 0.55, 0.78, 1.0):                                  # rounded border
        a, b = quarter(t, 2)
        y = flat + a * border
        up.append(at(x, side * y, edge + b * (upper(flat) - edge)))
        down.append(at(x, side * y, edge + b * (lower(flat) - edge)))
    for k in (0.95, 0.89, 0.82, 0.74, 0.65, 0.56, 0.47, 0.38, 0.29, 0.2, 0.1, 0):                        # flat part
        up.append(at(x, side * flat * k, upper(flat * k)))
        down.append(at(x, side * flat * k, lower(flat * k)))
    return up, down


def deck(part):
    stations = [6.15, 6.22, 6.35, 6.6, 6.9, 7.4, 8.0, 8.6, 9.2, 9.8, 10.4, 10.6, 10.75, 10.9, 11.1, 11.3, 11.5, 11.8, 12.1, 12.4, 12.7, 12.95, 13.3,
                13.9, 14.6, 15.2, 15.7, 16.2, 16.6, 17.0, 17.4, 17.7, 18.0, 18.3, 18.6, 18.8, 18.86]
    for side in (1, -1):
        tops, lows = zip(*(deck_section(x, side) for x in stations))
        tuv, luv = ([[(x, abs(p.x)) for p in row] for x, row in zip(stations, rows)] for rows in (tops, lows))
        part.grid(tops, chart("deck_top" if side > 0 else "deck_top_l"), tuv, flip=side > 0)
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
    # (position, distance to the outer skin, push backwards); behind the lip the roof stays 3 cm below the underside of the deck
    inner = [(8.6, 0.0, 0.0), (8.6, 0.022, -0.01), (8.6, 0.05, 0.03), (8.9, 0.085, 0.05), (9.6, 0.145, 0.1), (10.5, 0.24, 0.1), (11.6, 0.3, 0.1)]
    duct = [nacelle_ring(x, shrink=s, push=p) for x, s, p in inner]
    part.grid(duct, chart("duct"), unrolled(duct, inner), loop=True)
    compressor(part, duct[-1], Vector((0, 0.42, 0)))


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


def details(part):
    """Small parts on the centre line."""
    # camera pod below the nose
    rod(part, "pod", 0, [(1.93, 0.035, -1.055, 0.035), (1.96, 0.085, -1.055, 0.085), (2.02, 0.12, -1.055, 0.12), (2.12, 0.135, -1.05, 0.135), (2.6, 0.135, -1.04, 0.13), (2.95, 0.11, -1.02, 0.10),
                         (3.3, 0.06, -0.98, 0.06), (3.5, 0.02, -0.95, 0.02)], n=16, corner=2.1)
    # arresting hook between the engines
    rod(part, "hook", 0, [(15.75, 0.02, -0.52, 0.02), (15.85, 0.055, -0.55, 0.05), (16.6, 0.05, -0.525, 0.045), (17.4, 0.045, -0.465, 0.04), (17.5, 0.08, -0.455, 0.045), (17.72, 0.08, -0.43, 0.045),
                          (17.8, 0.04, -0.41, 0.03)])
    blade(part, 8.6, 0.78, 0.16, 0.24)
    blade(part, 12.35, 0.53, 0.13, 0.2)
    blade(part, 4.3, 0.94, 0.15, 0.22, down=True)
    blade(part, 6.4, 0.95, 0.13, 0.2, down=True)


def probe(part):
    """Air data probe beside the nose, right side."""
    x = 2.45
    rod(part, "probe", HULL_W(x) + 0.075, [(2.12, 0.006, -0.42, 0.006), (2.18, 0.016, -0.42, 0.016), (2.5, 0.018, -0.42, 0.018), (2.56, 0.008, -0.42, 0.008)], n=8, corner=2)
    sections = [(y, x - 0.10 + d, x + 0.07 + d, 0.16, chord_points(4), (x - 0.10 + d, x + 0.07 + d)) for y, d in ((HULL_W(x) - 0.05, 0.05), (HULL_W(x) + 0.075, 0))]
    surface(part, sections, lambda px, y, d: at(px, y, -0.42 + d), ("probe", "probe"), turn=True)


# ------------------------------------------------------------------------------------- surfaces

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
    surface(part, sections, wing_place, ("wing_top", "wing_low"), turn=True)


WING_H = line((1.95, 0.235), (9.77, 0.25))


def wing_place(x, y, d):
    x0, x1 = WING_LE(y), WING_TE(y)
    c = (x - x0) / (x1 - x0)
    return at(x, y, WING_H(y) + d + 0.045 * c * (1 - c) * (x1 - x0) * 0.5)


SPOILER = line((3.5, 12.56), (8.2, 13.39))                                      # hinge line; it opens at its rear edge
SPOILER_END = line((3.5, 12.815), (8.2, 13.565))


def on_wing(x, y, lift):
    x0, x1 = WING_LE(y), WING_TE(y)
    return wing_place(x, y, foil((x - x0) / (x1 - x0), np.interp(y, (3.2, 8.9), (0.098, 0.075))) * (x1 - x0) + 0.004 + lift)


def spoiler(part):
    """The four spoiler panels of the right wing, moved as one; closed they lie on the wing."""
    for i in range(4):
        rows, uvs = [], []
        for y in np.linspace(3.5 + 1.18 * i, 4.66 + 1.18 * i, 3):
            a, b = SPOILER(y), SPOILER_END(y)
            rows.append([on_wing(x, y, d) for x, d in ((a, -0.008), (a, 0.001), (a + 0.035, 0.009), (b - 0.035, 0.009), (b, 0.001), (b, -0.008), ((a + b) / 2, -0.008))])
            uvs.append([(q, y) for q in (a - 0.012, a, a + 0.035, b - 0.035, b, b + 0.016, b + 0.15, b + 0.28)])
        part.grid(rows, chart("spoiler"), uvs, loop=True, flip=True)
        for r, flip in ((rows[0], True), (rows[-1], False)):
            part.fan(r, chart("spoiler"), [(12.3 + p.y * 0.01, 3.0 + 0.1 * i + (0.05 if flip else 0) + p.z * 0.1) for p in r], flip=flip)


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
    for h in (RUDDER_LOW, 0.6, 1.0, 1.4, 1.9, RUDDER_TOP - 0.004):
        f, r = HINGE(h), FIN_TE(h)
        sections.append((h, f, r, np.interp(h, (0.05, 2.82), (0.046, 0.036)) * 0.97, chord_points(6), (FIN_LE(h), r)))
    surface(part, sections, fin_place(), (f"fin_{tag}_out", f"fin_{tag}_in"))


def ventral(part):
    le = line((-1.75, 14.2), (-1.7, 13.98), (-1.28, 13.5), (-1.05, 13.4))
    te = line((-1.75, 14.5), (-1.7, 14.75), (-1.32, 16.6), (-1.05, 16.75))
    sections = [(h, le(h), te(h), 0.03, chord_points(6), (le(h), te(h))) for h in (-1.75, -1.7, -1.5, -1.3, -1.05)]
    # outer side is +y, so the sections run upwards like the fins
    surface(part, sections, lambda x, h, d: at(x, 1.50 - (h + 1.05) * 0.12 + d, h), ("ventral", "ventral"))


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
    name = next(k for k, v in CHARTS.items() if v == chart_id).removesuffix("_l")
    return {"hull": (in_deck,), "canopy": (in_hull, in_deck), "deck_top": (in_hull, in_engine), "deck_low": (in_hull, in_engine), "nacelle": (in_deck, in_hull),
            "ventral": (in_engine,), "pod": (in_hull,), "probe": (in_hull,)}.get(name, (in_deck, in_engine) if name.startswith("fin") else ())


# ------------------------------------------------------------------------------------- assembly

def build(fixed, moving, anchors):
    p = Part()
    hull(p); canopy(p); deck(p); details(p)
    centre = p.finish("body", fixed, buried=buried)
    p = Part(); nacelle(p); nozzle(p); ventral(p); probe(p); engine_r = p.finish("engine_r", fixed, buried=buried)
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
    foot, head = on_wing(SPOILER(3.5), 3.5, 0), on_wing(SPOILER(8.2), 8.2, 0)
    p = Part(); spoiler(p); spoiler_r = p.finish("spoiler_r", moving, foot, axis=head - foot, lateral=True)
    own = ("wing_top", "stab_top", "spoiler")
    wing_l, spoiler_l = mirror(wing_r, "wing_l", moving, own), mirror(spoiler_r, "spoiler_l", moving, own)
    parts = [wing_r, stab_r, rudder_r, spoiler_r, wing_l, mirror(stab_r, "stab_l", moving, own), mirror(tmp, "rudder_l", moving), spoiler_l]
    bpy.data.objects.remove(tmp)

    join(centre, (engine_r, fin_r, *mirrored), parts, below=((spoiler_r, wing_r), (spoiler_l, wing_l)))
    for side, s in (("r", 1), ("l", -1)):
        wing_obj = bpy.data.objects[f"wing_{side}"]
        empty(f"anchor_nozzle_{side}", at(NOZZLE_X, s * NOZZLE_Y, NOZZLE_H), centre, anchors)
        empty(f"anchor_light_fin_{side}", at(18.6, s * (FIN_ROOT_Y + 2.56 * math.tan(FIN_CANT)), 2.86), centre, anchors)
        empty(f"anchor_wingtip_{side}", at(14.1, s * 9.77, 0.25), wing_obj, anchors)
    empty("anchor_light_spine", at(11.4, 0, 0.62), centre, anchors)
    return centre, parts


# --------------------------------------------------------------------------------------- painting

# US Navy three-tone tactical scheme: FS 35237 above, FS 36320 on the sides and fins, FS 36375 below; the number is FS 36118
UPPER, SIDE, LOWER, MARK = "79878C", "8B969F", "9BA3AA", "595F66"
GLASS, METAL, SOOT = "10161C", "5A5652", "14171A"


SLAT = [(11.13, 3.45), (12.98, 8.85), (12.66, 8.93)]
FLAP = [(12.62, 2.2), (13.66, 8.72), (14.05, 8.75)]
STRIP = "7B7F74"                                                                # formation lights, switched off
# Panel lines per chart: plane ("xy" from above, "xh" from the side) and polylines, taken from the drawing
LINES = {
    "deck_top": ("xy", [[(6.9, 1.68), (10.5, 1.52)], box(11.3, 0.92, 13.8, 2.03), [(13.4, 0), (13.4, 0.42)], [(11.3, 0.42), (12.7, 0.42), (13.3, 0.62), (13.8, 1.0)], [(15.45, 0.66), (15.45, 2.1)],
                        [(13.4, 0.11), (16.7, 0.11)], [(13.4, 0.42), (16.7, 0.42), (16.7, 0)], [(16.75, 0.5), (17.2, 0.36), (17.2, 0)], [(17.62, 0.3), (17.62, 0)],
                        [(17.62, 0.3), (17.95, 0.62)], [(7.35, 1.72), (10.35, 2.92)], [(9.0, 0.75), (9.0, 2.35)], [(10.35, 1.55), (10.35, 2.92)], box(9.72, 0.86, 10.32, 1.4),
                        [(10.12, 0.86), (10.12, 1.4)], [(7.6, 0.8), (7.6, 1.68)]]),
    "deck_low": ("xy", [[(9.8, 0.7), (9.8, 0)], [(11.2, 0.75), (11.2, 0)], [(12.6, 0.75), (12.6, 0)], [(14.2, 0.8), (14.2, 0)], [(15.8, 0.8), (15.8, 0)],
                        [(9.8, 0.35), (16.7, 0.35)], [(16.9, 0.8), (16.9, 0)], [(8.2, 2.1), (10.4, 2.95)], [(10.4, 2.1), (10.4, 2.95)]]),
    "wing_top": ("xy", [SLAT, [(11.87, 5.58), (11.55, 5.7)], FLAP, [(12.38, 2.6), (13.03, 6.02), (13.4, 8.32), (13.6, 8.32)], [(12.5, 3.42), (13.72, 3.27)],
                        [(13.03, 6.02), (13.95, 5.95)], [(12.7, 4.3), (12.95, 4.26)], [(12.86, 5.15), (13.1, 5.12)], [(13.2, 7.1), (13.42, 7.07)], [(11.46, 3.45), (12.9, 7.66)],
                        [(12.0, 6.6), (13.1, 6.45)]]),
    "wing_low": ("xy", [SLAT, [(11.87, 5.58), (11.55, 5.7)], FLAP, [(12.5, 3.42), (13.72, 3.27)], [(13.03, 6.02), (13.95, 5.95)], [(11.6, 4.5), (12.8, 4.4)], [(12.2, 7.2), (13.35, 7.1)]]),
    "stab_top": ("xy", [[(15.25, 2.0), (17.72, 4.42), (17.86, 4.72)], [(16.2, 2.0), (17.0, 3.1), (18.65, 3.35)], [(17.4, 2.0), (18.0, 3.2)]]),
    "stab_low": ("xy", [[(15.25, 2.0), (17.72, 4.42), (17.86, 4.72)], [(16.2, 2.0), (17.0, 3.1), (18.65, 3.35)]]),
    "fin": ("xh", [[(15.5, 0.45), (17.78, 2.62), (18.8, 2.62)], [(15.95, 0.80), (18.05, 0.80)], [(17.35, 1.4), (18.4, 1.4)]]),
    "hull": ("xh", [box(4.62, -0.8, 5.2, -0.22), box(4.18, -0.2, 4.34, -0.08), box(5.35, -0.24, 5.62, -0.1), box(2.6, -0.62, 3.6, -0.18), [(2.1, 0.02), (7.8, 0.3)], [(5.2, -0.55), (8.4, -0.5)],
                    box(6.3, -0.42, 7.1, -0.02)]),
    "nacelle": ("xh", [box(12.95, -1.02, 13.6, -0.5), [(9.05, -0.4), (12.3, -0.36), (16.7, -0.42)], box(10.2, -0.95, 11.6, -0.5), box(14.1, -1.0, 15.2, -0.55)]),
}
RINGS = {"hull": (2.1, 2.95, 4.05, 5.9, 7.3, 8.4, 9.6), "canopy": (7.42, 8.6), "nacelle": (9.05, 11.0, 12.3, 13.8, 15.45, 16.7, 17.2)}


def paint(pos, nor, ids, density, ao):
    c = Canvas(pos, nor, ids, density, ao, SIDE)
    x, y, h, color, rough, metal, soft, on, fill, groove = c.x, c.y, c.h, c.color, c.rough, c.metal, c.soft, c.on, c.fill, c.groove

    # large tone differences between panels and general wear, before the colour areas; t: sideways position with its sign
    t = y * c.side
    tone = 0.055 * noise(x * 0.9, t * 0.9 + h * 0.7, 1) + 0.032 * noise(x * 3.1, t * 3.1 + h * 2.3, 2)
    streak = c.across(9, 3) * 0.035

    # camouflage with sprayed, soft borders
    c.camouflage(on("hull", "nacelle"), UPPER, LOWER, 0.50, -0.30)
    fill(on("nacelle") & (c.nor[..., 2] < 0.3), 1.0, LOWER)
    fill(on("deck_top", "wing_top", "stab_top", "spoiler", "canopy"), 1.0, UPPER)
    fill(on("deck_low", "wing_low", "stab_low", "ventral", "pod"), 1.0, LOWER)
    rough[:] = 0.6
    m = on("hull")
    color[m] *= 1 - 0.07 * soft(2.1 - x)[m][:, None]                              # radome, slightly darker material
    # canopy: glass with frames
    m = on("canopy")
    foot = np.interp(x[m], np.linspace(2.8, 10.4, 200), [hull_height(q, CANOPY_W(q)) for q in np.linspace(2.8, 10.4, 200)])
    up = h[m] - foot
    cx, cy = x[m], y[m]
    frame = np.minimum.reduce([up - 0.045, np.abs(cx - 3.98 - 0.12 * up) - 0.04, np.abs(cx - 5.52) - 0.022, 7.33 - cx, np.where(cx < 3.98, np.abs(cy - 0.215 - 0.06 * (cx - 3)) - 0.018, 9)])
    glass = np.zeros(ids.shape, np.float32)
    glass[m] = soft(frame)
    fill(m, glass, GLASS, 0.09)
    # matt field in front of the windscreen
    m = on("hull")
    fill(m, c.soft(np.minimum(np.minimum(x - 2.12, 2.98 - x), np.interp(x, (2.1, 2.98), (0.20, 0.42)) - y)) * (h > 0), "4A5056", 0.8)
    # gun on the left side: opening, gas vents and traces of smoke
    left = m & (c.side < 0)
    fill(left, 0.75 * np.clip(1 - np.hypot((x - 4.05) / 1.15, (h + 0.60) / 0.16), 0, 1) ** 0.8 * np.clip((x - 3.25) / 0.2, 0, 1), SOOT, 0.8)
    fill(left, np.clip((1 - np.hypot((x - 3.42) / 0.20, (h + 0.60) / 0.055)) * 5, 0, 1) * 0.95, SOOT, 0.7)
    hole = np.clip(1 - np.hypot((x - 3.42) / 0.20, (h + 0.60) / 0.055), 0, 1) * left
    c.height -= 0.022 * np.sqrt(hole)
    c.clear = np.maximum(c.clear, np.maximum(c.soft(1 - np.hypot((x - 3.42) / 0.26, (h + 0.60) / 0.10)) * left, np.maximum(c.box(left, 3.74, 4.56, -0.74, -0.46, "xh"), c.box(on("hull"), 3.58, 4.46, 0.09, 0.18, "xh"))))
    for q in np.arange(3.82, 4.5, 0.11):
        c.height -= 0.006 * c.box(left, q, q + 0.05, -0.68, -0.52, "xh")
        fill(left, c.box(left, q, q + 0.05, -0.68, -0.52, "xh") * 0.9, SOOT, 0.8)
    for name, facing in (("fin_r_out", 1), ("fin_l_in", 1), ("fin_r_in", -1), ("fin_l_out", -1)):
        c.number(name, "14", 0.95, 16.99, 1.41, facing, MARK)
    # engine parts
    m = on("nacelle")
    fill(m, 0.55 * np.clip((x - 16.75) / 0.65, 0, 1) ** 1.3, METAL, 0.42, 0.7)
    m = on("duct")
    depth = np.clip((x - 6.4 - np.clip(-h + 0.09, 0, 1.1) * 2.2) / 1.3, 0, 1) ** 0.7
    fill(m, depth, SOOT, 0.9)
    m = on("nozzle")
    fill(m, 1.0, METAL, 0.42, 0.75)
    c.heat(m, (x - 17.4) / 0.9, np.arctan2(h - NOZZLE_H, y - 1.41) + math.pi, 14)
    m = on("nozzle_in", "burner")
    fill(m, 1.0, "4A443F", 0.7, 0.3)
    fill(m & on("nozzle_in"), 0.7 * np.clip((18.0 - x) / 0.8, 0, 1), "1E1B1A", 0.8, 0.2)
    petal = (np.arctan2(h - NOZZLE_H, y - 1.41) + math.pi) / (2 * math.pi) * 14
    rib = np.abs(petal - np.floor(petal) - 0.5)                                   # light petals with dark gaps
    fill(on("nozzle_in"), np.clip((x - 17.5) / 0.5, 0, 1) * np.clip((0.40 - rib) / 0.1, 0, 1) * 0.55, "7D746B", 0.75, 0.2)
    m = on("burner")
    ring = np.abs(np.hypot(y - 1.4, h - NOZZLE_H) - 0.24)
    fill(m, np.clip(1 - ring / 0.05, 0, 1) * 0.8, "8A8078", 0.5, 0.6)
    spokes = np.abs(np.sin(6 * np.arctan2(h - NOZZLE_H, y - 1.4)))
    fill(m, np.clip(1 - spokes / 0.12, 0, 1) * (ring > 0.05) * 0.6, "8A8078", 0.5, 0.6)
    # compressor behind the intake
    m = on("fan")
    cy, ch = (float(np.mean(q[m])) for q in (y, h))
    away = np.hypot(y - cy, h - ch)
    fill(m, 1.0, "2B2E31", 0.5, 0.6)
    fill(m, np.clip(np.sin(24 * (np.arctan2(h - ch, y - cy) + 0.9 * away)) * 1.5, 0, 1) * (away > 0.13) * 0.8, "6B7176", 0.4, 0.7)
    fill(m, soft(0.125 - away), "7F868B", 0.4, 0.5)
    fill(on("probe"), 1.0, METAL, 0.45, 0.6)
    fill(on("hook"), 1.0, "4A4B4C", 0.5, 0.5)
    m = on("pod")
    fill(m, soft(2.03 - x), GLASS, 0.1)
    m = on("deck_top")                                                            # bleed air door behind the intake
    slot = np.minimum(np.minimum(x - 9.74, 10.30 - x), np.minimum(y - 0.88, 1.38 - y))
    bars = np.minimum.reduce([np.abs(x - q) for q in (9.83, 9.92, 10.01)])
    fill(m, soft(slot) * np.where(x > 10.12, 0.95, 0.1 + 0.6 * soft(0.016 - bars)).astype(np.float32), SOOT, 0.8)
    fill(on("tail_end"), 1.0, METAL, 0.5, 0.6)
    bay = np.minimum(x - np.interp(y, (3.5, 8.2), (SPOILER(3.5), SPOILER(8.2))), np.interp(y, (3.5, 8.2), (SPOILER_END(3.5), SPOILER_END(8.2))) - x)
    m = on("wing_top")                                                            # below the spoilers, seen only when they open
    gap = np.abs((y - 3.5) % 1.18 - 0.58)                                         # not between the panels
    fill(m, soft(np.minimum(np.minimum(bay - 0.035, 0.54 - gap), np.minimum(y - 3.52, 8.18 - y))), "3C474E", 0.8)
    fill(on("spoiler") & (c.nor[..., 2] < -0.2), 1.0, "3C474E", 0.8)              # dark below, so that an open spoiler shows in the chase view
    for q in np.arange(3.75, 8.1, 0.295):                                        # ribs inside
        fill(m, soft(np.minimum(bay - 0.03, 0.02 - np.abs(y - q))), "2B3135", 0.8)
    c.edges({"wing_": ("xy", [(WING_LE(q), q) for q in np.linspace(3.2, 9.77, 40)]), "stab_": ("xy", [(STAB_LE(q), q) for q in np.linspace(1.98, 4.98, 30)]),
             "fin_": ("xh", [(FIN_LE(q), q) for q in np.linspace(0.3, 2.82, 30)]), "deck_": ("xy", [(q, DECK_W(q)) for q in np.linspace(6.9, 10.6, 30)])})
    c.plates((("deck_top", 11.3, 0.92, 13.8, 2.03, -0.05), ("deck_top", 6.0, 1.68, 10.35, 3.3, -0.07), ("deck_top", 13.4, 0, 16.7, 0.42, -0.07),
              ("deck_top", 7.6, 0.7, 9.0, 1.6, 0.06), ("deck_top", 14.0, 0.7, 15.45, 1.35, 0.05), ("wing_top", 11.6, 5.95, 13.0, 8.4, 0.05), ("wing_top", 13.0, 3.4, 13.7, 6.0, -0.07)))
    c.panel_lines(LINES, RINGS, freehand=("fin",), calm=("wing_top", "spoiler"))
    m = on("nacelle")
    groove(m & (h < -0.6), np.abs(y - 1.45)[m & (h < -0.6)])
    m = on("wing_top")                                                            # outline of the closed spoilers
    groove(m, segments(x[m], y[m], [(12.55, 3.49), (13.38, 8.21), (13.575, 8.21), (12.825, 3.49), (12.55, 3.49)]), shade=0.2)

    # wear, only on painted surfaces
    painted = (metal < 0.3) & ~on("duct", "burner", "nozzle", "fan", "hook", "probe") & (glass < 0.5)
    c.touch_ups(painted & ~on("pod", "blade", "canopy") & ~(on("hull") & (x < 2.2)), 130, 21, tone=0.06)
    c.stains(painted & ~on("pod"), 400, 22, strength=0.26)
    # the wings slide below the gloves: grease and scratches in arcs around the hinge
    m = on("wing_top", "wing_low")
    dx, dy, cs, sn = x - HINGE_X, y - HINGE_Y, math.cos(math.radians(48)), math.sin(math.radians(48))
    bx, by = HINGE_X + dx * cs + dy * sn, HINGE_Y + dy * cs - dx * sn             # the same place with swept wings
    limit = np.interp(bx, np.linspace(9, 18, 60), [DECK_W(q) for q in np.linspace(9, 18, 60)])
    slid = np.clip((limit - by) / 0.45, 0, 1) * m
    r = np.hypot(dx, dy)
    turn = np.arctan2(dy, dx) * 3 + c.side * 5
    arcs = 0.65 + 0.22 * noise(r * 5, turn, 41) + 0.13 * noise(r * 23, turn * 2, 45)
    color *= (1 - 0.19 * slid * arcs)[..., None]
    rough[:] = np.where(slid > 0.5, rough - 0.12 * arcs, rough)
    # soot and heat around the engines, footprints of the crew beside the spine
    aft = np.clip((x - 12.5) / 6, 0, 1)
    smoke = np.clip((x - 15.6) / 1.9, 0, 1) ** 1.5 * (0.65 + 0.35 * noise(x * 1.3, (t + h) * 7, 42)) * on("nacelle", "deck_low", "fin_r_in", "fin_l_in", "stab_low")
    steps = np.clip(1 - np.abs(y - 1.1) / 0.75, 0, 1) * np.clip((x - 8.6) / 0.8, 0, 1) * np.clip((13.6 - x) / 0.8, 0, 1) * on("deck_top") * (0.6 + 0.4 * noise(x * 4, t * 4, 43))
    wear = tone + streak * (0.6 + aft) - 0.08 * aft * on("nacelle", "deck_low", "deck_top") - 0.18 * smoke - 0.10 * steps - 0.20 * c.halo * (0.7 + 0.3 * noise(x * 2, t * 2 + h, 44))
    color *= np.where(painted, SUNLIT * (1 + wear), 1)[..., None]
    rough += np.where(painted, 0.05 * noise(x * 2.3, t * 2.3 + h * 1.9, 5) + 0.03 * noise(x * 11, t * 11 + h * 9, 6) + 0.10 * steps, 0)
    # formation lights
    for m, x0, x1, a0, a1 in ((on("hull"), 3.62, 4.42, 0.10, 0.17), (on("fin_r_out", "fin_l_out"), 17.05, 17.85, 2.06, 2.14), (on("nacelle"), 14.35, 15.25, -0.33, -0.25)):
        fill(m, c.box(m, x0, x1, a0, a1, "xh") * (np.abs(c.nor[..., 1]) > 0.4), STRIP, 0.45)
    m = on("wing_top", "wing_low")
    fill(m, c.box(m, 13.05, 13.85, 9.50, 9.58), STRIP, 0.45)
    return c.finish(glass)


if __name__ == "__main__":
    run("f14", HINGE_X, build, paint, unique=("fin_l", "pod", "hook", "hull_l", "deck_top_l", "wing_top_l", "stab_top_l", "spoiler_l"),
        density={"duct": 0.3, "fan": 0.7, "nozzle_in": 0.8, "deck_low": 0.6, "wing_low": 0.55, "stab_low": 0.55, "ventral": 0.7, "nacelle": 0.9, "pod": 2.0, "probe": 2.0, "hook": 1.5})
