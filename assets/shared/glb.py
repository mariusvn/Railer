"""Writes binary glTF files from arrays, for the scripts of `people` and `cars`."""

import json
import struct

FLOAT, UNSIGNED_BYTE, UNSIGNED_INT = 5126, 5121, 5125


class Glb:
    def __init__(self, copyright_notice):
        self.content = bytearray()
        self.document = {
            "asset": {
                "version": "2.0",
                "generator": "Railer assets/shared",
                "copyright": copyright_notice,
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
