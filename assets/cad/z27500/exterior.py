"""Everything fixed on the outside of the bodies: window frames, door surrounds, grilles, hatches,
seams, gutters, signs. Modelled on the left side, as car_body.side(). Full detail only.

`reading` is -1 for a side that will be mirrored: its texts are written the other way round first.
"""

import math

from . import detail_shapes, side_layout
from .body_shape import SECTION, half_width
from .detail_shapes import bolt, chamfered_box, corrugated_hose, louvres, rounded_outline, spindle, tube
from .lettering import air_spring_sign, electric_warning, filled, lifting_point, outline, stroke, text, text_width
from .train_dimensions import *

KNOTS = [z for z, _ in SECTION]
GLASS_DEPTH = 14


def place(s, z, depth=0):
    return half_width(z) - depth, s, z


def knots_between(low, high):
    return [z for z in KNOTS if low + 1 < z < high - 1]


def lofted_rings(mesh, material, rings):
    """Sheet over closed rings of (s, z) points, from the outermost ring to the innermost."""
    for first, second in zip(rings, rings[1:]):
        for index in range(len(first)):
            following = (index + 1) % len(first)
            mesh.patch(material, [first[index], first[following], second[following], second[index]])


def frame_ring(rectangle, growth, depth, surface=place):
    """Rectangle grown by (sides, bottom, top), with a point at every bend of the side."""
    first, last, low, high = rectangle
    sides, bottom, top = growth
    bends = knots_between(low, high)
    points = [(first - sides, low - bottom), (last + sides, low - bottom), *((last + sides, z) for z in bends)]
    points += [(last + sides, high + top), (first - sides, high + top), *((first - sides, z) for z in reversed(bends))]
    return [surface(s, z, depth) for s, z in points]


def window_frame(mesh, rectangle, surface=place, widths=(78, 100, 74), has_slots=True):
    """Bolted metal frame standing out of the body, its rubber, and its drain holes."""
    sides, bottom, top = widths
    inner = tuple(width - 5 for width in widths)
    lofted_rings(mesh, "body_seam", [frame_ring(rectangle, tuple(w + 5 for w in widths), -0.8, surface), frame_ring(rectangle, widths, -0.8, surface)])
    lofted_rings(mesh, "window_frame", [frame_ring(rectangle, *part, surface) for part in ((widths, 0), (widths, -6), (inner, -9), ((9, 9, 9), -9), ((6, 6, 6), -5))])
    lofted_rings(mesh, "window_gasket", [frame_ring(rectangle, *part, surface) for part in (((6, 6, 6), -5), ((2, 2, 2), -7), ((-7, -7, -7), -3), ((-9, -9, -9), GLASS_DEPTH - 1))])
    first, last, low, _ = rectangle
    if has_slots:
        for share in (0.12, 0.5, 0.88):
            s, z = first + share * (last - first), low - bottom * 0.52
            points = rounded_outline(s - 21, s + 21, z - 6, z + 6, 6, 2)
            mesh.patch("body_seam", [surface(a, b, -9.6) for a, b in points])


def rounded_moulding(mesh, rectangle, radius, parts, surface=place, steps=4):
    """Rings of `parts`, (material, growth, depth), around an opening with round corners."""
    steps = math.ceil(steps / 2) if detail_shapes.is_coarse else steps

    def ring(growth, depth):
        first, last, low, high = rectangle
        points = rounded_outline(first - growth, last + growth, low - growth, high + growth, radius + growth, steps)
        result = []
        bends = knots_between(low + radius, high - radius)
        for index, point in enumerate(points):
            result.append(point)
            if index == steps:
                result += [(point[0], z) for z in bends]
            if index == 3 * (steps + 1) - 1:
                result += [(point[0], z) for z in reversed(bends)]
        return [surface(s, z, depth) for s, z in result]

    for (_, growth, depth), (material, second_growth, second_depth) in zip(parts, parts[1:]):
        lofted_rings(mesh, material, [ring(growth, depth), ring(second_growth, second_depth)])


def horizontal_seam(mesh, z, first, last, width=5):
    stroke(mesh, "body_seam", place, [(first, z), (last, z)], width)


def vertical_seam(mesh, s, low, high, width=5):
    heights = [low, *knots_between(low, high), high]
    stroke(mesh, "body_seam", place, [(s, z) for z in heights], width)


def hatch(mesh, first, last, low, high, latches=1, hinge="top"):
    """Flush cover: its joint, its hinges and its square-key latches."""
    vertical_seam(mesh, first, low, high)
    vertical_seam(mesh, last, low, high)
    horizontal_seam(mesh, low, first, last)
    horizontal_seam(mesh, high, first, last)
    for index in range(latches):
        s = first + (last - first) * (index + 1) / (latches + 1)
        key_latch(mesh, s, low + 32 if hinge == "top" else high - 32)
    z = high if hinge == "top" else low
    for s in (first + 60, last - 60):
        x = half_width(z)
        spindle(mesh, "gutter_aluminium", (x + 3, s - 28, z), (x + 3, s + 28, z), [(0, 6), (56, 6)], 7)


def key_latch(mesh, s, z, radius=13):
    x = half_width(z)
    spindle(mesh, "gutter_aluminium", (x - 2, s, z), (x + 3, s, z), [(0, radius), (4, radius), (5, radius - 2)], 12, is_open=True)
    mesh.patch("body_seam", [(x + 3.4, s + a, z + b) for a, b in ((-4, -4), (4, -4), (4, 4), (-4, 4))])


def screw(mesh, s, z, surface=place):
    x, y, height = surface(s, z)
    spindle(mesh, "galvanised", (x - 2, y, height), (x + 2, y, height), [(0, 7), (4, 6)], 6, is_open=True)


def air_grille(mesh, first, last, low, high, count):
    """Inlet with upright slats in a screwed frame."""
    x = lambda z, lift: half_width(z) + lift
    corners = [(first, low), (last, low), (last, high), (first, high)]
    mesh.patch("body_seam", [(x(z, 1), s, z) for s, z in corners])
    for a, b, c, d in ((first - 22, last + 22, low - 22, low), (first - 22, last + 22, high, high + 22), (first - 22, first, low, high), (last, last + 22, low, high)):
        front = [(a, c), (b, c), (b, d), (a, d)]
        back = [(x(z, 0), s, z) for s, z in front]
        front = [(x(z, 5), s, z) for s, z in front]
        mesh.patch("grille_paint", front)
        for index in range(4):
            following = (index + 1) % 4
            mesh.patch("grille_paint", [back[index], back[following], front[following], front[index]])
    pitch = (last - first) / count
    for index in range(count):
        s = first + (index + 0.2) * pitch
        points = [(s, 2), (s + pitch * 0.5, 7), (s + pitch * 0.62, 7), (s + pitch * 0.62, 2)]
        for (a, lift), (b, second_lift) in zip(points, points[1:]):
            mesh.patch("grille_paint", [(x(low, lift), a, low), (x(low, second_lift), b, low), (x(high, second_lift), b, high), (x(high, lift), a, high)])
    for s in (first - 11, last + 11):
        for z in (low - 11, high + 11):
            screw(mesh, s, z, lambda along, up: (half_width(up) + 5, along, up))


def display(mesh, rectangle):
    """Destination display behind a black glass, with a rounded frame."""
    parts = [("window_frame", 34, 0), ("window_frame", 32, -7), ("window_frame", 10, -7), ("window_gasket", 4, -5), ("window_gasket", 0, -1.5)]
    rounded_moulding(mesh, rectangle, 14, parts, steps=2)
    first, last, low, high = rectangle
    mesh.patch("display_glass", [place(s, z, -1.4) for s, z in ((first, low), (last, low), (last, high), (first, high))])


def door_surround(mesh, door, reading):
    """Gutter, guide rail, sill and the two hinged footplates of a door."""
    first, last, low, high = door
    middle = (first + last) / 2
    x = half_width(high + 25)
    profile = [(x - 4, high + 12), (x + 34, high + 6), (x + 38, high + 12), (x + 30, high + 20), (x + 4, high + 30), (x - 6, high + 44)]
    mesh.prism("gutter_aluminium", "y", profile, (first - 90, last + 90))
    for s in (first - 86, last + 86):
        chamfered_box(mesh, "gutter_aluminium", (x - 4, x + 30), (s - 4, s + 4), (high + 6, high + 40), 2)
    # The leaves slide on this rail, on both sides of the door.
    x = half_width(455)
    rail = [(x - 6, 438), (x + 26, 438), (x + 26, 446), (x + 8, 446), (x + 8, 462), (x + 26, 462), (x + 26, 470), (x - 6, 474)]
    mesh.prism("gutter_aluminium", "y", rail, (first - 720, last + 720))
    for index in range(8):
        s = first - 660 + index * (last - first + 1320) / 7
        if not first - 30 < s < last + 30:
            chamfered_box(mesh, "underframe_grey", (x - 4, x + 20), (s - 22, s + 22), (418, 440), 3)
    for start, end in ((first + 12, middle - 8), (middle + 8, last - 12)):
        x = half_width(500)
        plate = [(x - 20, 545), (x + 10, 545), (x + 62, 500), (x + 66, 488), (x + 58, 480), (x - 20, 480)]
        mesh.prism("tread_aluminium", "y", plate, (start, end))
        for rib in range(5):
            share = (rib + 0.5) / 5
            a, z = x + 12 + share * 48, 543.5 - share * 42
            mesh.prism("tread_aluminium", "y", [(a - 3, z), (a + 2.6, z - 4), (a + 4.6, z - 0.6), (a - 1, z + 3.4)], (start + 14, end - 14))
        for s in (start + 40, end - 40):
            chamfered_box(mesh, "dirty_steel", (x - 10, x + 40), (s - 12, s + 12), (466, 482), 3)
    # Rubber seal around the opening.
    for s, direction in ((first, -1), (last, 1)):
        heights = [low, *knots_between(low, high), high]
        for a, b in zip(heights, heights[1:]):
            for near, far, lift, second_lift in ((0, 14, 5, 5), (14, 17, 5, 0)):
                points = [place(s + direction * near, a, -lift), place(s + direction * far, a, -second_lift), place(s + direction * far, b, -second_lift), place(s + direction * near, b, -lift)]
                mesh.patch("door_seal", points if direction > 0 else points[::-1])
    mesh.patch("door_seal", [place(s, z, -5) for s, z in ((first - 14, high), (last + 14, high), (last + 14, high + 12), (first - 14, high + 12))])
    # Outside emergency release, in its little box.
    s = last + 210
    parts = [("window_frame", 12, 0), ("window_frame", 10, -5), ("window_frame", 0, -5), ("body_seam", -4, 8)]
    rounded_moulding(mesh, (s - 45, s + 45, 1440, 1580), 14, parts, steps=2)
    mesh.patch("label_red", [place(a, z, 7) for a, z in ((s - 42, 1443), (s + 42, 1443), (s + 42, 1577), (s - 42, 1577))])
    x = half_width(1510)
    tube(mesh, "marking_white", [(x - 5, s - 26, 1470), (x + 3, s - 20, 1500), (x + 4, s + 20, 1540), (x - 5, s + 26, 1556)], 6, 6, 3)
    text(mesh, place, s, 1602, 22, "SECOURS", "marking_dark", reading)
    key_latch(mesh, last + 210, 1360, 17)
    for index, colour in enumerate(("button_green", "label_red")):
        spindle(mesh, colour, (half_width(1240), s - 24 + index * 48, 1240), (half_width(1240) + 6, s - 24 + index * 48, 1240), [(0, 12), (6, 12)], 10, is_open=True)


def step_pocket(mesh, rectangle):
    """Foothold in the skirt and handhold above it, to climb down on the track."""
    first, last, low, high = rectangle
    depth = 78
    bottom, top = [place(s, z, depth) for s, z in ((first, low), (last, low))], [place(s, z, depth) for s, z in ((last, high), (first, high))]
    mesh.patch("underframe_grey", [*bottom, *top])
    for a, b in (((first, low), (last, low)), ((last, low), (last, high)), ((last, high), (first, high)), ((first, high), (first, low))):
        mesh.patch("underframe_grey", [place(*a), place(*b), place(*b, depth), place(*a, depth)])
    for index in range(5):
        z = low + 3
        s = first + 30 + index * (last - first - 60) / 4
        x = half_width(z)
        chamfered_box(mesh, "tread_aluminium", (x - depth + 6, x - 4), (s - 9, s + 9), (z - 2, z + 5), 2)
    parts = [("gutter_aluminium", 22, 0), ("gutter_aluminium", 20, -5), ("gutter_aluminium", 2, -5), ("gutter_aluminium", 0, 0)]
    rounded_moulding(mesh, rectangle, 10, parts, steps=2)
    # Round handhold in an arched plate.
    s, z, x = (first + last) / 2, high + 120, half_width(high + 120)
    arch = [(s - 92, high + 26), (s + 92, high + 26)] + [(s + 92 * math.cos(math.radians(a)), z + 5 + 92 * math.sin(math.radians(a))) for a in range(0, 181, 20)]
    mesh.patch("gutter_aluminium", [(half_width(b) + 3, a, b) for a, b in arch])
    spindle(mesh, "gutter_aluminium", (x + 1, s, z), (x + 9, s, z), [(0, 46), (6, 46), (8, 42)], 20, is_open=True)
    spindle(mesh, "body_seam", (x + 8, s, z), (x + 9.6, s, z), [(0, 36), (1.6, 36)], 20, is_open=True)


def brake_indicator(mesh, s, z, reading):
    """Two windows that show whether the brakes are applied."""
    x = half_width(z)
    parts = [("window_frame", 16, 0), ("window_frame", 14, -4), ("window_frame", 0, -4), ("body_seam", -2, 2)]
    rounded_moulding(mesh, (s - 95, s + 95, z - 80, z + 80), 10, parts, steps=2)
    chamfered_box(mesh, "gutter_aluminium", (x - 20, x + 3), (s - 84, s + 84), (z - 46, z + 62), 5)
    for offset in (-42, 42):
        chamfered_box(mesh, "marking_white", (x, x + 7), (s + offset - 33, s + offset + 33), (z - 34, z + 16), 4)
        mesh.patch("reflector_red", [(x + 7.6, s + offset + a, z + b) for a, b in ((-25, -24), (25, -24), (25, 6), (-25, 6))])
        mesh.patch("marking_dark", [(x + 8, s + offset + a, z + b) for a, b in ((-25, -12), (25, -12), (25, -6), (-25, -6))])
    text(mesh, place, s, z + 104, 26, "CONTROLE FREIN", "marking_white", reading)


def side_louvre(mesh, rectangle):
    """Air inlet of the skirt with deep slats, replacing the painted sheet."""
    first, last, low, high = rectangle
    mesh.patch("body_seam", [place(s, z, 38) for s, z in ((first, low), (last, low), (last, high), (first, high))])
    for a, b in (((first, low), (last, low)), ((last, low), (last, high)), ((last, high), (first, high)), ((first, high), (first, low))):
        mesh.patch("grille_paint", [place(*a), place(*b), place(*b, 38), place(*a, 38)])
    for start, end in ((first + 6, (first + last) / 2 - 8), ((first + last) / 2 + 8, last - 6)):
        louvres(mesh, "grille_paint", lambda along, share, depth: place(start + along * (end - start), low + 8 + share * (high - low - 16), depth), 14, 24)
    chamfered_box(mesh, "grille_paint", (half_width(low) - 34, half_width(low) - 2), ((first + last) / 2 - 8, (first + last) / 2 + 8), (low, high), 2)
    parts = [("grille_paint", 26, 0), ("grille_paint", 24, -5), ("grille_paint", 2, -5), ("grille_paint", 0, 0)]
    rounded_moulding(mesh, rectangle, 6, parts, steps=1)
    for index in range(6):
        for z in (low - 13, high + 13):
            screw(mesh, first + index * (last - first) / 5, z, lambda along, up: (half_width(up) + 5, along, up))


def skirt_panels(mesh, limits, skipped=()):
    """Covers of the underframe: joints, hinges and latches. `limits` are the positions of the joints."""
    for first, last in zip(limits, limits[1:]):
        if any(a < (first + last) / 2 < b for a, b in skipped):
            continue
        vertical_seam(mesh, first, 424, 905)
        vertical_seam(mesh, last, 424, 905)
        horizontal_seam(mesh, 905, first, last, 7)
        for share in (0.16, 0.84):
            s = first + share * (last - first)
            x = half_width(908)
            chamfered_box(mesh, "gutter_aluminium", (x - 4, x + 7), (s - 38, s + 38), (898, 914), 3)
            key_latch(mesh, s, 460)


def rain_gutter(mesh, first, last):
    """Lip between the side and the roof fairing."""
    x = half_width(3526)
    profile = [(x - 3, 3514), (x + 12, 3518), (x + 14, 3524), (x + 9, 3530), (x + 4, 3524), (x - 5, 3536)]
    mesh.prism("window_frame", "y", profile, (first, last))


def fairing_details(mesh, start, end, solid_until, slots):
    """Joints and screws of the roof fairing panels, and the thickness of the sheet at its slots."""
    count = round((end - solid_until) / 1290)
    pitch = (end - solid_until) / count
    for index in range(count + 1):
        s = solid_until + index * pitch
        if start + 5 < s < end - 5:
            vertical_seam(mesh, s, 3544, 3882, 7)
        for offset in (-34, 34):
            if start < s + offset < end:
                for z in (3556, 3690, 3868):
                    screw(mesh, s + offset, z)
    for first, last, low, high in slots:
        for a, b in (((first, low), (last, low)), ((last, high), (first, high))):
            mesh.patch("livery", [place(*a), place(*b), place(*b, 12), place(*a, 12)])
        for a, b in (((last, low), (last, high)), ((first, high), (first, low))):
            mesh.patch("livery", [place(*a), place(*b), place(*b, 12), place(*a, 12)])


def boxed(mesh, s, z, lines, height, reading, width=None):
    """Lines of small text in a frame, such as the loads and the brake weights."""
    width = width or max(text_width(line, height) for line in lines) + height
    pitch = height * 1.7
    outline(mesh, place, s - width / 2, s + width / 2, z, z + pitch * len(lines), 3, "marking_dark")
    for index, line in enumerate(lines):
        base = z + pitch * (len(lines) - 1 - index)
        text(mesh, place, s, base + pitch * 0.22, height, line, "marking_dark", reading)
        if index:
            stroke(mesh, "marking_dark", place, [(s - width / 2, base + pitch), (s + width / 2, base + pitch)], 2)


def dimension(mesh, s, z, string, reading, height=34):
    """Length written between two arrows."""
    text(mesh, place, s, z, height, string, "marking_dark", reading)
    half = text_width(string, height) / 2 + 24
    for direction in (-1, 1):
        a = s + direction * half
        stroke(mesh, "marking_dark", place, [(a, z + height / 2), (a + direction * 60, z + height / 2)], 4)
        stroke(mesh, "marking_dark", place, [(a + direction * 44, z + height / 2 + 14), (a + direction * 60, z + height / 2), (a + direction * 44, z + height / 2 - 14)], 4)
        stroke(mesh, "marking_dark", place, [(a + direction * 66, z), (a + direction * 66, z + height)], 4)


def body_side(mesh, windows, door, displays, reading):
    for index, window in enumerate(windows):
        window_frame(mesh, window)
        first, last, low, _ = window
        if last - first > 1000 and index % 2 == 0:
            on_glass = lambda s, z, depth: place(s, z, GLASS_DEPTH - 2)
            s = last - 210 if reading > 0 else first + 210
            text(mesh, on_glass, s, low + 60, 20, "ACCES DE SECOURS", "marking_white", reading)
    for rectangle in displays:
        display(mesh, rectangle)
    door_surround(mesh, door, reading)


def motor_side(mesh, name):
    """Side of a motor car, `name` being its side when the car runs forwards."""
    reading = 1 if name == "left" else -1
    end = side_layout.MOTOR_CAR_END
    door = side_layout.MOTOR_DOOR
    windows = side_layout.motor_car_windows(name)
    body_side(mesh, windows, door, side_layout.motor_car_displays(name), reading)
    rain_gutter(mesh, CAB_SEAM + 20, end - 4)
    fairing_details(mesh, CAB_SEAM, end, 5350, side_layout.motor_car_slots())
    vertical_seam(mesh, CAB_SEAM, 935, 3932, 8)
    for s in (11300, 13400, 18800):
        vertical_seam(mesh, s, 912, 3512)
    joints = [MOTOR_CUTOUT_END + 6, 7270, 8830, 10250, 11560] if name == "right" else [MOTOR_CUTOUT_END + 6, 7270, 8850, 10250, 11560]
    grille = side_layout.GRILLE
    skirt_panels(mesh, joints, [(grille[0], grille[1])] if name == "right" else ())
    skirt_panels(mesh, [13440, 14900, 16400, 17600, 18680])
    if name == "right":
        side_louvre(mesh, grille)
    for first in (14350, 15060):
        air_grille(mesh, first, first + 600, 2940, 3130, 18)
    brake_indicator(mesh, 6700, 720, reading)
    pocket = side_layout.MOTOR_POCKET
    step_pocket(mesh, pocket)
    hatch(mesh, 18200, 18480, 560, 740, hinge="bottom")
    text(mesh, place, 18340, 640, 24, "ISOLEMENT", "marking_white", reading)
    text(mesh, place, 18340, 604, 24, "FREIN", "marking_white", reading)
    # Under the cab window: battery switch, outside supply, and the flap of the rescue tools.
    hatch(mesh, 3900, 4080, 1560, 1780)
    hatch(mesh, 11260 - 330, 11260 - 60, 1240, 1500)
    text(mesh, place, 11065, 1400, 22, "ALIMENTATION", "marking_dark", reading)
    text(mesh, place, 11065, 1364, 22, "400 V", "marking_dark", reading)
    electric_warning(mesh, place, 11065, 1275, 80)
    bogie_signs(mesh, MOTOR_PIVOT, 955, reading)
    for s in (MOTOR_CUTOUT_END + 120, MOTOR_CAR_LENGTH - JACOBS_CUTOUT - 520):
        lifting_point(mesh, place, s, 940, 58, "marking_dark")
    air_spring_sign(mesh, place, 20350, 760, 62)
    text(mesh, place, 20340, 1060, 40, "Z 27501", "marking_dark", reading)
    text(mesh, place, 20340, 1012, 24, "EXTREMITE 2", "marking_dark", reading)
    technical_panel(mesh, 9600, "21,00 m", reading)


def bogie_signs(mesh, middle, z, reading):
    for offset in (-420, 420):
        air_spring_sign(mesh, place, middle + offset, z, 54, "marking_dark")
    text(mesh, place, middle + 900, z + 8, 24, "DEVERROUILLAGE FREIN", "marking_dark", reading)


def technical_panel(mesh, s, length, reading):
    """Masses, brake weights and lengths, as painted on the bottom of the side."""
    text(mesh, place, s - reading * 560, 985, 34, "FREIN KE-PA-MG", "marking_dark", reading)
    dimension(mesh, s + reading * 80, 1010, length, reading, 30)
    dimension(mesh, s + reading * 80, 956, "72,80 m", reading, 30)
    boxed(mesh, s + reading * 520, 950, ["A 141 T", "R 176 T"], 26, reading)
    boxed(mesh, s + reading * 800, 950, ["REV", "12-26"], 26, reading)


def trailer_side(mesh, reading, number):
    end, door = side_layout.TRAILER_END, side_layout.TRAILER_DOOR
    body_side(mesh, side_layout.trailer_windows(), door, side_layout.trailer_displays(), reading)
    rain_gutter(mesh, -end + 4, end - 4)
    fairing_details(mesh, -end, end, -end, side_layout.trailer_slots())
    for s in (-5450, -1150, 1150, 5450):
        vertical_seam(mesh, s, 2456, 3512)
    skirt_panels(mesh, [960, 2300, 3500, 4600, 5380])
    skirt_panels(mesh, [-5380, -4600, -3500, -2300, -960])
    for first in (1700, 2410):
        air_grille(mesh, first, first + 600, 2940, 3130, 18)
    for pocket in side_layout.trailer_pockets():
        step_pocket(mesh, pocket)
    for direction in (-1, 1):
        hatch(mesh, *sorted((direction * 5080, direction * 4800)), 560, 740, hinge="bottom")
        text(mesh, place, direction * 4940, 640, 24, "ISOLEMENT", "marking_white", reading)
        text(mesh, place, direction * 4940, 604, 24, "FREIN", "marking_white", reading)
        lifting_point(mesh, place, direction * 5240, 940, 58, "marking_dark")
        air_spring_sign(mesh, place, direction * 7000, 760, 62)
        text(mesh, place, direction * 6900, 1012, 24, f"EXTREMITE {1 if direction < 0 else 2}", "marking_dark", reading)
        text(mesh, place, direction * 6900, 1060, 40, number, "marking_dark", reading)
        text(mesh, place, direction * 6300, 940, 24, "CONTROLE FREIN", "marking_dark", reading)
    # Water filler of the toilets, and the emptying valve below it.
    hatch(mesh, -4350, -4080, 960, 1130)
    filled(mesh, "marking_dark", place, [(-20, 0), (20, 0), (26, 22), (0, 66), (-26, 22)], reading, (-4215, 1010))
    technical_panel(mesh, 3400, "15,40 m", reading)


def car_end(mesh, s, direction):
    """Corner of a car next to the bellows: conduits, plugs, end light and hoses. Left side."""
    y = lambda reach: s + direction * reach

    def plate(x_range, reaches, z_range, material="underframe_grey", chamfer=4):
        chamfered_box(mesh, material, x_range, sorted(y(reach) for reach in reaches), z_range, chamfer)

    tube(mesh, "gutter_aluminium", [(1290, y(46), 3420), (1392, y(46), 3000), (1420, y(46), 2300), (1424, y(46), 1500), (1400, y(46), 1100), (1372, y(40), 860)], 19, 8, 4)
    for z in (2620, 1540):
        plate((1384, 1440), (0, 78), (z - 34, z + 34), "gutter_aluminium", 5)
        bolt(mesh, "galvanised", (1440, y(50), z), (1, 0, 0), 26, 12)
    plate((1290, 1410), (0, 12), (1260, 1430))
    for z in (1306, 1376):
        spindle(mesh, "conduit", (1350, y(8), z), (1350, y(90), z), [(0, 34), (24, 34), (26, 26), (82, 26)], 12)
        hose = [(1350, y(80), z), (1346, y(130), z - 40), (1330, y(110), z - 190), (1336, y(70), 950), (1310, y(60), 770)]
        corrugated_hose(mesh, "conduit", hose, 21, 32, 6)
    plate((1310, 1432), (0, 96), (985, 1120), "gutter_aluminium", 8)
    for reach in (26, 70):
        chamfered_box(mesh, "marking_white", (1430, 1438), sorted((y(reach - 20), y(reach + 20))), (1040, 1090), 3)
        mesh.box("reflector_red", (1438, 1439), sorted((y(reach - 15), y(reach + 15))), (1048, 1082), without=("right",))
    plate((1330, 1420), (0, 70), (930, 985), "gutter_aluminium", 6)
    tube(mesh, "rubber", [(1370, y(40), 935), (1376, y(60), 850), (1350, y(90), 760), (1290, y(60), 715)], 15, 7, 4)
