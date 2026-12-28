"""Gives chosen materials of a structure one shared texture, at full detail.

blender --background --factory-startup --python assets/cad/structure_paint/unwrap_structure.py -- MODEL.glb NAME PIXELS FOLDER MATERIAL [MATERIAL ...]

In MODEL.glb, the faces of these materials get the material NAME and texture coordinates of their own. The reduced
levels keep their plain materials. Writes in FOLDER the painted faces alone, `NAME.glb`, and `NAME.json`: the plain
finish of each material, then each triangle, for paint_structure.py.

With `tile=METRES` in the place of PIXELS, the coordinates repeat instead: a box projection where the texture covers
this many metres. Then nothing is written in FOLDER.
"""

import json
import math
import sys
from pathlib import Path

import bpy

MARGIN_PIXELS = 3


def select_only(*items):
    bpy.ops.object.select_all(action="DESELECT")
    for item in items:
        item.select_set(True)
    bpy.context.view_layer.objects.active = items[0]


def faces_apart(node, painted_names):
    """The faces to paint of a node, moved to an object of their own. None when there are none."""
    slots = {index for index, material in enumerate(node.data.materials) if material.name in painted_names}
    if not any(polygon.material_index in slots for polygon in node.data.polygons):
        return None
    select_only(node)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="DESELECT")
    bpy.ops.mesh.select_mode(type="FACE")
    bpy.ops.object.mode_set(mode="OBJECT")
    for polygon in node.data.polygons:
        polygon.select = polygon.material_index in slots
    if all(polygon.select for polygon in node.data.polygons):
        return node
    before = set(bpy.data.objects)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.separate(type="SELECTED")
    bpy.ops.object.mode_set(mode="OBJECT")
    return (set(bpy.data.objects) - before).pop()


def unwrap(parts, pixels):
    select_only(*parts)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=0)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="CARDINAL", scale=True, margin_method="FRACTION", margin=MARGIN_PIXELS / pixels, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")
    used = area = 0
    for part in parts:
        layer = part.data.uv_layers.active.data
        for polygon in part.data.polygons:
            a, b, c = (layer[loop].uv for loop in polygon.loop_indices)
            used += abs((b - a).cross(c - a)) / 2
            area += polygon.area
    print(f"{area:.0f} m2, {used:.0%} of the image used, {pixels * math.sqrt(used / area):.0f} pixels in a metre")


def project(parts, metres):
    for part in parts:
        layer = part.data.uv_layers.active.data
        for polygon in part.data.polygons:
            axis = max(range(3), key=lambda k: abs(polygon.normal[k]))
            for loop in polygon.loop_indices:
                x, y, z = part.matrix_world @ part.data.vertices[part.data.loops[loop].vertex_index].co
                layer[loop].uv = {0: (y, z), 1: (x, z), 2: (x, y)}[axis]
                layer[loop].uv /= metres


def describe(path, parts):
    finishes, triangles = {}, []
    for part in parts:
        for material in part.data.materials:
            shader = material.node_tree.nodes["Principled BSDF"].inputs
            finishes[material.name] = [[round(255 * (12.92 * c if c <= 0.0031308 else 1.055 * c ** (1 / 2.4) - 0.055)) for c in shader["Base Color"].default_value[:3]], shader["Roughness"].default_value]
        layer = part.data.uv_layers.active.data
        for polygon in part.data.polygons:
            corners = [list(part.matrix_world @ part.data.vertices[index].co) for index in polygon.vertices]
            row = [(layer[loop].uv.x, 1 - layer[loop].uv.y) for loop in polygon.loop_indices]
            triangles.append([part.name, part.data.materials[polygon.material_index].name, corners, row])
    path.write_text(json.dumps({"finishes": finishes, "triangles": triangles}))


def painted_material(name, like):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    material.use_backface_culling = True
    shader, source = (item.node_tree.nodes["Principled BSDF"].inputs for item in (material, like))
    for value in ("Base Color", "Metallic", "Roughness"):
        shader[value].default_value = source[value].default_value
    return material


def main():
    model, name, pixels, folder, *painted_names = sys.argv[sys.argv.index("--") + 1 :]
    folder = Path(folder)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=model)
    nodes = [item for item in bpy.data.objects if item.type == "MESH" and "_LOD" not in item.name]
    pairs = [(node, faces_apart(node, painted_names)) for node in nodes]
    pairs = [(node, part) for node, part in pairs if part]
    parts = [part for _, part in pairs]
    for part in parts:
        while part.data.uv_layers:
            part.data.uv_layers.remove(part.data.uv_layers[0])
        part.data.uv_layers.new(name="UVMap")
    if pixels.startswith("tile="):
        project(parts, float(pixels[5:]))
    else:
        unwrap(parts, int(pixels))
        describe(folder / f"{name}.json", parts)
    first = next(material for material in parts[0].data.materials if material.name in painted_names)
    material = painted_material(name, first)
    for part in parts:
        part.data.materials.clear()
        part.data.materials.append(material)
        for polygon in part.data.polygons:
            polygon.material_index = 0
    if not pixels.startswith("tile="):
        select_only(*parts)
        bpy.ops.export_scene.gltf(filepath=str(folder / f"{name}.glb"), export_format="GLB", export_animations=False, export_yup=True, use_selection=True)
    for node, part in pairs:
        if part is node:
            continue
        select_only(node, part)
        bpy.ops.object.join()
        used = {polygon.material_index for polygon in node.data.polygons}
        for index in reversed(range(len(node.data.materials))):
            if index not in used:
                node.data.materials.pop(index=index)
    bpy.ops.export_scene.gltf(filepath=model, export_format="GLB", export_animations=False, export_yup=True)


try:
    main()
except Exception:
    import traceback

    traceback.print_exc()
    sys.exit(1)
