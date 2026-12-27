"""Red letters stuck on the right overhead panel: "Vitesse limite, 160 km/h", as triangles in millimetres.

blender --background --python assets/cad/z27500/cab_letters.py -- FONT.otf

rewrites cab_letters.json. FONT.otf is Aileron (CC0), the font that Pillow gives without a file:
`ImageFont.load_default(20).font_bytes`.
"""

import json
import sys
from pathlib import Path

DATA = Path(__file__).with_suffix(".json")
# (text, height of a capital letter, middle of the line above the middle of the sticker).
LINES = (("Vitesse limite", 11, 15), ("160 km/h", 15, -13))


def letters():
    """Triangles of (x, y), counter-clockwise, around the middle of the sticker."""
    data = json.loads(DATA.read_text(encoding="utf-8"))
    places = data["places"]
    return [[tuple(value / 100 for value in places[index]) for index in triangle] for triangle in data["triangles"]]


def draw():
    import bpy

    bpy.ops.wm.read_factory_settings(use_empty=True)
    font = bpy.data.fonts.load(sys.argv[sys.argv.index("--") + 1])
    places, triangles = [], []
    for text, height, middle in LINES:
        curve = bpy.data.curves.new("line", "FONT")
        curve.body, curve.font, curve.align_x, curve.align_y = text, font, "CENTER", "CENTER"
        curve.resolution_u, curve.offset = 3, 0.022
        item = bpy.data.objects.new("line", curve)
        bpy.context.collection.objects.link(item)
        bpy.context.view_layer.update()
        mesh = item.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
        mesh.calc_loop_triangles()
        # A capital letter is 0.7 of the size of the font.
        scale, first = height / 0.7, len(places)
        places += [(round(vertex.co.x * scale * 100), round((vertex.co.y * scale + middle) * 100)) for vertex in mesh.vertices]
        for triangle in mesh.loop_triangles:
            corners = [first + index for index in triangle.vertices]
            (ax, ay), (bx, by), (cx, cy) = (places[index] for index in corners)
            area = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay)
            if abs(area) > 20:
                triangles.append(corners if area > 0 else corners[::-1])
    DATA.write_text(json.dumps({"places": places, "triangles": triangles}, separators=(",", ":")) + "\n", encoding="utf-8", newline="\n")
    print(len(triangles), "triangles", min(places), max(places))


if __name__ == "__main__":
    draw()
