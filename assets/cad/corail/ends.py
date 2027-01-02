"""One end of any coach, made for the front: end wall, gangway, buffers, coupling, hoses. The other one is half turned."""

from ..bb26000.sheets import Sheet, rectangle, rounded
from ..bb63500.surfaces import finely, opening
from ..bb63500.surfaces import Face
from ..freight_wagons.running_gear import coupling
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, loft, rod, spindle, tube
from .body import HANDRAIL_SIDES, current
from .dimensions import *

WALL, FOOT = "coach_end", 1230
HEADSTOCK = -(END - CORNER)
# Opening of the gangway, and how far its doors stand back.
GATE, GATE_TOP, DOOR_PLANE = 560, 3190, -END + 260
LAMP = (980, 2005)
# `coupling` counts from the face of the buffers of a wagon.
COUPLING_FACE = HEADSTOCK - 620


def wall(mesh, level):
    face = Face(lambda x, z, depth=0: (x, -END + depth, z))
    form = current(level)
    gate = rectangle(-GATE, GATE, FOOT - 50, GATE_TOP)
    lamps = [] if level else [rounded(rectangle(s * LAMP[0] - 96, s * LAMP[0] + 96, LAMP[1] - 96, LAMP[1] + 96), 95.9, finely(3, 8)) for s in SIDES]
    face.sheet(mesh, WALL, form.outline(CORNER, FOOT), [gate, *lamps])
    for lamp in lamps:
        opening(mesh, face, "lamp_socket", lamp, 50, "lamp_socket")
    edge = form.flat(FOOT, CORNER)[0]
    mesh.polygon(WALL, [(edge, -END, FOOT), (-edge, -END, FOOT), (-edge, HEADSTOCK, FOOT), (edge, HEADSTOCK, FOOT)])
    for side in SIDES:
        mesh.box(WALL, across(side, edge - 16, edge - 1), (-END, HEADSTOCK), (WHITE_BOTTOM, FOOT))
    # Headstock, and its lower edge.
    mesh.box("coach_frame", (-edge + 17, edge - 17), (HEADSTOCK, HEADSTOCK + 60), (880, FOOT + 4), without=("top",))
    mesh.polygon("coach_frame", [(edge + 190, HEADSTOCK + 1, 1019), (edge - 20, HEADSTOCK + 1, 1019), (edge - 20, HEADSTOCK + 1, 999), (edge + 190, HEADSTOCK + 1, 999)][::1])
    if level or detail_shapes.is_lean:
        return
    from ..freight_wagons.inscriptions import Board

    board = Board(mesh, lambda a, b, depth: (a, -END + depth, b))
    # Overhaul grid on the right of the reader, voltage on his left.
    for a in (0, 1):
        board.frame(880, 1100, 2240 + 62 * a, 2302 + 62 * a, 4)
    board.frame(945, 1035, 2426, 2480, 4)
    for a, b, words in ((890, 2322, "RG 11.06"), (890, 2260, "RS 04.09"), (972, 2436, "75")):
        board.text(a, b, 32, words, lift=1)
    board.frame(-1120, -868, 2270, 2335, 4)
    board.text(-1106, 2284, 38, "AC 380V", lift=1)
    for s in SIDES:
        spindle(mesh, "lamp_rim", (s * LAMP[0], -END, LAMP[1]), (s * LAMP[0], -END - 10, LAMP[1]), [(0, 122), (6, 120), (10, 106)], 40)
        mesh.box("coach_frame", (s * 1010 - 24, s * 1010 + 24), (-END - 12, -END), (1560, 1610))
    bolts(mesh, WALL, [(s * 1150, -END, z) for s in SIDES for z in (1300, 1480, 2650, 2900)], (0, -1, 0), 22, 7, washer=False)


def gangway(mesh, level):
    """Rubber tubes around the opening, the doors behind them and the bridge plate, raised."""
    low = FOOT
    for side in SIDES:
        corners = [(side * GATE, -END, low), (side * GATE, DOOR_PLANE, low), (side * GATE, DOOR_PLANE, GATE_TOP), (side * GATE, -END, GATE_TOP)]
        mesh.polygon(WALL, corners if side < 0 else corners[::-1])
    mesh.polygon(WALL, [(-GATE, -END, GATE_TOP), (-GATE, DOOR_PLANE, GATE_TOP), (GATE, DOOR_PLANE, GATE_TOP), (GATE, -END, GATE_TOP)])
    mesh.box("coach_step", (-GATE - 2, GATE + 2), (-END - 1, DOOR_PLANE + 1), (low - 36, low + 2), without=("rear",))
    door = Sheet("coach_frame", rectangle(-GATE, GATE, low, GATE_TOP))
    door.paint("coach_orange", rectangle(-435, 435, low + 20, GATE_TOP - 90))
    if not detail_shapes.is_lean:
        door.paint("body_seam", rectangle(-4, 4, low, GATE_TOP - 90))
        for side in SIDES:
            oval = rounded(rectangle(side * 110, side * 330, 1830, 2890), 109, 8)
            door.paint("window_gasket", oval.buffer(24)).paint("display_glass", oval)
    door.build(mesh, lambda x, z: (x, DOOR_PLANE, z))
    sides, radius = (8 if detail_shapes.is_lean else 20) if level == 0 else 5, 112
    # One centimetre beyond the buffers: pressed against the next coach.
    y = -END - 48
    for side in SIDES:
        x = side * 672
        spindle(mesh, "bellows_rubber", (x, y, low - 20), (x, y, 3290), [(0, radius), (3310 - low, radius)], sides)
        mesh.box("bellows_rubber", across(side, GATE + 2, 645), (-END - 40, -END), (low, 3230))
    spindle(mesh, "bellows_rubber", (-880, y, 3330), (880, y, 3330), [(0, radius), (1760, radius)], sides)
    plate = [(-END + 190, low + 6), (-END + 40, low + 6), (-END + 75, 1735), (-END + 110, 1735)]
    mesh.prism("dirty_steel", "x", plate, (-470, 470))
    if level:
        return
    for side in SIDES:
        rod(mesh, "dirty_steel", (side * 420, -END + 50, low + 20), (side * 420, -END + 20, 1560), 12, 6)
        tube(mesh, "handle_steel", [(side * 52, DOOR_PLANE, 2180), (side * 52, DOOR_PLANE - 45, 2200), (side * 52, DOOR_PLANE - 45, 2420), (side * 52, DOOR_PLANE, 2440)], 9, HANDRAIL_SIDES, 1)
    if not detail_shapes.is_lean:
        for k in range(30):
            mesh.box("dirty_steel", (-430 + 30 * k, -418 + 30 * k), (-END + 34, -END + 44), (low + 30, 1500), without=("rear",))


def buffer(mesh, side, level):
    """Wide head, cut at its lower corners, close to the end wall."""
    x, z, face = side * 875, 1060, -LENGTH / 2
    outline = [(-235, -190), (235, -190), (335, -70), (335, 130), (290, 185), (-290, 185), (-335, 130), (-335, -70)]
    if level == 2:
        outline = [(-335, -190), (335, -190), (335, 185), (-335, 185)]
    ring = lambda y, scale=1.0: [(x + a * scale, y, z + b * scale) for a, b in outline][::-1]
    loft(mesh, "buffer_dark", [ring(face + 46), ring(face + 14), ring(face, 0.62)] if level == 0 else [ring(face + 46), ring(face)])
    if level == 2:
        return
    sides = 18 if level == 0 else 8
    spindle(mesh, "buffer_dark", (x, HEADSTOCK, z), (x, face + 40, z), [(0, 142), (150, 142), (152, 112), (310, 112)], sides)
    if level == 0:
        chamfered_box(mesh, "buffer_dark", (x - 180, x + 180), (HEADSTOCK - 24, HEADSTOCK), (z - 150, z + 150), 5)
        bolts(mesh, "dirty_steel", [(x + a, HEADSTOCK - 24, z + b) for a in (-150, 150) for b in (-120, 120)], (0, -1, 0), 36, 14)
        if not detail_shapes.is_lean:
            grease = [(x + 150 * math.cos(t) * (1 + 0.08 * math.sin(5 * t)), face - 1, z + 90 * math.sin(t) * (1 + 0.1 * math.cos(3 * t))) for t in (math.tau * k / 28 for k in range(28))]
            mesh.polygon("buffer_grease", grease)


def hose(mesh, x, side, colour, length, z=985):
    """Cock on the headstock, and its hose hung on its bracket."""
    y = HEADSTOCK
    spindle(mesh, "dirty_steel", (x, y, z), (x, y - 120, z), [(0, 30), (60, 30), (62, 38), (105, 38), (107, 24), (120, 24)], 8)
    rod(mesh, colour, (x, y - 80, z + 30), (x + side * 12, y - 84, z + 120), 8, 6)
    path = [(x, y - 110, z), (x, y - 165, z - 30), (x + side * 10, y - 195, z - length * 0.45), (x - side * 10, y - 185, z - length * 0.9), (x - side * 50, y - 140, z - length), (x - side * 90, y - 90, z - length * 0.85)]
    tube(mesh, "hose_rubber", path, 23, 8, 6)
    spindle(mesh, "dirty_steel", (x - side * 84, y - 96, z - length * 0.87), (x - side * 112, y - 40, z - length * 0.78), [(0, 26), (18, 34), (48, 34), (58, 22)], 8)


def cables(mesh):
    """Train heating, hung from the corner of the left side, and its socket on the other one; lighting cable."""
    y = HEADSTOCK
    chamfered_box(mesh, "box_grey", (1235, 1330), (y - 120, y - 2), (1085, 1310), 8)
    rod(mesh, "danger_red", (1290, y - 60, 1085), (1290, y - 66, 1020), 30, 8)
    tube(mesh, "hose_rubber", [(1290, y - 64, 1040), (1286, y - 80, 860), (1230, y - 100, 600), (1120, y - 100, 470), (1010, y - 90, 560), (980, y - 60, 800), (960, y + 20, 890)], 27, 8, 6)
    chamfered_box(mesh, "box_grey", (-1330, -1235), (y - 110, y - 2), (1085, 1310), 8)
    tube(mesh, "hose_rubber", [(520, y, 1120), (520, y - 90, 1080), (560, y - 130, 780), (640, y - 100, 640), (700, y - 50, 760), (700, y + 10, 890)], 17, 8, 5)


def end(level):
    mesh = FacetMesh()
    wall(mesh, level)
    gangway(mesh, level)
    for side in SIDES:
        buffer(mesh, side, level)
        if level == 0:
            hose(mesh, side * 330, side, "danger_red", 470)
            hose(mesh, side * 450, side, "hook_yellow", 400, 965)
    if level == 0:
        cables(mesh)
    if level < 2:
        coupling(mesh, COUPLING_FACE, level)
    return mesh


def lenses(level):
    """Red lamps. The engine also wants a finish for headlights, which a coach does not have: it stays
    behind the lens."""
    mesh, count = FacetMesh(), (24, 8, 6)[level]
    for side in SIDES:
        x, z = side * LAMP[0], LAMP[1]
        ring = lambda r, y: [(x + r * math.cos(math.tau * k / count), y, z + r * math.sin(math.tau * k / count)) for k in range(count)]
        outer, inner = ring(97, -END + 6), ring(60, -END - 12)
        for k in range(count):
            j = (k + 1) % count
            mesh.patch("tail_light", [outer[k], outer[j], inner[j], inner[k]])
        mesh.polygon("tail_light", inner)
        # A real rim: in the baked texture of the end, the dark socket showed through it.
        rim = [ring(126, -END - 1), ring(120, -END - 15), ring(99, -END - 15), ring(95, -END + 6)] if level == 0 else []
        for wide, narrow in zip(rim, rim[1:]):
            for k in range(count):
                j = (k + 1) % count
                mesh.patch("lamp_rim", [wide[k], wide[j], narrow[j], narrow[k]])
        mesh.box("headlight", (x - 20, x + 20), (-END + 30, -END + 40), (z - 20, z + 20), without=("rear", "top", "bottom", "left", "right"))
    return mesh
