"""The locomotive as TextureCraft wants it. blender --background --python paint_mesh.py -- FINISHES.glb OUTPUT.glb

One texture set for each painted group. The rest becomes `occluder`, with the other half of the body: it
only keeps the light away from the corners. Glass is left out.
"""

import json
import math
import re
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix

source, output = sys.argv[sys.argv.index("--") + 1 :]
groups = json.loads(Path(__file__).with_name("painted_groups.json").read_text(encoding="utf-8"))["groups"]
group_of = {(node, name): group for group, (node, _, names) in groups.items() for name in names}
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=source)
for item in list(bpy.data.objects):
    if item.type != "MESH" or re.search(r"_LOD\d$", item.name) or "pantograph" in item.name or "wiper" in item.name:
        bpy.data.objects.remove(item)
occluder = bpy.data.materials.new("occluder")
finishes = {group: bpy.data.materials.new(group) for group in groups}
bpy.context.view_layer.update()
pieces = []
for item in list(bpy.data.objects):
    mesh, node = item.data, item.name
    names = [material.name for material in mesh.materials]
    place = item.matrix_world.copy()
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    clear = [face for face in geometry.faces if names[face.material_index] in ("locomotive_glass", "lamp_glass")]
    bmesh.ops.delete(geometry, geom=clear, context="FACES")
    geometry.to_mesh(mesh)
    geometry.free()
    item.parent = None
    item.matrix_world = place
    if node == "body":
        other = bpy.data.objects.new("other_half", mesh.copy())
        bpy.context.collection.objects.link(other)
        other.matrix_world = Matrix.Rotation(math.pi, 4, "Z") @ place
        for slot in range(len(names)):
            other.data.materials[slot] = occluder
        pieces.append(other)
    for slot, name in enumerate(names):
        mesh.materials[slot] = finishes.get(group_of.get((node, name)), occluder)
    if not mesh.uv_layers:
        mesh.uv_layers.new(name="UVMap")
    pieces.append(item)
for item in pieces:
    if not item.data.uv_layers:
        item.data.uv_layers.new(name="UVMap")
    item.data.uv_layers[0].name = "UVMap"
bpy.ops.object.select_all(action="DESELECT")
for item in pieces:
    item.select_set(True)
bpy.context.view_layer.objects.active = pieces[0]
bpy.ops.object.join()
bpy.ops.object.material_slot_remove_unused()
whole = bpy.context.object
whole.name = "locomotive"
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
places = whole.data.uv_layers.active.data
hidden = whole.data.materials.find("occluder")
for polygon in whole.data.polygons:
    if polygon.material_index == hidden:
        # TextureCraft draws every face on its texture set: large ones on top of each other would take hours.
        for corner, loop in enumerate(polygon.loop_indices):
            places[loop].uv = 0.5 + corner % 2 * 1e-4, 0.5 + corner // 2 % 2 * 1e-4
bpy.ops.export_scene.gltf(filepath=output, export_format="GLB", export_animations=False, export_yup=True)
