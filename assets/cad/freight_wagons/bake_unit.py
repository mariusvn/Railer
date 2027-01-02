"""Bakes the plain finishes of the sculpted model on a unit, and writes both as TextureCraft wants them.

blender --background --python bake_unit.py -- UNIT.glb SCULPTED.glb FOLDER PIXELS REACH

FOLDER gets `color.png`, `roughness.png` and `metallic.png`, with the bolts, welds and markings that the game model does
not have, then `mesh.glb` and `sculpted.glb`, from which TextureCraft bakes the relief and the shadows.
"""

import math
import re
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "shared"))
from one_at_a_time import much_memory  # noqa: E402

source, sculpted, folder, pixels, reach = sys.argv[sys.argv.index("--") + 1 :]
# Metres: how far the sculpted model stands from the other.
folder, pixels, REACH = Path(folder), int(pixels), float(reach)
CHANNELS = {"color": "Base Color", "roughness": "Roughness", "metallic": "Metallic"}
# Metres between the nodes of a unit, side by side in the order of their names, after `half`. Nothing hides or marks its
# neighbour, such as what exists once on a half that is used twice. painting.py knows these places.
APART = 10


def smooth(mesh):
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    bmesh.ops.remove_doubles(geometry, verts=geometry.verts, dist=1e-5)
    for face in geometry.faces:
        face.smooth = True
    for edge in geometry.edges:
        edge.smooth = edge.is_manifold and edge.calc_face_angle() < math.radians(37)
    geometry.to_mesh(mesh)
    geometry.free()


def select(items):
    bpy.ops.object.select_all(action="DESELECT")
    for item in items:
        item.select_set(True)
    bpy.context.view_layer.objects.active = items[-1]


def joined(items, name):
    for item in items:
        place = item.matrix_world.copy()
        item.parent = None
        item.matrix_world = place
        item.location.x += APART * NODES.index(item["node"])
    select(items)
    if len(items) > 1:
        bpy.ops.object.join()
    whole = bpy.context.object
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    whole.name = whole.data.name = name
    return whole


def read(path, name_of):
    """The nodes of a file, without their reduced levels."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    items = []
    for item in set(bpy.data.objects) - before:
        name = name_of(re.sub(r"\.\d+$", "", item.name))
        if item.type == "MESH" and name:
            item["node"] = name
            items.append(item)
        else:
            item["node"] = ""
    for item in set(bpy.data.objects) - before - set(items):
        bpy.data.objects.remove(item)
    return items


def other_half(items, material):
    """The same half turned: it only keeps the light away."""
    result = []
    for item in items:
        if item["node"] != "half":
            continue
        copy = bpy.data.objects.new("other_half", item.data.copy())
        copy["node"] = ""
        bpy.context.collection.objects.link(copy)
        copy.data.transform(Matrix.Rotation(math.pi, 4, "Z") @ item.matrix_world)
        for slot in range(len(copy.data.materials)):
            copy.data.materials[slot] = material
        for layer in copy.data.uv_layers:
            for index, loop in enumerate(layer.data):
                # TextureCraft draws every face on its texture set: large ones on top of each other would take hours.
                loop.uv = 0.5 + index % 2 * 1e-4, 0.5 + index // 2 % 2 * 1e-4
        result.append(copy)
    return result


def write(items, name):
    select(items)
    if len(items) > 1:
        bpy.ops.object.join()
    bpy.ops.export_scene.gltf(filepath=str(folder / f"{name}.glb"), use_selection=True, export_format="GLB", export_animations=False, export_yup=True)


bpy.ops.wm.read_factory_settings(use_empty=True)
occluder = bpy.data.materials.new("occluder")
low_parts = read(source, lambda name: None if "_LOD" in name else name)
high_parts = read(sculpted, lambda name: name.split("/")[0] if name.endswith("/shell") else None)
for item in high_parts:
    smooth(item.data)
NODES = sorted({item["node"] for item in low_parts}, key=lambda name: (name != "half", name))
low_other, high_other = other_half(low_parts, occluder), other_half(high_parts, occluder)
low, high = joined(low_parts, "mesh"), joined(high_parts, "sculpted")
canvas = bpy.data.materials.new("painted")
canvas.use_nodes = True
low.data.materials.clear()
low.data.materials.append(canvas)
for polygon in low.data.polygons:
    polygon.material_index = 0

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
bake = scene.render.bake
bake.use_selected_to_active, bake.cage_extrusion, bake.max_ray_distance, bake.margin = True, REACH, REACH * 2, 8

finishes = {}
for material in high.data.materials:
    inputs = material.node_tree.nodes["Principled BSDF"].inputs
    values = {"color": tuple(inputs["Base Color"].default_value)}
    for channel in ("roughness", "metallic"):
        values[channel] = (inputs[CHANNELS[channel]].default_value,) * 3 + (1,)
    finishes[material] = values
    emission = material.node_tree.nodes.new("ShaderNodeEmission")
    emission.name = "bake"
    output = next(node for node in material.node_tree.nodes if node.type == "OUTPUT_MATERIAL")
    values["link"] = output.inputs["Surface"], emission
texture = canvas.node_tree.nodes.new("ShaderNodeTexImage")
canvas.node_tree.nodes.active = texture
memory = much_memory()
memory.__enter__()
for channel in CHANNELS:
    # Twice as large for the colours: painting.py reduces them, so that the edges of the inscriptions are smooth.
    size = pixels * 2 if channel == "color" else pixels
    bake.margin = 8 * size // pixels
    scene.cycles.samples = 4 * pixels // size
    image = bpy.data.images.new(channel, size, size)
    image.colorspace_settings.name = "sRGB" if channel == "color" else "Non-Color"
    texture.image = image
    for material, values in finishes.items():
        surface, emission = values["link"]
        emission.inputs["Color"].default_value = values[channel]
        material.node_tree.links.new(emission.outputs[0], surface)
    select([high, low])
    bpy.ops.object.bake(type="EMIT")
    image.filepath_raw = str(folder / f"{channel}.png")
    image.file_format = "PNG"
    image.save()
    texture.image = None
    bpy.data.images.remove(image)
memory.__exit__(None, None, None)
canvas.node_tree.nodes.remove(texture)
for material in high.data.materials:
    material.node_tree.nodes.remove(material.node_tree.nodes["bake"])
write([*high_other, high], "sculpted")
write([*low_other, low], "mesh")
