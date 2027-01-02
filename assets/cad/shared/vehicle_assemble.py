"""Last Blender step of a vehicle: painted units and plain fittings become the nodes of the game. See vehicle_build.py.

blender --background --python vehicle_assemble.py -- PLAN.json MODEL.glb

PLAN has `files`, the `unit.glb` of each painted unit and the `optimized.glb` of the fittings, and `nodes`: for each one its
parent, its place and its parts: [source, is turned by half a turn], then a place in metres for what is there several times,
such as a seat. The finishes of a unit become one material, `<unit>_painted`. The fittings keep theirs.
"""

import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix

LEVELS = ("", "_LOD1", "_LOD2")
TURNS = (Matrix(), Matrix.Rotation(math.pi, 4, "Z"))

plan, output = sys.argv[sys.argv.index("--") + 1 :]
plan = json.loads(Path(plan).read_text(encoding="utf-8"))
bpy.ops.wm.read_factory_settings(use_empty=True)
sources = {}
for file in map(Path, plan["files"]):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(file.resolve()))
    painted = None
    if file.name == "unit.glb":
        painted = bpy.data.materials.new(f"{file.parent.name}_painted")
        painted.use_nodes = True
        painted.use_backface_culling = True
        painted.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.4, 0.3, 0.25, 1)
    for item in set(bpy.data.objects) - before:
        if item.type == "MESH":
            sources[item.name] = (item.data, painted)
for item in list(bpy.data.objects):
    bpy.data.objects.remove(item)


def joined(name, parts):
    """One object. Each painted unit is one draw, and so is each plain finish."""
    geometry, materials = bmesh.new(), []
    for source, is_turned, *place in parts:
        mesh, painted = sources[source]
        copy = mesh.copy()
        copy.transform(Matrix.Translation(place[0] if place else (0, 0, 0)) @ TURNS[bool(is_turned)])
        slots = []
        for material in copy.materials:
            kept = painted or material
            if kept not in materials:
                materials.append(kept)
            slots.append(materials.index(kept))
        for polygon in copy.polygons:
            polygon.material_index = slots[polygon.material_index]
        geometry.from_mesh(copy)
    mesh = bpy.data.meshes.new(name)
    geometry.to_mesh(mesh)
    geometry.free()
    for material in materials:
        mesh.materials.append(material)
    item = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(item)
    return item


created = {}
for name, node in plan["nodes"].items():
    for level in LEVELS:
        item = joined(name + level, [(source + level, *others) for source, *others in node["parts"]])
        item.location = node["place"] if not level else (0, 0, 0)
        item.parent = created[name] if level else created.get(node["parent"])
        created[name + level] = item
# The same finish can come from several files. content/surfaces.ron finds it by its name, without the number that Blender adds.
used = {material for item in created.values() for material in item.data.materials}
for material in set(bpy.data.materials) - used:
    bpy.data.materials.remove(material)
for material in used:
    plain = material.name.partition(".")[0]
    if plain not in bpy.data.materials:
        material.name = plain
bpy.ops.object.select_all(action="SELECT")
bpy.ops.export_scene.gltf(filepath=str(Path(output).resolve()), export_format="GLB", export_texcoords=True, export_animations=False, export_yup=True)
for level in LEVELS:
    counts = {}
    for name, item in created.items():
        if name.endswith(level) if level else "_LOD" not in name:
            item.data.calc_loop_triangles()
            counts[name] = len(item.data.loop_triangles)
    print(f"node triangles{level or ' full'}: {sum(counts.values())}", *(f"{name} {count}" for name, count in counts.items()))
