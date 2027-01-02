"""Shapes of the moving, clickable and lit parts of the cab. cab_parts.py says where they are and how they move."""

import math

from ..shared.facets import FacetMesh
from ..z27500.cab_controls import emergency
from ..z27500.cab_shapes import body, cap, collar, disc, pane, plate, pointer
from ..z27500.detail_shapes import spindle, tube
from .cab_frame import INDICATOR_NAMES, PANELS, WHEEL_RADIUS
from .cab_prints import DIALS
from .cab_small_parts import DRUM_RADIUS, DRUM_WIDTH, SMALL_PARTS
from .markings import words
from .sheets import Sheet, polygons_of


def along(panel, mesh):
    """From the axes of a panel (u, v, w), for a part whose origin is its own axis."""
    return mesh.mapped(lambda point: PANELS[panel].direction(*point))


def on(panel, mesh):
    return mesh.mapped(lambda point: PANELS[panel].place(*point))


def wheel():
    """Traction wheel: a thick black ring, open at the far side where both ends go into the console."""
    mesh = FacetMesh()
    half, count, sides = math.radians(152), 54, 16
    rings = []
    ends = [(-half - 0.16, 0.84, -20), (-half - 0.1, 0.93, -7)], [(half + 0.1, 0.93, -7), (half + 0.16, 0.84, -20)]
    stations = [*ends[0], *((-half + 2 * half * k / count, 1, 0) for k in range(count + 1)), *ends[1]]
    for angle, share, drop in stations:
        # The angle starts from the driver's side.
        out = (math.sin(angle), -math.cos(angle))
        centre = (WHEEL_RADIUS * share * out[0], WHEEL_RADIUS * share * out[1])
        rings.append([(centre[0] + 15 * math.cos(t) * out[0], centre[1] + 15 * math.cos(t) * out[1], drop + 15 * math.sin(t)) for t in (math.tau * k / sides for k in range(sides))])
    faces = [rings[0][::-1], rings[-1]]
    for low, high in zip(rings, rings[1:]):
        for k in range(sides):
            j = (k + 1) % sides
            faces += [[low[k], low[j], high[j]], [low[k], high[j], high[k]]]
    mesh.closed("gloss_plastic", [[face[0], b, c] for face in faces for b, c in zip(face[1:], face[2:])])
    return along("console", mesh)


def brake():
    """Thin handle on a ball. Its chrome foot belongs to the desk: see on_table() in cab_desk.py."""
    mesh = FacetMesh()
    profile = [(-2, 0), (-2, 19.4), (4, 19.1), (9, 17.3), (13, 14.5), (17, 9.6), (26, 7), (34, 5.4), (84, 5), (88, 6.4), (100, 9.4), (118, 11.4), (134, 10.6), (142, 7), (145, 0)]
    mesh.turned("gloss_plastic", "z", (0, 0, 0), profile, 24)
    return mesh


def direct_brake():
    mesh = FacetMesh()
    profile = [(-2, 0), (-2, 21.4), (5, 20.9), (10, 19), (15, 15.4), (19, 11), (28, 9), (36, 7.4), (62, 7), (66, 10), (82, 14.6), (104, 18), (124, 18.4), (138, 15), (146, 9), (149, 0)]
    mesh.turned("gloss_plastic", "z", (0, 0, 0), profile, 28)
    return mesh


def reverser():
    """Short cone that comes out of the side of the console."""
    mesh = FacetMesh()
    profile = [(0, 0), (0, 7), (20, 6.5), (24, 9), (52, 14.5), (60, 14.5), (64, 11), (64, 0)]
    mesh.turned("gloss_plastic", "x", (0, 0, 0), profile, 22)
    return along("console", mesh.mapped(lambda p: (-p[0], p[1], p[2]), reverse=True))


def big_knob(top):
    """Black milled knob with a yellow mark, and its coloured top."""
    mesh = FacetMesh()
    profile = [(0, 0), (0, 31), (4, 32), (30, 35), (38, 35), (42, 32), (44, 27), (44, 0)]
    mesh.turned("gloss_plastic", "z", (0, 0, 0), profile, 36)
    if top:
        mesh.turned(top, "z", (0, 0, 0), [(43, 0), (43, 25), (49, 25), (51, 23), (51, 0)], 32)
    mesh.box("button_yellow", (-3.4, 3.4), (-36, -33), (10, 17))
    return mesh


def flap(material="switch_plastic", up=True):
    """Tumbler switch of this desk: a grey flap that leans up or down, on its own axes."""
    mesh = FacetMesh()
    outline = [(-11, 0), (11, 0), (9, 7), (4, 10), (15, 23), (12, 26), (-6, 12), (-10, 8)]
    mesh.prism(material, "x", outline if up else [(-v, w) for v, w in outline], (-9, 9))
    return mesh


def lens(material, radius=10, height=7):
    mesh = FacetMesh()
    collar(mesh, material, 0, 0, [(-4, radius), (height * 0.4, radius), (height * 0.75, radius * 0.86), (height, radius * 0.5)], 24)
    disc(mesh, material, 0, 0, height, radius * 0.5, 24)
    return mesh


def dome(material):
    mesh = FacetMesh()
    collar(mesh, material, 0, 0, [(0, 3.1), (0.4, 3), (0.8, 2.5), (1.1, 1.6), (1.2, 0.7)], 20)
    disc(mesh, material, 0, 0, 1.2, 0.7, 20)
    return mesh


def square(material, width=17, height=15):
    mesh = FacetMesh()
    pane(mesh, width, height, 0, material=material)
    return mesh


def lit_square(material, legend, width=17, height=15, size=3):
    """Lamp of the box with its legend, which stays dark when the square is lit."""
    mesh, (shape, length) = square(material, width, height), words(legend, size, 0.05)
    share = min(1, (width - 1.4) / length)
    for polygon in polygons_of(shape):
        Sheet("square_ink", polygon).build(mesh, lambda u, v: ((u - length / 2) * share, (v - size / 2) * share, 0.12))
    return mesh


def pass_face():
    mesh = FacetMesh()
    pane(mesh, 14, 14, 0, material="lamp_kvb_white_cap")
    for sign in (-1, 1):
        pane(mesh, 6, 6, 0.06, sign * 3, sign * 3, "lamp_kvb_red_cap")
    return mesh


def pass_button():
    mesh = FacetMesh()
    mesh.box("kvb_cap", (-7.6, 7.6), (-7.6, 7.6), (-6, 0), without=("bottom",))
    return mesh


def ribbon(material):
    """Red mark of a strip indicator."""
    mesh = FacetMesh()
    mesh.box(material, (-2.7, 2.7), (-1.3, 1.3), (0, 0.8), without=("bottom",))
    return mesh


def controls():
    """Mesh of every part of cab_parts.PARTS, by name of node."""
    gauge = lambda dial, length, material="needle_white": along("gauges", pointer(material, length, 12, 2.8, 1.1, DIALS[dial].zero_angle, 5))
    return {
        "wheel_power": wheel(),
        "lever_brake": brake(),
        "lever_reverser": reverser(),
        "button_emergency_brake": emergency(),
        "button_horn": direct_brake().mapped(lambda p: (p[0] * 0.8, p[1] * 0.8, p[2] * 0.82)),
        "button_acknowledge": cap("button_yellow", radius=17, height=14),
        "switch_pantograph": big_knob(None),
        "switch_line_breaker": big_knob("button_red"),
        "switch_headlights": along("low_left", flap()),
        "switch_cab_light": along("low_left", flap()),
        "switch_wipers": along("switches", white_knob()),
        "needle_main_reservoir": gauge("bar_10", 39, "sticker_red"),
        "needle_brake_pipe": gauge("bar_10", 40),
        "needle_brake_cylinder": gauge("bar_6", 28),
        "needle_equalising_reservoir": gauge("bar_10", 28),
        "needle_speed": along("switches", pointer("sticker_red", 34, 0, 3, 1.6, DIALS["speed"].zero_angle, 6)),
        "bar_line_voltage": along("switches", ribbon("bar_red")),
        "bar_effort": along("switches", ribbon("bar_red")),
        "lamp_line_breaker": along("kvb", lit_square("square_red", INDICATOR_NAMES[0][0])),
        "lamp_emergency_brake": along("kvb", lit_square("square_red", INDICATOR_NAMES[1][0])),
        "lamp_doors": along("kvb", lit_square("square_red", INDICATOR_NAMES[1][1])),
        "lamp_wheel_slide": along("kvb", lit_square("square_amber", INDICATOR_NAMES[2][0])),
        "screen_kvb": along("kvb", square("screen_off", 79, 17)),
        "lamp_signal": along("kvb", lens("lamp_kvb_signal", 10.8, 6)),
        "lamp_kvb_speed": along("kvb", dome("lamp_kvb_clear")),
        "lamp_kvb_brake": along("kvb", dome("lamp_kvb_clear")),
        "lamp_kvb_ground": along("kvb", dome("lamp_kvb_amber")),
        "lamp_kvb_train": along("kvb", dome("lamp_kvb_red")),
        "button_kvb_pass": along("kvb", pass_button()),
        "lamp_kvb_pass": along("kvb", pass_face()),
        **{item.node: along(item.panel, SHAPES[item.shape](*item.values)) for item in SMALL_PARTS},
    }


def printed(width, height):
    """Its picture is found from its place, see cab_prints.texture_coordinates."""
    return square("cab_prints", width, height)


def kvb_button():
    mesh = FacetMesh()
    mesh.box("kvb_cap", (-7.6, 7.6), (-7.6, 7.6), (-6, -0.1), without=("bottom",))
    return mesh.add(printed(14, 14))


def drum():
    """Ten flat faces around the axis u, one for each digit."""
    mesh = FacetMesh()
    half, low = DRUM_WIDTH / 2, DRUM_RADIUS * math.tan(math.pi / 10)
    for k in range(10):
        a, b = math.cos(math.radians(36 * k)), math.sin(math.radians(36 * k))
        # Turned around u: what faces the driver goes down.
        place = lambda u, v: (u, v * a - DRUM_RADIUS * b, v * b + DRUM_RADIUS * a)
        mesh.polygon("cab_prints", [place(-half, -low), place(half, -low), place(half, low), place(-half, low)])
    ring = [(DRUM_RADIUS / math.cos(math.pi / 10) * math.cos(math.radians(18 + 36 * k)), DRUM_RADIUS / math.cos(math.pi / 10) * math.sin(math.radians(18 + 36 * k))) for k in range(10)]
    for side in (-1, 1):
        face = [(side * half, v, w) for v, w in ring]
        mesh.polygon("gloss_plastic", face if side > 0 else face[::-1])
    return mesh


def slider():
    mesh = FacetMesh()
    plate(mesh, "gloss_plastic", 9, 12, 2, 0, 4, steps=3)
    mesh.box("needle_white", (-0.5, 0.5), (-4, 4), (4, 4.3), without=("bottom",))
    return mesh


def oval(is_plus):
    mesh = FacetMesh()
    plate(mesh, "button_white", 18, 26, 8.8, -1, 3, steps=8)
    mesh.box("joint_shadow", (-4.5, 4.5), (-1.2, 1.2), (3, 3.2), without=("bottom",))
    if is_plus:
        mesh.box("joint_shadow", (-1.2, 1.2), (-4.5, 4.5), (3, 3.3), without=("bottom",))
    return mesh


def turned_switch():
    mesh = FacetMesh()
    collar(mesh, "gloss_plastic", 0, 0, [(4, 11), (12, 10), (13, 8)], 20)
    disc(mesh, "gloss_plastic", 0, 0, 13, 8, 20)
    mesh.box("gloss_plastic", (-5, 5), (-19, 6), (10, 22))
    return mesh


def volume():
    mesh = FacetMesh()
    collar(mesh, "switch_plastic", 0, 0, [(1, 15), (14, 14), (16, 12)], 28)
    disc(mesh, "switch_plastic", 0, 0, 16, 12, 28)
    mesh.box("joint_shadow", (-1, 1), (0, 11), (16, 16.4), without=("bottom",))
    return mesh


def heating():
    mesh = FacetMesh()
    collar(mesh, "gloss_plastic", 0, 0, [(1.2, 17), (16, 16), (18, 14)], 32)
    disc(mesh, "button_white", 0, 0, 18, 14, 32)
    mesh.box("joint_shadow", (-1, 1), (3, 13), (18, 18.4), without=("bottom",))
    return mesh


def key(material):
    mesh = FacetMesh()
    plate(mesh, material, 25, 29, 3, -1, 4, steps=3)
    return mesh


def alarm():
    mesh = FacetMesh()
    collar(mesh, "button_red", 0, 0, [(3, 21), (12, 20), (15, 17), (13, 13)], 28)
    disc(mesh, "button_white", 0, 0, 12, 13, 28)
    return mesh


def curved_lever():
    """From its foot in the side of the console."""
    mesh = FacetMesh()
    shifted = lambda points: [(x - 150, y + 96, z + 22) for x, y, z in points]
    tube(mesh, "gloss_plastic", shifted([(150, -96, -22), (196, -128, -28), (232, -128, -20), (252, -114, 4)]), 9, 16, 8)
    spindle(mesh, "black_steel", *shifted([(248, -116, 0), (300, -92, 30)]), [(0, 13), (8, 17), (30, 21), (46, 23), (54, 20), (58, 12)], 28)
    spindle(mesh, "chrome", *shifted([(248, -116, 0), (300, -92, 30)]), [(56, 14), (60, 14)], 28)
    return mesh


def cone():
    mesh = FacetMesh()
    spindle(mesh, "gloss_plastic", (0, 0, 0), (72, -12, 0), [(0, 7), (22, 6.5), (28, 9), (54, 14), (62, 14), (66, 10)], 22)
    return mesh


SHAPES = {
    "cap": lambda material, radius, height: lens(material, radius, height) if material.startswith("lens") else cap(material, 0, radius, height),
    "lens": lens, "flap": lambda is_up: flap(up=is_up), "hand": lambda material, length, tail, width: pointer(material, length, tail, width, width * 0.6, 0, 3.4),
    "turned_switch": turned_switch, "kvb_button": kvb_button, "drum": drum, "slider": slider, "square_print": lambda: printed(19, 17), "lit_square": lit_square, "screen": lambda width, height: square("screen_off", width, height),
    "oval": oval, "ribbon": lambda: ribbon("bar_red"), "volume": volume, "key": key, "heating": heating, "alarm": alarm, "direct_brake": direct_brake, "curved_lever": curved_lever, "cone": cone,
}  # fmt: skip


def white_knob():
    """Large pale knob with a blade across it."""
    mesh = FacetMesh()
    collar(mesh, "switch_plastic", 0, 0, [(0, 25), (7, 25), (9, 23)], 32)
    disc(mesh, "switch_plastic", 0, 0, 9, 23, 32)
    body(mesh, "switch_plastic", [((0, 0, z), (a, 0, 0), (0, b, 0)) for z, a, b in ((8, 5, 25), (20, 3.6, 24), (26, 2.4, 20))], 16, 0.6)
    return mesh
