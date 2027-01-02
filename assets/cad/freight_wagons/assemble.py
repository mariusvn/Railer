"""Second Blender step of the freight wagons: one painted material for each unit, whatever its level of detail.

blender --background --python assemble.py -- unit OPTIMIZED.glb PIXELS UNIT.glb
blender --background --python assemble.py -- wagon WAGON.json MODEL.glb

A unit keeps its plain finishes, for the bakes: they become one material in the wagon. The reduced levels take their
texture coordinates from the nearest place of the full one.
"""

import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

LEVELS = ("", "_LOD1", "_LOD2")
WELD, MARGIN = 1e-5, 6
SMOOTH_ANGLE, ISLAND_ANGLE = math.radians(37), math.radians(60)
HALF_TURN = Matrix.Rotation(math.pi, 4, "Z")
# Small texts need more texels than the rest of the wagon.
ENLARGED = {"panel_black": 2.3, "container_rust_roof": 0.5, "container_blue_roof": 0.5, "reefer_roof": 0.5, "hidden_steel": 0.25, "tarpaulin_inside": 0.5}
# Axis height, radius and end of the cylinder, in metres: unrolled in one piece, without a seam between its rings.
ROUND = {"tank_grey": (2.72, 1.45, 7.2), "tank_white": (2.72, 1.45, 7.2), "gas_white": (2.7, 1.515, 7.6), "gas_orange": (2.7, 1.515, 7.6)}
WHEEL_RADIUS = 0.46


def read(path):
    bpy.ops.import_scene.gltf(filepath=str(Path(path).resolve()))


def export(path):
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=str(Path(path).resolve()), export_format="GLB", export_texcoords=True, export_animations=False, export_yup=True)


def shade(mesh):
    if "custom_normal" in mesh.attributes:
        mesh.attributes.remove(mesh.attributes["custom_normal"])
    geometry = bmesh.new()
    geometry.from_mesh(mesh)
    bmesh.ops.remove_doubles(geometry, verts=geometry.verts, dist=WELD)
    for face in geometry.faces:
        face.smooth = True
    for edge in geometry.edges:
        edge.smooth = edge.is_manifold and edge.calc_face_angle() < SMOOTH_ANGLE
    geometry.to_mesh(mesh)
    geometry.free()


def islands(mesh):
    """Faces joined through edges whose two sides have the same texture coordinates."""
    layer, parent = mesh.uv_layers.active.data, list(range(len(mesh.polygons)))

    def root(index):
        while parent[index] != index:
            parent[index] = parent[parent[index]]
            index = parent[index]
        return index

    known = {}
    for polygon in mesh.polygons:
        loops = list(polygon.loop_indices)
        for a, b in zip(loops, loops[1:] + loops[:1]):
            corners = [(mesh.loops[k].vertex_index, round(layer[k].uv.x, 5), round(layer[k].uv.y, 5)) for k in (a, b)]
            key = tuple(sorted(corners))
            if key in known:
                parent[root(polygon.index)] = root(known[key])
            known[key] = polygon.index
    groups = {}
    for polygon in mesh.polygons:
        groups.setdefault(root(polygon.index), []).append(polygon)
    return list(groups.values())


def unroll(node):
    """Sides of a tank: along the wagon and around it, in metres. Its ends: seen from the end."""
    mesh = node.data
    layer = mesh.uv_layers.active.data
    for polygon in mesh.polygons if node.name == "half" else ():
        place = ROUND.get(mesh.materials[polygon.material_index].name)
        if not place:
            continue
        height, radius, end = place
        corners = [mesh.vertices[mesh.loops[k].vertex_index].co for k in polygon.loop_indices]
        reach = [math.hypot(c.x, c.z - height) for c in corners]
        if min(abs(c.y) for c in corners) > end - 0.01:
            values = [(c.x + 20, c.z) for c in corners]
        elif min(reach) > radius * 0.9 and max(reach) < radius + 0.04:
            # The seam runs along the bottom.
            turns = [math.atan2(c.x, c.z - height) for c in corners]
            middle = math.atan2(polygon.center.x, polygon.center.z - height)
            turns = [t + math.tau * round((middle - t) / math.tau) for t in turns]
            values = [(t * radius, c.y) for t, c in zip(turns, corners)]
        else:
            continue
        for k, value in zip(polygon.loop_indices, values):
            layer[k].uv = value


def area(points):
    return abs(sum(a.x * b.y - b.x * a.y for a, b in zip(points, points[1:] + points[:1]))) / 2


def unwrap(nodes, pixels):
    for node in nodes:
        if not node.data.uv_layers:
            node.data.uv_layers.new(name="UVMap")
    bpy.ops.object.select_all(action="DESELECT")
    for node in nodes:
        node.select_set(True)
    bpy.context.view_layer.objects.active = nodes[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=ISLAND_ANGLE, island_margin=0, area_weight=1, correct_aspect=True)
    bpy.ops.object.mode_set(mode="OBJECT")
    for node in nodes:
        mesh = node.data
        unroll(node)
        layer = mesh.uv_layers.active.data
        for group in islands(mesh):
            size = sum(area([layer[k].uv for k in polygon.loop_indices]) for polygon in group)
            real = sum(polygon.area for polygon in group)
            scale = math.sqrt(real / max(size, 1e-12)) * ENLARGED.get(mesh.materials[group[0].material_index].name, 1)
            for polygon in group:
                for k in polygon.loop_indices:
                    layer[k].uv = layer[k].uv * scale
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(rotate=True, rotate_method="CARDINAL", scale=True, margin_method="FRACTION", margin=MARGIN / pixels, shape_method="CONCAVE")
    bpy.ops.object.mode_set(mode="OBJECT")


def borrow_coordinates(source, target):
    """Each face takes the island of the nearest face that looks the same way, and each corner its nearest place on it."""
    mesh = source.data
    layer = mesh.uv_layers.active.data
    groups = islands(mesh)
    points = [vertex.co.copy() for vertex in mesh.vertices]
    faces = [polygon for group in groups for polygon in group]
    group_of = [index for index, group in enumerate(groups) for _ in group]
    sizes = [max(sum(polygon.area for polygon in group), 1e-9) for group in groups]
    trees = {}
    tree = BVHTree.FromPolygons(points, [list(polygon.vertices) for polygon in faces])
    if not target.data.uv_layers:
        target.data.uv_layers.new(name="UVMap")
    result = target.data.uv_layers.active.data
    for polygon in target.data.polygons:
        found = tree.find_nearest_range(polygon.center, 0.3) or [tree.find_nearest(polygon.center)]
        # An island much smaller than the face would be drawn out over it, such as the edge of a plate over a whole side.
        too_small = lambda index: min(2, 0.3 * max(0, polygon.area / sizes[group_of[index]] - 1))
        _, _, index, _ = min(found, key=lambda hit: hit[3] + 2 * (1 - hit[1].dot(polygon.normal)) + too_small(hit[2]))
        group = group_of[index]
        if group not in trees:
            trees[group] = BVHTree.FromPolygons(points, [list(face.vertices) for face in groups[group]])
        corners = [target.data.vertices[target.data.loops[k].vertex_index].co for k in polygon.loop_indices]
        values = []
        for corner in corners:
            # A little inside the face: a corner on a seam must fall on the side of its face.
            place, _, near, _ = trees[group].find_nearest(corner.lerp(polygon.center, 0.02))
            values.append(read_coordinates(mesh, groups[group][near], place))
        if is_stretched(corners, values):
            # The island is narrower than the face: go on beyond its edge, rather than pull its border over the face.
            values = [read_coordinates(mesh, faces[index], corner) for corner in corners]
        for k, value in zip(polygon.loop_indices, values):
            result[k].uv = value


def read_coordinates(mesh, face, place):
    """Texture coordinates of a place in the plane of a face, beyond its edges too."""
    layer, loops = mesh.uv_layers.active.data, list(face.loop_indices)
    best = None
    for second, third in zip(loops[1:], loops[2:]):
        a, b, c = (mesh.vertices[mesh.loops[j].vertex_index].co for j in (loops[0], second, third))
        u, v, w = b - a, c - a, place - a
        uu, uv, vv, wu, wv = u.dot(u), u.dot(v), v.dot(v), w.dot(u), w.dot(v)
        scale = uu * vv - uv * uv
        if scale < 1e-18:
            continue
        s, t = (vv * wu - uv * wv) / scale, (uu * wv - uv * wu) / scale
        outside = max(0, -s, -t, s + t - 1)
        if best is None or outside < best[0]:
            best = outside, layer[loops[0]].uv * (1 - s - t) + layer[second].uv * s + layer[third].uv * t
    return best[1] if best else layer[loops[0]].uv.copy()


def is_stretched(corners, values, limit=1.6):
    """Whether one edge has far fewer texels for its length than another."""
    pairs = [(a, b, c, d) for a, b, c, d in zip(corners, corners[1:] + corners[:1], values, values[1:] + values[:1]) if (b - a).length > 1e-4]
    shares = [(d - c).length / (b - a).length for a, b, c, d in pairs]
    return bool(shares) and max(shares) > limit * max(min(shares), 1e-9)


def triangles(item):
    item.data.calc_loop_triangles()
    return len(item.data.loop_triangles)


def make_unit(source, pixels, output):
    read(source)
    items = {item.name: item for item in bpy.data.objects if item.type == "MESH"}
    for item in items.values():
        shade(item.data)
    nodes = [item for name, item in items.items() if "_LOD" not in name]
    unwrap(nodes, int(pixels))
    for node in nodes:
        for level in LEVELS[1:]:
            if node.name + level in items:
                borrow_coordinates(node, items[node.name + level])
    export(output)


def joined(name, meshes, material):
    """One object, one material, so one draw."""
    geometry = bmesh.new()
    for mesh, place in meshes:
        copy = mesh.copy()
        copy.transform(place)
        geometry.from_mesh(copy)
    for face in geometry.faces:
        face.material_index = 0
    mesh = bpy.data.meshes.new(name)
    geometry.to_mesh(mesh)
    geometry.free()
    mesh.materials.append(material)
    item = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(item)
    return item


def plain_material(name, colour):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    material.use_backface_culling = True
    inputs = material.node_tree.nodes["Principled BSDF"].inputs
    inputs["Base Color"].default_value, inputs["Roughness"].default_value = (*colour, 1), 0.7
    return material


def make_wagon(settings, output):
    """WAGON.json: see `WAGONS` in build.py."""
    wagon = json.loads(Path(settings).read_text(encoding="utf-8"))
    for unit in wagon["units"]:
        read(unit)
    sources = {item.name: item.data for item in bpy.data.objects if item.type == "MESH"}
    for item in list(bpy.data.objects):
        bpy.data.objects.remove(item)
    body, gear, load = (bpy.data.materials.get(name) or plain_material(name, (0.2, 0.2, 0.2)) for name in wagon["materials"])
    still, created = Matrix(), {}

    def node(name, parts, material, place=(0, 0, 0), parent=None):
        for level in LEVELS:
            item = joined(name + level, [(sources[part + level], matrix) for part, matrix in parts], material)
            item.location = place if not level else (0, 0, 0)
            item.parent = created[name] if level else parent
            created[name + level] = item

    node("body", [("half", still), ("half", HALF_TURN), ("details", still)], body)
    for name, pieces in wagon["loads"].items():
        places = [(part, Matrix.Translation(Vector(place) / 1000) @ Matrix.Rotation(math.radians(turn), 4, "Z")) for part, place, turn in pieces]
        node(name, places, load, parent=created["body"])
    for number, side in ((1, -1), (2, 1)):
        node(f"bogie_{number}", [("bogie", still if side < 0 else HALF_TURN)], gear, (0, side * wagon["half_distance"], 0))
        for k, along in enumerate((-1, 1)):
            node(f"wheelset_{2 * number - 1 + k}", [("wheelset", still)], gear, (0, along * wagon["wheelbase"] / 2, WHEEL_RADIUS), created[f"bogie_{number}"])
    export(output)
    for level in LEVELS:
        counts = {name: triangles(item) for name, item in created.items() if (name.endswith(level) if level else "_LOD" not in name)}
        loads = {name: count for name, count in counts.items() if name.startswith("load_")}
        print(f"node triangles{level or ' full'}: {sum(counts.values()) - sum(loads.values())}", *(f"{name} {count}" for name, count in loads.items()))


bpy.ops.wm.read_factory_settings(use_empty=True)
kind, *arguments = sys.argv[sys.argv.index("--") + 1 :]
{"unit": make_unit, "wagon": make_wagon}[kind](*arguments)
