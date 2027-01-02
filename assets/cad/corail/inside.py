"""What shows through the windows and the open doors: saloons of the Vtu, compartments with their berths, platforms.

Only plain finishes, the same few for a whole coach. Seats and berths are low on triangles: they are seen from outside.
"""

from ..bb26000.sheets import Sheet, rectangle, reveal, rounded
from ..shared.facets import FacetMesh
from .dimensions import *

WALL_X, WALL_TOP = 1330, 3120
# Partition between the saloon and the platform of the doors.
SALOON_END = 9960
FLOOR_TOP = FLOOR
DARK_GLASS = "interior_display"


def both(mesh, build):
    """What `build` adds on the left, and its mirror image."""
    left = FacetMesh()
    build(left)
    mesh.add(left).add(left.mirrored())


def lining(mesh, y0, y1, windows, level):
    """Inner face of the left side, with its windows (y, width) and their sides as far as the glass."""
    holes = [rectangle(y - width / 2 - 12, y + width / 2 + 12, WINDOW_BOTTOM - 12, WINDOW_TOP + 12) for y, width in windows]
    Sheet("interior_wall", rectangle(y0, y1, FLOOR, WALL_TOP)).cut(*holes).build(mesh, lambda y, z: (WALL_X, y, z), reverse=True)
    for hole in holes:
        reveal(mesh, "interior_wall", hole, lambda y, z, depth: (WALL_X + 62 - depth, y, z), 62)
        if level == 0:
            # Around the glass, which has round corners.
            Sheet("interior_wall", hole).cut(rounded(hole.buffer(-11, join_style="mitre"), 95, 2)).build(mesh, lambda y, z: (WALL_X + 62, y, z), reverse=True)


def ceiling(mesh, y0, y1, edge=(WALL_X, WALL_TOP), paint="interior_ceiling"):
    line = [edge, (1130, 3400), (620, CEILING), (0, CEILING + 40)]
    for (x0, z0), (x1, z1) in zip(line, line[1:]):
        for s in SIDES:
            points = [(s * x0, y0, z0), (s * x0, y1, z0), (s * x1, y1, z1), (s * x1, y0, z1)]
            mesh.polygon(paint, points if s < 0 else points[::-1])


def floor(mesh, y0, y1, paint, half=WALL_X):
    mesh.polygon(paint, [(-half, y0, FLOOR), (half, y0, FLOOR), (half, y1, FLOOR), (-half, y1, FLOOR)])


def partition(mesh, y, towards, paint, gate=None, gate_paint=DARK_GLASS, edge=(WALL_X, WALL_TOP)):
    """Wall across the coach, seen from the side `towards`. `gate` is half the width of its door."""
    x, z = edge
    sheet = Sheet(paint, [(-x, FLOOR), (x, FLOOR), (x, z), (1130, 3400), (620, CEILING), (0, CEILING + 40), (-620, CEILING), (-1130, 3400), (-x, z)])
    if gate:
        sheet.paint(gate_paint, rectangle(-gate, gate, FLOOR - 5, 3080))
    sheet.build(mesh, lambda x, z: (x, y, z), reverse=towards > 0)


def platforms(mesh, shell, level):
    """Between the side doors of each end, closed towards the gangway."""
    low, high = sorted((shell.recess[0] - (40 if shell is VTU else 0), shell.recess[1] + 30))
    near = SALOON_END + 30 if shell is VTU else low
    for s in SIDES:
        y0, y1 = sorted((s * near, s * high))
        # The lining of the side stops below the header of the door, and the floor at its sill.
        edge = (HALF_WIDTH - DOOR_DEPTH - 75, 3085)
        floor(mesh, y0, y1, "interior_floor_mat", edge[0])
        ceiling(mesh, y0, y1, edge)
        partition(mesh, s * near, s, "interior_wall", 420, edge=edge)
        if shell is VU:
            partition(mesh, s * (near - 20), -s, "interior_wall", 420)
        partition(mesh, s * high, -s, "interior_wall", 400, "interior_maroon", edge)
        if level == 2:
            continue
        a, b = sorted((shell.hinge, shell.lock))
        door = rectangle(*sorted((s * (a - 6), s * (b + 6))), FLOOR - 40, DOOR_TOP + 6)

        # Riser between the sill and the floor.
        both(mesh, lambda left: left.polygon("interior_floor_mat", [(edge[0], y0, FLOOR - 15), (edge[0], y1, FLOOR - 15), (edge[0], y1, FLOOR), (edge[0], y0, FLOOR)]))
        both(mesh, lambda left: Sheet("interior_wall", rectangle(y0, y1, FLOOR, edge[1])).cut(door).build(left, lambda y, z: (edge[0], y, z), reverse=True))
        mesh.box("saloon_light", (-300, 300), sorted(((near + high) / 2 * s - 60, (near + high) / 2 * s + 60)), (CEILING - 20, CEILING + 8), without=("top",))


# Seat seen from the side, facing +Y, its foot at y = 0: (y, z) above the floor.
SEAT = [(-130, 330), (360, 345), (400, 400), (385, 460), (20, 420), (-130, 1010), (-200, 1130), (-270, 1120), (-250, 900), (-190, 330)]
SEAT_ROUGH = [(-150, 340), (390, 350), (390, 450), (10, 420), (-170, 1130), (-270, 1120), (-190, 340)]


def seat(mesh, x0, x1, y, towards, is_first, level):
    """One or two places between x0 and x1."""
    cloth, head = ("interior_seat", "interior_seat_first_headrest") if is_first else ("interior_seat_headrest", "interior_seat_headrest")
    place = lambda a, b: (y + towards * a, FLOOR + b)
    mesh.prism(cloth, "x", [place(a, b) for a, b in (SEAT if level == 0 else SEAT_ROUGH)], (x0 + 30, x1 - 30))
    if level:
        return
    # White shell behind it, and the headrests.
    back = [(-262, 300), (-284, 1080), (-300, 1080), (-282, 300)]
    mesh.prism("interior_seat_shell", "x", [place(a, b) for a, b in back], (x0 + 10, x1 - 10))
    places = 1 if x1 - x0 < 700 else 2
    step = (x1 - x0) / places
    for k in range(places):
        a = x0 + step * k
        if is_first:
            rest = [(-118, 900), (-172, 1136), (-214, 1136), (-180, 900)]
            mesh.prism(head, "x", [place(p, q) for p, q in rest], (a + 90, a + step - 90))
    for x in (x0 + 4, x1 - 54):
        mesh.box("interior_seat_shell" if not is_first else "interior_seat_panel", (x, x + 50), sorted((y + towards * -190, y + towards * 230)), (FLOOR + 585, FLOOR + 640))
    middle = (x0 + x1) / 2
    mesh.box("interior_seat_panel", (middle - 130, middle + 130), sorted((y + towards * -60, y + towards * 200)), (FLOOR, FLOOR + 335), without=("top", "bottom"))


def rows(first, pitch, count):
    """Two groups of seats that face the middle of the coach: (y, way they look)."""
    for s in SIDES:
        for k in range(count):
            yield s * (first + pitch * k), -s


def racks(mesh, level):
    """Luggage racks over the windows, with the lights under their edge."""

    def rack(left):
        a, b = -SALOON_END + 60, SALOON_END - 60
        left.prism("interior_aluminium", "y", [(1325, 3080), (1080, 3100), (800, 3160), (790, 3195), (780, 3192), (792, 3152), (1078, 3090), (1325, 3070)], (a, b))
        left.box("saloon_light", (1130, 1185), (a + 40, b - 40), (3058, 3092), without=("top", "front", "rear"))

    both(mesh, rack)


def curtains(mesh, shell, level):
    """Gathered on both sides of each window."""

    def pair(left):
        for index, y in enumerate(shell.windows):
            for s in SIDES:
                edge = y + s * (shell.window_width / 2 + 60)
                width = 230 + 60 * ((index * 7 + (s > 0) * 3) % 4) / 3
                line = [(1285 + 22 * (-1) ** k, edge - s * width * k / 4) for k in range(5)]
                for (x0, y0), (x1, y1) in zip(line, line[1:]):
                    points = [(x0, y0, 2000), (x1, y1, 2000), (x1, y1, 3075), (x0, y0, 3075)][:: -s]
                    left.polygon("interior_blind", points)
                    left.polygon("interior_blind", [(x - 3, y_, z) for x, y_, z in points[::-1]])

    both(mesh, pair)


def saloon(is_first):
    def build(level):
        mesh = FacetMesh()
        a, b = -SALOON_END, SALOON_END
        both(mesh, lambda left: lining(left, a, b, [(y, VTU.window_width) for y in VTU.windows], level))
        floor(mesh, a, b, "interior_carpet" if is_first else "interior_floor_mat")
        ceiling(mesh, a, b)
        for s in SIDES:
            partition(mesh, s * SALOON_END, -s, DARK_GLASS, 420, "interior_maroon")
        platforms(mesh, VTU, level)
        if level == 2:
            for s in SIDES:
                mesh.box("interior_seat" if is_first else "interior_seat_headrest", tuple(sorted((s * 340, s * 1300))), (a + 500, b - 500), (FLOOR + 330, FLOOR + 850), without=("bottom",))
            return mesh
        racks(mesh, level)
        curtains(mesh, VTU, level)
        if is_first:
            for y, way in rows(960, 985, 9):
                seat(mesh, 270, 1310, y, way, True, level)
                seat(mesh, -1310, -770, y, way, True, level)
        else:
            for y, way in rows(770, 880, 11):
                seat(mesh, 300, 1310, y, way, False, level)
                seat(mesh, -1310, -300, y, way, False, level)
        # Tables between the seats of the middle, which face each other.
        for x0, x1 in ((420, 1310), (-1310, -790 if is_first else -420)):
            mesh.box("interior_table", (x0, x1), (-250, 250), (FLOOR + 690, FLOOR + 718))
            mesh.box("interior_seat_panel", ((x0 + x1) / 2 - 30, (x0 + x1) / 2 + 30), (-40, 40), (FLOOR, FLOOR + 690), without=("top", "bottom"))
        return mesh

    return build


# Compartment coach: the corridor runs along the right side.
CORRIDOR = -560
BAY = 1890
BERTH_HEIGHTS = (420, 1010, 1640)


def compartments(level):
    mesh, last = FacetMesh(), 11.0 * BAY / 2
    end = VU.recess[0]
    windows = [(y, VU.window_width) for y in VU.windows] + [(s * VU.small_windows[0], VU.small_width) for s in SIDES]
    both(mesh, lambda left: lining(left, -end, end, windows, level))
    floor(mesh, -end, end, "interior_floor_mat")
    ceiling(mesh, -end, end)
    platforms(mesh, VU, level)
    # Wall of the corridor: both faces.
    corridor = Sheet("interior_wall", rectangle(-last, last, FLOOR, 3580))
    for k in range(11):
        y = VU.windows[k]
        corridor.paint("interior_maroon", rectangle(y - 330, y + 330, FLOOR - 5, 2080)).paint(DARK_GLASS, rectangle(y - 330, y + 330, 2080, 3080))
    corridor.build(mesh, lambda y, z: (CORRIDOR, y, z), reverse=True)
    Sheet("interior_wall", rectangle(-last, last, FLOOR, 3580)).build(mesh, lambda y, z: (CORRIDOR + 30, y, z))
    for k in range(12):
        y = (k - 5.5) * BAY
        for face, way in ((y - 15, -1), (y + 15, 1)):
            # The ends also close the toilets off.
            reach = -WALL_X if k in (0, 11) else CORRIDOR + 30
            points = [(reach, face, FLOOR), (WALL_X, face, FLOOR), (WALL_X, face, WALL_TOP), (1130, face, 3400), (620, face, CEILING), (reach, face, CEILING if reach > -700 else WALL_TOP)]
            mesh.polygon("interior_wall", points if way < 0 else points[::-1])
    if level == 2:
        return mesh
    for k in range(11):
        y = VU.windows[k]
        mesh.box("saloon_light", (250, 550), (y - 90, y + 90), (CEILING - 30, CEILING + 15), without=("top",))
        mesh.box("saloon_light", (-1000, -860), (y - 60, y + 60), (3440, 3475), without=("top",))
        if k == 0:
            # Compartment of the attendant: a desk and a locker.
            mesh.box("interior_table", (500, 1310), (y - 860, y - 300), (FLOOR + 720, FLOOR + 750))
            mesh.box("interior_maroon", (-500, 200), (y + 380, y + 900), (FLOOR, FLOOR + 1900), without=("bottom",))
            continue
        for s in SIDES:
            for j, height in enumerate(BERTH_HEIGHTS):
                outer, inner = y + s * (BAY / 2 - 18), y + s * (BAY / 2 - 18 - 620)
                z = FLOOR + height
                mesh.box("interior_seat_panel", (-510, 1320), sorted((outer, inner)), (z - 90, z))
                if level == 0:
                    # Sheet and pillow, not on every berth.
                    if (k * 5 + j * 3 + (s > 0)) % 7 != 0:
                        mesh.box("interior_seat_shell", (880, 1290), sorted((outer - s * 60, inner + s * 60)), (z + 1, z + 95), without=("bottom",))
                        mesh.box("interior_blind", (-480, 860), sorted((outer - s * 20, inner + s * 20)), (z + 1, z + 45), without=("bottom",))
        if level == 0 and k % 3 == 1:
            # Blind half down.
            x = WALL_X + 10
            half = VU.window_width / 2 + 8
            points = [(x, y - half, 2620), (x, y + half, 2620), (x, y + half, WINDOW_TOP + 8), (x, y - half, WINDOW_TOP + 8)]
            mesh.polygon("interior_ceiling", points)
            mesh.polygon("interior_ceiling", [(x - 6, a, b) for x, a, b in points[::-1]])
    return mesh
