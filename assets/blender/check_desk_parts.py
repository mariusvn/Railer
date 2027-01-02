"""Faults of a desk that only show from close by: labels hidden, covered or off their panel, and controls that float or whose foot moves.

blender --background --factory-startup --python assets/blender/check_desk_parts.py -- VEHICLE [CAB.glb CAB.ron]

Reads the prints of assets/cad/VEHICLE/cab_prints.py and the parts of cab.ron.
"""

import importlib
import math
import re
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

PROJECT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(PROJECT))
vehicle, *paths = sys.argv[sys.argv.index("--") + 1 :]
folder = PROJECT / "content-packs/vehicles" / vehicle
model, cab = paths or (folder / "cab.glb", folder / "cab.ron")
text = open(cab, encoding="utf-8").read()
blender_axes = lambda x, y, z: Vector((x, -z, y))
numbers = lambda words: [float(word) for word in words.split(",")]
eye = blender_axes(*numbers(re.search(r"eye_point: \(([^)]*)\)", text)[1]))
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(model))
bpy.context.view_layer.update()


def tree_of(items):
    points, faces, owners = [], [], []
    for item in items:
        item.data.calc_loop_triangles()
        start = len(points)
        points += [item.matrix_world @ vertex.co for vertex in item.data.vertices]
        for triangle in item.data.loop_triangles:
            faces.append([start + k for k in triangle.vertices])
            owners.append((item.name, item.data.materials[triangle.material_index].name))
    return BVHTree.FromPolygons(points, faces, all_triangles=True), owners


solid = [item for item in bpy.data.objects if item.type == "MESH" and "_LOD" not in item.name]
everything, owners = tree_of(solid)
desk, desk_owners = tree_of([item for item in solid if item.name == "cab"])
faults = []

frame = importlib.import_module(f"assets.cad.{vehicle}.cab_frame")
prints = importlib.import_module(f"assets.cad.{vehicle}.cab_prints")
if hasattr(frame, "body_axes"):
    world = lambda point: blender_axes(*frame.body_axes(point))
else:
    world = lambda point: Vector([value / 1000 for value in point])
for item in prints.PRINTS:
    panel, turn = frame.PANELS[item.panel], math.radians(item.angle)
    place = lambda a, b, w: world(panel.place(item.u + a * math.cos(turn) - b * math.sin(turn), item.v + a * math.sin(turn) + b * math.cos(turn), item.lift + w))
    half, tall = item.width * 0.46, item.height * 0.44
    hit = desk.ray_cast(place(0, 0, 1), place(0, 0, 0) - place(0, 0, 1), 0.003)
    if hit[0] is None or not re.search("print|dials|labels", desk_owners[hit[2]][1]):
        continue  # Printed on a part of its own.
    spots = [(a * half, b * tall) for a in (-1, -0.5, 0, 0.5, 1) for b in (-1, 0, 1)]
    hidden, covers, off, over = 0, set(), 0, set()
    for a, b in spots:
        target = place(a, b, 0.3)
        way = target - eye
        found = everything.ray_cast(eye, way.normalized(), way.length - 0.002)
        while found[0] is not None and re.search("glass|needle", owners[found[2]][1]) and way.length - 0.002 > (found[0] - eye).length + 0.001:
            start = found[0] + way.normalized() * 0.0005
            found = everything.ray_cast(start, way.normalized(), (target - start).length - 0.002)
        if found[0] is not None:
            hidden += 1
            covers.add(" ".join(owners[found[2]]))
    small = item.width < 90 and item.height < 30
    if small:
        for a in (-1, 1):
            for b in (-1, 1):
                corner = place(a * item.width * 0.49, b * item.height * 0.48, -0.2)
                down = (place(0, 0, 0) - place(0, 0, 1)).normalized()
                start, left = corner, 0.006
                found = everything.ray_cast(start, down, left)
                while found[0] is not None and re.search("print|labels|label_plate", owners[found[2]][1]):
                    start = found[0] + down * 0.0001
                    found = everything.ray_cast(start, down, 0.006)
                off += found[0] is None
        for a, b in spots:
            above = everything.ray_cast(place(a, b, 40), place(0, 0, 0) - place(0, 0, 1), 0.0385)
            if above[0] is not None:
                over.add(" ".join(owners[above[2]]))
    share = 100 * hidden / len(spots)
    if small and share > 20 and item.panel not in ("post", "post_middle", "bulkhead", "left_wall"):
        faults.append(f"label {item.name} ({item.text!r}): {share:.0f} % hidden from the seat by {', '.join(sorted(covers)[:2])}")
    if off:
        faults.append(f"label {item.name} ({item.text!r}): {off} corners off the panel")
    if over:
        faults.append(f"label {item.name} ({item.text!r}): under {', '.join(sorted(over)[:3])}")

LEVER = re.compile(r"^(lever|button_horn)")
for node, kind, axis, start, end in re.findall(r'\(node: "([^"]+)", movement: (\w+)\(axis: \(([^)]*)\), start_\w+: (-?[\d.]+), end_\w+: (-?[\d.]+)\)', text):
    item = bpy.data.objects.get(node)
    if item is None or kind == "Rotation" and not LEVER.match(node) or node.startswith(("needle", "bar_", "drum", "kvb_wheel", "index", "pedal")):
        continue
    axis, vertices = blender_axes(*numbers(axis)).normalized(), [item.matrix_world @ vertex.co for vertex in item.data.vertices]
    origin = item.matrix_world.translation
    others, _ = tree_of([other for other in solid if other != item])
    gaps = []
    for way in [axis * (float(end) - float(start) or 1)] if kind == "Translation" else [axis, -axis]:
        way = way.normalized()
        reach = max(vertex.dot(way) for vertex in vertices)
        base = [vertex for vertex in vertices if vertex.dot(way) > reach - 0.0012]
        found = [others.ray_cast(vertex - way * 0.0005, way, 0.05) for vertex in base[:: max(1, len(base) // 24)]]
        through = [others.ray_cast(vertex - way * 0.02, way, 0.0205) for vertex in base[:: max(1, len(base) // 24)]]
        sunk = sum(one[0] is not None for one in through)
        reached = [one[3] for one in found if one[0] is not None]
        # A button that goes past the edge of its panel has nothing below a part of its foot.
        alone = sum(one[0] is None and two[0] is None for one, two in zip(found, through)) / len(found)
        gaps.append(50 if alone > 0.1 else 0 if sunk > len(through) * 0.3 else 1000 * (sorted(reached)[len(reached) // 2] if reached else 0.05))
    if min(gaps) > 2 and not LEVER.match(node):
        faults.append(f"{node}: stands {min(gaps):.0f} mm above what is below it")
    if LEVER.match(node) and kind == "Rotation":
        # The foot of a stick: wide and low, and it tilts with it.
        up = max((Vector((0, 0, 1)), axis), key=lambda way: 0)
        foot = [vertex for vertex in vertices if 0 <= (vertex - origin).z < 0.016]
        wide = max(((vertex - origin) - axis * (vertex - origin).dot(axis)).length for vertex in foot) if foot else 0
        reaches = [(vertex - origin).length for vertex in foot]
        # A ball looks the same whatever its angle.
        is_ball = foot and max(reaches) - min(reaches) < 0.0025
        if abs(axis.z) < 0.5 and wide > 0.019 and not is_ball:
            faults.append(f"{node}: its foot, {2000 * wide:.0f} mm wide, tilts with it")
print(f"DESK {vehicle}: {len(faults)} faults")
for fault in faults:
    print("DESK  ", fault)
