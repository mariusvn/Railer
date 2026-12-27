"""Parts of the train with textures painted for them, see texturecraft/README.md.

`tagged` gives every painted triangle of a source mesh a key of its own, such as
`bogie_frame|motor_bogie|172`. The key follows the triangle when the mesh is moved, turned, mirrored
or repeated. raw_model.py then writes the texture coordinates of that triangle. Without a
coordinates file, a painted part keeps its plain materials.
"""

import json
import math
import struct
import zlib
from array import array
from pathlib import Path

from ..shared.facets import FacetMesh

COORDINATES = Path(__file__).parent / "texturecraft/train_coordinates.bin"
STEEL_OF_BOGIES = ("bogie_frame", "bogie_dust", "damper_paint", "underframe_grey", "dirty_steel", "cast_iron")
# Painted material: (pixels of its side, sources, plain materials that it replaces).
PAINTED = {
    "bogie_painted": (4096, ("motor_bogie", "jacobs_bogie"), STEEL_OF_BOGIES),
    "coupler_painted": (2048, ("coupler",), ("coupler_steel", "dirty_steel", "wheel_steel")),
    "roof_painted": (2048, ("motor_car_roof", "pantograph_car_roof", "trailer_roof"), ("roof_metal", "roof_steel", "roof_deck")),
    "interior_seat_painted": (1024, ("second_class_seat", "first_class_seat"), ("interior_seat", "interior_seat_first", "interior_seat_first_headrest")),
}  # fmt: skip
# Triangles of each source as it was tagged, filled by `tagged`.
SHAPES = {}
MATERIAL_OF_SOURCE = {source: name for name, (_, sources, _) in PAINTED.items() for source in sources}


def triangles_of(polygon):
    from .raw_model import triangles

    return triangles(polygon)


def tagged(mesh, source):
    """To be called once for each source, with its full detail."""
    replaced = PAINTED[MATERIAL_OF_SOURCE[source]][2]
    result, index = FacetMesh(), 0
    for material in sorted(mesh.polygons):
        if material not in replaced:
            result.polygons[material] = list(mesh.polygons[material])
            continue
        for polygon in mesh.polygons[material]:
            for corners in triangles_of(polygon):
                result.polygons[f"{material}|{source}|{index}"] = [tuple(corners)]
                index += 1
    SHAPES[source] = [corners for _, _, corners in painted_triangles(result)]
    return result


def painted_triangles(mesh):
    """(plain material, source, corners) of the tagged triangles, in the order of their numbers."""
    found = {}
    for key, polygons in mesh.polygons.items():
        if "|" in key:
            material, source, index = key.split("|")
            found[int(index)] = (material, source, polygons[0])
    return [found[index] for index in sorted(found)]


def fingerprint(corners):
    """Changes with the shape of a source: its painting must then be done again."""
    return f"{zlib.crc32(json.dumps([[round(value, 1) for value in point] for triangle in corners for point in triangle]).encode()):08x}"


def read_coordinates():
    """For each source: its fingerprint and three (u, v) for each triangle. Written by texturecraft/train_unwrap.py."""
    if not COORDINATES.is_file():
        return {}
    data = zlib.decompress(COORDINATES.read_bytes())
    size = struct.unpack_from("<I", data)[0]
    header = json.loads(data[4 : 4 + size])
    values = array("H", data[4 + size :])
    result = {}
    for source, (check, first, count) in header.items():
        rows = [[(values[k] / 65535, values[k + 1] / 65535) for k in range(first + 6 * t, first + 6 * t + 6, 2)] for t in range(count)]
        result[source] = (check, rows)
    return result


def edge_lengths(corners):
    return [math.dist(a, b) for a, b in zip(corners, corners[1:] + corners[:1])]


def same_order(reference, corners, coordinates):
    """Coordinates in the order of `corners`: a mirrored triangle is listed backwards."""
    lengths, wanted = edge_lengths(corners), edge_lengths(reference)
    backwards = [wanted[1], wanted[0], wanted[2]]
    error = lambda other: sum(abs(a - b) for a, b in zip(lengths, other))
    return coordinates if error(wanted) <= error(backwards) else coordinates[::-1]
