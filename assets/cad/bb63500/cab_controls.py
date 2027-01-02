"""Shapes of the moving, clickable and lit parts of the cab. cab_parts.py says where they are and how they move."""

import math

from ..shared.facets import FacetMesh
from ..z27500.cab_shapes import body, cap, collar, disc, knob, plate, pointer, sphere
from ..z27500.detail_shapes import spindle, tube
from .cab_frame import GAUGES, HUB, PANELS
from .cab_prints import DIALS

# Knobs and buttons on the front of the radio: finish, radius.
RADIO_KNOBS = {"button_radio_1": ("button_red", 8), "button_radio_2": ("button_green", 8), "button_radio_3": ("button_red", 14), "knob_radio_1": ("button_yellow", 11), "knob_radio_2": ("button_yellow", 11), "knob_radio_3": ("button_yellow", 11)}
DESK_BUTTONS = {"fuel_pump": "button_white", "start": "button_green", "stop": "button_red", "shunt": "button_white"}


def along(panel, mesh):
    """From the axes of a panel (u, v, w), for a part whose origin is its own axis."""
    return mesh.mapped(lambda point: PANELS[panel].direction(*point))


def on(panel, mesh):
    return mesh.mapped(lambda point: PANELS[panel].place(*point))


def ball_lever(side, length, lean, inner, outer, ball):
    """Polished lever on the shaft beside the desk: a ring around it, a tapered arm that leans outwards, a ball."""
    mesh = FacetMesh()
    x0, x1 = side * (inner - HUB[0]), side * (outer - HUB[0])
    low, high = sorted((x0, x1))
    mesh.turned("polished_steel", "x", (0, 0, 0), [(low, 0), (low, 58), (low + 3, 62), (high - 3, 62), (high, 58), (high, 0)], 36)
    middle, tip = (low + high) / 2, (low + high) / 2 + side * lean
    spindle(mesh, "polished_steel", (middle, 0, 46), (tip, 0, length), [(0, 17), (40, 15), (length * 0.5, 11), (length - 60, 9)], 18)
    sphere(mesh, "polished_steel", (tip + side * 2, 0, length), ball, 24, 12)
    return mesh


def brake_handle():
    """Removable handle of the H7A valve: a boss on the stem and a black grip, bent downwards."""
    mesh = FacetMesh()
    mesh.turned("polished_steel", "z", (0, 0, 0), [(0, 0), (0, 24), (34, 24), (38, 19), (52, 17), (54, 0)], 24)
    tube(mesh, "pipe_steel", [(0, 0, 18), (40, 18, 24), (82, 36, 16)], 13, 12, 6)
    spindle(mesh, "gloss_plastic", (78, 34, 17), (176, 78, 2), [(0, 13), (6, 16), (70, 18), (98, 17), (106, 10)], 18)
    return mesh


def tumbler(up=True):
    """Steel flap of a switch, in the axes of the table."""
    mesh = FacetMesh()
    outline = [(-9, 2), (9, 2), (15, 30), (13, 33), (-2, 12)] if up else [(-9, 2), (9, 2), (2, 12), (-13, 33), (-15, 30)]
    mesh.prism("polished_steel", "x", outline, (-9.5, 9.5))
    return mesh


def lens(material, radius=9):
    mesh = FacetMesh()
    collar(mesh, material, 0, 0, [(-2, radius), (3, radius), (6, radius * 0.86), (8, radius * 0.5)], 22)
    disc(mesh, material, 0, 0, 8, radius * 0.5, 22)
    return mesh


def push_button(material):
    mesh = FacetMesh()
    collar(mesh, material, 0, 0, [(-3, 11), (4, 11), (6, 9)], 24)
    disc(mesh, material, 0, 0, 6, 9, 24)
    return mesh


def turned(mesh, degrees):
    a, b = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
    return mesh.mapped(lambda p: (p[0] * a - p[1] * b, p[0] * b + p[1] * a, p[2]))


def radio_knob(name):
    """On the front of the radio, which faces the rear."""
    material, radius = RADIO_KNOBS[name]
    mesh = FacetMesh()
    spindle(mesh, material, (0, 0, 0), (0, 15, 0), [(0, radius), (12, radius), (15, radius - 2)], 20)
    if name.startswith("knob"):
        mesh.box("joint_shadow", (-1, 1), (15, 15.4), (2, radius - 2))
    return mesh


def square_shaft(side):
    """End of the general switch, turned with a key."""
    mesh = FacetMesh()
    spindle(mesh, "polished_steel", (0, 0, 0), (side * 30, 0, 0), [(0, 28), (26, 28), (30, 13)], 22)
    half = 9.5
    mesh.prism("polished_steel", "x", [(-half, -half), (half, -half), (half, half), (-half, half)], sorted((side * 30, side * 58)))
    return mesh


def recorder_key():
    mesh = FacetMesh()
    collar(mesh, "polished_steel", 0, 0, [(0, 15), (6, 15), (6, 6), (14, 5)], 20)
    plate(mesh, "polished_steel", 34, 12, 4, 14, 20, 0, 0, 3)
    return mesh


def mushroom():
    mesh = FacetMesh()
    collar(mesh, "button_red", 0, 0, [(-4, 10), (10, 10), (12, 20), (17, 22), (23, 19), (27, 10)], 30)
    disc(mesh, "button_red", 0, 0, 27, 10, 30)
    return mesh


def horn_handle():
    """Grip that hangs from the cord of the horn."""
    mesh = FacetMesh()
    spindle(mesh, "braided_cord", (0, 0, 4), (0, 0, -70), [(0, 5), (74, 5)], 10)
    spindle(mesh, "gloss_plastic", (0, 0, -62), (0, 0, -150), [(0, 6), (6, 12), (20, 15), (60, 17), (80, 14), (88, 5)], 20)
    return mesh


def short_needle():
    """Needle of the ammeter: only its tip shows, its axis is under the case."""
    mesh = FacetMesh()
    angle = math.radians(DIALS["ammeter"].zero_angle)
    turn = lambda a, r: (r * math.sin(angle) + a * math.cos(angle), r * math.cos(angle) - a * math.sin(angle))
    mesh.prism("needle_black", "z", [turn(-1.2, 45), turn(1.2, 45), turn(0.5, 79), turn(-0.5, 79)], (0, 1.2))
    return mesh


def wheel_knob():
    """Small yellow hand wheel of an air cock. It turns around the axis of the locomotive."""
    mesh = FacetMesh()
    mesh.turned("button_yellow", "y", (0, 0, 0), [(0, 0), (0, 9), (16, 9), (16, 0)], 14)
    ring = [(30 * math.cos(math.tau * k / 24), 11, 30 * math.sin(math.tau * k / 24)) for k in range(25)]
    tube(mesh, "button_yellow", ring, 5, 8, 1)
    for k in range(5):
        angle = math.tau * k / 5
        spindle(mesh, "button_yellow", (6 * math.cos(angle), 11, 6 * math.sin(angle)), (28 * math.cos(angle), 11, 28 * math.sin(angle)), [(0, 4), (22, 3.4)], 7)
    return mesh


def gauge_needle(name, dial, material="needle_white", share=0.72, tail=12):
    radius = GAUGES[name][2] - 8
    return along("dials", pointer(material, radius * share, tail, max(2, radius * 0.06), 1, DIALS[dial].zero_angle, radius * 0.11))


def controls():
    """Mesh of every part of cab_parts.PARTS, by name of node."""
    (near, far) = HUB
    half = (near + far) / 2
    result = {
        "lever_brake": brake_handle(),
        "button_emergency_brake": along("table", mushroom()),
        "button_horn": horn_handle(),
        "switch_wipers": wheel_knob(),
        "needle_main_reservoir": gauge_needle("main", "bar_10", "sticker_red", 0.74),
        "needle_brake_pipe": gauge_needle("main", "bar_10", share=0.8),
        "needle_equalising_reservoir": gauge_needle("equalising", "bar_10"),
        "needle_brake_cylinder": gauge_needle("cylinder", "bar_6"),
        "needle_engine_speed": gauge_needle("engine", "engine", "needle_black", 0.8),
        "needle_charge": gauge_needle("charge", "charge"),
        "needle_traction": along("dials", short_needle()),
        "needle_speed": along("recorder", pointer("needle_white", 62, 16, 5, 1.6, DIALS["speed"].zero_angle, 8)),
        "lamp_wheel_slide": along("table", lens("lens_amber")),
        "lamp_wheel_slide_right": along("table", lens("lens_amber")),
        "lamp_signal": along("table", lens("lens_amber")),
        "lamp_emergency_brake": along("table", lens("lens_red")),
        "lamp_diesel_fault": along("table", lens("lens_white")),
        "switch_fan": along("dials", turned(knob(20, 24), 20)),
        "switch_lighting": along("dials", turned(knob(20, 24), -40)),
        "button_desk_lamp": along("dials", push_button("chrome")),
        "switch_recorder": along("recorder", recorder_key()),
        "needle_clock_hours": along("recorder", pointer("needle_white", 7.5, 2, 1.5, 0.5, 0, 2.6)),
        "needle_clock_minutes": along("recorder", pointer("needle_white", 12.5, 2, 1.0, 0.5, 0, 2.2)),
        **{node: radio_knob(node) for node in RADIO_KNOBS},
    }
    for side, name in ((1, "left"), (-1, "right")):
        result[f"lever_power_{name}"] = ball_lever(side, 300, 52, half + 3, far, 25)
        result[f"lever_reverser_{name}"] = ball_lever(side, 285, 14, near, half - 3, 25)
        result[f"button_acknowledge_{name}"] = along("table", cap("gloss_plastic", radius=15, height=10))
        result[f"switch_headlights_{name}"] = along("table", tumbler())
        for switch in ("cab_light", "tail_lights", "desk_light"):
            result[f"switch_{switch}_{name}"] = along("table", tumbler())
        for button, material in DESK_BUTTONS.items():
            result[f"button_{button}_{name}"] = along("table", push_button(material))
        result[f"lamp_shunt_{name}"] = along("table", lens("lens_clear"))
        result[f"switch_general_{name}"] = square_shaft(side)
    return result


__all__ = ["along", "body", "controls", "on"]
