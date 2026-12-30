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
DIM = json.loads((ROOT / "tools/tiles/dimensions.json").read_text())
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
BODY, DARK, ACCENT, PALE, STEEL, POST, CLEAR = range(7)
ROLES = ("body", "dark", "accent", "pale", "steel", "post", "clear")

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
            for c in cutters:
                bpy.data.objects.remove(c)
            return soften(block, 0.055, 50, clamp=False)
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
    """The flipper lies across the branch it closes."""
    closed = 2 if kind == "SwitchLeft" else 4
    lean = math.radians(-24 if closed == 2 else 24)
    axis = side(3) * 1.0
    blade = [(-0.26, 0.3), (0.26, 0.3), (0.2, -0.7), (0.07, -1.75), (-0.07, -1.75), (-0.2, -0.7)]
    # The blade points from its pin near side 3 towards side 0.
    spin = Matrix.Rotation(lean, 3, "Z")
    n = len(blade)
    points = [spin @ Vector((x, -y, 0)) + axis for x, y in blade]
    verts = [p + Vector((0, 0, z)) for z in (FLOOR + 0.08, TOP + 0.3) for p in points]
    faces = [tuple(range(n)), tuple(reversed(range(n, 2 * n)))]
    faces += [(k, n + k, n + (k + 1) % n, (k + 1) % n) for k in range(n)]
    flipper = new_object(verts, faces, ACCENT)
    clean(flipper)
    pin = lathe([(0.4, TOP - 0.1), (0.4, TOP + 0.38), (0.33, TOP + 0.45)], ACCENT, pick(14, 8))
    pin.data.transform(Matrix.Translation(axis))
    return [track_tile(kind), soften(flipper, 0.03), soften(pin, 0.02)]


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
    sides = sorted(exits(kind))
    base = body([channel(spoke(s, to=1.2)) for s in sides]
                + [lathe([(0, -1), (0.55, -1), (0.55, 0.12), (0.8, 0.2), (1.25, 0.32), (1.6, 0.5), (1.68, TOP),
                          (1.68, 6), (0, 6)], DARK)])
    return [base, collar(1.66, 1.88, TOP - 0.05, TOP + 0.42, sides, ACCENT)]


def catch(kind):
    base = body([channel(spoke(0, to=0.3)),
                 pocket([(0.5, FLOOR), (1.3, FLOOR + 0.2), (1.7, TOP)])])
    return [base, collar(1.68, 1.9, TOP - 0.05, TOP + 0.62, [0], PALE, 0.95)]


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
    if kind == "DomeStarter":
        rows = pick(6, 4)
        dome = [(1.3 * math.cos(math.pi / 2 * k / rows), TOP - 0.05 + 1.2 * math.sin(math.pi / 2 * k / rows))
                for k in range(rows + 1)]
        cap = lathe(dome, ACCENT)
    else:
        cap = lathe([(1.5, TOP - 0.05), (1.52, TOP + 0.3), (1.42, TOP + 0.62), (1.2, TOP + 0.86), (0.9, TOP + 0.97),
                     (0.72, TOP + 0.97), (0.72, TOP + 0.8), (0, TOP + 0.8)], ACCENT, pick(30, 12))
    cut(cap, *[tunnel(spoke(s, to=0.35), ACCENT, GROOVE + 0.06) for s in sides])
    parts = [base, soften(cap, 0.07)]
    return parts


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
    long = PIVOTS["CatapultArm"][2] - FLOOR - MARBLE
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
    long = DIM["dipperArm"]
    bar = moved(soften(lathe([(0.24, -0.72), (0.24, 0.72)], ACCENT, pick(16, 8)), 0.06), turn=math.pi / 2, axis="Y")
    arms = [tube([(t * 0.5, 0, 0), (t * 0.55, -0.12, long * 0.45), (t * 0.55, 0, long - 0.1)], 0.15, ACCENT)
            for t in (-1, 1)]
    return [bar] + arms + [soften(moved(cup(ACCENT, 0.75), (0, 0, long)), 0.05)]


def tip_tube(kind):
    """A tube on two pins that fills from the side and tips over the exit."""
    high = exits(kind)[1]
    base = body([channel([side(0) * (EXIT + 0.5) + Vector((0, 0, FLOOR)), side(3) * 1.55 + Vector((0, 0, FLOOR + 0.05))],
                         radius=0.62)])
    a, b = (Vector((R * 1.012 * math.cos(t), R * 1.012 * math.sin(t), 0)) for t in (0, math.radians(60)))
    ramp = slab([(p.x, p.y) for p in (a, b, side(1) * 1.0 + (b - a) * 0.3, side(1) * 1.0 - (b - a) * 0.3)],
                0.05, high + 0.45, BODY)
    cut(ramp, channel(spoke(1, high, to=0.5)))
    parts = [base, soften(ramp, 0.08)]
    out, inn = 0.68, 0.53
    shell = lathe([(0, -1.75), (0.35, -1.72), (out - 0.08, -1.5), (out, -1.2), (out, 1.18), (out - 0.05, 1.25),
                   (inn, 1.25), (inn, -1.25), (0.3, -1.5), (0, -1.55)], ACCENT, pick(26, 12))
    moved(shell, turn=-math.pi / 2)
    cut(shell, box((1.4, 1.25, 1.1), (0.75, 0.72, 0.18), ACCENT))
    lift = high + MARBLE - 0.08
    parts.append(moved(soften(shell, 0.04), (0, 0, lift), math.radians(9)))
    for t in (-1, 1):
        parts.append(moved(soften(box((0.24, 0.55, lift + 0.2 - TOP), (0, 0, 0), PALE), 0.08),
                           (t * 0.86, -0.45, (lift + 0.1 + TOP) / 2)))
        pin = moved(lathe([(0.17, -0.2), (0.17, 0.2)], ACCENT, pick(12, 6)), turn=math.pi / 2, axis="Y")
        parts.append(moved(soften(pin, 0.04), (t * 0.9, -0.45, lift - 0.04)))
    return parts


def color_swap(kind):
    """A ribbed shell over the middle of a straight track."""
    base = body([channel(path(0, 3))])
    parts = [base]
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
    return parts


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


def cannon(kind):
    base = track_tile(kind)
    middle = FLOOR + GROOVE
    n = pick(18, 10)
    inner, outer = GROOVE + 0.08, GROOVE + 0.46
    arch = [(outer * math.cos(math.pi * k / n), outer * math.sin(math.pi * k / n)) for k in range(n + 1)]
    arch += [(inner * math.cos(math.pi * k / n), inner * math.sin(math.pi * k / n)) for k in range(n, -1, -1)]
    line = [side(0) * 0.62 + Vector((0, 0, middle - 0.04)), side(3) * 0.62 + Vector((0, 0, middle - 0.04))]
    housing = soften(sweep(line, arch, ACCENT), 0.06)
    magnet = lathe([(0.4, -0.14), (0.4, 0.14)], STEEL, pick(16, 8))
    magnet.data.transform(Matrix.Translation((0, 0, FLOOR + 0.42)) @ Matrix.Rotation(math.pi / 2, 4, "X"))
    balls = [ball(side(3) * d + Vector((0, 0, FLOOR + MARBLE))) for d in (0.58, 1.42)]
    return [base, housing, soften(magnet, 0.03)] + balls


def volcano(kind):
    sides = sorted(exits(kind))
    base = body([channel(spoke(s)) for s in sides] + [pocket([(0.6, FLOOR), (0.9, FLOOR + 0.2), (0.95, TOP)])])
    cone = lathe([(1.62, TOP - 0.05), (1.5, TOP + 0.12), (0.95, TOP + 0.95), (0.62, TOP + 1.55), (0.42, TOP + 1.55),
                  (0.35, TOP + 1.0), (0, TOP + 0.9)], ACCENT)
    cut(cone, *[tunnel(spoke(s, to=0.35), ACCENT, GROOVE + 0.05) for s in sides])
    return [base, soften(cone, 0.03)]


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
SPECIAL = {
    "Catapult": catapult, "DipperLeft": dipper, "DipperRight": dipper, "TipTube": tip_tube,
    "ColorSwapEmpty": color_swap, "ColorSwapPreloaded": color_swap, "Splitter": splitter, "Queue": queue,
    "SwitchLeft": switch, "SwitchRight": switch,
    "StraightTunnel": tunnel_tile, "CurveTunnel": tunnel_tile,
    "GoalBasin": finish, "GoalRail": finish, "KstFinish": finish,
    "Spiral": funnel, "ThreeEntranceFunnel": funnel,
    "Catch": catch, "Drop": drop, "Splash": splash,
    "Starter": starter, "KstStarter": starter, "DomeStarter": starter, "Spinner": spinner,
    "Cannon": cannon, "Volcano": volcano,
}
SPECIAL.update({kind: sky_tile for kind, entry in CATCHES.items() if kind.startswith("Kst") and any(
    str(m["from"]).startswith("H") and m["to"] != "M" for m in entry.get("transitions", []))})
PARTS = {
    "StarterKnob": starter_knob, "CatapultArm": catapult_arm, "DipperScoop": dipper_scoop,
    "BasicOpen": basic, "BasicClosed": basic, "BasicStraight": basic,
    "Stacker": stacker, "StackerSmall": stacker,
    "StackerTowerClosed": tower, "StackerTowerOpened": tower,
    "PlateCell": plate, "LayerCell": plate,
    "RailShort": rail, "RailMedium": rail, "RailLong": rail,
}
# Tile kinds that are holders or stackers, drawn by the site itself.
SKIP = ("LightStacker", "LightBase", "StackerBatch", "DoubleBalcony", "KstHs", "Trampolin")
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
    """Takes off the underside, which the camera never sees."""
    import bmesh

    if kind.startswith("Rail"):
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
