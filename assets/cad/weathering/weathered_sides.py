"""Puts the upright faces of a finished model on a painted sheet that several models share.

blender --background --factory-startup --python assets/cad/weathering/weathered_sides.py -- MODEL.glb MATERIAL:METRES[:HEIGHT] ...

The upright faces of MATERIAL become `MATERIAL_painted`. Its sheet starts at the top of each solid and goes down over
HEIGHT metres, METRES by default. It repeats along the wall every METRES. With HEIGHT 0 the sheet covers the whole
height of the solid, and turns around the vertical axis of the model: for tanks.
"""

import math
import sys
from pathlib import Path

import bpy

STEEPEST_SLOPE = 0.5


def tops_of_solids(mesh):
    """For each vertex, the lowest and the highest point of the solid it belongs to."""
    parent = list(range(len(mesh.vertices)))

    def root(vertex):
        while parent[vertex] != vertex:
            parent[vertex] = parent[parent[vertex]]
            vertex = parent[vertex]
        return vertex

    # The file splits the vertices along the sharp edges.
    places = {}
    for vertex in mesh.vertices:
        same = places.setdefault(tuple(round(value, 4) for value in vertex.co), vertex.index)
        parent[root(vertex.index)] = root(same)
    for polygon in mesh.polygons:
        first, *others = polygon.vertices
        for other in others:
            parent[root(other)] = root(first)
    limits = {}
    for vertex in mesh.vertices:
        low, high = limits.get(root(vertex.index), (math.inf, -math.inf))
        limits[root(vertex.index)] = min(low, vertex.co.z), max(high, vertex.co.z)
    return [limits[root(vertex.index)] for vertex in mesh.vertices]


def weather(node, sheets):
    mesh = node.data
    while mesh.uv_layers:
        mesh.uv_layers.remove(mesh.uv_layers[0])
    if not any(material.name in sheets for material in mesh.materials):
        return
    limits = tops_of_solids(mesh)
    layer = mesh.uv_layers.new(name="UVMap").data
    slots = {}
    for polygon in mesh.polygons:
        material = mesh.materials[polygon.material_index]
        if material.name not in sheets or abs(polygon.normal.z) > STEEPEST_SLOPE:
            continue
        metres, height = sheets[material.name]
        if material.name not in slots:
            painted = bpy.data.materials.get(f"{material.name}_painted") or material.copy()
            painted.name = f"{material.name}_painted"
            mesh.materials.append(painted)
            slots[material.name] = len(mesh.materials) - 1
        polygon.material_index = slots[material.name]
        level = math.hypot(polygon.normal.x, polygon.normal.y)
        along = (-polygon.normal.y / level, polygon.normal.x / level)
        middle = math.atan2(polygon.center.y, polygon.center.x)
        for loop in polygon.loop_indices:
            vertex = polygon.vertices[loop - polygon.loop_start]
            place = mesh.vertices[vertex].co
            low, high = limits[vertex]
            if height:
                layer[loop].uv = ((place.x * along[0] + place.y * along[1]) / metres, 1 - (high - place.z) / height)
                continue
            radius = math.hypot(place.x, place.y)
            angle = math.atan2(place.y, place.x)
            angle += 2 * math.pi * round((middle - angle) / (2 * math.pi))
            turns = max(1, round(2 * math.pi * radius / metres))
            layer[loop].uv = (angle / (2 * math.pi) * turns, 1 - (high - place.z) / (high - low))


def main():
    model, *arguments = sys.argv[sys.argv.index("--") + 1 :]
    sheets = {}
    for argument in arguments:
        name, metres, *height = argument.split(":")
        sheets[name] = float(metres), float(height[0]) if height else float(metres)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(Path(model).resolve()))
    for node in bpy.data.objects:
        if node.type == "MESH":
            weather(node, sheets)
    painted = sorted(material.name for material in bpy.data.materials if material.name.endswith("_painted"))
    assert painted == sorted(f"{name}_painted" for name in sheets), f"painted materials: {painted}"
    bpy.ops.export_scene.gltf(filepath=str(Path(model).resolve()), export_format="GLB", export_animations=False, export_yup=True)


try:
    main()
except Exception as error:
    print(f"Error: {error}")
    sys.exit(1)
