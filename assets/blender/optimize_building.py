"""Turns the raw text-to-cad GLBs of a building or bridge into a game model.

blender --background --python assets/blender/optimize_building.py -- --input FULL.glb LOD1.glb LOD2.glb --output MODEL.glb --expect NODE [NODE ...] --max-triangles N

Decimation ruins walls, arches and trusses, so the CAD scripts export each level of detail themselves and this
script only assembles them. A group that contains a part called `origin` becomes a node, with its origin at that
marker, as in assets/blender/optimize.py. Parts called `smooth_*` are shaded smooth, the others flat. `glass` and
the materials in ALPHA are alpha blended.
"""

import argparse
import json
import math
import re
import struct
import sys
import traceback
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector

ORIGIN_MARKER = "origin"
SUFFIXES = ("", "_LOD1", "_LOD2")
WELD_DISTANCE = 1e-4
SMOOTH_ANGLE = math.radians(40)
ALPHA = {"glass": 0.45, "rooflight": 0.7, "steel_mesh": 0.45}


def parse_arguments():
    parser = argparse.ArgumentParser(prog="optimize_building.py")
    parser.add_argument("--input", type=Path, nargs=3, required=True, help="full detail, LOD1 and LOD2")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--expect", nargs="+", required=True, help="names of the nodes the model must contain")
    parser.add_argument("--max-triangles", type=int, required=True, help="fail above this count at full detail")
    return parser.parse_args(sys.argv[sys.argv.index("--") + 1 :])


def without_counter(name):
    return re.sub(r"\.\d+$", "", name)


def game_material(source, materials):
    name = without_counter(source.name)
    if name not in materials:
        original = source.node_tree.nodes["Principled BSDF"].inputs
        material = bpy.data.materials.new("game")
        material.use_nodes = True
        material.use_backface_culling = True
        shader = material.node_tree.nodes["Principled BSDF"].inputs
        for factor in ("Base Color", "Metallic", "Roughness"):
            shader[factor].default_value = original[factor].default_value
        if name in ALPHA:
            shader["Alpha"].default_value = ALPHA[name]
            material.surface_render_method = "BLENDED"
        materials[name] = material
    return materials[name]


def prepared_mesh(part, origin, materials):
    mesh = part.data.copy()
    mesh.transform(Matrix.Translation(-origin) @ part.matrix_world)
    for slot, material in enumerate(mesh.materials):
        mesh.materials[slot] = game_material(material, materials)
    if mesh.has_custom_normals:
        mesh.attributes.remove(mesh.attributes["custom_normal"])
    smooth = part.name.rpartition("/")[2].startswith("smooth_")
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    if smooth:
        bmesh.ops.remove_doubles(geometry, verts=geometry.verts, dist=WELD_DISTANCE)
    for face in geometry.faces:
        face.smooth = smooth
    if smooth:
        for edge in geometry.edges:
            edge.smooth = edge.is_manifold and edge.calc_face_angle() < SMOOTH_ANGLE
    geometry.to_mesh(mesh)
    geometry.free()
    return mesh


def enclosing_group(path, groups):
    while path:
        path = path.rpartition("/")[0]
        if path in groups:
            return path
    return None


def import_level(path, materials):
    """Return {group path: (origin, meshes)} for one raw export. The path of the root group is its name."""
    bpy.ops.object.select_all(action="DESELECT")
    bpy.ops.import_scene.gltf(filepath=str(path))
    parts = [item for item in bpy.context.selected_objects if item.type == "MESH"]
    root = next(item.name for item in bpy.context.selected_objects if item.parent is None)
    groups = {}
    for part in parts:
        part.name = f"{root}/{part.name}"
        group, _, name = part.name.rpartition("/")
        if without_counter(name) == ORIGIN_MARKER:
            corners = [part.matrix_world @ Vector(corner) for corner in part.bound_box]
            groups[group] = (sum(corners, Vector()) / len(corners), [])
    for part in parts:
        if without_counter(part.name.rpartition("/")[2]) != ORIGIN_MARKER:
            group = enclosing_group(part.name, groups)
            origin, meshes = groups[group]
            meshes.append(prepared_mesh(part, origin, materials))
    bpy.data.batch_remove(list(bpy.data.objects))
    return groups


def joined(name, meshes):
    pieces = [bpy.data.objects.new("piece", mesh) for mesh in meshes]
    for piece in pieces:
        bpy.context.collection.objects.link(piece)
        piece.select_set(True)
    bpy.context.view_layer.objects.active = pieces[0]
    if len(pieces) > 1:
        bpy.ops.object.join()
    node = bpy.context.view_layer.objects.active
    node.name = node.data.name = name
    node.select_set(False)
    return node


def build(paths):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    materials = {}
    levels = [import_level(path, materials) for path in paths]
    full = levels[0]
    nodes = {}
    for group, (origin, meshes) in full.items():
        name = group.rpartition("/")[2]
        nodes[group] = joined(name, meshes)
        for level, suffix in zip(levels[1:], SUFFIXES[1:]):
            detail = joined(name + suffix, level[group][1])
            detail.parent = nodes[group]
    for group, node in nodes.items():
        parent = enclosing_group(group, full)
        node.location = full[group][0] - (full[parent][0] if parent else full[group][0])
        node.parent = nodes.get(parent)
    for material in list(bpy.data.materials):
        if material not in materials.values():
            bpy.data.materials.remove(material)
    for name, material in materials.items():
        material.name = name


def read_gltf_header(path):
    data = path.read_bytes()
    length = struct.unpack_from("<I", data, 12)[0]
    return json.loads(data[20 : 20 + length])


def check_output(path, expected, max_triangles):
    gltf = read_gltf_header(path)
    counts = {}
    for node in gltf["nodes"]:
        if "mesh" in node:
            primitives = gltf["meshes"][node["mesh"]]["primitives"]
            counts[node["name"]] = sum(gltf["accessors"][item["indices"]]["count"] // 3 for item in primitives)
    missing = [name + suffix for name in expected for suffix in SUFFIXES if not counts.get(name + suffix)]
    if missing:
        raise ValueError(f"missing or empty nodes: {', '.join(missing)}")
    totals = [sum(counts[name + suffix] for name in expected) for suffix in SUFFIXES]
    print(f"triangles per level: {counts}, totals {totals}")
    for total, share in zip(totals, (1, 0.25, 0.05)):
        if total > max_triangles * share:
            raise ValueError(f"{total} triangles, the budget is {max_triangles * share:.0f}")
    opaque = [item["name"] for item in gltf["materials"] if item["name"] in ALPHA and item.get("alphaMode") != "BLEND"]
    if opaque:
        raise ValueError(f"materials that should be alpha blended: {', '.join(opaque)}")


def main():
    arguments = parse_arguments()
    build(arguments.input)
    arguments.output.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(arguments.output.resolve()),
        export_format="GLB",
        export_texcoords=False,
        export_animations=False,
        export_yup=True,
    )
    check_output(arguments.output, arguments.expect, arguments.max_triangles)


try:
    main()
except Exception:
    traceback.print_exc()
    sys.exit(1)
