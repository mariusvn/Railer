"""Runs in Blender, for build_cars.py: turns the FBX files of the cars of AWSIM into arrays.

    blender --background --factory-startup --python extract_cars.py -- JOBS.json

Gives the body with its windows and its lights in one mesh, and each wheel around its axle, at several levels
of detail. Axes are those of glTF: X to the left of the driver, Y up, Z forward, in metres.
"""

import json
import sys

import bpy
import numpy as np
from mathutils import Matrix

TO_GLTF = np.array(((1, 0, 0), (0, 0, 1), (0, -1, 0)), np.float64)


def joined(items, name):
    """A new object, in the axes of the world."""
    copies = []
    for item in items:
        copy = item.copy()
        copy.data = item.data.copy()
        copy.data.transform(item.matrix_world)
        copy.parent = None
        copy.matrix_world = Matrix.Identity(4)
        # The first set of coordinates is the one of the textures.
        layers = copy.data.uv_layers
        while len(layers) > 1:
            layers.remove(layers[-1])
        layers[0].name = "uv"
        bpy.context.collection.objects.link(copy)
        copies.append(copy)
    bpy.ops.object.select_all(action="DESELECT")
    for copy in copies:
        copy.select_set(True)
    bpy.context.view_layer.objects.active = copies[0]
    if len(copies) > 1:
        bpy.ops.object.join()
    result = bpy.context.view_layer.objects.active
    result.name = name
    return result


def level_arrays(item, wanted_count, origin):
    item.data.calc_loop_triangles()
    ratio = min(wanted_count / len(item.data.loop_triangles), 1.0)
    modifier = item.modifiers.new("reduce", "DECIMATE")
    modifier.ratio = ratio
    modifier.use_collapse_triangulate = True
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(item.evaluated_get(graph), depsgraph=graph)
    item.modifiers.remove(modifier)
    mesh.calc_loop_triangles()

    def read(collection, attribute, size, kind):
        values = np.empty(len(collection) * size, kind)
        collection.foreach_get(attribute, values)
        return values.reshape(-1, size) if size > 1 else values

    corners = read(mesh.loop_triangles, "loops", 3, np.int32).reshape(-1)
    vertices = read(mesh.loops, "vertex_index", 1, np.int32)[corners]
    return {
        "positions": (read(mesh.vertices, "co", 3, np.float32)[vertices] - origin) @ TO_GLTF.T,
        "normals": read(mesh.corner_normals, "vector", 3, np.float32)[corners] @ TO_GLTF.T,
        "uvs": read(mesh.uv_layers[0].data, "uv", 2, np.float32)[corners],
        "materials": read(mesh.loop_triangles, "material_index", 1, np.int32),
    }


def extract(job):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=job["source"])
    meshes = [item for item in bpy.data.objects if item.type == "MESH"]
    wheels = [item for item in meshes if item.name.startswith("Wheel")]
    hidden = ("Collider", "Steering")
    body = [item for item in meshes if item not in wheels and not item.name.startswith(hidden)]
    arrays = {"wheel_names": np.array([wheel.name for wheel in wheels])}
    arrays["wheel_places"] = np.array([TO_GLTF @ np.array(wheel.matrix_world.translation) for wheel in wheels])
    parts = [("body", joined(body, "body"), np.zeros(3), job["body_triangles"])]
    parts += [
        (f"wheel{index}", joined([wheel], f"wheel{index}"), np.array(wheel.matrix_world.translation), job["wheel_triangles"])
        for index, wheel in enumerate(wheels)
    ]
    for name, item, origin, counts in parts:
        arrays[f"{name}_material_names"] = np.array([material.name if material else "" for material in item.data.materials])
        for level, count in enumerate(counts):
            for key, values in level_arrays(item, count, origin).items():
                arrays[f"{name}_{key}_{level}"] = values
    np.savez(job["output"], **arrays)


for job in json.loads(open(sys.argv[sys.argv.index("--") + 1], encoding="utf-8").read()):
    extract(job)
