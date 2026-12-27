"""Unbranded platform furniture seen at Sète, Frontignan and Vic-Mireval. Sources and faces to write on: REFERENCES.md.

`x` runs along the platform, `b` is positive towards the front of the object, `h` is 0 on the ground.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import (  # noqa: E402
    APPEARANCES, ARRISES, Structure, arc, box, loft, pipe, polyhedron, prism, rivet, round_bar, swept, turned, upright,
)  # fmt: skip

APPEARANCES.update({
    "furniture_grey": ("#8F9698", 0.3, 0.5),
    "furniture_dark": ("#33383B", 0.2, 0.55),
    "bench_slats": ("#6E4A38", 0.0, 0.75),
    "sign_face": ("#1D2A44", 0.0, 0.5),
    "sign_frame": ("#A9AFB1", 0.3, 0.5),
    "machine_body": ("#4F6478", 0.1, 0.5),
    "machine_panel": ("#A9A9A6", 0.3, 0.45),
    "screen_dark": ("#10161A", 0.0, 0.15),
    "clock_dark": ("#1C2433", 0.0, 0.3),
    "clock_yellow": ("#D8CC52", 0.0, 0.5),
    "poster_blank": ("#DAD9D3", 0.0, 0.6),
    "fence_white": ("#D5D8D6", 0.1, 0.55),
    "lamp_glass": ("#E9E8DF", 0.0, 0.3),
})  # fmt: skip
ARRISES.update({
    "bench_slats": 0.007, "furniture_grey": 0.004, "furniture_dark": 0.004, "sign_frame": 0.004, "machine_body": 0.012,
    "machine_panel": 0.004, "screen_dark": 0.002, "fence_white": 0.004,
})  # fmt: skip
GREY, DARK = "furniture_grey", "furniture_dark"


def anchor_bolts(structure, half, height, material="galvanised_steel"):
    """Four bolts at the corners of a base plate."""
    for x in (-half, half):
        for b in (-half, half):
            structure.add(material, round_bar((x, b, height), (x, b, height + 0.014), 0.014, 6), round_bar((x, b, height), (x, b, height + 0.03), 0.007, 6))


def slatted_seat(structure, level, middle=(0, 0), length=1.6):
    x, b = middle
    across = (x - length / 2, x + length / 2)
    if level < 2:
        for index in range(4):
            left = b - 0.25 + index * 0.128
            structure.add("bench_slats", box(across, (left, left + 0.115), (0.41, 0.45)))
    else:
        structure.add("bench_slats", box(across, (b - 0.25, b + 0.25), (0.41, 0.45)))
    sides = 20 if level == 0 else 6
    for side in (-1, 1):
        foot = x + side * (length / 2 - 0.3)
        structure.add(DARK, round_bar((foot, b, 0), (foot, b, 0.41), 0.055, sides) if level < 2 else box((foot - 0.05, foot + 0.05), (b - 0.05, b + 0.05), (0, 0.41)))
        if level == 0:
            structure.add(DARK, box((foot - 0.03, foot + 0.03), (b - 0.2, b + 0.2), (0.375, 0.41)))
            structure.add(DARK, upright(foot, b, [(0, 0.075), (0.012, 0.075), (0.02, 0.058)], 20), upright(foot, b, [(0.355, 0.056), (0.375, 0.085)], 20))
            for index in range(4):
                for shift in (-0.018, 0.018):
                    structure.add("galvanised_steel", rivet((foot + shift, b - 0.192 + index * 0.128, 0.45), (0, 0, 1), 0.007, 8))


def bench(structure, level):
    slatted_seat(structure, level)
    if level == 0:
        ends = [(side * 0.55 + x, b) for side, start in ((1, -90), (-1, 90)) for x, b in arc((0, 0), 0.11, start, start + 180, 12)]
        structure.add(GREY, swept([(x, b, 0) for x, b in ends], (0, 0, 0.05)))
        rest = [(-0.17, 0.45), (0.17, 0.45), (0.17, 0.56), (0.155, 0.6), (0.12, 0.62), (-0.12, 0.62), (-0.155, 0.6), (-0.17, 0.56)]
        structure.add(DARK, prism("x", rest, (-0.02, 0.02)))
        structure.add("galvanised_steel", *(rivet((x, 0, 0.05), (0, 0, 1), 0.014, 8) for x in (-0.6, -0.3, 0, 0.3, 0.6)))
    elif level == 1:
        structure.add(GREY, box((-0.66, 0.66), (-0.11, 0.11), (0, 0.05)))


def lamp_post(structure, level):
    """Tapered post with a flat domed head, which lights towards the front."""
    sides = (24, 8, 3)[level]
    structure.add(GREY, upright(0, 0, [(0, 0.075), (4.95, 0.038)], sides), smooth=level < 2)
    if level == 2:
        structure.add(GREY, box((-0.13, 0.13), (-0.05, 0.6), (4.93, 5.01)))
        return
    structure.add(GREY, box((-0.15, 0.15), (-0.15, 0.15), (0, 0.03)))
    if level == 0:
        structure.add(GREY, upright(0, 0, [(0.03, 0.088), (0.05, 0.088), (0.075, 0.076)], 24), upright(0, 0, [(4.8, 0.044), (4.82, 0.05), (4.9, 0.05), (4.92, 0.044)], 24))
        anchor_bolts(structure, 0.115, 0.03)
        # Door of the fuse box, with its lock.
        shell = arc((0, 0), 0.0745, 60, 120, 6)
        structure.add(GREY, loft([[(x * grow, b * grow, height) for grow, points in ((1.03, shell), (0.95, shell[::-1])) for x, b in points] for height in (0.5, 0.95)]))
        structure.add("galvanised_steel", round_bar((0.02, 0.072, 0.72), (0.02, 0.079, 0.72), 0.008, 8))
        structure.add(GREY, turned((0, 0.02, 4.9), (0, 0.2, 4.965), [(0, 0.045), (0.6, 0.04), (1, 0.05)], 16))
    count = (36, 10)[level]
    ring = lambda grow, height: [(0.15 * grow * math.cos(a), 0.31 + 0.31 * grow * math.sin(a), height) for a in (2 * math.pi * step / count for step in range(count))]
    rings = [ring(1, 4.93), ring(0.96, 4.97), ring(0.62, 5.03)]
    if level == 0:
        rings = [ring(0.94, 4.922), ring(0.985, 4.926), ring(1, 4.938), ring(0.99, 4.955), ring(0.95, 4.973), ring(0.84, 4.997), ring(0.62, 5.02), ring(0.3, 5.03)]
    faces = [rings[0], rings[-1]]
    for low, high in zip(rings, rings[1:]):
        for step in range(count):
            after = (step + 1) % count
            faces += [[low[step], low[after], high[after]], [low[step], high[after], high[step]]]
    structure.add(GREY, polyhedron(faces), smooth=True)
    structure.add("lamp_glass", box((-0.09, 0.09), (0.12, 0.5), (4.915, 4.935)))


# Rectangle to write the station name on, on both sides: x, height, and distance of the face from the middle.
SIGN_FACE = ((-0.72, 0.72), (2.58, 2.92), 0.062)


def sign_frame(structure, level):
    (left, right), (low, high), depth = SIGN_FACE
    structure.add("sign_face", box((left, right), (-depth, depth), (low, high)))
    if level < 2:
        for across, heights in (((left - 0.03, right + 0.03), (low - 0.03, low)), ((left - 0.03, right + 0.03), (high, high + 0.03)),
                                ((left - 0.03, left), (low, high)), ((right, right + 0.03), (low, high))):  # fmt: skip
            structure.add("sign_frame", box(across, (-depth - 0.008, depth + 0.008), heights))
        structure.add("sign_frame", box((-0.13, 0.13), (-0.13, 0.13), (0, 0.02)))
    if level == 0:
        anchor_bolts(structure, 0.1, 0.02)
        structure.add("sign_frame", upright(0, 0, [(0.02, 0.058), (0.045, 0.058), (0.055, 0.046)], 20), upright(0, 0, [(low - 0.1, 0.046), (low - 0.09, 0.056), (low - 0.03, 0.056)], 20))
        for x in (left - 0.015, right + 0.015):
            for side in (-1, 1):
                structure.add("galvanised_steel", *(rivet((x, side * (depth + 0.008), height), (0, side, 0), 0.006, 8) for height in (low + 0.03, high - 0.03)))
    structure.add("sign_frame", round_bar((0, 0, 0), (0, 0, low - 0.02), 0.045, (20, 8, 4)[level]))


def ticket_machine(structure, level):
    half, depth, shoulder = 0.31, 0.24, 1.78
    crown = arc((0, 1.45), 0.4526, 46.8, 133.2, (18, 6, 2)[level])
    outline = [(-half, 0.1), (half, 0.1), *crown] if level < 2 else [(-half, 0), (half, 0), *crown]
    if level == 2:
        structure.add("machine_body", prism("b", outline, (-depth, depth)))
        structure.add("screen_dark", box((-0.2, 0.2), (depth, depth + 0.01), (1.1, 1.5)))
        return
    # The recess of the controls is a hole in a front shell, closed by a slanted panel.
    recess = [(-0.25, 0.98), (0.25, 0.98), (0.25, 1.52), (-0.25, 1.52)]
    slot = [(-0.19, 0.6), (0.19, 0.6), (0.19, 0.7), (-0.19, 0.7)]
    structure.add("machine_body", prism("b", outline, (-depth, 0.1)), prism("b", outline, (0.1, depth), [recess, slot]))
    structure.add(DARK, box((-half + 0.02, half - 0.02), (-depth + 0.02, depth - 0.03), (0, 0.1)))
    structure.add("machine_panel", prism("x", [(0.1, 0.98), (depth + 0.05, 0.98), (depth + 0.05, 1.03), (0.13, 1.12), (0.1, 1.12)], (-0.25, 0.25)))
    structure.add("machine_body", prism("x", [(0.1, 1.12), (0.16, 1.12), (0.11, 1.52), (0.1, 1.52)], (-0.249, 0.249)))
    structure.add("screen_dark", swept([(-0.15, 0.158, 1.17), (0.08, 0.158, 1.17), (0.08, 0.124, 1.44), (-0.15, 0.124, 1.44)], (0, -0.02, 0)))
    if level:
        return
    structure.add(DARK, box((-half - 0.004, half + 0.004), (-depth - 0.004, depth + 0.004), (shoulder - 0.09, shoulder - 0.08)))
    structure.add(DARK, box((-0.188, 0.188), (0.1, 0.115), (0.601, 0.699)))
    structure.add("machine_panel", box((0.12, 0.2), (0.12, 0.165), (1.22, 1.34)))
    on_shelf = lambda b: 1.03 + 0.09 * (depth + 0.05 - b) / (depth - 0.08)
    for row in range(4):
        for column in range(3):
            x, b = 0.12 + column * 0.03, 0.17 + row * 0.027
            structure.add("screen_dark", box((x, x + 0.02), (b, b + 0.018), (on_shelf(b) - 0.02, on_shelf(b) + 0.006)))
    structure.add("screen_dark", round_bar((0, 0.21, on_shelf(0.21) - 0.02), (0, 0.21, on_shelf(0.21) + 0.018), 0.045, 12))
    structure.add("screen_dark", box((-0.19, -0.08), (0.17, 0.25), (on_shelf(0.21) - 0.02, on_shelf(0.21) + 0.012)))
    # Frame of the screen, card slot, flap of the tickets, side panels, lock and air vents.
    tilt = lambda height: 0.158 - 0.034 * (height - 1.17) / 0.27
    for low, high, across in ((1.155, 1.17, (-0.165, 0.095)), (1.44, 1.455, (-0.165, 0.095)), (1.17, 1.44, (-0.165, -0.15)), (1.17, 1.44, (0.08, 0.095))):
        frame = [(tilt(low) + 0.006, low), (tilt(high) + 0.006, high), (tilt(high) - 0.02, high), (tilt(low) - 0.02, low)]
        structure.add(DARK, prism("x", frame, across))
    structure.add("screen_dark", box((0.13, 0.19), (0.16, 0.168), (1.27, 1.276)))
    structure.add("lamp_glass", box((0.13, 0.19), (0.16, 0.168), (1.3, 1.31)))
    structure.add("machine_panel", box((-0.17, 0.17), (0.112, 0.125), (0.62, 0.69)), round_bar((-0.1, 0.135, 0.625), (0.1, 0.135, 0.625), 0.008, 8))
    for side in (-1, 1):
        edge = side * half
        structure.add("machine_body", box(sorted((edge, edge + side * 0.004)), (-0.19, 0.19), (0.2, 1.62)))
        for index in range(8):
            height = 0.3 + 0.025 * index
            structure.add("screen_dark", box(sorted((edge, edge + side * 0.006)), (-0.12, 0.12), (height, height + 0.01)))
    structure.add("galvanised_steel", round_bar((0.27, depth, 0.85), (0.27, depth + 0.012, 0.85), 0.012, 12))
    structure.add(DARK, box((-0.3, 0.3), (depth - 0.02, depth + 0.004), (0.1, 0.13)))


def bin(structure, level):
    """Tapered bin made of upright bars around a pale bag, with an open lid."""
    if level == 2:
        structure.add(DARK, upright(0, 0, [(0.04, 0.15), (0.8, 0.25)], 6))
        structure.add(GREY, upright(0, 0, [(0.8, 0.27), (0.95, 0.24)], 6))
        return
    sides = (24, 8)[level]
    structure.add(DARK, upright(0, 0, [(0, 0.17), (0.05, 0.17)], sides))
    structure.add("poster_blank", upright(0, 0, [(0.06, 0.12), (0.78, 0.2)], sides // (1 if level == 0 else 2)))
    for index in range(sides):
        a = 2 * math.pi * index / sides
        at = lambda radius, height: (radius * math.cos(a), radius * math.sin(a), height)
        for low, high in ((at(0.15, 0.04), at(0.215, 0.45)), (at(0.215, 0.45), at(0.245, 0.82))) if level == 0 else ((at(0.15, 0.04), at(0.245, 0.82)),):
            structure.add(DARK, round_bar(low, high, 0.011 if level == 0 else 0.016, 8 if level == 0 else 4))
    ring = [(0.26 * math.cos(2 * math.pi * i / sides), 0.26 * math.sin(2 * math.pi * i / sides), 0.8) for i in range(sides)]
    hole = [(x * 0.55, b * 0.55, h) for x, b, h in ring]
    if level:
        structure.add(GREY, swept(ring, (0, 0, 0.11), [hole]))
        return
    # Turned lid, open in the middle, and the hoops that hold the bars.
    lid = [(0.26, 0.795), (0.27, 0.8), (0.272, 0.85), (0.262, 0.89), (0.235, 0.908), (0.19, 0.912), (0.15, 0.905), (0.143, 0.895), (0.143, 0.86), (0.2, 0.8)]
    count = 32
    rings = [[(radius * math.cos(a), radius * math.sin(a), height) for radius, height in lid] for a in (2 * math.pi * k / count for k in range(count))]
    faces = []
    for index, here in enumerate(rings):
        there = rings[(index + 1) % count]
        faces += [[here[k], here[(k + 1) % len(lid)], there[(k + 1) % len(lid)], there[k]] for k in range(len(lid))]
    structure.add(GREY, polyhedron(faces))
    for height, radius in ((0.1, 0.158), (0.45, 0.212), (0.76, 0.238)):
        hoop = [(radius * math.cos(a), radius * math.sin(a), height) for a in (2 * math.pi * k / 24 for k in range(25))]
        structure.add(DARK, pipe(hoop, 0.007, 6))
    structure.add(DARK, upright(0, 0, [(0, 0.09), (0.06, 0.09)], 20))


def clock(structure, level):
    """Double-sided clock on a post, stopped at ten past ten."""
    centre, radius = 3.15, 0.35
    sides = (48, 16, 6)[level]
    structure.add(GREY, round_bar((0, 0, 0), (0, 0, centre - radius + 0.03), 0.05, (20, 8, 3)[level]))
    disc = lambda size: arc((0, centre), size, 0, 360 * (1 - 1 / sides), sides - 1)
    structure.add("clock_dark", prism("b", disc(radius - 0.03), (-0.085, 0.085)))
    if level == 2:
        return
    structure.add(DARK, prism("b", disc(radius), (-0.095, 0.095), [disc(radius - 0.031)]))
    if level == 0:
        structure.add(GREY, box((-0.15, 0.15), (-0.15, 0.15), (0, 0.02)))
        anchor_bolts(structure, 0.115, 0.02)
        structure.add(GREY, upright(0, 0, [(0.02, 0.064), (0.05, 0.064), (0.065, 0.051)], 20), upright(0, 0, [(centre - radius - 0.12, 0.051), (centre - radius - 0.1, 0.07), (centre - radius + 0.02, 0.07)], 20))
        for side in (-1, 1):
            rim = [(x, side * 0.095, height) for x, height in arc((0, centre), radius - 0.016, 0, 360, 48)]
            structure.add(DARK, pipe(rim, 0.015, 8))
            for minute in range(60):
                if minute % 5:
                    a = math.radians(6 * minute)
                    structure.add("clock_yellow", round_bar((0.275 * math.sin(a), side * 0.086, centre + 0.275 * math.cos(a)), (0.29 * math.sin(a), side * 0.086, centre + 0.29 * math.cos(a)), 0.003, 4))
            structure.add("clock_yellow", round_bar((0, side * 0.085, centre), (0, side * 0.1, centre), 0.02, 16))
    for side in (-1, 1):
        # On each side the clock is read from the left to the right of its own viewer.
        at = lambda degrees, size, proud: (side * size * math.sin(math.radians(degrees)), side * proud, centre + size * math.cos(math.radians(degrees)))
        for hour in range(12 if level == 0 else 0):
            structure.add("clock_yellow", round_bar(at(30 * hour, 0.23, 0.086), at(30 * hour, 0.29, 0.086), 0.009, 4))
        for degrees, length, width in ((305, 0.16, 0.016), (60, 0.25, 0.012)):
            structure.add("clock_yellow", round_bar(at(degrees + 180, 0.04, 0.09), at(degrees, length, 0.09), width, 4))


FENCE_PITCH, FENCE_HEIGHT = 2.5, 1.8


def fence(structure, level):
    """One post and the welded mesh up to the next post. Repeat every 2.5 m along x."""
    structure.add("fence_white", box((-0.03, 0.03), (-0.03, 0.03), (0, FENCE_HEIGHT + 0.05)))
    span, heights = (0.03, FENCE_PITCH - 0.03), (0.05, FENCE_HEIGHT)
    if level:
        for index in range((5, 4)[level - 1]):
            height = 0.1 + index * (1.7 / (4, 3)[level - 1])
            structure.add("fence_white", round_bar((span[0], 0, height), (span[1], 0, height), 0.012, 3))
        for index in range((12, 0)[level - 1]):
            x = 0.2 + index * 0.195
            structure.add("fence_white", round_bar((x, 0, heights[0]), (x, 0, heights[1]), 0.007, 3))
        return
    for index in range(24):
        x = 0.08 + index * 0.1017
        structure.add("fence_white", round_bar((x, 0, heights[0]), (x, 0, heights[1]), 0.004, 5))
    for index in range(10):
        height = 0.08 + index * 0.186
        for side in (-1, 1):
            structure.add("fence_white", round_bar((span[0], side * 0.007, height), (span[1], side * 0.007, height), 0.005, 5))
    # Cap, foot and clips of the post.
    structure.add("fence_white", box((-0.036, 0.036), (-0.036, 0.036), (FENCE_HEIGHT + 0.04, FENCE_HEIGHT + 0.056)), box((-0.07, 0.07), (-0.07, 0.07), (0, 0.01)))
    anchor_bolts(structure, 0.052, 0.01)
    for height in (0.3, 0.95, 1.6):
        structure.add("galvanised_steel", box((0.028, 0.06), (-0.018, 0.018), (height - 0.02, height + 0.02)))
        structure.add("galvanised_steel", round_bar((0.045, 0.018, height), (0.045, 0.026, height), 0.008, 6))


# Blank poster of the glass shelter, on its -x end: b, height.
SHELTER_POSTER = ((-0.45, 0.45), (0.75, 1.95))


def glass_shelter(structure, level):
    """White framed shelter, open in the middle of the side that faces the track."""
    half, rear, front, top = 2.0, -1.0, 1.0, 2.35
    frame = "painted_steel_white"
    structure.add(frame, prism("x", [(rear - 0.35, top), (front + 0.55, top + 0.08), (front + 0.55, top + 0.18), (rear - 0.35, top + 0.13)], (-half - 0.4, half + 0.4)))
    glass = [((-half, half), (rear, rear)), ((-half, -half), (rear, front)), ((half, half), (rear, front)),
             ((-half, -0.75), (front, front)), ((0.75, half), (front, front))]  # fmt: skip
    for (x0, x1), (b0, b1) in glass:
        thin = 0.006 if level < 2 else 0.01
        x, b = ((x0, x1), (b0 - thin, b0 + thin)) if b0 == b1 else ((x0 - thin, x0 + thin), (b0, b1))
        structure.add("glass", box(x, b, (0.08, top)))
        if level < 2:
            edge = 0.03
            x, b = ((x0, x1), (b0 - edge, b0 + edge)) if b0 == b1 else ((x0 - edge, x0 + edge), (b0, b1))
            structure.add(frame, box(x, b, (0, 0.08)))
            if level == 0:
                structure.add(frame, box(x, b, (top - 0.06, top + 0.03)))
    if level == 2:
        return
    for x, b in ((-half, rear), (half, rear), (-half, front), (half, front), (-0.75, front), (0.75, front), (0, rear)):
        structure.add(frame, box((x - 0.035, x + 0.035), (b - 0.035, b + 0.035), (0, top + 0.03)))
    (b0, b1), heights = SHELTER_POSTER
    structure.add(frame, box((-half - 0.05, -half + 0.05), (b0 - 0.05, b1 + 0.05), (heights[0] - 0.05, heights[1] + 0.05)))
    structure.add("poster_blank", box((-half - 0.055, -half + 0.055), (b0, b1), heights))
    if level == 0:
        shelter_details(structure, half, rear, front, top)
    for x in (-0.95, 0.95) if level == 0 else (0,):
        slatted_seat(structure, level, (x, rear + 0.4), 1.6)


def shelter_details(structure, half, rear, front, top):
    """Rafters, gutter, light, base plates, clamps of the glass, and the bands that make it visible."""
    frame = "painted_steel_white"
    for x in (-half, -0.75, 0.75, half):
        structure.add(frame, prism("x", [(rear - 0.3, top - 0.05), (front + 0.5, top + 0.02), (front + 0.5, top + 0.08), (rear - 0.3, top + 0.03)], (x - 0.025, x + 0.025)))
    gutter = arc((rear - 0.4, top + 0.1), 0.05, 180, 360, 8) + arc((rear - 0.4, top + 0.1), 0.042, 360, 180, 8)
    structure.add("zinc", prism("x", gutter, (-half - 0.4, half + 0.4)))
    structure.add("zinc", pipe([(half, rear - 0.4, top + 0.06), (half, rear - 0.4, top - 0.05), (half, rear - 0.08, top - 0.25), (half, rear - 0.08, 0.02)], 0.025, 10))
    structure.add(frame, box((-0.7, 0.7), (-0.05, 0.05), (top - 0.02, top + 0.06)))
    structure.add("lamp_glass", box((-0.66, 0.66), (-0.035, 0.035), (top - 0.03, top - 0.018)))
    for x, b in ((-half, rear), (half, rear), (-half, front), (half, front), (-0.75, front), (0.75, front), (0, rear)):
        structure.add(frame, box((x - 0.075, x + 0.075), (b - 0.075, b + 0.075), (0, 0.012)))
        for dx in (-0.055, 0.055):
            for db in (-0.055, 0.055):
                structure.add("galvanised_steel", rivet((x + dx, b + db, 0.012), (0, 0, 1), 0.01, 6))
    for x in (-1.96, -0.04, 0.04, 1.96):
        for height in (0.4, 1.2, 2.0):
            structure.add("galvanised_steel", box((x - 0.025, x + 0.025), (rear - 0.016, rear + 0.016), (height - 0.02, height + 0.02)))
    for height in (1.0, 1.5):
        for index in range(18):
            for side in (-1, 1):
                x = side * (0.12 + 0.105 * index)
                structure.add("sign_letters", box((x - 0.03, x + 0.03), (rear - 0.0075, rear + 0.0075), (height, height + 0.04)))


PIECES = (bench, lamp_post, sign_frame, ticket_machine, bin, clock, fence, glass_shelter)


def furniture(piece):
    def at_level(level):
        structure = Structure(f"platform_furniture_{piece.__name__}", level)
        piece(structure, level)
        return structure

    return at_level


MODELS = {f"platform_furniture_{piece.__name__}": furniture(piece) for piece in PIECES}
