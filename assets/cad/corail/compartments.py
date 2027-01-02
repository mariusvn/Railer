"""Inside of the couchette coach: compartments with their berths, corridor, passages beside the toilets, platforms.

Each piece is made once, around the middle of its bay, and compartments_layout.py places it many times. The lean model has the
curves that show in the silhouette, the sculpted one adds seams, stitches, creases, screws, studs and signs for the bakes.
UNITS, NODES and PARTS go through coach.py and outside_build.py.
"""

import math

from shapely.geometry import Polygon

from ..bb26000.sheets import Sheet, rectangle
from ..bb63500.surfaces import finely
from ..freight_wagons.inscriptions import Board
from ..shared.facets import FacetMesh, cross, subtract, unit
from ..shared.steel_shapes import APPEARANCES
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import spindle, swept
from ..z27500.saloon_shapes import bent
from . import compartments_layout as layout
from .dimensions import *

# name: (sRGB colour, metallic, roughness)
APPEARANCES |= {
    "interior_couchette_orange": ("#AE4A26", 0.0, 0.42),
    "interior_couchette_cream": ("#D8D2C0", 0.0, 0.45),
    "interior_couchette_partition": ("#C6BFAD", 0.0, 0.5),
    "interior_couchette_ceiling": ("#D9D5C9", 0.0, 0.5),
    "interior_couchette_alu": ("#AFAFA9", 0.6, 0.42),
    "interior_couchette_steel": ("#9A9A96", 0.85, 0.32),
    "interior_couchette_ivory": ("#D8C38E", 0.0, 0.4),
    "interior_couchette_dark": ("#231F1C", 0.0, 0.65),
    "interior_couchette_black": ("#141313", 0.0, 0.5),
    "interior_couchette_pane": ("#1A1F21", 0.0, 0.08),
    "interior_couchette_handle": ("#4A332A", 0.0, 0.45),
    "interior_couchette_floor": ("#4E4238", 0.0, 0.7),
    "interior_couchette_stud": ("#5A4D42", 0.0, 0.6),
    "interior_couchette_plinth": ("#3A2F29", 0.0, 0.6),
    "interior_couchette_leather": ("#5A3022", 0.0, 0.4),
    "interior_couchette_piping": ("#43221A", 0.0, 0.45),
    "interior_couchette_stitch": ("#8C5A42", 0.0, 0.7),
    "interior_couchette_board": ("#BDB6A4", 0.0, 0.6),
    "interior_couchette_sheet": ("#E4E4DD", 0.0, 0.9),
    "interior_couchette_pillow": ("#EBEAE4", 0.0, 0.88),
    "interior_couchette_blanket": ("#9CAF6B", 0.0, 0.95),
    "interior_couchette_blanket_line": ("#D5DBB4", 0.0, 0.95),
    "interior_couchette_strap": ("#C98A24", 0.0, 0.8),
    "interior_couchette_curtain": ("#BD6130", 0.0, 0.95),
    "interior_couchette_blind": ("#B59F7C", 0.0, 0.85),
    "interior_couchette_lamp": ("#EFE6CF", 0.0, 0.3),
    "interior_couchette_white": ("#E6E6E0", 0.0, 0.5),
    "interior_couchette_red": ("#B3261C", 0.0, 0.4),
    "interior_couchette_blue": ("#2F5C86", 0.0, 0.5),
    "interior_couchette_yellow": ("#D9AE28", 0.0, 0.45),
}
P = "interior_couchette_"
ORANGE, CREAM, PARTITION, CEILING_PAINT, ALU, STEEL, IVORY, DARK, BLACK, PANE, HANDLE = (P + name for name in ("orange", "cream", "partition", "ceiling", "alu", "steel", "ivory", "dark", "black", "pane", "handle"))
FLOOR_PAINT, STUD, PLINTH, LEATHER, PIPING, STITCH, BOARD = (P + name for name in ("floor", "stud", "plinth", "leather", "piping", "stitch", "board"))
SHEET, PILLOW, BLANKET, BLANKET_LINE, STRAP, CURTAIN, BLIND = (P + name for name in ("sheet", "pillow", "blanket", "blanket_line", "strap", "curtain", "blind"))
LAMP_SHADE, WHITE, RED, BLUE, YELLOW = (P + name for name in ("lamp", "white", "red", "blue", "yellow"))

# The corridor runs along the right side. Faces of its wall, and the lining of both sides of the coach.
CORRIDOR, WALL_INNER, LINING = -560, -530, 1330
# Half a bay, and the face of a partition.
HALF_BAY = (VU.windows[6] - VU.windows[5]) / 2
SIDE = HALF_BAY - 15
DOORWAY, DOORWAY_TOP = 320, FLOOR + 1948
LEAF_HALF, LEAF_BACK, LEAF_FRONT = 350, 568, 604
HEADER_LOW, CORRIDOR_TOP, RACK_FLOOR = FLOOR + 1953, 3450, 3492
TOPS = tuple(round(height * 1000) for height in layout.BERTHS)
# Their back goes two millimetres into the partition, which closes it.
BERTH_FRONT, BERTH_BACK, BERTH_HALF, BERTH_THICK = 318, 932, 912, 108
ALONG = round(layout.BERTH_ALONG * 1000)
# (x, z), from the window to the corridor: a curve, then the luggage space above the corridor.
ROOF_LINE = [(LINING, 3100), (1318, 3230), (1275, 3370), (1195, 3500), (1075, 3605), (920, 3690), (720, 3760), (480, 3810), (200, 3840), (-100, 3848), (WALL_INNER, 3812)]
RACK_LINE = [(WALL_INNER, 3812), (-700, 3765), (-850, 3690), (-980, 3600), (-1070, RACK_FLOOR)]
CORRIDOR_LINE = [(-LINING, 3085), (-1296, 3190), (-1240, 3290), (-1165, 3370), (-1075, 3425), (-960, 3447), (-820, CORRIDOR_TOP), (CORRIDOR, CORRIDOR_TOP)]
SASH, RAIL = 2530, 2372


def is_sculpted():
    return not detail_shapes.is_lean and not detail_shapes.is_coarse


# --- Faces and small shapes ------------------------------------------------------------------------------------------------


def facing(way, at, middle=0):
    """Upright face that looks towards `way`: a to the right of who looks at it, b up, d into it."""
    return {
        "+x": lambda a, b, d=0: (at - d, middle + a, b),
        "-x": lambda a, b, d=0: (at + d, middle - a, b),
        "+y": lambda a, b, d=0: (middle - a, at - d, b),
        "-y": lambda a, b, d=0: (middle + a, at + d, b),
    }[way]


def level_up(z):
    """Seen from above: a is x, b is y."""
    return lambda a, b, d=0: (a, b, z - d)


def level_down(z):
    """Seen from below: b is minus y."""
    return lambda a, b, d=0: (a, -b, z + d)


def raised(face, height):
    return lambda a, b, d=0: face(a, b, d - height)


def spread(first, last, count):
    return [first + (last - first) * k / count for k in range(count + 1)]


def outline(a0, a1, b0, b1, radius, steps=3, grow=0):
    """Rectangle with round corners, counter-clockwise. `grow` moves it outwards with as many points. `radius` can be one for
    each corner: low right, high right, high left, low left. Under 4 mm a corner is a single point."""
    radii = radius if isinstance(radius, tuple) else (radius,) * 4
    points = []
    for (a, b, sa, sb, start), r in zip(((a1, b0, 1, -1, -90), (a1, b1, 1, 1, 0), (a0, b1, -1, 1, 90), (a0, b0, -1, -1, 180)), radii):
        if r < 4:
            points.append((a + sa * grow, b + sb * grow))
            continue
        for k in range(steps + 1):
            turn = math.radians(start + 90 * k / steps)
            points.append((a - sa * r + (r + grow) * math.cos(turn), b - sb * r + (r + grow) * math.sin(turn)))
    return points


def strips(mesh, face, material, rings, cap=True):
    """Skin over rings (counter-clockwise points, height out of the face), from the outside inwards."""
    for (first, low), (second, high) in zip(rings, rings[1:]):
        for k in range(len(first)):
            n = (k + 1) % len(first)
            mesh.patch(material, [face(*first[k], -low), face(*first[n], -low), face(*second[n], -high), face(*second[k], -high)])
    if cap:
        points, height = rings[-1]
        mesh.polygon(material, [face(*point, -height) for point in points])


def plate(mesh, face, material, a, b, height, radius=20, edge=6, steps=3):
    """Raised piece with round corners and a round edge. A plain block in the reduced levels."""
    (a0, a1), (b0, b1) = sorted(a), sorted(b)
    if detail_shapes.is_coarse:
        corners = [(a0, b0), (a1, b0), (a1, b1), (a0, b1)]
        strips(mesh, face, material, [(corners, 0), (corners, height)])
        return
    smallest = min(a1 - a0, b1 - b0) * 0.49
    edge, edge_steps = min(edge, height, smallest - 1), finely(1 if edge < 9 else 2, 8)
    radius = min(max(radius, edge + 4.5), smallest)
    ring = lambda inset: outline(a0, a1, b0, b1, radius, finely(steps, 10), -inset)
    arc = [(edge * (1 - math.cos(t)), height - edge * (1 - math.sin(t))) for t in spread(0, math.pi / 2, edge_steps)]
    strips(mesh, face, material, [(ring(0), 0), *((ring(inset), out) for inset, out in arc)])


def beam(mesh, material, start, end, across, width, thick, radius=6, capped=True):
    """Bar with a rounded rectangular section. `across` is the way its width goes."""
    along, side = unit(subtract(end, start)), unit(across)
    up = cross(along, side)
    points = outline(-width / 2, width / 2, -thick / 2, thick / 2, 0 if detail_shapes.is_coarse else radius, finely(1, 8))
    first, last = ([tuple(c + a * s + b * u for c, s, u in zip(centre, side, up)) for a, b in points] for centre in (start, end))
    for k in range(len(points)):
        n = (k + 1) % len(points)
        mesh.polygon(material, [first[k], first[n], last[n], last[k]])
    if capped:
        mesh.polygon(material, first[::-1])
        mesh.polygon(material, last)


def pipe(mesh, material, points, radius, sides=8, bend=0):
    path = bent(points, bend, 7 if is_sculpted() else 30) if bend else points
    swept(mesh, material, path, [radius] * len(path), 4 if detail_shapes.is_coarse else finely(sides, 24))


def grid(mesh, material, place, us, vs, reverse=False):
    """Soft surface: `place(u, v)` gives a point. `material` is a name, or a function of the middle of a piece."""
    points = [[place(u, v) for v in vs] for u in us]
    for i in range(len(us) - 1):
        for j in range(len(vs) - 1):
            quad = [points[i][j], points[i + 1][j], points[i + 1][j + 1], points[i][j + 1]]
            paint = material((us[i] + us[i + 1]) / 2, (vs[j] + vs[j + 1]) / 2) if callable(material) else material
            # Cut along the same diagonal from both sides, or the two skins of a cloth cross.
            mesh.patch(paint, [quad[0], *quad[:0:-1]] if reverse else quad)


def lay(mesh, face, material, shape, paints=(), holes=(), lift=0):
    sheet = Sheet(material, shape)
    for paint, area in paints:
        sheet.paint(paint, area)
    sheet.cut(*holes).build(mesh, lambda a, b: face(a, b, -lift))


def along_line(mesh, material, profile, y0, y1):
    """Curved sheet under a (x, z) profile, seen from below."""
    for k, ((x0, z0), (x1, z1)) in enumerate(zip(profile, profile[1:])):
        points = [(x0, y0, z0), (x0, y1, z0), (x1, y1, z1), (x1, y0, z1)]
        mesh.polygon(material(k) if callable(material) else material, points if x1 > x0 else points[::-1])


def thinned(profile, level):
    return [profile, [profile[0], *profile[2:-1:3], profile[-1]], [profile[0], profile[len(profile) // 2 - 1], profile[-1]]][level]


def nothing(mesh, x=0, z=FLOOR - 30):
    """A speck: every node needs each of its levels."""
    mesh.polygon(DARK, [(x, 0, z), (x + 20, 0, z), (x, 20, z)])
    return mesh


def flat(mesh, face, material, a, b, height):
    """What is left far away of something that stands against a wall."""
    mesh.polygon(material, [face(*point, -height) for point in outline(*a, *b, 0)])
    return mesh


# --- Only in the sculpted model --------------------------------------------------------------------------------------------


def stripe(mesh, face, a0, a1, b0, b1, material=BLACK, lift=0.7):
    """Thin flat strip: a joint, a line, a slot."""
    if is_sculpted():
        (a0, a1), (b0, b1) = sorted((a0, a1)), sorted((b0, b1))
        mesh.polygon(material, [face(*point, -lift) for point in ((a0, b0), (a1, b0), (a1, b1), (a0, b1))])


def screws(mesh, face, places, radius=6, material=STEEL):
    for a, b in places if is_sculpted() else ():
        ring = lambda r: [(a + r * math.cos(math.tau * k / 14), b + r * math.sin(math.tau * k / 14)) for k in range(14)]
        strips(mesh, face, material, [(ring(radius), 0), (ring(radius * 0.94), 1.4), (ring(radius * 0.6), 2.4)])
        stripe(mesh, face, a - radius * 0.5, a + radius * 0.5, b - 0.9, b + 0.9, BLACK, 2.9)


def sign(mesh, face, a, b, width, height, rows, back=BLACK, ink=WHITE, size=None):
    """Small engraved plate around (a, b)."""
    if not is_sculpted():
        return
    plate(mesh, face, back, (a - width / 2, a + width / 2), (b - height / 2, b + height / 2), 2.5, min(8, height / 4), 1)
    board, pitch = Board(mesh, face, ink), height / len(rows)
    for k, words in enumerate(rows):
        board.text(a, b + height / 2 - pitch * (k + 0.72), size or pitch * 0.52, words, lift=3.2, is_centred=True)


def studs(mesh, a0, a1, b0, b1):
    """Rubber floor with its round studs."""
    pitch, face = 34, level_up(FLOOR)
    for i in range(int((a1 - a0) / pitch)) if is_sculpted() else ():
        for j in range(int((b1 - b0) / pitch)):
            a, b = a0 + pitch * (i + 0.5), b0 + pitch * (j + 0.5)
            ring = lambda r: [(a + r * math.cos(math.tau * k / 8), b + r * math.sin(math.tau * k / 8)) for k in range(8)]
            strips(mesh, face, STUD, [(ring(11.5), 0), (ring(8.5), 2)])


def round_trim(mesh, face, ring, width=22, material=ALU):
    """Thin raised edge around an opening: `ring(grow)` gives its outline."""
    if is_sculpted():
        strips(mesh, face, material, [(ring(width), 0), (ring(width - 2), 3), (ring(2), 3), (ring(0), 0)], cap=False)


# --- Windows -------------------------------------------------------------------------------------------------------------


def window_surround(mesh, face, width, level):
    """Round frame of a window on the lining, and its sides as far as the glass. Returns what to cut in the lining."""
    steps = finely(3, 12)
    ring = lambda grow: outline(-width / 2 - 12, width / 2 + 12, WINDOW_BOTTOM - 12, WINDOW_TOP + 12, 0 if level else 100, steps, grow)
    if level:
        strips(mesh, face, ALU, [(ring(0), 0), (ring(0), -62)], cap=False)
        return Polygon(ring(0))
    profile = ((36, 0), (34, 7), (28, 12), (20, 15), (11, 15), (4, 12), (0, 5), (0, 0), (-2, -62)) if is_sculpted() else ((36, 0), (21, 15), (2, 9), (-2, -62))
    strips(mesh, face, ALU, [(ring(grow), height) for grow, height in profile], cap=False)
    deep = raised(face, -62)
    # Around the glass, whose corners are rounder.
    glass = Polygon(outline(-width / 2 + 0.5, width / 2 - 0.5, WINDOW_BOTTOM + 0.5, WINDOW_TOP - 0.5, 95, finely(2, 6)))
    lay(mesh, deep, BLACK, Polygon(ring(-2)), holes=[glass])
    # Bar of the pane that slides down, and its two handles.
    bar = lambda inset: outline(-width / 2 - 6, width / 2 + 6, SASH - 26 + inset, SASH + 26 - inset, 0)
    strips(mesh, deep, ALU, [(bar(0), 0), (bar(0), 9), (bar(2), 13), (bar(6), 15)] if is_sculpted() else [(bar(0), 0), (bar(0), 9), (bar(6), 15)])
    mesh.polygon(ALU, [deep(*point) for point in bar(0)[::-1]])
    for s in SIDES if width > 1000 and is_sculpted() else ():
        plate(mesh, raised(deep, 14), HANDLE, (s * 330 - 45, s * 330 + 45), (SASH - 12, SASH + 12), 20, 10, 8, 1)
    screws(mesh, raised(face, 14), [(s * (width / 2 + 31), z) for s in SIDES for z in (WINDOW_BOTTOM + 90, SASH, WINDOW_TOP - 90)], 5)
    return Polygon(ring(36))


# --- Compartment ----------------------------------------------------------------------------------------------------------


def reading_lamp(mesh, y, z):
    """Small white shade beside the door, at the head of a berth."""
    spindle(mesh, LAMP_SHADE, (WALL_INNER, y, z), (WALL_INNER + 60, y, z - 16), [(0, 27), (9, 27), (14, 17), (40, 24), (62, 31), (58, 22)] if is_sculpted() else [(0, 27), (14, 18), (62, 31)], finely(9, 28))


def window_rack(mesh):
    """Over the window: a loop of tube with bars across, and a hook at each end."""
    z, half, out = 3232, 300, 262
    pipe(mesh, ALU, [(LINING, -half, z), (LINING - out, -half, z), (LINING - out, half, z), (LINING, half, z)], 11, 6, 70)
    for y in range(-200, 201, 100):
        pipe(mesh, ALU, [(LINING, y, z), (LINING - out + 4, y, z)], 5, 4)
    for s in SIDES:
        plate(mesh, facing("-x", LINING), ALU, (s * half - 24, s * half + 24), (z - 45, z + 40), 12, 8, 4, 1)
        pipe(mesh, ALU, [(LINING - 70, s * (half - 4), z - 4), (LINING - 70, s * (half + 8), z - 50), (LINING - 70, s * (half + 44), z - 52), (LINING - 70, s * (half + 52), z - 22)], 5, 4)


def folding_table(mesh, top):
    """Under the window, round towards the room, on two brackets."""
    shape = [(LINING, 290), (LINING - 120, 262), (LINING - 158, 232), (LINING - 168, 190), (LINING - 168, -190), (LINING - 158, -232), (LINING - 120, -262), (LINING, -290)]
    ring = lambda inset: [(x + inset * (x < LINING), y * (1 - inset / 290)) for x, y in shape]
    edge = [(ring(13 * (1 - math.sin(t))), 13 * math.cos(t) - 13) for t in spread(math.pi, 0, finely(3, 14))]
    face = level_up(top)
    strips(mesh, face, CREAM, edge)
    mesh.polygon(CREAM, [face(*point, -edge[0][1]) for point in edge[0][0][::-1]])
    for s in SIDES:
        plate(mesh, facing("-x", LINING), ALU, (s * 170 - 14, s * 170 + 14), (top - 110, top - 24), 90, 8, 8, 1)


def room(level):
    """Walls of a compartment: partitions, window side, corridor side with its doorway, floor, ceiling, luggage space."""
    mesh = FacetMesh()
    roof, rack = thinned(ROOF_LINE, level), thinned(RACK_LINE, level)
    window, door = facing("-x", LINING), facing("+x", WALL_INNER)
    for s in SIDES:
        # The partition, as far as the back of the luggage space.
        face = facing("-y" if s > 0 else "+y", s * SIDE)
        section = [*roof, *rack[1:], (WALL_INNER, RACK_FLOOR), (WALL_INNER, FLOOR + 290), (LINING, FLOOR + 290)]
        lay(mesh, face, PARTITION, Polygon([(s * x, z) for x, z in section]))
        for x in (160, 790):
            stripe(mesh, face, s * x - 1.3, s * x + 1.3, FLOOR + 290, 3740)
        for z in (FLOOR + 1165, FLOOR + 1880):
            stripe(mesh, face, s * (WALL_INNER + 2), s * (LINING - 2), z - 12, z + 12, ALU, 2)
        screws(mesh, face, [(s * x, z) for x in (-490, 130, 190, 760, 820, 1290) for z in (FLOOR + 700, FLOOR + 1500, FLOOR + 2100)], 5)
        # Nets for small things, at the head of each berth.
        for top in TOPS if is_sculpted() else ():
            z, a = FLOOR + top + 260, s * 60
            plate(mesh, face, HANDLE, (a - 150, a + 150), (z - 62, z + 62), 9, 22, 5)
            plate(mesh, raised(face, 9), DARK, (a - 136, a + 136), (z - 48, z + 48), 1, 14, 0.5)
            plate(mesh, raised(face, 9), HANDLE, (a - 142, a + 142), (z + 8, z + 20), 6, 5, 3)
            for k in range(-6, 7):
                stripe(mesh, face, a + 20 * k - 1, a + 20 * k + 1, z - 46, z + 8, IVORY, 11)
        # Front of the box below the lower berth, seen under its edge.
        box = facing("-y" if s > 0 else "+y", s * 402)
        lay(mesh, box, PLINTH, rectangle(s * WALL_INNER, s * LINING, FLOOR, FLOOR + 300))
        top = FLOOR + 300
        mesh.polygon(PLINTH, [(WALL_INNER, s * 402, top), (LINING, s * 402, top), (LINING, s * SIDE, top), (WALL_INNER, s * SIDE, top)][::s])
        for x in range(-380, 1100, 420):
            for k in range(9):
                stripe(mesh, box, s * (x + 40), s * (x + 340), FLOOR + 90 + 15 * k, FLOOR + 97 + 15 * k)
    mesh.polygon(FLOOR_PAINT, [(CORRIDOR, -402, FLOOR), (LINING, -402, FLOOR), (LINING, 402, FLOOR), (CORRIDOR, 402, FLOOR)])
    studs(mesh, WALL_INNER + 10, LINING - 130, -402, 402)
    along_line(mesh, CEILING_PAINT, roof, -SIDE, SIDE)
    along_line(mesh, PARTITION, rack, -SIDE, SIDE)
    mesh.polygon(PLINTH, [(RACK_LINE[-1][0], -SIDE, RACK_FLOOR), (WALL_INNER, -SIDE, RACK_FLOOR), (WALL_INNER, SIDE, RACK_FLOOR), (RACK_LINE[-1][0], SIDE, RACK_FLOOR)])
    lay(mesh, window, CREAM, rectangle(-SIDE, SIDE, FLOOR, 3100), holes=[window_surround(mesh, window, VU.window_width, level)])
    lay(mesh, door, CREAM, rectangle(-SIDE, SIDE, FLOOR, RACK_FLOOR), holes=[rectangle(-DOORWAY, DOORWAY, FLOOR - 1, DOORWAY_TOP)])
    jamb = [(DOORWAY, FLOOR), (DOORWAY, DOORWAY_TOP), (-DOORWAY, DOORWAY_TOP), (-DOORWAY, FLOOR)]
    for a, b in zip(jamb, jamb[1:]):
        mesh.polygon(ALU, [door(*a), door(*b), door(*b, 30), door(*a, 30)])
    table = WINDOW_BOTTOM - 72
    if level == 1:
        mesh.box(CREAM, (LINING - 165, LINING), (-280, 280), (table - 26, table), without=("left",))
        mesh.box(ALU, (LINING - 262, LINING), (-300, 300), (3222, 3242), without=("left",))
    if level:
        return mesh
    # Rail of the luggage space, on its posts.
    pipe(mesh, ALU, [(WALL_INNER + 4, -SIDE, RACK_FLOOR + 75), (WALL_INNER + 4, SIDE, RACK_FLOOR + 75)], 12, 7)
    for y in (-450, 0, 450):
        pipe(mesh, ALU, [(WALL_INNER + 4, y, RACK_FLOOR - 15), (WALL_INNER + 4, y, RACK_FLOOR + 75)], 8, 4)
    folding_table(mesh, table)
    window_rack(mesh)
    # Bin, heater with its grille, step of the floor.
    plate(mesh, window, ALU, (-92, 92), (FLOOR + 372, FLOOR + 560), 74, 22, 8)
    heater = [(LINING, FLOOR + 334), (LINING - 24, FLOOR + 330), (LINING - 30, FLOOR + 318), (LINING - 30, FLOOR + 120), (LINING - 62, FLOOR + 96), (LINING - 104, FLOOR + 86), (LINING - 118, FLOOR + 70), (LINING - 118, FLOOR)]
    for (x0, z0), (x1, z1) in zip(heater, heater[1:]):
        mesh.polygon(ALU, [(x0, -402, z0), (x0, 402, z0), (x1, 402, z1), (x1, -402, z1)])
    for s in SIDES:
        for berth in TOPS:
            reading_lamp(mesh, s * 372, FLOOR + berth + 275)
    if not is_sculpted():
        return mesh
    plate(mesh, raised(window, 74), STEEL, (-78, 78), (FLOOR + 470, FLOOR + 546), 5, 12, 3)
    for k in range(18):
        stripe(mesh, window, -395, 395, FLOOR + 176 + 7 * k, FLOOR + 180 + 7 * k, BLACK, 31)
    for k in range(38):
        stripe(mesh, window, -391 + 21 * k, -389 + 21 * k, FLOOR + 174, FLOOR + 304, ALU, 31.6)
    sign(mesh, window, 0, FLOOR + 612, 150, 46, ["Ne rien jeter", "par la fenetre"], ALU, BLACK)
    for s in SIDES:
        stripe(mesh, window, s * 700 - 1.5, s * 700 + 1.5, FLOOR + 330, 3095)
        screws(mesh, window, [(s * 740, FLOOR + 400 + 300 * k) for k in range(5)], 5)
        # Aluminium edge of the doorway and its rubber.
        stripe(mesh, door, s * DOORWAY, s * (DOORWAY + 22), FLOOR, DOORWAY_TOP + 20, ALU, 2.5)
        stripe(mesh, door, s * (DOORWAY + 1), s * (DOORWAY + 6), FLOOR, DOORWAY_TOP, BLACK, 3.2)
    stripe(mesh, door, -DOORWAY, DOORWAY, DOORWAY_TOP, DOORWAY_TOP + 20, ALU, 2.2)
    plate(mesh, door, IVORY, (344, 400), (FLOOR + 1040, FLOOR + 1130), 9, 8, 4)
    for z in (1065, 1105):
        plate(mesh, raised(door, 9), WHITE, (358, 386), (FLOOR + z - 13, FLOOR + z + 13), 5, 5, 2)
    sign(mesh, door, -383, FLOOR + 1060, 66, 170, ["Fermez", "le verrou", "la nuit", "Lock the", "door at", "night"])
    sign(mesh, door, 0, FLOOR + 2070, 420, 66, ["Signal d'alarme", "Tirer la poignee en cas de danger"], RED)
    plate(mesh, door, RED, (250, 300), (FLOOR + 2050, FLOOR + 2090), 14, 8, 5)
    return mesh


# --- Berths and bedding ----------------------------------------------------------------------------------------------------


def wrinkles(x, y):
    """About two millimetres of pressed cloth, without a visible period."""
    return math.sin(x / 61 + 1.7 * math.sin(y / 83)) + 0.7 * math.sin(y / 37 + x / 129) + 0.5 * math.sin(x / 23 - y / 31 + 2 * math.sin(x / 177))


def cushion(mesh, section, base=0, board=None):
    """Loft along a berth of `section(inset)`, a list of (y, z) from the back over the top to the front, with round ends.
    Pieces below the height `board` are of its board."""
    radius = 34
    near = [(-BERTH_HALF + radius * (1 - math.cos(t)), radius * (1 - math.sin(t))) for t in spread(0, math.pi / 2, finely(2, 9))]
    middle = [(x, 0) for x in spread(-BERTH_HALF + radius, BERTH_HALF - radius, finely(1, 110))[1:-1]]
    rings = []
    for x, inset in near + middle + [(-x, inset) for x, inset in near[::-1]]:
        quiet = min(1, (BERTH_HALF - abs(x)) / 200)
        rings.append([(x, y, base + z + (1.1 * quiet * wrinkles(x, y) if is_sculpted() else 0)) for y, z in section(inset)])
    count = len(rings[0])
    for first, second in zip(rings, rings[1:]):
        for k in range(count):
            n = (k + 1) % count
            # The last strip closes its back, against the partition.
            if n == 0 and not is_sculpted():
                continue
            is_board = board is not None and max(first[k][2], first[n][2]) < base + board
            mesh.patch(BOARD if is_board else LEATHER, [first[k], first[n], second[n], second[k]])
    mesh.polygon(LEATHER, rings[0][::-1])
    mesh.polygon(LEATHER, rings[-1])


def berth_section(thick, crown):
    """Cushion on its board: round towards the room, flat against the partition."""

    def section(inset):
        steps, r = finely(3, 12), max(38 - inset, 6)
        front, low = BERTH_FRONT + inset, -thick + 0.4 * inset
        points = [(BERTH_BACK, -inset)]
        for y in spread(BERTH_BACK, front + r, finely(2, 26))[1:-1]:
            points.append((y, -inset + crown * math.sin(math.pi * (y - front) / (BERTH_BACK - front))))
        points += [(front + r - r * math.sin(t), -inset - r + r * math.cos(t)) for t in spread(0, math.pi / 2, steps)]
        r = max(r - 8, 5)
        points += [(front + r - r * math.cos(t), low + r - r * math.sin(t)) for t in spread(0, math.pi / 2, finely(2, 12))]
        return [*points, (BERTH_BACK, low)]

    return section


def berth_trim(mesh, z, thick, crown):
    """Piping and stitches."""
    if not is_sculpted():
        return
    end = BERTH_HALF - 34
    for y, height, radius in ((BERTH_FRONT + 11, z - 11, 3.4), (BERTH_FRONT + 7, z - thick + 12, 3)):
        swept(mesh, PIPING, [(x, y, height) for x in spread(-end, end, 60)], [radius] * 61, 10)
    over = lambda y: z + 2.5 + crown * math.sin(math.pi * (y - BERTH_FRONT) / (BERTH_BACK - BERTH_FRONT))
    for k in range(int(2 * end / 15)):
        x, y = -end + 15 * k, BERTH_FRONT + 52
        mesh.polygon(STITCH, [(x, y, over(y)), (x + 9, y, over(y)), (x + 9, y + 2.5, over(y)), (x, y + 2.5, over(y))])
    for x in (-305, 305):
        ys = spread(BERTH_FRONT + 40, BERTH_BACK, 20)
        swept(mesh, PIPING, [(x, y, over(y) - 1.5) for y in ys], [3] * 21, 8)
        for side in (-9, 7):
            for k in range(36):
                y = BERTH_FRONT + 52 + 15 * k
                mesh.polygon(STITCH, [(x + side, y, over(y)), (x + side + 2.5, y, over(y)), (x + side + 2.5, y + 9, over(y + 9)), (x + side, y + 9, over(y + 9))])


def berth_block(mesh, z0, z1, level):
    """Reduced levels: top, front, and what shows at its ends and below."""
    mesh.box(LEATHER, (-BERTH_HALF, BERTH_HALF), (BERTH_FRONT + 4, BERTH_BACK), (z0, z1 - 4), without=("rear", "bottom") if level == 1 else ("rear", "bottom", "left", "right"))
    mesh.polygon(BOARD, [(-BERTH_HALF, BERTH_FRONT + 4, z0), (-BERTH_HALF, BERTH_BACK, z0), (BERTH_HALF, BERTH_BACK, z0), (BERTH_HALF, BERTH_FRONT + 4, z0)])
    return mesh


def berth(level):
    """Middle or upper berth, its top at 0, made for the rear side."""
    mesh = FacetMesh()
    if level:
        return berth_block(mesh, -BERTH_THICK, 0, level)
    cushion(mesh, berth_section(BERTH_THICK, 6), 0, -BERTH_THICK + 7)
    berth_trim(mesh, 0, BERTH_THICK, 6)
    if is_sculpted():
        front = facing("-y", BERTH_FRONT - 1)
        for x in (-760, -480, 480, 700):
            plate(mesh, front, STEEL, (x - 36, x + 36), (-82, -34), 4, 5, 2)
            screws(mesh, raised(front, 4), [(x + a, b) for a in (-27, 27) for b in (-74, -42)], 4)
        below = level_down(-BERTH_THICK)
        for x in (-600, 0, 600):
            plate(mesh, below, ALU, (x - 18, x + 18), (-BERTH_BACK + 20, -BERTH_FRONT - 60), 5, 4, 2)
            screws(mesh, raised(below, 5), [(x, -y) for y in (420, 620, 840)], 5)
    return mesh


def berth_lower(level):
    """The one of the seats by day, thicker, on its box."""
    mesh, top = FacetMesh(), FLOOR + TOPS[0]
    if level:
        return berth_block(mesh, top - 126, top, level)
    cushion(mesh, berth_section(126, 8), top)
    berth_trim(mesh, top, 126, 8)
    return mesh


def berth_back(level):
    """The middle berth folded down: the back of the seats by day."""
    mesh, low, high = FacetMesh(), FLOOR + TOPS[0] - 8, 694
    if level:
        profile = [(BERTH_BACK, low + high), (846, low + high), (800, low)]
        for (y0, z0), (y1, z1) in zip(profile, profile[1:]):
            mesh.polygon(LEATHER, [(-BERTH_HALF, y0, z0), (-BERTH_HALF, y1, z1), (BERTH_HALF, y1, z1), (BERTH_HALF, y0, z0)])
        if level == 1:
            for x in (-BERTH_HALF, BERTH_HALF):
                points = [(x, *point) for point in (*profile, (BERTH_BACK, low))]
                mesh.polygon(LEATHER, points[::-1] if x < 0 else points)
        return mesh

    def front_of(z):
        # Hollow for the shoulders, fuller for the small of the back.
        return 846 - 46 * (660 - z) / 660 - 9 * math.sin(math.pi * min(1, (660 - z) / 400))

    def section(inset):
        r = max(36 - inset, 6)
        points = [(BERTH_BACK, high - inset)]
        points += [(846 + inset + r - r * math.sin(t), high - inset - r + r * math.cos(t)) for t in spread(0, math.pi / 2, finely(3, 12))]
        points += [(front_of(z) + inset, z) for z in spread(600, 40, finely(4, 34))]
        return [*points, (816 + inset, 6), (BERTH_BACK, 0)]

    cushion(mesh, section, low)
    if is_sculpted():
        for x in (-305, 305):
            swept(mesh, PIPING, [(x, front_of(z) - 1, z + low) for z in spread(640, 20, 30)], [3] * 31, 8)
            for side in (-9, 7):
                for z in range(40, 630, 15):
                    mesh.polygon(STITCH, [(x + side, front_of(z) - 2.5, z + low), (x + side + 2.5, front_of(z) - 2.5, z + low), (x + side + 2.5, front_of(z + 9) - 2.5, z + 9 + low), (x + side, front_of(z + 9) - 2.5, z + 9 + low)])
        swept(mesh, PIPING, [(x, 850, low + 682) for x in spread(-870, 870, 30)], [3.2] * 31, 10)
    return mesh


def pillow(mesh, x, z, height=118, dent=0.0, seed=0):
    """Cotton pillow: full in the middle, thin at its corners, a seam around it."""
    half_x, half_y, turns, rows = 205, 250, finely(14, 120), finely(4, 34)

    def place(turn, share):
        # From under its edge to its top.
        angle = math.radians(-42 + 132 * share)
        flat, rise = math.cos(angle) ** 0.62, math.copysign(abs(math.sin(angle)) ** 0.9, angle)
        c, s = math.cos(turn), math.sin(turn)
        square = (abs(c) ** 5 + abs(s) ** 5) ** (-1 / 5)
        # Its sides come in between two corners, as those of a filled cover do.
        reach = flat * square * (0.98 - 0.03 * math.cos(4 * turn))
        px, py = half_x * reach * c, half_y * reach * s
        pz = height * 0.3 + height * (0.68 if rise > 0 else 0.42) * rise * (1 - min(0.7, 2.6 * max(0, square - 1.02) * flat) * (rise > 0))
        if rise > 0:
            pz -= dent * height * math.exp(-((px / 105) ** 2) - ((py - 15) / 130) ** 2)
            if is_sculpted():
                edge = math.exp(-(((flat - 0.86) / 0.13) ** 2))
                pz += 4.5 * edge * math.sin(19 * turn + seed + 2 * math.sin(5 * turn)) + 2.2 * wrinkles(0.9 * px + 70 * seed, 0.9 * py) * flat * (1 - edge)
        return x + px, py, z + max(pz, 1.5)

    grid(mesh, PILLOW, place, spread(0, math.tau, turns), spread(0, 1, rows))
    if is_sculpted():
        swept(mesh, SHEET, [place(math.tau * k / 120, 42 / 132) for k in range(121)], [2.5] * 121, 6)


def covering(mesh, material, x0, x1, half, height, count):
    """Cloth laid on a berth from x0 to x1, its edges rounded down. `height(x, y)` is its thickness."""
    eased = lambda share: math.copysign(1 - (1 - abs(share)) ** 1.8, share)
    across = [eased(s) for s in spread(-1, 1, 70)] if is_sculpted() else (-1, -0.97, -0.75, 0, 0.75, 0.97, 1)
    long = [0.5 + 0.5 * eased(s) for s in spread(-1, 1, 150)] if is_sculpted() else [0, 0.015, *spread(0.06, 0.94, count), 0.985, 1]

    def place(u, v):
        x, y = x0 + (x1 - x0) * u, half * v
        near_end = min(1, min(x - x0, x1 - x) / 42)
        down = max(0, 1 - abs(v) ** 14) ** 0.5 * max(0, 1 - (1 - near_end) ** 2) ** 0.5
        return x, y, 1.5 + height(x, y) * down

    grid(mesh, material, place, long, across)


def bed(is_used):
    """Sheet, blanket turned down under the pillow, and the pillow near the door."""

    def build(level):
        mesh = FacetMesh()
        if level:
            for paint, x0, x1, z in ((SHEET, -500, 130, 12), (BLANKET, 130, 1290, 44)):
                mesh.polygon(paint, [(x0, -285, z), (x1, -285, z), (x1, 285, z), (x0, 285, z)])
            if level == 1:
                mesh.box(PILLOW, (-475, -85), (-235, 235), (2, 92), without=("bottom",))
                mesh.box(BLANKET, (130, 1290), (-285, 285), (2, 44), without=("bottom", "top", "right"))
            return mesh
        turn = 60 if is_used else 20

        def folds(x, y):
            wave = 5 * math.sin(y / 46 + 1.4 * math.sin(x / 190)) + 4 * math.sin((x + 0.6 * y) / 88) + 3 * math.sin(x / 41 - y / 67)
            if is_used:
                return 50 + 2.2 * wave + 26 * math.exp(-(((x - 420 - 0.8 * y) / 130) ** 2)) + 18 * math.exp(-(((x - 900 + 0.5 * y) / 170) ** 2))
            return 40 + wave + 12 * math.exp(-((y / 190) ** 2)) * (x > 250)

        striped = lambda u, v: BLANKET_LINE if is_sculpted() and min(abs(abs(262 * v) - stripe) for stripe in (195, 215)) < 5 else BLANKET
        covering(mesh, SHEET, -505, turn + 80, 262, lambda x, y: 11 + (1.2 * wrinkles(x, y) if is_sculpted() else 0), 2)
        covering(mesh, SHEET, turn, turn + 190, 264, lambda x, y: 66 + 0.35 * (folds(x, y) - 40), 2)
        covering(mesh, striped, turn + 150, 1292, 262, folds, 5)
        pillow(mesh, -285, 7, dent=0.42 if is_used else 0.0, seed=2 if is_used else 0)
        return mesh

    return build


def bed_folded(level):
    """As the attendant leaves it: the blanket folded in four, the pillow beside it."""
    mesh = FacetMesh()
    if level:
        hidden = ("bottom",) if level == 1 else ("bottom", "left", "front", "rear", "right")
        mesh.box(BLANKET, (-60, 340), (-230, 230), (2, 82), without=hidden)
        mesh.box(PILLOW, (-475, -85), (-235, 235), (2, 92), without=hidden)
        return mesh
    ring = lambda inset: outline(-60, 340, -232, 232, 42, finely(2, 14), -inset)
    sides = [(ring(4), 1.5), (ring(1), 56), (ring(11), 74), (ring(34), 84)]
    if is_sculpted():
        # Four layers, round at the folds.
        sides = [(ring(8.5 * (1 - abs(math.sin(math.pi * 4 * k / 48)) ** 0.6)), 1.5 + 74 * k / 48) for k in range(49)]
        sides += [(ring(8 + 26 * math.sin(t)), 75.5 + 8.5 * (1 - math.cos(t))) for t in spread(0.2, math.pi / 2, 8)]
    strips(mesh, level_up(0), BLANKET, sides, cap=False)
    edge, count = sides[-1][0], len(sides[-1][0])

    def place(turn, share):
        a, b = edge[round(turn) % count]
        sag = 2.5 * (math.sin(a * share / 75 + b * share / 120) + math.sin(b * share / 58)) if is_sculpted() else 0
        return 140 + (a - 140) * (1 - share), b * (1 - share), 84 + (9 + sag) * (1 - (1 - share) ** 4)

    grid(mesh, BLANKET, place, range(count + 1), spread(0, 1, finely(2, 12)))
    for y in (-170, -155, 155, 170):
        stripe(mesh, level_up(92), -20, 300, y - 3, y + 3, BLANKET_LINE)
    pillow(mesh, -285, 0, height=112, seed=5)
    return mesh


# --- Straps, ladder, curtains, blinds ----------------------------------------------------------------------------------------


def ceiling_over(x):
    for (x1, z1), (x0, z0) in zip(ROOF_LINE, ROOF_LINE[1:]):
        if x0 <= x <= x1:
            return z0 + (z1 - z0) * (x - x0) / (x1 - x0)


def straps(has_middle):
    """Webbing that holds the edge of the berths, from the ceiling down."""

    def build(level):
        mesh = FacetMesh()
        if level == 2:
            return nothing(mesh)
        top, middle = FLOOR + TOPS[2], FLOOR + TOPS[1]
        for s in SIDES:
            face = facing("-y" if s > 0 else "+y", s * (BERTH_FRONT - 5))
            for x in (ALONG - 480, ALONG + 480):
                a = s * x
                for high, low in [(ceiling_over(x) + 2, top - 32), *([(top - 66, middle - 62)] if has_middle else [])]:
                    if level:
                        points = [(a - 22, low), (a + 22, low), (a + 22, high), (a - 22, high)]
                        mesh.polygon(STRAP, [face(*point, -3) for point in points])
                        mesh.polygon(STRAP, [face(*point, 3) for point in points[::-1]])
                        continue
                    # It hangs a little slack.
                    bow = lambda z: -7 * math.sin(math.pi * (z - low) / (high - low))
                    cuts = spread(low, high, finely(1, 60))
                    grid(mesh, STRAP, lambda v, z: face(a + 22 * v, z, bow(z) - 3), (-1, 1), cuts)
                    grid(mesh, STRAP, lambda v, z: face(a + 22 * v, z, bow(z) + 3), (-1, 1), cuts, reverse=True)
                    for v in SIDES:
                        grid(mesh, STRAP, lambda d, z: face(a + 22 * v, z, bow(z) + d), (-3, 3), cuts, reverse=v < 0)
                    for z in (low + 30, high - 60):
                        for k in range(5):
                            stripe(mesh, face, a - 17, a + 17, z + 7 * k, z + 7 * k + 2, STITCH, 5)
                for z in ((top, middle) if has_middle else (top,)) if not level else ():
                    # Buckle on the edge of the berth.
                    plate(mesh, raised(face, -16), STEEL, (a - 27, a + 27), (z - 76, z - 22), 27, 12, 4, 1)
                    screws(mesh, raised(face, 11), [(a, z - 46)], 8)
        return mesh

    return build


def ladder(level):
    """Hooked on the rack of the window, its foot on the floor: two stiles, flat rungs with a rough top."""
    mesh = FacetMesh()
    if level == 2:
        return nothing(mesh, 770, FLOOR + 285)
    foot, head, half = (742, FLOOR + 2), (1060, 3262), 172
    at = lambda share, y: (foot[0] + (head[0] - foot[0]) * share, y, foot[1] + (head[1] - foot[1]) * share)
    slope = unit((head[0] - foot[0], 0, head[1] - foot[1]))
    normal = (-slope[2], 0, slope[0])
    for s in SIDES:
        # Narrower at the top, where the upper part slides.
        beam(mesh, ALU, at(0.006, s * half), at(0.56, s * (half - 22)), normal, 52, 24, 7)
        beam(mesh, ALU, at(0.54, s * (half - 23)), at(1, s * (half - 41)), normal, 40, 17, 6)
    for k in range(6):
        share = 0.13 + 0.155 * k
        y = half - 6 - 40 * share
        (x, _, z), depth = at(share, 0), 48 if k < 3 else 36
        beam(mesh, ALU, (x, -y, z), (x, y, z), (1, 0, 0), depth, 22, 8, capped=False)
        for j in range(5):
            stripe(mesh, level_up(z + 11), x - 20 + 9 * j, x - 16 + 9 * j, -y + 20, y - 20)
    if not level:
        pipe(mesh, STEEL, [at(0.995, -half + 30), at(0.995, half - 30)], 9, 8)
    return mesh


def curtain(is_drawn):
    """Across the doorway, on the side of the berths: soft folds, fuller at the foot."""

    def build(level):
        mesh = FacetMesh()
        x, low, high = WALL_INNER + 24, FLOOR + 62, DOORWAY_TOP - 24
        first, last, folds = (-306, 306, 11) if is_drawn else (118, 306, 6)
        if level == 2 and not is_drawn:
            return nothing(mesh)
        if level and is_drawn:
            points = [(x, first, low), (x, last, low), (x, last, high), (x, first, high)]
            mesh.polygon(CURTAIN, points)
            mesh.polygon(CURTAIN, [(x - 2, *point[1:]) for point in points[::-1]])
            return mesh
        # From one fold to the next only, far away.
        columns = [0, *((k + 0.5) / (2 * folds) for k in range(2 * folds)), 1] if level else spread(0, 1, folds * finely(3, 24))
        rows = spread(0, 1, finely(1 if is_drawn else 2, 18))

        def place(u, v, back=0):
            deep = 15 * (1 - 0.35 * v)
            uneven = u + 0.03 * u * (1 - u) * (math.sin(9 * u + 1) + math.sin(23 * u))
            # The gathered one is held by its tie.
            held = 1 if is_drawn else 1 - 0.34 * math.exp(-(((v - 0.45) / 0.22) ** 2))
            return x + deep * math.sin(math.tau * folds * u) + back, last - (last - first) * (1 - uneven) * held, low + (high - low) * v

        grid(mesh, CURTAIN, place, columns, rows)
        grid(mesh, CURTAIN, lambda u, v: place(u, v, -2.5), columns, rows, reverse=True)
        if level:
            return mesh
        pipe(mesh, ALU, [(x, -316, high + 9), (x, 316, high + 9)], 7, 6)
        return mesh

    return build


def blind(low):
    """Roller blind of the window: its cloth, its bar with a grip, its roller."""

    def build(level):
        mesh, x, half, high = FacetMesh(), 1352, VU.window_width / 2 - 4, WINDOW_TOP + 2
        hang = lambda y, z: 2.5 * math.sin(math.pi * (z - low) / (high - low)) * math.cos(y / 190) + (0.8 * wrinkles(y, z) if is_sculpted() else 0)
        ys, zs = spread(-half, half, 1 if level else finely(4, 80)), spread(low, high, finely(1, 50))
        grid(mesh, BLIND, lambda y, z: (x - 2 - hang(y, z), y, z), ys, zs, reverse=True)
        grid(mesh, BLIND, lambda y, z: (x + 1 - hang(y, z), y, z), ys, zs)
        if level:
            return mesh
        beam(mesh, ALU, (x, -half, low), (x, half, low), (0, 0, 1), 26, 14, 6)
        pipe(mesh, ALU, [(x + 4, -half, high - 22), (x + 4, half, high - 22)], 21, 8)
        plate(mesh, facing("-x", x - 6), HANDLE, (-34, 34), (low - 9, low + 9), 14, 8, 5, 1)
        return mesh

    return build


# --- Corridor -------------------------------------------------------------------------------------------------------------


def hand_rail(mesh, face, half, level):
    """Flat aluminium rail across a window, on its two brackets."""
    x = -LINING + 78
    beam(mesh, ALU, (x, -half, RAIL), (x, half, RAIL), (0, 0, 1), 46, 26, 11, capped=bool(level))
    for s in SIDES if not level else ():
        a = s * (half + 20)
        plate(mesh, face, ALU, (a - 26, a + 26), (RAIL - 46, RAIL + 46), 102, 16, 8, 2)
        screws(mesh, raised(face, 102), [(a, RAIL + b) for b in (-24, 24)], 8, BLACK)


def corridor_side(mesh, half, width, level, paint=ORANGE):
    """Right side of the corridor, its ceiling and floor, over 2 x `half`. Returns the face of the lining."""
    face = facing("+x", -LINING)
    lay(mesh, face, paint, rectangle(-half, half, FLOOR, 3085), holes=[window_surround(mesh, face, width, level)])
    profile = thinned(CORRIDOR_LINE, level)
    along_line(mesh, lambda k: ORANGE if profile[k + 1][0] < -1150 else CEILING_PAINT, profile, -half, half)
    mesh.polygon(FLOOR_PAINT, [(-LINING, -half, FLOOR), (CORRIDOR, -half, FLOOR), (CORRIDOR, half, FLOOR), (-LINING, half, FLOOR)])
    if level:
        return face
    # Dark skirting over the heating pipes, its aluminium edge.
    rise = [(-LINING + 48, FLOOR), (-LINING + 48, FLOOR + 140), (-LINING + 40, FLOOR + 160), (-LINING + 20, FLOOR + 172), (-LINING, FLOOR + 174)]
    for (x0, z0), (x1, z1) in zip(rise, rise[1:]):
        mesh.polygon(PLINTH, [(x0, -half, z0), (x0, half, z0), (x1, half, z1), (x1, -half, z1)])
    studs(mesh, -LINING + 50, CORRIDOR - 50, -half, half)
    if is_sculpted():
        front, under = raised(face, 48), level_down(CORRIDOR_TOP)
        stripe(mesh, front, -half, half, FLOOR + 118, FLOOR + 136, ALU, 2)
        stripe(mesh, face, -half, half, 3062, 3082, ALU, 3)
        # Perforated sheets of the ceiling.
        for b in (-half + 2, half - 2):
            stripe(mesh, under, -940, CORRIDOR - 50, b - 2, b + 2, DARK, 0.8)
        for i in range(17):
            for j in range(int(2 * half / 22)):
                a, b = -925 + 18 * i, -half + 22 * (j + 0.5)
                stripe(mesh, under, a - 3, a + 3, b - 3, b + 3, DARK, 0.5)
        screws(mesh, face, [(a, z) for a in (-half + 22, half - 22) for z in (FLOOR + 230, FLOOR + 560, 2150, 3030)], 5)
    return face


def corridor(level):
    """One bay of the corridor: its window with the rail, the wall of the compartment with its doorway and the band above."""
    mesh, half = FacetMesh(), HALF_BAY
    face, wall = corridor_side(mesh, half, VU.window_width, level), facing("-x", CORRIDOR)
    lay(mesh, wall, CREAM, rectangle(-half, half, FLOOR, CORRIDOR_TOP), holes=[rectangle(-DOORWAY, DOORWAY, FLOOR - 1, DOORWAY_TOP)])
    # Orange band over the doors: it covers the rail of the leaf.
    band = [(-2, CORRIDOR_TOP - 12), (40, CORRIDOR_TOP - 14), (52, CORRIDOR_TOP - 24), (56, CORRIDOR_TOP - 50), (52, HEADER_LOW + 10), (46, HEADER_LOW), (-2, HEADER_LOW)]
    if level:
        band = [band[1], band[5]] if level == 2 else [band[0], band[2], band[5], band[6]]
    for (out0, z0), (out1, z1) in zip(band, band[1:]):
        mesh.polygon(ORANGE, [wall(-half, z1, -out1), wall(half, z1, -out1), wall(half, z0, -out0), wall(-half, z0, -out0)])
    if level < 2:
        hand_rail(mesh, face, 612, level)
    if level:
        return mesh
    # Holder of the reservation slips, before the door.
    a, z = -625, FLOOR + 1420
    plate(mesh, wall, IVORY, (a - 150, a + 150), (z - 88, z + 88), 20, 16, 8, 2)
    if is_sculpted():
        front = raised(wall, 20)
        plate(mesh, front, WHITE, (a - 108, a + 112), (z - 72, z + 72), 1.5, 4, 1)
        board = Board(mesh, front, BLACK)
        for side in (-50, 55):
            for row, name in enumerate(("Haut", "Milieu", "Bas")):
                board.text(a + side, z + 34 - 46 * row, 17, name, lift=3, is_centred=True)
                stripe(mesh, front, a + side - 44, a + side + 44, z + 20 - 46 * row, z + 21.5 - 46 * row, BLACK, 2.4)
        screws(mesh, front, [(a - 128, z - 50), (a - 128, z + 50), (a + 130, z)], 6)
        for s in SIDES:
            stripe(mesh, wall, s * DOORWAY, s * (DOORWAY + 30), FLOOR, HEADER_LOW, ALU, 2.5)
            stripe(mesh, wall, s * DOORWAY, s * (DOORWAY + 7), FLOOR, HEADER_LOW, BLACK, 3.2)
            stripe(mesh, wall, s * (DOORWAY + 30), s * half, FLOOR, FLOOR + 96, PLINTH, 2)
            stripe(mesh, wall, s * (DOORWAY + 30), s * half, FLOOR + 96, FLOOR + 106, ALU, 3)
            for p in (s * (half - 1.5), s * 470):
                stripe(mesh, wall, p - 1.3, p + 1.3, FLOOR, HEADER_LOW)
        # Guide of the leaf on the floor.
        stripe(mesh, level_up(FLOOR), CORRIDOR - 50, CORRIDOR - 2, -half, half, ALU, 2.5)
        stripe(mesh, level_up(FLOOR), CORRIDOR - 30, CORRIDOR - 24, -half, half, BLACK, 3.2)
        lip = raised(wall, 54)
        for p in (-half + 2, half - 2):
            stripe(mesh, lip, p - 1.5, p + 1.5, HEADER_LOW + 12, CORRIDOR_TOP - 40, BLACK, 2.5)
        screws(mesh, lip, [(p, q) for p in (-half + 20, 0, half - 20) for q in (HEADER_LOW + 30, CORRIDOR_TOP - 60)], 5)
    return mesh


def leaf(level):
    """Sliding door of a compartment, closed: aluminium frame, glass over an orange panel."""
    mesh = FacetMesh()
    low, high, rail, steps = FLOOR + 1, HEADER_LOW + 8, FLOOR + 892, finely(3, 12)
    out, back = facing("-x", -LEAF_FRONT), facing("+x", -LEAF_BACK)
    hole = lambda grow=0: outline(-LEAF_HALF + 62, LEAF_HALF - 62, rail + 44, high - 62, 0 if level else 46, steps, grow)
    for face in (out, back):
        lay(mesh, face, ALU, rectangle(-LEAF_HALF, LEAF_HALF, low, high), [(ORANGE, rectangle(-LEAF_HALF + 52, LEAF_HALF - 52, low + 84, rail))], [Polygon(hole())])
        round_trim(mesh, face, hole, 9)
        for q in (low + 84, rail):
            stripe(mesh, face, -LEAF_HALF + 50, LEAF_HALF - 50, q - 2, q + 2, BLACK, 0.8)
        for s in SIDES:
            stripe(mesh, face, s * (LEAF_HALF - 54), s * (LEAF_HALF - 50), low + 84, rail, BLACK, 0.8)
        screws(mesh, face, [(s * (LEAF_HALF - 30), q) for s in SIDES for q in (low + 42, rail + 20, high - 40)], 5)
    if level < 2:
        strips(mesh, out, BLACK, [(hole(), 0), (hole(), LEAF_BACK - LEAF_FRONT)], cap=False)
        for s in SIDES:
            points = [out(s * LEAF_HALF, low), out(s * LEAF_HALF, high), out(s * LEAF_HALF, high, 36), out(s * LEAF_HALF, low, 36)]
            mesh.polygon(ALU, points[::-1] if s > 0 else points)
    if level:
        return mesh
    # Handle on the edge that opens, towards the rear.
    plate(mesh, out, HANDLE, (-LEAF_HALF + 14, -LEAF_HALF + 46), (FLOOR + 985, FLOOR + 1165), 34, 13, 8, 2)
    plate(mesh, out, STEEL, (-LEAF_HALF + 8, -LEAF_HALF + 52), (FLOOR + 1230, FLOOR + 1330), 7, 9, 3, 1)
    # Small orange desk over the glass, with the number.
    half, z0, z1 = 150, high - 150, high - 62
    wedge = [(z0, 0), (z0 + 8, 30), (z1 - 10, 12), (z1, 0)]
    for (p0, h0), (p1, h1) in zip(wedge, wedge[1:]):
        mesh.polygon(ORANGE, [out(-half, p0, -h0), out(half, p0, -h0), out(half, p1, -h1), out(-half, p1, -h1)])
    for s in SIDES:
        points = [out(s * half, p, -h) for p, h in wedge]
        mesh.polygon(ORANGE, points[::-1] if s > 0 else points)
    mesh.polygon(BLACK, [out(-half, z0), out(-half, z1), out(half, z1), out(half, z0)])
    if is_sculpted():
        spindle(mesh, BLACK, out(-LEAF_HALF + 30, FLOOR + 1280, -7), out(-LEAF_HALF + 30, FLOOR + 1280, -17), [(0, 13), (8, 13), (11, 8)], 24)
        plate(mesh, back, HANDLE, (LEAF_HALF - 46, LEAF_HALF - 14), (FLOOR + 985, FLOOR + 1165), 5, 13, 3)
        sign(mesh, back, 0, rail - 330, 300, 360, ["AVIS", "Fermez la porte la nuit", "Close the door at night", "Nachts bitte verriegeln", "Chiudere la porta", "Ne pas fumer"], WHITE, BLACK, 17)
        slope = lambda p, q, d=0: out(p, q, d - 30 + 18 * (q - z0 - 8) / (z1 - z0 - 18))
        Board(mesh, slope, WHITE).text(0, z0 + 22, 34, "2   COUCHETTES", lift=1.5, is_centred=True)
    return mesh


def corridor_map(level):
    """Framed map of the night lines, between two windows."""
    mesh, face, low, high = FacetMesh(), facing("+x", -LINING), 2270, 2980
    if level == 2:
        return flat(mesh, face, BLUE, (-210, 210), (low + 40, high - 40), 10)
    if level:
        plate(mesh, face, CREAM, (-250, 250), (low, high), 20)
        return mesh
    ring = lambda inset: outline(-250, 250, low, high, 48, finely(2, 12), -inset)
    profile = [(0, 0), (1, 9), (4, 15), (9, 20), (16, 22), (26, 22), (34, 20), (38, 16), (40, 10)] if is_sculpted() else [(0, 0), (4, 15), (16, 22), (34, 20), (40, 10)]
    strips(mesh, face, CREAM, [(ring(inset), height) for inset, height in profile], cap=False)
    mesh.polygon(BLUE, [face(*point, -10) for point in ring(40)])
    if is_sculpted():
        front = raised(face, 10)
        land = [(-150, 2760), (-110, 2600), (-120, 2410), (-20, 2380), (50, 2410), (150, 2450), (120, 2600), (150, 2760), (40, 2850), (-60, 2870)]
        lay(mesh, front, WHITE, Polygon(land), lift=1)
        for a, b in (((10, 2790), (-90, 2620)), ((10, 2790), (110, 2640)), ((10, 2790), (60, 2440)), ((60, 2440), (-90, 2430)), ((-90, 2620), (-90, 2430)), ((110, 2640), (90, 2450)), ((10, 2790), (-60, 2860)), ((10, 2790), (130, 2770))):
            swept(mesh, RED, [front(*a, -2), front(*b, -2)], [2, 2], 6)
        Board(mesh, front, WHITE).text(0, 2322, 26, "Lignes de nuit", lift=2, is_centred=True)
        screws(mesh, raised(face, 21), [(s * 226, z) for s in SIDES for z in (low + 90, high - 90)], 5)
    return mesh


def folding_seat(level):
    """Seat of the corridor, folded against the side, between two windows."""
    mesh, face, low, high = FacetMesh(), facing("+x", -LINING), FLOOR + 330, FLOOR + 740
    if level == 2:
        return flat(mesh, face, LEATHER, (-160, 160), (low + 30, high - 30), 74)
    plate(mesh, face, ALU, (-215, 215), (low - 60, high + 30), 12, 22, 5, 2)
    plate(mesh, raised(face, 12), LEATHER, (-190, 190), (low, high), 62, 60, 26, 3)
    for s in SIDES if not level else ():
        plate(mesh, raised(face, 12), STEEL, (s * 205 - 9, s * 205 + 9), (low - 50, low + 60), 40, 7, 5, 1)
    if is_sculpted():
        ring = [face(a, b, -12 - 52) for a, b in outline(-178, 178, low + 12, high - 12, 50, 12)]
        swept(mesh, PIPING, [*ring, ring[0]], [4] * (len(ring) + 1), 8)
        sign(mesh, face, 0, high + 75, 190, 34, ["Laissez le passage libre"], ALU, BLACK, 11)
    return mesh


# --- Ends of the coach ------------------------------------------------------------------------------------------------------


def corridor_section(level):
    return [(CORRIDOR, FLOOR), *thinned(CORRIDOR_LINE, level)[::-1], (-LINING, FLOOR)]


def flipped(points, way):
    """Seen from the other side for `way` = -1, still counter-clockwise."""
    return [(way * a, b) for a, b in points][::way]


def corridor_door(level):
    """Swing door at each end of the corridor: glass over an orange panel, in an aluminium frame."""
    mesh, deep, top, rail, steps = FacetMesh(), 37.5, FLOOR + 1960, FLOOR + 900, finely(3, 12)
    gate = lambda grow=0: outline(DOOR_A, DOOR_B, FLOOR - 1, top, 0 if level else (0, 30, 30, 0), steps, grow)
    glass = lambda grow=0: outline(DOOR_A + 70, DOOR_B - 70, rail + 50, top - 80, 0 if level else 40, steps, grow)
    mesh.polygon(ALU, [(DOOR_A, -deep, FLOOR), (DOOR_B, -deep, FLOOR), (DOOR_B, deep, FLOOR), (DOOR_A, deep, FLOOR)])
    for way, flip in (("+y", -1), ("-y", 1)):
        face, inner = facing(way, -flip * deep), facing(way, -flip * 20)
        lay(mesh, face, CREAM, Polygon(flipped(corridor_section(level), flip)), holes=[Polygon(flipped(gate(), flip))])
        lay(mesh, inner, ALU, Polygon(flipped(gate(), flip)), [(ORANGE, rectangle(flip * (DOOR_A + 60), flip * (DOOR_B - 60), FLOOR + 90, rail))], [Polygon(flipped(glass(), flip))])
        strips(mesh, face, ALU, [(flipped(gate(), flip), 0), (flipped(gate(), flip), 20 - deep)], cap=False)
        strips(mesh, inner, BLACK, [(flipped(glass(), flip), 0), (flipped(glass(), flip), -20)], cap=False)
        if level:
            continue
        a = flip * (DOOR_B - 42)
        plate(mesh, inner, STEEL, (a - 14, a + 14), (FLOOR + 940, FLOOR + 1180), 16, 12, 6, 2)
        round_trim(mesh, face, lambda grow: flipped(gate(grow), flip))
        round_trim(mesh, inner, lambda grow: flipped(glass(grow), flip), 9, BLACK)
        sign(mesh, face, flip * (DOOR_A + DOOR_B) / 2, top + 88, 330, 62, ["Couchettes" if way == "+y" else "Sortie"], ALU, BLACK, 34)
        stripe(mesh, inner, flip * (DOOR_A + 6), flip * (DOOR_B - 6), FLOOR + 2, FLOOR + 86, STEEL, 1.5)
    return mesh


DOOR_A, DOOR_B = -1262, -628
PASSAGE_HALF = 610


def passage(level):
    """Between the corridor and the platform: the door of the toilets, a small window across from it."""
    mesh, half = FacetMesh(), PASSAGE_HALF
    face, wall = corridor_side(mesh, half, VU.small_width, level, CREAM), facing("-x", CORRIDOR)
    door = raised(wall, -16)
    gate = lambda grow=0: outline(-315, 315, FLOOR + 24, FLOOR + 1950, 0 if level else 34, finely(3, 12), grow)
    lay(mesh, wall, CREAM, rectangle(-half, half, FLOOR, CORRIDOR_TOP), holes=[Polygon(gate())])
    lay(mesh, door, CREAM, Polygon(gate()))
    if level < 2:
        strips(mesh, wall, ALU, [(gate(), 0), (gate(), -16)], cap=False)
    if level:
        return mesh
    hand_rail(mesh, face, 420, level)
    plate(mesh, door, STEEL, (-292, -236), (FLOOR + 930, FLOOR + 1120), 6, 10, 3, 2)
    pipe(mesh, STEEL, [door(-262, FLOOR + 1040), door(-262, FLOOR + 1040, -46), door(-150, FLOOR + 1040, -46)], 9, 7, 16)
    if is_sculpted():
        round_trim(mesh, wall, gate, 26)
        for s in SIDES:
            stripe(mesh, wall, s * (half - 3.5), s * (half - 0.5), FLOOR, CORRIDOR_TOP)
            stripe(mesh, wall, s * 344, s * half, FLOOR, FLOOR + 96, PLINTH, 2)
        sign(mesh, door, 0, FLOOR + 1560, 150, 150, ["WC"], BLUE, WHITE, 66)
        sign(mesh, door, 0, FLOOR + 1440, 200, 44, ["Toilettes"], BLUE, WHITE, 26)
        sign(mesh, door, -262, FLOOR + 1180, 64, 24, ["Libre"], WHITE, BLACK, 12)
        for k in range(12):
            stripe(mesh, door, -200, 200, FLOOR + 120 + 16 * k, FLOOR + 128 + 16 * k, DARK, 1)
        plate(mesh, face, ALU, (-560, -430), (FLOOR + 560, FLOOR + 700), 12, 12, 6)
        sign(mesh, face, -495, FLOOR + 745, 150, 40, ["Papiers"], ALU, BLACK, 18)
    return mesh


PLATFORM_LOW, PLATFORM_HIGH = VU.recess[0], VU.recess[1] + 30
PLATFORM_X, PLATFORM_TOP = HALF_WIDTH - DOOR_DEPTH - 75, 3440
# (x, z) of its ceiling, from the left side to the middle.
PLATFORM_LINE = [(PLATFORM_X, 3085), (1214, 3180), (1174, 3270), (1108, 3345), (1016, 3400), (900, 3430), (760, PLATFORM_TOP)]
GANGWAY, GANGWAY_TOP = 400, FLOOR + 1900


def platform_line(level):
    left = PLATFORM_LINE if not level else [PLATFORM_LINE[k] for k in ((0, 3, 6) if level == 1 else (0, 6))]
    return left + [(-x, z) for x, z in left[::-1]]


def platform(level):
    """Of the rear end: floor, ceiling, the sides with their doorways, the doors of the gangway."""
    mesh, low, high, x = FacetMesh(), PLATFORM_LOW, PLATFORM_HIGH, PLATFORM_X
    middle, half = (low + high) / 2, (high - low) / 2
    mesh.polygon(FLOOR_PAINT, [(-x, low, FLOOR), (x, low, FLOOR), (x, high, FLOOR), (-x, high, FLOOR)])
    along_line(mesh, CEILING_PAINT, platform_line(level), low, high)
    studs(mesh, -x + 75, x - 75, low, high)
    first, last = sorted((VU.hinge, VU.lock))
    for s in SIDES:
        face = facing("-x" if s > 0 else "+x", s * x, middle)
        a0, a1 = sorted((-s * (first - 6 - middle), -s * (last + 6 - middle)))
        top = DOOR_TOP + 6
        lay(mesh, face, CREAM, rectangle(-half, half, FLOOR, PLATFORM_LINE[0][1]), holes=[rectangle(a0, a1, FLOOR - 40, top)])
        # Riser down to the sill of the door. Its jambs belong to the body.
        mesh.polygon(ALU, [(s * x, low, FLOOR - 15), (s * x, high, FLOOR - 15), (s * x, high, FLOOR), (s * x, low, FLOOR)][::s])
        stripe(mesh, level_up(FLOOR), s * (x - 70), s * (x - 2), first - 6, last + 6, ALU, 3)
    end = facing("-y", high)
    back = raised(end, -70)
    gate = lambda grow=0: outline(-GANGWAY, GANGWAY, FLOOR + 22, GANGWAY_TOP, 0 if level else 30, finely(3, 12), grow)
    oval = lambda s, grow=0: outline(s * 205 - 92, s * 205 + 92, FLOOR + 690, FLOOR + 1660, 0 if level else 90, finely(4, 20), grow)
    lay(mesh, end, CREAM, Polygon([(-x, FLOOR), (x, FLOOR), *platform_line(level)]), holes=[Polygon(gate())])
    lay(mesh, back, ORANGE, Polygon(gate()), [(BLACK, rectangle(-16, 16, FLOOR, GANGWAY_TOP)), *((PANE, Polygon(oval(s))) for s in SIDES)])
    strips(mesh, end, ALU, [(gate(), 0), (gate(), -70)], cap=False)
    if level:
        return mesh
    for s in SIDES:
        # Rubber around the pane, handle of the leaf, upright grab rail beside the gangway.
        profile = [(20, 0), (19, 4), (16, 7), (11, 8), (5, 7), (1, 4), (0, 1)] if is_sculpted() else [(20, 0), (12, 8), (0, 1)]
        strips(mesh, back, BLACK, [(oval(s, grow), height) for grow, height in profile], cap=False)
        plate(mesh, back, ALU, (s * 52 - 14, s * 52 + 14), (FLOOR + 1040, FLOOR + 1180), 22, 13, 9, 3)
        a = s * 560
        pipe(mesh, STEEL, [end(a, FLOOR + 820), end(a, FLOOR + 820, -70), end(a, FLOOR + 1560, -70), end(a, FLOOR + 1560)], 15, 9, 40)
    if is_sculpted():
        round_trim(mesh, end, gate, 28)
        sign(mesh, end, 0, GANGWAY_TOP + 90, 520, 60, ["Ne pas ouvrir avant l'arret du train"], BLACK, WHITE, 22)
        for s, paint, words in ((1, RED, ["Ouverture", "de secours", "Tourner la poignee"]), (-1, BLUE, ["Places", "couchettes", "11 a 106"])):
            a = s * 760
            plate(mesh, end, CREAM, (a - 140, a + 140), (FLOOR + 1250, FLOOR + 1700), 9, 18, 5)
            screws(mesh, raised(end, 9), [(a + p, FLOOR + q) for p in (-120, 120) for q in (1275, 1675)], 6)
            sign(mesh, raised(end, 9), a, FLOOR + 1560, 220, 150, words, paint)
            stripe(mesh, end, s * 450 - 1.5, s * 450 + 1.5, FLOOR, 3430)
            stripe(mesh, end, s * 452, s * x, FLOOR, FLOOR + 110, PLINTH, 2)
        under = level_down(PLATFORM_TOP)
        for a in (-380, 380):
            stripe(mesh, under, a - 1.5, a + 1.5, -high, -low)
    return mesh


def brake_wheel(mesh, face, a, b):
    """Hand wheel of the parking brake, in its round hollow plate."""
    place = lambda radius, turn, out: face(a + radius * math.cos(turn), b + radius * math.sin(turn), -out)
    rim = lambda turn, around: place(160 + 13 * math.cos(around), turn, 66 + 13 * math.sin(around))
    grid(mesh, YELLOW, rim, spread(0, math.tau, finely(16, 64)), spread(0, math.tau, finely(6, 20)))
    for k in range(3):
        turn = math.pi / 2 + math.tau * k / 3
        pipe(mesh, YELLOW, [place(20, turn, 52), place(152, turn, 64)], 10, 6)
    spindle(mesh, YELLOW, place(0, 0, 0), place(0, 0, 10), [(0, 34), (40, 34), (66, 26), (70, 12)], finely(12, 30))
    if is_sculpted():
        ring = lambda radius: [(a + radius * math.cos(math.tau * k / 60), b + radius * math.sin(math.tau * k / 60)) for k in range(60)]
        strips(mesh, face, ALU, [(ring(215), 0), (ring(212), 4), (ring(196), 5), (ring(190), 1)])


def platform_wall(end):
    """Between the platform and the toilets, with the way to the corridor on the right side of the coach. Each end (-1 front,
    1 rear) has its own: they are mirror images, but for their signs."""

    def build(level):
        mesh, x, flip = FacetMesh(), PLATFORM_X, -end
        front = facing("+y" if end > 0 else "-y", end * PLATFORM_LOW)
        back = facing("-y" if end > 0 else "+y", end * (PLATFORM_LOW - 10))
        gate = lambda grow=0: outline(-1195, -592, FLOOR - 1, FLOOR + 2010, 0 if level else (0, 34, 34, 0), finely(3, 12), grow)
        lay(mesh, front, CREAM, Polygon([(-x, FLOOR), (x, FLOOR), *platform_line(level)]), holes=[Polygon(flipped(gate(), flip))])
        lay(mesh, back, CREAM, Polygon(flipped(corridor_section(level), -flip)), holes=[Polygon(flipped(gate(), -flip))])
        strips(mesh, front, ALU, [(flipped(gate(), flip), 0), (flipped(gate(), flip), -10)], cap=False)
        sill = sorted((end * (PLATFORM_LOW - 10), end * PLATFORM_LOW))
        mesh.polygon(FLOOR_PAINT, [(-1195, sill[0], FLOOR), (-592, sill[0], FLOOR), (-592, sill[1], FLOOR), (-1195, sill[1], FLOOR)])
        if level:
            return mesh
        brake, bottle, rail, bin_ = flip * 330, flip * 900, flip * -545, flip * -280
        brake_wheel(mesh, front, brake, FLOOR + 800)
        # Extinguisher on its bracket, grip beside the passage, bin.
        plate(mesh, front, ALU, (bottle - 60, bottle + 60), (FLOOR + 230, FLOOR + 670), 14, 10, 4, 2)
        at = lambda height: front(bottle, FLOOR + 250 + height, -88)
        spindle(mesh, RED, at(0), at(10), [(0, 50), (8, 66), (22, 72), (400, 72), (440, 58), (462, 24), (480, 20)], finely(14, 40))
        plate(mesh, front, BLACK, (bottle - 24, bottle + 24), (FLOOR + 726, FLOOR + 788), 112, 12, 8, 2)
        pipe(mesh, STEEL, [front(rail, FLOOR + 820), front(rail, FLOOR + 820, -62), front(rail, FLOOR + 1500, -62), front(rail, FLOOR + 1500)], 15, 9, 40)
        plate(mesh, front, ALU, (bin_ - 150, bin_ + 150), (FLOOR + 560, FLOOR + 980), 46, 26, 14, 3)
        if is_sculpted():
            round_trim(mesh, front, lambda grow: flipped(gate(grow), flip), 28)
            plate(mesh, raised(front, 46), DARK, (bin_ - 110, bin_ + 110), (FLOOR + 885, FLOOR + 945), 2, 14, 1)
            sign(mesh, front, bin_, FLOOR + 1040, 170, 50, ["Papiers"], ALU, BLACK, 22)
            sign(mesh, front, brake, FLOOR + 1090, 250, 70, ["Frein a main", "Handbrake"])
            sign(mesh, front, bottle, FLOOR + 890, 190, 90, ["Extincteur", "Extinguisher"], RED)
            sign(mesh, front, brake, FLOOR + 1560, 420, 420, ["Voiture-couchettes", "Compartiments 1 a 10", "Accompagnateur", "a l'avant", "Bonne nuit"], WHITE, BLACK, 32)
            for a in (flip * 40, flip * 660):
                stripe(mesh, front, a - 1.5, a + 1.5, FLOOR, 3435)
            stripe(mesh, front, flip * -560, flip * x, FLOOR, FLOOR + 110, PLINTH, 2)
            stripe(mesh, front, flip * -560, flip * x, FLOOR + 110, FLOOR + 120, ALU, 3)
        return mesh

    return build


# --- Attendant -------------------------------------------------------------------------------------------------------------


def attendant(level):
    """Rear side of the first compartment: a tall locker for the linen near the door, a desk by the window, cupboards above."""
    mesh, wall = FacetMesh(), facing("-y", SIDE + 1)
    depth = SIDE + 1 - 410
    plate(mesh, wall, CREAM, (WALL_INNER + 62, 110), (FLOOR, FLOOR + 2150), depth, 14, 12, 2)
    if level == 2:
        return mesh
    # Desk: a top with a round front, on a case of drawers.
    plate(mesh, wall, CREAM, (700, 1200), (FLOOR, FLOOR + 715), depth - 40, 10, 8, 2)
    plate(mesh, wall, HANDLE, (112, LINING - 70), (FLOOR + 715, FLOOR + 745), depth + 24, 12, 12, 2)
    plate(mesh, wall, CREAM, (130, 1180), (FLOOR + 1420, FLOOR + 2050), 330, 18, 12, 3)
    if level:
        return mesh
    # A pile of sheets, a telephone and a cup.
    desk = level_up(FLOOR + 745)
    plate(mesh, desk, SHEET, (190, 430), (560, 860), 96, 26, 20, 3)
    plate(mesh, desk, BLACK, (980, 1160), (620, 800), 52, 18, 14, 3)
    beam(mesh, BLACK, (1070, 630, FLOOR + 812), (1070, 800, FLOOR + 812), (1, 0, 0), 42, 30, 12)
    spindle(mesh, WHITE, (600, 760, FLOOR + 745), (600, 760, FLOOR + 755), [(0, 34), (4, 36), (88, 40), (88, 36), (20, 32)], finely(14, 30))
    if is_sculpted():
        locker, drawers, cupboard = raised(wall, depth), raised(wall, depth - 40), raised(wall, 330)
        stripe(mesh, locker, -181, -178, FLOOR + 40, FLOOR + 2120)
        for a in (-200, -160):
            plate(mesh, locker, STEEL, (a - 7, a + 7), (FLOOR + 1000, FLOOR + 1130), 12, 6, 4)
        for k in range(8):
            stripe(mesh, locker, -430, -240, FLOOR + 1980 + 12 * k, FLOOR + 1986 + 12 * k)
        sign(mesh, locker, -310, FLOOR + 1600, 150, 50, ["Linge propre"], WHITE, BLACK, 18)
        for k in range(3):
            stripe(mesh, drawers, 712, 1188, FLOOR + 60 + 215 * k, FLOOR + 63 + 215 * k)
            plate(mesh, drawers, STEEL, (900, 1000), (FLOOR + 185 + 215 * k, FLOOR + 200 + 215 * k), 12, 6, 4)
        for a in (480, 830):
            stripe(mesh, cupboard, a - 1.5, a + 1.5, FLOOR + 1440, FLOOR + 2030)
        for a in (440, 520, 870):
            plate(mesh, cupboard, STEEL, (a - 6, a + 6), (FLOOR + 1460, FLOOR + 1560), 12, 5, 4)
    return mesh


# --- Plain finishes ---------------------------------------------------------------------------------------------------------


def lamp(mesh, face, a, b, half_a, half_b, height, level):
    """Glowing cover with round edges."""
    if level == 2:
        mesh.polygon("saloon_light", [face(*point, -height) for point in outline(a - half_a, a + half_a, b - half_b, b + half_b, 0)])
    else:
        plate(mesh, face, "saloon_light", (a - half_a, a + half_a), (b - half_b, b + half_b), height, 18, 8, 2)


def pane(mesh, place, a0, a1, b0, b1):
    corners = [(a0, b0), (a1, b0), (a1, b1), (a0, b1)]
    mesh.polygon("saloon_glass", [place(*corner, -2) for corner in corners])
    mesh.polygon("saloon_glass", [place(*corner, 2) for corner in corners[::-1]])


def compartments(level):
    """Lamps and glass of the whole coach: they have no texture."""
    mesh = FacetMesh()
    for k, y in enumerate(VU.windows):
        # Above the middle of the compartment, and on the orange band of the corridor beside each door.
        lamp(mesh, level_down(3830), 320, -y, 190, 62, 46, level)
        lamp(mesh, facing("-x", CORRIDOR - 50, y), -500, CORRIDOR_TOP - 132, 34, 74, 62, level)
        if level < 2:
            middle = y + 1000 * layout.DOOR_OPEN * layout.is_door_open(k)
            pane(mesh, facing("-x", -(LEAF_FRONT + LEAF_BACK) / 2, middle), -LEAF_HALF + 58, LEAF_HALF - 58, FLOOR + 932, HEADER_LOW - 50)
    for s in SIDES:
        lamp(mesh, level_down(PLATFORM_TOP), 0, -s * (PLATFORM_LOW + PLATFORM_HIGH) / 2, 300, 70, 30, level)
        lamp(mesh, level_down(CORRIDOR_TOP), -800, -s * 1000 * layout.PASSAGE, 70, 220, 30, level)
        if level < 2:
            pane(mesh, facing("-y", s * 1000 * layout.CORRIDOR_DOOR), DOOR_A + 66, DOOR_B - 66, FLOOR + 946, FLOOR + 1884)
    return mesh


# {painted unit: {node: what builds it}}, the units of compartments_layout.py.
NODES = {
    layout.CLOTH: {
        "couchette_bed_folded": bed_folded,
        "couchette_bed_made": bed(False),
        "couchette_bed_used": bed(True),
        "couchette_berth": berth,
        "couchette_berth_back": berth_back,
        "couchette_berth_lower": berth_lower,
        "couchette_blind_full": blind(WINDOW_BOTTOM + 20),
        "couchette_blind_half": blind(2590),
        "couchette_curtain_drawn": curtain(True),
        "couchette_curtain_gathered": curtain(False),
        "couchette_straps_day": straps(False),
        "couchette_straps_night": straps(True),
    },
    layout.HARD: {
        "couchette_attendant": attendant,
        "couchette_corridor": corridor,
        "couchette_corridor_door": corridor_door,
        "couchette_folding_seat": folding_seat,
        "couchette_ladder": ladder,
        "couchette_leaf": leaf,
        "couchette_map": corridor_map,
        "couchette_passage": passage,
        "couchette_platform": platform,
        "couchette_platform_wall_front": platform_wall(-1),
        "couchette_platform_wall_rear": platform_wall(1),
        "couchette_room": room,
    },
}
