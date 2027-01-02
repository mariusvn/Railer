"""Body: its front half without the cab, and the livery that both share. The left side is modelled, then mirrored."""

import math

import shapely
from shapely.geometry import Polygon

from ..bb26000.body import slats
from ..bb26000.sheets import polygons_of
from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, spindle, tube
from .dimensions import *

GREY, ORANGE, SLATE, WHITE, ROOF = "concrete_grey", "concrete_orange", "slate_grey", "eave_white", "roof_slate"
LEFT = side_face(1, HALF_WIDTH)
# The cab goes up to here: its node carries all that hides the seat.
CAB_JOINT = -5960
# Livery: the slate triangle behind the windscreen, and the orange Z that links both bands.
SLATE_SHAPE = Polygon([(-9000, GLASS_FOOT), (-5547, GLASS_FOOT), (-6075, EAVE + 1), (-9000, EAVE + 1)])
Z_SHAPE = Polygon([(-5972, EAVE + 1), (1, EAVE + 1), (1, 3077), (-5534, 3077), (-4502, BAND_LOW), (-9000, BAND_LOW), (-9000, BAND_TOP), (-7610, BAND_TOP), (-5166, 2256)])
LOW_SHAPE = rectangle(-9000, 1, 0, BODY_BOTTOM + 2)
GRILLE = rectangle(-4352, 1, 1977, 3088)
FRAME_WIDTH, FRAME_HEIGHT, BLADE_PITCH = 50, 26, 45


LIVERY = [(SLATE, SLATE_SHAPE), (ORANGE, Z_SHAPE), (SLATE, LOW_SHAPE)]


def seam(mesh, face, points, width=6, material="body_seam", lift=0.7):
    if detail_shapes.is_lean or detail_shapes.is_coarse:
        return
    for polygon in polygons_of(shapely.LineString(points).buffer(width / 2, cap_style="flat", join_style="mitre")):
        face.sheet(mesh, material, polygon, depth=-lift)


def side_sheet(mesh, shape, holes=()):
    """The livery is in the texture of the game model: only the sculpted one cuts it."""
    LEFT.sheet(mesh, GREY, shape, holes, LIVERY)


def grille(mesh, level):
    """Long filter: pressed upright blades in a frame that stands out of the side."""
    (first, low, last, high), width = (GRILLE.bounds[0], GRILLE.bounds[1], 0, GRILLE.bounds[3]), FRAME_WIDTH
    inside = rectangle(first + width, last, low + width, high - width)
    place = lambda y, z, depth=0: LEFT.place(y, z, depth - FRAME_HEIGHT + 8)
    if level == 2:
        LEFT.sheet(mesh, "filter_blade", GRILLE.intersection(rectangle(first, 0, low, high)), depth=-4)
        return
    frame = rectangle(first, last, low, high).difference(inside)
    LEFT.sheet(mesh, "filter_frame", frame, depth=-FRAME_HEIGHT)
    for a, b in (((first, low), (last, low)), ((last, high), (first, high)), ((first, high), (first, low))):
        mesh.patch("filter_frame", [LEFT.place(*a, 0), LEFT.place(*b, 0), LEFT.place(*b, -FRAME_HEIGHT), LEFT.place(*a, -FRAME_HEIGHT)])
    for a, b in (((last, low + width), (first + width, low + width)), ((first + width, low + width), (first + width, high - width)), ((first + width, high - width), (last, high - width))):
        mesh.patch("filter_frame", [LEFT.place(*a, -FRAME_HEIGHT), LEFT.place(*a, 24), LEFT.place(*b, 24), LEFT.place(*b, -FRAME_HEIGHT)])
    slats(mesh, level, inside, 30, BLADE_PITCH * (2 if level else 1), "filter_blade", place)
    if level or detail_shapes.is_lean:
        return
    # Joints between the panels, their screws, and the bar behind the blades.
    for k in range(5):
        y = first + (k + 0.5) * -first / 4.5
        for z in (low + width / 2, high - width / 2):
            bolts(mesh, "galvanised", [LEFT.place(y + shift, z, -FRAME_HEIGHT) for shift in (-330, -270, -120, -60, 120, 180)], (1, 0, 0), 17, 6, washer=False)
            LEFT.sheet(mesh, "body_seam", rectangle(y - 2, y + 2, z - width / 2, z + width / 2), depth=-FRAME_HEIGHT - 0.6)


def lifting_ring(mesh, y, z, level):
    """Ring of a stop, folded against the side on its eye."""
    if level == 2:
        return
    sides, count = (6, 14) if detail_shapes.is_lean else (10, 32)
    if level:
        count = 8
    points = [LEFT.place(y + 84 * math.sin(math.tau * k / count), z + 92 * math.cos(math.tau * k / count), -17) for k in range(count)]
    tube(mesh, GREY, [*points, points[0]], 11, sides, 1)
    chamfered_box(mesh, GREY, (HALF_WIDTH - 2, HALF_WIDTH + 34), (y - 17, y + 17), (z + 74, z + 116), 5)
    chamfered_box(mesh, GREY, (HALF_WIDTH - 2, HALF_WIDTH + 26), (y - 13, y + 13), (z - 108, z - 78), 4)


def roof_strips(mesh, first, last, level):
    """Lip, white strip, groove and slanted edge of the roof, along a straight side."""
    section = [(HALF_WIDTH, EAVE), (EAVE_HALF_WIDTH, EAVE), (GROOVE_HALF_WIDTH * 1.002, GROOVE - 8), (GROOVE_HALF_WIDTH * 0.994, GROOVE), (GROOVE_HALF_WIDTH, GROOVE + 8), (ROOF_HALF_WIDTH, ROOF_EDGE), (ROOF_HALF_WIDTH - 26, ROOF_EDGE)]
    finishes = [WHITE, WHITE, WHITE, "body_seam", ROOF, ROOF]
    if level == 2:
        section, finishes = [section[k] for k in (0, 1, 3, 5)], [WHITE, WHITE, ROOF]
    for finish, a, b in zip(finishes, section, section[1:]):
        mesh.patch(finish, [(a[0], first, a[1]), (a[0], last, a[1]), (b[0], last, b[1]), (b[0], first, b[1])])
    return section


def roof_joints(mesh, places):
    """Joints between the sheets of the slanted edge, a little oblique."""
    if detail_shapes.is_lean:
        return
    along = lambda y, share, lift=1: (GROOVE_HALF_WIDTH + (ROOF_HALF_WIDTH - GROOVE_HALF_WIDTH) * share + lift, y, GROOVE + 8 + (ROOF_EDGE - GROOVE - 8) * share + lift * 0.5)
    for y in places:
        mesh.patch("body_seam", [along(y - 7, 0), along(y + 7, 0), along(y - 22, 1), along(y - 36, 1)])


def roof_rail(mesh, first, last, level):
    """Thin bar and lifting eyes along the edge of the roof."""
    x, z = ROOF_HALF_WIDTH - 22, ROOF_EDGE + 26
    mesh.box("roof_works", (x - 7, x + 7), (first, last), (z - 6, z + 6))
    if level:
        return
    for k in range(int((last - first) / 560) + 1):
        y = first + 130 + k * 560
        if y < last:
            mesh.box("roof_works", (x - 6, x + 6), (y - 14, y + 14), (ROOF_EDGE - 4, z - 5))


def yoke(mesh, level):
    """Body bracket that stands on both springs of a bogie: an arch between two legs."""
    half = [(775, BODY_BOTTOM + 2), (735, 745), (490, 745), (462, 850), (415, 950), (330, 1010), (250, 1020)]
    if level == 2:
        half = [(775, BODY_BOTTOM + 2), (735, 745), (490, 745), (330, 1010)]
    outline = [(-PIVOT - a, b) for a, b in half] + [(-PIVOT + a, b) for a, b in reversed(half)]
    mesh.prism(GREY, "x", outline, (1215, 1405))
    if level:
        return
    for sign in SIDES:
        y = -PIVOT + sign * 605
        chamfered_box(mesh, GREY, (1185, 1425), (y - 138, y + 138), (728, 748), 3)
        bolts(mesh, "galvanised", [(1405, y + a, 790) for a in (-90, 90)], (1, 0, 0), 24, 10, washer=False)


def underframe(mesh, level):
    """Equipment case between the bogies, and the beams over them."""
    mesh.box("underframe_works", (-1330, 1330), (CAB_JOINT, 0), (BODY_BOTTOM - 22, BODY_BOTTOM + 3))
    for side in SIDES:
        mesh.box("underframe_works", across(side, 820, 940), (CAB_JOINT, -1950), (940, BODY_BOTTOM - 20))
    case = [(-980, 415), (980, 415), (1030, 480), (1030, BODY_BOTTOM - 20), (-1030, BODY_BOTTOM - 20), (-1030, 480)]
    mesh.prism("underframe_works", "y", case, (-1960, 0))
    if level:
        return
    for side in SIDES:
        for k in range(4):
            y = -1900 + k * 560
            chamfered_box(mesh, "underframe_works", across(side, 1028, 1046), (y - 12, y + 12), (470, 1040), 3)
        # Plate that hangs beside the bogie, with its cable and its air pipe.
        mesh.prism("underframe_works", "x", [(-2490, BODY_BOTTOM), (-2250, BODY_BOTTOM), (-2290, 745), (-2450, 745)], across(side, 1330, 1346))
        tube(mesh, "conduit", [(side * 1290, -2620, 1050), (side * 1310, -2640, 860), (side * 1290, -2700, 660), (side * 1230, -2860, 560), (side * 1160, -3000, 590)], 17, 8, 4)
        tube(mesh, "conduit", [(side * 1020, -2000, 700), (side * 1160, -2130, 680), (side * 1220, -2330, 560), (side * 1180, -2560, 470)], 19, 8, 4)


def tank(mesh, side, level):
    """Main reservoir under the side, whole: it is not cut in the middle."""
    x, z, first, last = side * 1195, 785, -1620, 1640
    cap = [(0, 0), (6, 74), (40, 150), (92, 196), (140, 207)]
    if level:
        cap = [(0, 90), (110, 205)]
    profile = cap + [(last - first - a, r) for a, r in reversed(cap)]
    spindle(mesh, "tank_dark", (x, first, z), (x, last, z), profile, 10 if level == 2 else 20)
    if level:
        return
    for y in (-1010, 1030):
        spindle(mesh, "underframe_works", (x, y - 26, z), (x, y + 26, z), [(0, 211), (52, 211)], 20)
        chamfered_box(mesh, "underframe_works", across(side, 1100, 1290), (y - 26, y + 26), (985, BODY_BOTTOM - 4), 4)
    tube(mesh, "conduit", [(x, first + 10, z + 20), (x, first - 90, z + 20), (x, first - 150, z + 100), (x - side * 20, first - 160, 1060)], 21, 8, 3)
    spindle(mesh, "brass", (x, 600, z - 200), (x, 600, z - 262), [(0, 20), (28, 20), (32, 11), (62, 11)], 8)


def makers_plate(mesh):
    LEFT.plate(mesh, GREY, rounded(rectangle(-5010, -4573, 1186, 1338), 8), 5)


def left_side(level):
    mesh = FacetMesh()
    shape = rectangle(CAB_JOINT, 0, BODY_BOTTOM, EAVE)
    hole = rectangle(GRILLE.bounds[0] + 6, 1, GRILLE.bounds[1] + 6, GRILLE.bounds[3] - 6)
    side_sheet(mesh, shape, [hole])
    grille(mesh, level)
    # Lower edge, folded inwards.
    if level < 2:
        mesh.patch(GREY, [(1325, CAB_JOINT, BODY_BOTTOM), (1325, 0, BODY_BOTTOM), (HALF_WIDTH, 0, BODY_BOTTOM), (HALF_WIDTH, CAB_JOINT, BODY_BOTTOM)])
        makers_plate(mesh)
        lifting_ring(mesh, -2272, 1271, level)
    roof_strips(mesh, CAB_JOINT, 0, level)
    if level < 2:
        roof_rail(mesh, CAB_JOINT + 30, 0, level)
    roof_joints(mesh, (-2630,))
    yoke(mesh, level)
    for y in (-5930, -1500):
        seam(mesh, LEFT, [(y, BODY_BOTTOM + 2), (y, 1970)], 3)
    return mesh


def middle(level):
    half = left_side(level)
    mesh = FacetMesh().add(half).add(half.mirrored())
    underframe(mesh, level)
    return mesh


def tanks(level):
    mesh = FacetMesh()
    for side in SIDES:
        tank(mesh, side, level)
    return mesh
