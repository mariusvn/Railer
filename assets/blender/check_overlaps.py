"""Looks for faces that lie on each other and face the same way: they flicker in the game.

blender --background --factory-startup --python assets/blender/check_overlaps.py -- MODEL.glb [MODEL.glb ...]

At the full detail of each model, in its rest pose, points of every face look for another face less than GAP away, with the
same direction. Lists the areas by node and material, with a place (metres: x left, y rear, z up).
"""

import sys
from collections import defaultdict

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

GAP, STEP = 0.0004, 0.006
for file in sys.argv[sys.argv.index("--") + 1 :]:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=file)
    points, faces, owners = [], [], []
    for item in bpy.data.objects:
        if item.type != "MESH" or "_LOD" in item.name:
            continue
        mesh = item.data
        mesh.calc_loop_triangles()
        start = len(points)
        points += [item.matrix_world @ vertex.co for vertex in mesh.vertices]
        for triangle in mesh.loop_triangles:
            faces.append([start + k for k in triangle.vertices])
            owners.append(f"{item.name.split('.')[0]} {mesh.materials[triangle.material_index].name}")
    tree = BVHTree.FromPolygons(points, faces, all_triangles=True)
    normals = [(points[b] - points[a]).cross(points[c] - points[a]) for a, b, c in faces]
    found = defaultdict(lambda: [0.0, None, 0.0])
    for index, (a, b, c) in enumerate(faces):
        area = normals[index].length / 2
        if area < 1e-7:
            continue
        normal, a, b, c = normals[index].normalized(), points[a], points[b], points[c]
        count = max(1, min(24, int((area * 2) ** 0.5 / STEP)))
        places = [(i + 1 / 3, j + 1 / 3) for i in range(count) for j in range(count - i)]
        places += [(i + 2 / 3, j + 2 / 3) for i in range(count) for j in range(count - i - 1)]
        for i, j in places:
            place = a + (b - a) * (i / count) + (c - a) * (j / count)
            for _, other_normal, other, distance in tree.find_nearest_range(place, GAP):
                if other > index and other_normal.dot(normal) > 0.999:
                    # The nearest point must be right above or below, not on the edge of a neighbour.
                    o, p, q = (points[k] for k in faces[other])
                    flat = place - normal * (place - o).dot(normal)
                    sides = [(y - x).cross(flat - x).dot(other_normal) / max((y - x).length, 1e-9) for x, y in ((o, p), (p, q), (q, o))]
                    if min(sides) > 1e-5:
                        entry = found[tuple(sorted((owners[index], owners[other])))]
                        entry[0] += area / len(places)
                        entry[1] = entry[1] or tuple(round(k, 3) for k in place)
                        entry[2] = max(entry[2], abs((place - o).dot(normal)))
    print(f"OVERLAPS {file}: {sum(entry[0] for entry in found.values()) * 1e4:.1f} cm2")
    for (one, two), (area, place, gap) in sorted(found.items(), key=lambda pair: -pair[1][0])[:25]:
        print(f"OVERLAPS {area * 1e4:8.2f} cm2, {gap * 1000:.2f} mm apart: {one} / {two} near {place}")
