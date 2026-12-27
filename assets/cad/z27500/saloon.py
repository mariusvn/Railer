"""Passenger saloon of each car, as a part of its own. Same axes as the cars: x to the left, `s` to the rear.

Level 0 is complete, level 1 has simple shapes that still read through the windows, level 2 only keeps
the floor: the windows are closed by then.
"""

from ..shared.facets import FacetMesh
from . import saloon_materials, side_layout  # noqa: F401
from .body_shape import half_width
from .car_body import WALL_THICKNESS
from .saloon_fittings import *
from .saloon_seats import *
from .saloon_shapes import *
from .train_dimensions import *

MOTOR_END = side_layout.MOTOR_CAR_END
TRAILER_END = side_layout.TRAILER_END
# From the end of a body to a little past the pivot, so that the two halves overlap in curves.
GANGWAY_REACH = HALF_GANGWAY + 60
END_WALL = 60
STAIR_WALL = 11100
HIGH_WALL = STAIR_WALL - GLASS_PLANE - 22
HIGH_PARTITION = 7350
RAMP_LENGTH = 1000

SECOND_CLASS_SEATS = (1106, 610)
FIRST_CLASS_SEATS = {"left": (1090, 560), "right": (1080,)}
FIRST_CLASS_HALF = 240


def rows(mesh, level, floor, bays, seats=SECOND_CLASS_SEATS, half=220, covers=SECOND_CLASS, raised_arms=()):
    """Facing bays between two positions, each with its table."""
    for index, (first, last) in enumerate(bays):
        for place, facing in ((first + SEAT_BACK, 1), (last - SEAT_BACK, -1)):
            raised = (0,) if (index, facing) in raised_arms else ()
            row(mesh, level, place, facing, floor, seats, half, covers, raised)
        inner = seats[-1] - half + 60
        table(mesh, level, (first + last) / 2, floor, inner, lining(0, floor + 735)[0] - 50)


def inside_the_shell(mesh):
    """The doors slide just outside the lining, and nothing may show through the skin."""
    for material, polygons in mesh.polygons.items():
        # The sides of the windows go nearly to the glass.
        reach = 70 if material == "interior_window_frame" else 13
        for x, s, z in (point for polygon in polygons for point in polygon):
            assert abs(x) <= half_width(z) - WALL_THICKNESS + reach, f"{material} goes through the wall at {x:.0f}, {s:.0f}, {z:.0f}"
    return mesh


def side_floor(mesh, start, end, ramp_start):
    """Left half of the low floor with the ramp of the aisle and the podium over the bogie."""
    wall_x = lining(0, LOW_FLOOR)[0] + 4
    podium = ramp_start + RAMP_LENGTH
    floor_sheet(mesh, "interior_floor", PASSAGE_HALF, wall_x, start, podium, LOW_FLOOR)
    floor_sheet(mesh, "interior_floor", 0, PASSAGE_HALF, start, ramp_start, LOW_FLOOR)
    floor_sheet(mesh, "interior_floor", 0, PASSAGE_HALF, ramp_start, podium, LOW_FLOOR, AISLE_FLOOR)
    mesh.polygon("interior_wall_panel", [(PASSAGE_HALF, ramp_start, LOW_FLOOR), (PASSAGE_HALF, podium, LOW_FLOOR), (PASSAGE_HALF, podium, AISLE_FLOOR)])
    floor_sheet(mesh, "interior_floor_plate", 0, PASSAGE_HALF, podium, end, AISLE_FLOOR)
    floor_sheet(mesh, "interior_floor", PASSAGE_HALF, lining(0, PODIUM)[0], podium, end, PODIUM)
    upright(mesh, "interior_wall_panel", podium, [(PASSAGE_HALF, LOW_FLOOR), (wall_x, LOW_FLOOR), (lining(0, PODIUM)[0], PODIUM), (PASSAGE_HALF, PODIUM)])
    mesh.polygon("interior_wall_panel", [(PASSAGE_HALF, podium, AISLE_FLOOR), (PASSAGE_HALF, podium, PODIUM), (PASSAGE_HALF, end, PODIUM), (PASSAGE_HALF, end, AISLE_FLOOR)])


def podium_trim(mesh, podium, end):
    """Aluminium edges of the podium."""
    wall_x = lining(0, PODIUM)[0]
    mesh.box("interior_aluminium", (PASSAGE_HALF - 4, wall_x), (podium - 4, podium + 34), (PODIUM - 28, PODIUM + 3), without=("bottom", "left"))
    mesh.box("interior_aluminium", (PASSAGE_HALF - 4, PASSAGE_HALF + 34), (podium + 34, end), (PODIUM - 28, PODIUM + 3), without=("bottom", "rear"))


def lined_windows(mesh, windows, blinds):
    for index, window in enumerate(windows):
        window_trim(mesh, window, blinds[index % len(blinds)])
    for before, after in zip(windows, windows[1:]):
        if before[2:] == after[2:] and after[0] - before[1] < 600:
            middle = (before[1] + after[0]) / 2
            hooks(mesh, middle, before[3] - 330)


def bogie_end(mesh, level, podium, end, with_luggage):
    """Podium over a Jacobs bogie: a bench along the side, with a corner or a luggage rack in front of it."""
    if with_luggage:
        luggage_rack(mesh, level, podium + 60, podium + 760, PODIUM)
        corner_bench(mesh, level, podium + 800, end - 20, PODIUM, has_corner=False)
    else:
        corner_bench(mesh, level, podium + 60, end - 20, PODIUM)
    if not level:
        podium_trim(mesh, podium, end)
        curved_screen(mesh, podium + 18, PODIUM, PASSAGE_HALF + 24)


def motor_side(level, side, first_class):
    """Left half of the saloon. The right side is made like this too, then mirrored."""
    mesh = FacetMesh()
    windows = side_layout.motor_car_windows(side)
    high = [window for window in windows if window[0] < HIGH_FLOOR_END]
    low = [window for window in windows if window[0] > HIGH_FLOOR_END]
    door = side_layout.MOTOR_DOOR
    end = MOTOR_END - END_WALL
    podium = MOTOR_CAR_LENGTH - JACOBS_CUTOUT
    backing(level, mesh, CAB_BULKHEAD, STAIR_WALL, HIGH_FLOOR, high)
    backing(level, mesh, STAIR_WALL, end, LOW_FLOOR, low, door)
    along(mesh, "interior_ceiling", [(lining(0, 3385)[0], 3385), (0, 3385)], CAB_BULKHEAD, end)

    # High floor, cut by the stairs.
    carpet = "interior_carpet" if first_class else "interior_floor"
    edge = lining(0, HIGH_FLOOR)[0] + 4
    floor_sheet(mesh, carpet, STAIR_HALF, edge, CAB_BULKHEAD, HIGH_WALL, HIGH_FLOOR)
    floor_sheet(mesh, carpet, 0, STAIR_HALF, CAB_BULKHEAD, STAIR_WALL - STAIR_DEPTH, HIGH_FLOOR)
    side_floor(mesh, STAIR_WALL - 10, end, podium - RAMP_LENGTH)

    ceiling(mesh, level, CAB_BULKHEAD, HIGH_WALL, HIGH_CEILING)
    ceiling(mesh, level, STAIR_WALL, 13500, VESTIBULE_CEILING)
    ceiling(mesh, level, 13500, end, LOW_CEILING)
    # The lining of the vestibule is lower at its sides than its ceiling.
    ceiling_end(mesh, 13500, LOW_CEILING, True)
    ceiling_end(mesh, 13500, VESTIBULE_CEILING, False)

    # Saloon on the high floor.
    bays = [(3900, 5610), (5610, 7320), (7380, 9090), (9090, 10800)]
    if first_class:
        rows(mesh, level, HIGH_FLOOR, bays, FIRST_CLASS_SEATS[side], FIRST_CLASS_HALF, FIRST_CLASS, {(1, 1)})
    else:
        rows(mesh, level, HIGH_FLOOR, bays, raised_arms={(0, 1), (2, -1), (3, 1)})
    for first, last in ((CAB_BULKHEAD + 10, HIGH_PARTITION - 30), (HIGH_PARTITION + 30, HIGH_WALL - 10)):
        rack(mesh, level, first, last, HIGH_RACK, is_high=True)

    # Low floor, behind the vestibule.
    door_surround(mesh, level, door, LOW_FLOOR)
    if side == "left":
        saloon_start = 15120
        for s in (13760, 14240, 14720):
            place_folding_seat(mesh, level, lining(0, 860)[0], s, LOW_FLOOR, "aisle")
        rows(mesh, level, LOW_FLOOR, [(15160, 16910), (16910, 18660)], raised_arms={(0, -1), (1, 1)})
    else:
        saloon_start = 15290
        toilet_module(mesh, level, 13470, 15270)
        rows(mesh, level, LOW_FLOOR, [(15290, 17040), (17040, 18790)], raised_arms={(1, -1)})
    rack(mesh, level, saloon_start, end - 10, LOW_RACK)
    bogie_end(mesh, level, podium, end, with_luggage=side == "right")
    if level:
        return mesh

    lower_wall(mesh, CAB_BULKHEAD, HIGH_WALL, HIGH_FLOOR, HIGH_GLASS[0] - 52)
    heater(mesh, CAB_BULKHEAD + 60, HIGH_PARTITION - 60, HIGH_FLOOR)
    heater(mesh, HIGH_PARTITION + 60, HIGH_WALL - 40, HIGH_FLOOR)
    lined_windows(mesh, high, (0, 0.35, 0, 0) if side == "left" else (0.5, 0, 0, 0.3))
    lined_windows(mesh, low, (0, 0, 0.42, 0) if side == "left" else (0, 0.3, 0))
    hammer_box(mesh, 5730, 2560)
    hammer_box(mesh, 17075 if side == "left" else 16900, 1980)
    if side == "left":
        lower_wall(mesh, door[1] + 185, podium, LOW_FLOOR, LOW_GLASS[0] - 52)
        heater(mesh, door[1] + 230, podium - 60, LOW_FLOOR)
        bicycle_hooks(mesh, door[1] + 195, saloon_start - 20)
        curved_screen(mesh, saloon_start, LOW_FLOOR)
        cabinet = FacetMesh()
        litter_cabinet(cabinet, level, 0, 0, LOW_FLOOR)
        mesh.add(cabinet.half_turned().moved(x=620, y=18780))
    else:
        lower_wall(mesh, saloon_start - 10, podium, LOW_FLOOR, LOW_GLASS[0] - 52)
        heater(mesh, saloon_start + 40, podium - 60, LOW_FLOOR)
    # Dark mat of the vestibule.
    floor_sheet(mesh, "interior_floor_mat", 0, lining(0, LOW_FLOOR)[0] - 100, STAIR_WALL, 13450, LOW_FLOOR + 2)
    return mesh


def motor_saloon(level, first_class):
    """`y` is the distance from the coupler face."""
    mesh = FacetMesh()
    end = MOTOR_END - END_WALL
    if level == 2:
        floor_sheet(mesh, "interior_floor", -1300, 1300, CAB_BULKHEAD, STAIR_WALL, HIGH_FLOOR)
        floor_sheet(mesh, "interior_floor", -1270, 1270, STAIR_WALL, end, AISLE_FLOOR)
        return mesh
    mesh.add(motor_side(level, "left", first_class)).add(motor_side(level, "right", first_class).mirrored())
    class_number = "1" if first_class else "2"
    front = FacetMesh()
    cab_partition(front, level, 0, class_number)
    mesh.add(front.half_turned().moved(y=CAB_BULKHEAD))
    saloon_partition(mesh, level, HIGH_PARTITION, class_number)
    steps = FacetMesh()
    stairs(steps, level, class_number)
    mesh.add(steps.half_turned().moved(y=STAIR_WALL))
    end_partition(mesh, level, end, is_open=True)
    gangway_lining(mesh, level, end, MOTOR_END + GANGWAY_REACH)
    if first_class:
        luggage_tower(mesh, level, -240, 4300, HIGH_FLOOR)
    downlights(mesh, level, CAB_BULKHEAD, HIGH_WALL, HIGH_CEILING[-1][1] + 13)
    downlights(mesh, level, STAIR_WALL, 13500, VESTIBULE_CEILING[-1][1])
    downlights(mesh, level, 13500, end - 100, LOW_CEILING[-1][1] + 13)
    if level:
        return mesh
    toilet_signs(mesh, -250, 14330, 1450)
    return inside_the_shell(mesh)


def trailer_quarter(level, with_luggage):
    """Left side of the rear half of a trailer, from the middle of the door."""
    mesh = FacetMesh()
    door = (0, side_layout.TRAILER_DOOR[1], *side_layout.TRAILER_DOOR[2:])
    windows = side_layout.TRAILER_HALF_WINDOWS
    end = TRAILER_END - END_WALL
    podium = TRAILER_LENGTH / 2 - JACOBS_CUTOUT
    portal = 1840
    backing(level, mesh, 0, end, LOW_FLOOR, windows, door)
    along(mesh, "interior_ceiling", [(lining(0, 3385)[0], 3385), (0, 3385)], 0, end)
    side_floor(mesh, 0, end, podium - RAMP_LENGTH)
    ceiling(mesh, level, 0, 1000, VESTIBULE_CEILING)
    ceiling(mesh, level, 1000, end, LOW_CEILING)
    ceiling_end(mesh, 1000, LOW_CEILING, True)
    ceiling_end(mesh, 1000, VESTIBULE_CEILING, False)
    rows(mesh, level, LOW_FLOOR, [(1870, 3620), (3680, 5430)], raised_arms={(0, 1), (1, -1)} if with_luggage else {(1, 1)})
    rack(mesh, level, 1020, end - 10, LOW_RACK)
    bogie_end(mesh, level, podium, end, with_luggage)
    # Folding seats on the backs of the first row, facing the doors.
    for x in SECOND_CLASS_SEATS:
        seat = FacetMesh()
        place_folding_seat(seat, level, 0, 0, LOW_FLOOR, "rear")
        mesh.add(seat.half_turned().moved(x=x, y=portal))
    mesh.box("interior_seat_shell", (PASSAGE_HALF + 30, 1330), (portal, portal + 24), (LOW_FLOOR + 200, LOW_FLOOR + 1150))
    if level:
        return mesh
    lower_wall(mesh, door[1] + 185, podium, LOW_FLOOR, LOW_GLASS[0] - 52)
    heater(mesh, door[1] + 230, portal - 110, LOW_FLOOR)
    heater(mesh, portal + 60, podium - 60, LOW_FLOOR)
    lined_windows(mesh, windows, (0, 0.45, 0, 0) if with_luggage else (0, 0, 0.3, 0))
    hammer_box(mesh, 3650, 1980)
    pole(mesh, PASSAGE_HALF + 6, portal - 20, LOW_FLOOR, LOW_CEILING[-1][1] - 6)
    glass = rounded([(PASSAGE_HALF + 34, 1760), (1300, 1760), (1300, 2380), (PASSAGE_HALF + 34, 2380)], 120, 3, closed=True)
    both_sides(mesh, "saloon_glass", [(x, portal - 20, z) for x, z in glass])
    if with_luggage:
        cabinet = FacetMesh()
        litter_cabinet(cabinet, level, 0, 0, LOW_FLOOR)
        mesh.add(cabinet.half_turned().moved(x=620, y=5470))
    floor_sheet(mesh, "interior_floor_mat", 0, lining(0, LOW_FLOOR)[0] - 100, 0, 1000, LOW_FLOOR + 2)
    return mesh


def door_middle(level):
    """Header, columns and sill of the door of a trailer, which is in the middle of the car."""
    mesh = FacetMesh()
    door_surround(mesh, level, side_layout.TRAILER_DOOR, LOW_FLOOR)
    return mesh


def trailer_saloon(level):
    """`y` is measured from the middle of the car. The rear half is the front one turned round, but its door is closed."""
    mesh = FacetMesh()
    end = TRAILER_END - END_WALL
    if level == 2:
        floor_sheet(mesh, "interior_floor", -1270, 1270, -end, end, LOW_FLOOR)
        return mesh
    half = trailer_quarter(level, False).add(trailer_quarter(level, True).mirrored())
    for is_front in (False, True):
        part = FacetMesh().add(half)
        end_partition(part, level, end, is_open=is_front)
        gangway_lining(part, level, end, TRAILER_END + GANGWAY_REACH)
        downlights(part, level, 1000, end - 100, LOW_CEILING[-1][1] + 13)
        downlights(part, level, 0, 1000, VESTIBULE_CEILING[-1][1], 1000)
        mesh.add(part.half_turned() if is_front else part)
    door = door_middle(level)
    return inside_the_shell(mesh.add(door).add(door.mirrored()))
