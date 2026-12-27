"""Generic arch footbridge standing where the 2024 footbridge of Sète does.

The real one is protected by its architect's rights, so only its position, span, width and heights are kept:
plain rectangular arches, plain screens, straight stairs and glazed boxes for the lifts. See REFERENCES.md.

`x` and `b` are measured from the middle of the main span, `h` from the top of the rail.
"""

from pathlib import Path

from cad import export, model

from structure_shapes import Structure, beam, box, prism, railing, round_bar

RAW_EXPORTS = Path(__file__).resolve().parents[3] / "build/cad"

HALF_SPAN = 35.5
DECK = 8.4
HALF_WIDTH, ARCH_LINE = 2.0, 2.35
ARCH_FOOT, ARCH_TOP = 7.6, 14.6
SIDE_PLATFORM, FORECOURT, NORTH_GROUND = 0.55, 0.4, 0.4
WHITE, DARK = "painted_steel_white", "painted_steel_dark"
# Middle of each lift across the tracks, with the level it starts from.
LIFTS = ((36.2, FORECOURT), (17.75, SIDE_PLATFORM), (4.25, SIDE_PLATFORM), (-37.2, NORTH_GROUND))


def arch_height(b):
    return ARCH_TOP - (ARCH_TOP - ARCH_FOOT) * (b / HALF_SPAN) ** 2


def main_span(structure, level):
    steps = (20, 10, 6)[level]
    stations = [HALF_SPAN * (2 * index / steps - 1) for index in range(steps + 1)]
    outline = [(b, arch_height(b) + 0.25) for b in stations] + [(b, arch_height(b) - 0.25) for b in reversed(stations)]
    for side in (-1, 1):
        across = (side * ARCH_LINE - 0.16, side * ARCH_LINE + 0.16)
        structure.add(WHITE, prism("x", outline, across), box(across, (-HALF_SPAN, HALF_SPAN), (DECK - 0.75, DECK + 0.05)))
        if level < 2:
            for index in range(1, 12 if level == 0 else 6):
                b = HALF_SPAN * (index / (6 if level == 0 else 3) - 1)
                if arch_height(b) > DECK + 1:
                    structure.add(WHITE, round_bar((side * ARCH_LINE, b, DECK), (side * ARCH_LINE, b, arch_height(b)), 0.03, 4))
        screen = side * (HALF_WIDTH + 0.02)
        structure.add("steel_mesh", box((screen - 0.01, screen + 0.01), (-22, 32), (DECK + 0.1, DECK + 2.3)))
        if level == 0:
            for index in range(28):
                structure.add(DARK, box((screen - 0.04, screen + 0.04), (-22.04 + 2 * index, -21.96 + 2 * index), (DECK, DECK + 2.35)))
            rail = side * (HALF_WIDTH - 0.12)
            structure.add(DARK, *railing([(rail, -HALF_SPAN, DECK), (rail, HALF_SPAN, DECK)], spacing=3))
    structure.add("concrete", box((-HALF_WIDTH, HALF_WIDTH), (-HALF_SPAN, HALF_SPAN), (DECK - 0.25, DECK)))
    if level < 2:
        for b in (-21, -10.5, 0, 10.5, 21):
            structure.add(WHITE, round_bar((-ARCH_LINE, b, arch_height(b)), (ARCH_LINE, b, arch_height(b)), 0.09, 6 if level == 0 else 4))
        for index in range(11):
            b = -33 + 6.6 * index
            structure.add(WHITE, box((-ARCH_LINE, ARCH_LINE), (b - 0.1, b + 0.1), (DECK - 0.7, DECK - 0.24)))
    for b in (-HALF_SPAN + 0.4, HALF_SPAN - 0.4):
        for x in (-ARCH_LINE, ARCH_LINE):
            structure.add(WHITE, box((x - 0.25, x + 0.25), (b - 0.25, b + 0.25), (0, DECK - 0.7)))


def flight(structure, top, bottom, width, level):
    """Straight flight of stairs between two points of its centre line."""
    run = ((bottom[0] - top[0]) ** 2 + (bottom[1] - top[1]) ** 2) ** 0.5
    along = ((bottom[0] - top[0]) / run, (bottom[1] - top[1]) / run)
    side = (-along[1], along[0])
    shifted = lambda point, offset, drop=0: (point[0] + side[0] * offset, point[1] + side[1] * offset, point[2] - drop)
    if level == 2:
        structure.add(DARK, beam(shifted(top, 0, 0.1), shifted(bottom, 0, 0.1), width, 0.2, (*side, 0)))
        return
    for edge in (-width / 2, width / 2):
        structure.add(DARK, beam(shifted(top, edge, 0.12), shifted(bottom, edge, 0.12), 0.06, 0.32, (*side, 0)))
        points = [shifted(top, edge), shifted(bottom, edge)]
        structure.add(DARK, *railing(points, spacing=0.8 if level == 0 else 0, rails=(1.0, 0.5) if level == 0 else (1.0,)))
    if level == 1:
        structure.add(DARK, beam(shifted(top, 0, 0.1), shifted(bottom, 0, 0.1), width, 0.05, (*side, 0)))
        return
    steps = round((top[2] - bottom[2]) / 0.17)
    for index in range(steps):
        share = (index + 0.5) / steps
        centre = tuple(high + (low - high) * share for high, low in zip(top, bottom))
        half = run / steps / 2 + 0.02
        start = (centre[0] - along[0] * half, centre[1] - along[1] * half, centre[2])
        end = (centre[0] + along[0] * half, centre[1] + along[1] * half, centre[2])
        structure.add("concrete", beam(start, end, width - 0.05, 0.05, (*side, 0)))


def landing(structure, x_range, b_range, height, level, open_sides=""):
    structure.add(DARK, box(x_range, b_range, (height - 0.2, height)))
    if level:
        return
    (x0, x1), (b0, b1) = x_range, b_range
    sides = {"w": [(x0, b0), (x0, b1)], "e": [(x1, b0), (x1, b1)], "n": [(x0, b0), (x1, b0)], "s": [(x0, b1), (x1, b1)]}
    for name, line in sides.items():
        if name not in open_sides:
            structure.add(DARK, *railing([(*point, height) for point in line], spacing=0.7))


def end_stairs(structure, level):
    # North: two straight flights in line with the span.
    flight(structure, (0, -HALF_SPAN, DECK), (0, -44.3, 4.5), 3.8, level)
    landing(structure, (-1.9, 1.9), (-46.0, -44.3), 4.5, level, "ns")
    flight(structure, (0, -46.0, 4.5), (0, -55.0, NORTH_GROUND), 3.8, level)
    # Town side: one flight, then a turn towards the forecourt.
    flight(structure, (0, HALF_SPAN, DECK), (0, 42.6, 4.9), 3.8, level)
    landing(structure, (-1.9, 1.9), (42.6, 46.2), 4.9, level, "nse")
    flight(structure, (1.0, 46.6, 4.9), (7.9, 52.0, FORECOURT), 3.8, level)
    for x, b, top in ((-1.7, -45.2, 4.4), (1.7, -45.2, 4.4), (-1.7, 44.4, 4.8), (1.7, 44.4, 4.8)):
        structure.add(DARK, box((x - 0.12, x + 0.12), (b - 0.12, b + 0.12), (0, top)))


def platform_stairs(structure, level, b, upper_side):
    """Lower flight towards the bridge, upper flight back to a balcony level with the deck."""
    half, lane = 0.8, upper_side * 1.75
    lanes = sorted((b - upper_side * half, b + lane + upper_side * half))
    flight(structure, (-2.5, b, 4.7), (-11.2, b, SIDE_PLATFORM), 1.6, level)
    landing(structure, (-2.5, -1.1), lanes, 4.7, level, "w")
    flight(structure, (-7.1, b + lane, DECK), (-2.5, b + lane, 4.7), 1.6, level)
    landing(structure, (-8.2, -7.1), lanes, DECK, level, "e")
    landing(structure, (-7.1, -ARCH_LINE), (b - half, b + half), DECK, level, "ew")
    for x, height in ((-8.1, DECK), (-1.3, 4.7)):
        for edge in lanes:
            structure.add(DARK, box((x - 0.1, x + 0.1), (edge - 0.1, edge + 0.1), (SIDE_PLATFORM - 0.1, height - 0.2)))


def lift(structure, level, b, ground):
    """Glazed box with a dark frame, joined to the deck."""
    x_range, half, top = (3.0, 5.0), 1.1, 11.9
    structure.add("window_dark" if level == 2 else "glass", box((3.04, 4.96), (b - half + 0.04, b + half - 0.04), (ground, top - 0.3)))
    structure.add(DARK, box((2.9, 5.1), (b - half - 0.1, b + half + 0.1), (top - 0.35, top)))
    structure.add(DARK, box((ARCH_LINE - 0.3, x_range[0]), (b - 0.8, b + 0.8), (DECK - 0.2, DECK)))
    if level == 2:
        return
    for x in (3.08, 4.92):
        for edge in (b - half + 0.08, b + half - 0.08):
            structure.add(DARK, box((x - 0.08, x + 0.08), (edge - 0.08, edge + 0.08), (ground - 0.2, top - 0.3)))
    if level == 0:
        for height in (ground + 2.4, 5.4, DECK - 0.1):
            structure.add(DARK, box((2.98, 5.02), (b - half - 0.02, b + half + 0.02), (height, height + 0.14)))


def footbridge(level):
    structure = Structure("sete_footbridge")
    main_span(structure, level)
    end_stairs(structure, level)
    platform_stairs(structure, level, 17.9, 1)
    platform_stairs(structure, level, 4.65, -1)
    for b, ground in LIFTS:
        lift(structure, level, b, ground)
    return structure.assembly()


@model
def sete_footbridge():
    return footbridge(0)


@model
def sete_footbridge_lod1():
    return footbridge(1)


@model
def sete_footbridge_lod2():
    return footbridge(2)


if __name__ == "__main__":
    for detail in (sete_footbridge, sete_footbridge_lod1, sete_footbridge_lod2):
        export(detail(), RAW_EXPORTS / f"{detail.__name__}.glb")
