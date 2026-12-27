"""Fittings of a door leaf, on its outer face."""

from .detail_shapes import chamfered_box, rounded_outline, spindle
from .exterior import key_latch, knots_between, place, rounded_moulding
from .body_shape import half_width
from .lettering import stroke, text
from .train_dimensions import *


def door_leaf_details(mesh, first, last, glass, meeting_edge, is_rear, reading, passenger_class):
    parts = [("window_gasket", 26, 0), ("window_gasket", 24, -5), ("window_gasket", 4, -6), ("window_gasket", -7, -3), ("window_gasket", -9, 13)]
    rounded_moulding(mesh, glass, 60, parts, steps=6)
    low, high = DOOR_HEIGHTS
    edge, outwards = (first, 1) if is_rear else (last, -1)
    heights = [low, *knots_between(low, high), high]
    for bottom, top in zip(heights, heights[1:]):
        rows = ((0, 4), (20, 4), (24, 0))
        for (near, lift), (far, second_lift) in zip(rows, rows[1:]):
            points = [(edge + outwards * near, bottom, lift), (edge + outwards * far, bottom, second_lift), (edge + outwards * far, top, second_lift), (edge + outwards * near, top, lift)]
            points = [place(s, z, -depth) for s, z, depth in points]
            mesh.patch("door_seal", points if outwards > 0 else points[::-1])
    # Kick plate.
    plate = [(first + 34, 566), (last - 34, 566), (last - 34, 690), (first + 34, 690)]
    mesh.patch("tread_aluminium", [place(s, z, -1.2) for s, z in plate])
    for s in (first + 48, last - 48):
        for z in (580, 676):
            x = half_width(z) + 1
            spindle(mesh, "galvanised", (x - 1, s, z), (x + 2, s, z), [(0, 6), (3, 5)], 6, is_open=True)
    # Opening button in its ring, with raised arrows.
    s = edge + outwards * 90
    z = 1580
    x = half_width(z)
    spindle(mesh, "window_frame", (x - 2, s, z), (x + 9, s, z), [(0, 47), (8, 47), (11, 43)], 24, is_open=True)
    spindle(mesh, "marking_white", (x + 6, s, z), (x + 12, s, z), [(0, 38), (4, 38), (5, 36)], 24, is_open=True)
    spindle(mesh, "button_green", (x + 8, s, z), (x + 16, s, z), [(0, 29), (6, 29), (8, 26)], 20, is_open=True)
    on_button = lambda a, b, depth: (x + 16.6, a, b)
    for direction in (-1, 1):
        stroke(mesh, "marking_white", on_button, [(s + direction * 6, z + 9), (s + direction * 15, z), (s + direction * 6, z - 9)], 4)
    # Finger cup and square key below the button.
    parts = [("window_frame", 8, 0), ("window_frame", 7, -4), ("window_frame", 0, -4), ("window_frame", -5, 14)]
    cup = (s - 24, s + 24, 1330, 1470)
    rounded_moulding(mesh, cup, 20, parts, steps=3)
    mesh.patch("body_seam", [place(a, b, -0.6) for a, b in rounded_outline(cup[0] + 5, cup[1] - 5, cup[2] + 5, cup[3] - 5, 16, 3)])
    key_latch(mesh, s, 1255, 17)
    text(mesh, place, (glass[0] + glass[1]) / 2, 2560, 130, passenger_class, "marking_white", reading, weight=1.1)
    # Top guide of the leaf.
    x = half_width(3098)
    chamfered_box(mesh, "gutter_aluminium", (x - 4, x + 5), (first + 60, last - 60), (3090, 3106), 2)
