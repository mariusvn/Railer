"""Looks for faces that show their back: the engine does not draw them, so they are holes.

blender --background --python assets/blender/check_faces.py -- [--from X Y Z]... MODEL.glb [MODEL.glb ...]

Casts rays at the full detail of each model, from all around it, or from the points given for a cab (metres: x left, y rear,
z up), and lists where the first face met is seen from behind: share of the rays, then node, material and place.
"""

import math
import random
import sys
from collections import Counter

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

RAYS, CELL = 120_000, 0.25
arguments, eyes, files = sys.argv[sys.argv.index("--") + 1 :], [], []
while arguments:
    word = arguments.pop(0)
    if word == "--from":
        eyes.append(Vector([float(arguments.pop(0)) for _ in range(3)]))
    else:
        files.append(word)
for file in files:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=file)
    points, faces, owners = [], [], []
    for item in bpy.data.objects:
        if item.type != "MESH" or "_LOD" in item.name:
            continue
        start = len(points)
        points += [item.matrix_world @ vertex.co for vertex in item.data.vertices]
        for polygon in item.data.polygons:
            material = item.data.materials[polygon.material_index].name
            if "glass" not in material:
                faces.append([start + k for k in polygon.vertices])
                owners.append((item.name, material))
    tree = BVHTree.FromPolygons(points, faces)
    low, high = (Vector([function(p[k] for p in points) for k in range(3)]) for function in (min, max))
    random.seed(1)
    found, hits = Counter(), 0
    for _ in range(RAYS):
        way = Vector([random.gauss(0, 1) for _ in range(3)]).normalized()
        if eyes:
            origin = random.choice(eyes)
        else:
            # Never from far below: nobody looks up through the track.
            way.z = -abs(way.z) if random.random() < 0.85 else abs(way.z) * 0.3
            way.normalize()
            origin = Vector([random.uniform(a, b) for a, b in zip(low, high)]) - way * 40
        place, normal, index, _ = tree.ray_cast(origin, way)
        if place is None:
            continue
        hits += 1
        # A thin sheet drawn on both sides is fine.
        if normal.dot(way) > 0.02 and not any(other.dot(way) < -0.02 for _, other, _, _ in tree.find_nearest_range(place, 0.0015)):
            found[(*owners[index], tuple(round(math.floor(v / CELL) * CELL, 2) for v in place))] += 1
    print(f"FACES {file}: {sum(found.values()) / max(hits, 1):.3%} of {hits} rays meet the back of a face")
    for (node, material, place), count in found.most_common(14):
        print(f"FACES    {count:>5} {node} {material} near {place}")
