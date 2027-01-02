"""Parts that move or light up, each in the desk frame with its origin on its axis (see cab_parts.py)."""

import math

from ..shared.facets import FacetMesh
from .cab_dials import DIALS
from .cab_parts import PARTS
from .cab_desk import kvb_cap
from .cab_shapes import along_panel, body, cap, collar, curve, disc, knob, pane, pointer, sphere, turned_to


def power():
    mesh = FacetMesh()
    # Hub that sticks out of the side of the document rest.
    hub = [(28, 0), (28, 17.5), (-22, 17.5), (-25.4, 16.4), (-27, 14), (-27, 5), (-25.6, 4), (-25.6, 0)]
    mesh.turned("satin_plastic", "x", (0, 0, 0), hub, 40)
    lean = math.radians(10)
    along = lambda length: (-6, length * math.sin(lean), length * math.cos(lean))
    mesh.bar("brushed_steel", [along(0), along(106)], 11, 20)
    mesh.bar("satin_plastic", [along(16.4), along(20)], 17, 24)
    mesh.bar("satin_plastic", [along(78), along(88)], 15, 24)
    sphere(mesh, "gloss_plastic", along(106), 24.5, 40, 20)
    return mesh


def brake():
    """Handle that swings in its slot: a flat foot, then a tapered rod with a small ball."""
    mesh = FacetMesh()
    stations = [(60, 6, 11), (88, 6, 11), (98, 5.6, 9), (104, 5.4, 6), (108, 5.4, 5.4)]
    body(mesh, "gloss_plastic", [((0, 0, z), (0, b, 0), (a, 0, 0)) for z, a, b in stations], 20, 0.8)
    rod = [(106, 0), (106, 5.6), (120, 5), (150, 5.6), (162, 6.4), (166, 6), (168, 4.6), (170, 0)]
    mesh.turned("gloss_plastic", "z", (0, 0, 0), rod, 24)
    sphere(mesh, "gloss_plastic", (0, 0, 176), 9, 24, 14)
    return mesh


def reverser():
    """Paddle on a round axis."""
    mesh = FacetMesh()
    mesh.turned("satin_plastic", "x", (0, 0, 0), [(22, 0), (22, 14), (-12, 14), (-14, 12.4), (-14, 0)], 32)
    stations = [(4, 9, 6), (16, 8, 6), (34, 8.4, 6), (48, 12, 6.4), (60, 15.4, 6.6), (72, 15, 6.2), (79, 11, 5), (82, 5, 3)]
    smoothed = curve(stations, 3)
    body(mesh, "gloss_plastic", [((-4, 0, z), (a, 0, 0), (0, b, 0)) for z, a, b in smoothed], 40, 0.7)
    return mesh


def emergency():
    mesh = FacetMesh()
    profile = [
        # Down into its collar: no daylight below the head.
        (-4, 0), (-4, 21), (9, 21), (13, 24.6), (17, 26.6), (21, 27), (24, 26), (26.6, 23.4), (28.6, 22.6), (30.6, 23.6), (33, 27), (36, 29.6),
        (39.6, 31), (43, 31), (46, 30), (48.6, 27.4), (50.6, 23), (51.8, 16), (52, 9.6), (51.4, 9), (51.4, 0),
    ]  # fmt: skip
    mesh.turned("button_red", "z", (0, 0, 0), profile, 56)
    disc(mesh, "button_white", 0, 0, 51.9, 8.8, 32)
    return mesh


def horn():
    mesh = FacetMesh()
    # Down the middle, then a bellows of four folds and the shaft.
    bellows = [(-8, 0), (-8, 21), (0, 21)]
    for fold in range(4):
        z, radius = 1.6 + fold * 5.6, 20.4 - fold * 1.7
        bellows += [(z, radius - 5), (z + 1.2, radius - 5), (z + 2.6, radius - 0.6), (z + 3.6, radius), (z + 4.6, radius - 0.6)]
    mesh.turned("bellows_rubber", "z", (0, 0, 0), [*bellows, (25, 11), (25, 0)], 32)
    grip = [(20, 0), (20, 9.4), (30, 9.4), (40, 10.6), (52, 12.6), (62, 14), (68, 13.8), (73, 12), (77, 8.4), (78.6, 4.4), (79, 0)]
    mesh.turned("gloss_plastic", "z", (0, 0, 0), grip, 32)
    return mesh


def pantograph():
    """Milled knob with a red top; the white mark points to O."""
    mesh = FacetMesh()
    mesh.turned("gloss_plastic", "z", (0, 0, 0), [(0, 0), (0, 34), (3, 34), (4.6, 32.6), (6, 29.6), (38, 25), (41, 23.6), (41, 0)], 48)
    mesh.turned("button_red", "z", (0, 0, 0), [(40, 0), (40, 22.6), (46.6, 22.6), (48.6, 21.6), (49.8, 19), (50, 12), (50, 0)], 48)
    for index in range(12):
        angle = math.tau * index / 12
        reach = lambda radius, side: (radius * math.cos(angle) - side * math.sin(angle), radius * math.sin(angle) + side * math.cos(angle))
        low, high = [(*reach(a, b), 7) for a, b in ((28, -2.4), (31, -1.6), (31, 1.6), (28, 2.4))], [(*reach(a, b), 37) for a, b in ((23, -2), (26, -1.3), (26, 1.3), (23, 2))]
        sides = [[low[k], low[(k + 1) % 4], high[(k + 1) % 4], high[k]] for k in range(4)]
        mesh.closed("gloss_plastic", [low[::-1], high, *([a, b, c] for a, b, c, _ in sides), *([a, c, d] for a, _, c, d in sides)])
    turn = math.radians(83)
    along, across = (math.sin(turn), -math.cos(turn)), (math.cos(turn), math.sin(turn))
    corners = [(a * along[0] + b * across[0], a * along[1] + b * across[1]) for a, b in ((25, -2.4), (36, -2.4), (36, 2.4), (25, 2.4))]
    mesh.prism("needle_white", "z", corners, (0.5, 4.6))
    return mesh


def breaker():
    """Flip switch, straight out of the panel in its middle position."""
    mesh = FacetMesh()
    outline = [(-7, -1), (7, -1), (5, 10), (5.4, 19), (4.4, 24), (1.6, 26), (-1.6, 26), (-4.4, 24), (-5.4, 19), (-5, 10)]
    mesh.prism("switch_plastic", "x", outline, (-6.8, 6.8))
    for side in (-1, 1):
        for z in (15, 18.4):
            mesh.box("switch_plastic", (-6.8, 6.8), (side * 4.6, side * 6), (z, z + 1.5))
    return along_panel("outer_left", mesh)


def thermal_breaker():
    """Push button of a round breaker, pushed in. It jumps out by 6 mm and shows the white ring of its stem."""
    mesh = FacetMesh()
    sides, face = 18, 4.8
    collar(mesh, "satin_plastic", 0, 0, [(-8, 6.2), (-4, 6.2)], sides)
    collar(mesh, "needle_white", 0, 0, [(-4, 6.2), (2.6, 6.2)], sides)
    collar(mesh, "satin_plastic", 0, 0, [(2.6, 6.2), (2.6, 6.5), (face - 0.5, 6.5), (face, 6)], sides)
    disc(mesh, "satin_plastic", 0, 0, face, 6, sides)
    # Rating: 10 A.
    for x0, x1, y0, y1 in ((-2.9, -2.1, -2.5, 2.5), (-0.7, 0.1, -2.5, 2.5), (2.1, 2.9, -2.5, 2.5), (0.1, 2.1, -2.5, -1.7), (0.1, 2.1, 1.7, 2.5)):
        mesh.polygon("needle_white", [(x0, y0, face + 0.1), (x1, y0, face + 0.1), (x1, y1, face + 0.1), (x0, y1, face + 0.1)])
    return along_panel("breakers", mesh)


def key_barrel():
    """Barrel of the key switch of the lever box, with its slot."""
    mesh = FacetMesh()
    collar(mesh, "brass", 0, 0, [(10.4, 10.4), (11.6, 10), (12.2, 9)], 30)
    disc(mesh, "brass", 0, 0, 12.2, 9, 30)
    disc(mesh, "joint_shadow", 0, 2.4, 12.35, 2.6, 14)
    mesh.box("joint_shadow", (-1.1, 1.1), (-6, 3), (12.2, 12.35), without=("bottom",))
    return along_panel("outer_left", mesh)


def rocker():
    """Seen from the driver, a shallow V: one half sticks out in each position."""
    mesh = FacetMesh()
    outline = [(-13, 0), (13, 0), (13, 4.4), (12.4, 5), (0, 3.6), (-12.4, 5), (-13, 4.4)]
    mesh.prism("satin_plastic", "y", outline, (-9, 9))
    face = lambda u, v: (u, v, 3.6 + 1.4 * abs(u) / 13 + 0.25)
    u = 6.6
    mesh.polygon("needle_white", [face(u, -3), face(u + 0.7, -3), face(u + 0.7, 3), face(u, 3)])
    ring = [(math.cos(math.tau * k / 20), math.sin(math.tau * k / 20)) for k in range(20)]
    for k in range(20):
        (a, b), (c, d) = ring[k], ring[(k + 1) % 20]
        mesh.patch("needle_white", [face(-7 + 2 * a, 2.6 * b), face(-7 + 2.8 * a, 3.4 * b), face(-7 + 2.8 * c, 3.4 * d), face(-7 + 2 * c, 2.6 * d)])
    return along_panel("rest_front", mesh)


def bar(material):
    """Ribbon: at the start of its movement it is wholly behind the panel."""
    mesh = FacetMesh()
    mesh.polygon(material, [(-3.4, -80, 0), (3.4, -80, 0), (3.4, 0, 0), (-3.4, 0, 0)])
    return along_panel("right", mesh)


def ring(mesh, material, radius, width):
    collar(mesh, material, 0, 0, [(0, radius), (0, radius - width)], 32)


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
    "lamp_line_breaker_order": "lamp_amber",
    "lamp_traction_off": "lamp_amber",
    "lamp_brake_released": "lamp_white",
    "lamp_brake_applied": "lamp_scarlet",
}


def lens(panel, material, radius, height):
    mesh = FacetMesh()
    collar(mesh, material, 0, 0, [(-4, radius), (height * 0.4, radius), (height * 0.75, radius * 0.86), (height, radius * 0.5)], 32)
    disc(mesh, material, 0, 0, height, radius * 0.5, 32)
    return along_panel(panel, mesh)


def small_lamp(material):
    """Diode behind its hole: a dome 6 mm wide."""
    mesh = FacetMesh()
    collar(mesh, material, 0, 0, [(0, 3.1), (0.4, 3), (0.8, 2.5), (1.1, 1.6), (1.2, 0.7)], 24)
    disc(mesh, material, 0, 0, 1.2, 0.7, 24)
    return along_panel("centre", mesh)


def signal_lamp():
    """Clear lens with round steps, in front of its lamp."""
    mesh = FacetMesh()
    profile = [(-3, 10.8), (0, 10.8)]
    for step in range(5):
        radius = 10.2 - step * 1.7
        profile += [(0.8, radius), (0.1, radius - 1.4)]
    collar(mesh, "lamp_kvb_signal", 0, 0, [*profile, (0.9, 1.6), (1.1, 0.8)], 40)
    disc(mesh, "lamp_kvb_signal", 0, 0, 1.1, 0.8, 40)
    return along_panel("centre", mesh)


def pass_face():
    """White, with two red squares that touch by a corner."""
    mesh = FacetMesh()
    pane(mesh, 14, 14, 0, material="lamp_kvb_white_cap")
    for side in (-1, 1):
        pane(mesh, 5, 5, 0.06, side * 2.5, side * 2.6, "lamp_kvb_red_cap")
    return along_panel("centre", mesh)


def screen(panel, width, height):
    mesh = FacetMesh()
    mesh.polygon("screen_off", [(-width / 2, -height / 2, 0), (width / 2, -height / 2, 0), (width / 2, height / 2, 0), (-width / 2, height / 2, 0)])
    return along_panel(panel, mesh)


def needles():
    start = {name: dial.zero_angle for name, dial in DIALS.items()}
    return {
        "needle_speed": along_panel("centre", pointer("needle_white", 45, 5, 3.2, 1.6, start["speed"], 7)),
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
    return turned_to(mesh, angle)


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
        "lamp_signal": signal_lamp(),
        "lamp_kvb_speed": small_lamp("lamp_kvb_clear"),
        "lamp_kvb_brake": small_lamp("lamp_kvb_clear"),
        "lamp_kvb_ground": small_lamp("lamp_kvb_amber"),
        "lamp_kvb_train": small_lamp("lamp_kvb_red"),
        "button_kvb_pass": along_panel("centre", kvb_cap()),
        "lamp_kvb_pass": pass_face(),
        "screen_information": screen("outer_right", 228, 174),
        "screen_kvb": screen("centre", 79, 17),
        **needles(),
        "button_brake_test_hold": along_panel("left", cap("satin_plastic")),
        "button_sanding": along_panel("desk", cap("gloss_plastic", radius=13, height=3)),
        "switch_prepare": key_barrel(),
        "switch_line_breaker_close": breaker(),
    }
    for part in PARTS:
        if part.node.startswith("breaker_"):
            meshes[part.node] = thermal_breaker()
        elif part.node.startswith(("switch_isolate_", "switch_sanding_")):
            meshes[part.node] = along_panel("cabinet", knob(14, 18))
    return meshes | {name: glyph(name) for name in GLYPH_MATERIALS}
