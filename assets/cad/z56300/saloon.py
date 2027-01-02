"""What shows through the windows and the open doors: the cab as seen from outside, and the nodes of the saloons, whose parts
are in saloon_seats.py, saloon_rooms.py and saloon_ends.py, and their places in saloon_layout.py.

The cab as it shows from outside is in finishes that are not lit.
"""

from shapely.geometry import box

from ..shared.facets import FacetMesh
from . import nose, saloon_ends, saloon_layout, saloon_rooms, saloon_seats
from .dimensions import *
from .skin import SKIN, area, facing, outline, reveal, sheet

ROWS = BENDS
# Nodes of each painted unit, and the plain finishes: lamps and glass.
NODES = {
    "interior_z56300_cloth": saloon_seats.CLOTH,
    "interior_z56300_hard": saloon_seats.HARD | saloon_rooms.HARD | saloon_ends.HARD,
    "interior_z56300_floor": saloon_ends.FLOOR,
}
FITTINGS = saloon_rooms.LIGHTS | saloon_ends.FITTINGS
placed = {node for parts in saloon_layout.PARTS.values() for node, *_ in parts}
drawn = {name for nodes in (*NODES.values(), FITTINGS) for name in nodes}
assert placed == drawn, f"drawn but not placed, or the other way: {placed ^ drawn}"


def cab_from_outside(level):
    """Bulk of the cab behind the windscreen: linings, rear wall, desk, cabinets, seat."""
    mesh, half = FacetMesh(), FacetMesh()
    floor, top, rear = 1180, 3560, 3700
    if level == 2:
        sheet(half, nose.FACE, "cabin_dark", nose.windscreen(), depth=80, rows=nose.FAR_ROWS, columns=nose.FAR_COLUMNS)
        return mesh.add(half).add(half.mirrored())
    facing(half, "cabin_lining", [(0, rear, floor), (1400, rear, floor), (1390, rear, 3200), (1360, rear, 3260), (0, rear, 3260)], (0, -1, 0))
    facing(half, "cabin_dark", [(0, 1500, floor), (1180, 1700, floor), (1380, 2450, floor), (1400, rear, floor), (0, rear, floor)], (0, 0, 1))
    facing(half, "cabin_lining", [(0, 1750, top), (900, 1950, top), (1060, 2150, top), (1330, 2700, 3260), (0, 2700, 3260)], (0, 0, -1))
    facing(half, "cabin_lining", [(0, 2700, 3260), (1380, 2700, 3260), (1360, rear, 3260), (0, rear, 3260)], (0, 0, -1))
    facing(half, "cabin_dark", [(0, 1750, top), (900, 1950, top), (860, 2080, 3715), (0, 1890, 3715)], (0, -1, 0))
    # Linings: the skin of the nose and of the side, seen from inside.
    lined = FacetMesh()
    rows, columns = (2700, 3300, 3700), (450, 800, 1180, 1590)
    around = box(0, 2300, nose.EDGE, 3950).difference(nose.windscreen())
    sheet(lined, nose.FACE, "cabin_lining", around, depth=75, rows=rows, columns=columns)
    sheet(lined, SKIN, "cabin_lining", outline((2440, 1180), (rear, 1180), (rear, 3270), (2440, 3270)), [area(*nose.DOOR_GLASS)], depth=75, rows=ROWS)
    half.add(lined.reversed())
    reveal(half, SKIN, "cabin_dark", area(*nose.DOOR_GLASS), 75, 38, rows=ROWS)
    edge = [(0, 1560), (420, 1600), (760, 1800), (1000, 2150), (1150, 2450)]
    back = [(0, 860), (420, 880), (760, 1000), (1050, 1380), (1230, 1900)]
    # Shelf from the desk to the skin.
    skin = [nose.FACE.place(u, 2240, 60) for u in (0, 450, 800, 1180, 1590, 1900)]
    facing(half, "cabin_dark", [*skin, (1390, 2450, 2240), (1150, 2450, 2240), *[(x, s, 2240) for x, s in reversed(back)]], (0, 0, 1))
    for (a, b), (c, d) in zip(zip(edge, edge[1:]), zip(back, back[1:])):
        for three in ([(a[0], a[1], 2060), (c[0], c[1], 2240), (d[0], d[1], 2240)], [(a[0], a[1], 2060), (d[0], d[1], 2240), (b[0], b[1], 2060)]):
            facing(half, "cabin_desk", three, (0, 0, 1))
        facing(half, "cabin_dark", [(b[0], b[1], floor), (a[0], a[1], floor), (a[0], a[1], 2060), (b[0], b[1], 2060)], (-0.1, 1, 0))
    # Cabinets with the screens, on both sides of the windscreen.
    low = [(820, 1480), (760, 1850), (1010, 2550), (1290, 2550), (1180, 1900)]
    high = [(790, 2050), (740, 2200), (960, 2650), (1160, 2650), (980, 2250)]
    half.closed("cabin_dark", [[(x, s, 2240) for x, s in low][::-1], [(x, s, 3400) for x, s in high], *([(*low[k], 2240), (*low[(k + 1) % 5], 2240), (*high[(k + 1) % 5], 3400)] for k in range(5)), *([(*low[k], 2240), (*high[(k + 1) % 5], 3400), (*high[k], 3400)] for k in range(5))])
    mesh.add(half).add(half.mirrored())
    if level == 0:
        mesh.box("cabin_dark", (-260, 260), (2560, 3050), (1620, 1750))
        mesh.prism("cabin_dark", "x", [(3000, 1740), (3090, 1740), (3190, 2520), (3120, 2530)], (-250, 250))
        mesh.prism("cabin_dark", "x", [(3130, 2540), (3200, 2540), (3200, 2760), (3140, 2760)], (-150, 150))
        mesh.box("cabin_dark", (-120, 120), (2700, 2900), (floor, 1620), without=("top", "bottom"))
    return mesh
