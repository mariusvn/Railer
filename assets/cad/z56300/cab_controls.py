"""Shapes of the moving, clickable and lit parts of the cab. cab_parts.py says where they are and how they move."""

import math

from ..shared.facets import FacetMesh
from ..z27500.cab_controls import ring
from ..z27500.cab_desk import kvb_cap
from ..z27500.cab_shapes import body, cap, collar, disc, knob, pane, pointer, rounded, sphere, stack, at_height
from ..z27500.detail_shapes import spindle
from .cab_frame import DIAL_RADIUS, GAUGES, PANELS
from .cab_parts import PARTS
from .cab_prints import DIALS, PRINTS


def along(panel, mesh):
    """From the axes of a panel (u, v, w), for a part whose origin is its own axis."""
    return mesh.mapped(lambda point: PANELS[panel].direction(*point))


def on(panel, mesh):
    return mesh.mapped(lambda point: PANELS[panel].place(*point))


def turned(mesh, degrees):
    turn = math.radians(degrees)
    return mesh.mapped(lambda p: (p[0] * math.cos(turn) - p[1] * math.sin(turn), p[0] * math.sin(turn) + p[1] * math.cos(turn), p[2]))


def power():
    """Flat stem and a large round knob, flattened from front to rear."""
    mesh = FacetMesh()
    mesh.prism("satin_plastic", "x", [(-16, -12), (16, -12), (11, 52), (-11, 52)], (-7, 7))
    mesh.turned("satin_plastic", "x", (0, 0, 0), [(-9, 0), (-9, 22), (-7, 24), (7, 24), (9, 22), (9, 0)], 32)
    sections = [((0, 0, z), (a, 0, 0), (0, b, 0)) for z, a, b in ((44, 9, 9), (54, 15, 14), (70, 23, 20), (88, 28, 24), (104, 29, 25), (112, 28.2, 24), (118, 26, 22), (124, 21.6, 18.2), (128, 17, 14.4), (131, 11.5, 9.8), (132.6, 6, 5))]
    body(mesh, "gloss_plastic", sections, 36, 0.9)
    return mesh


def brake():
    """Heavy turning knob on its cone, with flat sides to hold it."""
    mesh = FacetMesh()
    mesh.turned("satin_plastic", "z", (0, 0, 0), [(6, 0), (6, 46), (14, 46), (18, 42), (44, 31), (46, 0)], 48)
    # Eight soft flats around the grip.
    flats = lambda k: 1 - 0.035 * (1 - math.cos(math.tau * k / 6)) / 2
    rings = [[(r * flats(k) * math.cos(math.tau * k / 48), r * flats(k) * math.sin(math.tau * k / 48), z) for k in range(48)] for z, r in ((44, 30), (46, 34), (50, 37), (78, 34), (82, 32), (84, 28))]
    stack(mesh, "gloss_plastic", rings)
    mesh.polygon("gloss_plastic", rings[-1])
    mesh.turned("gloss_plastic", "z", (0, 0, 0), [(84, 0), (84, 15), (98, 15), (100, 19), (110, 18), (113, 12), (113, 0)], 32)
    mesh.box("needle_white", (-1.5, 1.5), (22, 31), (83.5, 84.6), without=("bottom",))
    return mesh


def reverser():
    mesh = FacetMesh()
    mesh.turned("satin_plastic", "z", (0, 0, 0), [(0, 0), (0, 19), (16, 17), (18, 0)], 28)
    grip = lambda width, length, z: at_height(rounded(width, length, 5, 4), z)
    rings = [grip(13, 40, 16), grip(15, 44, 40), grip(13, 42, 48)]
    stack(mesh, "gloss_plastic", rings)
    mesh.polygon("gloss_plastic", rings[-1])
    mesh.box("needle_white", (-1, 1), (8, 20), (48, 48.5), without=("bottom",))
    return mesh


def joystick(height=62, ball=14):
    mesh = FacetMesh()
    folds = [(-4, 0), (-4, 22), *[value for k in range(3) for value in ((1 + k * 5, 15 - 2 * k), (3.5 + k * 5, 21 - 3 * k))], (17, 7), (17, 0)]
    mesh.turned("bellows_rubber", "z", (0, 0, 0), folds, 32)
    spindle(mesh, "gloss_plastic", (0, 0, 14), (0, 0, height), [(0, 6), (height - 34, 7), (height - 24, 10), (height - 14, 9)], 24)
    sphere(mesh, "gloss_plastic", (0, 0, height), ball, 28, 14)
    return mesh


def mushroom():
    """Red emergency button: two steps, a white ring between them."""
    mesh = FacetMesh()
    mesh.turned("button_white", "z", (0, 0, 0), [(-4, 0), (-4, 34), (11, 34), (14, 32), (14, 0)], 40)
    mesh.turned("red_cap", "z", (0, 0, 0), [(13, 0), (13, 31), (18, 33), (27, 33), (30, 24), (36, 21), (41, 25), (46, 30), (54, 31), (59, 27), (61, 16), (61, 0)], 40)
    disc(mesh, "button_white", 0, 0, 61.2, 8, 32)
    return mesh


def handle_knob():
    """Turning handle with a bent grip, as on the panels of both sides."""
    mesh = FacetMesh()
    collar(mesh, "satin_plastic", 0, 0, [(0, 19), (5, 19), (7, 17), (20, 15), (20, 0.5)], 28)
    grip = lambda a, b, w: [(-8, -14, w), (8, -14, w), (b, a, w), (-b, a, w)]
    rings = [grip(28, 6, 14), grip(30, 6, 26), grip(27, 4, 30)]
    stack(mesh, "gloss_plastic", rings)
    mesh.polygon("gloss_plastic", rings[-1])
    mesh.box("needle_white", (-1, 1), (10, 25), (30, 30.8), without=("bottom",))
    return mesh


def lamp(material, size=21):
    """Square of the board of alarms, lit from behind."""
    mesh = FacetMesh()
    pane(mesh, size, size, 0, material=material)
    return mesh


def glyph(name, material):
    """Bright drawing of an alarm."""
    mesh = FacetMesh()
    stroke = lambda x0, y0, x1, y1: mesh.polygon(material, [(x0, y0, 0), (x1, y0, 0), (x1, y1, 0), (x0, y1, 0)])
    if name == "lamp_line_breaker":
        stroke(-8, -0.9, -3, 0.9)
        stroke(3, -0.9, 8, 0.9)
        mesh.polygon(material, [(-3, -0.9, 0), (-1.6, -0.9, 0), (4.2, 5.2, 0), (3, 6.2, 0)])
    elif name == "lamp_emergency_brake":
        pane(mesh, 19, 13, 0, material=material)
    elif name == "lamp_wheel_slide":
        ring(mesh, material, 5.5, 1.5)
        stroke(-8, -8.4, 8, -7)
    else:
        stroke(-7, -6, -1, 7)
        stroke(1, -6, 7, 7)
    return mesh


def small_lamp(material, radius=3.2):
    mesh = FacetMesh()
    collar(mesh, material, 0, 0, [(0, radius), (0.5, radius), (1.1, radius * 0.6)], 24)
    disc(mesh, material, 0, 0, 1.1, radius * 0.6, 24)
    return mesh


def signal_lamp():
    mesh = FacetMesh()
    collar(mesh, "lamp_kvb_signal", 0, 0, [(-3, 10), (1, 10), (2.4, 7), (3, 3)], 28)
    disc(mesh, "lamp_kvb_signal", 0, 0, 3, 3, 28)
    return mesh


def pass_face():
    """White, with two red squares that touch by a corner."""
    mesh = FacetMesh()
    pane(mesh, 14, 14, 0, material="lamp_kvb_white_cap")
    for side in (-1, 1):
        pane(mesh, 5, 5, 0.06, side * 2.5, side * 2.6, "lamp_kvb_red_cap")
    return mesh


def screen(width, height):
    mesh = FacetMesh()
    pane(mesh, width, height, 0, material="screen_off")
    return mesh


def printed_screen(name):
    """Face of a screen that the engine does not draw: the printed one, around its middle."""
    item, mesh = next(item for item in PRINTS if item.name == name), FacetMesh()
    mesh.polygon("cab_prints", [(u, v, 0) for u, v in item.outline_points()])
    return mesh


def soft_key(finish, half):
    """Square key of a screen, with its white border."""
    mesh = FacetMesh()
    mesh.box(finish, (-half, half), (-half, half), (0, 1.6), without=("bottom",))
    a, b = half - 0.5, half - 1.1
    for k in range(4):
        corners = [(x * r, y * r) for r in (a, b) for x, y in ((1, 1), (-1, 1), (-1, -1), (1, -1))]
        mesh.polygon("needle_white", [(*corners[k], 2.1), (*corners[(k + 1) % 4], 2.1), (*corners[4 + (k + 1) % 4], 2.1), (*corners[4 + k], 2.1)])
    return mesh


def touch_key(finish, radius):
    mesh = FacetMesh()
    collar(mesh, finish, 0, 0, [(0, radius), (1.2, radius - 0.3)], 24)
    disc(mesh, finish, 0, 0, 1.2, radius - 0.3, 24)
    collar(mesh, "needle_white", 0, 0, [(1.7, radius - 0.9), (1.7, radius - 1.6)], 24)
    return mesh


def flap(finish, half):
    """Flap of a switch, hinged in its middle."""
    mesh = FacetMesh()
    mesh.prism(finish, "x", [(-20, -2), (20, -2), (20, 7), (0, 4), (-20, 7)], (-half, half))
    mesh.box("needle_white", (-4, 4), (10, 11.5), (5.6, 6.2), without=("bottom",))
    return mesh


def alike(part):
    """The controls that look like others: see `shape` in cab_parts.py."""
    kind, finish, radius = part.shape
    scaled = lambda mesh, share: mesh.mapped(lambda p: tuple(value * share for value in p))
    if kind == "button":
        mesh = cap(finish, radius=radius, height=3.5 if radius < 7 else 8)
        # It goes into its panel: no daylight below it.
        collar(mesh, finish, 0, 0, [(-4, radius), (0, radius)], 28)
    else:
        mesh = {
            "key": lambda: touch_key(finish, radius), "softkey": lambda: soft_key(finish, radius), "handle": lambda: scaled(handle_knob(), radius / 19), "knob": lambda: knob(radius, radius * 1.15),
            "joystick": lambda: joystick(44, radius), "rocker": lambda: flap(finish, radius), "screen": lambda: printed_screen(finish),
        }[kind]()  # fmt: skip
    return along(part.panel, mesh)


def pedal(width):
    """Ribbed plate, hinged at its upper edge."""
    mesh = FacetMesh()
    mesh.prism("pedal_steel", "x", [(0, 0), (170, -64), (178, -50), (8, 16)], (-width / 2, width / 2))
    for k in range(5):
        share = (k + 0.5) / 5
        mesh.box("rubber_seal", (-width / 2 + 8, width / 2 - 8), (8 + 170 * share - 6, 8 + 170 * share + 6), (13 - 66 * share, 19 - 66 * share), without=("bottom",))
    return mesh


def handset():
    """Telephone of the radio, upright on its cradle."""
    mesh = FacetMesh()
    sections = [((0, along_, 21 + lift), (width, 0, 0), (0, 0, thick)) for along_, lift, width, thick in ((-96, 0, 18, 12), (-90, 0, 24, 18), (-58, 0, 25, 19), (-44, 6, 20, 13), (0, 8, 18, 12), (44, 6, 20, 13), (58, 0, 25, 19), (90, 0, 24, 18), (96, 0, 18, 12))]
    body(mesh, "hand_radio", sections, 20, 0.6)
    mesh.box("switch_plastic", (-8, 8), (-31, 23), (38, 42.5), without=("bottom",))
    return mesh


def gauge_needle(name, dial, material, share, lift=0):
    radius = GAUGES[name][2] - 8
    return pointer(material, radius * share, 9, 2.4, 1, DIALS[dial].zero_angle, 4 if not lift else 0)


ALARMS = {"lamp_line_breaker": "lamp_amber", "lamp_emergency_brake": "lamp_scarlet", "lamp_wheel_slide": "lamp_white", "lamp_doors": "lamp_red"}


def controls():
    """Mesh of every part of cab_parts.PARTS, by name of node."""
    start = DIALS["speed"].zero_angle
    side = lambda mesh: along("side_right", mesh)
    return {
        **{part.node: alike(part) for part in PARTS if part.shape},
        "lever_power": power(),
        "lever_brake": brake(),
        "lever_reverser": reverser(),
        "button_horn": joystick(),
        "button_emergency_brake": mushroom(),
        "button_acknowledge": cap("button_yellow", radius=14, height=11),
        "button_acknowledge_left": cap("button_yellow", radius=14, height=11),
        "handset_radio": along("side_left", handset()),
        "pedal_vigilance": pedal(120),
        "pedal_horn": pedal(200),
        "needle_speed": along("centre", pointer("needle_white", DIAL_RADIUS * 0.84, 10, 4, 1.4, start, 8)),
        "needle_set_speed": along("centre", set_speed(start)),
        "needle_brake_cylinder": side(gauge_needle("cylinder", "bar_6", "needle_white", 0.8)),
        "needle_brake_pipe": side(gauge_needle("pipe", "bar_12", "needle_white", 0.8)),
        "needle_main_reservoir": side(gauge_needle("pipe", "bar_12", "sticker_red", 0.74, 1)),
        **{name: along("centre", glyph(name, material)) for name, material in ALARMS.items()},
        "lamp_signal": along("centre", signal_lamp()),
        "screen_information": along("screen_right", screen(211, 158)),
        "screen_kvb": along("centre", screen(112, 25)),
        "lamp_kvb_speed": along("centre", small_lamp("lamp_kvb_clear")),
        "lamp_kvb_brake": along("centre", small_lamp("lamp_kvb_clear")),
        "lamp_kvb_ground": along("centre", small_lamp("lamp_kvb_amber")),
        "lamp_kvb_train": along("centre", small_lamp("lamp_kvb_red")),
        "button_kvb_pass": along("centre", kvb_cap()),
        "lamp_kvb_pass": along("centre", pass_face()),
    }


def set_speed(angle):
    """Yellow triangle that runs along the edge of the dial."""
    mesh = FacetMesh()
    mesh.prism("needle_yellow", "z", [(-4, DIAL_RADIUS * 1.13), (0, DIAL_RADIUS * 0.99), (4, DIAL_RADIUS * 1.13)], (0, 0.8))
    return turned(mesh, -angle)


__all__ = ["along", "controls", "on", "turned"]
