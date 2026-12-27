"""Gives the painted surfaces of a target their own texture coordinates and material.

blender --background --factory-startup --python assets/cad/signals/signal_unwrap.py -- MODEL.glb NAME PIXELS FOLDER

Replaces the sheets of the full detail in MODEL.glb by one material, `NAME_painted`. Writes in FOLDER the same
sheets alone, `NAME.glb`, and `NAME.json`, their triangles, for signal_paint.py.
"""

import json
import math
import sys
from pathlib import Path

import bpy

SHEETS = ("signal_black", "signal_white", "signal_visor")
MARGIN_PIXELS = 4


def select_only(item):
    bpy.ops.object.select_all(action="DESELECT")
    item.select_set(True)
    bpy.context.view_layer.objects.active = item


def sheets_apart(node):
    """The painted faces of a node, moved to an object of their own."""
    select_only(node)
    # Otherwise the corners that the file left selected would take their faces with them.
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="DESELECT")
    bpy.ops.mesh.select_mode(type="FACE")
    bpy.ops.object.mode_set(mode="OBJECT")
    painted = {index for index, material in enumerate(node.data.materials) if material.name in SHEETS}
    for polygon in node.data.polygons:
        polygon.select = polygon.material_index in painted
    before = set(bpy.data.objects)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.separate(type="SELECTED")
    bpy.ops.object.mode_set(mode="OBJECT")
    return (set(bpy.data.objects) - before).pop()


def pieces(mesh):
    """Faces that share corners, as lists of polygon numbers."""
    parent = list(range(len(mesh.vertices)))

    def root(vertex):
        while parent[vertex] != vertex:
            parent[vertex] = parent[parent[vertex]]
            vertex = parent[vertex]
        return vertex

    for polygon in mesh.polygons:
        first, *others = polygon.vertices
        for other in others:
            parent[root(other)] = root(first)
    groups = {}
    for polygon in mesh.polygons:
        groups.setdefault(root(polygon.vertices[0]), []).append(polygon)
    return groups.values()


def unwrap(sheets, pixels):
    mesh = sheets.data
    select_only(sheets)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0, area_weight=0.6)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    layer = mesh.uv_layers.active.data
    for piece in pieces(mesh):
        area = sum(polygon.area for polygon in piece)
        faces_driver = sum(-polygon.normal.y * polygon.area for polygon in piece) > 0.98 * area
        share = 1.0 if faces_driver else 0.7 if mesh.materials[piece[0].material_index].name == "signal_visor" else 0.4
        for polygon in piece:
            for loop in polygon.loop_indices:
                layer[loop].uv *= share
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="CARDINAL", scale=True, margin_method="FRACTION", margin=MARGIN_PIXELS / pixels, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")
    used = 0
    for polygon in mesh.polygons:
        a, b, c = (layer[loop].uv for loop in polygon.loop_indices)
        used += abs((b - a).cross(c - a)) / 2
    print(f"{sheets.name}: {len(mesh.polygons)} triangles, {used:.0%} of the image used")


def describe(path, sheets):
    mesh = sheets.data
    layer = mesh.uv_layers.active.data
    triangles = []
    for polygon in mesh.polygons:
        corners = [list(sheets.matrix_world @ mesh.vertices[index].co) for index in polygon.vertices]
        row = [(layer[loop].uv.x, 1 - layer[loop].uv.y) for loop in polygon.loop_indices]
        triangles.append([sheets.name, mesh.materials[polygon.material_index].name, corners, row])
    path.write_text(json.dumps(triangles))


def export(path, **options):
    bpy.ops.export_scene.gltf(filepath=str(path), export_format="GLB", export_animations=False, export_yup=True, **options)


def main():
    model, name, pixels, folder = sys.argv[sys.argv.index("--") + 1 :]
    folder = Path(folder)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=model)
    node = bpy.data.objects[name]
    for item in bpy.data.objects:
        if item.type == "MESH":
            # Coordinates only where a texture is painted.
            while item.data.uv_layers:
                item.data.uv_layers.remove(item.data.uv_layers[0])
    sheets = sheets_apart(node)
    sheets.name = f"{name}_painted"
    unwrap(sheets, int(pixels))
    describe(folder / f"{name}.json", sheets)
    material = bpy.data.materials.new(f"{name}_painted")
    material.use_nodes = True
    material.use_backface_culling = True
    shader = material.node_tree.nodes["Principled BSDF"].inputs
    shader["Base Color"].default_value = bpy.data.materials["signal_black"].node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value
    shader["Metallic"].default_value, shader["Roughness"].default_value = 0, 0.5
    sheets.data.materials.clear()
    sheets.data.materials.append(material)
    for polygon in sheets.data.polygons:
        polygon.material_index = 0
    select_only(sheets)
    export(folder / f"{name}.glb", use_selection=True)
    select_only(node)
    sheets.select_set(True)
    bpy.ops.object.join()
    used = {polygon.material_index for polygon in node.data.polygons}
    for index in reversed(range(len(node.data.materials))):
        if index not in used:
            node.data.materials.pop(index=index)
    assert {material.name for material in node.data.materials}.isdisjoint(SHEETS) and len(node.data.materials) > 1
    export(model)


main()
