"""Seats, folding seats, benches and tables.

A seat is made around the middle of its cushion, at floor level, facing the rear: `u` goes forwards
for the passenger. Measured on photos, see REFERENCES.md.
"""

import math
from functools import cache

from ..shared.facets import FacetMesh
from .painted_parts import tagged
from .saloon_shapes import bent, lining, loft, rounded, tube, upright

# Names of (cushions, headrest).
SECOND_CLASS = ("interior_seat", "interior_seat_headrest")
FIRST_CLASS = ("interior_seat_first", "interior_seat_first_headrest")
SHELL = "interior_seat_shell"
# Distance from the reference of a seat to its back and to the front of its cushion.
SEAT_BACK, SEAT_FRONT = 190, 457

# Half sections, from the side to the middle: (share of the half width, distance towards the passenger).
BACK_SECTION = [(1, -60), (1, -28), (0.975, -10), (0.92, 0), (0.8, 3), (0.55, -8), (0, -12)]
HEAD_SECTION = [(1, -90), (1.02, -20), (1, 15), (0.975, 30), (0.93, 40), (0.87, 42), (0.8, 37), (0.7, 24), (0.5, 6), (0, 0)]
CUSHION_SECTION = [(1, -95), (1, -28), (0.97, -9), (0.91, 0), (0.6, -5), (0, -8)]
SHELL_SECTION = [(1, 88), (1, 30), (0.965, 8), (0.9, 0)]

BACK_LINE = [(30, 425), (2, 540), (-22, 690), (-62, 840), (-99, 985)]
HEAD_LINE = [(-126, 955), (-98, 983), (-116, 1110), (-131, 1150), (-152, 1174), (-164, 1181)]
CUSHION_LINE = [(-20, 424), (220, 430), (370, 446), (420, 440), (443, 425), (455, 398), (457, 345)]
SHELL_LINE = [(425, 330), (180, 290), (20, 285), (-70, 330), (-120, 430), (-150, 640), (-180, 950), (-190, 1165), (-176, 1190)]
# The sides of the shell are less deep near its top.
SHELL_RIM = {6: 0.75, 7: 0.35, 8: 0.1}



def whole(half):
    return half + [(-share, depth) for share, depth in half[::-1] if share]


def shell(mesh, half):
    """White moulded shell around the back and under the cushion."""
    section, rings = whole(SHELL_SECTION), []
    for index, (u, z) in enumerate(SHELL_LINE):
        before, after = SHELL_LINE[max(index - 1, 0)], SHELL_LINE[min(index + 1, len(SHELL_LINE) - 1)]
        length = math.dist(before, after)
        # Towards the passenger: the line goes backwards under the seat, then up.
        normal = ((after[1] - before[1]) / length, -(after[0] - before[0]) / length)
        rim = SHELL_RIM.get(index, 1)
        rings.append([(share * half, u + normal[0] * depth * rim, z + normal[1] * depth * rim) for share, depth in section])
    loft(mesh, SHELL, rings)
    for side in (1, -1):
        rims = [ring[0] if side > 0 else ring[-1] for ring in rings]
        inner = [(x - side * 24, u, z) for x, u, z in rims]
        for a, b, c, d in zip(rims, rims[1:], inner[1:], inner):
            mesh.patch(SHELL, [a, b, c, d] if side > 0 else [d, c, b, a])
    # Folding table and its holder on the back.
    slope = -30 / 310
    faces = []
    for depth, x, low, high in ((-6, half * 0.7, 600, 930), (13, half * 0.66, 612, 918)):
        faces.append([(side * x, -150 + (z - 640) * slope - depth, z) for side, z in ((1, low), (-1, low), (-1, high), (1, high))])
    loft(mesh, "interior_seat_panel", faces, closed=True)
    mesh.patch("interior_seat_panel", faces[1][::-1])
    mesh.box("interior_seat_panel", (-half * 0.72, half * 0.72), (-176, -140), (535, 560))


def armrest(mesh, x, raised, covers):
    """Arm on a round hub, white with a padded top."""
    hub = (-62, 655)
    angle = math.radians(100 if raised else 2)
    along, up = (math.cos(angle), math.sin(angle)), (-math.sin(angle), math.cos(angle))

    def ring(distance, half_height, half_width, drop):
        points = []
        for step in range(10):
            turn = 2 * math.pi * (step + 0.5) / 10
            side, height = half_width * math.cos(turn), half_height * math.sin(turn) - drop
            points.append((x + side, hub[0] + along[0] * distance + up[0] * height, hub[1] + along[1] * distance + up[1] * height))
        return points

    rings = [ring(20, 26, 19, 0), ring(110, 25, 22, 2), ring(280, 20, 22, 8), ring(312, 16, 18, 10), ring(324, 8, 9, 12)]
    loft(mesh, lambda strip, index: covers if strip in (0, 1, 2, 3) and index in (0, 1) else SHELL, rings, closed=True)
    mesh.patch(SHELL, rings[-1][::-1])
    mesh.turned(SHELL, "x", (x, *hub), [(-22, 0), (-22, 40), (22, 40), (22, 0)], 12)


def grab_loop(mesh, x):
    """Handle over the corner of an aisle seat."""
    turns = [math.radians(180 - 15 * step) for step in range(13)]
    points = [(x - 74, -174, 1165), *((x + 70 * math.cos(turn), -170, 1215 + 92 * math.sin(turn)) for turn in turns), (x + 74, -174, 1165)]
    tube(mesh, SHELL, points, 25, 10)


def upholstery(mesh, half, covers):
    fabric, headrest = covers
    loft(mesh, fabric, [[(share * half, u + depth, z) for share, depth in whole(BACK_SECTION)] for u, z in BACK_LINE])
    # The wings of the headrest fade at its top.
    fades = (0.5, 1, 1, 0.8, 0.4, 0)
    loft(
        mesh, headrest,
        [
            [(share * half, max(u + (depth * fade if depth > 0 else depth), -168), z) for share, depth in whole(HEAD_SECTION)]
            for (u, z), fade in zip(HEAD_LINE, fades)
        ],
    )  # fmt: skip
    loft(mesh, fabric, [[(share * half, u, max(z + depth, 340)) for share, depth in whole(CUSHION_SECTION)] for u, z in CUSHION_LINE])


@cache
def full_seat(half, covers, with_loop, loop_side):
    passenger_class = "first_class" if covers == FIRST_CLASS else "second_class"
    cushions, moulding = FacetMesh(), FacetMesh()
    upholstery(cushions, half, covers)
    shell(moulding, half + 12)
    mesh = tagged(cushions, f"{passenger_class}_seat").add(tagged(moulding, f"{passenger_class}_shell"))
    if with_loop:
        grab_loop(mesh, loop_side * (half - 95))
    return mesh


def leg(mesh, x):
    """Curved white foot under the aisle seat."""
    side = [(-60, 300), (150, 300), (110, 190), (95, 0), (-45, 0), (-20, 150)]
    mesh.prism(SHELL, "x", side, (x - 32, x + 32))


def litter_pod(mesh, x):
    """Small bin that hangs under the armrest, on the aisle."""
    rings = [
        [(x + a * math.cos(2 * math.pi * k / 10), 10 + b * math.sin(2 * math.pi * k / 10) + shift, z) for k in range(10)]
        for a, b, shift, z in ((18, 45, 40, 150), (34, 80, 25, 190), (42, 100, 0, 300), (40, 102, -8, 400))
    ]
    loft(mesh, SHELL, rings, closed=True)
    mesh.patch(SHELL, rings[0][::-1])
    mesh.polygon("interior_dark_slot", [(px, u, 398) for px, u, _ in rings[-1]])


def row(mesh, level, s, facing, floor, seats, half=220, covers=SECOND_CLASS, raised=(), plinth=False):
    """Seats side by side. `seats` are the middles of the cushions, the aisle seat last."""
    part = FacetMesh()
    if level:
        first, last = seats[0] + half, seats[-1] - half
        part.box(covers[0], (last, first), (-20, SEAT_FRONT), (300, 440))
        part.prism(SHELL, "x", [(-60, 300), (-190, 1185), (-150, 1185), (-20, 300)], (last, first))
        part.prism(covers[0], "x", [(-20, 440), (-150, 960), (-94, 960), (25, 440)], (last, first))
        part.prism(covers[1], "x", [(-150, 960), (-155, 1181), (-80, 1160), (-80, 960)], (last, first))
    else:
        for x in seats:
            is_aisle_seat = x == seats[-1]
            part.add(full_seat(half, covers, is_aisle_seat, -1).moved(x=x))
        aisle_arm = seats[-1] - half - 30
        arms = [aisle_arm]
        if len(seats) > 1:
            arms.append((seats[0] + seats[1]) / 2)
        else:
            arms.append(seats[0] + half + 26)
        for index, x in enumerate(arms):
            armrest(part, x, index in raised, covers[1])
        if not plinth:
            leg(part, seats[-1])
            part.box("interior_aluminium", (seats[-1], seats[0] + half), (20, 90), (262, 292))
            litter_pod(part, aisle_arm + 16)
    mesh.add(part.mapped(lambda point: (point[0], s + facing * point[1], floor + point[2]), reverse=facing < 0))


def table(mesh, level, s, floor, x0, x1):
    """Table of a facing bay: four folding leaves on one post."""
    top = floor + 735
    if level:
        mesh.box("interior_table", (x0, x1), (s - 190, s + 190), (top - 30, top))
        return
    middle = (x0 + x1) / 2
    for low, high, is_aisle_end in ((x0, middle - 5, True), (middle + 5, x1, False)):
        for direction in (-1, 1):
            wide, narrow = 205, 150
            ends = (narrow, wide) if is_aisle_end else (wide, narrow)
            outline = [(low, 5), (high, 5), (high, ends[1]), (low, ends[0])]
            outline = rounded([(x, s + direction * y) for x, y in outline], 38, 2, closed=True)
            under = [(x, y, top - 24) for x, y in outline]
            upper = [(x, y, top) for x, y in outline]
            loft(mesh, "interior_table_edge", [under, upper], closed=True)
            counter_clockwise = direction > 0
            mesh.polygon("interior_table", upper if counter_clockwise else upper[::-1])
            mesh.polygon("interior_table_edge", under[::-1] if counter_clockwise else under)
    mesh.box("interior_dark_slot", (x0 + 60, x1 - 40), (s - 26, s + 26), (top - 52, top - 24))
    post = x0 + 190
    mesh.turned("interior_aluminium", "z", (post, s, 0), [(floor, 62), (floor + 12, 58), (floor + 26, 27), (top - 50, 27), (top - 50, 0), (floor, 0)], 12)


def folding_seat(mesh, level):
    """Folded seat on a wall, facing the rear, from its lower edge up."""
    if level:
        mesh.box("interior_seat", (-190, 190), (0, 60), (330, 800))
        mesh.box(SHELL, (-205, 205), (0, 95), (300, 610))
        return
    back = [(1, 0), (1, 40), (0.96, 52), (0.88, 58), (0.5, 52), (0, 50)]
    line = [(0, 560, 185), (0, 740, 178), (-8, 800, 168), (-26, 822, 158), (-58, 828, 150)]
    loft(mesh, "interior_seat", [[(share * half, max(u + depth, 0), z) for share, depth in whole(back)] for u, z, half in line])
    # Underside of the raised cushion, slightly bulged.
    pan = [(1, 0), (1, 72), (0.97, 84), (0.9, 90), (0.45, 98), (0, 100)]
    line = [(-30, 292), (-8, 300), (0, 330), (6, 460), (0, 590), (-8, 612), (-30, 618)]
    loft(mesh, SHELL, [[(share * 205, max(u + depth, 0), z) for share, depth in whole(pan)] for u, z in line])
    # Back, seen through the window when the seat is on the side of the car.
    edge = [(205, 292), (205, 618), (185, 640), (178, 740), (168, 800), (150, 828)]
    mesh.polygon(SHELL, [(x, 1, z) for x, z in edge] + [(-x, 1, z) for x, z in edge[::-1]])
    for side in (-1, 1):
        mesh.box(SHELL, (side * 206, side * 222), (0, 70), (270, 350), without=("front",))


def place_folding_seat(mesh, level, x, s, floor, turn):
    """`turn` is "rear" on a wall across the car, or "aisle" on the left side."""
    seat = FacetMesh()
    folding_seat(seat, level)
    if turn == "rear":
        mesh.add(seat.moved(x, s, floor))
    else:
        mesh.add(seat.mapped(lambda point: (x - point[1], s + point[0], floor + point[2])))


BENCH_CUSHION = [(0, 330), (0, 420), (10, 442), (32, 452), (240, 446), (440, 440)]
BENCH_BACK = [(440, 440), (462, 560), (486, 760), (500, 850), (520, 868), (600, 872)]


def corner_bench(mesh, level, first, last, floor, has_corner=True):
    """Bench along the side, seen from the aisle, turning at its front end to face the gangway."""
    wall_x = lining(0, floor)[0] - 4
    inner = 410
    if level:
        mesh.box("interior_seat", (wall_x - 480, wall_x), (first, last), (floor, floor + 450))
        if has_corner:
            mesh.box("interior_seat", (inner, wall_x), (first - 60, first), (floor, floor + 1000))
        return
    profile = BENCH_CUSHION + BENCH_BACK[1:]
    depth = 560

    # Rings run from the last end of the wall part, around the corner, to the aisle end.
    turn_radius = 170
    centre = (wall_x - depth - turn_radius, first + depth + turn_radius)
    rings = [[(wall_x - depth + reach, s, floor + z) for reach, z in profile] for s in (last, centre[1] if has_corner else first)]
    if has_corner:
        for step in range(1, 7):
            turn = math.radians(15 * step)
            rings.append(
                [
                    (centre[0] + (turn_radius + reach) * math.cos(turn), centre[1] - (turn_radius + reach) * math.sin(turn), floor + z)
                    for reach, z in profile
                ]
            )
        rings.append([(inner, centre[1] - turn_radius - reach, floor + z) for reach, z in profile])
    loft(mesh, "interior_seat", rings, hollow=True)
    # Ends, plinth and back of the transverse part.
    for ring, is_first in ((rings[0], True), (rings[-1], False)):
        x, s = min(ring[-1][0], wall_x), ring[-1][1]
        outline = ring + [(x, s, floor + 330)]
        mesh.polygon("interior_seat", outline if is_first else outline[::-1])
    recess = []
    for index, ring in enumerate(rings):
        (x0, s0, _), (x1, s1, _) = ring[0], ring[-1]
        length = math.dist((x0, s0), (x1, s1))
        recess.append((x0 + (x1 - x0) * 45 / length, s0 + (s1 - s0) * 45 / length))
    for material, low, high in (("interior_wall_panel", 0, 200), ("interior_grille", 200, 335)):
        loft(mesh, material, [[(x, s, floor + low), (x, s, floor + high)] for x, s in recess])
    for ring, inside, is_first in ((rings[0], recess[0], True), (rings[-1], recess[-1], False)):
        x, s = min(ring[-1][0], wall_x), ring[-1][1]
        side = [(*inside, floor), (x, s, floor), (x, s, floor + 335), (*inside, floor + 335)]
        mesh.polygon("interior_wall_panel", side if is_first else side[::-1])
    if has_corner:
        mesh.box(SHELL, (inner, wall_x), (first - 30, first), (floor, floor + 885), without=("bottom", "left"))
        mesh.box(SHELL, (inner - 14, inner), (first - 30, first + 330), (floor, floor + 340), without=("bottom",))


def luggage_tower(mesh, level, x, s, floor):
    """White column with a handle, in the aisle of the first class."""
    if level:
        mesh.box(SHELL, (x - 130, x + 130), (s - 190, s + 190), (floor, floor + 1050), without=("bottom",))
        return

    def ring(z, grow, slope=0):
        outline = rounded([(x - 125 - grow, s - 180 - grow), (x + 125 + grow, s - 180 - grow), (x + 125 + grow, s + 180 + grow), (x - 125 - grow, s + 180 + grow)], 110, 3, closed=True)
        return [(px, py, z + slope * (py - s) / 180) for px, py in outline]

    rings = [ring(floor, 34), ring(floor + 60, 30), ring(floor + 90, 4), ring(floor + 1000, 0, 45), ring(floor + 1025, -16, 45)]
    loft(mesh, SHELL, rings, closed=True)
    mesh.patch(SHELL, rings[-1])
    tube(mesh, "interior_stainless", bent([(x - 100, s - 40, floor + 1000), (x - 100, s - 40, floor + 1160), (x + 100, s - 40, floor + 1160), (x + 100, s - 40, floor + 1000)], 90), 34)
    upright(mesh, "interior_sign_black", s - 187, [(x - 60, floor + 860), (x + 60, floor + 860), (x + 60, floor + 920), (x - 60, floor + 920)])
