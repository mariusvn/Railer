"""Turns a raw text-to-cad GLB into a game model. Shared by every model.

blender --background --python assets/blender/optimize.py -- --input RAW.glb --output MODEL.glb --expect NODE [NODE ...]

text-to-cad exports a flat list of parts named by their path, such as `bogie_1/wheelset_1/axle`.
A group that contains a small part called `origin` is a moving part: all its geometry becomes one
node named after the group, with its origin at the marker. Groups without a marker are merged
into the moving part that contains them. A group called `LOD1` or `LOD2` inside a moving part is
that level of detail made by hand, used instead of an automatic reduction.

Options for painted models:
--texture MATERIAL=FILE     base colour image of a material, a path relative to the output model.
                            The model only refers to the file, so it can be replaced.
--unwrap MODULE.py          Python file with `texture_coordinates(node, position, centre, normal)`.
                            It returns (u, v), v downwards, for a corner of a face of a textured
                            material. Positions are in the axes and millimetres of text-to-cad.

Options for cabs:
--emissive MATERIAL [...]   materials that give light, in their own hue at full strength. The engine
                            sets how much.
--detail-levels COUNT       number of reduced levels, 2 when not given.
"""

import argparse
import importlib.util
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
DETAIL_LEVELS = [("_LOD1", 0.25, 0.03), ("_LOD2", 0.05, 0.12)]
# Parts this simple are not reduced.
SIMPLE_TRIANGLES = 12


def parse_arguments():
    parser = argparse.ArgumentParser(prog="optimize.py")
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--expect", nargs="+", required=True, help="names of the nodes the model must contain")
    parser.add_argument("--max-triangles", type=int, help="fail above this count at full detail")
    parser.add_argument("--texture", action="append", default=[], metavar="MATERIAL=FILE")
    parser.add_argument("--unwrap", type=Path, metavar="MODULE.py")
    parser.add_argument("--emissive", nargs="+", default=[], metavar="MATERIAL")
    parser.add_argument("--detail-levels", type=int, default=len(DETAIL_LEVELS), choices=range(1, len(DETAIL_LEVELS) + 1))
    return parser.parse_args(sys.argv[sys.argv.index("--") + 1 :])


def load_unwrap(path):
    sys.path.insert(0, str(path.resolve().parent))
    specification = importlib.util.spec_from_file_location("unwrap", path)
    module = importlib.util.module_from_spec(specification)
    specification.loader.exec_module(module)
    return module.texture_coordinates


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
        opacity = original["Alpha"].default_value
        if opacity < 1:
            shader["Alpha"].default_value = opacity
            material.surface_render_method = "BLENDED"
        materials[name] = material
    return materials[name]


def is_open(geometry):
    return any(edge.is_boundary for edge in geometry.edges)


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
    if not is_open(geometry):
        bmesh.ops.recalc_face_normals(geometry, faces=geometry.faces)
    geometry.to_mesh(mesh)
    geometry.free()
    return mesh


def unwrap(mesh, node, origin, textured, texture_coordinates):
    """Texture coordinates of the faces of textured materials."""
    names = {index for index, material in enumerate(mesh.materials) if material in textured}
    if not names:
        return
    layer = mesh.uv_layers.new(name="UVMap")
    for polygon in mesh.polygons:
        if polygon.material_index not in names:
            continue
        centre, normal = (polygon.center + origin) * 1000, polygon.normal
        for loop in polygon.loop_indices:
            position = (mesh.vertices[mesh.loops[loop].vertex_index].co + origin) * 1000
            u, v = texture_coordinates(node, position, centre, normal)
            layer.data[loop].uv = (u, 1 - v)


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


def add_hand_made_level(node, suffix, meshes):
    level = join_group(node.name + suffix, meshes)
    level.parent = node


def add_detail_level(node, suffix, share, smallest_share):
    target = triangle_count(node.data) * share
    level = bpy.data.objects.new(node.name + suffix, node.data.copy())
    level.data.name = level.name
    bpy.context.collection.objects.link(level)
    level.parent = node
    if triangle_count(node.data) <= SIMPLE_TRIANGLES:
        return
    remove_small_pieces(level.data, smallest_share)
    remaining = triangle_count(level.data)
    if remaining > target:
        select_only([level])
        modifier = level.modifiers.new("decimate", "DECIMATE")
        modifier.ratio = target / remaining
        bpy.ops.object.modifier_apply(modifier=modifier.name)
    shade_by_angle(level.data)


def hand_made_suffix(path, group):
    """`_LOD1` for a part of the `LOD1` group of a moving part, or an empty text."""
    first = without_counter(path[len(group) + 1 :].partition("/")[0])
    return f"_{first}" if any(first == suffix[1:] for suffix, *_ in DETAIL_LEVELS) else ""


def build_nodes(parts, textured_names=(), texture_coordinates=None):
    origins, parts = find_moving_parts(parts)
    meshes, materials = {(group, ""): [] for group in origins}, {}
    for part in parts:
        group = enclosing_group(part.name, origins)
        if group is None:
            raise ValueError(f"part {part.name} is in no group with an '{ORIGIN_MARKER}' marker")
        mesh = cleaned_mesh(part, origins[group], materials)
        if texture_coordinates:
            textured = [materials[name] for name in textured_names if name in materials]
            unwrap(mesh, group.rpartition("/")[2], origins[group], textured, texture_coordinates)
        meshes.setdefault((group, hand_made_suffix(part.name, group)), []).append(mesh)
    bpy.data.batch_remove(list(bpy.data.objects))
    nodes = {group: join_group(group.rpartition("/")[2], meshes[group, ""]) for group in origins}
    for group, node in nodes.items():
        parent = enclosing_group(group, origins)
        node.location = origins[group] - (origins[parent] if parent else Vector())
        node.parent = nodes.get(parent)
        for level in DETAIL_LEVELS:
            if (group, level[0]) in meshes:
                add_hand_made_level(node, level[0], meshes[group, level[0]])
            else:
                add_detail_level(node, *level)
    for material in list(bpy.data.materials):
        if material not in materials.values():
            bpy.data.materials.remove(material)
    for name, material in materials.items():
        material.name = name


def light_up(name):
    shader = bpy.data.materials[name].node_tree.nodes["Principled BSDF"].inputs
    colour = shader["Base Color"].default_value[:3]
    shader["Emission Color"].default_value = (*(channel / max(colour) for channel in colour), 1)
    shader["Emission Strength"].default_value = 1


def read_gltf_header(path):
    data = path.read_bytes()
    length = struct.unpack_from("<I", data, 12)[0]
    return json.loads(data[20 : 20 + length])


def refer_to_textures(path, textures):
    """Point materials at image files that stay outside the model."""
    data = path.read_bytes()
    length = struct.unpack_from("<I", data, 12)[0]
    gltf, rest = json.loads(data[20 : 20 + length]), data[20 + length :]
    gltf["samplers"] = [{"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}]
    for index, (name, file) in enumerate(textures.items()):
        gltf.setdefault("images", []).append({"name": name, "uri": file})
        gltf.setdefault("textures", []).append({"sampler": 0, "source": index})
        material = next(material for material in gltf["materials"] if material["name"] == name)
        factors = material["pbrMetallicRoughness"]
        factors["baseColorTexture"] = {"index": index}
        factors["baseColorFactor"] = [1, 1, 1, 1]
    header = json.dumps(gltf, separators=(",", ":")).encode()
    header += b" " * (-len(header) % 4)
    chunks = struct.pack("<II", len(header), 0x4E4F534A) + header + rest
    path.write_bytes(struct.pack("<III", 0x46546C67, 2, 12 + len(chunks)) + chunks)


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
    textures = dict(item.split("=", 1) for item in arguments.texture)
    texture_coordinates = load_unwrap(arguments.unwrap) if arguments.unwrap else None
    del DETAIL_LEVELS[arguments.detail_levels :]
    build_nodes(import_parts(arguments.input), textures, texture_coordinates)
    for name in arguments.emissive:
        light_up(name)
    arguments.output.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(arguments.output.resolve()),
        export_format="GLB",
        export_texcoords=texture_coordinates is not None,
        export_animations=False,
        export_yup=True,
    )
    if textures:
        refer_to_textures(arguments.output, textures)
    check_output(arguments.output, arguments.expect, arguments.max_triangles)


try:
    main()
except Exception:
    traceback.print_exc()
    sys.exit(1)
