"""Top of Mont Saint-Clair at Sète: chapel of Notre-Dame-de-la-Salette with its bell tower, and the presbytery.

Seen from 1 km below. Sources: REFERENCES.md. `h` 0 on the square, `x` from the chapel to the presbytery.
"""

import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "sete_station")]
from structure_document import publish  # noqa: E402
from structure_shapes import APPEARANCES, Structure, box, prism, round_bar, upright  # noqa: E402

APPEARANCES.update({
    "summit_render": ("#DCCFB8", 0.0, 0.92),
    "summit_wall": ("#BDB4A2", 0.0, 0.94),
    "summit_stone": ("#C9B596", 0.0, 0.93),
    "clay_tiles": ("#B06A4A", 0.0, 0.9),
})  # fmt: skip
FOOT = -3.0


def windows(structure, axis, face, out, places, heights, half=0.5):
    if structure.level == 2:
        return
    depth = sorted((face - out * 0.05, face + out * 0.04))
    frame = sorted((face - out * 0.05, face + out * 0.02))
    for place in places:
        for low, high in heights:
            for material, grow, span in (("painted_steel_white", 0.14, frame), ("window_dark", 0.0, depth)):
                if grow and structure.level:
                    continue
                across = (place - half - grow, place + half + grow)
                structure.add(material, box(*((across, span) if axis == "b" else (span, across)), (low - grow, high + grow)), plain=True)


def saint_clair_summit(level):
    structure = Structure("saint_clair_summit", level)
    render, wall = "summit_render", "summit_wall"
    # Presbytery: three storeys under a flat roof with a railing.
    xs, bs = (1.6, 17.2), (-4.4, 4.2)
    structure.add(render, box(xs, bs, (FOOT, 11.0)))
    structure.add("concrete", box((xs[0] - 0.8, xs[1] + 0.8), (bs[0] - 0.8, bs[1] + 0.8), (11.0, 11.25)))
    for face, out in ((bs[0], -1), (bs[1], 1)):
        windows(structure, "b", face, out, (4.4, 9.4, 14.4), ((1.4, 3.0), (5.0, 6.7), (8.3, 9.9)))
    windows(structure, "x", xs[1], 1, (-2.0, 2.0), ((5.4, 6.9), (8.3, 9.9)))
    if level == 0:
        structure.add("painted_steel_white", box((10.5, 16.4), (bs[0] - 0.08, bs[0] + 0.05), (0.4, 3.0)), plain=True)
        structure.add("concrete", box((9.8, 17.0), (bs[0] - 0.9, bs[0]), (3.2, 3.4)))
        for b in (bs[0] - 0.5, bs[1] + 0.5):
            for height in (11.75, 12.25):
                structure.add("painted_steel_white", round_bar((xs[0] - 0.5, b, height), (xs[1] + 0.5, b, height), 0.03, 5))
            for index in range(9):
                x = xs[0] - 0.5 + 16.6 * index / 8
                structure.add("painted_steel_white" if index % 2 else render, box((x - 0.1, x + 0.1), (b - 0.1, b + 0.1), (11.25, 12.3)), plain=True)
        structure.add(render, box((8.4, 9.4), (-0.6, 0.4), (11.25, 12.7)))
    # Wing behind it, on two levels, and the long low building of the entrance.
    structure.add(wall, box((-0.6, 7.2), (4.2, 20.0), (FOOT, 7.0)), box((7.2, 13.0), (4.2, 20.4), (FOOT, 6.1)))
    structure.add(wall, prism("x", [(-5.4, FOOT), (3.6, FOOT), (3.6, 3.9), (-5.4, 5.2)], (17.2, 40.0)), prism("b", [(31.4, FOOT), (39.4, FOOT), (39.4, 5.1), (31.4, 3.7)], (3.6, 20.0)), plain=True)
    windows(structure, "b", -5.4, -1, (20.5, 25.0, 34.5, 37.8), ((1.2, 2.9),), 0.55)
    windows(structure, "x", 40.0, 1, (-3.4,), ((1.2, 3.0),), 0.5)
    windows(structure, "x", 39.4, 1, (5.5, 8.2, 10.8, 14.0), ((1.0, 3.0),), 0.45)
    if level < 2:
        structure.add("clay_tiles", box((28.2, 30.6), (-6.1, -5.3), (3.0, 3.15)))
        structure.add("concrete", box((33.6, 34.2), (21.2, 21.8), (FOOT, 14.0)))
    # Chapel: two parallel roofs of tiles.
    for x0, x1, b0, b1, eave, ridge in ((-22.4, -5.6, -13.8, 2.6, 4.2, 6.7), (-18.6, -6.4, 2.6, 6.2, 3.6, 5.4)):
        middle = (x0 + x1) / 2 + 0.6
        structure.add(render, prism("b", [(x0, FOOT), (x1, FOOT), (x1, eave), (middle, ridge - 0.2), (x0, eave)], (b0, b1)), plain=True)
        for edge, side in ((x0, -1), (x1, 1)):
            structure.add("clay_tiles", prism("b", [(middle, ridge), (edge + side * 0.4, eave - 0.1), (edge + side * 0.4, eave - 0.28), (middle, ridge - 0.2)], (b0 - 0.35, b1 + 0.35)), plain=True)
    windows(structure, "x", -5.6, 1, (-10.4, -8.9, -7.4, -2.0, -0.5), ((1.4, 2.9),), 0.32)
    windows(structure, "b", -13.8, -1, (-17.5, -13.4, -9.5), ((1.2, 3.2),), 0.4)
    # Bell tower: a round-topped pillar with a statue, and its lower half beside it.
    sides = (12, 8, 6)[level]
    structure.add("summit_stone", upright(-12.2, 1.8, [(FOOT, 1.45), (9.6, 1.4), (9.7, 1.52), (10.0, 1.52), (10.1, 1.3), (11.6, 1.18), (12.6, 0.85), (13.1, 0.45), (13.3, 0.3)], sides))
    structure.add("summit_stone", box((-11.4, -9.7), (1.1, 2.6), (FOOT, 8.0)))
    if level < 2:
        structure.add("painted_steel_dark", upright(-12.2, 1.8, [(13.25, 0.3), (13.5, 0.3), (13.7, 0.34), (14.5, 0.22), (14.65, 0.1), (14.8, 0.14), (15.0, 0.05)], 8))
        for b in (0.72, 2.88):
            structure.add("window_dark", box((-12.55, -11.85), (b - 0.12, b + 0.12), (10.2, 11.6)), plain=True)
    return structure


MODELS = {"saint_clair_summit": saint_clair_summit}

if __name__ == "__main__":
    publish(MODELS)
