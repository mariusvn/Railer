"""Generic arch footbridge standing where the 2024 footbridge of Sète does.

The real one is protected by its architect's rights, so only its position, span, width and heights are kept:
plain rectangular arches, plain screens, straight stairs and glazed boxes for the lifts. See REFERENCES.md.

`x` and `b` are measured from the middle of the main span, `h` from the top of the rail.
"""

import math

from structure_shapes import (
    Structure, add, beam, between, box, i_section, prism, railing, rivet, rolled, round_bar, scale, subtract, swept, turned, unit,
)  # fmt: skip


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


def balustrade(structure, points, height=1.05, spacing=1.3, infill=True):
    """Handrail, second rail and flat posts, with upright bars between two thin rails."""
    for start, end in zip(points, points[1:]):
        up = lambda point, rise: add(point, (0, 0, rise))
        structure.add(DARK, round_bar(up(start, height), up(end, height), 0.024, 10), round_bar(up(start, 0.7), up(end, 0.7), 0.017, 8))
        along = subtract(end, start)
        level_along = unit((along[0], along[1], 0))
        count = max(1, round(math.dist(start, end) / spacing))
        for index in range(count + 1):
            foot = between(start, end, index / count)
            structure.add(DARK, beam(up(foot, -0.12), up(foot, height - 0.02), 0.05, 0.014, level_along))
        if not infill:
            continue
        for rise in (0.12, 0.92):
            structure.add(DARK, beam(up(start, rise), up(end, rise), 0.012, 0.03), plain=True)
        bars = max(2, round(math.dist(start, end) / 0.14))
        for index in range(1, bars):
            foot = between(start, end, index / bars)
            structure.add(DARK, round_bar(up(foot, 0.12), up(foot, 0.92), 0.007, 4), plain=True)


def base_plate(structure, x, b, height, half, material=DARK):
    """Foot of a post, with its four anchor bolts."""
    structure.add(material, box((x - half, x + half), (b - half, b + half), (height, height + 0.025)))
    for side in (-1, 1):
        for end in (-1, 1):
            place = (x + side * half * 0.75, b + end * half * 0.75, height + 0.025)
            structure.add("galvanised_steel", round_bar(place, add(place, (0, 0, 0.03)), 0.022, 6), round_bar(place, add(place, (0, 0, 0.06)), 0.011, 6))


def main_span(structure, level):
    steps = (40, 10, 6)[level]
    stations = [HALF_SPAN * (2 * index / steps - 1) for index in range(steps + 1)]
    outline = [(b, arch_height(b) + 0.25) for b in stations] + [(b, arch_height(b) - 0.25) for b in reversed(stations)]
    for side in (-1, 1):
        across = (side * ARCH_LINE - 0.16, side * ARCH_LINE + 0.16)
        structure.add(WHITE, prism("x", outline, across), box(across, (-HALF_SPAN, HALF_SPAN), (DECK - 0.75, DECK + 0.05)))
        for index in range(1, 12 if level == 0 else 6 if level == 1 else 0):
            b = HALF_SPAN * (index / (6 if level == 0 else 3) - 1)
            if arch_height(b) > DECK + 1:
                foot, head = (side * ARCH_LINE, b, DECK), (side * ARCH_LINE, b, arch_height(b) - 0.2)
                if level:
                    structure.add(WHITE, round_bar(foot, head, 0.03, 4))
                    continue
                share = 1 / math.dist(foot, head)
                socket = [(0, 0.05), (0.3 * share, 0.05), (0.42 * share, 0.026)]
                structure.add("galvanised_steel", turned(foot, head, socket + [(1 - place, radius) for place, radius in reversed(socket)], 10))
                structure.add(WHITE, box((foot[0] - 0.09, foot[0] + 0.09), (b - 0.12, b + 0.12), (DECK + 0.05, DECK + 0.075)))
        screen = side * (HALF_WIDTH + 0.02)
        structure.add("steel_mesh", box((screen - 0.01, screen + 0.01), (-22, 32), (DECK + 0.1, DECK + 2.3)))
        if level == 0:
            splices(structure, side)
            for index in range(28):
                b = -22 + 2 * index
                structure.add(DARK, box((screen - 0.04, screen + 0.04), (b - 0.025, b + 0.025), (DECK - 0.2, DECK + 2.35)))
                structure.add("galvanised_steel", *(rivet((screen + side * 0.04, b, DECK - height), (side, 0, 0), 0.016, 6) for height in (0.05, 0.15)))
            for height in (0.08, 1.2, 2.3):
                structure.add(DARK, box((screen - 0.02, screen + 0.02), (-22, 32), (DECK + height - 0.02, DECK + height + 0.02)))
            rail = side * (HALF_WIDTH - 0.12)
            balustrade(structure, [(rail, -HALF_SPAN, DECK), (rail, HALF_SPAN, DECK)], spacing=2, infill=False)
            structure.add(DARK, box((side * 1.92, side * 1.98), (-HALF_SPAN, HALF_SPAN), (DECK, DECK + 0.1)))
    structure.add("concrete", box((-HALF_WIDTH, HALF_WIDTH), (-HALF_SPAN, HALF_SPAN), (DECK - 0.25, DECK)))
    if level < 2:
        for b in (-21, -10.5, 0, 10.5, 21):
            ends = (-ARCH_LINE, b, arch_height(b)), (ARCH_LINE, b, arch_height(b))
            structure.add(WHITE, round_bar(*ends, 0.09, 16 if level == 0 else 5))
            if level == 0:
                structure.add(WHITE, *(round_bar((side * 2.17, b, arch_height(b)), (side * 2.2, b, arch_height(b)), 0.15, 16) for side in (-1, 1)))
        for index in range(11 if level else 21):
            b = -33 + (6.6 if level else 3.3) * index
            if level:
                structure.add(WHITE, box((-ARCH_LINE, ARCH_LINE), (b - 0.1, b + 0.1), (DECK - 0.7, DECK - 0.24)))
            else:
                structure.add(WHITE, rolled((-ARCH_LINE, b, DECK - 0.25), (ARCH_LINE, b, DECK - 0.25), i_section(0.2, 0.42, 0.018, 0.014)))
    if level == 0:
        # Pipes and cable tray under the deck.
        for x, radius in ((-1.2, 0.055), (-1.0, 0.035)):
            structure.add("galvanised_steel", round_bar((x, -HALF_SPAN, DECK - 0.75), (x, HALF_SPAN, DECK - 0.75), radius, 10))
        tray = [(0.8, DECK - 0.74), (1.2, DECK - 0.74), (1.2, DECK - 0.68), (1.19, DECK - 0.68), (1.19, DECK - 0.73), (0.81, DECK - 0.73), (0.81, DECK - 0.68), (0.8, DECK - 0.68)]
        structure.add("galvanised_steel", swept([(x, -HALF_SPAN, height) for x, height in tray], (0, 2 * HALF_SPAN, 0)))
    for b in (-HALF_SPAN + 0.4, HALF_SPAN - 0.4):
        for x in (-ARCH_LINE, ARCH_LINE):
            structure.add(WHITE, box((x - 0.25, x + 0.25), (b - 0.25, b + 0.25), (0, DECK - 0.7)))
            if level == 0:
                structure.add(WHITE, box((x - 0.32, x + 0.32), (b - 0.32, b + 0.32), (DECK - 0.76, DECK - 0.7)))
                base_plate(structure, x, b, FORECOURT, 0.42, WHITE)


def splices(structure, side):
    """Bolted joints between the lengths of the arches."""
    for b in (-26, -14, 14, 26):
        height, slope = arch_height(b), -2 * (ARCH_TOP - ARCH_FOOT) * b / HALF_SPAN**2
        along = unit((0, 1, slope))
        up = (0, -along[2], along[1])
        for face in (-1, 1):
            plane = side * ARCH_LINE + face * 0.16
            corner = lambda run, rise, out=0.0: add(add((plane + face * out, b, height), scale(along, run)), scale(up, rise))
            outline = [corner(*point) for point in ((-0.4, -0.19), (0.4, -0.19), (0.4, 0.19), (-0.4, 0.19))]
            structure.add(WHITE, swept(outline, (face * 0.014, 0, 0)))
            for run in (-0.32, -0.2, -0.08, 0.08, 0.2, 0.32):
                for rise in (-0.13, 0.0, 0.13):
                    structure.add(WHITE, rivet(corner(run, rise, 0.014), (face, 0, 0), 0.02, 6))


def flight(structure, top, bottom, width, level):
    """Straight flight of stairs between two points of its centre line."""
    run = ((bottom[0] - top[0]) ** 2 + (bottom[1] - top[1]) ** 2) ** 0.5
    along = ((bottom[0] - top[0]) / run, (bottom[1] - top[1]) / run)
    side = (-along[1], along[0])
    shifted = lambda point, offset, drop=0: (point[0] + side[0] * offset, point[1] + side[1] * offset, point[2] - drop)
    if level == 2:
        structure.add(DARK, beam(shifted(top, 0, 0.1), shifted(bottom, 0, 0.1), width, 0.2, (*side, 0)))
        return
    for hand in (-1, 1):
        edge = hand * width / 2
        points = [shifted(top, edge), shifted(bottom, edge)]
        if level:
            structure.add(DARK, beam(shifted(top, edge, 0.12), shifted(bottom, edge, 0.12), 0.06, 0.32, (*side, 0)))
            structure.add(DARK, *railing(points, spacing=0, rails=(1.0,)))
            continue
        # Channel with its flanges outside.
        reach = -hand * 0.08
        channel = [(0, 0.05), (reach, 0.05), (reach, 0.036), (reach * 0.12, 0.036), (reach * 0.12, -0.27), (reach, -0.27), (reach, -0.284), (0, -0.284)]
        structure.add(DARK, rolled(*points, channel))
        balustrade(structure, points)
    if level == 1:
        structure.add(DARK, beam(shifted(top, 0, 0.1), shifted(bottom, 0, 0.1), width, 0.05, (*side, 0)))
        return
    steps = round((top[2] - bottom[2]) / 0.17)
    going = run / steps
    for index in range(steps):
        centre = between(top, bottom, (index + 0.5) / steps)
        left = shifted(centre, -width / 2 + 0.02)
        place = lambda ahead, rise: (left[0] + along[0] * ahead, left[1] + along[1] * ahead, left[2] + rise)
        nose = going / 2 + 0.025
        tread = [(-going / 2, 0.0), (nose - 0.05, 0.0), (nose - 0.05, -0.045), (-going / 2, -0.045)]
        across = (side[0] * (width - 0.04), side[1] * (width - 0.04), 0)
        structure.add("concrete", swept([place(*point) for point in tread], across), plain=True)
        edge = [(nose - 0.055, 0.003), (nose - 0.008, 0.003), (nose, -0.006), (nose, -0.055), (nose - 0.012, -0.055), (nose - 0.055, -0.03)]
        structure.add("galvanised_steel", swept([place(*point) for point in edge], across))


def landing(structure, x_range, b_range, height, level, open_sides=""):
    if level:
        structure.add(DARK, box(x_range, b_range, (height - 0.2, height)))
        return
    (x0, x1), (b0, b1) = x_range, b_range
    structure.add("concrete", box((x0 + 0.05, x1 - 0.05), (b0 + 0.05, b1 - 0.05), (height - 0.06, height)))
    section = i_section(0.1, 0.2, 0.012, 0.01)
    for x in (x0 + 0.05, x1 - 0.05):
        structure.add(DARK, rolled((x, b0, height - 0.002), (x, b1, height - 0.002), section))
    count = max(1, round((b1 - b0) / 0.9))
    for index in range(count + 1):
        b = b0 + 0.05 + (b1 - b0 - 0.1) * index / count
        structure.add(DARK, rolled((x0, b, height - 0.02), (x1, b, height - 0.02), section))
    sides = {"w": [(x0, b0), (x0, b1)], "e": [(x1, b0), (x1, b1)], "n": [(x0, b0), (x1, b0)], "s": [(x0, b1), (x1, b1)]}
    for name, line in sides.items():
        if name not in open_sides:
            balustrade(structure, [(*point, height) for point in line], spacing=0.9)


def post(structure, x, b, foot, top, half, level):
    structure.add(DARK, box((x - half, x + half), (b - half, b + half), (foot, top)))
    if level == 0:
        base_plate(structure, x, b, max(foot, SIDE_PLATFORM if foot > 0.2 else FORECOURT), half * 1.7)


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
        post(structure, x, b, 0, top, 0.12, level)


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
            post(structure, x, edge, SIDE_PLATFORM - 0.1, height - 0.2, 0.1, level)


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
    if level:
        return
    near, far = b - half, b + half
    heights = [ground + 2.4, 5.4, DECK - 0.1, DECK + 2.3]
    for height in heights:
        for edge in (near, far):
            structure.add(DARK, box((3.0, 5.0), (edge - 0.02, edge + 0.06) if edge == near else (edge - 0.06, edge + 0.02), (height, height + 0.1)))
        for x in (3.02, 4.98):
            structure.add(DARK, box((x - 0.03, x + 0.03), (near, far), (height, height + 0.1)))
    # Glazing bars, guide rails of the cabin, and the cabin at platform level.
    for edge in (near + 0.03, far - 0.03):
        structure.add(DARK, box((3.98, 4.02), (edge - 0.03, edge + 0.03), (ground, top - 0.35)))
    structure.add(DARK, box((4.95, 5.01), (b - 0.02, b + 0.02), (ground, top - 0.35)))
    for edge in (near + 0.25, far - 0.25):
        structure.add("galvanised_steel", box((4.7, 4.78), (edge - 0.03, edge + 0.03), (ground, top - 0.4)))
    structure.add("galvanised_steel", box((3.25, 4.6), (near + 0.2, far - 0.2), (ground + 0.02, ground + 0.12)), box((3.25, 4.6), (near + 0.2, far - 0.2), (ground + 2.2, ground + 2.3)))
    for floor in (ground, DECK):
        # Doors with two leaves on the side of the stairs, under a small canopy.
        structure.add("galvanised_steel", box((2.93, 3.04), (b - 0.8, b + 0.8), (floor, floor + 2.35)))
        for hand in (-1, 1):
            structure.add("glass", box((2.915, 2.935), sorted((b + hand * 0.03, b + hand * 0.5)), (floor + 0.05, floor + 2.05)))
            structure.add(DARK, box((2.91, 2.94), sorted((b + hand * 0.5, b + hand * 0.55)), (floor, floor + 2.1)))
        structure.add(DARK, box((2.91, 2.94), (b - 0.55, b + 0.55), (floor + 2.05, floor + 2.13)), box((2.9, 2.93), (b + 0.62, b + 0.72), (floor + 0.95, floor + 1.2)))
        structure.add("zinc", box((1.95, 2.95), (b - 0.95, b + 0.95), (floor + 2.45, floor + 2.53)))


def footbridge(level):
    structure = Structure("sete_footbridge", level)
    main_span(structure, level)
    end_stairs(structure, level)
    platform_stairs(structure, level, 17.9, 1)
    platform_stairs(structure, level, 4.65, -1)
    for b, ground in LIFTS:
        lift(structure, level, b, ground)
    return structure.assembly()


MODELS = {"sete_footbridge": footbridge}
