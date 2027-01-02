"""Shapes of the moving, clickable and lit parts of the cab. cab_parts.py says where they are and how they move."""

from ..bb26000.cab_controls import dome, lens, lit_square, pass_button, pass_face, square
from ..shared.facets import FacetMesh
from ..z27500.cab_controls import emergency
from ..z27500.cab_shapes import at_height, cap, collar, disc, pointer, stack
from ..z27500.detail_shapes import spindle, tube
from .cab_frame import *
from .cab_prints import DIALS, PRINTS


def turned(panel, mesh):
    """From the axes of a panel (u, v, w), for a part whose origin is its own axis."""
    return mesh.mapped(lambda point: PANELS[panel].direction(*point))


def on(panel, mesh):
    return mesh.mapped(lambda point: PANELS[panel].place(*point))


def ring(mesh, material, radius, tube_radius, height, count, sides):
    path = [(radius * math.cos(math.tau * k / count), radius * math.sin(math.tau * k / count), height) for k in range(count)]
    rings = []
    for x, y, z in path:
        out = (x / radius, y / radius)
        rings.append([(x + tube_radius * math.cos(t) * out[0], y + tube_radius * math.cos(t) * out[1], z + tube_radius * math.sin(t)) for t in (math.tau * j / sides for j in range(sides))])
    faces = []
    for low, high in zip(rings, rings[1:] + rings[:1]):
        for k in range(sides):
            j = (k + 1) % sides
            faces += [[low[k], low[j], high[j]], [low[k], high[j], high[k]]]
    mesh.closed(material, faces)


def wheel():
    """Wheel of the master controller: two black rings held by clips, their spokes, and the orange arrow of the dial."""
    mesh = FacetMesh()
    ring(mesh, "gloss_plastic", WHEEL_RADIUS, 15, 0, 64, 14)
    ring(mesh, "satin_plastic", WHEEL_RADIUS - 2, 8, -40, 64, 12)
    for degrees in (270, 30, 150):
        turn = math.radians(degrees)
        out, side = (math.cos(turn), math.sin(turn)), (-math.sin(turn), math.cos(turn))
        at = lambda r, s, z: (r * out[0] + s * side[0], r * out[1] + s * side[1], z)
        # Clip around both rings.
        near, far = WHEEL_RADIUS - 19, WHEEL_RADIUS + 19
        outline = [(near, -52), (far, -52), (far, 17), (near, 17)]
        faces = [[at(r, s, z) for r, z in outline] for s in (-13, 13)]
        mesh.closed("satin_plastic", [faces[0][::-1], faces[1], *([faces[0][k], faces[0][(k + 1) % 4], faces[1][(k + 1) % 4], faces[1][k]] for k in range(4))])
        spindle(mesh, "black_steel", at(near + 4, 0, -42), at(96, 0, -66), [(0, 9), (20, 8), (math.dist(at(near + 4, 0, -42), at(96, 0, -66)), 11)], 16)
    spindle(mesh, "black_steel", (0, 0, -84), (0, 0, -52), [(0, 104), (32, 104)], 36)
    # The arrow shows the zero of the dial when the wheel is in its middle.
    arrow = [(-11, -150), (0, -172), (11, -150)]
    mesh.prism("button_orange", "z", arrow, (5, 9))
    mesh.prism("satin_plastic", "z", [(-5, -151), (5, -151), (5, -118), (-5, -118)], (5, 8))
    return turned("console", mesh)


def direct_brake():
    """Flat steel bar that comes out of its slot, with a long black grip."""
    mesh = FacetMesh()
    mesh.box("brushed_steel", (-9, 9), (-4, 4), (-30, 96))
    profile = [(84, 0), (84, 14), (90, 17), (140, 19), (196, 20), (210, 18), (220, 11), (224, 0)]
    mesh.turned("gloss_plastic", "z", (0, 0, 0), profile, 32)
    return mesh


def brake_lever():
    """Short black lever on its rubber foot, which comes out of a brass ring."""
    mesh = FacetMesh()
    mesh.turned("gloss_plastic", "z", (0, 0, 0), [(9, 0), (9, 18), (16, 14), (26, 7), (78, 5), (96, 9), (108, 11), (114, 9), (116, 0)], 24)
    return mesh


def reverser():
    """Bent chrome rod from below the wheel, and its black handle."""
    mesh = FacetMesh()
    tube(mesh, "chrome", [(96, -18, -62), (200, -22, -62), (236, -23, -60), (252, -23, -44), (254, -23, 8)], 6, 12, 5)
    spindle(mesh, "gloss_plastic", (254, -23, 0), (254, -23, 74), [(0, 7), (6, 11), (40, 14), (58, 15), (68, 11), (74, 3)], 28)
    return turned("console", mesh)


def horn():
    """Chrome stem in its square plate, with a tapered grip."""
    mesh = FacetMesh()
    spindle(mesh, "chrome", (0, 0, -8), (0, 0, 84), [(0, 7), (92, 7)], 18)
    mesh.turned("gloss_plastic", "z", (0, 0, 0), [(74, 0), (74, 11), (82, 13), (128, 19), (150, 20), (160, 16), (165, 7), (166, 0)], 32)
    return mesh


def tumbler(is_up=False):
    """Clear flap of a switch of the box, hinged in its slot."""
    mesh = FacetMesh()
    outline = [(-8, 0), (8, 0), (6, 9), (3, 24), (-6, 24), (-8, 9)]
    mesh.prism("switch_plastic", "x", [(v if is_up else -v, w) for v, w in outline], (-6, 6))
    mesh.prism("switch_plastic", "x", [(-1, 21), (11, 15), (13, 21), (4, 29)] if is_up else [(1, 21), (-11, 15), (-13, 21), (-4, 29)], (-8, 8))
    return mesh


def star_knob(top="gloss_plastic", radius=22):
    """Milled knob with a white mark."""
    mesh = FacetMesh()
    count = 48
    outline = lambda scale: [((radius * scale + (1.6 if k % 2 else -1.6)) * math.cos(math.tau * k / count), (radius * scale + (1.6 if k % 2 else -1.6)) * math.sin(math.tau * k / count)) for k in range(count)]
    rings = [at_height(outline(1.05), 2), at_height(outline(1), 20), at_height(outline(0.9), 23)]
    stack(mesh, "gloss_plastic", rings)
    mesh.polygon(top, rings[-1])
    mesh.box("needle_white", (-1.2, 1.2), (radius * 0.35, radius * 0.86), (23, 23.5), without=("bottom",))
    return mesh


def at_rest(mesh, degrees=20):
    """Tumbler in its lower position: for those that nothing moves."""
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return mesh.mapped(lambda p: (p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c))


def joined(pitch, count=2):
    """Tumblers that a bar moves together. The origin is on the first one."""
    mesh = FacetMesh()
    for k in range(count):
        mesh.add(tumbler().moved(k * pitch))
    spindle(mesh, "switch_plastic", (-8, -7, 24), (8 + (count - 1) * pitch, -7, 24), [(0, 5), (16 + (count - 1) * pitch, 5)], 12)
    return mesh


def handle():
    """White handle of a turning switch, on its milled foot."""
    mesh = star_knob("switch_plastic", 15)
    mesh.prism("switch_plastic", "z", [(-5, -32), (5, -32), (8, 12), (-8, 12)], (23.6, 34))
    return mesh


def console_pointer():
    mesh = FacetMesh()
    mesh.prism("satin_aluminium", "z", [(-10, -20), (10, -20), (6, 24), (-6, 24)], (0, 9))
    return mesh


def kvb_button(name):
    """Grey key with its printed face. The print finds its place in the image from where the face is."""
    item = next(item for item in PRINTS if item.name == f"kvb_{name.lower()}")
    mesh = FacetMesh()
    mesh.box("kvb_cap", (-7.6, 7.6), (-7.6, 7.6), (-0.1, 7.3), without=("bottom",))
    mesh.polygon("cab_prints", [(u - item.u, v - item.v, w - 4) for u, v, w in item.corners(item.outline_points())])
    return turned("main", mesh)


def radio_button(paint, kind):
    if kind == "knob":
        return turned("right", star_knob(paint, 13))
    if kind == "cap":
        return turned("right", cap(paint, radius=10, height=10))
    mesh = FacetMesh()
    collar(mesh, paint, 0, 0, [(0, 25), (13, 25), (16, 22), (14, 17)], 32)
    disc(mesh, "button_white", 0, 0, 14, 17, 28)
    return turned("right", mesh)


def square_button():
    mesh = FacetMesh()
    mesh.box("gloss_plastic", (-15, 15), (-15, 15), (0, 9), without=("bottom",))
    return mesh


def battery_needle():
    mesh = FacetMesh()
    mesh.box("needle_white", (-0.7, 0.7), (-5, 11.5), (0, 0.8), without=("bottom",))
    return mesh


def ball_lever():
    """Black ball on its bar, below the table. From its hinge, behind the door of the cupboard."""
    mesh = FacetMesh()
    spindle(mesh, "black_steel", (0, -10, -40), (0, 44, 6), [(0, 7), (71, 7)], 12)
    spindle(mesh, "gloss_plastic", (0, 34, 0), (0, 74, 20), [(0, 7), (4, 15), (14, 21), (26, 21), (37, 14), (44, 3)], 24)
    return mesh


def mark(length, width, material="sticker_red"):
    """Red mark that slides along a scale."""
    mesh = FacetMesh()
    mesh.box(material, (-length / 2, length / 2), (-width / 2, width / 2), (0, 1), without=("bottom",))
    return mesh


def speed_mark():
    """Red triangle with its thin line, over the scale of the speed."""
    mesh = FacetMesh()
    mesh.prism("sticker_red", "z", [(-5.5, 13), (5.5, 13), (0, 4)][::-1], (0, 1))
    mesh.box("sticker_red", (-0.6, 0.6), (-8, 5), (0, 0.8), without=("bottom",))
    return mesh


def controls():
    """Mesh of every part of cab_parts.PARTS, by name of node."""
    flap = lambda: turned("switches", at_rest(tumbler()))
    button = lambda panel, paint, radius=16, height=15: turned(panel, cap(paint, radius=radius, height=height))
    gauge = lambda dial, length, material="needle_white": turned("main", pointer(material, length, 13, 3, 1.1, DIALS[dial].zero_angle, 5))
    return {
        "wheel_power": wheel(),
        "lever_brake": brake_lever(),
        "lever_reverser": reverser(),
        "button_emergency_brake": emergency(),
        "button_horn": horn(),
        "button_acknowledge": cap("button_yellow", radius=17, height=16),
        "button_doors_left": button("doors", "gloss_plastic", 19, 9),
        "button_doors_right": button("doors", "gloss_plastic", 19, 9),
        "switch_line_breaker": turned("switches", tumbler()),
        "switch_pantograph": turned("switches", tumbler()),
        "switch_cab_light": turned("switches", tumbler()),
        "switch_headlights": turned("switches", joined(SWITCH_PITCH)),
        "switch_wipers": turned("right", star_knob("button_yellow")),
        "needle_main_reservoir": gauge("bar_10", 42, "sticker_red"),
        "needle_equalising_reservoir": gauge("bar_10", 44),
        "needle_brake_pipe": gauge("bar_10", 30),
        "needle_brake_cylinder": gauge("bar_6", 29),
        "needle_speed": turned("main", speed_mark()),
        "bar_line_voltage": turned("main", mark(7, 3)),
        "bar_effort": turned("main", mark(7, 3)),
        "lamp_line_breaker": turned("main", lit_square("square_red", "DISJ", 45, 19, 5)),
        "lamp_doors": turned("main", lit_square("square_amber", "PORTES", 45, 19, 5)),
        "lamp_emergency_brake": turned("main", lit_square("square_red", "URGENCE", 45, 19, 5)),
        "lamp_wheel_slide": turned("main", lit_square("square_amber", "PATIN", 45, 19, 5)),
        "lamp_signal": turned("main", square("lamp_kvb_signal", 44, 44)),
        "screen_kvb": turned("main", square("screen_off", 79, 17)),
        "lamp_kvb_speed": turned("main", dome("lamp_kvb_clear")),
        "lamp_kvb_brake": turned("main", dome("lamp_kvb_clear")),
        "lamp_kvb_ground": turned("main", dome("lamp_kvb_amber")),
        "lamp_kvb_train": turned("main", dome("lamp_kvb_red")),
        "button_kvb_pass": turned("main", pass_button()),
        "lamp_kvb_pass": turned("main", pass_face()),
        "lever_direct_brake": direct_brake(),
        "needle_battery": turned("main", battery_needle()),
        "needle_clock_hours": turned("main", pointer("needle_white", 17, 3, 3, 2, 0)),
        "needle_clock_minutes": turned("main", pointer("needle_white", 25, 4, 2.2, 1.4, 0)),
        "needle_clock_seconds": turned("main", pointer("sticker_red", 28, 8, 1, 0.7, 0, 2.6)),
        **{name: flap() for row in TUMBLERS for name in row if name and name not in ("switch_line_breaker", "switch_pantograph", "switch_cab_light", "switch_headlights")},
        "button_kvb_validate": kvb_button("VAL"),
        "button_kvb_silence": kvb_button("MV"),
        "button_kvb_test": kvb_button("TEST"),
        "button_kvb_failure": kvb_button("SF"),
        "knob_kvb_volume": turned("main", star_knob("button_white", 14)),
        "lamp_vigilance": turned("main", lit_square("square_amber", "VACMA", 45, 19, 5)),
        "lamp_signal_repetition": turned("main", lit_square("square_amber", "SF", 45, 19, 5)),
        "switch_overcharge": button("left", "button_yellow"),
        "lamp_neutral": turned("left", lens("lamp_neutral_lens", 15, 13)),
        "switch_brake_isolation": turned("left", handle()),
        "switch_brake_neutral": turned("left", at_rest(joined(28).moved(-14))),
        "button_lamp_test": button("doors", "gloss_plastic", 19, 9),
        "button_doors_cancel": turned("doors", square_button()),
        "knob_panel_dimmer": star_knob("gloss_plastic", 22),
        "knob_lighting": star_knob("gloss_plastic", 27),
        "lamp_alert": lens("lens_white", 13, 15),
        "button_alert": cap("satin_plastic", radius=13, height=13),
        "button_sanding": turned("fascia", cap("gloss_plastic", radius=14, height=9)),
        "button_sanding_off": turned("fascia", cap("gloss_plastic", radius=14, height=9)),
        **{f"switch_console_{name}": turned("console", console_pointer()) for name in POINTERS},
        **{node: radio_button(paint, kind) for node, (_, paint, kind) in RADIO_BUTTONS.items()},
        "button_right_white": turned("right", lens("lens_white", 15, 12)),
        "button_right_green": turned("right", lens("lens_green", 15, 12)),
        "knob_heating": turned("right", star_knob("gloss_plastic", 18)),
        "lever_under_desk": ball_lever(),
    }

