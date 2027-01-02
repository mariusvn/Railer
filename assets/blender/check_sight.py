"""What the driver sees of each instrument from the seat, and what hides the rest.

blender --background --factory-startup --python assets/blender/check_sight.py -- CAB.glb CAB.ron [LEAST [UP AHEAD]]

Casts rays from `eye_point` to each gauge over its whole movement, and to each lamp and screen. Lists those seen for less than LEAST
percent, 90 unless given, with the finishes in front of them. UP and AHEAD move the eye, in metres, to try another seat.
"""

import re
import sys
from collections import Counter

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

model, cab, *least = sys.argv[sys.argv.index("--") + 1 :]
LEAST = float(least[0]) if least else 90
UP, AHEAD = (float(word) for word in least[1:3]) if len(least) > 2 else (0, 0)
text = open(cab, encoding="utf-8").read()
LIT = re.compile(r"train_data_(?!validate)|Lamp$|Screen|DigitalSpeed|_lamp|active|raised|running|weakened|applied|in_circuit")
blender_axes = lambda x, y, z: Vector((x, -z, y))
numbers = lambda words: [float(word) for word in words.split(",")]
eye = blender_axes(*numbers(re.search(r"eye_point: \(([^)]*)\)", text)[1])) + Vector((0, -AHEAD, UP))
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=model)
bpy.context.view_layer.update()
points, faces, owners = [], [], []
for item in bpy.data.objects:
    if item.type == "MESH" and "_LOD" not in item.name:
        item.data.calc_loop_triangles()
        start = len(points)
        points += [item.matrix_world @ vertex.co for vertex in item.data.vertices]
        for triangle in item.data.loop_triangles:
            faces.append([start + k for k in triangle.vertices])
            owners.append((item.name, item.data.materials[triangle.material_index].name))
tree = BVHTree.FromPolygons(points, faces, all_triangles=True)
# Glass hides nothing, nor do needles over their own dial.
CLEAR = re.compile(r"glass|needle|sticker_red|dial_hub")
parts = re.findall(r'\(node: "([^"]+)", movement: (None|\w+\([^)]*\)[^)]*\)), represents: (.+?)(?:, value_range: \(([^)]*)\))?\),\n', text)
shares = []
for node, movement, represents, value_range in parts:
    is_gauge = bool(value_range)
    if not is_gauge and not LIT.search(represents) or node not in bpy.data.objects:
        continue
    item = bpy.data.objects[node]
    vertices = [item.matrix_world @ vertex.co for vertex in item.data.vertices]
    targets = []
    if is_gauge and movement != "None":
        axis = blender_axes(*numbers(re.search(r"axis: \(([^)]*)\)", movement)[1])).normalized()
        start, end = (float(word) for word in re.findall(r"(?:start|end)_\w+: (-?[\d.]+)", movement))
        origin = item.matrix_world.translation
        far = max(vertices, key=lambda place: ((place - origin) - axis * (place - origin).dot(axis)).length) if movement.startswith("Rotation") else sum(vertices, Vector()) / len(vertices)
        for k in range(13):
            value = start + (end - start) * k / 12
            if movement.startswith("Rotation"):
                # The tip of the needle, and half way: the figures are between both.
                arm = Matrix.Rotation(value * 3.14159265 / 180, 3, axis) @ (far - origin)
                targets += [origin + arm, origin + arm / 2]
            else:
                targets.append(far + axis * value)
    else:
        # Its near side only: a lamp or a wheel hides its own back.
        middle = sum(vertices, Vector()) / len(vertices)
        depths = [(vertex - middle).dot((eye - middle).normalized()) for vertex in vertices]
        near = [vertex for vertex, depth in zip(vertices, depths) if depth >= max(depths) - 0.25 * (max(depths) - min(depths))]
        targets = near[:: max(1, len(near) // 40)]
    hidden = Counter()
    for target in targets:
        way = target - eye
        reach, origin, blocker = way.length - 0.004, eye.copy(), None
        way.normalize()
        gone = 0
        while gone < reach:
            place, _, index, distance = tree.ray_cast(origin, way, reach - gone)
            if place is None:
                break
            if owners[index][0] != node and not CLEAR.search(owners[index][1]) and not (place - target).length < 0.012:
                blocker = owners[index]
                break
            gone += distance + 0.0005
            origin = eye + way * gone
        if blocker:
            hidden[f"{blocker[0]} {blocker[1]}"] += 1
    shares.append((100 * (1 - sum(hidden.values()) / len(targets)), node, represents, hidden))
poor = sorted(row for row in shares if row[0] < LEAST)
print(f"SIGHT {model}: {len(shares)} instruments, {len(poor)} seen for less than {LEAST:g} %")
for share, node, represents, hidden in poor:
    print(f"SIGHT {share:4.0f} % {node} [{represents}] behind", ", ".join(name for name, _ in hidden.most_common(2)))
