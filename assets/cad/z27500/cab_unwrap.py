"""Keeps the painted textures of an earlier cab: gives a new cab.glb the unwrapping that they were painted on.

The unwrapping depends on the order of the faces, which any change of the model shuffles. When the faces of a
painted finish did not change, their data is taken from the earlier model as it is.
"""

import json
import struct

import numpy as np
from scipy.spatial import cKDTree

KINDS = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
WIDTHS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
# Metres, and square metres. The bevels of a few corners change by a hair from one build to the next, in the same plane.
LARGEST_SHIFT, LARGEST_AREA_CHANGE = 0.005, 1e-5


class Model:
    def __init__(self, path):
        data = path.read_bytes()
        length = struct.unpack_from("<I", data, 12)[0]
        self.header, self.blob = json.loads(data[20 : 20 + length]), data[28 + length :]

    def values(self, index):
        accessor = self.header["accessors"][index]
        view = self.header["bufferViews"][accessor["bufferView"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        width = WIDTHS[accessor["type"]]
        return np.frombuffer(self.blob, KINDS[accessor["componentType"]], accessor["count"] * width, start).reshape(-1, width)

    def finishes(self):
        """Primitives of the full detail of the cab, by name of material."""
        cab = next(node for node in self.header["nodes"] if node["name"] == "cab")
        return {self.header["materials"][item["material"]]["name"]: item for item in self.header["meshes"][cab["mesh"]]["primitives"]}

    def shape(self, primitive):
        """Its corners, and its area."""
        corners = self.values(primitive["attributes"]["POSITION"])[self.values(primitive["indices"]).ravel()]
        a, b, c = corners[0::3], corners[1::3], corners[2::3]
        return corners, np.linalg.norm(np.cross(b - a, c - a), axis=1).sum() / 2


def is_same_shape(first, second):
    (corners, area), (other_corners, other_area) = first, second
    shift = max(cKDTree(one).query(other)[0].max() for one, other in ((corners, other_corners), (other_corners, corners)))
    return shift < LARGEST_SHIFT and abs(area - other_area) < LARGEST_AREA_CHANGE


def keep_unwrapping(path, earlier_path, names):
    model, earlier = Model(path), Model(earlier_path)
    finishes, earlier_finishes = model.finishes(), earlier.finishes()
    taken = {}
    for name in names:
        if not is_same_shape(model.shape(finishes[name]), earlier.shape(earlier_finishes[name])):
            raise ValueError(f"the faces of {name} changed: paint the cab again with cab_paint.py")
        source, target = earlier_finishes[name], finishes[name]
        taken[target["indices"]] = source["indices"]
        taken.update({target["attributes"][key]: index for key, index in source["attributes"].items()})
    blob, views = bytearray(), []
    for index, accessor in enumerate(model.header["accessors"]):
        origin, place = (earlier, taken[index]) if index in taken else (model, index)
        view = dict(origin.header["bufferViews"][origin.header["accessors"][place]["bufferView"]])
        data = origin.values(place).tobytes()
        accessor.update({key: value for key, value in origin.header["accessors"][place].items() if key != "bufferView"}, bufferView=index)
        accessor.pop("byteOffset", None)
        blob += b"\0" * (-len(blob) % 4)
        views.append({**view, "buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob += data
    blob += b"\0" * (-len(blob) % 4)
    model.header.update(bufferViews=views, buffers=[{"byteLength": len(blob)}])
    header = json.dumps(model.header, separators=(",", ":")).encode()
    header += b" " * (-len(header) % 4)
    chunks = struct.pack("<II", len(header), 0x4E4F534A) + header + struct.pack("<II", len(blob), 0x004E4942) + bytes(blob)
    path.write_bytes(struct.pack("<III", 0x46546C67, 2, 12 + len(chunks)) + chunks)
    print(f"{path.name}: unwrapping of {len(names)} painted finishes kept")
