"""Parts that move or light up, each in the desk frame with its origin on its axis (see cab_parts.py)."""

import math

from ..shared.facets import FacetMesh
from .cab_dials import DIALS
from .cab_shapes import along_panel, cap, collar, disc, knob, pointer, sphere


def power():
    mesh = FacetMesh()
    # Hub that sticks out of the side of the document rest.
    mesh.turned("black_plastic", "x", (0, 0, 0), [(28, 0), (28, 17), (-24, 17), (-27, 14), (-27, 0)], 20)
    lean = math.radians(10)
    top = (-6, 106 * math.sin(lean), 106 * math.cos(lean))
    mesh.bar("bare_steel", [(-6, 0, 0), top], 11, 10)
    sphere(mesh, "black_gloss", top, 24.5, 24, 12)
    return mesh


def brake():
    mesh = FacetMesh()
    mesh.bar("black_gloss", [(0, 0, 60), (0, 0, 135), (0, 0, 172)], 12, 10)
    sphere(mesh, "black_gloss", (0, 0, 176), 9, 14, 8)
    mesh.box("black_plastic", (-9, 9), (-9, 9), (70, 96), without=("bottom",))
    return mesh


def reverser():
    mesh = FacetMesh()
    mesh.turned("black_plastic", "x", (0, 0, 0), [(22, 0), (22, 14), (-14, 14), (-14, 0)], 16)
    outline = [(-10, 0), (10, 0), (8, 34), (15, 58), (14, 72), (6, 80), (-6, 80), (-14, 72), (-15, 58), (-8, 34)]
    mesh.prism("black_gloss", "y", [(x - 4, z) for x, z in outline], (-6, 6))
    return mesh


def emergency():
    mesh = FacetMesh()
    profile = [(9, 0), (9, 21), (15, 26), (21, 27), (27, 23), (31, 24), (37, 30), (43, 31), (48, 28), (51, 20), (52, 0)]
    mesh.turned("button_red", "z", (0, 0, 0), profile, 28)
    disc(mesh, "button_white", 0, 0, 52.4, 9, 16)
    return mesh


def horn():
    mesh = FacetMesh()
    bellows = [(-8, 0), (-8, 21), (0, 21), (3, 16), (6, 20), (9, 15), (12, 19), (15, 14), (18, 18), (21, 13), (24, 0)]
    mesh.turned("rubber", "z", (0, 0, 0), bellows, 20)
    mesh.turned("black_gloss", "z", (0, 0, 0), [(20, 0), (20, 9), (45, 11.5), (62, 14), (70, 13), (76, 9), (79, 0)], 20)
    return mesh


def pantograph():
    """Knob with a red top; the white mark points to O."""
    mesh = FacetMesh()
    mesh.turned("black_gloss", "z", (0, 0, 0), [(0, 0), (0, 34), (4, 34), (8, 29), (40, 24), (42, 0)], 28)
    mesh.turned("button_red", "z", (0, 0, 0), [(41, 0), (41, 23.5), (48, 23.5), (50, 21), (50, 0)], 28)
    turn = math.radians(83)
    along, across = (math.sin(turn), -math.cos(turn)), (math.cos(turn), math.sin(turn))
    corners = [(a * along[0] + b * across[0], a * along[1] + b * across[1]) for a, b in ((22, -3), (36, -3), (36, 3), (22, 3))]
    mesh.prism("needle_white", "z", corners, (0.5, 5))
    return mesh


def breaker():
    """Flip switch, straight out of the panel in its middle position."""
    mesh = FacetMesh()
    mesh.prism("grey_plastic", "x", [(-6, 0), (6, 0), (4, 20), (3, 24), (-3, 24), (-4, 20)], (-7, 7))
    return along_panel("outer_left", mesh)


def rocker():
    """Seen from the driver, a shallow V: one half sticks out in each position."""
    mesh = FacetMesh()
    outline = [(-13, 0), (13, 0), (13, 5), (0, 3.6), (-13, 5)]
    mesh.prism("black_plastic", "y", outline, (-9, 9))
    face = lambda u, v: (u, v, 3.6 + 1.4 * abs(u) / 13 + 0.25)
    u = 6.6
    mesh.polygon("needle_white", [face(u, -3), face(u + 0.7, -3), face(u + 0.7, 3), face(u, 3)])
    ring = [(math.cos(math.tau * k / 10), math.sin(math.tau * k / 10)) for k in range(10)]
    for k in range(10):
        (a, b), (c, d) = ring[k], ring[(k + 1) % 10]
        mesh.patch("needle_white", [face(-7 + 2 * a, 2.6 * b), face(-7 + 2.8 * a, 3.4 * b), face(-7 + 2.8 * c, 3.4 * d), face(-7 + 2 * c, 2.6 * d)])
    return along_panel("rest_front", mesh)


def bar(material):
    """Ribbon: at the start of its movement it is wholly behind the panel."""
    mesh = FacetMesh()
    mesh.polygon(material, [(-3.4, -80, 0), (3.4, -80, 0), (3.4, 0, 0), (-3.4, 0, 0)])
    return along_panel("right", mesh)


def ring(mesh, material, radius, width):
    collar(mesh, material, 0, 0, [(0, radius), (0, radius - width)], 18)


def glyph(name):
    """Bright drawing of a square of the indicator box."""
    mesh, material = FacetMesh(), GLYPH_MATERIALS[name]
    stroke = lambda x0, y0, x1, y1: mesh.box(material, (x0, x1), (y0, y1), (-0.2, 0), without=("bottom", "front", "rear", "left", "right"))
    if name == "lamp_line_breaker":
        stroke(-8, -0.7, -3, 0.7)
        stroke(3, -0.7, 8, 0.7)
        mesh.polygon(material, [(-3, -0.7, 0), (-2, -0.7, 0), (4, 5.4, 0), (3, 6.1, 0)])
        stroke(2.4, -3, 3.4, 3)
    elif name == "lamp_emergency_brake":
        ring(mesh, material, 7, 1.4)
        stroke(-0.9, -1.4, 0.9, 4.6)
        stroke(-0.9, -4.6, 0.9, -2.8)
    elif name == "lamp_wheel_slide":
        ring(mesh, material, 5, 1.4)
        for side in (-1, 1):
            tip = [(side * 8.6, 0, 0), (side * 6.2, 3, 0), (side * 6.2, -3, 0)]
            mesh.polygon(material, tip if side > 0 else tip[::-1])
        stroke(-8, -8, 8, -6.8)
    elif name in ("lamp_line_breaker_order", "lamp_traction_off"):
        stroke(-7, 4.6, 7, 6)
    else:
        ring(mesh, material, 4.4, 1.4)
    return along_panel("centre", mesh)


GLYPH_MATERIALS = {
    "lamp_line_breaker": "lamp_amber",
    "lamp_emergency_brake": "lamp_scarlet",
    "lamp_wheel_slide": "lamp_white",
    "lamp_line_breaker_order": "lamp_unused",
    "lamp_traction_off": "lamp_unused",
    "lamp_brake_released": "lamp_unused",
    "lamp_brake_applied": "lamp_unused",
}


def lens(panel, material, radius, height):
    mesh = FacetMesh()
    collar(mesh, material, 0, 0, [(-4, radius), (height * 0.5, radius), (height, radius * 0.6)], 20)
    disc(mesh, material, 0, 0, height, radius * 0.6, 20)
    return along_panel(panel, mesh)


def screen(panel, width, height):
    mesh = FacetMesh()
    mesh.polygon("screen_off", [(-width / 2, -height / 2, 0), (width / 2, -height / 2, 0), (width / 2, height / 2, 0), (-width / 2, height / 2, 0)])
    return along_panel(panel, mesh)


def needles():
    start = {name: dial.zero_angle for name, dial in DIALS.items()}
    return {
        "needle_speed": along_panel("centre", pointer("needle_white", 45, 10, 3.2, 1.6, start["speed"], 7)),
        "needle_set_speed": along_panel("right", pointer("needle_yellow", 33, 0, 3.4, 2.4, start["set_speed"], 9)),
        "needle_main_reservoir": along_panel("left", pointer("needle_white", 34, 9, 2.4, 1, start["main_reservoir"], 4)),
        "needle_brake_pipe": along_panel("left", pointer("needle_white", 43, 11, 2.8, 1.2, start["brake_pipe"], 5)),
        "needle_equalising_reservoir": along_panel("left", equalising(start["brake_pipe"])),
        "needle_brake_cylinder": along_panel("left", pointer("needle_white", 31, 8, 2.4, 1, start["brake_cylinder"], 4)),
    }


def equalising(angle):
    """Yellow triangle that runs along the edge of the dial, on a thin arm."""
    mesh = FacetMesh()
    mesh.prism("needle_yellow", "z", [(-5, 36), (5, 36), (0, 46)], (0, 1))
    mesh.prism("needle_yellow", "z", [(-0.6, 6), (0.6, 6), (0.6, 36), (-0.6, 36)], (0, 0.8))
    turn = math.radians(-angle)
    return mesh.mapped(lambda p: (p[0] * math.cos(turn) - p[1] * math.sin(turn), p[0] * math.sin(turn) + p[1] * math.cos(turn), p[2]))


def controls():
    """Mesh of every part of cab_parts.PARTS, by node name."""
    meshes = {
        "lever_power": power(),
        "lever_brake": brake(),
        "lever_reverser": reverser(),
        "button_emergency_brake": emergency(),
        "button_horn": horn(),
        "button_doors_left": along_panel("outer_left", cap("button_white")),
        "button_doors_right": along_panel("outer_right", cap("button_white")),
        "button_acknowledge": along_panel("desk", cap("button_yellow", radius=14, height=12)),
        "switch_pantograph": pantograph(),
        "switch_line_breaker": breaker(),
        "switch_headlights": rocker(),
        "switch_wipers": along_panel("outer_left", knob()),
        "switch_cab_light": rocker(),
        "bar_line_voltage": bar("bar_green"),
        "bar_effort": bar("bar_red"),
        "lamp_doors": lens("outer_left", "lamp_red", 12, 5),
        "lamp_signal": lens("centre", "lamp_unused", 12.5, 2),
        "screen_information": screen("outer_right", 228, 174),
        "screen_kvb": screen("centre", 79, 17),
        **needles(),
    }
    return meshes | {name: glyph(name) for name in GLYPH_MATERIALS}
