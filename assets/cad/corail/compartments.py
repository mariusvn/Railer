"""Inside of the couchette coach: compartments with their berths, corridor, platforms.

UNITS, NODES and PARTS go through coach.py and outside_build.py, see compartments_layout.py.
"""

from ..bb26000.sheets import Sheet, rectangle
from ..shared.facets import FacetMesh
from .dimensions import *
from .inside import DARK_GLASS, WALL_TOP, WALL_X, both, ceiling, floor, lining, platforms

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


# {painted unit: {node: what builds it}}, the units of compartments_layout.py.
NODES = {}
