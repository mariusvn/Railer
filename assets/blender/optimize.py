"""Turns a raw text-to-cad GLB into a game model. Shared by every model.

blender --background --python assets/blender/optimize.py -- --input RAW.glb --output MODEL.glb --expect NODE [NODE ...]

text-to-cad exports a flat list of parts named by their path, such as `bogie_1/wheelset_1/axle`.
A group that contains a small part called `origin` is a moving part: all its geometry becomes one
node named after the group, with its origin at the marker. Groups without a marker are merged
into the moving part that contains them.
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
WELD_DISTANCE = 1e-5
SMOOTH_ANGLE = math.radians(37)
# (suffix, share of the full triangle count, smallest detail kept as a share of the node size)
DETAIL_LEVELS = (("_LOD1", 0.25, 0.03), ("_LOD2", 0.05, 0.12))


def parse_arguments():
    parser = argparse.ArgumentParser(prog="optimize.py")
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--expect", nargs="+", required=True, help="names of the nodes the model must contain")
    parser.add_argument("--max-triangles", type=int, help="fail above this count at full detail")
    return parser.parse_args(sys.argv[sys.argv.index("--") + 1 :])


def without_counter(name):
    return re.sub(r"\.\d+$", "", name)


def import_parts(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(path))
    return [item for item in bpy.context.scene.objects if item.type == "MESH"]


def find_moving_parts(parts):
    """Map the path of each moving group to its origin, and return the remaining parts."""
    origins, remaining = {}, []
    for part in parts:
        group, _, name = part.name.rpartition("/")
        if without_counter(name) == ORIGIN_MARKER:
            corners = [part.matrix_world @ Vector(corner) for corner in part.bound_box]
            origins[group] = sum(corners, Vector()) / len(corners)
        else:
            remaining.append(part)
    return origins, remaining


def enclosing_group(path, origins):
    while path:
        path = path.rpartition("/")[0]
        if path in origins:
            return path
    return None


def plain_material(source, materials):
    """One material per name, with factors only."""
    name = without_counter(source.name)
    if name not in materials:
        original = source.node_tree.nodes["Principled BSDF"].inputs
        material = bpy.data.materials.new("plain")
        material.use_nodes = True
        material.use_backface_culling = True
        shader = material.node_tree.nodes["Principled BSDF"].inputs
        for factor in ("Base Color", "Metallic", "Roughness"):
            shader[factor].default_value = original[factor].default_value
        materials[name] = material
    return materials[name]


def cleaned_mesh(part, origin, materials):
    mesh = part.data.copy()
    mesh.transform(Matrix.Translation(-origin) @ part.matrix_world)
    for slot, material in enumerate(mesh.materials):
        mesh.materials[slot] = plain_material(material, materials)
    if mesh.has_custom_normals:
        mesh.attributes.remove(mesh.attributes["custom_normal"])
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    bmesh.ops.remove_doubles(geometry, verts=geometry.verts, dist=WELD_DISTANCE)
    bmesh.ops.dissolve_degenerate(geometry, edges=geometry.edges, dist=WELD_DISTANCE)
    bmesh.ops.recalc_face_normals(geometry, faces=geometry.faces)
    geometry.to_mesh(mesh)
    geometry.free()
    return mesh


def shade_by_angle(mesh):
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    for face in geometry.faces:
        face.smooth = True
    for edge in geometry.edges:
        edge.smooth = edge.is_manifold and edge.calc_face_angle() < SMOOTH_ANGLE
    geometry.to_mesh(mesh)
    geometry.free()


def select_only(items):
    bpy.ops.object.select_all(action="DESELECT")
    for item in items:
        item.select_set(True)
    bpy.context.view_layer.objects.active = items[0]


def join_group(name, meshes):
    pieces = [bpy.data.objects.new("piece", mesh) for mesh in meshes]
    for piece in pieces:
        bpy.context.collection.objects.link(piece)
    select_only(pieces)
    if len(pieces) > 1:
        bpy.ops.object.join()
    node = bpy.context.view_layer.objects.active
    node.name = node.data.name = name
    bpy.ops.object.material_slot_remove_unused()
    shade_by_angle(node.data)
    return node


def triangle_count(mesh):
    mesh.calc_loop_triangles()
    return len(mesh.loop_triangles)


def connected_pieces(geometry):
    unvisited = set(geometry.verts)
    while unvisited:
        front = [unvisited.pop()]
        piece = list(front)
        while front:
            for edge in front.pop().link_edges:
                for vertex in edge.verts:
                    if vertex in unvisited:
                        unvisited.remove(vertex)
                        front.append(vertex)
                        piece.append(vertex)
        yield piece


def diagonal(points):
    return math.sqrt(sum((max(axis) - min(axis)) ** 2 for axis in zip(*points)))


def remove_small_pieces(mesh, smallest_share):
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    limit = smallest_share * diagonal([vertex.co for vertex in geometry.verts])
    small = [
        vertex
        for piece in connected_pieces(geometry)
        if diagonal([vertex.co for vertex in piece]) < limit
        for vertex in piece
    ]
    bmesh.ops.delete(geometry, geom=small, context="VERTS")
    geometry.to_mesh(mesh)
    geometry.free()


def add_detail_level(node, suffix, share, smallest_share):
    target = triangle_count(node.data) * share
    level = bpy.data.objects.new(node.name + suffix, node.data.copy())
    level.data.name = level.name
    bpy.context.collection.objects.link(level)
    level.parent = node
    remove_small_pieces(level.data, smallest_share)
    remaining = triangle_count(level.data)
    if remaining > target:
        select_only([level])
        modifier = level.modifiers.new("decimate", "DECIMATE")
        modifier.ratio = target / remaining
        bpy.ops.object.modifier_apply(modifier=modifier.name)
    shade_by_angle(level.data)


def build_nodes(parts):
    origins, parts = find_moving_parts(parts)
    meshes, materials = {group: [] for group in origins}, {}
    for part in parts:
        group = enclosing_group(part.name, origins)
        if group is None:
            raise ValueError(f"part {part.name} is in no group with an '{ORIGIN_MARKER}' marker")
        meshes[group].append(cleaned_mesh(part, origins[group], materials))
    bpy.data.batch_remove(list(bpy.data.objects))
    nodes = {group: join_group(group.rpartition("/")[2], pieces) for group, pieces in meshes.items()}
    for group, node in nodes.items():
        parent = enclosing_group(group, origins)
        node.location = origins[group] - (origins[parent] if parent else Vector())
        node.parent = nodes.get(parent)
        for level in DETAIL_LEVELS:
            add_detail_level(node, *level)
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
    suffixes = ["", *(level[0] for level in DETAIL_LEVELS)]
    missing = [name + suffix for name in expected for suffix in suffixes if not counts.get(name + suffix)]
    if missing:
        raise ValueError(f"missing or empty nodes: {', '.join(missing)}")
    names = sorted(name for name in counts if "_LOD" not in name)
    print(f"{'node':<20}" + "".join(f"{suffix or 'full':>10}" for suffix in suffixes))
    for name in names:
        print(f"{name:<20}" + "".join(f"{counts[name + suffix]:>10}" for suffix in suffixes))
    totals = [sum(counts[name + suffix] for name in names) for suffix in suffixes]
    print(f"{'total':<20}" + "".join(f"{total:>10}" for total in totals))
    if max_triangles and totals[0] > max_triangles:
        raise ValueError(f"{totals[0]} triangles at full detail, the budget is {max_triangles}")


def main():
    arguments = parse_arguments()
    build_nodes(import_parts(arguments.input))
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
