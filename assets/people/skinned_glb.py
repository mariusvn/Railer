"""Writes the persons and their animations as binary glTF files, for build_people.py.

Every person has the same 22 bones, in the same order. The fingers are closed once and for all as in the
animation of someone who stands, and the face does not move: nobody sees them from a train.
"""

import json
import re
import struct

import numpy as np

BONES = [
    "Pelvis", "Spine", "Spine1", "Spine2", "Neck", "Head",
    "L Clavicle", "L UpperArm", "L Forearm", "L Hand",
    "R Clavicle", "R UpperArm", "R Forearm", "R Hand",
    "L Thigh", "L Calf", "L Foot", "L Toe0",
    "R Thigh", "R Calf", "R Foot", "R Toe0",
]  # fmt: skip
# In place of the spine, above the thighs in the files: they keep the same place from the pelvis instead.
PARENTS = [-1, 0, 1, 2, 3, 4, 4, 6, 7, 8, 4, 10, 11, 12, 0, 14, 15, 16, 0, 18, 19, 20]
PREFIX = "Bip01 "
# About one second.
LOOP_STEPS = 16
FLOAT, UNSIGNED_BYTE, UNSIGNED_INT = 5126, 5121, 5125


class Glb:
    def __init__(self):
        self.content = bytearray()
        self.document = {
            "asset": {
                "version": "2.0",
                "generator": "Railer assets/people",
                "copyright": "Microsoft Rocketbox, Copyright (c) Microsoft Corporation, MIT License. Converted for Railer.",
            },
            "scene": 0,
            "nodes": [],
            "accessors": [],
            "bufferViews": [],
        }

    def add(self, values, component_type, kind, is_normalized=False, has_bounds=False):
        self.content.extend(b"\0" * (-len(self.content) % 4))
        data = values.tobytes()
        views, accessors = self.document["bufferViews"], self.document["accessors"]
        views.append({"buffer": 0, "byteOffset": len(self.content), "byteLength": len(data)})
        accessor = {"bufferView": len(views) - 1, "componentType": component_type, "count": len(values), "type": kind}
        if is_normalized:
            accessor["normalized"] = True
        if has_bounds:
            bounds = values.reshape(len(values), -1)
            accessor |= {"min": bounds.min(0).tolist(), "max": bounds.max(0).tolist()}
        accessors.append(accessor)
        self.content.extend(data)
        return len(accessors) - 1

    def write(self, path):
        self.content.extend(b"\0" * (-len(self.content) % 4))
        self.document["buffers"] = [{"byteLength": len(self.content)}]
        header = json.dumps(self.document, separators=(",", ":")).encode()
        header += b" " * (-len(header) % 4)
        size = 12 + 8 + len(header) + 8 + len(self.content)
        chunks = struct.pack("<4s2I", b"glTF", 2, size) + struct.pack("<I4s", len(header), b"JSON") + header
        path.write_bytes(chunks + struct.pack("<I4s", len(self.content), b"BIN\0") + self.content)


def bone_names(file):
    """A few avatars call their skeleton Bip02."""
    return [re.sub(r"^Bip\d+ ", PREFIX, str(name)) for name in file["bone_names"]]


def without_scale(matrices):
    """The centimetres of the FBX files are in the axes of their bones."""
    matrices = np.asarray(matrices, np.float64).copy()
    matrices[..., :3, :3] /= np.linalg.norm(matrices[..., :3, :3], axis=-2, keepdims=True)
    return matrices


def quaternions(rotations):
    """x, y, z, w, from matrices in the last two axes."""
    m = rotations
    squares = np.stack(
        [
            1 + m[..., 0, 0] - m[..., 1, 1] - m[..., 2, 2],
            1 - m[..., 0, 0] + m[..., 1, 1] - m[..., 2, 2],
            1 - m[..., 0, 0] - m[..., 1, 1] + m[..., 2, 2],
            1 + m[..., 0, 0] + m[..., 1, 1] + m[..., 2, 2],
        ],
        -1,
    )
    largest = np.argmax(squares, -1)
    x, y, z = m[..., 2, 1] - m[..., 1, 2], m[..., 0, 2] - m[..., 2, 0], m[..., 1, 0] - m[..., 0, 1]
    xy, xz, yz = m[..., 0, 1] + m[..., 1, 0], m[..., 0, 2] + m[..., 2, 0], m[..., 1, 2] + m[..., 2, 1]
    rows = [
        np.stack([squares[..., 0], xy, xz, x], -1),
        np.stack([xy, squares[..., 1], yz, y], -1),
        np.stack([xz, yz, squares[..., 2], z], -1),
        np.stack([x, y, z, squares[..., 3]], -1),
    ]
    chosen = np.take_along_axis(np.stack(rows, -2), largest[..., None, None], -2)[..., 0, :]
    return chosen / np.linalg.norm(chosen, axis=-1, keepdims=True)


def add_skeleton(glb, places):
    """One node per bone, in the order of `BONES`, at the places given in the axes of the person."""
    nodes = glb.document["nodes"]
    for index, bone in enumerate(BONES):
        local = places[index]
        if PARENTS[index] >= 0:
            local = np.linalg.inv(places[PARENTS[index]]) @ local
        node = {
            "name": bone,
            "translation": local[:3, 3].tolist(),
            "rotation": quaternions(local[:3, :3]).tolist(),
        }
        children = [child for child, parent in enumerate(PARENTS) if parent == index]
        if children:
            node["children"] = children
        nodes.append(node)


def write_person(path, avatar, hand_pose_file, to_texture, level_count):
    names = bone_names(avatar)
    parents = avatar["bone_parents"].tolist()
    bind = without_scale(avatar["bind"])
    finger_moves = closed_fingers(names, parents, bind, hand_pose_file)
    kept = [names.index(PREFIX + bone) for bone in BONES]
    # The fingers go with the hand, and the face with the head.
    place_of = []
    for index in range(len(names)):
        while index not in kept:
            index = parents[index]
        place_of.append(kept.index(index))
    place_of = np.array(place_of)

    glb = Glb()
    add_skeleton(glb, bind[kept])
    document = glb.document
    inverse_binds = np.linalg.inv(bind[kept]).swapaxes(1, 2).astype("<f4")
    document["skins"] = [{"joints": list(range(len(BONES))), "inverseBindMatrices": glb.add(inverse_binds, FLOAT, "MAT4")}]
    document["materials"] = [{"name": "person", "doubleSided": True, "pbrMetallicRoughness": {"metallicFactor": 0}}]
    document["meshes"] = []
    triangle_counts = []
    for level in range(level_count):
        joints, weights = avatar[f"joints_{level}"], avatar[f"weights_{level}"]
        weights = weights / np.maximum(weights.sum(1, keepdims=True), 1e-6)
        blended = np.einsum("vb,vbij->vij", weights, finger_moves[joints])
        positions = np.einsum("vij,vj->vi", blended[:, :3, :3], avatar[f"positions_{level}"]) + blended[:, :3, 3]

        corners = avatar[f"corners_{level}"]
        corner_vertices = avatar[f"corner_vertices_{level}"][corners].reshape(-1)
        corner_materials = np.repeat(avatar[f"triangle_materials_{level}"], 3)
        normals = np.einsum("vij,vj->vi", blended[corner_vertices, :3, :3], avatar[f"normals_{level}"][corners.reshape(-1)])
        normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-6)
        coordinates = to_texture(avatar[f"uvs_{level}"][corners.reshape(-1)], corner_materials)

        # Corners that share everything become one vertex.
        keys = np.column_stack([corner_vertices, np.round(normals * 200), np.round(coordinates * 16384)]).astype(np.int64)
        _, first, indices = np.unique(keys, axis=0, return_index=True, return_inverse=True)
        vertices = corner_vertices[first]
        merged_weights = np.zeros((len(vertices), len(BONES)))
        for place in range(joints.shape[1]):
            np.add.at(merged_weights, (np.arange(len(vertices)), place_of[joints[vertices, place]]), weights[vertices, place])
        strongest = np.argsort(-merged_weights, axis=1)[:, :4]
        kept_weights = np.take_along_axis(merged_weights, strongest, 1)
        whole = np.round(kept_weights / kept_weights.sum(1, keepdims=True) * 255).astype(np.int64)
        whole[:, 0] += 255 - whole.sum(1)

        attributes = {
            "POSITION": glb.add(positions[vertices].astype("<f4"), FLOAT, "VEC3", has_bounds=True),
            "NORMAL": glb.add(normals[first].astype("<f4"), FLOAT, "VEC3"),
            "TEXCOORD_0": glb.add(coordinates[first].astype("<f4"), FLOAT, "VEC2"),
            "JOINTS_0": glb.add(strongest.astype(np.uint8), UNSIGNED_BYTE, "VEC4"),
            "WEIGHTS_0": glb.add(whole.astype(np.uint8), UNSIGNED_BYTE, "VEC4", is_normalized=True),
        }
        name = f"person_LOD{level}" if level else "person"
        triangles = glb.add(indices.reshape(-1).astype("<u4"), UNSIGNED_INT, "SCALAR")
        document["meshes"].append({"name": name, "primitives": [{"attributes": attributes, "indices": triangles, "material": 0}]})
        document["nodes"].append({"name": name, "mesh": level, "skin": 0})
        triangle_counts.append(len(corners))
    document["scenes"] = [{"nodes": [0, *range(len(BONES), len(document["nodes"]))]}]
    glb.write(path)
    return triangle_counts


def closed_fingers(names, parents, bind, hand_pose_file):
    """What moves each vertex of a finger from the open hand of the avatar to that of someone who stands."""
    moves = np.tile(np.eye(4), (len(names), 1, 1))
    with np.load(hand_pose_file) as file:
        pose_names = bone_names(file)
        pose = without_scale(file["places"][0])
    places = bind.copy()
    for index, name in enumerate(names):
        if "Finger" not in name:
            continue
        above = parents[index]
        offset = (np.linalg.inv(bind[above]) @ bind[index])[:3, 3]
        turn = pose[pose_names.index(names[above])][:3, :3].T @ pose[pose_names.index(name)][:3, :3]
        local = np.eye(4)
        local[:3, :3], local[:3, 3] = turn, offset
        places[index] = places[above] @ local
        moves[index] = places[index] @ np.linalg.inv(bind[index])
    return moves


def back_to_start(values, name):
    """The last steps turn into the first one, so that the animation can start again without a jump."""
    if name.endswith("walk"):
        return values
    values = values.copy()
    first = values[0]
    if values.shape[1] == 4:
        first = np.where(np.sum(values[-1] * first) < 0, -first, first)
    shares = np.linspace(0.0, 1.0, LOOP_STEPS)[:, None]
    shares = shares * shares * (3.0 - 2.0 * shares)
    values[-LOOP_STEPS:] = values[-LOOP_STEPS:] * (1.0 - shares) + first * shares
    if values.shape[1] == 4:
        values /= np.linalg.norm(values, axis=1, keepdims=True)
    return values


def write_animations(path, files, longest_seconds):
    """`root` holds how far the person walks: the other bones stay over the same place."""
    glb = Glb()
    document = glb.document
    document["animations"] = []
    root = len(BONES)
    for name, file_name in files.items():
        with np.load(file_name) as file:
            names = bone_names(file)
            places = without_scale(file["places"][:, [names.index(PREFIX + bone) for bone in BONES]])
            moves, rate = file["moves"].astype("<f4"), float(file["frames_per_second"])
        # The nearest pose to the first one ends a long animation, so that it can start again.
        last = len(places) - 1
        if last / rate > longest_seconds:
            limit = int(longest_seconds * rate)
            distances = np.linalg.norm(places[limit // 2 : limit, :, :3, 3] - places[0, :, :3, 3], axis=-1).sum(-1)
            last = limit // 2 + int(np.argmin(distances))
        places, moves = places[: last + 1], moves[: last + 1]
        if not document["nodes"]:
            add_skeleton(glb, places[0])
            document["nodes"].append({"name": "root", "children": [0]})
            document["scenes"] = [{"nodes": [root]}]
        times = glb.add((np.arange(len(places)) / rate).astype("<f4"), FLOAT, "SCALAR", has_bounds=True)
        samplers, channels = [], []

        def add_channel(node, channel, values, kind):
            samplers.append({"input": times, "interpolation": "LINEAR", "output": glb.add(values.astype("<f4"), FLOAT, kind)})
            channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": channel}})

        for index, parent in enumerate(PARENTS):
            turns = places[:, index, :3, :3]
            if parent >= 0:
                turns = places[:, parent, :3, :3].swapaxes(1, 2) @ turns
            turns = quaternions(turns)
            # The same side from one step to the next, or blending would turn the long way round.
            signs = np.cumprod(np.where(np.sum(turns[1:] * turns[:-1], -1) < 0, -1.0, 1.0))
            turns[1:] *= signs[:, None]
            add_channel(index, "rotation", back_to_start(turns, name), "VEC4")
        add_channel(0, "translation", back_to_start(places[:, 0, :3, 3], name), "VEC3")
        add_channel(root, "translation", moves, "VEC3")
        document["animations"].append({"name": name, "samplers": samplers, "channels": channels})
    glb.write(path)


