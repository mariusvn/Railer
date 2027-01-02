"""Folding doors. A narrow panel turns inwards on the jamb and carries the wide one, which has the window and folds back
against it: once open, both stand across the coach and show the inner face of the wide one.

Each panel is made around its own hinge: x outwards, y along the coach. See `hinges` for their places.
"""

from ..bb26000.sheets import Sheet, rectangle, reveal, rounded
from ..bb63500.surfaces import finely
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import chamfered_box, rod, spindle, tube
from .body import HANDRAIL_SIDES
from .dimensions import *

PAINT = {VTU: ("coach_orange", "coach_orange"), VU: ("coach_door_white", "coach_orange")}
# Between the axis of the fold and the outer face, which keeps both panels apart once folded.
CLEAR = 5
WINDOW_LOW, WINDOW_HIGH = 2105, 2955


def hinges(shell, is_rear):
    """Metres: place of the narrow panel of the left side, then of the wide one on it, and the way they turn."""
    sign = 1 if is_rear else -1
    x = HALF_WIDTH - DOOR_DEPTH - 6 - LEAF
    first, second = (x / 1000, sign * shell.hinge / 1000, 0), ((LEAF + CLEAR) / 1000, sign * (shell.fold - shell.hinge) / 1000, 0)
    return first, second, sign * math.copysign(1, shell.fold - shell.hinge)


def panel(mesh, shell, x0, width, hole=None):
    """From y = 0 to `width`, which may be negative."""
    outer, inner = PAINT[shell]
    a, b = sorted((0, width))
    x1 = x0 + LEAF
    shape = rectangle(a, b, DOOR_BOTTOM, DOOR_TOP)
    for paint, x, is_back in ((outer, x1, False), (inner, x0, True)):
        sheet = Sheet(paint, shape)
        if hole is not None:
            if not detail_shapes.is_lean:
                sheet.paint("window_gasket", hole.buffer(30))
            sheet.cut(hole)
        sheet.build(mesh, lambda y, z, x=x: (x, y, z), reverse=is_back)
    for points in ([(a, DOOR_BOTTOM), (b, DOOR_BOTTOM)], [(b, DOOR_BOTTOM), (b, DOOR_TOP)], [(b, DOOR_TOP), (a, DOOR_TOP)], [(a, DOOR_TOP), (a, DOOR_BOTTOM)]):
        (ya, za), (yb, zb) = points
        mesh.patch("window_gasket", [(x1, ya, za), (x0, ya, za), (x0, yb, zb), (x1, yb, zb)])
    if hole is not None:
        reveal(mesh, "window_gasket", hole, lambda y, z, depth: (x1 - depth, y, z), LEAF)


def narrow(shell, is_rear):
    def build(level):
        mesh = FacetMesh()
        width = (1 if is_rear else -1) * (shell.fold - shell.hinge)
        panel(mesh, shell, 0, width - math.copysign(2, width))
        if level == 0 and not detail_shapes.is_lean:
            for z in (1330, 2920):
                rod(mesh, "handle_steel", (LEAF + 2, width, z - 50), (LEAF + 2, width, z + 50), 7, 8)
        return mesh

    return build


def glass_outline(width):
    way = math.copysign(1, width)
    return rectangle(way * 70, width - way * 75, WINDOW_LOW, WINDOW_HIGH)


def wide(shell, is_rear):
    def build(level):
        mesh = FacetMesh()
        width = (1 if is_rear else -1) * (shell.lock - shell.fold)
        way = math.copysign(1, width)
        hole = glass_outline(width)
        if level == 0:
            hole = rounded(hole, 95, finely(2, 6))
        x0, x1 = -LEAF - CLEAR, -CLEAR
        panel(mesh, shell, x0, width, hole if level < 2 else None)
        if level:
            return mesh
        y, z = width - way * 62, 1890
        for x, out in ((x1, 1), (x0, -1)):
            chamfered_box(mesh, "handle_steel", tuple(sorted((x, x + out * 7))), (y - 20, y + 20), (z - 130, z + 40), 2)
            rod(mesh, "handle_steel", (x + out * 7, y, z), (x + out * 38, y, z), 11, 8)
            rod(mesh, "handle_steel", (x + out * 34, y + way * 8, z), (x + out * 34, y - way * 95, z + 18), 9, 8)
        # Bar on the inner face, to pull the door shut.
        a, b = way * 90, width - way * 105
        tube(mesh, "handle_steel", [(x0, b, 2010), (x0 - 38, b, 2010), (x0 - 38, a, 2010), (x0 - 38, a, 1480), (x0, a, 1480)], 11, HANDRAIL_SIDES, 1)
        if not detail_shapes.is_lean:
            Sheet("label_red", rectangle(y - 30, y + 30, 1660, 1700)).build(mesh, lambda p, q: (x1 + 1, p, q))
        return mesh

    return build


def glass(shell, is_rear):
    """One pane for each face."""

    def build(level):
        mesh = FacetMesh()
        width = (1 if is_rear else -1) * (shell.lock - shell.fold)
        low, bottom, high, top = glass_outline(width).buffer(4, join_style="mitre").bounds
        corners = lambda x: [(x, low, bottom), (x, high, bottom), (x, high, top), (x, low, top)]
        mesh.polygon("coach_glass", corners(-CLEAR - 10))
        mesh.polygon("coach_glass", corners(-CLEAR - LEAF + 10)[::-1])
        return mesh

    return build
