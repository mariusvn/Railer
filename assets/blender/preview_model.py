"""Pictures of a model with its painted textures, without the game. Faces seen from behind are magenta: the engine does not draw
them, so each one is a hole.

blender --background --python assets/blender/preview_model.py -- --out PREFIX [options] MODEL.glb [MODEL.glb ...]

--textures FOLDER   build/<vehicle>: where the painting scripts left their images. Plain colours without it.
--outside LENGTH    standard views all around a vehicle of this length, in metres.
--seat X Y Z        standard views from a seat that looks at the front. --rear-seat looks at the rear.
--view NAME X Y Z X Y Z ANGLE   one more view: eye, target and vertical angle in degrees.
--only NAME [...]   only these views.
--hide NODE [...]   nodes of the first model left out, with all they carry, such as the end of the body around a cab.
--size W H          1600 900 when not given.
--lod 0|1|2         level of detail.
--lit               the lamps of the saloon are on.
Places are in metres, x to the left, y to the rear, z above the rails. Writes PREFIX_<view>.png.
"""

import argparse
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector

parser = argparse.ArgumentParser()
parser.add_argument("--out", required=True)
parser.add_argument("--textures", type=Path)
parser.add_argument("--outside", type=float)
parser.add_argument("--seat", type=float, nargs=3, action="append", default=[])
parser.add_argument("--rear-seat", type=float, nargs=3, action="append", default=[])
parser.add_argument("--view", nargs=8, action="append", default=[])
parser.add_argument("--only", nargs="+")
parser.add_argument("--hide", nargs="+", default=[])
parser.add_argument("--size", type=int, nargs=2, default=(1600, 900))
parser.add_argument("--lod", type=int, default=0)
parser.add_argument("--file", action="append", default=[])
parser.add_argument("--lit", action="store_true")
options, files = parser.parse_known_args(sys.argv[sys.argv.index("--") + 1 :])
files = [file for file in files if file.endswith(".glb")] + options.file
# --hide and --only swallow the files that follow them.
for names in (options.hide, options.only or []):
    files += [name for name in names if name.endswith(".glb")]
    names[:] = [name for name in names if not name.endswith(".glb")]

bpy.ops.wm.read_factory_settings(use_empty=True)
first = set()
for index, file in enumerate(files):
    bpy.ops.import_scene.gltf(filepath=str(Path(file).resolve()))
    if not index:
        first = set(bpy.data.objects)
for item in bpy.data.objects:
    above, hidden = item, False
    while above and item in first:
        hidden |= above.name.split(".")[0] in options.hide
        above = above.parent
    level = next((k for k in (1, 2) if item.name.endswith(f"_LOD{k}")), 0)
    has_level = bpy.data.objects.get(f"{item.name}_LOD{options.lod}") if options.lod and not level else None
    item.hide_render = hidden or (level != options.lod if level or has_level else False)


def images_of(name):
    """Base colour, normal, and occlusion with roughness and metal, as TextureCraft exported them."""
    if not options.textures:
        return None
    for folder, prefix in ((options.textures / name.removesuffix("_painted") / "textures", "mesh_painted"), (options.textures / "cab_texturecraft/textures", f"mesh_{name}"), (options.textures / "textures", f"mesh_{name}")):
        paths = [folder / f"{prefix}_{kind}.png" for kind in ("BaseColor", "Normal", "OcclusionRoughnessMetallic")]
        if all(path.exists() for path in paths):
            return paths
    return None


for material in bpy.data.materials:
    tree = material.node_tree
    if not tree:
        continue
    shader = next((node for node in tree.nodes if node.type == "BSDF_PRINCIPLED"), None)
    output = next((node for node in tree.nodes if node.type == "OUTPUT_MATERIAL"), None)
    if not shader or not output or not output.inputs["Surface"].links:
        continue
    if options.lit and material.name.startswith("saloon_light"):
        shader.inputs["Emission Color"].default_value = (1, 0.9, 0.78, 1)
        shader.inputs["Emission Strength"].default_value = 8
    paths = images_of(material.name.split(".")[0])
    if paths:
        colour, normal, others = (tree.nodes.new("ShaderNodeTexImage") for _ in paths)
        for node, path in zip((colour, normal, others), paths):
            node.image = bpy.data.images.load(str(path.resolve()), check_existing=True)
            node.image.colorspace_settings.name = "sRGB" if node is colour else "Non-Color"
        relief, split = tree.nodes.new("ShaderNodeNormalMap"), tree.nodes.new("ShaderNodeSeparateColor")
        for source, target in ((colour.outputs[0], shader.inputs["Base Color"]), (normal.outputs[0], relief.inputs["Color"]), (relief.outputs[0], shader.inputs["Normal"]), (others.outputs[0], split.inputs[0]), (split.outputs[1], shader.inputs["Roughness"]), (split.outputs[2], shader.inputs["Metallic"])):
            tree.links.new(source, target)
    surface = output.inputs["Surface"].links[0].from_socket
    geometry, alarm, mixed = tree.nodes.new("ShaderNodeNewGeometry"), tree.nodes.new("ShaderNodeEmission"), tree.nodes.new("ShaderNodeMixShader")
    if "glass" in material.name:
        # Panes only show one side: no alarm, and light goes through.
        clear = tree.nodes.new("ShaderNodeBsdfTransparent")
        mixed.inputs[0].default_value = 0.12
        tree.links.new(clear.outputs[0], mixed.inputs[1])
        tree.links.new(surface, mixed.inputs[2])
    else:
        alarm.inputs[0].default_value = (1, 0, 1, 1)
        # Only where the camera sees it: hidden backs must not tint what is around them.
        seen, path = tree.nodes.new("ShaderNodeMath"), tree.nodes.new("ShaderNodeLightPath")
        seen.operation = "MULTIPLY"
        tree.links.new(geometry.outputs["Backfacing"], seen.inputs[0])
        tree.links.new(path.outputs["Is Camera Ray"], seen.inputs[1])
        tree.links.new(seen.outputs[0], mixed.inputs[0])
        tree.links.new(surface, mixed.inputs[1])
        tree.links.new(alarm.outputs[0], mixed.inputs[2])
    tree.links.new(mixed.outputs[0], output.inputs["Surface"])

scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.samples, scene.cycles.use_denoising = 32, True
scene.view_settings.view_transform = "AgX"
try:
    preferences = bpy.context.preferences.addons["cycles"].preferences
    preferences.compute_device_type = "OPTIX"
    preferences.get_devices()
    for device in preferences.devices:
        device.use = device.type == "OPTIX"
    scene.cycles.device = "GPU"
except (KeyError, TypeError):
    print("no OptiX: the pictures are made on the processor")
world = bpy.data.worlds.new("sky")
world.use_nodes = True
world.node_tree.nodes["Background"].inputs[0].default_value = (0.66, 0.77, 0.95, 1)
world.node_tree.nodes["Background"].inputs[1].default_value = 1.6
scene.world = world
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
sun.data.energy, sun.data.angle = 4, 0.02
sun.rotation_euler = (math.radians(50), 0, math.radians(-35))
scene.collection.objects.link(sun)
bpy.ops.mesh.primitive_plane_add(size=400, location=(0, 0, -0.18))
ground = bpy.data.materials.new("ground")
ground.use_nodes = True
ground.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.22, 0.2, 0.17, 1)
bpy.context.object.data.materials.append(ground)
camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
camera.data.sensor_fit, camera.data.clip_start = "VERTICAL", 0.02
scene.collection.objects.link(camera)
scene.camera = camera

views = {}
if options.outside:
    half = options.outside / 2
    far, end = half * 1.9 + 8, half + 9
    views |= {"right": ((-far, 0, 2.2), (0, 0, 2.0), 24), "left": ((far, 0, 2.2), (0, 0, 2.0), 24), "front": ((0, -end - 8, 2.3), (0, -half, 2.1), 17), "rear": ((0, end + 8, 2.3), (0, half, 2.1), 17)}
    for name, x in (("right", -1), ("left", 1)):
        for place, y in (("front", -1), ("rear", 1)):
            views[f"{place}_{name}_low"] = ((x * 6.5, y * (half + 6), 1.2), (0, y * half * 0.45, 1.9), 36)
            views[f"{place}_{name}_high"] = ((x * 6.5, y * (half + 5), 7.5), (0, y * half * 0.45, 2.2), 36)
            views[f"bogie_{place}_{name}"] = ((x * 4.4, y * (half - 3.6), 0.8), (x, y * (half - 3.6), 0.75), 44)
            views[f"end_{place}_{name}"] = ((x * 2.8, y * (half + 2.9), 1.9), (0, y * (half - 0.6), 1.4), 48)
        views[f"under_{name}"] = ((x * 4.4, 0, 0.9), (x, 0, 0.9), 44)
        views[f"middle_{name}"] = ((x * 7, 0, 2.6), (0, 0, 2.5), 40)
    views["roof_front"] = ((-2.8, -half - 1, 6.4), (0, -half * 0.4, 3.9), 42)
    views["roof_rear"] = ((2.8, half + 1, 6.4), (0, half * 0.4, 3.9), 42)
DIRECTIONS = {"ahead": (0, -8), "desk": (0, -40), "left": (55, -22), "right": (-55, -22), "left_wall": (90, -15), "right_wall": (-90, -15), "ceiling": (0, 48), "behind_left": (135, -12), "behind_right": (-135, -12), "floor": (0, -65)}
for prefix, seats, turn in (("seat", options.seat, 0), ("rear_seat", options.rear_seat, 180)):
    for index, eye in enumerate(seats):
        for name, (yaw, pitch) in DIRECTIONS.items():
            a, b = math.radians(yaw + turn), math.radians(pitch)
            views[f"{prefix}{index + 1}_{name}"] = (eye, (eye[0] + math.sin(a) * math.cos(b), eye[1] - math.cos(a) * math.cos(b), eye[2] + math.sin(b)), 60)
if options.seat or options.rear_seat:
    # A little light inside, as with the lamp of the ceiling.
    for eye in options.seat + options.rear_seat:
        lamp = bpy.data.objects.new("lamp", bpy.data.lights.new("lamp", "POINT"))
        lamp.data.energy, lamp.data.shadow_soft_size, lamp.location = 18, 0.15, (eye[0] * 0.3, eye[1] + 0.25, eye[2] + 0.45)
        scene.collection.objects.link(lamp)
for name, *values in options.view:
    numbers = [float(value) for value in values]
    views[name] = (numbers[:3], numbers[3:6], numbers[6])
scene.render.resolution_x, scene.render.resolution_y = options.size
for name, (eye, target, angle) in views.items():
    if options.only and name not in options.only:
        continue
    camera.location = eye
    camera.rotation_euler = (Vector(target) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
    camera.data.angle_y = math.radians(angle)
    scene.render.filepath = str(Path(f"{options.out}_{name}.png").resolve())
    bpy.ops.render.render(write_still=True)
