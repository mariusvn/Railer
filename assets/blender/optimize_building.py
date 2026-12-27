"""Builds the game model of a building or bridge from its script in assets/cad.

blender --background --factory-startup --python assets/blender/optimize_building.py -- --script SCRIPT.py --model NAME --output MODEL.glb --expect NODE [NODE ...] --max-triangles N

The script has a dictionary `MODELS`: for each name, a function that takes a level of detail (0 is the full one) and
returns a `Structure` of assets/cad/sete_station/structure_shapes.py. Decimation ruins walls, arches and trusses, so
the three levels are made by hand.

Edges are smooth below the crease angle of their solid and sharp above it. Normals are weighted by area: large faces
stay flat, and the narrow cuts along their edges carry the whole turn of the light.
"""

import argparse
import importlib.util
import json
import math
import struct
import sys
import traceback
from pathlib import Path

import bpy
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "cad" / "sete_station"))
from structure_shapes import APPEARANCES, area_vector, across_and_up, unit  # noqa: E402

SUFFIXES = ("", "_LOD1", "_LOD2")
SHARES = (1, 0.25, 0.05)
ALPHA = {"glass": 0.45, "rooflight": 0.7, "steel_mesh": 0.45}
INSIDE_WITH_HOLES = 2


def parse_arguments():
    parser = argparse.ArgumentParser(prog="optimize_building.py")
    parser.add_argument("--script", type=Path, required=True)
    parser.add_argument("--model", required=True, help="name in the MODELS of the script")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--expect", nargs="+", required=True, help="names of the nodes the model must contain")
    parser.add_argument("--max-triangles", type=int, required=True, help="fail above this count at full detail")
    return parser.parse_args(sys.argv[sys.argv.index("--") + 1 :])


def load_models(path):
    specification = importlib.util.spec_from_file_location(path.stem, path)
    script = importlib.util.module_from_spec(specification)
    specification.loader.exec_module(script)
    return script.MODELS


def linear(channel):
    return channel / 12.92 if channel <= 0.04045 else ((channel + 0.055) / 1.055) ** 2.4


def game_material(name):
    if name in bpy.data.materials:
        return bpy.data.materials[name]
    colour, metallic, roughness = APPEARANCES[name]
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    material.use_backface_culling = True
    shader = material.node_tree.nodes["Principled BSDF"].inputs
    shader["Base Color"].default_value = (*(linear(int(colour[i : i + 2], 16) / 255) for i in (1, 3, 5)), 1)
    shader["Metallic"].default_value = metallic
    shader["Roughness"].default_value = roughness
    if name in ALPHA:
        shader["Alpha"].default_value = ALPHA[name]
        material.surface_render_method = "BLENDED"
    return material


def triangulated(loops):
    """Triangles of a flat face with holes, seen from the side of its outline."""
    first, second = across_and_up(unit(area_vector(loops[0])))
    points = [point for loop in loops for point in loop]
    flat = [Vector((sum(a * b for a, b in zip(point, first)), sum(a * b for a, b in zip(point, second)))) for point in points]
    faces, start = [], 0
    for loop in loops:
        faces.append(list(range(start, start + len(loop))))
        start += len(loop)
    vertices, _, triangles, sources, _, _ = delaunay_2d_cdt(flat, [], faces, INSIDE_WITH_HOLES, 1e-7)
    assert len(vertices) == len(points), f"outlines touch or cross each other in the face that starts at {points[0]}"
    triangles = [[points[sources[corner][0]] for corner in triangle] for triangle in triangles]
    outline = area_vector(loops[0])
    return [t if sum(a * b for a, b in zip(area_vector(t), outline)) > 0 else t[::-1] for t in triangles]


def mesh_of(structure, name):
    vertices, polygons, slots, creases = [], [], [], []
    mesh = bpy.data.meshes.new(name)
    for slot, (material, solids) in enumerate(structure.solids.items()):
        mesh.materials.append(game_material(material))
        for solid in solids:
            numbers = {}
            for face in solid.faces:
                for loop in [face[0]] if len(face) == 1 else triangulated(face):
                    corners = []
                    for point in loop:
                        key = tuple(round(value, 5) for value in point)
                        if key not in numbers:
                            numbers[key] = len(vertices)
                            # The frame x, b, h is left-handed once b becomes the Z of the game.
                            vertices.append((point[0], -point[1], point[2]))
                        corners.append(numbers[key])
                    corners = [corner for index, corner in enumerate(corners) if corner != corners[index - 1]]
                    if len(corners) > 2:
                        polygons.append(corners[::-1])
                        slots.append(slot)
                        creases.append(math.cos(math.radians(solid.crease)) - 1e-4)
    mesh.from_pydata(vertices, [], polygons)
    mesh.polygons.foreach_set("material_index", slots)
    mesh.shade_smooth()
    mesh.normals_split_custom_set(smooth_normals(mesh, creases))
    return mesh


def smooth_normals(mesh, creases):
    """Normal of each corner: the faces around it that turn less than the crease, weighted by their area."""
    normals = [polygon.normal.copy() for polygon in mesh.polygons]
    weighted = [polygon.normal * polygon.area for polygon in mesh.polygons]
    around = [[] for _ in mesh.vertices]
    for polygon in mesh.polygons:
        for vertex in polygon.vertices:
            around[vertex].append(polygon.index)
    result = []
    for polygon in mesh.polygons:
        own, crease = normals[polygon.index], creases[polygon.index]
        for vertex in polygon.vertices:
            total = Vector()
            for other in around[vertex]:
                if other == polygon.index or own.dot(normals[other]) >= crease:
                    total += weighted[other]
            result.append(total.normalized())
    return result


def place(levels, parent=None, parent_origin=(0, 0, 0)):
    """Adds the nodes of a structure at every level, then those of its children."""
    x, b, h = levels[0].origin
    details = []
    for structure, suffix in zip(levels, SUFFIXES):
        name = structure.label + suffix
        mesh = mesh_of(structure, name)
        for vertex in mesh.vertices:
            vertex.co -= Vector((x, -b, h))
        detail = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(detail)
        details.append(detail)
    node = details[0]
    for detail in details[1:]:
        detail.parent = node
    node.parent = parent
    node.location = (x - parent_origin[0], parent_origin[1] - b, h - parent_origin[2])
    for children in zip(*(structure.children for structure in levels)):
        place(children, node, levels[0].origin)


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
    for total, share in zip(totals, SHARES):
        if total > max_triangles * share:
            raise ValueError(f"{total} triangles, the budget is {max_triangles * share:.0f}")
    opaque = [item["name"] for item in gltf["materials"] if item["name"] in ALPHA and item.get("alphaMode") != "BLEND"]
    if opaque:
        raise ValueError(f"materials that should be alpha blended: {', '.join(opaque)}")


def main():
    arguments = parse_arguments()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    make = load_models(arguments.script.resolve())[arguments.model]
    place([make(level) for level in range(len(SUFFIXES))])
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
