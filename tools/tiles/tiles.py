"""Builds the 3D models of the pieces. See README.md."""

import json
import math
import struct
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "frontend/src/lib/scene/models"
DIM = json.loads((ROOT / "frontend/src/lib/scene/dimensions.json").read_text())
TILES = json.loads((ROOT / "data/tiles.json").read_text())
FLOW = json.loads((ROOT / "data/tile_flow.json").read_text())
CATCHES = json.loads((ROOT / "data/tile_catches.json").read_text())

R = DIM["cellRadius"] * 0.985
EXIT = DIM["exitDistance"]
STACKER = DIM["smallStacker"]
MARBLE = DIM["marbleRadius"]
TOP = DIM["tileTop"]
GROOVE = DIM["grooveRadius"]
FLOOR = 0.27
# The cell's edge, seen from its centre.
EDGE = DIM["cellRadius"] * math.sqrt(3) / 2

# What a surface is made of. The site picks the colour, see models.ts.
BODY, DARK, ACCENT, PALE, STEEL, POST, CLEAR, RED, GREEN, BLUE = range(10)
ROLES = ("body", "dark", "accent", "pale", "steel", "post", "clear", "red", "green", "blue")

fine = True


def pick(high, low):
    """A value for the detailed model, and one for the light model."""
    return high if fine else low


# --- Meshes ---------------------------------------------------------------


def new_object(verts, faces, role, smooth=False):
    mesh = bpy.data.meshes.new("part")
    mesh.from_pydata([tuple(v) for v in verts], [], faces)
    for name in ROLES:
        mesh.materials.append(MATERIALS[name])
    for face in mesh.polygons:
        face.material_index = role
        face.use_smooth = smooth
    mesh.update()
    obj = bpy.data.objects.new("part", mesh)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def apply_modifiers(obj):
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(obj.evaluated_get(graph))
    obj.modifiers.clear()
    old, obj.data = obj.data, mesh
    bpy.data.meshes.remove(old)


def cut(obj, *cutters):
    for cutter in cutters:
        mod = obj.modifiers.new("cut", "BOOLEAN")
        mod.object, mod.operation, mod.solver = cutter, "DIFFERENCE", "EXACT"
        apply_modifiers(obj)
        bpy.data.objects.remove(cutter)
    return obj


def soften(obj, width=0.05, angle=38, rounds=2, clamp=True):
    """Rounds the edges of the detailed model."""
    if fine:
        mod = obj.modifiers.new("bevel", "BEVEL")
        mod.width, mod.segments = width, rounds
        mod.limit_method, mod.angle_limit = "ANGLE", math.radians(angle)
        mod.use_clamp_overlap = clamp
        apply_modifiers(obj)
    for face in obj.data.polygons:
        face.use_smooth = True
    obj.data.set_sharp_from_angle(angle=math.radians(50 if fine else 30))
    if fine:
        obj.modifiers.new("normals", "WEIGHTED_NORMAL").keep_sharp = True
        apply_modifiers(obj)
    return obj


def side(i):
    """Direction of local side `i`, with y pointing away from side 3."""
    a = math.radians(90 - 60 * i)
    return Vector((math.cos(a), math.sin(a), 0))


def prism(radius, low, high, role, corners=6, turn=0.0, top_radius=None):
    top_radius = radius if top_radius is None else top_radius
    verts = [
        (r * math.cos(turn + math.tau * k / corners), r * math.sin(turn + math.tau * k / corners), z)
        for r, z in ((radius, low), (top_radius, high))
        for k in range(corners)
    ]
    n = corners
    faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
    faces += [(k, (k + 1) % n, n + (k + 1) % n, n + k) for k in range(n)]
    return new_object(verts, faces, role)


def box(size, at, role, turn=0.0):
    x, y, z = (s / 2 for s in size)
    spin = Matrix.Rotation(turn, 3, "Z")
    verts = [spin @ Vector((a * x, b * y, 0)) + Vector((0, 0, c * z)) + Vector(at)
             for c in (-1, 1) for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    faces = [(3, 2, 1, 0), (4, 5, 6, 7)] + [(k, (k + 1) % 4, 4 + (k + 1) % 4, 4 + k) for k in range(4)]
    return new_object(verts, faces, role)


def lathe(profile, role, steps=None, closed=False):
    """Turns (radius, height) points around the middle axis."""
    n = steps or pick(24, 12)
    verts = [(r * math.cos(math.tau * k / n), r * math.sin(math.tau * k / n), z)
             for r, z in profile for k in range(n)]
    rows = len(profile)
    faces = []
    for i in range(rows if closed else rows - 1):
        j = (i + 1) % rows
        faces += [(i * n + k, i * n + (k + 1) % n, j * n + (k + 1) % n, j * n + k) for k in range(n)]
    if not closed:
        if profile[0][0] > 0.001:
            faces.append(tuple(reversed(range(n))))
        if profile[-1][0] > 0.001:
            faces.append(tuple((rows - 1) * n + k for k in range(n)))
    obj = new_object(verts, faces, role)
    clean(obj)
    return obj


def clean(obj):
    """Welds points that fall together and turns all faces outwards."""
    import bmesh

    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0005)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(obj.data)
    bm.free()


def path(a, b, low=FLOOR, high=FLOOR, run_out=0.5):
    """The floor of a track from side `a` to side `b`, as a marble rolls it."""
    start, end = side(a) * EXIT, side(b) * EXIT
    apart = min((a - b) % 6, (b - a) % 6)
    if apart == 3:
        points = [start, end] if low == high else [start, Vector((0, 0, 0)), end]
    else:
        # The arc that leaves both sides at a right angle.
        radius = EXIT * math.tan(math.radians(30 * apart))
        steps = pick({1: 7, 2: 5}, {1: 4, 2: 3})[apart]
        along = Vector((-start.y, start.x, 0)).normalized()
        if along.dot(end - start) < 0:
            along = -along
        middle = start + along * radius
        first = math.atan2(*(start - middle).yx)
        turn = (math.atan2(*(end - middle).yx) - first + math.pi) % math.tau - math.pi
        points = [middle + Vector((math.cos(first + turn * k / steps), math.sin(first + turn * k / steps), 0)) * radius
                  for k in range(steps + 1)]
    heights = [low + (high - low) * k / (len(points) - 1) for k in range(len(points))]
    points = [Vector((p.x, p.y, z)) for p, z in zip(points, heights)]
    return [points[0] + side(a) * run_out] + points + [points[-1] + side(b) * run_out]


def spoke(s, low=FLOOR, to=0.0, run_out=0.5):
    """A straight track from side `s` inwards, up to `to` from the middle."""
    d = side(s)
    return [d * (EXIT + run_out) + Vector((0, 0, low)), d * to + Vector((0, 0, FLOOR if to == 0 else low))]


def sweep(points, section, role):
    """Pushes a closed cross-section of (sideways, up) points along a path."""
    n = len(section)
    verts = []
    for i, p in enumerate(points):
        d = points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]
        d.z = 0
        d.normalize()
        across = Vector((d.y, -d.x, 0))
        verts += [p + across * u + Vector((0, 0, v)) for u, v in section]
    faces = [(i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k)
             for i in range(len(points) - 1) for k in range(n)]
    faces += [tuple(reversed(range(n))), tuple((len(points) - 1) * n + k for k in range(n))]
    obj = new_object(verts, faces, role)
    clean(obj)
    return obj


def channel(points, role=DARK, radius=GROOVE, up=4.0):
    """The room a marble needs along a path, open to the sky: for cutting."""
    n = pick(6, 4)
    section = [(radius * math.cos(math.pi + math.pi * k / n), radius + radius * math.sin(math.pi + math.pi * k / n))
               for k in range(n + 1)]
    return sweep(points, section + [(radius, up), (-radius, up)], role)


def tunnel(points, role=DARK, radius=GROOVE + 0.03):
    """A round bore along a path, for cutting openings into raised parts."""
    n = pick(12, 8)
    section = [(radius * math.cos(math.tau * k / n), GROOVE + radius * math.sin(math.tau * k / n)) for k in range(n)]
    return sweep(points, section, role)


def ball(at, radius=MARBLE, role=STEEL):
    rows, cols = pick((8, 14), (5, 8))
    profile = [(radius * math.sin(math.pi * k / rows), -radius * math.cos(math.pi * k / rows)) for k in range(rows + 1)]
    obj = lathe(profile, role, cols)
    for face in obj.data.polygons:
        face.use_smooth = True
    obj.data.transform(Matrix.Translation(at))
    return obj


def moved(obj, at=(0, 0, 0), turn=0.0, axis="X"):
    """Turns a part around an axis through the origin, then moves it."""
    obj.data.transform(Matrix.Translation(at) @ Matrix.Rotation(turn, 4, axis))
    return obj


def facing(obj, s):
    """Turns a part that points to side 0 to side `s`."""
    return moved(obj, turn=-math.radians(60 * s), axis="Z")


def tube(points, radius, role, corners=None):
    """A round bar along a line that may also climb."""
    points = [Vector(p) for p in points]
    n = corners or pick(14, 6)
    verts = []
    up = Vector((0.137, 0.291, 0.947))
    for i, p in enumerate(points):
        d = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        u = (up - d * up.dot(d)).normalized()
        up, w = u, d.cross(u)
        verts += [p + (u * math.cos(math.tau * k / n) + w * math.sin(math.tau * k / n)) * radius for k in range(n)]
    faces = [(i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k)
             for i in range(len(points) - 1) for k in range(n)]
    faces += [tuple(reversed(range(n))), tuple((len(points) - 1) * n + k for k in range(n))]
    obj = new_object(verts, faces, role)
    clean(obj)
    return soften(obj, radius * 0.3, 60)


def slab(outline, low, high, role):
    """An upright block over a flat outline."""
    n = len(outline)
    verts = [Vector((x, y, z)) for z in (low, high) for x, y in outline]
    faces = [tuple(reversed(range(n))), tuple(range(n, 2 * n))]
    faces += [(k, (k + 1) % n, n + (k + 1) % n, n + k) for k in range(n)]
    obj = new_object(verts, faces, role)
    clean(obj)
    return obj


def cup(role, depth=0.8, inner=0.5, outer=0.64):
    """A scoop open towards side 0, its middle at the origin, with a slot
    along the top so the marble in it shows."""
    half = depth / 2
    shell = lathe([(0, -half - 0.12), (outer * 0.7, -half - 0.1), (outer, -half + 0.12), (outer, half - 0.03),
                   (outer - 0.05, half), (inner, half), (inner, -half), (0, -half)], role, pick(22, 10))
    return moved(shell, turn=-math.pi / 2)


# --- Shared shapes --------------------------------------------------------


def exits(kind):
    """Lowest exit per side."""
    out = {}
    for e in TILES.get(kind, {}).get("exits", []):
        out[e["side"]] = min(e["height"], out.get(e["side"], 99))
    return out


def tracks(kind):
    """Pairs of sides a marble rolls between."""
    entry = CATCHES.get(kind, {})
    moves = entry["transitions"] if "transitions" in entry else FLOW.get(kind, {}).get("transitions", [])
    return sorted({tuple(sorted((m["from"], m["to"]))) for m in moves
                   if isinstance(m["from"], int) and isinstance(m["to"], int) and m["from"] != m["to"]})


def volume(obj):
    """What a closed mesh holds, or None for one with holes in its skin."""
    import bmesh

    bm = bmesh.new()
    bm.from_mesh(obj.data)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=0.0001)
    whole = all(e.is_manifold for e in bm.edges)
    out = bm.calc_volume()
    bm.free()
    return out if whole else None


def sound_shape(obj, expected):
    """Whether rounding kept the shape: rounded edges that run into each other
    can turn a face inside out, which then covers the tracks."""
    now = volume(obj)
    mesh = obj.data
    mesh.calc_loop_triangles()
    drawn = sum(t.area for t in mesh.loop_triangles)
    meant = sum(p.area for p in mesh.polygons)
    return now is not None and abs(now - expected) < 0.04 * expected and abs(drawn - meant) < 0.01 * meant


def body(cutters, top=TOP, low=0.0):
    """The hexagon of a tile with the given rooms cut out of it."""
    # Floors that lie in exactly one plane confuse the cutting, so each cutter
    # sits a hair lower than the one before.
    for shake in range(1, 8):
        copies = []
        for k, c in enumerate(cutters):
            copy = c.copy()
            copy.data = c.data.copy()
            copy.data.transform(Matrix.Translation((0.0007 * k * shake, 0.0004 * k * shake, -0.0021 * k * shake))
                                @ Matrix.Rotation(0.0004 * k * shake, 4, "Z"))
            bpy.context.scene.collection.objects.link(copy)
            copies.append(copy)
        block = prism(R, low, top, BODY)
        full = left = volume(block)
        good = True
        for copy in copies:
            cut(block, copy)
            now = volume(block)
            good = good and now is not None and 0.25 * full < now < left - 0.01
            left = now or 0
        if good:
            soften(block, 0.055 if shake < 5 else 0.03, 50, clamp=shake in (3, 4, 7))
            good = sound_shape(block, left)
        if good:
            for c in cutters:
                bpy.data.objects.remove(c)
            return block
        bpy.data.objects.remove(block)
    raise RuntimeError("could not cut the tile")


def pocket(profile, role=DARK):
    """A round hollow, wide at the top, for cutting."""
    return lathe([(0, profile[0][1])] + profile + [(profile[-1][0], 6), (0, 6)], role)


def collar(inner, outer, low, high, openings, role, width=GROOVE + 0.12):
    """A ring standing around the middle, with a gap for each opening."""
    ring = lathe([(inner, low), (outer, low), (outer, high - 0.06), (outer - 0.06, high),
                  (inner + 0.04, high), (inner, high - 0.04)], role, pick(30, 12), closed=True)
    for s in openings:
        d = side(s)
        cut(ring, box((2 * width, 3, 6), d * 1.5 + Vector((0, 0, FLOOR + 3)), role, math.atan2(d.y, d.x) - math.pi / 2))
    return soften(ring, 0.03)


def track_tile(kind):
    """The tile under a piece: tracks between its sides, and a cup in the
    middle for sides that lead to a mechanism there."""
    out = exits(kind)
    low = {s: h for s, h in out.items() if h < 1}
    cutters, joined = [], set()
    for a, b in [] if kind.startswith("Mixer") else tracks(kind):
        if a in low and b in low:
            joined |= {a, b}
            cutters.append(channel(path(a, b, low[a], low[b])))
    loose = [s for s in sorted(low) if s not in joined]
    if loose:
        cutters += [channel(spoke(s, low[s])) for s in loose]
        cutters.append(pocket([(0.35, FLOOR), (0.62, FLOOR + 0.12), (0.66, TOP)]))
    top = max([TOP] + [h + TOP - FLOOR for h in low.values()])
    return body(cutters, top)


# --- Pieces ---------------------------------------------------------------


def tunnel_tile(kind):
    parts = [track_tile(kind)]
    a, b = tracks(kind)[0]
    n = pick(7, 4)
    inner, outer = GROOVE + 0.03, GROOVE + 0.2
    arch = [(outer * math.cos(math.pi * k / n), outer * math.sin(math.pi * k / n)) for k in range(n + 1)]
    arch += [(inner * math.cos(math.pi * k / n), inner * math.sin(math.pi * k / n)) for k in range(n, -1, -1)]
    line = path(a, b, run_out=0)[1:-1]
    if len(line) == 2:
        line = [line[0] * 0.55, line[1] * 0.55]
    elif len(line) > 4:
        line = line[1:-1]
    parts.append(soften(sweep([Vector((p.x, p.y, TOP - 0.02)) for p in line], arch, ACCENT), 0.02))
    return parts


def switch(kind):
    """The pin that `switch_blade` turns on stands near side 3."""
    pin = lathe([(0.4, TOP - 0.1), (0.4, TOP + 0.38), (0.33, TOP + 0.45)], ACCENT, pick(14, 8))
    pin.data.transform(Matrix.Translation(side(3) * 1.0))
    return [track_tile(kind), soften(pin, 0.02)]


def switch_blade(kind):
    """The flipper points from its pin towards side 0. Turned to one side it
    lies across the way out there."""
    blade = slab([(-0.26, -0.3), (0.26, -0.3), (0.2, 0.7), (0.07, 1.75), (-0.07, 1.75), (-0.2, 0.7)], FLOOR + 0.08, TOP + 0.3,
                 ACCENT)
    return [soften(blade, 0.03)]


def chequered(ring, count=24):
    """Paints a ring in two rows of squares that take turns."""
    for face in ring.data.polygons:
        at, up = face.center, face.normal.z
        if up < -0.5 or face.normal.dot(Vector((at.x, at.y, 0)).normalized()) < -0.3:
            continue
        square = int(math.floor((math.atan2(at.y, at.x) % math.tau) / math.tau * count))
        face.material_index = POST if (square + (up > 0.5)) % 2 else PALE
    return ring


def finish(kind):
    sides = sorted(exits(kind))
    wide = 1.0 if kind == "GoalRail" else 1.55
    base = body([channel(spoke(s, to=0.4)) for s in sides]
                + [pocket([(wide * 0.55, FLOOR - 0.03), (wide * 0.88, FLOOR + 0.13), (wide, TOP)], ACCENT)])
    if kind == "GoalRail":
        return [base, collar(wide - 0.02, wide + 0.24, TOP - 0.05, TOP + 0.34, sides, ACCENT)]
    bowl = collar(wide - 0.04, wide + 0.12, TOP - 0.05, TOP + 0.4, sides, ACCENT)
    ring = chequered(lathe([(wide + 0.08, TOP - 0.05), (wide + 0.36, TOP - 0.05), (wide + 0.36, TOP + 0.24),
                            (wide + 0.08, TOP + 0.24)], PALE, 24, closed=True))
    for s in sides:
        d = side(s)
        cut(ring, box((1.18, 3, 6), d * 1.5 + Vector((0, 0, FLOOR + 3)), PALE, math.atan2(d.y, d.x) - math.pi / 2))
    return [base, bowl, soften(ring, 0.04)]


def funnel(kind):
    sides = sorted({e["side"] for e in TILES[kind]["exits"] if e["height"] > 0})
    base = body([channel(spoke(s, to=1.2)) for s in sides]
                + [lathe([(0, -1), (0.55, -1), (0.55, 0.12), (0.8, 0.2), (1.25, 0.32), (1.6, 0.5), (1.68, TOP),
                          (1.68, 6), (0, 6)], DARK)])
    return [base, collar(1.66, 1.88, TOP - 0.05, TOP + 0.42, sides, ACCENT)]


def catch(kind):
    out = min(exits(kind))
    base = body([channel(spoke(out, to=0.3)),
                 pocket([(0.5, FLOOR), (1.3, FLOOR + 0.2), (1.7, TOP)])])
    return [base, collar(1.68, 1.9, TOP - 0.05, TOP + 0.62, [out], PALE, 0.95)]


def drop(kind):
    base = body([channel(spoke(0)), lathe([(0, -1), (0.62, -1), (0.62, 6), (0, 6)], DARK)])
    return [base, collar(0.66, 0.9, TOP - 0.05, TOP + 0.5, [0], PALE, 0.62)]


def splash(kind):
    sides = [0, 2, 4]
    base = body([channel(spoke(s, to=0.4)) for s in sides]
                + [pocket([(1.0, FLOOR), (1.4, FLOOR + 0.15), (1.5, TOP)])])
    cone = soften(lathe([(0.52, FLOOR - 0.05), (0.42, 0.75), (0.18, 1.12), (0, 1.17)], ACCENT, pick(18, 8)), 0.02)
    marbles = [ball(side(s) * 0.98 + Vector((0, 0, FLOOR + MARBLE))) for s in sides]
    return [base, cone, collar(1.5, 1.74, TOP - 0.05, TOP + 0.4, sides, ACCENT)] + marbles


# How far the holes and landing spots of SkyTrax tiles are from the middle.
RING = DIM["holeDistance"]


def ring_spot(sector, out=RING):
    """The point `out` from the middle towards side `sector`, or between two."""
    return side(sector) * out + Vector((0, 0, FLOOR))


def smooth(points, steps):
    """A line through all the points without corners."""
    line = []
    for i in range(1, len(points) - 2):
        a, b, c, d = points[i - 1:i + 3]
        for k in range(steps):
            t = k / steps
            line.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2
                               + (3 * b - a - 3 * c + d) * t ** 3))
    return line + [points[-2]]


def spiral_line(entry, hole, turn):
    """In from side `entry` and round the middle to the hole at side `hole`."""
    far = ring_spot(entry, EXIT + 0.5)
    if entry == hole:
        return [far, ring_spot(hole)]
    round_to = (turn * (hole - entry)) % 6
    count = max(2, round((round_to - 0.8) * 2))
    ring = [ring_spot(entry + turn * (0.8 + (round_to - 0.8) * k / count)) for k in range(count + 1)]
    bend = [ring_spot(entry, EXIT + 1), far, ring_spot(entry, 1.8)]
    after = ring_spot(entry + turn * (round_to + 0.4))
    return smooth(bend + ring + [after], pick(3, 2))


def landing_line(spot, out):
    """From the landing spot at side `spot` out of side `out`."""
    start, end = ring_spot(spot), ring_spot(out, EXIT)
    n = pick(8, 4)
    middle = Vector((0, 0, FLOOR))
    line = [start * (1 - t) ** 2 + middle * 2 * t * (1 - t) + end * t ** 2 for t in (k / n for k in range(n + 1))]
    return ([start] if spot == out else line) + [ring_spot(out, EXIT + 0.5)]


def sky_tile(kind):
    """A flat tile with grooves, holes the marble drops through, and landing
    spots for a marble from above."""
    moves = [(m["from"], m["to"]) for m in CATCHES[kind]["transitions"]]
    beside = lambda p: isinstance(p, str) and p.startswith("H")
    turn = -1 if kind.endswith("R") else 1
    cutters = [channel(path(a, b)) for a, b in tracks(kind)]
    for a, b in moves:
        if isinstance(a, int) and beside(b):
            cutters.append(channel(spiral_line(a, int(b[1]), turn)))
        elif beside(a) and isinstance(b, int):
            cutters.append(channel(landing_line(int(a[1]), b)))
    for a, b in moves:
        if beside(a):
            spot = ring_spot(int(a[1]))
            spot.z = 0
            shape = ([(0, -1), (0.5, -1), (0.5, 6), (0, 6)] if beside(b) else
                     [(0, FLOOR + 0.02), (0.36, FLOOR + 0.06), (0.6, FLOOR + 0.24), (0.66, TOP), (0.66, 6), (0, 6)])
            cutter = lathe(shape, DARK if beside(b) else ACCENT, pick(20, 10))
            cutter.data.transform(Matrix.Translation(spot))
            cutters.append(cutter)
    return [body(cutters)]


def starter(kind):
    sides = sorted(exits(kind))
    base = body([channel(spoke(s)) for s in sides] + [pocket([(0.5, FLOOR), (0.72, FLOOR + 0.2), (0.75, TOP)])])
    cap = lathe([(1.5, TOP - 0.05), (1.52, TOP + 0.3), (1.42, TOP + 0.62), (1.2, TOP + 0.86), (0.9, TOP + 0.97),
                 (0.72, TOP + 0.97), (0.72, TOP + 0.8), (0, TOP + 0.8)], ACCENT, pick(30, 12))
    cut(cap, *[tunnel(spoke(s, to=0.35), ACCENT, GROOVE + 0.06) for s in sides])
    return [base, soften(cap, 0.07)]


def starter_knob(kind):
    """The button of a starter, on the floor of its seat."""
    return [soften(lathe([(0.6, 0), (0.62, 0.42), (0.5, 0.56), (0.26, 0.62), (0, 0.63)], PALE, pick(22, 8)), 0.03)]


def arch(half, foot, top, bend=0.45):
    """The middle line of a bent bar standing across the track."""
    n = pick(5, 2)
    corner = [(half - bend + bend * math.cos(math.pi / 2 * k / n), 0, top - bend + bend * math.sin(math.pi / 2 * k / n))
              for k in range(n + 1)]
    right = [(half, 0, foot)] + corner
    return right + [(-x, y, z) for x, y, z in reversed(right)]


def catapult(kind):
    """The arm hangs from a bar across the track, a lever with two bands
    pulls it up."""
    _, _, top = PIVOTS["CatapultArm"]
    base = body([channel([side(0) * (EXIT + 0.5) + Vector((0, 0, FLOOR)), side(3) * 0.62 + Vector((0, 0, FLOOR))]),
                 box((0.62, 1.0, 1.2), (0, -1.45, TOP + 0.35), DARK)])
    parts = [base, tube(arch(1.3, TOP - 0.1, top), 0.17, PALE)]
    parts += [soften(lathe([(0.3, TOP - 0.05), (0.3, TOP + 0.12), (0.2, TOP + 0.16)], PALE, pick(14, 8)), 0.03)
              for _ in range(2)]
    for foot, x in zip(parts[-2:], (-1.3, 1.3)):
        moved(foot, (x, 0, 0))
    parts.append(moved(soften(box((0.95, 0.55, 0.3), (0, 0, 0), ACCENT), 0.08), (0, -1.75, TOP + 0.1), 0.25))
    parts += [tube([(x, -1.62, TOP + 0.2), (x * 0.8, -0.3, top - 0.1)], 0.035, POST, 5) for x in (-0.26, 0.26)]
    parts += [ball((x, y, TOP + 0.06), 0.36) for x in (-1.12, 1.12) for y in (-1.12, 1.12)]
    return parts


def catapult_arm(kind):
    """Hangs down from the bar, the scoop facing the marble."""
    long = ARMS["CatapultArm"]
    bar = moved(soften(lathe([(0.27, -0.72), (0.27, 0.72)], ACCENT, pick(16, 8)), 0.07), turn=math.pi / 2, axis="Y")
    beam = soften(slab([(-0.3, -0.16), (0.3, -0.16), (0.24, 0.16), (-0.24, 0.16)], -long + 0.5, 0, ACCENT), 0.07)
    return [bar, beam, soften(moved(cup(ACCENT), (0, 0, -long)), 0.05)]


def dipper(kind):
    """A low curve, and in front of the high side the stand of the scoop."""
    x, y, z = PIVOTS["DipperScoop"]
    parts = [body([channel(path(0, 2))])]
    out = math.hypot(x, y)
    for turn in (-1, 1):
        parts.append(facing(tube([(turn * 0.95, out + 0.3, TOP - 0.1), (turn * 0.95, out + 0.28, z - 0.4),
                                  (turn * 0.92, out + 0.12, z - 0.08), (turn * 0.75, out, z)], 0.17, PALE), 1))
    # The high half behind the scoop, and a curb that leads the marble out.
    back = [(R * math.cos(math.radians(a)) * 1.012, R * math.sin(math.radians(a)) * 1.012) for a in (180, 240)]
    corner = [Vector((x, y, 0)) for x, y in back]
    middle = (corner[0] + corner[1]) / 2
    along = (corner[1] - corner[0]).normalized()
    inward = -middle.normalized()
    foot = [corner[0], corner[0] + inward * 0.8 - along * 0.1, corner[1] + inward * 0.8 + along * 0.1, corner[1]]
    deck = slab([(p.x, p.y) for p in foot], 0.05, TOP + 0.6, BODY)
    way = 0 if kind == "DipperRight" else 2
    sign = 1 if (side(way) - middle).dot(along) < (side(way) - middle).dot(-along) else -1
    bend = [middle + inward * 0.86 + along * sign * t * 1.1 + inward * 0.7 * max(0, t) ** 2 for t in (-0.9, -0.45, 0, 0.45, 0.9)]
    line = [(p.x, p.y, TOP + 0.12) for p in bend]
    return parts + [soften(deck, 0.12), tube(line, 0.2, ACCENT), ball((middle.x * 0.82, middle.y * 0.82, TOP + 0.66), 0.4)]


def dipper_scoop(kind):
    """Stands upright, the scoop facing side 0."""
    long = ARMS["DipperScoop"]
    bar = moved(soften(lathe([(0.24, -0.72), (0.24, 0.72)], ACCENT, pick(16, 8)), 0.06), turn=math.pi / 2, axis="Y")
    arms = [tube([(t * 0.5, 0, 0), (t * 0.55, -0.12, long * 0.45), (t * 0.55, 0, long - 0.1)], 0.15, ACCENT)
            for t in (-1, 1)]
    return [bar] + arms + [soften(moved(cup(ACCENT, 0.75), (0, 0, long)), 0.05)]


def tip_tube(kind):
    """A ramp and the stand of a tube that fills from the side."""
    high = exits(kind)[1]
    base = body([channel([side(0) * (EXIT + 0.5) + Vector((0, 0, FLOOR)), side(3) * 1.55 + Vector((0, 0, FLOOR + 0.05))],
                         radius=0.62)])
    a, b = (Vector((R * 1.012 * math.cos(t), R * 1.012 * math.sin(t), 0)) for t in (0, math.radians(60)))
    ramp = slab([(p.x, p.y) for p in (a, b, side(1) * 1.0 + (b - a) * 0.3, side(1) * 1.0 - (b - a) * 0.3)],
                0.05, high + 0.45, BODY)
    cut(ramp, channel(spoke(1, high, to=0.5)))
    parts = [base, soften(ramp, 0.08)]
    x, y, z = PIVOTS["TipTubeShell"]
    for t in (-1, 1):
        parts.append(moved(soften(box((0.24, 0.55, z + 0.24 - TOP), (0, 0, 0), PALE), 0.08), (t * 0.86, y, (z + 0.14 + TOP) / 2)))
        pin = moved(lathe([(0.17, -0.2), (0.17, 0.2)], ACCENT, pick(12, 6)), turn=math.pi / 2, axis="Y")
        parts.append(moved(soften(pin, 0.04), (t * 0.9, y, z)))
    return parts


def tip_tube_shell(kind):
    """Open towards side 0, with a window for the marbles from side 1."""
    out, inn = 0.68, 0.53
    shell = lathe([(0, -1.75), (0.35, -1.72), (out - 0.08, -1.5), (out, -1.2), (out, 1.18), (out - 0.05, 1.25),
                   (inn, 1.25), (inn, -1.25), (0.3, -1.5), (0, -1.55)], ACCENT, pick(26, 12))
    moved(shell, turn=-math.pi / 2)
    cut(shell, box((1.4, 1.25, 1.1), (0.75, 0.72, 0.18), ACCENT))
    return [moved(soften(shell, 0.04), (0, -PIVOTS["TipTubeShell"][1], 0.04))]


def color_swap(kind):
    """A straight track, see `color_swap_shell`."""
    return [body([channel(path(0, 3))])]


def color_swap_shell(kind):
    """A ribbed shell over the middle of the track."""
    parts = []
    n = pick(18, 8)

    def shell(rows, role):
        verts = [Vector((a * math.cos(math.pi * k / n), y, TOP - 0.06 + h * math.sin(math.pi * k / n)))
                 for y, a, h in rows for k in range(n + 1)]
        m = n + 1
        faces = [(i * m + k, i * m + k + 1, (i + 1) * m + k + 1, (i + 1) * m + k)
                 for i in range(len(rows) - 1) for k in range(n)]
        faces += [(i * m + n, i * m, (i + 1) * m, (i + 1) * m + n) for i in range(len(rows) - 1)]
        faces += [tuple(range(m)), tuple((len(rows) - 1) * m + k for k in range(m))]
        obj = new_object(verts, faces, role)
        clean(obj)
        return cut(obj, tunnel(path(0, 3), POST, GROOVE + 0.08))

    def size(y, grow=0.0):
        f = math.sqrt(1 - (y / 2.05) ** 2)
        return y, 1.15 * f + grow, 1.12 * f + grow

    steps = pick(4, 2)
    middle = [size(-0.52 + 1.04 * k / steps, 0.09) for k in range(steps + 1)]
    parts.append(soften(shell(middle, ACCENT), 0.05))
    for t in (-1, 1):
        rows = [size(t * (0.45 + 0.62 * k / steps)) for k in range(steps + 1)]
        parts.append(soften(shell(rows, ACCENT), 0.05))
        rows = [size(t * (1.0 + 0.45 * k / steps), -0.09) for k in range(steps + 1)]
        parts.append(soften(shell(rows, ACCENT), 0.05))
    return [moved(p, (0, 0, -PIVOTS["ColorSwapShell"][2])) for p in parts]


def splitter(kind):
    """Two storeys with windows between them: a hatch on top, and two chutes
    that lead to opposite sides."""
    high = [s for s, h in exits(kind).items() if h > 1]
    up = exits(kind)[high[0]]
    base = body([channel(spoke(s, to=0.9)) for s in (0, 3)]
                + [lathe([(0, 0.2), (1.35, 0.2), (1.35, 6), (0, 6)], DARK, 6)])
    ring = body([channel(spoke(s, up, to=0.6)) for s in high]
                + [lathe([(0, 1), (1.3, 1), (1.3, 6), (0, 6)], DARK, 6)], up + TOP - FLOOR, up - 0.42)
    parts = [base, ring]
    for t in (1, -1):
        n = pick(8, 4)
        line = [(-0.32 * t * math.cos(math.pi / 2 * k / n), t * (0.15 + 1.45 * (k / n) ** 1.4),
                 up - 0.35 - (up - 1.05) * math.sin(math.pi / 2 * k / n)) for k in range(n + 1)]
        parts.append(tube(line, 0.56, ACCENT))
    for s in high:
        parts.append(facing(box((1.5, 0.08, up - TOP - 0.2), (0, 1.52, (up + TOP - 0.3) / 2), CLEAR), s))
    hatch = soften(prism(1.16, -0.09, 0.09, ACCENT), 0.05)
    mark = soften(box((0.16, 0.9, 0.08), (0, 0, 0.11), PALE), 0.02)
    for part in (hatch, mark):
        parts.append(moved(part, (0, 0, up - 0.02), math.radians(10)))
    return parts


def queue(kind):
    """Three tracks run down a slope into one."""
    out = exits(kind)
    slope = moved(box((9, 9, 4), (0, 0, 2), BODY), (0, 0, 1.2), -math.atan2(0.75, 4.2))
    return [body([slope] + [channel(path(a, b, out[a], out[b])) for a, b in tracks(kind) if b != 0 or a != 0], 1.7)]


def spinner(kind):
    disc = [(0.35, TOP + 0.42), (1.75, TOP + 0.5), (1.82, TOP + 0.58), (1.78, TOP + 0.7), (0.6, TOP + 0.74),
            (0.5, TOP + 0.95), (0.3, TOP + 1.0)]
    stem = lathe([(0.24, FLOOR), (0.24, TOP + 0.5)], POST, pick(14, 6))
    return [track_tile(kind), soften(lathe(disc, ACCENT), 0.02), soften(stem)]


# --- Shared shapes of the action pieces -----------------------------------


def storey(cutters, up):
    """An upper floor whose tracks lie at height `up`."""
    return body(cutters, up + TOP - FLOOR, up - 0.42)


def shaft(radius, low=0.1, corners=None):
    """A round or six-sided hole down through a floor, for cutting."""
    return lathe([(0, low), (radius, low), (radius, 14), (0, 14)], DARK, corners or pick(24, 12))


def windows(low, high):
    """Clear corners that carry an upper floor."""
    parts = []
    for k in range(6):
        a = math.radians(60 * k)
        parts.append(box((0.85, 0.09, high - low), (2.0 * math.cos(a), 2.0 * math.sin(a), (low + high) / 2),
                         CLEAR, a + math.pi / 2))
    return parts


def gutter(points, role=ACCENT, radius=GROOVE + 0.04, wall=0.11, ups=None, inner=None):
    """An open half pipe along a path, its floor on the points. `ups` turns
    its open side."""
    n = pick(7, 4)
    ring = [(radius * math.cos(math.pi + math.pi * k / n), radius + radius * math.sin(math.pi + math.pi * k / n))
            for k in range(n + 1)]
    thick = radius + wall
    ring += [(thick * math.cos(math.pi + math.pi * k / n), radius + thick * math.sin(math.pi + math.pi * k / n))
             for k in range(n, -1, -1)]
    m = len(ring)
    verts = []
    for i, p in enumerate(points):
        d = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
        up = ups[i] if ups else Vector((0, 0, 1))
        across = d.cross(up).normalized()
        up = Vector((0, 0, 1)) if ups is None else across.cross(d).normalized()
        verts += [p + across * u + up * v for u, v in ring]
    faces, roles = [], []
    for i in range(len(points) - 1):
        for k in range(m):
            faces.append((i * m + k, i * m + (k + 1) % m, (i + 1) * m + (k + 1) % m, (i + 1) * m + k))
            roles.append(inner if inner is not None and k < n else role)
    # Each end is a row of quads, as one bent face would fold over itself.
    for at, turn in ((0, False), ((len(points) - 1) * m, True)):
        for k in range(n):
            quad = (at + k, at + k + 1, at + m - 2 - k, at + m - 1 - k)
            faces.append(tuple(reversed(quad)) if turn else quad)
            roles.append(role)
    obj = new_object(verts, faces, role)
    for face, r in zip(obj.data.polygons, roles):
        face.material_index = r
    clean(obj)
    return soften(obj, 0.025, 50, rounds=1)


def coil(start, sides, low, high, radius):
    """A line that winds from side `start` over `sides` sides, from `low` to
    `high`."""
    steps = max(4, round(abs(sides) * pick(5, 2.5)))
    return [side(start + sides * k / steps) * radius + Vector((0, 0, low + (high - low) * k / steps))
            for k in range(steps + 1)]


def led_out(line, first, last):
    """A coil whose ends turn outwards to the tile's edge at two sides."""
    low, high = Vector((0, 0, line[0].z)), Vector((0, 0, line[-1].z))
    drop = pick(2, 1)
    return ([side(first) * EXIT + low, side(first) * 1.75 + low] + line[drop:-drop]
            + [side(last) * 1.75 + high, side(last) * EXIT + high])


def upright(outline, low, high, role):
    """A plate in the plane of side 0 and up, from `low` to `high` across."""
    obj = slab(outline, low, high, role)
    obj.data.transform(Matrix(((0, 0, 1, 0), (1, 0, 0, 0), (0, 1, 0, 0), (0, 0, 0, 1))))
    return obj


def chevron(at, role, size=1.0, toward=0):
    """A flat arrow that points to side `toward`."""
    points = [(-0.34, -0.2), (0, 0.06), (0.34, -0.2), (0.34, 0.02), (0, 0.28), (-0.34, 0.02)]
    obj = slab([(x * size, y * size) for x, y in points], -0.02, 0.035, role)
    return moved(facing(obj, toward), at)


def knob(at, radius=0.36, high=0.2):
    """A push button in a pale ring."""
    ring = lathe([(radius + 0.02, 0), (radius + 0.14, 0), (radius + 0.12, 0.1), (radius + 0.02, 0.1)], PALE,
                 pick(18, 8), closed=True)
    top = lathe([(radius, 0), (radius, high * 0.6), (radius * 0.75, high * 0.95), (0, high)], ACCENT, pick(18, 8))
    return [moved(soften(part, 0.02), at) for part in (ring, top)]


def lamp(at):
    return moved(soften(lathe([(0.15, -0.03), (0.15, 0.05), (0.08, 0.1), (0, 0.11)], CLEAR, pick(12, 6)), 0.01), at)


def crossbar(long, radius=0.26):
    """What an arm turns on, lying across the track."""
    return moved(soften(lathe([(radius, -long), (radius, long)], ACCENT, pick(16, 8)), 0.07),
                 turn=math.pi / 2, axis="Y")


def feet(half, at=0.0):
    return [moved(soften(lathe([(0.3, TOP - 0.05), (0.3, TOP + 0.12), (0.2, TOP + 0.16)], PALE, pick(14, 8)), 0.03),
                  (x, at, 0)) for x in (-half, half)]


def dead_end(entry, reach=0.62):
    """A tile whose track ends just behind the middle."""
    line = [side(entry) * (EXIT + 0.5) + Vector((0, 0, FLOOR)), side(entry + 3) * reach + Vector((0, 0, FLOOR))]
    return body([channel(line)])


def frame(top, half=1.3):
    """The bent bar an arm hangs from."""
    return [tube(arch(half, TOP - 0.1, top), 0.17, PALE)] + feet(half)


def hanging(name):
    """The scoop of an arm and the beam it hangs on, below the pivot."""
    beam = soften(slab([(-0.3, -0.16), (0.3, -0.16), (0.24, 0.16), (-0.24, 0.16)], -ARMS[name] + 0.5, 0.1, ACCENT), 0.07)
    return [crossbar(0.72), beam, soften(moved(cup(ACCENT), (0, 0, -ARMS[name])), 0.05)]


# --- Action pieces --------------------------------------------------------


def hammer(kind):
    return [track_tile(kind)] + frame(PIVOTS["HammerArm"][2])


def hammer_arm(kind):
    """A paddle in the track, and above the bar a steel ball that comes down
    behind the marble."""
    long = ARMS["HammerArm"]
    stem = soften(slab([(-0.24, -0.15), (0.24, -0.15), (0.24, 0.15), (-0.24, 0.15)], -0.75, long - 0.3, ACCENT), 0.06)
    paddle = soften(box((0.72, 0.3, 0.62), (0, 0, -0.98), ACCENT), 0.12)
    seat = moved(soften(lathe([(0.2, -0.42), (0.36, -0.3), (0.4, -0.12), (0.34, -0.1), (0, -0.25)], ACCENT, pick(18, 8)), 0.03),
                 (0, 0, long))
    return [crossbar(0.72), stem, paddle, seat, ball((0, 0, long), 0.4)]


def flip(kind):
    return [dead_end(0)] + frame(PIVOTS["FlipArm"][2], 1.25)


def flip_arm(kind):
    """A scoop, and a heavy roll on the other side of the bar."""
    roll = moved(soften(lathe([(0, -0.62), (0.44, -0.62), (0.44, 0.62), (0.3, 0.62), (0.3, 0.4), (0, 0.4)], ACCENT,
                              pick(20, 10)), 0.06), (0, -0.1, 0.62), -math.pi / 2 + 0.35)
    neck = soften(box((0.42, 0.3, 0.6), (0, 0, 0.25), ACCENT), 0.06)
    return hanging("FlipArm") + [roll, neck]


def cascade(kind):
    return [dead_end(0)] + frame(PIVOTS["CascadeArm"][2])


def cascade_arm(kind):
    """The scoop, and two steel balls on a fork as weights."""
    parts = hanging("CascadeArm")
    for t in (-1, 1):
        parts.append(tube([(t * 0.1, 0, 0.1), (t * 0.3, 0, 0.5), (t * 0.5, 0, 0.8)], 0.17, ACCENT))
        parts.append(moved(soften(lathe([(0.12, -0.42), (0.36, -0.28), (0.4, -0.08), (0.33, -0.06), (0, -0.25)], ACCENT,
                                        pick(16, 8)), 0.03), (t * 0.52, 0, 1.12)))
        parts.append(ball((t * 0.52, 0, 1.14), 0.38))
    return parts


def lever(kind):
    """The motor stands behind the arm like a wall."""
    wall = [(0.95, 2.1), (1.23, 2.13), (R * 1.01, 0), (1.23, -2.13), (0.95, -2.1)]
    high = 3.35
    stand = soften(upright([(-0.42, TOP - 0.1), (0.42, TOP - 0.1), (0.24, 2.45), (0, 2.6), (-0.24, 2.45)], -0.95, -0.6, PALE), 0.07)
    pin = moved(soften(lathe([(0.17, -0.95), (0.17, 1.0)], PALE, pick(14, 6)), 0.03), (0, 0, PIVOTS["LeverArm"][2]),
                math.pi / 2, "Y")
    return [dead_end(3), soften(slab(wall, 0.05, high, BODY), 0.09), stand, pin, lamp((1.6, 0, high))]


def lever_arm(kind):
    """A broad plate with two steel balls as weights."""
    long = ARMS["LeverArm"]
    outline = [(-0.24, 0.3 - long), (0.24, 0.3 - long), (0.4, -0.7), (0.95, 0.0), (1.1, 0.6), (0.85, 1.05), (0.4, 1.0),
               (0, 0.75), (-0.4, 1.0), (-0.85, 1.05), (-1.1, 0.6), (-0.95, 0.0), (-0.4, -0.7)]
    board = soften(upright(outline, -0.25, 0.3, ACCENT), 0.1)
    balls = [ball((-0.2, t * 0.68, 0.6), 0.4) for t in (-1, 1)]
    return [board, soften(moved(cup(ACCENT), (0, 0, -long)), 0.05)] + balls


def transfer(kind):
    """A plain tile with a stick in a socket."""
    parts = [body([lathe([(0, 0.45), (0.3, 0.45), (0.46, TOP), (0.46, 6), (0, 6)], DARK, pick(20, 10))])]
    socket = lathe([(0.28, 0.4), (0.4, 0.55), (0.38, TOP + 0.12), (0.26, TOP + 0.2), (0, TOP + 0.2)], PALE, pick(20, 10))
    parts.append(soften(socket, 0.04))
    for t in (-1, 1):
        parts += [chevron((t * 1.15, y, TOP), ACCENT, 0.85, 3) for y in (-0.45, 0, 0.45)]
    return parts


def transfer_arm(kind):
    long = ARMS["TransferArm"]
    stick = tube([(0, 0, 0), (0, 0, long - 0.9)], 0.11, CLEAR, pick(10, 5))
    sleeve = soften(lathe([(0.15, long - 1.25), (0.24, long - 1.2), (0.24, long - 0.75), (0.34, long - 0.62),
                           (0.72, long - 0.52), (0.76, long - 0.36), (0.68, long - 0.34), (0.35, long - 0.42),
                           (0, long - 0.44)], ACCENT, pick(24, 10)), 0.03)
    return [stick, sleeve]


def half_plate(sign, low, high, role):
    """The part of a hexagon beside a straight track."""
    points = [(0.64, R * 0.866), (R / 2, R * 0.866), (R, 0), (R / 2, -R * 0.866), (0.64, -R * 0.866)]
    return slab([(sign * x, y) for x, y in points], low, high, role)


def jumper(kind):
    floor = FLOOR - 0.13
    return [body([channel([side(0) * 2.6 + Vector((0, 0, floor)), side(3) * 2.6 + Vector((0, 0, floor))], radius=GROOVE + 0.14)],
                 top=0.5)]


def jumper_top(kind):
    """The half that jumps up: two plates with arrows and the track between."""
    line = [side(0) * EXIT + Vector((0, 0, FLOOR)), side(3) * EXIT + Vector((0, 0, FLOOR))]
    parts = [gutter(line, BODY, GROOVE + 0.02, 0.09, inner=DARK)]
    for t in (-1, 1):
        parts.append(soften(half_plate(t, 0.52, 0.84, ACCENT), 0.06))
        parts += [chevron((t * 1.35, y, 0.84), PALE, 0.95) for y in (-0.55, 0, 0.55)]
    parts.append(soften(box((0.26, 0.12, 0.34), (0, -0.5, 0.42), PALE), 0.04))
    return parts


def jumper_legs(kind):
    """The legs under the raised half, one unit long."""
    return [tube([(x, y, 0), (x, y, 1)], 0.13, PALE, pick(10, 5)) for x in (-1.35, 1.35) for y in (-0.8, 0.8)]


def trampoline(kind):
    """A mat in a white frame. Wedges below tilt it towards side 0."""
    setting = int(kind[-1])
    high, tilt = (0.35, 0.88, 1.47)[setting], math.radians((0, 4.5, 8.5)[setting])
    outer, inner = 2.36, 1.66
    lean = Matrix.Translation((0, 0, high)) @ Matrix.Rotation(-tilt, 4, "X")
    rim = lathe([(outer, -0.28), (outer, 0.26), (inner, 0.26), (inner, -0.28)], BODY, 6, closed=True)
    band = lathe([(inner + 0.02, -0.2), (inner + 0.02, 0.12), (inner - 0.09, 0.12), (inner - 0.09, -0.2)], ACCENT, 6, closed=True)
    sheet = lathe([(inner - 0.04, -0.1), (inner - 0.04, -0.03), (0, -0.03)], DARK, 6)
    parts = [soften(rim, 0.07), soften(band, 0.02), soften(sheet, 0.01)]
    if fine:
        for turn in range(3):
            for k in range(-3, 4):
                x = k * 0.42
                half = (inner * 0.866 - 0.05) if abs(x) < inner / 2 else (inner - abs(x)) * 1.732 - 0.05
                bar = box((0.045, 2 * half, 0.03), (x, 0, -0.015), PALE)
                parts.append(moved(bar, turn=math.radians(60 * turn), axis="Z"))
    for p in parts:
        p.data.transform(lean)
    slope = math.tan(tilt)
    for k in range(setting):
        r = 1.95
        ring = [(r * math.cos(math.tau * i / 6), r * math.sin(math.tau * i / 6)) for i in range(6)]
        at = lambda y, share: max(0.0, (high - 0.29 - y * slope) * share)
        low, top = k / setting, (k + 1) / setting
        verts = [Vector((x, y, at(y, low) + (0.03 if k else 0))) for x, y in ring] + [Vector((x, y, at(y, top) - 0.02)) for x, y in ring]
        faces = [tuple(reversed(range(6))), tuple(range(6, 12))] + [(i, (i + 1) % 6, 6 + (i + 1) % 6, 6 + i) for i in range(6)]
        wedge = new_object(verts, faces, ACCENT)
        clean(wedge)
        parts.append(soften(wedge, 0.03))
    return parts


def magnet_cannon(kind):
    """A white hood across the track, with the magnet inside."""
    n = pick(18, 9)
    outer = [(1.95 * math.cos(math.pi * k / n), TOP - 0.05 + 1.12 * math.sin(math.pi * k / n) ** 1.5) for k in range(n + 1)]
    hole = GROOVE + 0.38
    inner = [(hole * math.cos(math.pi * k / n), TOP - 0.05 + (hole - 0.18) * math.sin(math.pi * k / n)) for k in range(n, -1, -1)]
    hood = soften(sweep([Vector((0, 0.62, 0)), Vector((0, -0.62, 0))], outer + inner, PALE), 0.1)
    middle = FLOOR + GROOVE
    ring = lathe([(0.45, -0.34), (hole + 0.03, -0.34), (hole + 0.03, 0.34), (0.45, 0.34)], ACCENT, pick(24, 12), closed=True)
    ring = moved(ring, (0, 0, middle), math.pi / 2)
    magnet = moved(lathe([(0.42, -0.14), (0.42, 0.14)], STEEL, pick(16, 8)), (0, 0, FLOOR + 0.42), math.pi / 2)
    balls = [ball(side(3) * d + Vector((0, 0, FLOOR + MARBLE))) for d in (0.58, 1.42)]
    return [track_tile(kind), hood, soften(ring, 0.03), soften(magnet, 0.03)] + balls


def loop(kind):
    """A ribbon that climbs from side 0, turns over and leaves at side 3."""
    size, apart = DIM["loopRadius"], 0.6
    n = pick(32, 14)
    points, ups = [], []
    for t in (0, 0.4, 0.75):
        points.append(Vector((-apart * t * t * (3 - 2 * t), 1.72 - 1.72 * t, FLOOR + 0.02)))
        ups.append(Vector((0, 0, 1)))
    for k in range(n + 1):
        a = math.tau * k / n
        points.append(Vector((apart * (2 * k / n - 1), -size * math.sin(a), FLOOR + size * (1 - math.cos(a)))))
        ups.append(Vector((0, math.sin(a), math.cos(a))))
    for p in [points[2], points[1], points[0]]:
        points.append(Vector((-p.x, -p.y, p.z)))
        ups.append(Vector((0, 0, 1)))
    base = body([channel(spoke(0, to=1.2)), channel(spoke(3, to=1.2)), lathe([(0, 0.1), (1.85, 0.1), (1.85, 6), (0, 6)], DARK)])
    return [base, gutter(points, ACCENT, GROOVE, 0.1, ups)]


def volcano(kind):
    """A mound with three seats for marbles and a way in below."""
    sides = sorted(exits(kind))
    base = body([channel(spoke(s)) for s in sides] + [pocket([(0.6, FLOOR), (0.9, FLOOR + 0.2), (0.95, TOP)])])
    mound = lathe([(1.95, TOP - 0.05), (1.88, TOP + 0.16), (1.5, TOP + 0.5), (1.0, TOP + 0.86), (0.72, TOP + 1.0),
                   (0.5, TOP + 0.98), (0.4, TOP + 0.6), (0, TOP + 0.5)], ACCENT, pick(30, 12))
    seats = [side(s) * 1.12 + Vector((0, 0, TOP + 0.62)) for s in (1, 3, 5)]
    cut(mound, *[tunnel(spoke(s, to=0.35), ACCENT, GROOVE + 0.05) for s in sides],
        *[ball(p, MARBLE + 0.07, ACCENT) for p in seats])
    return [base, soften(mound, 0.05)] + [ball(p, 0.4) for p in seats]


def helix(kind):
    """Two floors with slides that wind half way round between them."""
    up = max(e["height"] for e in TILES[kind]["exits"])
    base = body([channel(spoke(s, to=0.9)) for s in range(6)] + [shaft(1.3, 0.2)])
    top = storey([channel(spoke(s, up, to=0.9)) for s in range(6)] + [shaft(1.42, 1)], up)
    parts = [base, top] + windows(TOP - 0.05, up - 0.4)
    for s in (0, 2, 4):
        parts.append(gutter(coil(s, 3, up - 0.12, FLOOR + 0.02, 0.98), wall=0.09))
    hub = lathe([(0.3, FLOOR), (0.3, up), (0.24, up + 0.42), (0, up + 0.52)], ACCENT, pick(16, 8))
    parts.append(soften(hub, 0.03))
    for s in range(6):
        fin = slab([(-0.08, 0.1), (0.08, 0.1), (0.05, 1.38), (-0.05, 1.38)], up - 0.1, up + 0.42, ACCENT)
        parts.append(moved(facing(soften(fin, 0.03), s), turn=math.radians(30), axis="Z"))
    return parts


def turntable(kind):
    """Two floors around a disc that turns, see `turntable_disc`."""
    up = max(e["height"] for e in TILES[kind]["exits"])
    base = body([channel(spoke(s, to=0.9)) for s in range(6)] + [shaft(1.3, 0.2)])
    top = storey([channel(spoke(s, up, to=1.2)) for s in range(6)] + [shaft(1.62, 1)], up)
    return [base, top] + windows(TOP - 0.05, up - 0.4)


def turntable_disc(kind):
    """One lane across, a hole at each of the other four sides."""
    up = max(e["height"] for e in TILES["Turntable"]["exits"])
    disc = lathe([(1.56, up - 0.34), (1.56, up + 0.42), (0, up + 0.42), (0, up - 0.34)], ACCENT, pick(36, 18))
    holes = []
    for s in (1, 2, 4, 5):
        hole = shaft(0.5, 1, pick(16, 8))
        holes.append(moved(hole, side(s) * 1.12))
    cut(disc, channel([side(0) * 2.2 + Vector((0, 0, up)), side(3) * 2.2 + Vector((0, 0, up))], ACCENT), *holes)
    drum = lathe([(0.35, FLOOR + 0.05), (0.62, FLOOR + 0.3), (0.95, up - 0.8), (1.45, up - 0.34), (0, up - 0.34)], ACCENT, pick(24, 10))
    parts = [soften(disc, 0.05), soften(drum, 0.04)]
    for s in range(6):
        vane = slab([(-0.06, 0.4), (0.06, 0.4), (0.06, 1.15), (-0.06, 1.15)], FLOOR + 0.12, up - 0.6, ACCENT)
        parts.append(moved(facing(soften(vane, 0.02), s), turn=math.radians(30), axis="Z"))
    return parts


def mixer(kind):
    """A bowl on top, and three ways out below it."""
    low = [e["side"] for e in TILES[kind]["exits"] if e["height"] < 1]
    high = [e["side"] for e in TILES[kind]["exits"] if e["height"] > 1]
    up = max(e["height"] for e in TILES[kind]["exits"])
    base = body([channel(spoke(s, to=0.6)) for s in low] + [shaft(1.15, 0.2)])
    bowl = lathe([(0, 1), (0.5, 1), (0.5, up - 0.12), (1.0, up + 0.04), (1.5, up + 0.22), (1.62, up + TOP - FLOOR), (1.62, 14), (0, 14)], DARK)
    top = storey([channel(spoke(s, up, to=1.1)) for s in high] + [bowl], up)
    rim = collar(1.6, 1.84, up + 0.4, up + 0.72, high, PALE)
    return [base, top, rim] + windows(TOP - 0.05, up - 0.4)


def mixer_wheel(kind):
    """A turning drum with one chute, towards side 1."""
    up = max(e["height"] for e in TILES["MixerSameExits"]["exits"])
    drum = lathe([(1.1, FLOOR + 0.02), (1.1, up - 0.55), (0.98, up - 0.46), (0, up - 0.46), (0, FLOOR + 0.02)], ACCENT, pick(30, 14))
    room = channel([side(4) * 0.3 + Vector((0, 0, FLOOR + 0.3)), side(1) * 0.6 + Vector((0, 0, FLOOR + 0.08)),
                    side(1) * 1.8 + Vector((0, 0, FLOOR))], ACCENT, GROOVE + 0.05)
    cut(drum, room)
    return [soften(drum, 0.07)]


def carousel(kind):
    """Two floors of six openings: high ones lead in, low ones out."""
    heights = {}
    for e in TILES[kind]["exits"]:
        heights.setdefault(e["height"] > 1.5, {})[e["side"]] = e["height"]
    low, high = heights[False], heights[True]
    up = min(high.values())
    base = body([channel(spoke(s, h, to=1.15)) for s, h in low.items()] + [shaft(1.42, 0.2)], TOP + 0.2)
    top = storey([channel(spoke(s, h, to=1.15)) for s, h in high.items()] + [shaft(1.42, 1)], up + 0.2)
    return [base, top] + windows(TOP + 0.1, up - 0.25)


def carousel_wheel(kind):
    """Two wheels with six seats each on one axle."""
    up = min(e["height"] for e in TILES["CarouselSameExits"]["exits"] if e["height"] > 1.5)
    parts = [soften(lathe([(0.24, 0.3), (0.24, up + 0.9)], PALE, pick(14, 6)), 0.03)]
    for z in (FLOOR, up):
        wheel = lathe([(0.9, z + 0.02), (1.32, z + 0.1), (1.32, z + 0.72), (1.0, z + 0.92), (0.4, z + 1.0), (0, z + 1.0), (0, z + 0.02)],
                      ACCENT, pick(36, 18))
        cut(wheel, *[ball(side(s) * 1.32 + Vector((0, 0, z + MARBLE + 0.04)), 0.52, ACCENT) for s in range(6)])
        parts.append(soften(wheel, 0.04))
    return parts


def bridge(kind):
    """A straight track between two steel balls in dips. The chain of links
    hangs on the edge of side 0, see `bridge_link`."""
    dips = [ball((t * 1.32, -0.25, TOP + 0.1), MARBLE + 0.07, BODY) for t in (-1, 1)]
    parts = [body([channel(path(0, 3))] + dips)]
    parts += [ball((t * 1.32, -0.25, TOP + 0.08)) for t in (-1, 1)]
    x, y, z = PIVOTS["BridgeLink"]
    for t in (-1, 1):
        lug = upright([(1.95, z - 0.14), (y, z - 0.14), (y + 0.09, z), (y, z + 0.14), (1.95, z + 0.14)],
                      t * 0.68 - 0.055, t * 0.68 + 0.055, ACCENT)
        parts.append(soften(lug, 0.02))
    return parts


def bridge_link(kind):
    """A short trough from its hinge towards side 0. The walls slope at both
    ends, so that the links can fold over their open side."""
    long = DIM["bridgeLink"]
    last = kind == "BridgeEnd"
    outline = [(0.1, -0.13), (long - 0.1, -0.13), (long - 0.06, 0.04), (long - 0.42, 0.56), (0.42, 0.56), (0.06, 0.04)]
    trough = upright(outline, -0.6, 0.6, ACCENT)
    cut(trough, channel([Vector((0, -0.5, 0)), Vector((0, long + 0.5, 0))], ACCENT, GROOVE))
    parts = [soften(trough, 0.045)]
    for y in (0.62, long / 2, long - 0.62):
        rib = lathe([(0.6, -0.05), (0.66, -0.05), (0.66, 0.05), (0.6, 0.05)], ACCENT, pick(24, 12), closed=True)
        moved(rib, turn=math.pi / 2)
        moved(rib, (0, y, GROOVE))
        cut(rib, box((3, 3, 3), (0, y, GROOVE + 1.42), ACCENT))
        if fine:
            parts.append(rib)
        else:
            bpy.data.objects.remove(rib)
    for t in (-1, 1):
        eye = lathe([(0.15, -0.05), (0.15, 0.05)], ACCENT, pick(14, 6))
        parts.append(soften(moved(moved(eye, turn=math.pi / 2, axis="Y"), (t * 0.55, 0, 0)), 0.02))
        parts.append(soften(box((0.1, 0.34, 0.2), (t * 0.55, 0.15, 0), ACCENT), 0.02))
        if last:
            claw = upright([(long - 0.3, -0.1), (long, -0.1), (long + 0.24, 0.04), (long + 0.24, 0.3), (long + 0.1, 0.16), (long - 0.3, 0.2)],
                           t * 0.5 - 0.06, t * 0.5 + 0.06, ACCENT)
            parts.append(soften(claw, 0.03))
        else:
            eye = lathe([(0.15, -0.055), (0.15, 0.055)], ACCENT, pick(14, 6))
            parts.append(soften(moved(moved(eye, turn=math.pi / 2, axis="Y"), (t * 0.68, long, 0)), 0.02))
            parts.append(soften(box((0.18, 0.4, 0.2), (t * 0.64, long - 0.25, 0), ACCENT), 0.02))
    return parts


def seat_ring():
    """A clear open hexagon that a stacker or a tile sits in."""
    r = DIM["stackerRadius"]
    return soften(lathe([(r - 0.18, 0), (1.95, 0), (1.95, STACKER), (r + 0.08, STACKER), (r + 0.08, STACKER - 0.13),
                         (r - 0.18, STACKER - 0.13)], CLEAR, 6, closed=True), 0.03)


def double_balcony(kind):
    """Two rings with a short neck. The second one is over side 0."""
    apart = 2 * EDGE
    neck = 1.95 * math.sqrt(3) / 2 - 0.03
    return [seat_ring(), moved(seat_ring(), side(0) * apart),
            soften(box((0.95, apart - 2 * neck, STACKER - 0.08), (0, apart / 2, STACKER / 2), CLEAR), 0.03)]


def balcony(kind):
    """A ring whose corner reaches to a wall and holds on with a clip."""
    wall = 1.5 * DIM["cellRadius"] - 0.15
    arm = slab([(1.85, -0.34), (wall - 0.3, -0.34), (wall, -0.2), (wall, 0.2), (wall - 0.3, 0.34), (1.85, 0.34)], 0.06, STACKER - 0.06, CLEAR)
    hook = slab([(2.15, -0.2), (wall - 0.2, -0.2), (wall + 0.12, 0), (wall - 0.2, 0.2), (2.15, 0.2)], STACKER - 0.12, STACKER + 0.06, POST)
    return [seat_ring(), soften(arm, 0.03), soften(hook, 0.04)]


def zipline(kind):
    """The bent bar the rope is tied to. At the start hangs the heavy ball."""
    top = FLOOR + DIM["zipMasts"][0 if kind == "ZiplineStart" else 1]
    y = -DIM["zipMastOut"]
    base = dead_end(0, 0.2 if kind == "ZiplineEnd" else 0.75)
    bar = moved(tube(arch(1.35, TOP - 0.1, top), 0.17, PALE), (0, y, 0))
    clamp = soften(box((0.55, 0.62, 0.5), (0, y - 0.05, top), ACCENT), 0.1)
    parts = [base, bar, clamp] + feet(1.35, y)
    if kind == "ZiplineStart":
        parts.append(tube([(0, y - 0.1, top - 0.1), (0, y + 0.1, 1.4)], 0.13, ACCENT))
        parts.append(ball((0, y + 0.12, 1.22), 0.5))
        parts.append(moved(soften(lathe([(0.24, 0), (0.42, 0.06), (0.3, 0.3), (0.16, 0.36)], ACCENT, pick(16, 8)), 0.03), (0, y + 0.12, 1.5)))
    else:
        parts.append(ball(Vector((0, 0.1, FLOOR + MARBLE))))
    return parts


def spout(s, z, radius, long=1.45):
    """A clear half pipe that leads out of a tube at side `s`."""
    line = [side(s) * 0.2 + Vector((0, 0, z)), side(s) * (0.6 + long) + Vector((0, 0, z))]
    return gutter(line, CLEAR, radius, 0.08)


def clear_tube(low, high, inner=0.56, outer=0.68, role=CLEAR):
    return lathe([(inner, low), (outer, low), (outer, high), (inner, high)], role, pick(20, 10), closed=True)


def lift(kind):
    """A clear tube on a pump with its button beside it."""
    up = exits(kind)[3]
    base = body([channel(spoke(0)), pocket([(0.5, FLOOR), (0.7, FLOOR + 0.1), (0.74, TOP)])])
    parts = [base]
    foot = clear_tube(TOP - 0.05, TOP + 1.1)
    cut(foot, tunnel(spoke(0, to=0.2), CLEAR, GROOVE + 0.02))
    parts += [foot, soften(lathe([(0.5, FLOOR - 0.02), (0.44, FLOOR + 0.05), (0, FLOOR + 0.05)], ACCENT, pick(16, 8)), 0.01)]
    count = 1 if kind == "LiftSmall" else 2
    for k in range(count):
        low = TOP + 1.05 + (up - TOP - 1.05) * k / count
        high = TOP + 1.05 + (up - TOP - 1.05) * (k + 1) / count
        parts.append(clear_tube(low, high + 0.05))
        parts.append(clear_tube(low - 0.06, low + 0.22, 0.67, 0.78, PALE))
    head = clear_tube(up - 0.02, up + 1.05)
    cut(head, tunnel(spoke(3, up, to=0.2), CLEAR, GROOVE + 0.03))
    parts += [head, spout(3, up, GROOVE)]
    return parts + knob((1.55, -0.35, TOP), 0.4, 0.26)


def screw(kind):
    """A slide that winds down around a column to side 3."""
    out = exits(kind)
    entry = next(s for s in out if s != 3)
    up, sides = out[entry], DIM["coils"][kind]
    r = DIM["coilRadius"]
    base = body([channel(spoke(3, to=0.9)), shaft(1.98, FLOOR - 0.12)])
    line = coil(3, -sides, FLOOR, up, r)
    parts = [base, gutter(led_out(line, 3, entry))]
    column = lathe([(0.62, FLOOR - 0.15), (0.62, up + 0.1), (0.5, up + 0.45), (0.2, up + 0.55), (0, up + 0.55)], ACCENT, pick(20, 10))
    parts.append(soften(column, 0.05))
    if up > 2:
        for s in (entry + 1.6, entry + 4.4):
            parts.append(tube([side(s) * 2.12 + Vector((0, 0, 0.6)), side(s) * 2.12 + Vector((0, 0, up - 0.6))], 0.1, PALE))
    return parts


def elevator(kind):
    """A tower with a ramp around it that climbs from side 3 to side 2."""
    up, sides = exits(kind)[2], DIM["coils"][kind]
    r = DIM["coilRadius"]
    base = body([channel(spoke(3, to=0.9)), shaft(1.98, FLOOR - 0.12)])
    line = coil(3, sides, FLOOR, up, r)
    parts = [base, gutter(led_out(line, 3, 2), PALE)]
    cap = lathe([(0.95, up + 0.62), (0.95, up + 0.8), (0.8, up + 0.92), (0, up + 0.92)], BODY, pick(24, 10))
    parts += [soften(cap, 0.04), lamp((0, 0, up + 0.92))]
    back = [side(2.6) * 2.15, side(2.4) * 2.15, side(2.4) * 1.0, side(2.6) * 1.0]
    parts.append(soften(slab([(p.x, p.y) for p in back], 0.4, up - 0.2, BODY), 0.05))
    return parts


def elevator_drum(kind):
    """Six ribs that push the marbles up the ramp."""
    up = exits("Elevator")[2]
    parts = [soften(lathe([(0.7, FLOOR), (0.7, up + 0.62)], BODY, pick(24, 10)), 0.04)]
    for s in range(6):
        rib = slab([(-0.1, 0.6), (0.1, 0.6), (0.07, 0.94), (-0.07, 0.94)], FLOOR + 0.05, up + 0.55, ACCENT)
        parts.append(facing(soften(rib, 0.04), s))
    return parts


def electric_cannon(kind):
    """A closed block with three openings and a button."""
    high = 1.62
    block = body([tunnel(path(2, 4), DARK, GROOVE + 0.02), tunnel(spoke(3, to=0.9), DARK, GROOVE + 0.02)], high)
    parts = [block] + knob((0.75, 1.2, high), 0.3) + [lamp((-0.75, 1.2, high))]
    return parts + [chevron((0, y, high), ACCENT, 1.05, 3) for y in (0.35, -0.2, -0.75)]


def vertical_cannon(kind):
    """A big wheel in a clear case, and a tube that can be turned."""
    out = next(e["side"] for e in TILES[kind]["exits"] if e["height"] > 1)
    up = 7.83
    base = body([channel(spoke(3))])
    wall = [(R, 0), (R / 2, R * 0.866), (0.72, R * 0.866), (0.72, -R * 0.866), (R / 2, -R * 0.866)]
    middle = 2.05
    parts = [base, soften(slab(wall, 0.05, 3.1, BODY), 0.09)]
    ring = lathe([(0.62, -0.45), (1.22, -0.45), (1.3, -0.35), (1.3, 0.35), (1.22, 0.45), (0.62, 0.45)], ACCENT, pick(32, 14), closed=True)
    parts.append(moved(soften(ring, 0.06), (0.05, 0, middle), math.pi / 2, "Y"))
    disc = lathe([(0, -0.52), (0.6, -0.52), (0.6, 0.6), (0, 0.6)], STEEL, pick(24, 10))
    parts.append(moved(soften(disc, 0.05), (0.05, 0, middle), math.pi / 2, "Y"))
    case = lathe([(1.32, -0.6), (1.5, -0.6), (1.5, 0.55), (1.32, 0.55)], CLEAR, pick(28, 12), closed=True)
    parts.append(moved(case, (0.05, 0, middle), math.pi / 2, "Y"))
    parts.append(clear_tube(3.4, up - 0.35))
    parts += [clear_tube(z, z + 0.24, 0.67, 0.8, PALE) for z in (3.35, up - 0.6)]
    n = pick(7, 4)
    elbow = [Vector((0, 0, up - 0.4))]
    elbow += [side(out) * 1.15 * (1 - math.cos(math.pi / 2 * k / n)) + Vector((0, 0, up - 0.4 + 0.86 * math.sin(math.pi / 2 * k / n)))
              for k in range(1, n + 1)]
    elbow.append(side(out) * EXIT + Vector((0, 0, up + 0.45)))
    pipe = tube(elbow, 0.66, CLEAR, pick(18, 8))
    parts.append(pipe)
    parts.append(moved(soften(lathe([(0.24, 0), (0.24, 1.0), (0.1, 1.15), (0, 1.16)], ACCENT, pick(14, 6)), 0.04), (1.55, 0, 3.05)))
    return parts


def dome_starter(kind):
    """A drum that holds the marbles, under a clear dome."""
    base = body([channel(spoke(0)), pocket([(1.6, FLOOR), (1.85, FLOOR + 0.2), (1.9, TOP)])])
    n = pick(30, 12)
    drum = lathe([(1.42, FLOOR + 0.02), (1.42, 1.62), (1.28, 1.78), (0.55, 1.86), (0.5, 1.74), (0, 1.74)], ACCENT, n)
    cut(drum, tunnel(spoke(0, to=0.6), ACCENT, GROOVE + 0.05))
    rows = pick(7, 4)
    dome = [(1.82, TOP - 0.02), (1.82, 1.35)]
    dome += [(1.82 * math.cos(math.pi / 2 * k / rows), 1.35 + 1.05 * math.sin(math.pi / 2 * k / rows)) for k in range(1, rows + 1)]
    shell = lathe(dome, CLEAR, n)
    cut(shell, tunnel(spoke(0, to=1.2), CLEAR, GROOVE + 0.06))
    ribs = [moved(facing(soften(box((0.2, 0.14, 0.95), (0, 1.44, 1.0), ACCENT), 0.04), s), turn=math.radians(30), axis="Z")
            for s in range(6)]
    return [base, soften(drum, 0.05), shell, collar(1.8, 2.0, TOP - 0.05, TOP + 0.14, [0], PALE)] + ribs


def finish_arena(kind):
    """A dish in a clear ring."""
    base = body([channel(spoke(3, to=0.9)), pocket([(1.3, FLOOR - 0.02), (1.7, FLOOR + 0.16), (1.75, TOP)])])
    dish = soften(lathe([(1.5, FLOOR - 0.02), (1.42, FLOOR + 0.12), (1.2, FLOOR + 0.06), (0, FLOOR + 0.03)], ACCENT, pick(30, 12)), 0.03)
    return [base, dish, collar(1.72, 1.86, TOP - 0.05, TOP + 0.75, [3], CLEAR), collar(1.84, 2.02, TOP - 0.05, TOP + 0.16, [3], ACCENT)]


def trigger(kind):
    """A straight track over a sensor with ribs."""
    line = [side(0) * 0.85 + Vector((0, 0, FLOOR + 0.015)), side(3) * 0.85 + Vector((0, 0, FLOOR + 0.015))]
    parts = [track_tile(kind), gutter(line, ACCENT, GROOVE - 0.04, 0.17)]
    for y in (-0.6, -0.2, 0.2, 0.6):
        for t in (-1, 1):
            parts.append(soften(box((0.2, 0.2, 0.16), (t * (GROOVE + 0.04), y, TOP + 0.08), ACCENT), 0.04))
    return parts + [lamp((1.5, 0.4, TOP))]


def dropdown_switch(kind):
    """A thick tile. Marbles come in on top, and the pointer shows whether
    they leave to the left or to the right below."""
    high = exits(kind)[3]
    top = high + TOP - FLOOR
    base = body([channel(spoke(3, high, to=0.3)), tunnel(spoke(1), DARK, GROOVE + 0.02), tunnel(spoke(5), DARK, GROOVE + 0.02),
                 lathe([(0, FLOOR), (0.45, FLOOR), (0.62, FLOOR + 0.2), (0.62, 6), (0, 6)], DARK, pick(20, 10))], top)
    lean = 0.45 if kind.endswith("Left") else -0.45
    blade = slab([(-0.24, 0.1), (0.24, 0.1), (0.18, -0.8), (0, -1.5), (-0.18, -0.8)], 0, 0.24, ACCENT)
    moved(blade, turn=lean, axis="Z")
    moved(blade, (0, 1.15, top - 0.02))
    pin = moved(lathe([(0.36, top - 0.05), (0.36, top + 0.32), (0.28, top + 0.4), (0, top + 0.4)], ACCENT, pick(18, 8)), (0, 1.15, 0))
    return [base, soften(blade, 0.05), soften(pin, 0.03), lamp((1.5, 0.3, top))]


def roofed_switch(kind):
    """A switch below a low roof."""
    rows = pick(5, 3)
    roof = lathe([(1.35 * math.cos(math.pi / 2 * k / rows), TOP - 0.05 + 0.85 * math.sin(math.pi / 2 * k / rows)) for k in range(rows + 1)],
                 ACCENT, pick(28, 12))
    cut(roof, *[tunnel(path(a, b), ACCENT, GROOVE + 0.04) for a, b in tracks(kind)])
    return [track_tile(kind), soften(roof, 0.04)]


def releaser(kind):
    """Three floors. The middle one holds marbles back and lets them go."""
    middle = next(e["side"] for e in TILES[kind]["exits"] if 1 < e["height"] < 4)
    second, third = 2.79, 5.31
    base = body([channel(path(3, 0)), channel(path(2, 0)), channel(path(4, 0))])
    floor = storey([channel(spoke(middle, second, to=0.5)), shaft(1.2, 1, 6)], second)
    top = storey([channel(path(0, 3, third, third)), shaft(0.56, 1)], third)
    parts = [base, floor, top] + windows(TOP - 0.05, second - 0.4) + windows(second + 0.4, third - 0.4)
    drum = lathe([(0.5, second - 0.5), (1.05, second - 0.2), (1.1, third - 1.0), (0.8, third - 0.6), (0, third - 0.6)], ACCENT, pick(24, 10))
    cut(drum, channel([side(middle) * 1.6 + Vector((0, 0, second)), side(middle + 3) * 0.1 + Vector((0, 0, second + 0.25))], ACCENT))
    parts.append(soften(drum, 0.06))
    chute = [side(middle + 3) * 0.2 + Vector((0, 0, second - 0.55)), Vector((0, 0, 1.55)), side(0) * 0.8 + Vector((0, 0, 0.9))]
    return parts + [gutter(chute, wall=0.09)]


def space_tube(kind):
    """A funnel, and a tube below it that leads the marble out to one side."""
    out = next(e for e in TILES[kind]["exits"] if e["height"] < 0)
    parts = funnel(kind)
    n = pick(8, 4)
    end = out["height"] + 0.5
    line = [Vector((0, 0, 0.1)), Vector((0, 0, end + 1.1))]
    line += [side(out["side"]) * 1.1 * (1 - math.cos(math.pi / 2 * k / n)) + Vector((0, 0, end + 1.1 - 1.1 * math.sin(math.pi / 2 * k / n)))
             for k in range(1, n + 1)]
    line.append(side(out["side"]) * 2.05 + Vector((0, 0, end)))
    pipe = tube(line, 0.66, ACCENT, pick(18, 8))
    cut(pipe, tube([line[0] + Vector((0, 0, 0.3))] + line[1:-1] + [line[-1] + side(out["side"]) * 0.4], 0.54, DARK, pick(18, 8)))
    return parts + [pipe]


def crown(kind):
    """A frame for SkyTrax pieces with a tooth at each corner."""
    tall = kind == "KstHs20"
    high = 0.34
    ring = lathe([(R * 0.98, 0), (R * 0.98, high), (1.7, high), (1.7, 0)], POST if not tall else PALE, 6, closed=True)
    parts = [soften(ring, 0.05)]
    for k in range(6 if tall else 0):
        a = math.radians(60 * k)
        tooth = prism(0.52, 0.1, 1.42, PALE, 6, top_radius=0.3)
        parts.append(moved(soften(tooth, 0.07), (1.92 * math.cos(a), 1.92 * math.sin(a), 0)))
    return parts


def light_base(kind):
    """A lamp in the footprint of a stacker."""
    r = DIM["stackerRadius"]
    case = lathe([(r - 0.05, 0), (r, 0.05), (r, 1.1), (r - 0.05, 1.15)], POST, 6)
    glass = lathe([(r - 0.12, 1.15), (r - 0.12, 1.38), (r - 0.2, 1.42), (0, 1.42)], CLEAR, 6)
    button = moved(moved(soften(lathe([(0.24, 0), (0.24, 0.1), (0.14, 0.15), (0, 0.15)], ACCENT, pick(16, 8)), 0.02), turn=-math.pi / 2),
                   (0, r * 0.866, 0.6))
    return [soften(case, 0.04), soften(glass, 0.03), button]


# --- Parts that are never part of a course's tiles ------------------------


def dark_case(high, inset=0.0):
    case = lathe([(R - 0.02, 0), (R - 0.02, high * 0.72), (R - 0.18, high), (1.6, high), (1.55, high - 0.08 + inset), (0, high - 0.08 + inset)],
                 POST, 6)
    return soften(case, 0.07)


def connect(kind):
    parts = [dark_case(1.5), moved(soften(prism(1.3, 0, 0.09, POST), 0.04), (0, 0, 1.42)), lamp((0, 0, 1.5))]
    return parts + knob((0, 1.88, 1.48), 0.2, 0.12)


def sound(kind):
    parts = [dark_case(1.6)]
    for q in range(-4, 5):
        for r in range(-4, 5):
            x, y = 0.3 * q, 0.346 * (r + q / 2)
            if max(abs(y), abs(y / 2 + 0.866 * x), abs(y / 2 - 0.866 * x)) < 1.18 and (fine or (q + r) % 2 == 0):
                parts.append(moved(lathe([(0.09, 0), (0.09, 0.05), (0, 0.05)], STEEL, 6), (x, y, 1.5)))
    for x in (-0.35, 0.35):
        parts += knob((x, 1.86, 1.58), 0.17, 0.12)
    return parts


def controller(kind):
    base = soften(prism(1.35, 0, 0.7, POST), 0.06)
    parts = [base]
    for a, role in ((90, BLUE), (210, RED), (330, GREEN)):
        at = (1.13 * math.cos(math.radians(a)), 1.13 * math.sin(math.radians(a)), 0)
        parts.append(moved(soften(prism(1.24, 0.35, 1.3, POST), 0.09), at))
        parts.append(moved(soften(prism(0.86, 1.2, 1.5, role, top_radius=0.74), 0.06), at))
    return parts


def dynamo(kind):
    """A tall block with a wheel of pushers in its front."""
    wall = [(0.35, R * 0.866), (R / 2, R * 0.866), (R, 0), (R / 2, -R * 0.866), (0.35, -R * 0.866)]
    base = body([channel([side(0) * 2.6 + Vector((0, 0, 1.35)), side(3) * 0.4 + Vector((0, 0, 1.35))])], 1.75)
    block = soften(slab(wall, 0.05, 5.0, BODY), 0.09)
    roof = soften(slab([(-0.25, 2.1), (0.4, 2.1), (0.4, -2.1), (-0.25, -2.1)], 4.3, 5.0, BODY), 0.08)
    middle = 2.75
    ring = lathe([(0.72, -0.2), (0.96, -0.2), (0.96, 0.2), (0.72, 0.2)], ACCENT, pick(30, 12), closed=True)
    parts = [base, block, roof, moved(soften(ring, 0.04), (-0.1, 0, middle), math.pi / 2, "Y")]
    for k in range(6):
        push = moved(soften(box((0.36, 0.24, 0.5), (0, 0, 1.12), ACCENT), 0.05), turn=math.radians(60 * k + 20))
        parts.append(moved(push, (-0.1, 0, middle)))
    return parts + [lamp((1.0, 0.8, 5.0))]


def turbo_lift(kind):
    """A wall with a slot, and a roll that carries the marble up."""
    wall = [(0.75, R * 0.866), (R / 2, R * 0.866), (R, 0), (R / 2, -R * 0.866), (0.75, -R * 0.866)]
    side_wall = [(-1.23, -2.13), (0.8, -2.13), (0.8, -1.65), (-1.35, -1.65)]
    parts = [dead_end(0, 0.9), soften(slab(wall, 0.05, 6.2, BODY), 0.09), soften(slab(side_wall, 0.05, 5.0, BODY), 0.08)]
    parts.append(box((0.04, 0.14, 4.0), (0.73, 0.2, 3.0), POST))
    for z, y in ((FLOOR + 0.62, 0.3), (5.35, -0.3)):
        roll = lathe([(0.52, -0.62), (0.66, -0.62), (0.66, 0.62), (0.52, 0.62)], ACCENT, pick(24, 10), closed=True)
        parts.append(moved(soften(roll, 0.03), (0, y, z), math.pi / 2))
    return parts


def stacker_angled(kind):
    r = 1.95
    ring = [(r * math.cos(math.tau * i / 6), r * math.sin(math.tau * i / 6)) for i in range(6)]
    verts = [Vector((x, y, 0)) for x, y in ring] + [Vector((x, y, 0.62 - 0.1 * y)) for x, y in ring]
    faces = [tuple(reversed(range(6))), tuple(range(6, 12))] + [(i, (i + 1) % 6, 6 + (i + 1) % 6, 6 + i) for i in range(6)]
    wedge = new_object(verts, faces, ACCENT)
    clean(wedge)
    cut(wedge, lathe([(0, 0.25), (1.2, 0.25), (1.2, 3), (0, 3)], ACCENT, 6))
    return [soften(wedge, 0.05)]


def clip(at=(0, 0, 0), size=1.0):
    """Two leaves and a back that hold SkyTrax pieces together."""
    parts = []
    for t in (-1, 1):
        leaf = upright([(-0.42 * size, 0), (0.42 * size, 0), (0.3 * size, 1.25 * size), (0.05 * size, 1.42 * size), (-0.18 * size, 1.25 * size)],
                       -0.1 * size, 0.1 * size, ACCENT)
        parts.append(moved(moved(soften(leaf, 0.05), turn=t * 0.45, axis="Z"), (t * 0.34 * size, 0, 0)))
    parts.append(soften(slab([(-0.3 * size, -0.3 * size), (0.3 * size, -0.3 * size), (0.3 * size, -0.12 * size), (-0.3 * size, -0.12 * size)],
                             0, 1.55 * size, ACCENT), 0.05))
    return [moved(p, at) for p in parts]


def connector(kind):
    return clip()


def sky_slide(kind):
    """A slide that bends to one side on its way down, with the clip that
    holds it."""
    turn = 1 if kind.endswith("L") else -1
    degrees, radius, fall = {"KstBernoulli": (75, 1.35, 1.5), "KstSlide60": (190, 1.05, 1.5), "KstSlide120": (240, 1.25, 1.9)}[kind[:-1]]
    steps = max(6, round(degrees / pick(14, 30)))
    line = [Vector((turn * radius * math.cos(math.radians(degrees * k / steps - degrees / 2)),
                    radius * math.sin(math.radians(degrees * k / steps - degrees / 2)),
                    fall * (1 - k / steps) + 0.12)) for k in range(steps + 1)]
    end = line[-1]
    back = Vector((end.x, end.y, 0)).normalized() * -0.75
    return [gutter(line)] + clip((end.x + back.x, end.y + back.y, 0.02), 0.62)


def basic(kind):
    hollow = pocket([(1.5, 0.14), (1.62, 0.2), (1.66, TOP)])
    if kind == "BasicClosed":
        return [body([hollow])]
    if kind == "BasicStraight":
        return [body([hollow, channel(path(0, 3))])]
    return [body([hollow] + [channel(path(s, s + 3)) for s in range(3)])]


def stacker(kind):
    high = STACKER * (2 if kind == "Stacker" else 1) - 0.02
    r = DIM["stackerRadius"]
    chamfer = 0.05
    column = lathe([(r - chamfer, 0), (r, chamfer), (r, high - chamfer), (r - chamfer, high)], PALE, 6)
    for face in column.data.polygons:
        face.use_smooth = False
    return [column]


def tower(kind):
    high = STACKER * DIM["towerStackers"]
    r = DIM["cellRadius"] * 0.94 * 0.9
    rows = [(r, 0), (r, 0.42), (r - 0.14, 0.5), (r - 0.14, high - 0.5), (r, high - 0.42), (r, high)]
    column = lathe(rows, PALE, 6)
    bands = []
    if kind == "StackerTowerOpened":
        for s in range(3):
            d = side(s)
            cut(column, box((1.2, 6, high - 1.7), Vector((0, 0, high / 2)), DARK, math.atan2(d.y, d.x) - math.pi / 2))
    else:
        for z in (high * 0.36, high * 0.64):
            band = lathe([(r - 0.2, z - 0.09), (r - 0.06, z - 0.05), (r - 0.06, z + 0.05), (r - 0.2, z + 0.09)], PALE, 6)
            bands.append(soften(band, 0.02))
    return [soften(column, 0.05)] + bands


def plate(kind):
    """One cell of a base plate or of a clear layer, on its underside."""
    r = DIM["cellRadius"] * (1.001 if kind == "PlateCell" else 0.985)
    inner = r * 0.9
    rows = [(r, 0), (r, STACKER), (inner, STACKER), (inner - 0.05, STACKER - 0.05), (0, STACKER - 0.05)]
    cell = lathe(rows, BODY, 6)
    for face in cell.data.polygons:
        face.use_smooth = False
        # The seat of a piece is a shade darker than the rim around it.
        if face.center.z > STACKER - 0.06 and face.center.xy.length < inner - 0.02:
            face.material_index = DARK
    return [cell]


def rail(kind):
    """A straight rail along +x, on the floor of the tracks it joins."""
    cells = {"RailShort": 2, "RailMedium": 3, "RailLong": 4}[kind]
    length = cells * 2 * EDGE - 2 * EXIT
    parts = []
    for s in (1, -1):
        n = pick(6, 4)
        rod = [(0.36 * s + 0.085 * math.cos(math.tau * (k + 0.5) / n), 0.11 + 0.085 * math.sin(math.tau * (k + 0.5) / n))
               for k in range(n)]
        line = [Vector((-0.25, 0, 0)), Vector((length + 0.25, 0, 0))]
        parts.append(soften(sweep(line, rod, PALE), 0))
    ties = round(length / 1.45)
    for k in range(ties + 1):
        x = length * k / ties
        parts.append(box((0.42 if k in (0, ties) else 0.16, 0.74, 0.07), (x, 0, 0.0), BODY))
    return parts


# Where the moving parts turn or slide, on the axes of this file.
PIVOTS = {name: (x, -z, y) for name, (x, y, z) in DIM["pivots"].items()}
# From there to the marble an arm carries, or to the ball of the hammer.
ARMS = DIM["arms"]
SPECIAL = {
    "Catapult": catapult, "DipperLeft": dipper, "DipperRight": dipper, "TipTube": tip_tube,
    "ColorSwapEmpty": color_swap, "ColorSwapPreloaded": color_swap, "Splitter": splitter, "Queue": queue,
    "SwitchLeft": switch, "SwitchRight": switch,
    "StraightTunnel": tunnel_tile, "CurveTunnel": tunnel_tile,
    "GoalBasin": finish, "GoalRail": finish, "KstFinish": finish,
    "Spiral": funnel, "ThreeEntranceFunnel": funnel,
    "Catch": catch, "KstMultiCatcher": catch, "Drop": drop, "Splash": splash, "KstGtDrop": funnel,
    "Starter": starter, "KstStarter": starter, "DomeStarter": dome_starter, "Spinner": spinner,
    "Cannon": magnet_cannon, "ElectricCannon": electric_cannon, "Volcano": volcano,
    "Hammer": hammer, "Flip": flip, "Cascade": cascade, "Lever": lever, "Transfer": transfer, "Jumper": jumper,
    "Trampolin0": trampoline, "Trampolin1": trampoline, "Trampolin2": trampoline, "Loop": loop,
    "Helix": helix, "Turntable": turntable, "MixerSameExits": mixer, "MixerOffsetExits": mixer,
    "CarouselSameExits": carousel, "CarouselOffsetExits": carousel, "Bridge": bridge,
    "ZiplineStart": zipline, "ZiplineEnd": zipline, "LiftSmall": lift, "LiftLarge": lift,
    "ScrewSmall": screw, "ScrewMedium": screw, "ScrewLarge": screw, "Elevator": elevator,
    "FinishArena": finish_arena, "Trigger": trigger, "FinishTrigger": trigger, "SwitchTunnel": roofed_switch,
    "DropdownSwitchLeft": dropdown_switch, "DropdownSwitchRight": dropdown_switch,
    "SpaceTubeAligned": space_tube, "SpaceTubeUnaligned": space_tube,
    "DoubleBalcony": double_balcony, "KstHs5": crown, "KstHs20": crown, "LightBase": light_base,
}
SPECIAL.update({f"VerticalCannon{turn}": vertical_cannon for turn in range(0, 360, 60)})
SPECIAL.update({f"Releaser{setting}": releaser for setting in range(1, 5)})
SPECIAL.update({kind: sky_tile for kind, entry in CATCHES.items() if kind.startswith("Kst") and any(
    str(m["from"]).startswith("H") and m["to"] != "M" for m in entry.get("transitions", []))})
PARTS = {
    "StarterKnob": starter_knob, "CatapultArm": catapult_arm, "DipperScoop": dipper_scoop,
    "HammerArm": hammer_arm, "FlipArm": flip_arm, "CascadeArm": cascade_arm, "LeverArm": lever_arm,
    "TransferArm": transfer_arm, "JumperTop": jumper_top, "JumperLegs": jumper_legs,
    "TurntableDisc": turntable_disc, "MixerWheel": mixer_wheel, "CarouselWheel": carousel_wheel,
    "ElevatorDrum": elevator_drum, "SwitchBlade": switch_blade, "TipTubeShell": tip_tube_shell, "BridgeLink": bridge_link, "BridgeEnd": bridge_link, "Balcony": balcony, "ColorSwapShell": color_swap_shell,
    "Connect": connect, "Sound": sound, "Controller": controller, "Dynamo": dynamo, "TurboLift": turbo_lift,
    "StackerAngled": stacker_angled, "Connector": connector,
    "KstBernoulliL": sky_slide, "KstBernoulliR": sky_slide, "KstSlide60L": sky_slide, "KstSlide60R": sky_slide,
    "KstSlide120L": sky_slide, "KstSlide120R": sky_slide,
    "BasicOpen": basic, "BasicClosed": basic, "BasicStraight": basic,
    "Stacker": stacker, "StackerSmall": stacker,
    "StackerTowerClosed": tower, "StackerTowerOpened": tower,
    "PlateCell": plate, "LayerCell": plate,
    "RailShort": rail, "RailMedium": rail, "RailLong": rail,
}
# Tile kinds that are holders or stackers, drawn by the site itself.
SKIP = ("LightStacker", "StackerBatch")
# Tiles that are nothing but track, so the site adds no mechanism to them.
TRACK_ONLY = ("Curve", "Cross", "Threeway", "TwoWay", "DoubleSmallCurve", "DoubleBigCurve", "TripleSmallCurve",
              "MultiJunction", "StraightCurve", "CurveCrossing", "FlexibleTwoInOne", "TwoInOneSmallCurve", "RibbonCurve",
              "SwitchTunnel", "K120", "K2In1", "K3In1", "KBoomerang", "KCrossing", "KCurve", "KJump",
              "Kst2In1", "Kst3In1")


def builders():
    out = {}
    for kind in TILES:
        if kind in SPECIAL:
            out[kind] = (SPECIAL[kind], True)
        elif kind not in PARTS and not kind.startswith(SKIP) and TILES[kind].get("exits"):
            out[kind] = (lambda k: [track_tile(k)], kind.startswith(TRACK_ONLY))
    for kind, make in PARTS.items():
        out[kind] = (make, True)
    return dict(sorted(out.items()))


# --- Output ---------------------------------------------------------------


def join(parts):
    bpy.ops.object.select_all(action="DESELECT")
    for p in parts:
        p.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    if len(parts) > 1:
        bpy.ops.object.join()
    return parts[0]


def drop_hidden(obj, kind):
    """Takes off the underside, which the camera never sees unless the part
    turns."""
    import bmesh

    if kind.startswith("Rail") or kind in PIVOTS or kind == "BridgeEnd":
        return
    bm = bmesh.new()
    bm.from_mesh(obj.data)
    flat = [f for f in bm.faces if f.normal.z < -0.99 and max(v.co.z for v in f.verts) < 0.001]
    bmesh.ops.delete(bm, geom=flat, context="FACES")
    bm.to_mesh(obj.data)
    bm.free()


def corners(obj):
    """Per role, points (position, normal) and triangles, in the site's axes."""
    mesh = obj.data
    mesh.calc_loop_triangles()
    normals = mesh.corner_normals
    parts = {}
    for tri in mesh.loop_triangles:
        a, b, c = (mesh.vertices[v].co for v in tri.vertices)
        if (b - a).cross(c - a).length < 1e-5:
            continue
        role = mesh.materials[tri.material_index].name
        points, index, triangles = parts.setdefault(ROLES.index(role), ([], {}, []))
        for loop, vertex in zip(tri.loops, tri.vertices):
            p, n = mesh.vertices[vertex].co, normals[loop].vector
            key = (round(p.x * 4000), round(p.z * 4000), round(-p.y * 4000),
                   round(n.x * 127), round(n.z * 127), round(-n.y * 127))
            if key not in index:
                index[key] = len(points)
                points.append(key)
            triangles.append(index[key])
    return {role: (p, t) for role, (p, _, t) in sorted(parts.items())}


def write_model(kind, whole, levels):
    """
    u8 version, u8 whole (1 if the site adds no mechanism), u8 levels of detail.
    Per level: u8 parts. Per part: u8 role, u16 points, u16 corners, then the
    points' x, y, z as i16 in 1/2000 units, their normals' x, y, z as i8, and
    the corners' point numbers as i16. Each of these seven runs stores the
    difference to the value before, which packs better.
    """
    def run(values, code, size):
        out, last = bytearray(), 0
        for v in values:
            d = (v - last + size) % (2 * size) - size
            out += struct.pack(code, d)
            last = v
        return out

    data = bytearray(struct.pack("<BBB", 2, whole, len(levels)))
    for parts in levels:
        data += struct.pack("<B", len(parts))
        for role, (points, triangles) in parts.items():
            data += struct.pack("<BHH", role, len(points), len(triangles))
            for axis in range(3):
                data += run([round(p[axis] / 2) for p in points], "<h", 32768)
            for axis in range(3, 6):
                data += run([p[axis] for p in points], "<b", 128)
            data += run(triangles, "<h", 32768)
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / f"{kind}.bin").write_bytes(data)
    return len(data)


MATERIALS = {}


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    MATERIALS.clear()
    for name in ROLES:
        MATERIALS[name] = bpy.data.materials.new(name)


def build(kind, detailed=True):
    """The finished model of a piece as one object."""
    global fine
    fine = detailed
    make, _ = builders()[kind]
    obj = join(make(kind))
    drop_hidden(obj, kind)
    obj.name = kind
    return obj


def main():
    args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    known = builders()
    total = 0
    for kind in args or known:
        reset()
        levels = []
        for detailed in (True, False):
            levels.append(corners(build(kind, detailed)))
        size = write_model(kind, known[kind][1], levels)
        total += size
        counts = [sum(len(t) for _, t in level.values()) // 3 for level in levels]
        print(f"MODEL {kind:28} {counts[0]:5} {counts[1]:5} triangles {size:6} bytes")
    print(f"MODEL total {total} bytes")


if __name__ == "__main__":
    main()
