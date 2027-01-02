"""Runs in Blender, for build_people.py: turns the FBX files of Microsoft Rocketbox into arrays.

    blender --background --factory-startup --python extract_fbx.py -- JOBS.json

Each job reads one file. An avatar gives its mesh at several levels of detail, with four bones per vertex,
and an animation gives the place of every bone at each step. Axes are those of glTF: X to the left of the
person, Y up, Z forward, in metres.
"""

import json
import sys

import bpy
import numpy as np
from mathutils import Matrix

TO_GLTF = Matrix(((1, 0, 0, 0), (0, 0, 1, 0), (0, -1, 0, 0), (0, 0, 0, 1)))
BONES_PER_VERTEX = 4


def import_file(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=path)
    return next(item for item in bpy.data.objects if item.type == "ARMATURE")


def evaluated_mesh(item, ratio):
    modifiers = [modifier for modifier in item.modifiers if modifier.type == "ARMATURE"]
    for modifier in modifiers:
        item.modifiers.remove(modifier)
    decimate = None
    if ratio < 1.0:
        decimate = item.modifiers.new("reduce", "DECIMATE")
        decimate.ratio = ratio
        decimate.use_collapse_triangulate = True
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(item.evaluated_get(graph), depsgraph=graph)
    if decimate is not None:
        item.modifiers.remove(decimate)
    return mesh


def extract_avatar(job):
    armature = import_file(job["source"])
    item = max(
        (item for item in bpy.data.objects if item.type == "MESH" and not item.name.endswith("_facial")),
        key=lambda item: len(item.data.polygons),
    )
    bones = armature.data.bones
    arrays = {
        "bone_names": np.array([bone.name for bone in bones]),
        "bone_parents": np.array([bones.find(bone.parent.name) if bone.parent else -1 for bone in bones]),
        "bind": np.array([TO_GLTF @ armature.matrix_world @ bone.matrix_local for bone in bones]),
        "materials": np.array([material.name for material in item.data.materials]),
    }
    bone_of_group = {group.index: bones.find(group.name) for group in item.vertex_groups}
    to_gltf = TO_GLTF @ item.matrix_world
    item.data.calc_loop_triangles()
    full_count = len(item.data.loop_triangles)
    for level, wanted_count in enumerate(job["triangles"]):
        mesh = evaluated_mesh(item, min(wanted_count / full_count, 1.0))
        mesh.calc_loop_triangles()
        positions = np.empty(len(mesh.vertices) * 3, np.float32)
        mesh.vertices.foreach_get("co", positions)
        corner_normals = np.empty(len(mesh.loops) * 3, np.float32)
        mesh.corner_normals.foreach_get("vector", corner_normals)
        corner_uvs = np.empty(len(mesh.loops) * 2, np.float32)
        mesh.uv_layers[0].data.foreach_get("uv", corner_uvs)
        corner_vertices = np.empty(len(mesh.loops), np.int32)
        mesh.loops.foreach_get("vertex_index", corner_vertices)
        corners = np.empty(len(mesh.loop_triangles) * 3, np.int32)
        mesh.loop_triangles.foreach_get("loops", corners)
        materials = np.empty(len(mesh.loop_triangles), np.int32)
        mesh.loop_triangles.foreach_get("material_index", materials)

        joints = np.zeros((len(mesh.vertices), BONES_PER_VERTEX), np.int32)
        weights = np.zeros((len(mesh.vertices), BONES_PER_VERTEX), np.float32)
        for index, vertex in enumerate(mesh.vertices):
            strongest = sorted(vertex.groups, key=lambda group: -group.weight)[:BONES_PER_VERTEX]
            for place, group in enumerate(strongest):
                joints[index, place] = bone_of_group[group.group]
                weights[index, place] = group.weight
        rotation = np.array(to_gltf.to_3x3())
        arrays |= {
            f"positions_{level}": positions.reshape(-1, 3) @ rotation.T + np.array(to_gltf.translation),
            f"normals_{level}": corner_normals.reshape(-1, 3) @ rotation.T,
            f"uvs_{level}": corner_uvs.reshape(-1, 2),
            f"corner_vertices_{level}": corner_vertices,
            f"corners_{level}": corners.reshape(-1, 3),
            f"triangle_materials_{level}": materials,
            f"joints_{level}": joints,
            f"weights_{level}": weights,
        }
    np.savez(job["output"], **arrays)


def extract_animation(job):
    armature = import_file(job["source"])
    mover = bpy.data.objects.get("MotionExtractionHelper")
    scene = bpy.context.scene
    action = armature.animation_data.action
    first, last = (int(round(limit)) for limit in action.frame_range)
    frames = range(first, last + 1, job["frame_step"])
    names = [bone.name for bone in armature.pose.bones]
    places = np.empty((len(frames), len(names), 4, 4), np.float32)
    moves = np.zeros((len(frames), 3), np.float32)
    for index, frame in enumerate(frames):
        scene.frame_set(frame)
        root = TO_GLTF @ armature.matrix_world
        for bone_index, bone in enumerate(armature.pose.bones):
            places[index, bone_index] = root @ bone.matrix
        if mover is not None:
            moves[index] = TO_GLTF @ mover.matrix_world.translation
    np.savez(
        job["output"],
        bone_names=np.array(names),
        places=places,
        moves=moves,
        frames_per_second=scene.render.fps / job["frame_step"],
    )


for job in json.loads(open(sys.argv[sys.argv.index("--") + 1], encoding="utf-8").read()):
    print("extracting", job["source"], flush=True)
    {"avatar": extract_avatar, "animation": extract_animation}[job["kind"]](job)
