"""Writes the meshes of a species in one binary glTF file, with Y up.

COLOR_0 is the occlusion of the foliage, which multiplies the texture as in any viewer. COLOR_1 is
for the wind: sway of the branch, flutter of the leaf, and phase.
"""

import json
import struct

import numpy as np


def to_y_up(vectors):
    return np.stack([vectors[:, 0], vectors[:, 2], -vectors[:, 1]], 1)


def write_glb(path, meshes, texture_name):
    """`meshes` maps the names of the nodes to their mesh."""
    content = bytearray()
    views, accessors, nodes, gltf_meshes = [], [], [], []

    def add(values, component_type, kind, target, is_normalized=False, has_bounds=False):
        while len(content) % 4:
            content.append(0)
        data = values.tobytes()
        stride = {} if target == 34963 else {"byteStride": values.dtype.itemsize * values.shape[1]}
        views.append({"buffer": 0, "byteOffset": len(content), "byteLength": len(data), "target": target} | stride)
        accessor = {"bufferView": len(views) - 1, "componentType": component_type, "count": len(values), "type": kind}
        if is_normalized:
            accessor["normalized"] = True
        if has_bounds:
            accessor |= {"min": values.min(axis=0).tolist(), "max": values.max(axis=0).tolist()}
        content.extend(data)
        accessors.append(accessor)
        return len(accessors) - 1

    def to_bytes(values):
        return np.round(np.clip(values, 0, 1) * 255).astype(np.uint8)

    for name, mesh in meshes.items():
        occlusion = to_bytes(np.column_stack([mesh.occlusion] * 3 + [np.ones(mesh.vertex_count)]))
        wind = to_bytes(np.column_stack([mesh.wind, np.zeros(mesh.vertex_count)]))
        attributes = {
            "POSITION": add(to_y_up(mesh.positions).astype("<f4"), 5126, "VEC3", 34962, has_bounds=True),
            "NORMAL": add(to_y_up(mesh.normals).astype("<f4"), 5126, "VEC3", 34962),
            "TEXCOORD_0": add(mesh.texture_coordinates.astype("<f4"), 5126, "VEC2", 34962),
            "COLOR_0": add(occlusion, 5121, "VEC4", 34962, True),
            "COLOR_1": add(wind, 5121, "VEC4", 34962, True),
        }
        indices = add(mesh.triangles.ravel().astype("<u4"), 5125, "SCALAR", 34963)
        gltf_meshes.append({"name": name, "primitives": [{"attributes": attributes, "indices": indices, "material": 0}]})
        nodes.append({"name": name, "mesh": len(gltf_meshes) - 1})

    document = {
        "asset": {"version": "2.0", "generator": "Railer assets/plants"},
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": nodes,
        "meshes": gltf_meshes,
        "materials": [
            {
                "name": "plant",
                "alphaMode": "MASK",
                "doubleSided": True,
                "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicFactor": 0, "roughnessFactor": 0.75},
            }
        ],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 10497}],
        "images": [{"uri": texture_name}],
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(content)}],
    }
    header = json.dumps(document, separators=(",", ":")).encode()
    header += b" " * (-len(header) % 4)
    content.extend(b"\0" * (-len(content) % 4))
    size = 12 + 8 + len(header) + 8 + len(content)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        struct.pack("<4sII", b"glTF", 2, size)
        + struct.pack("<I4s", len(header), b"JSON")
        + header
        + struct.pack("<I4s", len(content), b"BIN\0")
        + bytes(content)
    )
