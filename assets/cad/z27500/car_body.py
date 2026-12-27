"""Parts common to motor cars and trailers: sides, fairings, interior, underframe, gangways, doors."""

from ..shared.facets import FacetMesh
from .body_shape import half_width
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


def side(level, start, end, windows, door, bands, displays, cutouts, grille=None):
    """Left side of a car, without its door leaves."""
    mesh = FacetMesh()
    heights = sorted({*SIDE_HEIGHTS[level], *(grille[2:] if grille and level < 2 else ())})
    grilles = [grille] if grille and level < 2 else []

    def material_of(s, z):
        if inside(cutouts, s, z) or inside([door], s, z):
            return None
        if inside(windows, s, z):
            return "window_band" if level else None
        if inside(bands, s, z) or (level == 0 and inside(displays, s, z)):
            return "window_band"
        return "roof_dark" if inside(grilles, s, z) else "livery"

    columns = edges([*windows, door, *bands, *displays, *cutouts, *grilles])
    wall(mesh, place, heights, columns, fixed(start, end), material_of)
    if level == 0:
        for window in windows:
            opening(mesh, place, window, heights, WALL_THICKNESS, "rubber")
            pane(mesh, place, window, heights, GLASS_DEPTH)
        for first, last, low, high in grilles:
            for index in range(11):
                z = low + 20 + index * (high - low - 40) / 10
                outer, inner = place(first + 25, z)[0] + 6, place(first + 25, z)[0] - 2
                corners = [(outer, first + 25, z - 9), (outer, last - 25, z - 9), (outer, last - 25, z + 9), (outer, first + 25, z + 9)]
                mesh.polygon("skirt_paint", corners)
                mesh.polygon("skirt_paint", [corners[3], corners[2], (inner, last - 25, z + 14), (inner, first + 25, z + 14)])
    if level < 2:
        opening(mesh, place, door, heights, WALL_THICKNESS, "rubber", "interior_floor")
        step = (door[0] - 10, door[1] + 10)
        mesh.box("bare_steel", (1330, 1435), step, (445, 535), without=("right",))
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
    """Half of the bellows, from the end of the car body at `s` to just past the pivot."""
    mesh = FacetMesh()
    outline = [(1290, 720), (1360, 950), (1385, 1500), (1385, 2100), (1340, 2600), (1240, 3050), (1080, 3400), (900, 3480)]
    if level:
        outline = [outline[index] for index in (0, 2, 3, 5, 7)]
    outline += [(-x, z) for x, z in reversed(outline)]
    folds = {0: 6, 1: 2, 2: 1}[level]
    length = HALF_GANGWAY + 20

    def ring(index):
        inset = 0 if index % 2 == 0 or level == 2 else 55
        y = s + direction * length * index / folds
        return [(x - (inset if x > 0 else -inset), y, z + (inset if z < 800 else -inset if z > 3300 else 0)) for x, z in outline]

    for index in range(folds):
        first, second = ring(index), ring(index + 1)
        for corner in range(len(outline)):
            following = (corner + 1) % len(outline)
            points = [first[corner], second[corner], second[following], first[following]]
            mesh.patch("rubber", points if direction > 0 else points[::-1])
    return mesh


def underframe(mesh, start, end, slope=350):
    outline = [(start + slope, UNDERFRAME_BOTTOM), (end - slope, UNDERFRAME_BOTTOM), (end, BODY_BOTTOM), (start, BODY_BOTTOM)]
    mesh.prism("cast_iron", "x", outline, (-1250, 1250))


def door_leaf(level, first, last, meeting_edge):
    """Left side leaf between two positions. `meeting_edge` is the edge that touches the other leaf."""
    mesh = FacetMesh()
    heights = [z for z in SIDE_HEIGHTS[level] if DOOR_HEIGHTS[0] <= z <= 3120]
    heights = sorted({*heights, *DOOR_HEIGHTS, *DOOR_GLASS})
    if level == 2:
        heights = [550, 1150, 2100, 3120]
    first, last = first + 6, last - 6
    middle = meeting_edge + (390 if first >= meeting_edge else -390)
    glass = (middle - 130, middle + 130, *DOOR_GLASS)
    hole = [glass] if level < 2 else []
    wall(
        mesh, place, heights, edges(hole), fixed(first, last),
        lambda s, z: ("window_band" if level else None) if inside(hole, s, z) else "livery",
    )  # fmt: skip
    if level:
        return mesh
    opening(mesh, place, glass, heights, 45, "rubber")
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
    # Handle bar and opening button.
    side_of_handle = middle + (230 if first >= meeting_edge else -230)
    x = half_width(1600)
    mesh.box("bare_steel", (x - 5, x), (side_of_handle - 25, side_of_handle + 25), (1500, 1620), without=("right",))
    return mesh
