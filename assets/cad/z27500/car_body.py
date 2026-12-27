"""Parts common to motor cars and trailers: sides, fairings, interior, underframe, gangways, doors."""

import math

from ..shared.facets import FacetMesh
from .body_shape import half_width
from .door_details import door_leaf_details
from .side_layout import DOOR_GLASS, DOOR_HALF_WIDTH, LOW_SLOTS, HIGH_SLOTS
from .train_dimensions import *
from .walls import edges, inside, opening, pane, wall

WALL_THICKNESS = 90
GLASS_DEPTH = 14
# The real floor stays low between the wheels. Here it is raised above the opening of the bogie.
FLOOR_OVER_BOGIE = JACOBS_CUTOUT_TOP + 20
SIDE_HEIGHTS = {
    0: [420, 550, 700, 930, 1150, 1250, 1350, 1500, 1700, 1830, 1940, 2100, 2340, 2450, 2750, 2870, 3040, 3120, 3310, 3540],
    1: [420, 700, 930, 1150, 1500, 1830, 2100, 2450, 2750, 3120, 3310, 3540],
    2: [420, 700, 930, 1150, 1830, 2450, 3120, 3540],
}  # fmt: skip
FAIRING_HEIGHTS = {
    0: sorted({3540, 3700, 3820, 3885, *(z for slot in LOW_SLOTS + HIGH_SLOTS for z in slot)}),
    1: [3540, 3700, 3820, 3885],
    2: [3540, 3700, 3885],
}


def place(s, z, depth=0):
    return half_width(z) - depth, s, z


def fixed(start, end):
    return lambda z, below: (start, end)


def side(level, start, end, windows, door, bands, displays, cutouts, grille=None, pockets=()):
    """Left side of a car, without its door leaves. Its fittings are in exterior.py."""
    mesh = FacetMesh()
    grilles = [grille] if grille and level < 2 else []
    holes = [*grilles, *pockets] if level == 0 else []
    heights = sorted({*SIDE_HEIGHTS[level], *(z for rectangle in holes for z in rectangle[2:]), *(z for rectangle in grilles for z in rectangle[2:])})

    def material_of(s, z):
        if inside(cutouts, s, z) or inside([door], s, z) or inside(holes, s, z):
            return None
        if inside(windows, s, z):
            return "window_band" if level else None
        if inside(bands, s, z) or (level == 0 and inside(displays, s, z)):
            return "window_band"
        return "roof_dark" if inside(grilles, s, z) else "livery"

    columns = edges([*windows, door, *bands, *displays, *cutouts, *grilles, *holes])
    wall(mesh, place, heights, columns, fixed(start, end), material_of)
    if level == 0:
        for window in windows:
            opening(mesh, place, window, heights, WALL_THICKNESS, "window_gasket")
            pane(mesh, place, window, heights, GLASS_DEPTH)
    if level < 2:
        opening(mesh, place, door, heights, WALL_THICKNESS, "rubber", "interior_floor")
    if level == 1:
        mesh.box("bare_steel", (1330, 1435), (door[0] - 10, door[1] + 10), (445, 535), without=("right",))
    return mesh


def fairing(level, start, end, slots):
    mesh = FacetMesh()
    heights = FAIRING_HEIGHTS[level]
    holes = slots if level == 0 else []
    wall(
        mesh, place, heights, edges(holes), fixed(start, end), lambda s, z: None if inside(holes, s, z) else "livery"
    )  # fmt: skip
    if level < 2:
        # Back of the fairing, seen from above over the roof.
        for low, high in ((3400, 3700), (3700, 3885)):
            points = [(start, low), (start, high), (end, high), (end, low)]
            mesh.polygon("roof_dark", [(half_width(max(z, 3540)) - (25 if z < 3885 else 0), s, z) for s, z in points])
    return mesh


def interior_side(start, end, windows, door, floor, cutouts=()):
    """Inner wall of one side, facing the aisle."""
    levels = (CEILING, FLOOR_OVER_BOGIE, 1500, 2100, 2450, 2750, *HIGH_GLASS, *LOW_GLASS, *SHORT_GLASS, *DOOR_HEIGHTS)
    heights = sorted({floor, *(z for z in levels if floor < z <= CEILING)})
    openings = [*windows, (door[0], door[1], floor - 1, door[3])] if door else windows

    def inner(s, z):
        return half_width(z) - WALL_THICKNESS, s, z

    sheet = FacetMesh()
    covered = [(first, last, 0, FLOOR_OVER_BOGIE) for first, last, *_ in cutouts]
    holes = [*openings, *covered]
    wall(sheet, inner, heights, edges(holes), fixed(start, end), lambda s, z: None if inside(holes, s, z) else "interior_wall")
    return sheet.reversed()


def bench(mesh, y, floor, facing):
    """Two seats on the left side. `facing` is -1 towards the front, 1 towards the rear."""
    back = sorted((y - facing * 60, y - facing * 160))
    cushion = sorted((y - facing * 60, y + facing * 400))
    for x_range in ((420, 850), (880, 1310)):
        mesh.box("interior_seat", x_range, cushion, (floor + 280, floor + 450), without=("bottom",))
        mesh.box("interior_seat", x_range, back, (floor + 280, floor + 1150), without=("bottom",))


def low_floor(mesh, start, end, covered_start, covered_end):
    """Low floor, a little higher over the Jacobs bogies."""
    for first, last, z in ((start, covered_start, FLOOR_OVER_BOGIE), (covered_start, covered_end, LOW_FLOOR), (covered_end, end, FLOOR_OVER_BOGIE)):
        if last > first:
            flat(mesh, "interior_floor", 1300, first, last, z)


def flat(mesh, material, x, start, end, z, up=True):
    points = [(-x, start, z), (x, start, z), (x, end, z), (-x, end, z)]
    mesh.polygon(material, points if up else points[::-1])


def across(mesh, material, s, low, high, towards_rear, inset=0):
    """Partition over the whole section of the car."""
    heights = [low, *(z for z in SIDE_HEIGHTS[0] if low < z < high), high]
    points = [(half_width(z) - inset, s, z) for z in heights]
    points += [(-x, s, z) for x, _, z in reversed(points)]
    mesh.polygon(material, points[::-1] if towards_rear else points)


def gangway(level, s, direction):
    """Half of the bellows, from the end of the car body at `s` to just past the pivot. The folds hang
    between metal hoops, and turn inwards at the bottom to leave room for the dampers."""
    mesh = FacetMesh()
    outline = [
        (930, 715), (985, 760), (1040, 900), (1110, 1080), (1205, 1280), (1290, 1460), (1335, 1640), (1345, 1850),
        (1340, 2200), (1315, 2550), (1265, 2850), (1185, 3110), (1075, 3320), (940, 3440), (800, 3480),
    ]  # fmt: skip
    if level:
        outline = [outline[index] for index in (0, 3, 6, 9, 11, 14)]
    outline += [(-x, z) for x, z in reversed(outline)]
    folds = {0: 5, 1: 2, 2: 1}[level]
    length = HALF_GANGWAY + 20
    # Shape of one fold: (share of its length, depth).
    fold = [(0, 0), (0.12, 40), (0.3, 72), (0.5, 84), (0.7, 72), (0.88, 40)] if level == 0 else [(0, 0), (0.5, 55)]
    if level == 2:
        fold = [(0, 0)]

    def ring(reach, inset):
        y = s + direction * reach
        middle = 2050
        return [(x - math.copysign(inset, x), y, z + inset * 0.7 * (middle - z) / 1430) for x, z in outline]

    pitch = length / folds
    rings = [ring((index + share) * pitch, depth) for index in range(folds) for share, depth in fold] + [ring(length, 0)]
    for first, second in zip(rings, rings[1:]):
        for corner in range(len(outline)):
            following = (corner + 1) % len(outline)
            points = [first[corner], second[corner], second[following], first[following]]
            mesh.patch("bellows_fabric", points if direction > 0 else points[::-1])
    if level == 0:
        for index in range(folds):
            section = [ring(index * pitch + reach, inset) for reach, inset in ((-5, 6), (-5, -9), (5, -9), (5, 6))]
            for first, second in zip(section, section[1:]):
                for corner in range(len(outline)):
                    following = (corner + 1) % len(outline)
                    points = [first[corner], second[corner], second[following], first[following]]
                    mesh.patch("bellows_frame", points if direction > 0 else points[::-1])
    return mesh


def underframe(mesh, start, end, slope=350):
    outline = [(start + slope, UNDERFRAME_BOTTOM), (end - slope, UNDERFRAME_BOTTOM), (end, BODY_BOTTOM), (start, BODY_BOTTOM)]
    mesh.prism("underframe_grey", "x", outline, (-1250, 1250))


def door_leaf(level, first, last, meeting_edge, reading=1):
    """Left side leaf between two positions. `meeting_edge` is the edge that touches the other leaf."""
    mesh = FacetMesh()
    heights = [z for z in SIDE_HEIGHTS[level] if DOOR_HEIGHTS[0] <= z <= 3120]
    heights = sorted({*heights, *DOOR_HEIGHTS, *DOOR_GLASS})
    if level == 2:
        heights = [550, 1150, 2100, 3120]
    first, last = first + 6, last - 6
    is_rear = first >= meeting_edge
    middle = meeting_edge + (390 if is_rear else -390)
    glass = (middle - 130, middle + 130, *DOOR_GLASS)
    hole = [glass] if level < 2 else []
    wall(
        mesh, place, heights, edges(hole), fixed(first, last),
        lambda s, z: ("window_band" if level else None) if inside(hole, s, z) else "livery",
    )  # fmt: skip
    if level:
        return mesh
    opening(mesh, place, glass, heights, 45, "window_gasket")
    pane(mesh, place, glass, heights, GLASS_DEPTH)
    back = FacetMesh()
    wall(
        back, lambda s, z: place(s, z, 45), heights, edges(hole), fixed(first, last),
        lambda s, z: None if inside(hole, s, z) else "interior_wall",
    )  # fmt: skip
    mesh.add(back.reversed())
    rim = FacetMesh()
    opening(rim, place, (first, last, *DOOR_HEIGHTS), heights, 45, "rubber")
    mesh.add(rim.reversed())
    door_leaf_details(mesh, first, last, glass, meeting_edge, is_rear, reading)
    return mesh
