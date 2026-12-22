"""Renders models side by side into one picture, to check them.

After `--`: the file to write, then names of pieces (all without any),
`--from-side` for a lower view, `--light-models` for the models big courses
use.
"""

import math
import re
import sys
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tiles  # noqa: E402

args = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []


def flag(name):
    if name in args:
        args.remove(name)
        return True
    return False


LOW = flag("--from-side")
LIGHT = flag("--light-models")

if not args:
    sys.exit("name the picture to write after --")
SHEET = str(Path(args.pop(0)).resolve())

# The colours of frontend/src/lib/scene/palette.ts.
PALETTE = (tiles.ROOT / "frontend/src/lib/scene/palette.ts").read_text()


def colour(name):
    code = int(re.search(rf"\b{name}: 0x([0-9a-f]{{6}})", PALETTE).group(1), 16)
    parts = [(code >> shift & 255) / 255 for shift in (16, 8, 0)]
    return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in parts]


def family(kind):
    if re.match(r"(Starter|DomeStarter|KstStarter|ZiplineStart|Spinner)$", kind):
        return "start"
    if re.match(r"Goal|KstFinish|FinishTrigger", kind):
        return "finish"
    if kind.startswith("Kst"):
        return "skytrax"
    if "Tunnel" in kind:
        return "tunnel"
    if re.match(r"Switch|TwoWay|Trigger|Bridge|Splitter", kind):
        return "switch"
    return "mechanism"


def paint(kind):
    looks = {
        "body": (colour("body"), 0.42, 0),
        "dark": (colour("groove"), 0.5, 0),
        "accent": (colour(family(kind)), 0.36, 0),
        "pale": (colour("pale"), 0.4, 0),
        "steel": ([0.75, 0.76, 0.78], 0.15, 1),
        "post": (colour("post"), 0.5, 0),
    }
    if kind == "PlateCell":
        looks["body"], looks["dark"] = (colour("plate"), 0.8, 0), (colour("plateSlot"), 0.8, 0)
    out = {}
    for name, (rgb, rough, metal) in looks.items():
        material = bpy.data.materials.new(f"{kind}-{name}")
        material.use_nodes = True
        shader = material.node_tree.nodes["Principled BSDF"]
        shader.inputs["Base Color"].default_value = (*rgb, 1)
        shader.inputs["Roughness"].default_value = rough
        shader.inputs["Metallic"].default_value = metal
        out[name] = material
    return out


def place(kind, at=(0, 0, 0)):
    obj = tiles.build(kind, not LIGHT)
    obj.location = at
    for slot, material in zip(tiles.ROLES, paint(kind).values()):
        obj.data.materials[tiles.ROLES.index(slot)] = material
    return obj


def stage(centre, reach, width, height):
    scene = bpy.context.scene
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    camera.data.lens = 85
    away = Vector((0.30, -0.80, 0.42 if LOW else 0.78)).normalized()
    camera.location = centre + away * reach
    camera.rotation_euler = (-away).to_track_quat("-Z", "Y").to_euler()
    scene.camera = camera
    for at, size, power, tint in (((-7, 4, 11), 6, 1100, (1, 0.96, 0.9)), ((10, -5, 7), 8, 420, (0.88, 0.94, 1)),
                                  ((0, 11, 5), 5, 420, (1, 1, 1))):
        light = bpy.data.objects.new("light", bpy.data.lights.new("light", "AREA"))
        light.data.energy, light.data.size, light.data.color = power * (reach / 14) ** 2, size * reach / 14, tint
        light.location = centre + Vector(at) * reach / 14
        light.rotation_euler = (centre - light.location).to_track_quat("-Z", "Y").to_euler()
        scene.collection.objects.link(light)
    world = bpy.data.worlds.new("world")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.5, 0.53, 0.56, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.45
    scene.world = world
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 24
    scene.cycles.use_denoising = True
    scene.cycles.seed = 1
    scene.render.resolution_x, scene.render.resolution_y = width, height
    scene.view_settings.view_transform = "AgX"
    return scene


def ground(size):
    bpy.ops.mesh.primitive_plane_add(size=size)
    floor = bpy.context.object
    material = bpy.data.materials.new("table")
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*colour("table"), 1)
    shader.inputs["Roughness"].default_value = 0.9
    floor.data.materials.append(material)
    return floor


def sheet(kinds):
    tiles.reset()
    across = math.ceil(math.sqrt(len(kinds) * 1.7))
    rows = math.ceil(len(kinds) / across)
    for i, kind in enumerate(kinds):
        x, y = (i % across) * 5.6, -(i // across) * 6.2
        place(kind, (x, y, 0))
        text = bpy.data.objects.new("name", bpy.data.curves.new("name", "FONT"))
        text.data.body, text.data.size, text.data.align_x = kind, 0.55, "CENTER"
        text.location = (x, y - 3.1, 0.02)
        text.data.materials.append(paint(kind)["pale"])
        bpy.context.scene.collection.objects.link(text)
    centre = Vector(((across - 1) * 2.8, -(rows - 1) * 3.1, 0))
    floor = ground(400)
    floor.location = centre
    scene = stage(centre, max(across * 5.6 * 2.5, rows * 6.2 * 4.2), 2000, int(2000 * rows / across * 0.98))
    scene.render.filepath = SHEET
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    sheet(args or list(tiles.builders()))
