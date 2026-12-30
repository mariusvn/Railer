"""Second Blender step of the BB 26000: painted groups, sharp folds, and the parts that are repeated.

blender --background --python assemble.py -- OPTIMIZED.glb MODEL.glb PAINTING.glb

MODEL is the model of the game. PAINTING has the same faces with their plain finishes, for painting.py:
the texture coordinates are the same as long as the shapes are. Every hand-made level keeps its plain finishes.
"""

import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector

SETTINGS = Path(__file__).with_name("painted_groups.json")
WELD = 1e-5
SMOOTH_ANGLE, SHEET_ANGLE = math.radians(37), math.radians(13.5)
MARGIN = 8
HALF_TURN = Matrix.Rotation(math.pi, 4, "Z")
LEVELS = ("", "_LOD1", "_LOD2")
# New node: (node it copies, its parent, how it is placed).
COPIES = {
    "cab_rear": ("cab_front", "body", "turned"),
    "wiper_rear_right": ("wiper_front_right", "body", "turned"),
    "wiper_rear_left": ("wiper_front_left", "body", "turned"),
    "bogie_2": ("bogie_1", None, "turned"),
    "wheelset_2": ("wheelset_1", "bogie_1", "mirrored"),
    "wheelset_3": ("wheelset_1", "bogie_2", "far"),
    "wheelset_4": ("wheelset_1", "bogie_2", "turned"),
}


def shade(mesh, sheets):
    """Flat sheets keep their folds, everything else is smooth below 37 degrees."""
    names = [material.name for material in mesh.materials]
    if "custom_normal" in mesh.attributes:
        mesh.attributes.remove(mesh.attributes["custom_normal"])
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    bmesh.ops.remove_doubles(geometry, verts=geometry.verts, dist=WELD)
    for face in geometry.faces:
        face.smooth = True
    for edge in geometry.edges:
        is_sheet = all(names[face.material_index] in sheets for face in edge.link_faces)
        edge.smooth = edge.is_manifold and edge.calc_face_angle() < (SHEET_ANGLE if is_sheet else SMOOTH_ANGLE)
    geometry.to_mesh(mesh)
    geometry.free()


def unwrap(node, names, pixels):
    mesh = node.data
    if not mesh.uv_layers:
        mesh.uv_layers.new(name="UVMap")
    bpy.ops.object.select_all(action="DESELECT")
    node.select_set(True)
    bpy.context.view_layer.objects.active = node
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_mode(type="FACE")
    bpy.ops.mesh.select_all(action="DESELECT")
    for slot, material in enumerate(mesh.materials):
        if material.name in names:
            node.active_material_index = slot
            bpy.ops.object.material_slot_select()
    margin = MARGIN / pixels
    bpy.ops.uv.smart_project(angle_limit=math.radians(60), island_margin=margin, area_weight=1, correct_aspect=True)
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", margin_method="FRACTION", margin=margin, shape_method="AABB")
    bpy.ops.object.mode_set(mode="OBJECT")


def export(path):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=str(Path(path).resolve()), export_format="GLB", export_texcoords=True, export_animations=False, export_yup=True)


def merge(node, group, names):
    """The finishes of a group become one material."""
    slots = [slot for slot, material in enumerate(node.data.materials) if material.name in names]
    merged = bpy.data.materials.get(group)
    if merged is None:
        merged = node.data.materials[slots[0]].copy()
        merged.name = group
        inputs = merged.node_tree.nodes["Principled BSDF"].inputs
        inputs["Base Color"].default_value, inputs["Metallic"].default_value, inputs["Roughness"].default_value = (1, 1, 1, 1), 1, 1
    for slot in slots:
        node.data.materials[slot] = merged
    bpy.ops.object.select_all(action="DESELECT")
    node.select_set(True)
    bpy.context.view_layer.objects.active = node
    # One slot, so one draw.
    first = slots[0]
    for polygon in node.data.polygons:
        if polygon.material_index in slots:
            polygon.material_index = first
    bpy.ops.object.material_slot_remove_unused()


def turned_copy(source, name, parent, how):
    """`source` with all its levels, its shape turned instead of its node: a node has no rotation at rest."""
    place = source.matrix_world.translation.copy()
    turns = how != "mirrored"
    if how == "mirrored":
        pivot = bpy.data.objects["bogie_1"].matrix_world.translation
        place.y = 2 * pivot.y - place.y
    elif how == "turned":
        place = Vector((-place.x, -place.y, place.z))
    else:
        first = bpy.data.objects["bogie_1"].matrix_world.translation
        place = Vector((place.x, -(2 * first.y - place.y), place.z))
    created = {}
    for suffix in LEVELS:
        original = bpy.data.objects[source.name + suffix]
        mesh = original.data.copy()
        if turns:
            mesh.transform(HALF_TURN)
        copy = bpy.data.objects.new(name + suffix, mesh)
        copy.data.name = name + suffix
        bpy.context.collection.objects.link(copy)
        created[suffix] = copy
    node = created[""]
    above = bpy.data.objects.get(parent) if parent else None
    node.parent = above
    node.location = place - (above.matrix_world.translation if above else Vector())
    for suffix in LEVELS[1:]:
        created[suffix].parent = node
    bpy.context.view_layer.update()
    return node


def add_half(node):
    """The body is its front half and the same one turned."""
    for suffix in LEVELS:
        item = bpy.data.objects[node.name + suffix]
        other = item.data.copy()
        other.transform(HALF_TURN)
        geometry = bmesh.new()
        geometry.from_mesh(item.data)
        geometry.from_mesh(other)
        geometry.to_mesh(item.data)
        geometry.free()
        bpy.data.meshes.remove(other)


def main():
    source, model, painting = sys.argv[sys.argv.index("--") + 1 :][:3]
    settings = json.loads(SETTINGS.read_text(encoding="utf-8"))
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(Path(source).resolve()))
    sheets = set(settings["sheets"])
    for item in list(bpy.data.objects):
        if item.type == "MESH":
            shade(item.data, sheets)
    for group, (node, pixels, names) in settings["groups"].items():
        unwrap(bpy.data.objects[node], names, pixels)
    export(painting)
    for group, (node, _, names) in settings["groups"].items():
        merge(bpy.data.objects[node], group, names)
    # Shapes of the two halves first: the copies come after.
    add_half(bpy.data.objects["body"])
    for item in ("body", "body_LOD1", "body_LOD2"):
        shade(bpy.data.objects[item].data, sheets | set(settings["groups"]))
    for name, (original, parent, how) in COPIES.items():
        turned_copy(bpy.data.objects[original], name, parent, how)
    export(model)
    total = 0
    for item in sorted(bpy.data.objects, key=lambda item: item.name):
        if item.type == "MESH":
            item.data.calc_loop_triangles()
            count = len(item.data.loop_triangles)
            total += count if "_LOD" not in item.name else 0
            print(f"node {item.name:<32}{count:>8}")
    print(f"node total at full detail {total}")


main()
