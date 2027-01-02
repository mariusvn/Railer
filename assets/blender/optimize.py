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

--paint MATERIAL=PIXELS [...]
                            unwraps the faces of a material without overlaps, each material on its own
                            square, for a painted texture of this side. All its faces get the same
                            density. Levels made by hand get a plain copy of it, `<material>_far`.

Options for cabs:
--emissive MATERIAL[=#RRGGBB] [...]
                            materials that give light, in this colour or in their own hue at full
                            strength. The engine sets how much.
--detail-levels COUNT       number of reduced levels, 2 when not given.
--keep-detail NODE [...]    nodes without reduced levels: the engine always draws their full mesh. A thin
                            part, such as the needle of a dial, does not survive an automatic reduction.
--bevel MILLIMETRES         cuts the hard outer edges at this width and shades them round. Edges of
                            open sheets and of textured faces stay as they are.
--bevel-width MATERIAL=MILLIMETRES [...]
                            width for the edges of a material, 0 to keep them sharp. Between two
                            materials, the smaller width counts.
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
# Under it, two printed faces are one.
FLAT_ANGLE = math.radians(2)
# Of the largest face of a corner: smaller ones do not bend its normal.
SMALL_FACE_SHARE = 0.25
# (suffix, share of the full triangle count, smallest detail kept as a share of the node size)
DETAIL_LEVELS = [("_LOD1", 0.25, 0.03), ("_LOD2", 0.05, 0.12)]
# Parts this simple are not reduced.
SIMPLE_TRIANGLES = 12
# An edge is cut by at most this share of the shortest edge that it meets.
LARGEST_BEVEL_SHARE = 0.3
# Metres. Finer cuts would not show.
SMALLEST_BEVEL = 0.00012
BEVEL_LAYER = "bevel"
# Pixels between two islands of a painted texture, and the largest angle between the faces of an island.
PAINT_MARGIN = 8
PAINT_ANGLE = math.radians(60)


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
    parser.add_argument("--keep-detail", nargs="+", default=[], metavar="NODE")
    parser.add_argument("--paint", nargs="+", default=[], metavar="MATERIAL=PIXELS")
    parser.add_argument("--bevel", type=float, default=0, metavar="MILLIMETRES")
    parser.add_argument("--bevel-width", nargs="+", default=[], metavar="MATERIAL=MILLIMETRES")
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


def shade_by_angle(mesh, flat_materials=()):
    """`flat_materials`: indices of the printed ones, whose faces are flat: a line would show along their diagonal."""
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    bevelled = geometry.faces.layers.int.get(BEVEL_LAYER)
    for face in geometry.faces:
        face.smooth = True
    for edge in geometry.edges:
        is_bevelled = bevelled is not None and any(face[bevelled] for face in edge.link_faces)
        is_printed = any(face.material_index in flat_materials for face in edge.link_faces) and edge.is_manifold and edge.calc_face_angle() > FLAT_ANGLE
        edge.smooth = edge.is_manifold and not is_printed and (is_bevelled or edge.calc_face_angle() < SMOOTH_ANGLE)
    geometry.to_mesh(mesh)
    geometry.free()


def bevel_components(edges):
    """Groups of edges that share vertices."""
    unvisited = set(edges)
    while unvisited:
        front = [unvisited.pop()]
        component = list(front)
        while front:
            for vertex in front.pop().verts:
                for edge in vertex.link_edges:
                    if edge in unvisited:
                        unvisited.remove(edge)
                        front.append(edge)
                        component.append(edge)
        yield component


def corners_around(vertex):
    """The corners of a vertex, in groups that share their shading."""
    unvisited = set(vertex.link_loops)
    while unvisited:
        group = [unvisited.pop()]
        for loop in group:
            for edge in (loop.edge, loop.link_loop_prev.edge):
                if edge.smooth:
                    near = [other for face in edge.link_faces for other in face.loops if other.vert == vertex and other in unvisited]
                    unvisited.difference_update(near)
                    group += near
        yield group


def set_corner_normals(mesh):
    """The large faces of a corner decide alone, and not the cut edges: a flat plate is lit as a flat plate."""
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    bevelled = geometry.faces.layers.int[BEVEL_LAYER]
    geometry.faces.ensure_lookup_table()
    areas = {face: face.calc_area() for face in geometry.faces}
    normals = [Vector((0, 0, 1))] * len(mesh.loops)
    geometry.faces.index_update()
    starts = [polygon.loop_start for polygon in mesh.polygons]
    place = {loop: starts[face.index] + k for face in geometry.faces for k, loop in enumerate(face.loops)}
    for vertex in geometry.verts:
        for group in corners_around(vertex):
            faces = {loop.face for loop in group}
            faces = {face for face in faces if not face[bevelled]} or faces
            largest = max(areas[face] for face in faces)
            total = sum((face.normal * areas[face] for face in faces if areas[face] >= SMALL_FACE_SHARE * largest), Vector())
            normal = total.normalized() if total.length > 0 else group[0].face.normal.copy()
            for loop in group:
                normals[place[loop]] = normal
    geometry.free()
    mesh.normals_split_custom_set(normals)


def bevel_hard_edges(node, width_of_material, flat_materials=()):
    """Cuts the hard outer edges, then lets the large faces decide the normals: they stay flat."""
    mesh = node.data
    widths = [width_of_material(material) for material in mesh.materials]
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    bevelled = geometry.faces.layers.int.new(BEVEL_LAYER)
    width_of_edge = lambda edge: min(widths[face.material_index] for face in edge.link_faces)
    hard_edges = [
        edge
        for edge in geometry.edges
        if edge.is_manifold and edge.is_convex and edge.calc_face_angle() >= SMOOTH_ANGLE and width_of_edge(edge) > 0
    ]
    edges_by_width = {}
    for component in bevel_components(hard_edges):
        vertices = {vertex for edge in component for vertex in edge.verts}
        shortest = min(edge.calc_length() for vertex in vertices for edge in vertex.link_edges)
        width = min(shortest * LARGEST_BEVEL_SHARE, *(width_of_edge(edge) for edge in component))
        if width >= SMALLEST_BEVEL:
            edges_by_width.setdefault(round(width, 5), []).extend(component)
    for width, edges in edges_by_width.items():
        result = bmesh.ops.bevel(
            geometry, geom=edges, offset=width, offset_type="OFFSET", segments=1, profile=0.5,
            affect="EDGES", clamp_overlap=False, loop_slide=True, material=-1,
        )  # fmt: skip
        for face in result["faces"]:
            face[bevelled] = 1
    geometry.to_mesh(mesh)
    geometry.free()
    shade_by_angle(mesh, {index for index, material in enumerate(mesh.materials) if material in flat_materials})
    set_corner_normals(mesh)
    mesh.attributes.remove(mesh.attributes[BEVEL_LAYER])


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


def unwrap_for_painting(node, material, pixels):
    """Islands of nearly flat faces, packed with some pixels between them."""
    mesh = node.data
    if material not in mesh.materials[:]:
        return
    if not mesh.uv_layers:
        mesh.uv_layers.new(name="UVMap")
    select_only([node])
    node.active_material_index = mesh.materials.find(material.name)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_mode(type="FACE")
    bpy.ops.mesh.select_all(action="DESELECT")
    bpy.ops.object.material_slot_select()
    margin = PAINT_MARGIN / pixels
    bpy.ops.uv.smart_project(angle_limit=PAINT_ANGLE, island_margin=margin, area_weight=1, correct_aspect=True)
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="AXIS_ALIGNED", margin_method="FRACTION", margin=margin, shape_method="AABB")
    bpy.ops.object.mode_set(mode="OBJECT")


def add_hand_made_level(node, suffix, meshes, painted):
    level = join_group(node.name + suffix, meshes)
    level.parent = node
    for slot, material in enumerate(level.data.materials):
        if material in painted:
            if painted[material] is None:
                painted[material] = material.copy()
            level.data.materials[slot] = painted[material]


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


def build_nodes(parts, textured_names=(), texture_coordinates=None, bevel_widths=None, kept_nodes=(), painted_sides=None):
    """`bevel_widths`: metres by name of material, and under None for the others. `painted_sides`: pixels by name."""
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
    if bevel_widths:
        names = {material: name for name, material in materials.items()}
        width_of_material = lambda material: bevel_widths.get(names[material], bevel_widths[None])
        for node in nodes.values():
            bevel_hard_edges(node, width_of_material, [materials[name] for name in textured_names if name in materials])
    # The plain copy of each painted material, once a level needs it.
    painted = {materials[name]: None for name in painted_sides or {}}
    for name, pixels in (painted_sides or {}).items():
        users = [node for node in nodes.values() if materials[name] in node.data.materials[:]]
        if len(users) != 1:
            raise ValueError(f"{name} is on {len(users)} nodes: a painted material belongs to one")
        unwrap_for_painting(users[0], materials[name], pixels)
    for group, node in nodes.items():
        parent = enclosing_group(group, origins)
        node.location = origins[group] - (origins[parent] if parent else Vector())
        node.parent = nodes.get(parent)
        for level in DETAIL_LEVELS:
            if (group, level[0]) in meshes:
                add_hand_made_level(node, level[0], meshes[group, level[0]], painted)
            elif node.name not in kept_nodes:
                add_detail_level(node, *level)
    materials.update({f"{name}_far": painted[materials[name]] for name in painted_sides or {} if painted[materials[name]]})
    for material in list(bpy.data.materials):
        if material not in materials.values():
            bpy.data.materials.remove(material)
    for name, material in materials.items():
        material.name = name


def light_up(name, light=""):
    shader = bpy.data.materials[name].node_tree.nodes["Principled BSDF"].inputs
    colour = shader["Base Color"].default_value[:3]
    if light:
        channels = [int(light[start : start + 2], 16) / 255 for start in (1, 3, 5)]
        colour = [channel / 12.92 if channel <= 0.04045 else ((channel + 0.055) / 1.055) ** 2.4 for channel in channels]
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


def check_output(path, expected, max_triangles, kept_nodes=()):
    gltf = read_gltf_header(path)
    counts = {}
    for node in gltf["nodes"]:
        if "mesh" in node:
            primitives = gltf["meshes"][node["mesh"]]["primitives"]
            counts[node["name"]] = sum(gltf["accessors"][item["indices"]]["count"] // 3 for item in primitives)
    suffixes = ["", *(level[0] for level in DETAIL_LEVELS)]
    missing = [name + suffix for name in expected for suffix in (suffixes[:1] if name in kept_nodes else suffixes) if not counts.get(name + suffix)]
    if missing:
        raise ValueError(f"missing or empty nodes: {', '.join(missing)}")
    # What is drawn at each level.
    for name in kept_nodes:
        counts.update({name + suffix: counts[name] for suffix in suffixes})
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
    bevel_widths = None
    if arguments.bevel or arguments.bevel_width:
        widths = {None: arguments.bevel, **dict(item.split("=", 1) for item in arguments.bevel_width)}
        bevel_widths = {name: float(width) / 1000 for name, width in widths.items()}
        bevel_widths.update(dict.fromkeys(textures, 0))
    painted_sides = {name: int(pixels) for name, pixels in (item.split("=", 1) for item in arguments.paint)}
    build_nodes(import_parts(arguments.input), textures, texture_coordinates, bevel_widths, arguments.keep_detail, painted_sides)
    for item in arguments.emissive:
        light_up(*item.split("=", 1))
    arguments.output.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(
        filepath=str(arguments.output.resolve()),
        export_format="GLB",
        export_texcoords=texture_coordinates is not None or bool(painted_sides),
        export_animations=False,
        export_yup=True,
    )
    if textures:
        refer_to_textures(arguments.output, textures)
    check_output(arguments.output, arguments.expect, arguments.max_triangles, arguments.keep_detail)


try:
    main()
except Exception:
    traceback.print_exc()
    sys.exit(1)
