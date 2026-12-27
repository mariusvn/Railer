"""Welded Y25 bogie. Local origin: pivot axis at rail level."""

import math

from cad import model

from ..shared.steel_shapes import assembly, bar, box, cylinder, mirrored, prism, turned
from .wagon_dimensions import BOGIE_WHEELBASE, JOURNAL_CENTRE, WHEEL_RADIUS

STEEL = "bogie_steel"
AXLE_POSITION = BOGIE_WHEELBASE / 2
FRAME_TOP = [(1497, 782), (640, 883)]
FRAME_BOTTOM = [(0, 473), (220, 487), (400, 530), (560, 600), (680, 669), (1497, 669)]
OPENING_TOP = [(530, 782)]
OPENING_BOTTOM = [(545, 760), (270, 605)]
SPRING_OFFSET = 315
SPRING_HEIGHTS = (352, 566)


def strip(label, edge, thickness, x_range):
    """Flange following an edge of the side frame."""
    outline = edge + [(position, height + thickness) for position, height in reversed(edge)]
    return prism(label, STEEL, "x", outline, x_range)


def full_edge(half_edge):
    """Half edge given from the middle outwards, returned from end to end."""
    return [(-position, height) for position, height in reversed(half_edge) if position] + half_edge


def side_frame(side):
    def across(inner, outer):
        return tuple(sorted((side * (JOURNAL_CENTRE + inner), side * (JOURNAL_CENTRE + outer))))

    outline = full_edge(FRAME_BOTTOM) + FRAME_TOP + [(-position, height) for position, height in reversed(FRAME_TOP)]
    parts = [
        prism("web", STEEL, "x", outline, across(-12, 12), hole=mirrored(OPENING_TOP + OPENING_BOTTOM)),
        strip("top_flange", full_edge(list(reversed(FRAME_TOP))), -16, across(-85, 85)),
        strip("bottom_flange", full_edge(FRAME_BOTTOM), 16, across(-85, 85)),
        strip("opening_top", full_edge(OPENING_TOP), -10, across(-55, 55)),
        strip("opening_bottom", full_edge(list(reversed(OPENING_BOTTOM))), 10, across(-55, 55)),
    ]
    for position in (-180, 0, 180):
        parts.append(box("opening_rib", STEEL, across(-55, 55), (position - 6, position + 6), (605, 782)))
    for direction in (-1, 1):
        gusset, end = sorted((direction * 634, direction * 646)), sorted((direction * 1485, direction * 1497))
        parts.append(box("gusset", STEEL, across(-80, 80), gusset, (669, 875)))
        parts.append(box("end_plate", STEEL, across(-80, 80), end, (669, 782)))
        parts.extend(axle_box(across, side, direction))
    return assembly("side_frame", parts)


def axle_box(across, side, direction):
    axle = direction * AXLE_POSITION
    housing = mirrored(
        [(120, 612), (165, 570), (170, 420), (235, 372), (425, 352), (425, 328), (300, 318), (240, 256)]
    )
    parts = [
        prism("housing", STEEL, "x", [(axle + y, z) for y, z in housing], across(-80, 80)),
        turned(
            "cover", STEEL, "x", (0, axle, WHEEL_RADIUS),
            [(side * x, r) for x, r in ((1070, 0), (1070, 122), (1105, 118), (1130, 92), (1138, 0))],
        ),
        box("stop_stem", STEEL, across(84, 96), (axle - 22, axle + 22), (600, 750)),
        box("stop_head", STEEL, across(84, 96), (axle - 70, axle + 70), (750, 778)),
    ]  # fmt: skip
    for bolt_y in (-110, 110):
        for bolt_z in (-110, 110):
            y, z = axle + bolt_y, WHEEL_RADIUS + bolt_z
            parts.append(box("cover_bolt", STEEL, across(80, 100), (y - 15, y + 15), (z - 15, z + 15)))
    for offset in (-SPRING_OFFSET, SPRING_OFFSET):
        towards_axle = -math.copysign(1, offset)
        guide = sorted((axle + offset + towards_axle * 115, axle + offset + towards_axle * 140))
        bracket = [(-105, 669), (105, 669), (105, 590), (90, 566), (-90, 566), (-105, 590)]
        parts += [
            spring((side * JOURNAL_CENTRE, axle + offset, 0)),
            prism("spring_bracket", STEEL, "x", [(axle + offset + y, z) for y, z in bracket], across(-90, 90)),
            box("horn_guide", STEEL, across(-70, 70), guide, (430, 669)),
        ]
    # The inclined Lenoir link is on the bogie centre side only.
    link_top, link_bottom = axle - direction * 285, axle - direction * 235
    link = [(link_top - 26, 600), (link_top + 26, 600), (link_bottom + 26, 440), (link_bottom - 26, 440)]
    parts.append(prism("lenoir_link", STEEL, "x", link, across(92, 110)))
    return parts


def spring(centre, coils=5, outer_radius=98, groove_radius=76):
    bottom, top = SPRING_HEIGHTS
    pitch = (top - bottom) / coils
    profile = [(bottom, 0), (bottom, groove_radius)]
    for coil in range(coils):
        profile += [(bottom + (coil + 0.5) * pitch, outer_radius), (bottom + (coil + 1) * pitch, groove_radius)]
    return turned("spring", STEEL, "z", centre, profile + [(top, 0)], sides=10)


def brake_gear(axle, direction):
    """Shoes and hangers on one side of a wheelset, joined by a brake beam."""
    angles = [math.radians(angle) for angle in (-24, -8, 8, 24)]
    inner = [(WHEEL_RADIUS + 6, angle) for angle in angles]
    outer = [(WHEEL_RADIUS + 62, angle) for angle in reversed(angles)]
    shoe = [
        (axle + direction * radius * math.cos(angle), WHEEL_RADIUS - 20 + radius * math.sin(angle))
        for radius, angle in inner + outer
    ]
    beam_y = axle + direction * 535
    hanger = [
        (axle + direction * y, z) for y, z in ((455, 690), (505, 690), (565, 450), (560, 400), (505, 400), (490, 520))
    ]
    parts = [cylinder("brake_beam", STEEL, "x", (0, beam_y, 430), 32, -760, 760)]
    for side in (-1, 1):
        parts.append(prism("brake_shoe", STEEL, "x", shoe, sorted((side * 724, side * 804))))
        parts.append(prism("brake_hanger", STEEL, "x", hanger, sorted((side * 806, side * 826))))
    return parts


@model
def bogie():
    end_beam = mirrored([(220, 612), (660, 770), (915, 770), (915, 690), (645, 690), (220, 511)])
    parts = [
        side_frame(-1),
        side_frame(1),
        box("transom", STEEL, (-915, 915), (-225, 225), (490, 830)),
        turned("pivot_bowl", STEEL, "z", (0, 0, 0), [(830, 0), (830, 215), (925, 190), (925, 165), (895, 160), (895, 0)]),
    ]
    for side in (-1, 1):
        parts.append(box("side_bearer", STEEL, sorted((side * 780, side * 912)), (-110, 110), (830, 904)))
        parts.append(box("side_bearer_pad", STEEL, sorted((side * 795, side * 900)), (-125, 125), (904, 922)))
    for direction in (-1, 1):
        axle = direction * AXLE_POSITION
        parts.append(prism("end_beam", STEEL, "y", end_beam, sorted((direction * 1425, direction * 1485))))
        parts += brake_gear(axle, 1) + brake_gear(axle, -1)
        parts.append(bar("brake_pull_rod", STEEL, [(0, direction * 1435, 430), (0, direction * 225, 560)], 36))
    return assembly("bogie", parts)


if __name__ == "__main__":
    bogie()
