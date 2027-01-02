"""What keeps its plain finish: the glass, and what shows of the cab behind it."""

from .cab_shell import corner, front
from .ends import lenses, wiper  # noqa: F401, they are fittings too
from .shell import *

LINING, DESK, DARK = "cabin_lining", "cabin_dark", "cabin_dark"


def glass(level):
    mesh = FacetMesh()
    for side in SIDES:
        pane = Polygon([(side * x, min(z, EAVES)) for x, z in WINDSCREEN]).buffer(-GLASS_MARGIN + 4, join_style="mitre")
        Sheet("express_glass", pane).build(mesh, lambda x, z: front(x, z, 13))
        y0, y1, z0, z1 = -DOOR_WINDOW[1] - 3, -DOOR_WINDOW[0] + 3, DOOR_WINDOW[2] - 3, DOOR_WINDOW[3] + 3
        if level < 2:
            body_face(side).sheet(mesh, "express_glass", line(y0, y1, z0, z1), depth=22)
    return mesh


def jamb(mesh, face, material, shape, start, end):
    """Sides of an opening between the glass and the lining."""
    ring = list(shapely.geometry.polygon.orient(shape).exterior.coords)[:-1]
    for a, b in zip(ring, ring[1:] + ring[:1]):
        corners = [face.place(*a, start), face.place(*b, start), face.place(*b, end), face.place(*a, end)]
        mesh.patch(material, corners[::-1] if face.is_reversed else corners)


def cab_numbers(level):
    """1 and 2 beside the doors: the cabs share one painted model, so their digits are shapes."""
    from .inscriptions import cab_number

    return cab_number("1").add(cab_number("2").half_turned())


def interior(level):
    """Linings, desk and seats, seen from outside only: the cab itself is another model."""
    mesh = FacetMesh()
    half = half_width(8600) - 60
    floor, ceiling, back, nose = CAB_FLOOR + 560, 3258, -7360, -8960
    inside = FacetMesh()
    inside.box(LINING, (-half, half), (nose, back), (floor, ceiling), without=("front", "left", "right"))
    mesh.add(inside.reversed())
    for side in SIDES:
        wall = Face(lambda y, z, depth=0, side=side: (side * (half_width(y) - 50), y, z), side > 0)
        wall.sheet(mesh, LINING, [(nose + 330, floor), (back, floor), (back, ceiling), (nose, ceiling)], [line(-DOOR_WINDOW[1], -DOOR_WINDOW[0], DOOR_WINDOW[2], DOOR_WINDOW[3])] if level < 2 else [])
    # Lining of the corners and of the frame of the windscreens, which shows through the other panes.
    for side in SIDES:
        rows = [[(side * (x - 50), y + 40, z) for x, y, z in corner(z, 4)] for z in (floor, EAVES - 4)]
        strips(mesh, LINING, rows, (side * 1600, -9600, 2900))
    panes = [Polygon([(side * x, min(z, EAVES - 2)) for x, z in WINDSCREEN]).buffer(-GLASS_MARGIN, join_style="mitre") for side in SIDES]
    for pane in panes:
        jamb(mesh, Face(front), "window_rubber", pane, 8, 53)
    for side in SIDES if level == 0 else ():
        jamb(mesh, body_face(side), "window_rubber", line(-DOOR_WINDOW[1], -DOOR_WINDOW[0], DOOR_WINDOW[2], DOOR_WINDOW[3]), 24, 51)
    Sheet(LINING, line(-1180, 1180, 2560, EAVES - 4)).cut(*panes).build(mesh, lambda x, z: front(x, z, 52), (), (0,), reverse=True)
    # Desk of the driver on the left, lower table of the assistant.
    mesh.prism(DESK, "x", [(-8790, floor), (-8790, 2640), (-8760, 2740), (-8640, 2740), (-8560, 2470), (-8160, 2440), (-8160, floor)], (80, 1210))
    mesh.prism(DESK, "x", [(-8790, floor), (-8790, 2540), (-8420, 2460), (-8420, floor)], (-1210, 80))
    if level == 0:
        mesh.prism(DARK, "x", [(-8600, 2640), (-8590, 2660), (-8130, 2560), (-8130, 2536)], (480, 800))
        for x in (640, -700):
            mesh.box(DARK, (x - 220, x + 220), (-7990, -7910), (2080, 2620))
            mesh.box(DARK, (x - 230, x + 230), (-7990, -7560), (2070, 2110))
    return mesh
