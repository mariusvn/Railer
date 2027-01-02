"""Saloons of the Vtu: walls, windows, racks, ceiling, lamps and panes. Each piece stands many times in a coach.

The seats are in saloon_seats.py, the platforms in saloon_platform.py, the places of all in saloon_layout.py.
"""

from ..bb26000.sheets import Sheet, rectangle, reveal
from ..shared.facets import FacetMesh
from ..z27500.detail_shapes import rounded_outline, smooth_path, tube
from . import saloon_platform, saloon_seats
from .dimensions import *
from .saloon_layout import CLOTH, FLOOR_UNIT, HARD, SALOON_END as SALOON_END_METRES, SCREENS
from .saloon_platform import CEILING_LINE, METAL, SLOT, WALL_TOP, WALL_X
from .saloon_seats import is_sculpted

# Bay of a window: half its length, its first and last points around its own middle.
HALF_BAY, STRIP = 982, 70
# From the lining to the glass: how far outside the pane, and x.
SURROUND = [(22, WALL_X), (12, WALL_X + 3.5), (6, WALL_X + 11), (0, WALL_X + 64)]


def extruded(mesh, paint, line, y0, y1):
    """Sheet of one section (x, z), seen from the right of its way for somebody who looks to the front."""
    for (xa, za), (xb, zb) in zip(line, line[1:]):
        mesh.polygon(paint, [(xa, y0, za), (xa, y1, za), (xb, y1, zb), (xb, y0, zb)])


def arc(centre, radius, first, last, steps):
    return [(centre[0] + radius[0] * math.cos(t), centre[1] + radius[1] * math.sin(t)) for t in (math.radians(first + (last - first) * k / steps) for k in range(steps + 1))]


def rack_lines(steps):
    """Sections of the rack: moulding against the wall, its mirror, the rail in front."""
    moulding = [(WALL_X - 1, 3216), *arc((1036, 3184), (22, 22), 92, 238, steps), (1190, 3100), (1240, 3084), (WALL_X - 1, 3080)]
    rail = arc((786, 3246), (28, 21), 0, 360, 2 * steps)
    return moulding, [(1022, 3206), (800, 3254)], [(806, 3240), (1018, 3192)], rail


def rack_shape():
    """Hole that it needs in the glass screen."""
    return Sheet("", [(740, 3215), (1180, 3088), (1400, 3060), (1400, 3232), (1030, 3225), (815, 3282), (740, 3275)]).outline


def ceiling_and_rack(mesh, y0, y1, level):
    fine = is_sculpted(level)
    if level:
        points = (0, 2, 4, 6) if level == 1 else (0, 3, 6)
        extruded(mesh, "corail_ceiling", [CEILING_LINE[k] for k in points], y0, y1)
        extruded(mesh, "corail_fascia", [(WALL_X - 1, 3216), (760, 3262), (765, 3225), (WALL_X - 1, 3080)] if level == 1 else [(770, 3250), (WALL_X - 1, 3080)], y0, y1)
        return
    line = CEILING_LINE
    if fine:
        line = [point[:2] for point in smooth_path([(*point, 0) for point in line], 10)]
    extruded(mesh, "corail_ceiling", line, y0, y1)
    moulding, top, bottom, rail = rack_lines(20 if fine else 5)
    extruded(mesh, "corail_fascia", moulding, y0, y1)
    extruded(mesh, "corail_mirror", top, y0, y1)
    extruded(mesh, "corail_mirror", bottom, y0, y1)
    extruded(mesh, METAL, rail, y0, y1)


def bay(level):
    """Half of the ceiling and the rack of the left side, over one window."""
    mesh = FacetMesh()
    ceiling_and_rack(mesh, -HALF_BAY, HALF_BAY, level)
    if level:
        return mesh
    # Bracket between the moulding and the rail.
    for y in (HALF_BAY - 30, HALF_BAY - 62):
        tube(mesh, METAL, [(1034, y, 3212), (920, y, 3238), (806, y, 3262)], 6, 6, 1)
    if not is_sculpted(level):
        return mesh
    # Joints of the ceiling, the hatch between them, the hooks.
    below = lambda x, z: (x - 0.6, z - 1)
    line = [below(*point[:2]) for point in smooth_path([(*point, 0) for point in CEILING_LINE], 10)]
    extruded(mesh, SLOT, line, HALF_BAY - 2.5, HALF_BAY)
    extruded(mesh, SLOT, line, -HALF_BAY, -HALF_BAY + 2.5)
    near = [point for point in line if point[0] < 1160]
    extruded(mesh, SLOT, near, 540, 543.5)
    extruded(mesh, SLOT, near, -543.5, -540)
    extruded(mesh, SLOT, [near[-1], (near[-1][0] + 3.5, near[-1][1] - 2.6)], -543.5, 543.5)
    tube(mesh, METAL, [(1120, 760, 3481), (1100, 760, 3462), (1100, 800, 3462), (1120, 800, 3481)], 5, 8, 4)
    # Half of the round frame of a lamp, and its grille.
    for radius, lower in ((92, 3), (84, 8), (76, 8)):
        ring = [(max(radius * math.sin(t), 0), radius * 1.15 * math.cos(t), 3590 - lower) for t in (math.pi * k / 24 for k in range(25))]
        mesh.polygon("corail_fascia" if radius != 76 else SLOT, ring if radius != 76 else [(x, y, z - 0.8) for x, y, z in ring])
    # Joints of the rack, reading lamps and round air nozzles along the window.
    moulding = [(x - 0.8, z - 0.8) for x, z in rack_lines(20)[0][1:]]
    for y in (-HALF_BAY, HALF_BAY - 2):
        extruded(mesh, SLOT, moulding, y, y + 2)
    for k in range(27):
        y = -HALF_BAY + 36 + 73 * k
        x, z = 1214, 3091
        is_lamp = k % 9 in (3, 4, 5)
        if is_lamp:
            mesh.box("corail_shell_dark", (1194, 1236), (y - 37, y + 37), (3070, 3096), without=("top",))
            continue
        for radius, lower, paint in ((29, 3, "corail_fascia"), (22, 6, SLOT), (12, 9, "corail_fascia")):
            mesh.polygon(paint, [(x + radius * 0.75 * math.cos(t), y + radius * math.sin(t), z - lower - radius * 0.2 * math.cos(t)) for t in (-math.tau * j / 20 for j in range(20))])
    return mesh


def lower_wall(mesh, paint, y0, y1, level):
    """Skirting over the heating pipes."""
    line = [(WALL_X, 1412), (1296, 1405), (1268, 1388), (1256, 1360), (1256, FLOOR)]
    extruded(mesh, "corail_heater", line if level == 0 else [line[0], line[2], line[4]], y0, y1)
    if is_sculpted(level):
        for k in range(round((y1 - y0) / 14)):
            y = y0 + 14 * k + 4
            mesh.polygon(SLOT, [(1255.4, y, 1270), (1255.4, y, 1345), (1255.4, y + 5, 1345), (1255.4, y + 5, 1270)])


def side(paint):
    """Lining of the left side with its window, around the middle of the glass."""

    def build(level):
        mesh, fine, width, height = FacetMesh(), is_sculpted(level), VTU.window_width / 2, (WINDOW_BOTTOM, WINDOW_TOP)
        def outline(out):
            """At the glass it is the hole of the skin, whose corners have two facets in the game: see `window` in body.py."""
            points = rounded_outline(-width - out, width + out, height[0] - out, height[1] + out, 95 + out, 10 if fine else 4)
            if not fine and not out:
                for k in range(0, len(points), 5):
                    for odd in (k + 1, k + 3):
                        points[odd] = tuple((a + b) / 2 for a, b in zip(points[odd - 1], points[odd + 1]))
            return points

        sheet = Sheet(paint, rectangle(-HALF_BAY, HALF_BAY, 1412, WALL_TOP))
        if fine:
            for y in (-HALF_BAY, HALF_BAY):
                sheet.paint(SLOT, rectangle(y - 1.5, y + 1.5, 1412, WALL_TOP))
            sheet.paint(SLOT, rectangle(-HALF_BAY, HALF_BAY, 1905, 1908))
        hole = Sheet("", outline(22)).outline if level == 0 else rectangle(-width, width, *height)
        sheet.cut(hole).build(mesh, lambda y, z: (WALL_X, y, z), reverse=True)
        lower_wall(mesh, paint, -HALF_BAY, HALF_BAY, level)
        if level:
            reveal(mesh, "corail_window", hole, lambda y, z, depth: (WALL_X + 64 - depth, y, z), 64)
            return mesh
        rings = [(out, x, "corail_window") for out, x in SURROUND]
        if fine:
            # A raised aluminium frame, and the black rubber of the pane.
            rings = [(22, WALL_X, METAL), (21, WALL_X - 3, METAL), (16, WALL_X - 3, METAL), (12, WALL_X + 1, METAL), (8.5, WALL_X + 5, METAL), (6.5, WALL_X + 11, "corail_window"), (1.4, WALL_X + 44, SLOT), (0.4, WALL_X + 47, SLOT), (0, WALL_X + 64, SLOT)]
        points = [[(x, y, z) for y, z in outline(out)] for out, x, _ in rings]
        for first, second, (_, _, name) in zip(points, points[1:], rings):
            for k in range(len(first)):
                j = (k + 1) % len(first)
                mesh.patch(name, [first[j], first[k], second[k], second[j]])
        if fine:
            for y in (-HALF_BAY + 60, HALF_BAY - 60):
                for z in (1960, 1470):
                    mesh.turned(METAL, "x", (WALL_X, y, z), [(0, 0), (0, 7), (-2, 6), (-2, 0)], 12)
        return mesh

    return build


def strip(paint):
    """From the last bay to the end wall, behind the last curtain."""

    def build(level):
        mesh = FacetMesh()
        ceiling_and_rack(mesh, -STRIP, STRIP, level)
        Sheet(paint, rectangle(-STRIP, STRIP, 1412, WALL_TOP)).build(mesh, lambda y, z: (WALL_X, y, z), reverse=True)
        lower_wall(mesh, paint, -STRIP, STRIP, level)
        return mesh

    return build


def saloon_floor(half, is_carpet):
    def build(level):
        mesh = FacetMesh()
        mesh.polygon("corail_carpet" if is_carpet else "corail_rubber", [(-WALL_X, -half, FLOOR), (WALL_X, -half, FLOOR), (WALL_X, half, FLOOR), (-WALL_X, half, FLOOR)])
        if is_sculpted(level) and not is_carpet:
            saloon_platform.studs(mesh, -WALL_X, WALL_X, -half, half)
        elif is_sculpted(level) and half > 500:
            # Seam between two widths of the carpet.
            mesh.polygon("corail_seam", [(-WALL_X, half - 2, FLOOR + 1), (WALL_X, half - 2, FLOOR + 1), (WALL_X, half, FLOOR + 1), (-WALL_X, half, FLOOR + 1)])
        return mesh

    return build


def saloon(is_first):
    """What is not painted: lamps and panes."""

    def build(level):
        mesh, start, screen = FacetMesh(), SALOON_END_METRES * 1000, SCREENS["first" if is_first else "second"] * 1000
        for y in VTU.windows:
            for s in SIDES:
                # Lamps under the racks, over the window.
                for a, b in ((-900, -50), (50, 900)) if level == 0 else ((-900, 900),):
                    mesh.box("saloon_light", (s * 1252, s * 1326), (y + a, y + b), (3050, 3087), without=("top", "left" if s > 0 else "right"))
            if level == 0:
                mesh.polygon("saloon_light", [(34 * math.cos(t), y + 52 * math.sin(t), 3588) for t in (-math.tau * k / 10 for k in range(10))])
        if level == 2:
            return mesh
        for s in SIDES:
            middle = s * (start + 1000)
            mesh.box("saloon_light", (-300, 300), (middle - 65, middle + 65), (3378, 3398), without=("top",))
            middle = s * (start + 2050)
            mesh.box("saloon_light", (-130, 130), (middle - 60, middle + 60), (3180, 3198), without=("top",))
        if level == 0:
            panes = FacetMesh()
            saloon_platform.leaf_panes(panes)
            panes = panes.moved(y=start)
            mesh.add(panes).add(panes.half_turned())
            saloon_platform.screen_panes(mesh, screen, rack_shape())
        return mesh

    return build


# {painted unit: {node: what builds it}}, the units of saloon_layout.py.
NODES = {
    CLOTH: {
        "saloon_curtain": saloon_seats.curtain,
        "saloon_floor_carpet": saloon_floor(HALF_BAY, True),
        "saloon_strip_floor_carpet": saloon_floor(STRIP, True),
        "saloon_seat_first": saloon_seats.seat_first,
    },
    HARD: {
        "saloon_bay": bay,
        "saloon_wall_first": side("corail_wall_dark"),
        "saloon_wall_second": side("corail_wall_white"),
        "saloon_strip_first": strip("corail_wall_dark"),
        "saloon_strip_second": strip("corail_wall_white"),
        "saloon_end": saloon_platform.end,
        "saloon_class_first": saloon_platform.class_plate("1"),
        "saloon_class_second": saloon_platform.class_plate("2"),
        "saloon_platform": saloon_platform.platform,
        "saloon_end_wall_toilets": saloon_platform.end_wall(True),
        "saloon_end_wall_plain": saloon_platform.end_wall(False),
        "saloon_screen": saloon_platform.screen,
        "saloon_luggage": saloon_platform.luggage,
        "saloon_seats_second": saloon_seats.seats_second,
        "saloon_seat_first_shell": saloon_seats.seat_first_shell,
        "saloon_table_double": saloon_seats.table(430, WALL_X),
        "saloon_table_single": saloon_seats.table(800, WALL_X),
    },
    FLOOR_UNIT: {
        "saloon_floor_rubber": saloon_floor(HALF_BAY, False),
        "saloon_strip_floor_rubber": saloon_floor(STRIP, False),
        "saloon_platform_floor": saloon_platform.platform_floor,
    },
}
