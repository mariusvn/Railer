"""Writes facet meshes as the flat list of parts that assets/blender/optimize.py reads.

The names are paths, as in the exports of text-to-cad: `bogie_1/wheelset_1/shell`. The train has too
many facets to go through CAD faces, which would take many minutes for the same triangles.
"""

import json
import struct
from array import array

from ..shared.steel_shapes import APPEARANCES, OPACITIES
from . import painted_parts, train_materials  # noqa: F401, the second one adds its finishes

LEVELS = (0, 1, 2)


class RawModel:
    def __init__(self):
        self.parts = []
        # Properties of the nodes, by path.
        self.notes = {}

    def add(self, path, offset, mesh):
        self.parts.append((path, offset, mesh))

    def moving_part(self, path, position, build):
        """`build(level)` gives full detail, then the hand-made levels. A missing one is automatic."""
        self.add(f"{path}/origin", position, None)
        for level in LEVELS:
            mesh = build(level)
            if mesh:
                self.add(f"{path}/LOD{level}/shell" if level else f"{path}/shell", position, mesh)

    def bounds(self):
        points = [
            tuple(value + shift for value, shift in zip(point, offset))
            for _, offset, mesh in self.parts
            if mesh
            for polygons in mesh.polygons.values()
            for polygon in polygons
            for point in polygon
        ]
        return [(min(axis), max(axis)) for axis in zip(*points)]

    def write(self, path, is_painted=True):
        painting = Painting(is_painted)
        names = sorted({painting.material(key) for _, _, mesh in self.parts if mesh for key in mesh.polygons} | {"bogie_frame"})
        gltf = {
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": list(range(len(self.parts)))}],
            "nodes": [],
            "meshes": [],
            "materials": [gltf_material(name) for name in names],
            "accessors": [],
            "bufferViews": [],
        }
        binary, known = bytearray(), {}
        for index, (name, offset, mesh) in enumerate(self.parts):
            position = [offset[0] / 1000, offset[2] / 1000, -offset[1] / 1000]
            gltf["nodes"].append({"name": name, "mesh": index, "translation": position, "extras": self.notes.get(name, {})})
            if id(mesh) not in known:
                polygons = mesh.polygons if mesh else {"bogie_frame": origin_marker()}
                known[id(mesh)] = [
                    primitive(gltf, binary, names.index(name), *surface) for name, surface in painting.surfaces(polygons).items()
                ]
            gltf["meshes"].append({"primitives": known[id(mesh)]})
        gltf["buffers"] = [{"byteLength": len(binary)}]
        header = json.dumps(gltf, separators=(",", ":")).encode()
        header += b" " * (-len(header) % 4)
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("wb") as file:
            file.write(struct.pack("<III", 0x46546C67, 2, 28 + len(header) + len(binary)))
            file.write(struct.pack("<II", len(header), 0x4E4F534A) + header)
            file.write(struct.pack("<II", len(binary), 0x004E4942) + binary)


def linear(channel):
    return channel / 12.92 if channel <= 0.04045 else ((channel + 0.055) / 1.055) ** 2.4


def gltf_material(name):
    colour, metallic, roughness = APPEARANCES[name]
    channels = [round(linear(int(colour[index : index + 2], 16) / 255), 5) for index in (1, 3, 5)]
    material = {
        "name": name,
        "pbrMetallicRoughness": {
            "baseColorFactor": [*channels, OPACITIES.get(name, 1)],
            "metallicFactor": metallic,
            "roughnessFactor": roughness,
        },
    }
    return material | {"alphaMode": "BLEND"} if name in OPACITIES else material


def origin_marker():
    corners = [(x, y, z) for x in (-0.5, 0.5) for y in (-0.5, 0.5) for z in (-0.5, 0.5)]
    return [(corners[0], corners[3], corners[5]), (corners[7], corners[2], corners[1])]


class Painting:
    """Material and texture coordinates of the triangles, see painted_parts.py."""

    def __init__(self, is_wanted=True):
        self.rows = {}
        if not is_wanted:
            return
        for sources in (names for _, names, _ in painted_parts.TURNED.values()):
            for source in sources:
                self.rows[source] = [painted_parts.wheel_coordinates(corners) for corners in painted_parts.SHAPES.get(source, ())]
        for source, (check, rows) in painted_parts.read_coordinates().items():
            shapes = painted_parts.SHAPES.get(source)
            if shapes and check == painted_parts.fingerprint(shapes):
                self.rows[source] = rows
            elif shapes:
                print(f"{source} has changed since it was painted: it keeps its plain materials")

    def material(self, key):
        plain, _, rest = key.partition("|")
        source = rest.partition("|")[0]
        return painted_parts.MATERIAL_OF_SOURCE[source] if source in self.rows else plain

    def surfaces(self, polygons):
        """For each material, its triangles and their texture coordinates, or None."""
        result = {}
        for key, faces in polygons.items():
            name = self.material(key)
            corners, coordinates = result.setdefault(name, ([], []))
            if name != key.partition("|")[0]:
                _, source, index = key.split("|")
                reference, row = painted_parts.SHAPES[source][int(index)], self.rows[source][int(index)]
                for face in faces:
                    corners.append(face)
                    coordinates.append(painted_parts.same_order(reference, face, row))
            else:
                corners.extend(triangle for face in faces for triangle in triangles(face))
        return {name: (corners, coordinates or None) for name, (corners, coordinates) in result.items() if corners}


def primitive(gltf, binary, material, corners, coordinates):
    values = array("f")
    for triangle in corners:
        for x, y, z in triangle:
            values.extend((x / 1000, z / 1000, -y / 1000))
    attributes = {"POSITION": accessor(gltf, binary, values, 3)}
    if coordinates:
        attributes["TEXCOORD_0"] = accessor(gltf, binary, array("f", (value for row in coordinates for corner in row for value in corner)), 2)
    return {"attributes": attributes, "material": material}


def accessor(gltf, binary, values, width):
    gltf["bufferViews"].append({"buffer": 0, "byteOffset": len(binary), "byteLength": len(values) * 4})
    binary.extend(values.tobytes())
    limits = [[function(values[axis::width]) for axis in range(width)] for function in (min, max)]
    gltf["accessors"].append(
        {"bufferView": len(gltf["bufferViews"]) - 1, "componentType": 5126, "count": len(values) // width, "type": f"VEC{width}", "min": limits[0], "max": limits[1]}
    )
    return len(gltf["accessors"]) - 1


def triangles(polygon):
    """Triangles of a flat outline that may be hollow, with points in the middle of its edges."""
    count = len(polygon)
    if count == 3:
        return [polygon]
    normal = [
        sum((a[i] - b[i]) * (a[j] + b[j]) for a, b in zip(polygon, polygon[1:] + polygon[:1]))
        for i, j in ((1, 2), (2, 0), (0, 1))
    ]
    axis = max(range(3), key=lambda index: abs(normal[index]))
    i, j = {0: (1, 2), 1: (2, 0), 2: (0, 1)}[axis]
    if normal[axis] < 0:
        i, j = j, i
    flat = [(point[i], point[j]) for point in polygon]

    def area(a, b, c):
        return (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])

    if all(area(flat[k - 1], flat[k], flat[(k + 1) % count]) > 1e-3 for k in range(count)):
        return [(polygon[0], polygon[k], polygon[k + 1]) for k in range(1, count - 1)]
    remaining, result = list(range(count)), []
    while len(remaining) > 3:
        best, best_quality = None, 0
        for position, corner in enumerate(remaining):
            before, after = remaining[position - 1], remaining[(position + 1) % len(remaining)]
            a, b, c = flat[before], flat[corner], flat[after]
            size = area(a, b, c)
            if size <= 1e-3:
                continue
            quality = size / max((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2, (b[0] - c[0]) ** 2 + (b[1] - c[1]) ** 2, (a[0] - c[0]) ** 2 + (a[1] - c[1]) ** 2)
            if quality <= best_quality:
                continue
            others = (flat[other] for other in remaining if other not in (before, corner, after))
            if any(area(a, b, p) >= -1e-6 and area(b, c, p) >= -1e-6 and area(c, a, p) >= -1e-6 and p not in (a, b, c) for p in others):
                continue
            best, best_quality = position, quality
        if best is None:
            raise ValueError(f"this outline cannot be cut in triangles: {polygon}")
        result.append((polygon[remaining[best - 1]], polygon[remaining[best]], polygon[remaining[(best + 1) % len(remaining)]]))
        del remaining[best]
    if area(*(flat[corner] for corner in remaining)) > 1e-3:
        result.append(tuple(polygon[corner] for corner in remaining))
    return result
