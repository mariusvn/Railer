"""Shapes of the moving, clickable and lit parts of the cab. cab_parts.py says where they are and how they move."""

import math

from shapely.affinity import translate
from shapely.geometry import LineString, Point, Polygon

from ..bb26000.cab_controls import dome, lens, pass_button, pass_face, square
from ..bb26000.markings import words
from ..bb26000.sheets import Sheet, polygons_of
from ..shared.facets import FacetMesh
from ..z27500.cab_shapes import cap, collar, disc, pointer, sphere
from ..z27500.detail_shapes import rod, spindle, tube
from .cab_frame import DRUM_RADIUS, DRUM_SIDE, DRUM_WIDTH, FLOOR, GAUGES, KVB_DRUMS, PANELS, WHEEL_RADIUS
from .cab_prints import DIALS, MOVING


# Tumblers of the strip, by node: (column, row). Names as on the desk of CC 6558; the two blank places of the upper row are closed.
FLAPS = {
    "switch_line_breaker": (0, 0), "switch_line_breaker_close": (1, 0), "switch_compressor_auto": (2, 0), "switch_compressor_direct": (3, 0), "switch_heating": (5, 0), "switch_heated_windscreen": (6, 0), "switch_series_start": (7, 0),
    "switch_gauge_light": (0, 1), "switch_cab_light": (1, 1), "switch_desk_light": (2, 1), "switch_front_lamp_left": (3, 1), "switch_front_lamp_right": (4, 1), "button_vigilance_alarm_off": (7, 1), "button_vigilance_test": (8, 1),
}  # fmt: skip
KVB_NODES = {"VAL": "button_kvb_validate", "MV": "button_kvb_mv", "TEST": "button_kvb_test", "SF": "button_kvb_sf"}


def along(panel, mesh):
    """From the axes of a panel (u, v, w), for a part whose origin is its own axis."""
    return mesh.mapped(lambda point: PANELS[panel].direction(*point))


def on(panel, mesh):
    return mesh.mapped(lambda point: PANELS[panel].place(*point))


def wheel():
    """Traction wheel: a thick black ring, carried by two arms hidden under the lid, with its green index on the scale."""
    mesh = FacetMesh()
    ring = [(WHEEL_RADIUS * math.sin(math.tau * k / 80), -WHEEL_RADIUS * math.cos(math.tau * k / 80), 0) for k in range(81)]
    faces, sides = [], 20
    rings = []
    for x, y, _ in ring[:-1]:
        out = (x / WHEEL_RADIUS, y / WHEEL_RADIUS)
        rings.append([(x + 14.5 * math.cos(t) * out[0], y + 14.5 * math.cos(t) * out[1], 14.5 * math.sin(t)) for t in (math.tau * k / sides for k in range(sides))])
    for index, low in enumerate(rings):
        high = rings[(index + 1) % len(rings)]
        for k in range(sides):
            j = (k + 1) % sides
            faces += [[low[k], low[j], high[j]], [low[k], high[j], high[k]]]
    mesh.closed("gloss_plastic", faces)
    for turn in (math.radians(118), math.radians(-118)):
        rod(mesh, "gloss_plastic", (120 * math.sin(turn), -120 * math.cos(turn), -2), ((WHEEL_RADIUS - 6) * math.sin(turn), -(WHEEL_RADIUS - 6) * math.cos(turn), -2), 10, 16)
    # Brown collar that marks the middle, and the index.
    tube(mesh, "ashtray_steel", [(WHEEL_RADIUS * math.sin(a), -WHEEL_RADIUS * math.cos(a), 0) for a in (-0.035, 0, 0.035)], 16.2, 18, 1)
    mesh.prism("index_green", "z", [(-9, -150), (0, -168), (9, -150)], (5.4, 7))
    return along("console", mesh)


def side_lever():
    """Short rod with a black ball, out of the left of the console: the reverser."""
    mesh = FacetMesh()
    rod(mesh, "polished_steel", (-150, 0, 0), (-202, -6, 0), 6, 16)
    spindle(mesh, "gloss_plastic", (-196, -5, 0), (-240, -10, 0), [(0, 7), (6, 11), (28, 13), (40, 10), (44, 4)], 28)
    return along("console", mesh)


def shunt_lever():
    """Bent rod with a tall black grip, out of the right of the console."""
    mesh = FacetMesh()
    tube(mesh, "polished_steel", [(150, 0, 0), (235, 6, -2), (276, 12, 4), (288, 22, 30), (296, 40, 62)], 6.5, 16, 4)
    spindle(mesh, "gloss_plastic", (294, 36, 56), (308, 68, 112), [(0, 8), (10, 12), (40, 15), (56, 14), (64, 6)], 28)
    return along("console", mesh)


def brake():
    """Small lever of the driver's brake. It turns on a ball, in a collar that belongs to the desk."""
    mesh = FacetMesh()
    mesh.turned("gloss_plastic", "z", (0, 0, 0), [(-2, 0), (-2, 15), (4, 14.5), (9, 12), (13, 8), (20, 6), (60, 5), (66, 7), (74, 10), (84, 11), (92, 9), (97, 4), (97, 0)], 28)
    return mesh


def tall_lever(height, grip):
    """Steel blade and a long black grip."""
    mesh = FacetMesh()
    mesh.box("polished_steel", (-10, 10), (-5, 5), (-30, height - 90))
    profile = [(height - 96, 0), (height - 96, grip * 0.6), (height - 84, grip * 0.82), (height - 30, grip), (height - 10, grip * 0.9), (height, grip * 0.45), (height, 0)]
    mesh.turned("gloss_plastic", "z", (0, 0, 0), profile, 28)
    return mesh


def mushroom():
    """Red head of the emergency valve on its steel stem."""
    mesh = FacetMesh()
    mesh.turned("polished_steel", "z", (0, 0, 0), [(-12, 0), (-12, 15), (4, 15), (6, 11), (34, 11), (34, 0)], 28)
    mesh.turned("button_red", "z", (0, 0, 0), [(30, 0), (30, 14), (33, 34), (38, 42), (43, 43), (49, 39), (54, 27), (56, 12), (56, 0)], 48)
    disc(mesh, "button_white", 0, 0, 56.3, 10, 28)
    return mesh


def horn_lever():
    mesh = FacetMesh()
    mesh.turned("polished_steel", "z", (0, 0, 0), [(-20, 0), (-20, 6.5), (72, 5.5), (72, 0)], 28)
    mesh.turned("gloss_plastic", "z", (0, 0, 0), [(66, 0), (66, 9), (76, 14), (110, 18), (134, 18), (142, 14), (146, 6), (146, 0)], 28)
    return mesh


def pantograph_handle():
    """Removable steel handle with its black ball."""
    mesh = FacetMesh()
    mesh.turned("polished_steel", "z", (0, 0, 0), [(0, 0), (0, 19), (34, 19), (38, 15), (62, 15), (62, 9), (40, 8), (40, 0)], 28)
    spindle(mesh, "polished_steel", (0, 0, 46), (0, -100, 52), [(10, 9), (96, 6.5)], 28)
    sphere(mesh, "gloss_plastic", (0, -112, 53), 19, 32, 16)
    return mesh


def milled_knob(radius=21, height=26):
    """Black rheostat knob with flutes and a flat disc on its top."""
    mesh = FacetMesh()
    count = 40
    ring = lambda r, z, depth=0: [((r - depth * (k % 4 == 0)) * math.cos(math.tau * k / count), (r - depth * (k % 4 == 0)) * math.sin(math.tau * k / count), z) for k in range(count)]
    rings = [ring(radius * 1.3, 0), ring(radius * 1.25, 5), ring(radius, 7, 2.4), ring(radius, height - 3, 2.4), ring(radius - 3, height, 1)]
    for low, high in zip(rings, rings[1:]):
        for k in range(count):
            j = (k + 1) % count
            mesh.patch("gloss_plastic", [low[k], low[j], high[j], high[k]])
    mesh.polygon("gloss_plastic", rings[-1])
    collar(mesh, "satin_plastic", 0, 0, [(height + 0.1, radius * 0.66), (height + 1.4, radius * 0.6)], 28)
    disc(mesh, "satin_plastic", 0, 0, height + 1.4, radius * 0.6, 28)
    mesh.box("needle_white", (-0.9, 0.9), (radius * 0.3, radius * 0.58), (height + 1.4, height + 1.8), without=("bottom",))
    return mesh


def tumbler(columns=(0,)):
    """Steel flap of a switch, down when it is off. Two flaps are joined by a white bar."""
    mesh = FacetMesh()
    for u in columns:
        mesh.prism("polished_steel", "x", [(-7, 0), (7, 0), (4, 9), (-17, 18), (-19, 14)], (u - 5, u + 5))
    if len(columns) > 1:
        spindle(mesh, "button_white", (columns[0] + 4, -17, 16), (columns[1] - 4, -17, 16), [(0, 5), (columns[1] - columns[0] - 8, 5)], 28)
    return mesh


def figure(mesh, material, shape, w=0):
    """Flat outline that faces the driver."""
    for polygon in polygons_of(shape):
        Sheet(material, polygon).build(mesh, lambda a, b: (a, b, w))
    return mesh


def written(text, height, weight=0.0, x=0, y=0):
    shape, width = words(text, height, weight)
    return translate(shape, x - width / 2, y - height / 2)


def signs():
    """The twelve signs of the lamp box, as on the drawing of the maker: node, (finish, outline). Millimetres from the middle of a cell.
    Only those that the game drives light up."""
    line = lambda *points, thick=1.0: LineString(points).buffer(thick, cap_style="flat", join_style="mitre")
    breaker = line((0.6, 8), (0.6, 2.2)).union(Point(0.6, 2.4).buffer(1.3, 4)).union(line((0.6, -4.4), (0.6, -10))).union(Point(0.6, -4.5).buffer(1.3, 4)).union(line((0.6, -4.5), (5, 0.4)))
    zigzag = line((-5.6, 8.6), (-5.6, 4.5), (-9, 3.5), (-1.8, 1.3), (-9, -1.1), (-1.8, -3.2), (-9, -5.3), (-2.4, -7.4), (1.8, -7.4), thick=0.5)
    rheostat = zigzag.union(line((1.9, 8.8), (1.9, -10), thick=0.45)).union(Point(1.9, -7.4).buffer(1.8, cap_style="square")).union(written("0", 6.7, 0.03, 7.4, -5.6))
    turns = [(k / 40, -0.1 + 2.1 * math.tau * (1 - k / 40)) for k in range(41)]
    spiral = LineString([(-2.2 + (0.5 + 7 * t) * math.cos(a), 0.6 + (0.5 + 7 * t) * math.sin(a)) for t, a in turns]).buffer(0.5, 2, cap_style="flat").union(Polygon([(3.6, 0.4), (7, 0.4), (5.3, -2.6)]))
    battery = line((-3.2, 8.6), (-3.2, -7), thick=0.25).union(line((1, 5.6), (1, -4.4), thick=1.25)).union(line((-8, 0.3), (-3.2, 0.3), thick=0.25)).union(line((2, 0.5), (5.3, 0.5), thick=0.25))
    text = lambda word: written(word, 7, 0.02)
    return {
        "lamp_line_breaker": ("sign_red", breaker), "lamp_rheostat_zero": ("sign_violet", rheostat), "lamp_wheel_slide": ("sign_red", spiral), "lamp_cb": ("sign_dark", text("CB")),
        "lamp_oil_pump_1": ("sign_red", text("PH1")), "lamp_oil_pump_3": ("sign_amber", text("PH3")), "lamp_oil_pump_5": ("sign_amber", text("PH5")), "lamp_fep": ("sign_amber", text("FEP")),
        "lamp_oil_pump_2": ("sign_red", text("PH2")), "lamp_oil_pump_4": ("sign_amber", text("PH4")), "lamp_oil_pump_6": ("sign_amber", text("PH6")), "lamp_battery": ("sign_dark", battery),
    }  # fmt: skip


def printed_face(mesh, name):
    """Printed side of a part, in the axes of this part: its origin is in the middle of the print."""
    item = next(item for item in MOVING if item.name == name)
    mesh.polygon("cab_prints", [(a, b, 0) for a, b in item.outline_points()])
    return mesh


def kvb_button(name):
    mesh = FacetMesh()
    mesh.box("kvb_cap", (-7.6, 7.6), (-7.6, 7.6), (-7.4, -0.1), without=("bottom",))
    return along("gauges", printed_face(mesh, f"kvb_{name.lower()}"))


def drum():
    """Wheel with ten flat sides, one for each digit. Its origin is on its axis."""
    mesh = FacetMesh()
    half, side = DRUM_WIDTH / 2, DRUM_SIDE / 2
    for k in range(10):
        turn = math.tau * k / 10
        edge = lambda u, t: (u, DRUM_RADIUS * math.sin(turn) + t * math.cos(turn), DRUM_RADIUS * math.cos(turn) - t * math.sin(turn))
        mesh.polygon("cab_prints", [edge(-half, -side), edge(half, -side), edge(half, side), edge(-half, side)])
        for u in (-half, half):
            points = [(u, 0, 0), edge(u, -side), edge(u, side)]
            mesh.polygon("satin_plastic", points if u > 0 else points[::-1])
    return along("gauges", mesh)


def small_knob(material="gloss_plastic", radius=6, height=12):
    """Round knob with a white line on its top."""
    mesh = cap(material, radius=radius, height=height)
    mesh.box("needle_white" if material != "button_white" else "deep_shadow", (-0.6, 0.6), (radius * 0.15, radius * 0.92), (height - 1, height + 0.3), without=("bottom",))
    return mesh


def capped(paint, radius, height, text="", ink="deep_shadow", size=7):
    """Round button with an engraved letter."""
    mesh = cap(paint, radius=radius, height=height)
    return figure(mesh, ink, written(text, size, 0.02), height + 0.15) if text else mesh


def clock_hand(length, width):
    """Thin, since the needle of the speed goes over the clock."""
    mesh = FacetMesh()
    mesh.prism("needle_white", "z", [(width / 2, -3), (width / 2, length - 2), (0, length), (-width / 2, length - 2), (-width / 2, -3)], (0, 0.5))
    collar(mesh, "needle_white", 0, 0, [(-0.2, 2.2), (0.7, 2.2)], 16)
    disc(mesh, "needle_white", 0, 0, 0.7, 2.2, 16)
    return along("speed", mesh)


def bar_switch():
    """Black round switch with a white bar."""
    mesh = FacetMesh()
    collar(mesh, "gloss_plastic", 0, 0, [(0, 18), (8, 17.4), (9, 16)], 30)
    disc(mesh, "gloss_plastic", 0, 0, 9, 16, 30)
    mesh.box("button_white", (-12, 12), (-3, 3), (8.6, 17), without=("bottom",))
    return along("desk", mesh)


def valve_handle():
    """Grey socket of the brake valve, with its removable handle: a steel rod and a ball."""
    mesh = FacetMesh()
    collar(mesh, "ashtray_steel", 0, 0, [(0, 19), (10, 17), (30, 15), (30, 10), (14, 9)], 28)
    disc(mesh, "deep_shadow", 0, 0, 14, 9, 20)
    rod(mesh, "polished_steel", (10, 0, 22), (52, 0, 30), 4, 16)
    sphere(mesh, "polished_steel", (58, 0, 31), 9, 24, 12)
    return along("desk", mesh)


def strip_key():
    """Round lock at the right end of the strip, with the slot of its key."""
    mesh = FacetMesh()
    collar(mesh, "gloss_plastic", 0, 0, [(0, 17), (12, 16), (14, 14), (14, 9), (8, 8.4)], 28)
    disc(mesh, "ashtray_steel", 0, 0, 8, 8.4, 24)
    mesh.box("deep_shadow", (-1.4, 1.4), (-6, 6), (8, 8.4), without=("bottom",))
    return along("switches", mesh)


def selector():
    """Black star knob of the wipers with a white line."""
    mesh = FacetMesh()
    ring = lambda r, z: [((r - (2.4 if k % 4 == 0 else 0)) * math.cos(math.tau * k / 28), (r - (2.4 if k % 4 == 0 else 0)) * math.sin(math.tau * k / 28), z) for k in range(28)]
    rings = [ring(17, 3), ring(16, 20), ring(13, 23)]
    for low, high in zip(rings, rings[1:]):
        for k in range(28):
            j = (k + 1) % 28
            mesh.patch("gloss_plastic", [low[k], low[j], high[j], high[k]])
    mesh.polygon("gloss_plastic", rings[-1])
    mesh.box("needle_white", (-0.8, 0.8), (4, 12), (22.9, 23.3), without=("bottom",))
    return along("radio", mesh)


def flow_valve():
    mesh = FacetMesh()
    collar(mesh, "gloss_plastic", 0, 0, [(0, 11), (10, 10.4), (11, 8)], 24)
    disc(mesh, "gloss_plastic", 0, 0, 11, 8, 24)
    collar(mesh, "brass", 0, 0, [(10.9, 5.4), (14, 5), (14, 2.4)], 6)
    disc(mesh, "deep_shadow", 0, 0, 13.6, 2.5, 6)
    mesh.box("needle_white", (-0.5, 0.5), (6.2, 9.6), (10.6, 11.3), without=("bottom",))
    return along("radio", mesh)


def vigilance_pedal():
    """From its hinge, on the platform."""
    mesh = FacetMesh()
    low = FLOOR + 90
    mesh.prism("gloss_plastic", "x", [(-172, 1700 - low), (-160, 1712 - low), (6, 6), (-6, -6)], (-86, 86))
    mesh.prism("polished_steel", "x", [(-14, 2), (-6, 12), (20, -14), (12, -22)], (-90, 90))
    return mesh


def floor_button():
    mesh = FacetMesh()
    spindle(mesh, "button_red", (0, 0, -2), (0, 0, 30), [(0, 26), (22, 26), (28, 22), (32, 12)], 28)
    return mesh


def bar():
    """Mark of an upright meter."""
    mesh = FacetMesh()
    mesh.box("needle_white", (-2.8, 2.8), (-1.6, 1.6), (0, 0.8), without=("bottom",))
    return mesh


def battery_mark():
    mesh = FacetMesh()
    mesh.prism("sticker_red", "z", [(-2, 3.5), (0, -3.5), (2, 3.5)], (0, 0.6))
    return mesh


def gauge_needle(name, dial, material="needle_white", share=0.8):
    radius = GAUGES[name][2] - 9
    return along("gauges", pointer(material, radius * share, 9, max(2.2, radius * 0.07), 1.1, DIALS[dial].zero_angle, 5))


def controls():
    """Mesh of every part of cab_parts.PARTS, by name of node."""
    return {
        "wheel_power": wheel(),
        "lever_reverser": side_lever(),
        "lever_shunt": shunt_lever(),
        "lever_brake": brake(),
        "lever_direct_brake": tall_lever(176, 19),
        "button_emergency_brake": mushroom(),
        "button_horn": horn_lever(),
        "button_acknowledge": cap("button_yellow", radius=14, height=12),
        "switch_pantograph": pantograph_handle(),
        **{node: along("switches", tumbler()) for node in FLAPS},
        "switch_headlights": along("switches", tumbler((-13.5, 13.5))),
        "switch_desk_key": strip_key(),
        "switch_wipers": flow_valve(),
        "switch_wiper_selection": selector(),
        "button_wipers": along("radio", capped("button_white", 15, 9, "EV")),
        "button_washer": along("radio", capped("button_green", 15, 9, "LV", "needle_white")),
        "switch_tail_light_left": along("radio", tumbler()),
        "switch_tail_light_right": along("radio", tumbler()),
        "switch_engine_room_light": along("radio", tumbler((-11, 11))),
        "switch_radio_mode": along("radio", small_knob("button_yellow", 11, 16)),
        "switch_radio_volume": along("radio", small_knob("button_yellow", 11, 16)),
        "button_radio_alarm": along("radio", cap("button_red", radius=19, height=12)),
        "switch_sound_volume": along("side_box", small_knob("button_white", 17, 16)),
        "lamp_overcharge": along("desk", capped("lamp_overcharge_cap", 18, 17, "S", size=11)),
        "switch_overcharge": cap("chrome", radius=6, height=12),
        "switch_brake_valve": valve_handle(),
        "button_quick_fill": cap("button_green", radius=15, height=12),
        "button_fep_reset": cap("button_green", radius=15, height=12),
        "switch_fep_isolation": along("desk", tumbler().mapped(lambda p: (p[0] * 0.8, p[1], p[2]))),
        "button_telecom_alert": cap("button_white", radius=15, height=16),
        "switch_telecom": bar_switch(),
        "switch_desk_light_level": milled_knob(),
        "switch_gauge_light_level": milled_knob(23, 28),
        "button_apron_left": along("apron", cap("gloss_plastic", radius=12, height=7)),
        "button_apron_right": along("apron", cap("gloss_plastic", radius=12, height=7)),
        # Its axis comes out of the cupboard.
        "switch_heating_level": milled_knob(30, 30).mapped(lambda p: (-p[0], p[2], p[1])),
        "pedal_vigilance": vigilance_pedal(),
        "pedal_floor_button": floor_button(),
        "drum_notches": along("notches", printed_face(FacetMesh(), "repeater")),
        "switch_kvb_class": along("gauges", small_knob("gloss_plastic", 7.6, 8)),
        **{node: drum() for node in KVB_DRUMS},
        **{node: kvb_button(name) for name, node in KVB_NODES.items()},
        "needle_main_reservoir": gauge_needle("main", "bar_10", "sticker_red", 0.78),
        "needle_equalising_reservoir": gauge_needle("main", "bar_10", share=0.84),
        "needle_brake_pipe": gauge_needle("pipe", "bar_10"),
        "needle_brake_cylinder": gauge_needle("cylinder", "bar_6"),
        "needle_brake_cylinder_2": gauge_needle("cylinder", "bar_6", share=0.72),
        "needle_clock_hours": clock_hand(10, 2.2),
        "needle_clock_minutes": clock_hand(15.5, 1.5),
        "needle_speed": along("speed", pointer("needle_white", 58, 14, 6, 1.6, DIALS["speed"].zero_angle, 8)),
        "bar_line_voltage": along("meters", bar()),
        "bar_motor_1": along("meters", bar()),
        "bar_motor_2": along("meters", bar()),
        "bar_brake_current": along("meters", bar()),
        "bar_brake_battery": along("meters", bar()),
        "bar_battery": along("notches", battery_mark()),
        **{node: along("gauges", figure(FacetMesh(), material, shape)) for node, (material, shape) in signs().items()},
        "screen_kvb": along("gauges", square("screen_off", 79, 17)),
        "lamp_signal": along("gauges", lens("lamp_kvb_signal", 10.8, 6)),
        "lamp_kvb_speed": along("gauges", dome("lamp_kvb_clear")),
        "lamp_kvb_brake": along("gauges", dome("lamp_kvb_clear")),
        "lamp_kvb_ground": along("gauges", dome("lamp_kvb_amber")),
        "lamp_kvb_train": along("gauges", dome("lamp_kvb_red")),
        "button_kvb_pass": along("gauges", pass_button()),
        "lamp_kvb_pass": along("gauges", pass_face()),
    }


__all__ = ["FLAPS", "KVB_NODES", "along", "controls", "lens", "milled_knob", "on"]
