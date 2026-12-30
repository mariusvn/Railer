"""Bakes the plain finishes of the sculpted model on the game model, in the coordinates of each painted group.

blender --background --python bake_finishes.py -- FINISHES.glb SCULPTED.glb FOLDER SCALE

Writes `<group>_color.png`, `_roughness.png` and `_metallic.png`: bolts, joints, numbers and grilles that the game
model does not have. Also `sculpted.glb`, from which TextureCraft bakes the relief. SCALE divides the size of the images.
"""

import json
import math
import re
import sys
from pathlib import Path

import bmesh
import bpy

source, sculpted, folder, scale = sys.argv[sys.argv.index("--") + 1 :]
folder, scale = Path(folder), int(scale)
settings = json.loads(Path(__file__).with_name("painted_groups.json").read_text(encoding="utf-8"))
# Small things laid on the painted surfaces. Hoses, rubber and glass in front of them must not show there.
LAID_ON = ("body_seam", "galvanised", "number_dark", "marking_white", "gutter_aluminium", "louvre_shadow", "step_steel", "label_red", "horn_aluminium", "brass", "white_insulator", "cast_iron")
# Metres. A bolt head stands out by 24 mm.
REACH = 0.03
CHANNELS = {"color": "Base Color", "roughness": "Roughness", "metallic": "Metallic"}


def plain(name):
    return re.sub(r"\.\d+$", "", name)


def smooth(mesh):
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    bmesh.ops.remove_doubles(geometry, verts=geometry.verts, dist=1e-5)
    names = [plain(material.name) for material in mesh.materials]
    for face in geometry.faces:
        face.smooth = True
    for edge in geometry.edges:
        is_sheet = all(names[face.material_index] in settings["sheets"] for face in edge.link_faces)
        edge.smooth = edge.is_manifold and edge.calc_face_angle() < math.radians(13.5 if is_sheet else 37)
    geometry.to_mesh(mesh)
    geometry.free()


def select(items, active):
    bpy.ops.object.select_all(action="DESELECT")
    for item in items:
        item.select_set(True)
    bpy.context.view_layer.objects.active = active


bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=source)
low = {item.name: item for item in bpy.data.objects if item.type == "MESH" and "_LOD" not in item.name}
bpy.ops.import_scene.gltf(filepath=sculpted)
high = {}
for item in list(bpy.data.objects):
    if item.name in low or item.type != "MESH" or "_LOD" in item.name:
        continue
    if item.name.endswith("/shell"):
        smooth(item.data)
        high[item.name.split("/")[-2]] = item
    else:
        bpy.data.objects.remove(item)
select(list(high.values()), high["body"])
bpy.ops.export_scene.gltf(filepath=str(folder / "sculpted.glb"), use_selection=True, export_format="GLB", export_animations=False, export_yup=True)

scene = bpy.context.scene
scene.render.engine = "CYCLES"
scene.cycles.samples = 4
scene.cycles.use_denoising = False
try:
    preferences = bpy.context.preferences.addons["cycles"].preferences
    preferences.compute_device_type = "OPTIX"
    preferences.get_devices()
    for device in preferences.devices:
        device.use = device.type == "OPTIX"
    scene.cycles.device = "GPU"
except (KeyError, TypeError):
    print("no OptiX: the bake runs on the processor")
scene.render.bake.use_selected_to_active = True
scene.render.bake.cage_extrusion = REACH
scene.render.bake.max_ray_distance = REACH * 1.6
scene.render.bake.margin = 6


def give_off(material, value):
    """Shows one value of a finish as light."""
    nodes, links = material.node_tree.nodes, material.node_tree.links
    output = next(node for node in nodes if node.type == "OUTPUT_MATERIAL")
    emission = nodes.get("bake") or nodes.new("ShaderNodeEmission")
    emission.name = "bake"
    emission.inputs["Color"].default_value = value
    links.new(emission.outputs[0], output.inputs["Surface"])


finishes = {}
for item in high.values():
    for material in item.data.materials:
        inputs = material.node_tree.nodes["Principled BSDF"].inputs
        colour = tuple(inputs["Base Color"].default_value)
        finishes[material] = {"color": colour, "roughness": (inputs["Roughness"].default_value,) * 3 + (1,), "metallic": (inputs["Metallic"].default_value,) * 3 + (1,)}
for group, (node, pixels, names) in settings["groups"].items():
    target, model = low[node], high[node].copy()
    model.data = high[node].data.copy()
    bpy.context.collection.objects.link(model)
    kept = {slot for slot, material in enumerate(model.data.materials) if plain(material.name) in (*names, *LAID_ON)}
    geometry = bmesh.new()
    geometry.from_mesh(model.data)
    bmesh.ops.delete(geometry, geom=[face for face in geometry.faces if face.material_index not in kept], context="FACES")
    geometry.to_mesh(model.data)
    geometry.free()
    # Only the faces of the group receive the bake.
    receiver = target.copy()
    receiver.data = target.data.copy()
    bpy.context.collection.objects.link(receiver)
    receiver.parent, receiver.matrix_world = None, target.matrix_world
    own = {slot for slot, material in enumerate(receiver.data.materials) if plain(material.name) in names}
    geometry = bmesh.new()
    geometry.from_mesh(receiver.data)
    bmesh.ops.delete(geometry, geom=[face for face in geometry.faces if face.material_index not in own], context="FACES")
    geometry.to_mesh(receiver.data)
    geometry.free()
    canvas = bpy.data.materials.new(group)
    canvas.use_nodes = True
    receiver.data.materials.clear()
    receiver.data.materials.append(canvas)
    for polygon in receiver.data.polygons:
        polygon.material_index = 0
    texture = canvas.node_tree.nodes.new("ShaderNodeTexImage")
    canvas.node_tree.nodes.active = texture
    select([model, receiver], receiver)
    for channel in CHANNELS:
        side = pixels // scale
        image = bpy.data.images.new(f"{group}_{channel}", side, side)
        image.colorspace_settings.name = "sRGB" if channel == "color" else "Non-Color"
        texture.image = image
        for material in model.data.materials:
            give_off(material, finishes[material][channel])
        bpy.ops.object.bake(type="EMIT")
        image.filepath_raw = str(folder / f"{group}_{channel}.png")
        image.file_format = "PNG"
        image.save()
    bpy.data.objects.remove(model)
    bpy.data.objects.remove(receiver)
    print(f"baked {group}")
