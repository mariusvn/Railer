"""The cab as TextureCraft wants it. blender --background --python cab_paint_mesh.py -- CAB.glb OUTPUT.glb MATERIAL [...]

Keeps the full detail, with one texture set for each painted material. Everything else becomes `occluder`: it only
darkens the corners. Glass is left out.
"""

import re
import sys

import bmesh
import bpy

source, output, *painted = sys.argv[sys.argv.index("--") + 1 :]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=source)
for item in list(bpy.data.objects):
    if item.type != "MESH" or re.search(r"_LOD\d$", item.name):
        bpy.data.objects.remove(item)
occluder = bpy.data.materials.new("occluder")
for item in bpy.data.objects:
    mesh = item.data
    names = [material.name for material in mesh.materials]
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    glass = [face for face in geometry.faces if names[face.material_index] in ("dial_glass", "clear_cover")]
    bmesh.ops.delete(geometry, geom=glass, context="FACES")
    geometry.to_mesh(mesh)
    geometry.free()
    for slot, name in enumerate(names):
        if name not in painted:
            mesh.materials[slot] = occluder
bpy.ops.object.select_all(action="SELECT")
bpy.context.view_layer.objects.active = bpy.data.objects["cab"]
bpy.ops.object.join()
bpy.ops.object.material_slot_remove_unused()
cab = bpy.context.object
places = cab.data.uv_layers.active.data
hidden = cab.data.materials.find("occluder")
for polygon in cab.data.polygons:
    if polygon.material_index == hidden:
        # TextureCraft draws every face on its texture set: large ones on top of each other would take hours.
        for corner, loop in enumerate(polygon.loop_indices):
            places[loop].uv = 0.5 + corner % 2 * 1e-4, 0.5 + corner // 2 % 2 * 1e-4
bpy.ops.export_scene.gltf(filepath=output, export_format="GLB", export_animations=False, export_yup=True)
