"""Frame with its walkways, side railings, fuel tank, main reservoirs and brake equipment."""

from ..bb26000.bent_tube import bent_tube
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, band, bolts, rod, spindle, tube
from .dimensions import *
from .surfaces import *

SILL, FRAME, TREAD, RAIL, SHADOW = "shunter_grey", "shunter_frame", "tread_plate", "shunter_grey", "deep_shadow"
RAILS = (2610, 2070, 1650)
RAIL_X = 1442
# Uprights of the railings: along the large hood, then beside the small one.
POSTS = {"large": (-4990, -3880, -2770, -1660, -550, 550, 1660), "small": (5400,)}
# Edge of the side beams, from the middle of the locomotive to its ends: (distance, height).
BEAM_EDGE = [(0, BEAM_BOTTOM), (5500, BEAM_BOTTOM), (5680, 1080), (5840, 1010), (5970, 930), (6060, 880), (6130, 868)]
TANK = (20, 1620)
RESERVOIRS = (-645, -1420)


def floor(mesh, level):
    """Walkways. The hoods and the cab stand on the middle, which nothing shows."""
    face = top_face(PLATFORM)
    outline = [(HALF_WIDTH, -BOX_END), (HALF_WIDTH, BOX_END), (END_HALF_WIDTH, BOX_END), (END_HALF_WIDTH, FRAME_END), (-END_HALF_WIDTH, FRAME_END), (-END_HALF_WIDTH, BOX_END), (-HALF_WIDTH, BOX_END), (-HALF_WIDTH, -BOX_END), (-END_HALF_WIDTH, -BOX_END), (-END_HALF_WIDTH, -FRAME_END), (END_HALF_WIDTH, -FRAME_END), (END_HALF_WIDTH, -BOX_END)]
    hidden = [line(-800, 800, LARGE_FRONT + 90, CAB_FRONT + 30), line(-1390, 1390, CAB_FRONT + 25, CAB_REAR - 25), line(-800, 800, SMALL_FRONT, SMALL_REAR - 110)]
    face.sheet(mesh, TREAD, outline, hidden)
    for half, first, last in ((BEAM_WEB - 11, -BOX_END, BOX_END), (END_HALF_WIDTH - 11, -FRAME_END + 41, -BOX_END), (END_HALF_WIDTH - 11, BOX_END, FRAME_END - 41)):
        bottom_face(SILL_BOTTOM).sheet(mesh, SHADOW, line(-half, half, first, last))
    if not detail_shapes.is_lean:
        for y in (-5100, -3700, -2300, -900, 500, 1900):
            for side in SIDES:
                face.box(mesh, SHADOW, across(side, HOOD_HALF_WIDTH + 8, HALF_WIDTH - 4), (y - 3, y + 3), 1)
        for y, size in ((-5250, 300), (200, 400), (5400, 300)):
            for side in SIDES:
                hatch = line(*across(side, 930, 1230), y - size / 2, y + size / 2)
                face.plate(mesh, TREAD, hatch, 6)


def side_beam(mesh, side, level):
    """Sill, then the web of the beam set back below it, and its flange."""
    sill = side_face(side, HALF_WIDTH)
    sill.sheet(mesh, SILL, line(-BOX_END, BOX_END, SILL_BOTTOM, PLATFORM))
    under = bottom_face(SILL_BOTTOM)
    under.sheet(mesh, FRAME, line(*across(side, BEAM_WEB, HALF_WIDTH), -BOX_END, BOX_END))
    web = [(-y, z) for y, z in BEAM_EDGE[::-1]] + BEAM_EDGE[1:] + [(BOX_END, SILL_BOTTOM), (-BOX_END, SILL_BOTTOM)]
    side_face(side, BEAM_WEB).sheet(mesh, FRAME, web)
    side_face(-side, -BEAM_WEB + 10).sheet(mesh, SHADOW, web)
    edge = [(-y, z) for y, z in BEAM_EDGE[::-1]] + BEAM_EDGE[1:]
    if level:
        edge = [edge[k] for k in (0, 3, 5, 7, 9, 12)]
    band(mesh, FRAME, edge, across(side, BEAM_WEB - 130, BEAM_FLANGE), 20)
    if level:
        return
    # Boxes over the pivots of the bogies, and plain stiffeners.
    for y, width in ((-PIVOT, 300), (PIVOT, 300), (4640, 210)):
        depth = BEAM_FLANGE - 4
        side_face(side, BEAM_WEB).box(mesh, FRAME, (y - width / 2, y + width / 2), (BEAM_BOTTOM + 18, SILL_BOTTOM), depth - BEAM_WEB)
    for y in (-5480, -2160, -520, 1180, 2450, 5480):
        mesh.box(FRAME, across(side, BEAM_WEB, BEAM_FLANGE - 20), (y - 6, y + 6), (BEAM_BOTTOM + 18, SILL_BOTTOM), without=("top", "bottom"))
    # Hooks that hold the bogies when the locomotive is lifted.
    for y, way in ((-5310, 1), (-2230, -1), (2230, 1), (5310, -1)):
        bent_tube(mesh, FRAME, [(side * 1180, y, BEAM_BOTTOM), (side * 1180, y, 1010), (side * 1180, y + way * 105, 985), (side * 1180, y + way * 130, 1060)], 26, 60, 8)
    if not detail_shapes.is_lean:
        bolts(mesh, "dirty_steel", [(side * (BEAM_FLANGE - 4), 4640 + a, z) for a in (-85, 85) for z in (1150, 1270, 1400)], (side, 0, 0), 20, 9, washer=False)


def railing(mesh, side, level):
    """Three bars along a walkway. One end bends down to the frame, the other is bolted to the cab."""
    sides = 6 if detail_shapes.is_coarse else 10 if detail_shapes.is_lean else 12
    low_foot = 1000
    for name, cab, end in (("large", CAB_FRONT + 70, -6080), ("small", CAB_REAR - 70, 6080)):
        x = side * RAIL_X
        bent_tube(mesh, RAIL, [(x, cab, RAILS[0]), (x, end, RAILS[0]), (x, end, low_foot)], 17, 120, sides, 6)
        for z in RAILS[1:] if level < 2 else RAILS[1:2]:
            rod(mesh, RAIL, (x, cab, z), (x, end, z), 14, sides)
        for y in POSTS[name] if level < 2 else POSTS[name][::2]:
            rod(mesh, RAIL, (x, y, 1510), (x, y, RAILS[0]), 15, sides)
            if level == 0:
                foot = [(y - 52, 1552), (y - 16, 1492), (y + 16, 1492), (y + 52, 1552)]
                side_face(side, HALF_WIDTH).plate(mesh, RAIL, foot, 20)
        if level:
            continue
        for z in RAILS:
            side_face(side, HALF_WIDTH).box(mesh, RAIL, (cab - 22, cab + 22), (z - 62, z + 62), 12)
            if not detail_shapes.is_lean:
                bolts(mesh, "dirty_steel", [(side * (HALF_WIDTH + 12), cab, z + a) for a in (-42, 42)], (side, 0, 0), 20, 9, washer=False)
        mesh.box(RAIL, across(side, BEAM_WEB, RAIL_X), (end - 14, end + 14), (low_foot - 20, low_foot + 40))


def tank(mesh, level):
    """Fuel tank with its slanted lower edges, hung between two brackets."""
    half, (first, last) = 1250, TANK
    section = [(-half, BEAM_BOTTOM), (-half, 620), (-1000, 400), (1000, 400), (half, 620), (half, BEAM_BOTTOM)]
    mesh.prism("tank_dirty", "y", section, (first, last))
    if level:
        return
    for side in SIDES:
        face = side_face(side, half)
        for y in (first + 18, last - 18):
            face.box(mesh, "tank_dirty", (y - 18, y + 18), (625, BEAM_BOTTOM), 14)
        face.box(mesh, FRAME, (first + 480, first + 620), (1060, BEAM_BOTTOM), 20)
        face.box(mesh, FRAME, (first + 980, first + 1120), (1060, BEAM_BOTTOM), 20)
        if side > 0:
            face.stud(mesh, "dirty_steel", first + 260, 970, [(0, 62), (40, 62), (44, 74), (70, 74)], finely(9, 20))
        # Level gauge.
        face.box(mesh, "sign_white", (last - 260, last - 225), (700, 1040), 12)
    for y, way in ((first, -1), (last, 1)):
        mesh.prism(FRAME, "y", [(-1150, BEAM_BOTTOM), (-1150, 980), (-880, 640), (-780, 640), (-780, BEAM_BOTTOM)], sorted((y, y + way * 14)))
        mesh.prism(FRAME, "y", [(1150, BEAM_BOTTOM), (780, BEAM_BOTTOM), (780, 640), (880, 640), (1150, 980)], sorted((y, y + way * 14)))


def reservoirs(mesh, level):
    """Two large main reservoirs across the frame, whose ends show on the right."""
    radius, z, right, left = 365, 765, -1180, 640
    sides = finely(42, 64)
    for y in RESERVOIRS:
        ends = [(0, 0), (14, 150), (55, 275), (110, 340), (170, radius), (right * -1 + left - 170, radius), (left - right - 110, 340), (left - right, 150)]
        if level:
            ends = [(0, 150), (90, 330), (170, radius), (left - right, radius)]
        spindle(mesh, "shunter_box", (right, y, z), (left, y, z), ends, sides if level == 0 else 12)
        if level == 0:
            for x in (right + 330, left - 260):
                spindle(mesh, FRAME, (x - 18, y, z), (x + 18, y, z), [(0, radius - 3), (1, radius + 6), (35, radius + 6), (36, radius - 3)], sides)
    if level:
        return
    # Pipe that joins them, with its drain cocks.
    x, (a, b) = right - 46, RESERVOIRS[::-1]
    for y in (a, b):
        spindle(mesh, "dirty_steel", (right + 6, y, z), (x - 34, y, z), [(0, 46), (18, 46), (22, 34), (50, 34), (54, 40), (86, 40)], 10)
    rod(mesh, "dirty_steel", (x, a, z), (x, b, z), 24, 9)
    for y in (a + 190, b - 190):
        spindle(mesh, "dirty_steel", (x, y - 52, z), (x, y + 52, z), [(0, 40), (104, 40)], 8)
    middle = (a + b) / 2
    spindle(mesh, "dirty_steel", (x, middle, z), (x, middle, z - 330), [(0, 26), (120, 26), (124, 36), (190, 36), (194, 18), (330, 16)], 8)
    for y in RESERVOIRS:
        tube(mesh, "dirty_steel", [(right + 180, y, z - radius), (right + 180, y, z - radius - 50), (right + 120, y + 40, z - radius - 62)], 10, 6, 2)
        mesh.box("hook_yellow", (right + 40, right + 130), (y + 32, y + 50), (z - radius - 72, z - radius - 60))


def brake_panel(mesh, level):
    """Left side, before the tank: isolating cocks on their plate, both triple valves below it."""
    first, last, x = -1480, -520, 1215
    mesh.box("shunter_box", (x, x + 14), (first, last), (800, BEAM_BOTTOM))
    if level:
        return
    for k, y in enumerate((first + 160, first + 400, first + 620, first + 830)):
        spindle(mesh, "dirty_steel", (x + 14, y, 1000), (x + 60, y, 1000), [(0, 40), (12, 40), (14, 22), (46, 22)], 9)
        tip = (x + 62, y + (26 if k % 2 else 18), 868 if k % 2 == 0 else 896)
        spindle(mesh, "cock_yellow", (x + 56, y, 1008), tip, [(0, 17), (30, 11), (100, 9), (math.dist((x + 56, y, 1008), tip), 12)], 7)
    for y in (first + 250, first + 660):
        spindle(mesh, "shunter_box", (x - 190, y, 690), (x + 130, y, 690), [(0, 110), (70, 120), (90, 150), (130, 150), (150, 105), (215, 100), (230, 84), (300, 60), (320, 20)], finely(12, 24))
        rod(mesh, "shunter_box", (x - 90, y + 60, 690), (x - 90, y + 60, 1060), 20, 7)
        rod(mesh, "dirty_steel", (x - 40, y - 150, 640), (x + 30, y - 40, 600), 12, 6)
    spindle(mesh, "shunter_box", (x - 60, last + 30, 760), (x - 60, first - 30, 760), [(0, 60), (30, 62), (900, 62), (960, 58)], 9)


def underframe(mesh, level):
    """What shows of the inside of the frame between the bogies."""
    for x in (-520, 520):
        mesh.box(SHADOW, (x - 60, x + 60), (-6500, 6500), (1170, SILL_BOTTOM), without=("top",))
    # Casing behind each buffer beam, which takes the shocks.
    for way in SIDES:
        mesh.box(SHADOW, (-760, 760), sorted((way * 6060, way * 6670)), (930, SILL_BOTTOM), without=("top",))
    if level:
        return
    for y in (-1900, 1880):
        mesh.box(FRAME, (-1240, 1240), (y - 70, y + 70), (1130, SILL_BOTTOM), without=("top",))
    for side in SIDES:
        for shift, radius in ((0, 20), (60, 14)):
            rod(mesh, "shunter_box", (side * (980 - shift), -5600, 1150), (side * (980 - shift), 5600, 1150), radius, 6)
        # Plates the bogies rub against.
        for y in (-PIVOT, PIVOT):
            mesh.box(FRAME, across(side, 830, 1110), (y - 210, y + 210), (1010, 1170), without=("top",))


def chassis(level):
    mesh = FacetMesh()
    floor(mesh, level)
    for side in SIDES:
        side_beam(mesh, side, level)
        railing(mesh, side, level)
    tank(mesh, level)
    reservoirs(mesh, level)
    brake_panel(mesh, level)
    underframe(mesh, level)
    return mesh
