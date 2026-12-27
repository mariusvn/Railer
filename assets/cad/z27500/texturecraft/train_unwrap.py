"""Unwraps the parts of the train that have painted textures.

cad run assets/cad/z27500/z27500.py --painting
blender --background --factory-startup --python assets/cad/z27500/texturecraft/train_unwrap.py -- OUTPUT_FOLDER [NAME ...]

Reads build/cad/z27500_painting.glb. Writes the coordinates of every triangle in
train_coordinates.bin, which z27500.py reads, and for each painted material `<name>.glb`, the
unwrapped parts, `<name>_around.glb`, the same parts with everything around them, and `<name>.json`,
the triangles for train_maps.py. The textures
of a part must be done again after a new unwrap. With names, the other parts keep their coordinates.
"""

import json
import math
import struct
import sys
import zlib
from array import array
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

FOLDER = Path(__file__).resolve().parent
FILE = FOLDER / "train_coordinates.bin"
SOURCE = FOLDER.parents[3] / "build/cad/z27500_painting.glb"
# Same as PAINTED in painted_parts.py: (pixels, sources).
SETS = {
    "bogie_painted": (4096, ("motor_bogie", "jacobs_bogie")),
    "coupler_painted": (2048, ("coupler",)),
    "roof_painted": (2048, ("motor_car_roof", "pantograph_car_roof", "trailer_roof")),
    "interior_seat_painted": (1024, ("second_class_seat", "first_class_seat")),
    "interior_shell_painted": (1024, ("second_class_shell", "first_class_shell")),
}
ISLAND_ANGLE = math.radians(66)
MARGIN_PIXELS = 4


def texel_share(name, centre, normal):
    """Less density where nobody looks: inside the bogies, under the parts."""
    if name.endswith("bogie"):
        if abs(centre.x) < 0.9 or normal.x * centre.x < -0.3 * abs(centre.x):
            return 0.3
        return 0.5 if normal.z < -0.7 else 1
    if name.endswith("roof"):
        return 0.4 if normal.z < -0.5 else 1
    if name.endswith("seat"):
        return 0.5 if normal.z < -0.5 else 1
    if name.endswith("shell"):
        return 1
    return 0.5 if centre.y > 0.75 else 1


def select_only(items):
    bpy.ops.object.select_all(action="DESELECT")
    for item in items:
        item.select_set(True)
    bpy.context.view_layer.objects.active = items[0]


def welded(item, origin):
    """Joins the corners of the triangles. Returns the corners of each triangle as they were listed."""
    mesh = item.data
    corners = [[mesh.vertices[index].co.copy() for index in polygon.vertices] for polygon in mesh.polygons]
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    number = geometry.faces.layers.int.new("number")
    for index, face in enumerate(geometry.faces):
        face[number] = index
    bmesh.ops.remove_doubles(geometry, verts=geometry.verts, dist=1e-5)
    geometry.to_mesh(mesh)
    geometry.free()
    return corners


def scale_islands(item):
    geometry = bmesh.from_edit_mesh(item.data)
    layer = geometry.loops.layers.uv.verify()
    unvisited = set(geometry.faces)
    while unvisited:
        front = [unvisited.pop()]
        island = list(front)
        while front:
            for loop in front.pop().loops:
                for other in loop.edge.link_loops:
                    if other.face not in unvisited:
                        continue
                    ends = {loop.vert: loop[layer].uv, loop.link_loop_next.vert: loop.link_loop_next[layer].uv}
                    if all((ends[corner.vert] - corner[layer].uv).length < 1e-5 for corner in (other, other.link_loop_next)):
                        unvisited.remove(other.face)
                        front.append(other.face)
                        island.append(other.face)
        area = sum(face.calc_area() for face in island) or 1e-9
        centre = sum((face.calc_center_median() * face.calc_area() for face in island), Vector()) / area
        normal = sum((face.normal * face.calc_area() for face in island), Vector()) / area
        share = texel_share(item.name, centre, normal)
        for face in island:
            for loop in face.loops:
                loop[layer].uv *= share
    bmesh.update_edit_mesh(item.data)


def unwrap(name, pixels, items):
    for item in items:
        select_only([item])
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.smart_project(angle_limit=ISLAND_ANGLE, island_margin=0, area_weight=0.6, correct_aspect=True)
        bpy.ops.object.mode_set(mode="OBJECT")
    select_only(items)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    for item in items:
        scale_islands(item)
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="CARDINAL", scale=True, margin_method="FRACTION", margin=MARGIN_PIXELS / pixels, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")
    for item in items:
        layer, used, surface = item.data.uv_layers.active.data, 0, 0
        for polygon in item.data.polygons:
            a, b, c = (layer[loop].uv for loop in polygon.loop_indices)
            used += abs((b - a).cross(c - a)) / 2
            surface += polygon.area
        print(f"{item.name}: {len(item.data.polygons)} triangles, {surface:.1f} m2, {used:.1%} of the image, {pixels * math.sqrt(used / surface):.0f} pixels per metre")


def coordinates_of(item, corners):
    """Three (u, v) for each listed triangle, v downwards. A face lost in the weld gets the origin."""
    layer, number = item.data.uv_layers.active.data, item.data.attributes["number"].data
    rows = [[(0, 0)] * 3 for _ in corners]
    for polygon in item.data.polygons:
        index = number[polygon.index].value
        loops = [(item.data.vertices[item.data.loops[loop].vertex_index].co, layer[loop].uv) for loop in polygon.loop_indices]
        rows[index] = [(uv.x, 1 - uv.y) for corner in corners[index] for _, uv in [min(loops, key=lambda pair: (pair[0] - corner).length)]]
    return rows


def write_coordinates(sources):
    header, values = {}, array("H")
    if FILE.is_file():
        data = zlib.decompress(FILE.read_bytes())
        size = struct.unpack_from("<I", data)[0]
        known = array("H", data[4 + size :])
        for source, (check, first, count) in json.loads(data[4 : 4 + size]).items():
            if source not in sources:
                header[source] = (check, len(values), count)
                values.extend(known[first : first + 6 * count])
    for source, (check, rows) in sources.items():
        header[source] = (check, len(values), len(rows))
        values.extend(round(min(max(value, 0), 1) * 65535) for row in rows for corner in row for value in corner)
    text = json.dumps(header).encode()
    data = struct.pack("<I", len(text)) + text + values.tobytes()
    FILE.write_bytes(zlib.compress(data, 9))


def describe(path, items, listed):
    """Shape and plain material of every triangle, for train_maps.py."""
    triangles = []
    for item in items:
        materials = [without_counter(material.name) for material in item.data.materials]
        plain = {}
        for polygon in item.data.polygons:
            plain[item.data.attributes["number"].data[polygon.index].value] = materials[polygon.material_index]
        for index, (corners, row) in enumerate(zip(listed[item.name], coordinates_of(item, listed[item.name]))):
            if index in plain:
                triangles.append([item.name, plain[index], [list(corner) for corner in corners], row])
    path.write_text(json.dumps(triangles))


def without_counter(name):
    return name.partition(".")[0]


def export(path, items):
    select_only(items)
    bpy.ops.export_scene.gltf(filepath=str(path), export_format="GLB", use_selection=True, export_animations=False, export_yup=True, export_apply=False)


def main():
    folder, *wanted = sys.argv[sys.argv.index("--") + 1 :]
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(SOURCE))
    found = {}
    for name, (pixels, sources) in SETS.items():
        if wanted and name not in wanted:
            continue
        items = [bpy.data.objects[source] for source in sources]
        listed = {item.name: welded(item, item.location) for item in items}
        unwrap(name, pixels, items)
        for item in items:
            found[item.name] = (item["fingerprint"], coordinates_of(item, listed[item.name]))
        for item in items:
            # Smooth shading, as in the game.
            geometry = bmesh.new()
            geometry.from_mesh(item.data)
            for face in geometry.faces:
                face.smooth = True
            for edge in geometry.edges:
                edge.smooth = edge.is_manifold and edge.calc_face_angle() < math.radians(37)
            geometry.to_mesh(item.data)
            geometry.free()
        describe(folder / f"{name}.json", items, listed)
        export(folder / f"{name}_around.glb", [*items, *(bpy.data.objects[f"{source}_around"] for source in sources if f"{source}_around" in bpy.data.objects)])
        painted = bpy.data.materials.new(name)
        for item in items:
            item.data.materials.clear()
            item.data.materials.append(painted)
            for polygon in item.data.polygons:
                polygon.material_index = 0
        export(folder / f"{name}_parts.glb", items)
    write_coordinates(found)


main()
