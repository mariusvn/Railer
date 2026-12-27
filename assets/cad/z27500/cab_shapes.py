"""Small pieces repeated all over the cab. `level` is 0 at full detail and 1 for the view from outside."""

import math

from ..shared.facets import FacetMesh
from ..shared.steel_shapes import APPEARANCES
from .cab_dials import PRINTS
from .cab_frame import PANELS, unit

APPEARANCES.update({
    # name: (sRGB colour, metallic, roughness). Colours judged on photos.
    "cab_dials": ("#FFFFFF", 0.0, 0.5),
    "cab_panel": ("#4A4745", 0.0, 0.75),
    "cab_desk": ("#66737E", 0.0, 0.6),
    "cab_dash": ("#73808B", 0.0, 0.7),
    "cab_lining": ("#D6D4CD", 0.0, 0.7),
    "cab_ceiling": ("#B9B9B5", 0.0, 0.85),
    "cab_cupboard": ("#C6C1B2", 0.0, 0.6),
    "cab_floor": ("#5E5D59", 0.1, 0.85),
    "cab_window_frame": ("#27336B", 0.0, 0.5),
    "cab_blind": ("#A7ABA9", 0.0, 0.9),
    "cab_seat": ("#2C3138", 0.0, 0.95),
    "armrest_dark": ("#171B2A", 0.0, 0.95),
    "armrest_light": ("#C9CBCD", 0.0, 0.95),
    "black_plastic": ("#17181A", 0.0, 0.45),
    "black_gloss": ("#0D0E0F", 0.0, 0.18),
    "grey_plastic": ("#8E908C", 0.0, 0.5),
    "label_plate": ("#D6D6D0", 0.0, 0.5),
    "screen_off": ("#12171A", 0.0, 0.15),
    "button_white": ("#DEDDD3", 0.0, 0.35),
    "button_red": ("#B4231C", 0.0, 0.35),
    "button_green": ("#12806A", 0.0, 0.35),
    "button_blue": ("#1450A8", 0.0, 0.35),
    "button_yellow": ("#E3BC1A", 0.0, 0.35),
    "needle_white": ("#ECEDE8", 0.0, 0.5),
    "needle_yellow": ("#E4C61E", 0.0, 0.5),
    "bar_green": ("#38C48C", 0.0, 0.5),
    "bar_red": ("#D8442C", 0.0, 0.5),
    # Lamps: dark here, the engine lights them. Those of the first four parts are emissive in the model.
    "lamp_red": ("#8C1610", 0.0, 0.3),
    "lamp_amber": ("#5C3A0C", 0.0, 0.3),
    "lamp_scarlet": ("#5E120C", 0.0, 0.3),
    "lamp_white": ("#4A4A46", 0.0, 0.3),
    "lamp_unused": ("#3A3331", 0.0, 0.3),
})  # fmt: skip


def on_panel(name, mesh):
    """From the axes of a panel (u, v, w) to the desk frame."""
    panel = PANELS[name]
    return mesh.mapped(lambda point: panel.place(*point))


def along_panel(name, mesh):
    """Same, for a part whose origin is its own axis."""
    panel = PANELS[name]
    return mesh.mapped(lambda point: panel.direction(*point))


def disc(mesh, material, u, v, w, radius, sides):
    mesh.polygon(material, [(u + radius * math.cos(math.tau * k / sides), v + radius * math.sin(math.tau * k / sides), w) for k in range(sides)])


def collar(mesh, material, u, v, profile, sides):
    """Open surface of revolution on a panel: (w, radius) from the panel outwards, then to the middle."""
    rings = [[(u + r * math.cos(math.tau * k / sides), v + r * math.sin(math.tau * k / sides), w) for k in range(sides)] for w, r in profile]
    for low, high in zip(rings, rings[1:]):
        for k in range(sides):
            following = (k + 1) % sides
            mesh.patch(material, [low[k], low[following], high[following], high[k]])


def printed(mesh, item, level):
    """The printed face of a plate, with its edge."""
    outline = item.outline_points()
    face = item.corners(outline)
    mesh.polygon("cab_dials", face)
    if level or item.lift < 1 or item.outline == "round" or item.lift > 5:
        return
    foot = [(u, v, 0) for u, v, _ in face]
    for index in range(len(face)):
        following = (index + 1) % len(face)
        mesh.polygon("label_plate", [foot[index], foot[following], face[following], face[index]])


def prints(panel, level):
    mesh = FacetMesh()
    for item in PRINTS:
        if item.panel == panel and not (level and item.name.startswith("label")):
            printed(mesh, item, level)
    return on_panel(panel, mesh)


def screw(mesh, u, v, w=0, radius=4.6):
    collar(mesh, "bare_steel", u, v, [(w, radius), (w + 1.4, radius * 0.8)], 8)
    disc(mesh, "bare_steel", u, v, w + 1.4, radius * 0.8, 8)
    mesh.box("dark_panel", (u - radius * 0.7, u + radius * 0.7), (v - 0.6, v + 0.6), (w + 1.35, w + 1.6), without=("bottom", "front", "rear", "left", "right"))


def bezel(mesh, u, v, level, radius=17.5, inner=12.5):
    """Black ring around a round button or a lamp."""
    collar(mesh, "black_plastic", u, v, [(0, radius), (4, radius), (6, radius - 2), (6, inner), (2, inner)], 8 if level else 20)


def cap(material, level=0, radius=12, height=9):
    """Round button in its own axes: the origin is on the panel."""
    mesh = FacetMesh()
    sides = 20
    collar(mesh, material, 0, 0, [(0, radius), (height - 1.5, radius), (height, radius - 1.5)], sides)
    disc(mesh, material, 0, 0, height, radius - 1.5, sides)
    return mesh


def fixed_button(mesh, u, v, material, level, radius=12, height=9):
    bezel(mesh, u, v, level, radius + 5.5, radius + 0.5)
    mesh.add(cap(material, level, radius, height).moved(u, v))


def knob(radius=17, height=17):
    """Black rotary knob with a white mark, pointing to the top."""
    mesh = FacetMesh()
    collar(mesh, "black_plastic", 0, 0, [(0, radius), (5, radius), (7, radius - 2)], 20)
    disc(mesh, "black_plastic", 0, 0, 7, radius - 2, 20)
    grip = [(-5, -radius + 1), (5, -radius + 1), (5, radius - 4), (0, radius + 3), (-5, radius - 4)]
    mesh.prism("black_plastic", "z", grip, (7, height))
    mesh.box("needle_white", (-0.9, 0.9), (2, radius + 1), (height, height + 0.4), without=("bottom",))
    return mesh


def gauge(mesh, item, radius, level):
    """Round pressure gauge: flange, bezel, printed face."""
    u, v, face = item.u, item.v, item.width / 2
    sides = 12 if level else 36
    collar(mesh, "black_plastic", u, v, [(0, radius), (5, radius), (6, radius - 1), (6, face + 3.5), (13, face + 3), (14, face + 1.5), (13, face), (item.lift, face)], sides)
    if not level:
        for k in range(3):
            angle = math.radians(60 + 120 * k)
            screw(mesh, u + (radius - 4) * math.cos(angle), v + (radius - 4) * math.sin(angle), 6, 1.8)


def square_frame(mesh, u, v, width, height, face_width, face_height, depth, face_depth, material="black_plastic"):
    """Instrument housing with a sunken face."""
    corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
    lip = min(6, (width - 4 - face_width) / 2, (height - 4 - face_height) / 2)
    rings = [
        [(u + x * w / 2, v + y * h / 2, z) for x, y in corners]
        for w, h, z in ((width, height, 0), (width, height, depth - 2), (width - 4, height - 4, depth), (face_width + lip, face_height + lip, depth), (face_width, face_height, face_depth))
    ]
    for low, high in zip(rings, rings[1:]):
        for k in range(4):
            mesh.polygon(material, [low[k], low[(k + 1) % 4], high[(k + 1) % 4], high[k]])


def pointer(material, length, tail, width, tip, angle, hub=0):
    """Needle in the axes of its panel, turned to the start of its scale (degrees, clockwise from the top)."""
    mesh = FacetMesh()
    outline = [(-width / 2, -tail), (width / 2, -tail), (tip / 2, length), (-tip / 2, length)]
    mesh.prism(material, "z", outline, (0, 1.2))
    if hub:
        collar(mesh, "black_plastic", 0, 0, [(-1, hub), (3, hub), (4, hub - 1)], 16)
        disc(mesh, "black_plastic", 0, 0, 4, hub - 1, 16)
    turn = math.radians(-angle)
    return mesh.mapped(lambda p: (p[0] * math.cos(turn) - p[1] * math.sin(turn), p[0] * math.sin(turn) + p[1] * math.cos(turn), p[2]))


def loft(mesh, material, rows):
    """Sheet through rows of points. Seen from the side where the rows run to the right and follow each other upwards."""
    for low, high in zip(rows, rows[1:]):
        for k in range(len(low) - 1):
            mesh.patch(material, [low[k], low[k + 1], high[k + 1], high[k]])


def tube(mesh, material, points, diameter, sides):
    mesh.bar(material, points, diameter, sides)


def sphere(mesh, material, centre, radius, sides=20, rows=10):
    profile = [(-radius * math.cos(math.pi * k / rows), radius * math.sin(math.pi * k / rows)) for k in range(rows + 1)]
    profile[0], profile[-1] = (-radius, 0), (radius, 0)
    mesh.turned(material, "z", centre, profile, sides)


def flat_normal(points):
    a, b, c = points[:3]
    first, second = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, c)]
    return unit((first[1] * second[2] - first[2] * second[1], first[2] * second[0] - first[0] * second[2], first[0] * second[1] - first[1] * second[0]))


def facing(mesh, material, points, towards):
    """Flat or nearly flat outline, turned so that it is seen from `towards`."""
    normal = flat_normal(points)
    side = sum(n * (t - p) for n, t, p in zip(normal, towards, points[0]))
    mesh.patch(material, points if side > 0 else points[::-1])
