"""Shapes of the moving, clickable and lit parts of the cab. cab_parts.py says where they are and how they move."""

import math

from ..bb26000.cab_controls import dome, lens, lit_square, pass_button, pass_face, ribbon, square
from ..shared.facets import FacetMesh
from ..z27500.cab_controls import emergency
from ..z27500.cab_shapes import at_height, cap, collar, disc, knob, plate, pointer, sphere, stack
from ..z27500.detail_shapes import chamfered_box, spindle, swept, tube
from .cab_frame import *
from .cab_prints import DIALS


def along(panel, mesh):
    """From the axes of a panel (u, v, w), for a part whose origin is its own axis."""
    return mesh.mapped(lambda point: PANELS[panel].direction(*point))


def on(panel, mesh):
    return mesh.mapped(lambda point: PANELS[panel].place(*point))


def wheel():
    """Traction wheel: a thick black ring that goes round its housing, held by two arms below."""
    mesh, count, sides = FacetMesh(), 72, 16
    path = [(WHEEL_RADIUS * math.cos(math.tau * k / count), WHEEL_RADIUS * math.sin(math.tau * k / count), 0) for k in range(count)]
    rings = [[(x + 15 * math.cos(t) * x / WHEEL_RADIUS, y + 15 * math.cos(t) * y / WHEEL_RADIUS, 15 * math.sin(t)) for t in (math.tau * k / sides for k in range(sides))] for x, y, _ in path]
    faces = []
    for low, high in zip(rings, rings[1:] + rings[:1]):
        for k in range(sides):
            j = (k + 1) % sides
            faces += [[low[k], low[j], high[j]], [low[k], high[j], high[k]]]
    mesh.closed("gloss_plastic", faces)
    for angle in (205, 335):
        c, s = math.cos(math.radians(angle)), math.sin(math.radians(angle))
        swept(mesh, "gloss_plastic", [(WHEEL_RADIUS * c, WHEEL_RADIUS * s, 0), (213 * c, 213 * s, -28), (197 * c, 197 * s, -60), (150 * c, 150 * s, -74)], [11, 11, 10, 9], 14)
    # Joint of the covering, worn by the hand.
    spindle(mesh, "chrome", (WHEEL_RADIUS - 2, -14, 0), (WHEEL_RADIUS - 2, 14, 0), [(0, 15.7), (4, 15.9), (24, 15.9), (28, 15.7)], 24)
    return along("console", mesh)


def brake():
    """Driver's brake valve: a thick black grip on a flat steel shank."""
    mesh = FacetMesh()
    mesh.box("brushed_steel", (-13, 13), (-6, 6), (-6, 62))
    profile = [(44, 0), (44, 19), (52, 22), (90, 24), (130, 26.5), (158, 27), (174, 24), (184, 16), (188, 6), (188, 0)]
    mesh.turned("gloss_plastic", "z", (0, 0, 0), profile, 36)
    return mesh


def ball_lever(height, ball=16, stem=7, boot=None):
    """Lever with a black ball, in its rubber boot."""
    mesh = FacetMesh()
    if boot:
        # Its foot stays on the desk: see on_table() in cab_desk.py.
        mesh.turned(boot, "z", (0, 0, 0), [(-2, 0), (-2, 26.7), (6, 26.1), (13, 23.4), (26, 23.6), (54, 20), (58, 12), (58, 0)], 32)
    mesh.turned("black_steel", "z", (0, 0, 0), [(0, 0), (0, stem), (height - ball, stem * 0.8), (height - ball, 0)], 16)
    sphere(mesh, "gloss_plastic", (0, 0, height), ball, 28, 14)
    return mesh


def horn():
    """Thin bright lever with a black grip."""
    mesh = FacetMesh()
    mesh.turned("chrome", "z", (0, 0, 0), [(0, 0), (0, 7), (6, 5), (96, 4.5), (96, 0)], 16)
    mesh.turned("gloss_plastic", "z", (0, 0, 0), [(90, 0), (90, 11), (98, 13), (150, 15), (168, 14), (176, 9), (178, 0)], 28)
    return mesh


def key_knob(mark):
    """Chromed rotary switch with a short pale bar."""
    mesh = FacetMesh()
    mesh.turned("chrome", "z", (0, 0, 0), [(0, 0), (0, 21), (5, 21), (8, 18), (12, 17), (12, 0)], 32)
    mesh.box("gloss_plastic", (-5.5, 5.5), (-17, 17), (11, 27), without=("bottom",))
    mesh.box(mark, (-2, 2), (-16, -3), (27, 27.5), without=("bottom",))
    return mesh


def tumbler(up=True):
    """Grey tumbler of the switch box, in the axes of its panel."""
    mesh = FacetMesh()
    outline = [(-9, 0), (9, 0), (8, 6), (3, 9), (14, 22), (11, 25), (-5, 11), (-8, 7)]
    mesh.prism("switch_plastic", "x", outline if up else [(-v, w) for v, w in outline], (-6.5, 6.5))
    return mesh


def wiper_knob():
    """Black knob with a pale top and its mark."""
    mesh = FacetMesh()
    collar(mesh, "gloss_plastic", 0, 0, [(0, 29), (6, 29), (9, 27), (20, 25), (22, 23)], 32)
    disc(mesh, "switch_plastic", 0, 0, 22, 23, 32)
    mesh.box("joint_shadow", (-1.6, 1.6), (4, 22), (22, 22.6), without=("bottom",))
    return mesh


def hand_wheel(radius, height, material="gloss_plastic", lobes=8):
    """Lobed knob of an air cock."""
    mesh = FacetMesh()
    ring = lambda share, w: [(radius * share * (1 + 0.07 * math.cos(lobes * a)) * math.cos(a), radius * share * (1 + 0.07 * math.cos(lobes * a)) * math.sin(a), w) for a in (math.tau * k / 48 for k in range(48))]
    rings = [ring(0.6, 0), ring(0.64, height * 0.4), ring(0.96, height * 0.46), ring(1, height * 0.6), ring(0.97, height * 0.9), ring(0.88, height)]
    stack(mesh, material, rings)
    mesh.polygon(material, rings[-1])
    collar(mesh, "satin_plastic", 0, 0, [(height, radius * 0.5), (height + 1.5, radius * 0.48)], 24)
    disc(mesh, "satin_plastic", 0, 0, height + 1.5, radius * 0.48, 24)
    return mesh


def round_knob(material, radius):
    mesh = FacetMesh()
    collar(mesh, material, 0, 0, [(0, radius), (14, radius), (16, radius - 0.6), (17, radius - 2)], 36)
    disc(mesh, material, 0, 0, 17, radius - 2, 36)
    mesh.box("joint_shadow", (-1.2, 1.2), (2, radius - 3), (17, 17.5), without=("bottom",))
    return mesh


def linked_tumblers():
    """The two tumblers of the front lights, joined by a bar."""
    mesh = FacetMesh()
    for side in (-1, 1):
        mesh.add(tumbler().moved(side * SWITCH_STEP / 2, 0))
    spindle(mesh, "switch_plastic", (-SWITCH_STEP / 2, 12, 22), (SWITCH_STEP / 2, 12, 22), [(0, 4), (SWITCH_STEP, 4)], 14)
    return mesh


def kvb_cap(name):
    """Square button with its name. The print goes along with it."""
    mesh = FacetMesh()
    mesh.box("kvb_cap", (-7.6, 7.6), (-7.6, 7.6), (-6.4, -0.1), without=("bottom",))
    mesh.polygon("cab_prints", at_height([(-7, -7), (7, -7), (7, 7), (-7, 7)], 0))
    return mesh


def drum():
    """Wheel with ten flat sides, each with its digit."""
    mesh, reach = FacetMesh(), DRUM_RADIUS / math.cos(math.radians(18))
    corner = lambda k, u: (u, -reach * math.sin(math.radians(36 * k - 18)), reach * math.cos(math.radians(36 * k - 18)))
    for k in range(10):
        mesh.polygon("cab_prints", [corner(k + 1, -4.5), corner(k + 1, 4.5), corner(k, 4.5), corner(k, -4.5)])
    for u in (-4.5, 4.5):
        ring = [corner(k, u) for k in range(10)]
        mesh.polygon("module_black", ring if u < 0 else ring[::-1])
    return mesh


def clock_hand(length, tail, width, angle, material="needle_white", hub=0):
    return along("speed", pointer(material, length, tail, width, width * 0.6, angle, hub))


def toggle():
    """Small bright lever of a switch."""
    mesh = FacetMesh()
    mesh.turned("chrome", "z", (0, 0, 0), [(0, 0), (0, 3.4), (22, 4.2), (27, 2.6), (27, 0)], 18)
    return mesh


def bow():
    """Grey bow of an isolating switch, held by two fingers."""
    mesh = FacetMesh()
    tube(mesh, "switch_plastic", [(-14, 0, 0), (-14, 2, 24), (14, 2, 24), (14, 0, 0)], 3.6, 12, 4)
    return mesh


def set_speed_lever():
    """Steel hub, and a brown arm that ends in a ball."""
    mesh = FacetMesh()
    mesh.turned("brushed_steel", "z", (0, 0, 0), [(8, 0), (8, 27), (14, 26), (52, 25), (56, 21), (56, 0)], 32)
    spindle(mesh, "gate_brown", (-20, 8, 42), (-112, 48, 44), [(0, 9), (100, 8)], 18)
    sphere(mesh, "gloss_plastic", (-118, 51, 44), 19, 28, 14)
    return mesh


def set_speed_index():
    """White mark at the foot of the hub, over the scale of the plate. At rest it shows the brake end."""
    mesh, angle = FacetMesh(), math.radians(118)
    # From the axes of the plate, seen from the seat, to those of the locomotive.
    place = lambda across, out: (-(out * math.sin(angle) + across * math.cos(angle)), -(out * math.cos(angle) - across * math.sin(angle)))
    mesh.prism("needle_white", "z", [place(-2.4, 22), place(2.4, 22), place(1, 37), place(-1, 37)], (3.4, 6.4))
    return mesh


def isolating_switch(is_double=False):
    mesh = FacetMesh()
    for shift in (-9, 9) if is_double else (0,):
        mesh.box("module_black", (shift - 3.4, shift + 3.4), (-7, 7), (0, 15), without=("bottom",))
    if is_double:
        mesh.box("module_black", (-9, 9), (-3, 3), (11, 14.5))
    return mesh


def box_handle():
    """Grey handle on the right of the switch box."""
    mesh = FacetMesh()
    collar(mesh, "switch_plastic", 0, 0, [(0, 20.6), (10, 20), (16, 17)], 28)
    disc(mesh, "switch_plastic", 0, 0, 16, 17, 28)
    swept(mesh, "switch_plastic", [(0, 6, 20), (2, -18, 26), (6, -54, 24)], [8, 9, 7], 16)
    return mesh


def radio_alarm():
    """Red button of the radio alarm, with its yellow lead seal."""
    mesh = FacetMesh()
    collar(mesh, "cap_red", 0, 0, [(4, 13.4), (12, 15), (16, 18), (24, 18), (28, 14)], 28)
    disc(mesh, "cap_red", 0, 0, 28, 14, 28)
    tube(mesh, "cap_yellow", [(16, -4, 14), (28, -10, 12), (36, -6, 8), (30, -2, 6), (22, -8, 8)], 1.4, 6, 4)
    return mesh


def handset():
    """Telephone of the radio. Its origin is in the middle of its back."""
    mesh = FacetMesh()
    for low, high, depth in ((-84, -38.5, 46), (42.5, 84, 46), (-37.5, 41.5, 34)):
        mesh.box("handset_blue", (-21, 21), (low, high), (8.5, depth))
    plate(mesh, "switch_plastic", 30, 58, 2, 34, 35, 0, 2, 1)
    return mesh


def heating_knob():
    """Of the grey box: it faces the seat."""
    mesh = FacetMesh()
    spindle(mesh, "gloss_plastic", (0, 0, 0), (0, 32, 0), [(0, 20), (8, 17), (30, 15), (32, 12)], 24)
    mesh.box("needle_white", (-1, 1), (31.6, 32.4), (3, 11))
    return mesh


def heating_handle():
    mesh = FacetMesh()
    spindle(mesh, "gloss_plastic", (0, 0, 0), (0, 88, -10), [(0, 12), (30, 15), (34, 21), (84, 20), (88, 14)], 22)
    return mesh


def chrome_button():
    """Bright push button of the front edge."""
    mesh = FacetMesh()
    spindle(mesh, "chrome", (0, 0, 0), (0, 16, 0), [(0, 13.4), (12, 13.4), (15, 12), (16, 9)], 24)
    return mesh


def unlit(width, height):
    """Lamp of the signal box that the game does not know yet: a finish without light, or it would never go out."""
    mesh = FacetMesh()
    mesh.polygon("signal_unlit", at_height([(-width / 2, -height / 2), (width / 2, -height / 2), (width / 2, height / 2), (-width / 2, height / 2)], 0))
    return mesh


def controls():
    """Mesh of every part of cab_parts.PARTS, by name of node."""

    def needle(name, dial, material="needle_white", share=0.74):
        radius = GAUGES[name][2] - 8
        return along("gauges", pointer(material, radius * share, radius * 0.26, max(2, radius * 0.06), 1, DIALS[dial].zero_angle, radius * 0.1))

    speed = SPEED_DIAL[2] - 8
    return {
        "wheel_power": wheel(),
        "lever_brake": brake(),
        "lever_reverser": ball_lever(122, 17, 8, "gate_brown"),
        "button_emergency_brake": emergency(),
        "button_horn": horn(),
        "button_acknowledge": cap("cap_yellow", radius=17, height=20),
        "switch_pantograph": key_knob("button_yellow"),
        "switch_line_breaker": along("box", tumbler()),
        "switch_headlights": along("box", linked_tumblers()),
        "switch_cab_light": along("box", tumbler()),
        "switch_wipers": along("wing", wiper_knob()),
        "needle_main_reservoir": needle("main", "bar_10", "sticker_red", 0.72),
        "needle_brake_pipe": needle("main", "bar_10", share=0.82),
        "needle_equalising_reservoir": needle("pipe", "bar_10"),
        "needle_brake_cylinder": needle("cylinder", "bar_6"),
        "needle_speed": along("meters", pointer("needle_white", speed * 0.76, 0, 2.6, 1.2, DIALS["speed"].zero_angle, 5)),
        "bar_line_voltage": along("meters", ribbon("bar_red")),
        "bar_effort": along("meters", ribbon("bar_red")),
        "lamp_line_breaker": along("gauges", lit_square("signal_red", "DJ", 15, 13, 4)),
        "lamp_emergency_brake": along("gauges", lit_square("signal_red", "URG", 17, 13, 4)),
        "lamp_doors": along("gauges", lit_square("signal_amber", "P", 13, 13, 4)),
        "lamp_wheel_slide": along("gauges", lit_square("signal_amber", "-II-", 18, 13, 4)),
        "screen_kvb": along("gauges", square("screen_off", 79, 17)),
        "lamp_signal": along("gauges", lens("lamp_kvb_signal", 10.8, 6)),
        "lamp_kvb_speed": along("gauges", dome("lamp_kvb_clear")),
        "lamp_kvb_brake": along("gauges", dome("lamp_kvb_clear")),
        "lamp_kvb_ground": along("gauges", dome("lamp_kvb_amber")),
        "lamp_kvb_train": along("gauges", dome("lamp_kvb_red")),
        "button_kvb_pass": along("gauges", pass_button()),
        "lamp_kvb_pass": along("gauges", pass_face()),
        # Those that the game does not know yet.
        "lever_direct_brake": ball_lever(108, 9, 6),
        "lever_set_speed": set_speed_lever(),
        "index_set_speed": set_speed_index(),
        "button_quick_fill": cap("button_green", radius=17, height=14),
        "button_fep_reset": cap("button_green", radius=15, height=20),
        "button_lamp_test": cap("gate_brown", radius=14, height=12),
        "button_brake_release": cap("gloss_plastic", radius=18, height=18),
        "button_sanding": chrome_button(),
        "button_sanding_off": chrome_button(),
        "button_washer": along("wing", cap("gloss_plastic", radius=11, height=9)),
        "button_radio_alarm": along("screen", radio_alarm()),
        "lamp_overcharge": lens("lamp_overcharge_lens", 16, 7),
        "switch_overcharge": toggle(),
        "switch_fep_isolation": bow(),
        "switch_right_key": key_knob("needle_white"),
        "handle_switch_box": along("box", box_handle()),
        "knob_desk_light": along("wing", round_knob("switch_plastic", 19)),
        "knob_defrost": along("wing", hand_wheel(33, 30)),
        "switch_isolation_1": along("switches", isolating_switch()),
        "switch_isolation_2": along("switches", isolating_switch(True)),
        "switch_isolation_3": along("switches", isolating_switch()),
        "knob_right_wing": along("switches", round_knob("gloss_plastic", 18)),
        "knob_train_heating": along("switches", hand_wheel(25, 24, "switch_plastic")),
        "knob_cab_heating": heating_knob(),
        "handle_cab_heating": heating_handle(),
        "handset_radio": along("switches", handset()),
        "switch_kvb_class": along("gauges", knob(8, 11)),
        "screen_speed": along("speed", square("screen_off", 94, 36)),
        "needle_clock_hours": clock_hand(13, 4, 1.8, CLOCK_ANGLES["hours"]),
        "needle_clock_minutes": clock_hand(20, 4, 1.3, CLOCK_ANGLES["minutes"]),
        "needle_clock_seconds": clock_hand(23, 6, 0.7, CLOCK_ANGLES["seconds"], "sticker_red", 2),
        "needle_brake_cylinder_2": needle("cylinder", "bar_6", "sticker_red", 0.66),
        "bar_current_motor_2": along("meters", ribbon("bar_red")),
        "bar_current_field_1": along("meters", ribbon("bar_red")),
        "bar_current_field_2": along("meters", ribbon("bar_red")),
        "lamp_ventilation": along("gauges", unlit(13, 13)),
        "lamp_brake_applied": along("gauges", lit_square("signal_red", "(O)", 20, 13, 4)),
        "lamp_sanding": along("gauges", lit_square("signal_amber", "SA", 13, 13, 4)),
        "lamp_fep": along("gauges", lit_square("signal_amber", "FEP", 18, 13, 4)),
        **{f"button_kvb_{name.lower()}": along("gauges", kvb_cap(name)) for name in KVB_BUTTONS if name != "FC"},
        **{f"kvb_wheel_{name}": along("gauges", drum()) for name in DRUMS},
        **{node: along("box", tumbler((index * 3 + row) % 4 != 1)) for node, index, row in TUMBLERS},
    }
