"""Sides, roof and door recesses of both shells. Everything is made on the left side, towards the rear.

`half` of a compartment coach is its whole left side: the other one is the same turned by half a turn. A saloon coach has
its toilets at one end only, so its `half` stops at the doors, and each end is a part of its own.
"""

from functools import lru_cache

from ..bb26000.sheets import Sheet, rectangle, reveal, ring_of, rounded
from ..bb63500.surfaces import finely
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import bolts, tube
from .dimensions import *

GLASS_DEPTH = 18
# Of the handrails: 10 in the model of the game, which has 0.7 of them.
HANDRAIL_SIDES = 14
# Thickness of the skirt.
HEM = 30
# How the jamb of the door towards the middle comes in: (along the coach, depth).
ROUND_JAMB, FLAT_JAMB = ((0, 0), (45, 12), (80, 50), (92, DOOR_DEPTH)), ((0, 0), (12, DOOR_DEPTH))
WELL_DEPTH = 620
# These two names get less of the texture, see ENLARGED in freight_wagons/assemble.py.
ROOF_PAINT, HIDDEN = "reefer_roof", "hidden_steel"
DARK, LIGHT = {VTU: "coach_dark", VU: "coach_blue"}, "coach_light"


@lru_cache(maxsize=None)
def section_of(level, is_sculpted):
    return Section(8, 8, 6) if is_sculpted else Section(*((7, 7, 4), (4, 3, 2), (2, 2, 2))[level])


def current(level):
    return section_of(level, level == 0 and not detail_shapes.is_lean)


def mirrored_lengthwise(mesh):
    return mesh.mapped(lambda p: (p[0], -p[1], p[2]), reverse=True)


def window(shell, y, level, width=None):
    half = (width or shell.window_width) / 2
    shape = rectangle(y - half, y + half, WINDOW_BOTTOM, WINDOW_TOP)
    return shape if level else rounded(shape, 95, finely(2, 6))


def sash_bar(shell, index):
    """Height of the bar of a window that opens."""
    if shell is VU:
        return 2530
    return 2790 if index in (0, 4, 5, 9) else None


def painted(sheet, shell, y0, y1, has_band):
    """Bands of the livery, over the finish of the upper side."""
    whole = lambda low, high: rectangle(y0 - 10, y1 + 10, low, high)
    sheet.paint(LIGHT, whole(WHITE_BOTTOM, WAIST))
    sheet.paint(LIGHT, whole(BAND_TOP, WHITE_TOP)).paint(ROOF_PAINT, whole(WHITE_TOP, 6000))
    for sign in SIDES:
        sheet.paint("coach_end", rectangle(sign * (END - CORNER + 20), sign * (END + 10), WHITE_TOP, 6000))
    if has_band:
        sheet.paint("coach_green", whole(BAND_BOTTOM, BAND_TOP))
    return sheet


def side(mesh, shell, level, y0, y1, windows, recesses, has_band):
    """Skin from y0 to y1, with its windows and the cuts of its doors and bogies."""
    for a, b in lengths(shell, y0, y1):
        side_length(mesh, shell, level, a, b, [shape for shape in windows if a < shape.centroid.x < b], recesses, has_band)


def side_length(mesh, shell, level, y0, y1, windows, recesses, has_band):
    form, lean = current(level), detail_shapes.is_lean
    sheet = Sheet(DARK[shell], rectangle(y0, y1, SKIRT_BOTTOM, form.top))
    painted(sheet, shell, y0, y1, has_band)
    if not lean:
        for shape in windows:
            sheet.paint("window_gasket", shape.buffer(42)).paint("window_alu", shape.buffer(13))
        sheet.paint("tank_weld", rectangle(y0, y1, FRAME_SEAM - 1.5, FRAME_SEAM + 1.5))
        for sign in SIDES:
            joint = sign * (shell.recess[0] - 60)
            if y0 < joint < y1:
                sheet.paint("roof_joint", rectangle(joint - 9, joint + 9, BAND_TOP, 6000))
    cuts = list(windows)
    if not has_band:
        cuts.append(rectangle(y0 - 10, y1 + 10, BAND_BOTTOM, BAND_TOP))
    for sign in SIDES:
        inner, outer = shell.bogie_opening
        points = [(sign * (inner - 330), SKIRT_BOTTOM - 20), (sign * inner, WHITE_BOTTOM + 20), (sign * outer, WHITE_BOTTOM + 20), (sign * outer, SKIRT_BOTTOM - 20)]
        cuts.append(Sheet("", points).outline)
        if sign in recesses:
            cuts.append(rectangle(sign * shell.recess[0], sign * shell.recess[1], SKIRT_BOTTOM - 20, RECESS_TOP))
        # Nothing hangs beside the buffers.
        last = sign * (END + 20)
        cuts.append(rectangle(sign * shell.recess[1], last, SKIRT_BOTTOM - 20, WHITE_BOTTOM) if shell is VU else Sheet("", [(sign * 12700, SKIRT_BOTTOM - 20), (last, WHITE_BOTTOM), (last, SKIRT_BOTTOM - 20)]).outline)
        cuts.append(rectangle(sign * (END - CORNER), last, SKIRT_BOTTOM - 20, notch_top(shell)))
    columns = [c for c in form.columns if y0 < c < y1]
    sheet.cut(*cuts).build(mesh, lambda y, s: form.place(1, y, s), form.rows, columns)
    # Its lower edge has a back, which shows from the other side of the track.
    skirt = Sheet(HIDDEN, rectangle(y0, y1, SKIRT_BOTTOM, WHITE_BOTTOM + 20)).cut(*cuts)
    skirt.build(mesh, lambda y, s: form.place(1, y, s, HEM), form.rows, columns, reverse=True)
    for _, polygon in list(skirt.regions(form.rows, columns)):
        ring = ring_of(polygon)
        for a, b in zip(ring, ring[1:] + ring[:1]):
            is_cut = abs(a[1] - b[1]) < 0.1 and any(abs(a[1] - row) < 0.1 for row in (*form.rows, WHITE_BOTTOM + 20)) or abs(a[0] - b[0]) < 0.1 and any(abs(abs(a[0]) - abs(column)) < 0.1 for column in (*(c for c in columns if abs(c) > END - CORNER + 1), *shell.recess, y0, y1))
            if not is_cut:
                mesh.patch(HIDDEN, [form.place(1, *a), form.place(1, *a, HEM), form.place(1, *b, HEM), form.place(1, *b)])
    if level < 2:
        for shape in windows:
            reveal(mesh, "window_alu", shape, lambda y, s, depth: form.place(1, y, s, depth), GLASS_DEPTH)


def notch_top(shell):
    """Of the corner cut for the cable of the train heating."""
    return 1590 if shell is VU else 1340


def notch(mesh, shell, sign):
    a, b, x, inner, top = END - CORNER, END, HALF_WIDTH, HALF_WIDTH - CORNER, notch_top(shell)
    rear = FacetMesh()
    low = WHITE_BOTTOM
    rear.patch("coach_frame", [(x - 17, a, low), (inner, a, low), (inner, a, top), (x, a, top), (x, a, 1170)])
    rear.patch("coach_frame", [(inner, a, low), (inner, b, low), (inner, b, top), (inner, a, top)])
    corner = [(x, a, top), *(current(0).place(1, y, top) for y, _ in current(0).corner[1:])]
    rear.polygon("coach_frame", [(inner, a, top), *corner[::-1]])
    mesh.add(rear if sign > 0 else mirrored_lengthwise(rear))


def jamb(mesh, shell, form, y0, steps, top, is_near, low=SKIRT_BOTTOM):
    """Side of the recess from the skin inwards, in the colours of the livery."""
    reach = [0]
    for (a, b), (c, d) in zip(steps, steps[1:]):
        reach.append(reach[-1] + math.dist((a, b), (c, d)))

    def place(u, s):
        k = max(k for k in range(len(steps) - 1) if u >= reach[k] - 0.02)
        t = (u - reach[k]) / (reach[k + 1] - reach[k])
        y, depth = (p + (q - p) * t for p, q in zip(steps[k], steps[k + 1]))
        return form.place(1, y0 + y, s, depth)

    sheet = Sheet(DARK[shell], rectangle(0, reach[-1], low, top))
    sheet.paint(LIGHT, rectangle(-1, reach[-1] + 1, WHITE_BOTTOM, WAIST))
    sheet.build(mesh, place, form.rows, reach[1:-1], reverse=not is_near)
    if is_near:
        # Its back, which shows under the coach.
        back = lambda u, s: (place(u, s)[0], place(u, s)[1] - 4, place(u, s)[2])
        Sheet(HIDDEN, rectangle(0, reach[-1], low, WHITE_BOTTOM + 20)).build(mesh, back, form.rows, reach[1:-1], reverse=True)


def recess(mesh, shell, level, sign):
    """Of the door: jambs, header, frame, sill and steps."""
    form, part = current(level), FacetMesh()
    r0, r1 = shell.recess
    steps = (ROUND_JAMB if shell is VTU and level < 2 else FLAT_JAMB) if level < 2 else ((0, 0), (1, DOOR_DEPTH))
    jamb(part, shell, form, r0, steps, RECESS_TOP, True)
    jamb(part, shell, form, r1, ((0, 0), (0, DOOR_DEPTH)), RECESS_TOP, False, WHITE_BOTTOM if shell is VU else SKIRT_BOTTOM)
    inner = r0 + steps[-1][0]
    at = lambda y, s, depth: form.place(1, y, s, depth)
    header = [at(r0, RECESS_TOP, 0), *(at(r0 + y, RECESS_TOP, depth) for y, depth in steps[1:]), at(r1, RECESS_TOP, DOOR_DEPTH), at(r1, RECESS_TOP, 0)]
    part.polygon("coach_frame", header)
    low, high = sorted((shell.hinge, shell.lock))
    opening = rectangle(low - 6, high + 6, SILL, DOOR_TOP + 6)
    Sheet("coach_frame", rectangle(inner, r1, SILL, RECESS_TOP)).cut(opening).build(part, lambda y, s: at(y, s, DOOR_DEPTH), form.rows)
    x = HALF_WIDTH - DOOR_DEPTH
    # Sides of the opening, as far as the vestibule.
    back = x - 75
    part.patch("coach_frame", [(back, low - 6, SILL), (back, low - 6, DOOR_TOP + 6), (x, low - 6, DOOR_TOP + 6), (x, low - 6, SILL)])
    part.patch("coach_frame", [(back, high + 6, DOOR_TOP + 6), (back, high + 6, SILL), (x, high + 6, SILL), (x, high + 6, DOOR_TOP + 6)])
    part.patch("coach_frame", [(x, low - 6, DOOR_TOP + 6), (back, low - 6, DOOR_TOP + 6), (back, high + 6, DOOR_TOP + 6), (x, high + 6, DOOR_TOP + 6)])
    well(part, shell, level, inner, r1)
    mesh.add(part if sign > 0 else mirrored_lengthwise(part))


def well(mesh, shell, level, y0, y1):
    """Steps below the door, between two cheeks."""
    skin, x = HALF_WIDTH, HALF_WIDTH - DOOR_DEPTH
    back = skin - WELL_DEPTH
    bottom = SKIRT_BOTTOM
    for y, look in ((y0, 1), (y1, -1)):
        # Its front follows the side, which comes in towards its foot.
        front = [current(level).place(1, y, s, DOOR_DEPTH) for s in (bottom - 30, WHITE_BOTTOM, 1170)]
        corners = [(back, y, bottom), *front, (x, y, SILL), (back, y, SILL)]
        mesh.polygon("coach_frame", corners[::-1] if look > 0 else corners)
        # Its other face, under the floor.
        # Behind a round jamb it stops earlier, not to come through it.
        edge = ((1290, bottom), (1290, WHITE_BOTTOM + 20)) if look > 0 else ((1318, bottom), (1362, WHITE_BOTTOM), (1376, WHITE_BOTTOM + 20))
        outside = [(a, y - 12 * look, b) for a, b in ((back, bottom), *edge, (back, WHITE_BOTTOM + 20))]
        mesh.polygon(HIDDEN, outside if look > 0 else outside[::-1])
    mesh.patch("coach_frame", [(back, y0, bottom), (back, y1, bottom), (back, y1, SILL), (back, y0, SILL)])
    mesh.patch(HIDDEN, [(back - 12, y0, WHITE_BOTTOM + 20), (back - 12, y1, WHITE_BOTTOM + 20), (back - 12, y1, bottom), (back - 12, y0, bottom)])
    # Sill, as deep as the door, and the floor of the vestibule behind it.
    mesh.box("coach_step", (back - 2, x + 6), (y0 + 1, y1 - 1), (SILL - 45, SILL + 5))
    if level == 2:
        return
    tread = lambda depth0, depth1, z, a=y0 + 4, b=y1 - 4: mesh.box("coach_step", (skin - depth1, skin - depth0), (a, b), (z - 34, z))
    if shell is VTU:
        tread(220, 560, 985)
        tread(70, 400, 765)
        tread(-15, 250, 545, y0 - 60, y1 + 30)
        for y in (y0 + 90, y1 - 120):
            mesh.box("coach_frame", (skin - 190, skin - 170), (y, y + 45), (511, 735))
    else:
        # Cheeks that come down with the steps, blue as the skirt.
        for a, b in ((y0 + 2, y0 + 22), (y1 - 22, y1 - 2)):
            mesh.prism("coach_blue", "y", [(x + 90, 1215), (x + 92, 1000), (skin + 18, 480), (skin - 260, 480), (skin - 430, 900), (skin - 430, 1215)], (a, b))
        tread(190, 560, 985, y0 + 24, y1 - 24)
        tread(90, 420, 760, y0 + 24, y1 - 24)
        tread(-10, 270, 535, y0 + 24, y1 - 24)
    if level == 0 and not detail_shapes.is_lean:
        edge = {VTU: ((220, 985), (70, 765), (-15, 545)), VU: ((190, 985), (90, 760), (-10, 535))}[shell]
        for depth, z in edge:
            for k in range(6):
                mesh.box("step_zinc", (skin - depth - 24 - 30 * k, skin - depth - 12 - 30 * k), (y0 + 30, y1 - 30), (z, z + 5), without=("bottom",))


def below(mesh, shell, level, y0, y1, recesses):
    """Underside."""
    form, z = current(level), WHITE_BOTTOM + 20
    last = END - CORNER
    for a, b in lengths(shell, y0, y1):
        pan = Sheet(HIDDEN, rectangle(0, 1397, a, b))
        for sign in recesses:
            pan.cut(rectangle(HALF_WIDTH - WELL_DEPTH, 1500, sign * shell.recess[0], sign * shell.recess[1]))
        pan.cut(rectangle(-10, 1500, last, last + 900), rectangle(-10, 1500, -last - 900, -last))
        pan.build(mesh, lambda x, y: (x, y, z), reverse=True)


def details(mesh, shell, level, y0, y1, windows):
    """Bars of the windows, handrails, and the relief that is only baked."""
    form, lean = current(level), detail_shapes.is_lean
    if level < 2:
        for index, y in windows:
            z = sash_bar(shell, index)
            if z:
                half = shell.window_width / 2
                mesh.box("window_alu", (HALF_WIDTH - GLASS_DEPTH + 1, HALF_WIDTH - 3), (y - half, y + half), (z - 24, z + 24), without=("right",) if level else ())
    if lean or level:
        return
    for shape in [window(shell, y, 0) for _, y in windows] + [window(shell, s * y, 0, shell.small_width) for y in shell.small_windows for s in SIDES if y0 < s * y < y1]:
        for outer, inner_, height in ((42, 34, 5), (13, 0, 3)):
            ring = Sheet("window_gasket" if outer > 20 else "window_alu", shape.buffer(outer)).cut(shape.buffer(inner_) if inner_ else shape)
            ring.build(mesh, lambda y, s, h=height: form.place(1, y, s, -h), form.rows)
    # Ribs that stiffen the roof.
    last = shell.recess[0] - 90
    for s in (3300, 3395, 3490, 3585, 3760, 3900, 4040, 4180, 4330, 4490, 4660, 4840):
        a, b = max(y0, -last), min(y1, last)
        paint = LIGHT if s < WHITE_TOP - 30 else ROOF_PAINT
        for (s0, h0), (s1, h1) in zip(((s - 34, 0), (s - 22, 11), (s + 22, 11)), ((s - 22, 11), (s + 22, 11), (s + 34, 0))):
            mesh.patch(paint, [form.place(1, a, s0, -h0), form.place(1, b, s0, -h0), form.place(1, b, s1, -h1), form.place(1, a, s1, -h1)])


def handrail(mesh, shell, level, sign):
    """Beside the door: in the recess of a saloon coach, on the skin of the other."""
    if level:
        return
    x, y = (HALF_WIDTH - 48, shell.recess[1] - 42) if shell is VTU else (HALF_WIDTH + 42, shell.recess[0] - 52)
    wall = (x, shell.recess[1]) if shell is VTU else (HALF_WIDTH, y)
    tube(mesh, "handle_steel", [(wall[0], sign * wall[1], 1420), (x, sign * y, 1460), (x, sign * y, 2260), (wall[0], sign * wall[1], 2300)], 13, HANDRAIL_SIDES, 1)


def vtu_half(level):
    mesh = FacetMesh()
    last = VTU.recess[1]
    windows = list(enumerate(VTU.windows))
    side(mesh, VTU, level, -last, last, [window(VTU, y, level) for _, y in windows], SIDES, False)
    for sign in SIDES:
        recess(mesh, VTU, level, sign)
        handrail(mesh, VTU, level, sign)
    below(mesh, VTU, level, -last, last, SIDES)
    details(mesh, VTU, level, -last, last, windows)
    return mesh


def vtu_end(level, has_toilets):
    """Both sides beyond the doors, made for the rear."""
    left = FacetMesh()
    a = VTU.recess[1]
    small = [window(VTU, VTU.small_windows[0], level, VTU.small_width)] if has_toilets else []
    side(left, VTU, level, a, END, small, (), False)
    below(left, VTU, level, a, END, ())
    notch(left, VTU, 1)
    form = current(level)
    if level == 0 and not detail_shapes.is_lean:
        for shape in small:
            for outer, inner_, height in ((42, 34, 5), (13, 0, 3)):
                ring = Sheet("window_gasket" if outer > 20 else "window_alu", shape.buffer(outer)).cut(shape.buffer(inner_) if inner_ else shape)
                ring.build(left, lambda y, s, h=height: form.place(1, y, s, -h), form.rows)
        if not has_toilets:
            # Air intake at the edge of the roof.
            Sheet("grille_paint", rectangle(11620, 12200, 3520, 3800)).build(left, lambda y, s: form.place(1, y, s, -8), form.rows)
            for k in range(14):
                Sheet("plate_black", rectangle(11640, 12180, 3535 + 19 * k, 3544 + 19 * k)).build(left, lambda y, s: form.place(1, y, s, -10), form.rows)
    return FacetMesh().add(left).add(left.mirrored())


def vu_half(level):
    mesh = FacetMesh()
    windows = list(enumerate(VU.windows))
    small = [window(VU, sign * VU.small_windows[0], level, VU.small_width) for sign in SIDES]
    side(mesh, VU, level, -END, END, [window(VU, y, level) for _, y in windows] + small, SIDES, True)
    for sign in SIDES:
        recess(mesh, VU, level, sign)
        handrail(mesh, VU, level, sign)
        notch(mesh, VU, sign)
    below(mesh, VU, level, -END, END, SIDES)
    details(mesh, VU, level, -END, END, windows)
    return mesh


def band(level, paint, y0, y1, sides=1):
    """Line of the class above the windows of a saloon coach. It fills its slot in the skin."""
    mesh, form = FacetMesh(), current(level)
    for a, b in lengths(VTU, y0, y1):
        Sheet(paint, rectangle(a, b, BAND_BOTTOM, BAND_TOP)).build(mesh, lambda y, s: form.place(1, y, s), form.rows, [c for c in form.columns if a < c < b])
    return mesh if sides == 1 else FacetMesh().add(mesh).add(mesh.mirrored())


def side_grille(level):
    """Of the air conditioning, on the right side only."""
    mesh = FacetMesh()
    x, y0, y1, z0, z1 = -HALF_WIDTH, -1680, -280, 1500, 1730
    mesh.box("grille_light", (x - 12, x), (y0, y1), (z0, z1), without=("left",))
    if level == 0 and not detail_shapes.is_lean:
        for k in range(10):
            mesh.box("grille_light", (x - 20, x - 12), (y0 + 15, y1 - 15), (z0 + 12 + 21 * k, z0 + 22 + 21 * k), without=("left",))
            mesh.box("plate_black", (x - 14, x - 12), (y0 + 15, y1 - 15), (z0 + 22 + 21 * k, z0 + 30 + 21 * k), without=("left",))
    return mesh


def panes(shell, level, which):
    """Glass of the left side: `which` gives (y, width, finish)."""
    mesh = FacetMesh()
    for y, width, finish in which:
        half, x = width / 2 + 4, HALF_WIDTH - GLASS_DEPTH
        corners = [(y - half, WINDOW_BOTTOM - 4), (y + half, WINDOW_BOTTOM - 4), (y + half, WINDOW_TOP + 4), (y - half, WINDOW_TOP + 4)]
        mesh.polygon(finish, [(x, *corner) for corner in corners])
        if finish == ETCHED:
            # Also seen from inside, through the coach.
            mesh.polygon(finish, [(x - 5, *corner) for corner in corners[::-1]])
    return mesh


GLASS, ETCHED = "coach_glass", "interior_window_frame"
vtu_glass = lambda level: panes(VTU, level, [(y, VTU.window_width, GLASS) for y in VTU.windows])


def vtu_small_glass(level):
    mesh = panes(VTU, level, [(VTU.small_windows[0], VTU.small_width, ETCHED)])
    return FacetMesh().add(mesh).add(mesh.mirrored())


def vu_glass(finish):
    return lambda level: panes(VU, level, [(y, VU.window_width, GLASS) for y in VU.windows] + [(sign * VU.small_windows[0], VU.small_width, finish) for sign in SIDES])
