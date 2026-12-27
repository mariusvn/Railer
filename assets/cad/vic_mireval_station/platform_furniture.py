"""Unbranded platform furniture seen at Sète, Frontignan and Vic-Mireval. Sources and faces to write on: REFERENCES.md.

`x` runs along the platform, `b` is positive towards the front of the object, `h` is 0 on the ground.
"""

import math
import sys
from pathlib import Path

from cad import export, model

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import APPEARANCES, Structure, arc, box, polyhedron, prism, round_bar, swept, upright  # noqa: E402

RAW_EXPORTS = Path(__file__).resolve().parents[3] / "build/cad"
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
GREY, DARK = "furniture_grey", "furniture_dark"


def slatted_seat(structure, level, middle=(0, 0), length=1.6):
    x, b = middle
    across = (x - length / 2, x + length / 2)
    if level < 2:
        for index in range(4):
            left = b - 0.25 + index * 0.128
            structure.add("bench_slats", box(across, (left, left + 0.115), (0.41, 0.45)))
    else:
        structure.add("bench_slats", box(across, (b - 0.25, b + 0.25), (0.41, 0.45)))
    sides = 8 if level == 0 else 4
    for side in (-1, 1):
        foot = x + side * (length / 2 - 0.3)
        structure.add(DARK, round_bar((foot, b, 0), (foot, b, 0.41), 0.055, sides) if level < 2 else box((foot - 0.05, foot + 0.05), (b - 0.05, b + 0.05), (0, 0.41)))
        if level == 0:
            structure.add(DARK, box((foot - 0.03, foot + 0.03), (b - 0.2, b + 0.2), (0.375, 0.41)))


def bench(structure, level):
    slatted_seat(structure, level)
    if level == 0:
        ends = [(side * 0.55 + x, b) for side, start in ((1, -90), (-1, 90)) for x, b in arc((0, 0), 0.11, start, start + 180, 6)]
        structure.add(GREY, swept([(x, b, 0) for x, b in ends], (0, 0, 0.05)))
        structure.add(DARK, box((-0.02, 0.02), (-0.17, 0.17), (0.45, 0.62)))
    elif level == 1:
        structure.add(GREY, box((-0.66, 0.66), (-0.11, 0.11), (0, 0.05)))


def lamp_post(structure, level):
    """Tapered post with a flat domed head, which lights towards the front."""
    sides = (10, 6, 3)[level]
    structure.add(GREY, upright(0, 0, [(0, 0.075), (4.95, 0.038)], sides), smooth=level < 2)
    if level == 2:
        structure.add(GREY, box((-0.13, 0.13), (-0.05, 0.6), (4.93, 5.01)))
        return
    structure.add(GREY, box((-0.15, 0.15), (-0.15, 0.15), (0, 0.03)))
    count = (16, 8)[level]
    ring = lambda grow, height: [(0.15 * grow * math.cos(a), 0.31 + 0.31 * grow * math.sin(a), height) for a in (2 * math.pi * step / count for step in range(count))]
    rings = [ring(1, 4.93), ring(0.96, 4.97), ring(0.62, 5.03)]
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
    structure.add("sign_frame", round_bar((0, 0, 0), (0, 0, low - 0.02), 0.045, (12, 6, 4)[level]))


def ticket_machine(structure, level):
    half, depth, shoulder = 0.31, 0.24, 1.78
    crown = arc((0, 1.45), 0.4526, 46.8, 133.2, (10, 4, 2)[level])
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


def bin(structure, level):
    """Tapered bin made of upright bars around a pale bag, with an open lid."""
    if level == 2:
        structure.add(DARK, upright(0, 0, [(0.04, 0.15), (0.8, 0.25)], 6))
        structure.add(GREY, upright(0, 0, [(0.8, 0.27), (0.95, 0.24)], 6))
        return
    sides = (16, 8)[level]
    structure.add(DARK, upright(0, 0, [(0, 0.17), (0.05, 0.17)], sides))
    structure.add("poster_blank", upright(0, 0, [(0.06, 0.12), (0.78, 0.2)], sides // 2))
    for index in range(sides):
        a = 2 * math.pi * index / sides
        at = lambda radius, height: (radius * math.cos(a), radius * math.sin(a), height)
        for low, high in ((at(0.15, 0.04), at(0.215, 0.45)), (at(0.215, 0.45), at(0.245, 0.82))) if level == 0 else ((at(0.15, 0.04), at(0.245, 0.82)),):
            structure.add(DARK, round_bar(low, high, 0.016, 4))
    ring = [(0.26 * math.cos(2 * math.pi * i / sides), 0.26 * math.sin(2 * math.pi * i / sides), 0.8) for i in range(sides)]
    hole = [(x * 0.55, b * 0.55, h) for x, b, h in ring]
    structure.add(GREY, swept(ring, (0, 0, 0.11), [hole]))


def clock(structure, level):
    """Double-sided clock on a post, stopped at ten past ten."""
    centre, radius = 3.15, 0.35
    sides = (28, 12, 6)[level]
    structure.add(GREY, round_bar((0, 0, 0), (0, 0, centre - radius + 0.03), 0.05, (12, 6, 3)[level]))
    disc = lambda size: arc((0, centre), size, 0, 360 * (1 - 1 / sides), sides - 1)
    structure.add("clock_dark", prism("b", disc(radius - 0.03), (-0.085, 0.085)))
    if level == 2:
        return
    structure.add(DARK, prism("b", disc(radius), (-0.095, 0.095), [disc(radius - 0.031)]))
    if level == 0:
        structure.add(GREY, box((-0.15, 0.15), (-0.15, 0.15), (0, 0.02)))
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
        structure.add("fence_white", round_bar((x, 0, heights[0]), (x, 0, heights[1]), 0.004, 3))
    for index in range(10):
        height = 0.08 + index * 0.186
        for side in (-1, 1):
            structure.add("fence_white", round_bar((span[0], side * 0.007, height), (span[1], side * 0.007, height), 0.005, 3))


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
    for x in (-0.95, 0.95) if level == 0 else (0,):
        slatted_seat(structure, level, (x, rear + 0.4), 1.6)


PIECES = (bench, lamp_post, sign_frame, ticket_machine, bin, clock, fence, glass_shelter)

if __name__ == "__main__":
    for piece in PIECES:
        name = f"platform_furniture_{piece.__name__}"
        for level, suffix in enumerate(("", "_lod1", "_lod2")):
            structure = Structure(name)
            piece(structure, level)
            export(model(structure.assembly(), name=name + suffix), RAW_EXPORTS / f"{name}{suffix}.glb")
