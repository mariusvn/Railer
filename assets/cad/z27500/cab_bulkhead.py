"""Rear wall of the cab: door to the passengers, cupboards, extinguisher, folding ladder. No photo of it was found."""

import math

from ..shared.facets import FacetMesh
from .body_shape import half_width
from .cab_frame import BULKHEAD, CEILING, DESK_HEIGHT, FLOOR, PANELS
from .cab_shapes import at_height, body, collar, curve, disc, frame, louvres, on_panel, pane, plate, rounded, screw, socket_screw

LINING = 70
CUPBOARD_DEPTH = 355
# Heights are those of the desk frame, like v on the panel of the bulkhead.
DOOR_TOP = FLOOR + 1930


def wall_x(z):
    return half_width(z + DESK_HEIGHT) - LINING


def lining():
    """The wall itself, to the lining of the sides."""
    heights = [FLOOR, -500, -100, 0, 200, 420, 660, 930, 1015, CEILING]
    points = [(wall_x(z), z) for z in heights]
    return points + [(-x, z) for x, z in reversed(points)]


def door():
    mesh = FacetMesh()
    middle, height = (FLOOR + DOOR_TOP) / 2, DOOR_TOP - FLOOR
    rings = [(822, height + 74, 0), (822, height + 74, 26), (816, height + 68, 31), (738, height + 8, 31), (730, height, 27), (730, height, 6)]
    frame(mesh, "cab_ceiling_paint", rings, 6, 4, 0, middle + 14)
    pane(mesh, 730, height, 6, 0, middle + 14, "joint_shadow")
    plate(mesh, "cab_door_paint", 714, height - 12, 5, 6, 42, 0, middle + 8)
    # Window with its rubber.
    v = (FLOOR + 1080 + DOOR_TOP - 160) / 2
    tall = DOOR_TOP - 160 - (FLOOR + 1080)
    frame(mesh, "rubber_seal", [(462, tall + 42, 42), (462, tall + 42, 46), (456, tall + 36, 49), (436, tall + 16, 49), (424, tall + 4, 45), (420, tall, 43)], 44, 7, 0, v)
    mesh.polygon("screen_off", at_height(rounded(420, tall, 24, 7, 0, v), 43))
    # Lock plate, lever and cylinder.
    plate(mesh, "brushed_steel", 52, 210, 8, 42, 46, -306, FLOOR + 980)
    for k in (-92, 92):
        socket_screw(mesh, -306, FLOOR + 980 + k, 46, 4, "screw_steel")
    collar(mesh, "brushed_steel", -306, FLOOR + 1010, [(46, 17), (52, 17), (54, 15), (54, 10), (78, 10)], 28)
    lever = [(-306, FLOOR + 1010, 74), (-300, FLOOR + 1010, 84), (-288, FLOOR + 1010, 88), (-190, FLOOR + 1010, 88), (-182, FLOOR + 1010, 82)]
    mesh.bar("brushed_steel", lever, 19, 16)
    collar(mesh, "brass", -306, FLOOR + 930, [(46, 13), (50, 13), (51, 12)], 24)
    disc(mesh, "brass", -306, FLOOR + 930, 51, 12, 24)
    mesh.box("joint_shadow", (-307.2, -304.8), (FLOOR + 924, FLOOR + 936), (51, 51.2), without=("bottom",))
    # Hinges, kick plate, outlet of the air.
    for z in (FLOOR + 220, FLOOR + 960, DOOR_TOP - 220):
        mesh.turned("brushed_steel", "y", (362, 0, 40), [(z - 55, 0), (z - 55, 9), (z - 18.4, 9), (z - 18.4, 7), (z - 17.6, 7), (z - 17.6, 9), (z + 55, 9), (z + 55, 0)], 16)
    plate(mesh, "brushed_steel", 660, 190, 4, 42, 43.6, 0, FLOOR + 116)
    for u in (-310, -105, 105, 310):
        for k in (-80, 80):
            screw(mesh, u, FLOOR + 116 + k, 43.6, 3.6)
    frame(mesh, "cab_door_paint", [(420, 172, 42), (420, 172, 48), (416, 168, 50), (396, 148, 50), (394, 146, 43)], 6, 4, 0, FLOOR + 350)
    louvres(mesh, "cab_door_paint", 394, 146, 8, 48, 0, FLOOR + 350, 5)
    # Door closer.
    plate(mesh, "moulded_plastic", 230, 56, 6, 42, 88, 200, DOOR_TOP - 60)
    mesh.bar("brushed_steel", [(140, DOOR_TOP - 24, 92), (-40, DOOR_TOP + 6, 92), (-60, DOOR_TOP + 40, 60)], 13, 10)
    return mesh


def tall_cupboard(level):
    """On the left, for the electric equipment: two doors with latches."""
    mesh = FacetMesh()
    side = [(wall_x(z), z) for z in (FLOOR, -500, -100, 200, 420, 640)]
    mesh.prism("cupboard_paint", "z", [(560, FLOOR), *side, (560, 640)], (1, CUPBOARD_DEPTH))
    if level:
        return mesh
    top, bottom = 616, FLOOR + 74
    middle, height = (top + bottom) / 2, top - bottom
    for u, width, latch in ((742, 344, 1), (1086, 326, -1)):
        frame(mesh, "joint_shadow", [(width + 8, height + 8, CUPBOARD_DEPTH + 0.5), (width, height, CUPBOARD_DEPTH + 0.5)], 8, 4, u, middle)
        plate(mesh, "cupboard_paint", width, height, 6, CUPBOARD_DEPTH + 0.5, CUPBOARD_DEPTH + 14, u, middle)
        face = CUPBOARD_DEPTH + 14
        x = u + latch * (width / 2 - 36)
        frame(mesh, "satin_plastic", [(46, 150, face), (46, 150, face + 4), (44, 148, face + 6), (35, 138, face + 6), (32, 135, face - 6)], 8, 5, x, -100)
        pane(mesh, 32, 135, face - 5, x, -100, "joint_shadow")
        sections = [((x, -100 + a, face + 4), (13, 0, 0), (0, 0, b)) for a, b in ((-44, 2), (-42, 5), (-10, 7), (24, 7), (46, 4), (49, 2))]
        body(mesh, "satin_plastic", sections, 16, 0.6)
        louvres(mesh, "cupboard_paint", width - 130, 100, 8, face + 0.4, u, FLOOR + 210, 7)
        louvres(mesh, "cupboard_paint", width - 130, 100, 8, face + 0.4, u, 520, 7)
        for v in (bottom + 120, top - 120):
            hinge_x = u - latch * (width / 2 + 3)
            mesh.turned("brushed_steel", "y", (hinge_x, 0, face - 3), [(v - 40, 0), (v - 40, 6), (v + 40, 6), (v + 40, 0)], 14)
    # Rail on top, against falling objects.
    rail = [(584, 640, CUPBOARD_DEPTH - 20), (584, 668, CUPBOARD_DEPTH - 20), (1200, 668, CUPBOARD_DEPTH - 20), (1200, 640, CUPBOARD_DEPTH - 20)]
    mesh.bar("brushed_steel", rail, 12, 12)
    return mesh


def extinguisher():
    mesh = FacetMesh()
    u, w, foot = -700, 95, FLOOR + 110
    bottle = [(0, 0), (0, 58), (8, 68), (22, 75), (380, 75), (408, 71), (430, 60), (446, 44), (454, 28), (458, 22), (476, 22), (476, 0)]
    mesh.turned("extinguisher_paint", "y", (u, 0, w), [(foot + a, b) for a, b in bottle], 40)
    mesh.turned("joint_shadow", "y", (u, 0, w), [(foot - 6, 0), (foot - 6, 71), (foot + 8, 71), (foot + 8, 0)], 32)
    # Valve, grips, pin, pressure gauge and hose.
    mesh.turned("brass", "y", (u, 0, w), [(foot + 476, 0), (foot + 476, 19), (foot + 500, 17), (foot + 500, 0)], 20)
    body(mesh, "satin_plastic", [((u + a, foot + 512 + b, w), (0, 8, 0), (0, 0, 13)) for a, b in ((-20, 0), (0, 2), (50, 4), (92, -2))], 14, 0.6)
    body(mesh, "satin_plastic", [((u + a, foot + 536 + b, w), (0, 5, 0), (0, 0, 12)) for a, b in ((-20, -6), (0, 0), (50, 8), (96, 14))], 14, 0.6)
    collar(mesh, "brushed_steel", u, foot + 492, [(w + 16, 15), (w + 27, 15), (w + 29, 13)], 24)
    disc(mesh, "label_plate", u, foot + 492, w + 28, 13, 24)
    mesh.bar("button_yellow", [(u - 12, foot + 524, w + 12), (u - 30, foot + 530, w + 24), (u - 36, foot + 520, w + 26)], 3, 6)
    hose = curve([(u - 18, foot + 494, w), (u - 60, foot + 498, w + 4), (u - 92, foot + 450, w + 8), (u - 90, foot + 330, w + 10), (u - 84, foot + 210, w + 10)], 7)
    mesh.bar("cable_sheath", hose, 17, 12)
    mesh.turned("satin_plastic", "y", (u - 84, 0, w + 10), [(foot + 214, 0), (foot + 214, 11), (foot + 150, 17), (foot + 146, 15), (foot + 146, 0)], 20)
    # Bracket: a plate on the wall and two straps with their buckles.
    plate(mesh, "black_steel", 90, 420, 8, 0, 5, u, foot + 220)
    for v in (foot + 90, foot + 330):
        strap = [(u + 77 * math.cos(a), w + 77 * math.sin(a)) for a in (math.radians(200 - 220 * k / 24) for k in range(25))]
        for (x0, w0), (x1, w1) in zip(strap, strap[1:]):
            mesh.polygon("brushed_steel", [(x1, v, w1), (x1, v + 26, w1), (x0, v + 26, w0), (x0, v, w0)][::-1])
        mesh.box("brushed_steel", (u - 80, u - 72), (v, v + 26), (0, w - 20), without=("rear",))
        mesh.box("brushed_steel", (u + 72, u + 80), (v, v + 26), (0, w - 20), without=("rear",))
        plate(mesh, "brushed_steel", 34, 20, 2, w + 76, w + 82, u, v + 13)
    return mesh


def ladder():
    """Folding ladder of the photos, red, held against the wall by a black belt."""
    mesh = FacetMesh()
    low, high = FLOOR + 60, FLOOR + 1500
    for x in (-1000, -880):
        for w in (30, 58):
            rail = [(x - 13, w - 11), (x + 13, w - 11), (x + 13, w + 11), (x - 13, w + 11)]
            mesh.closed("ladder_paint", box_faces([(a, low, b) for a, b in rail], [(a, high, b) for a, b in rail]))
        for v in (low, high):
            mesh.box("rubber_seal", (x - 15, x + 15), (v - 10, v + 10), (15, 73))
    for index in range(6):
        v = FLOOR + 190 + index * 230
        for w in (30, 58):
            mesh.bar("ladder_paint", [(-990, v, w), (-890, v, w)], 22, 14)
    for v in (FLOOR + 420, FLOOR + 1120):
        mesh.box("cable_sheath", (-1026, -854), (v, v + 38), (70, 73.5))
        for x in (-1026, -854):
            mesh.box("cable_sheath", (x - 1.8, x + 1.8), (v, v + 38), (0, 73.5))
        plate(mesh, "brushed_steel", 46, 50, 5, 73.5, 80, -940, v + 19)
        for x in (-1046, -834):
            plate(mesh, "black_steel", 38, 46, 5, 0, 5, x, v + 19)
            screw(mesh, x, v + 19, 5, 5)
    return mesh


def box_faces(low, high):
    """Faces of a bar between two outlines, for FacetMesh.closed."""
    count = len(low)
    return [low[::-1], high, *([low[k], low[(k + 1) % count], high[(k + 1) % count], high[k]] for k in range(count))]


def wall_fittings():
    """Coat hooks, handrail, thermostat, handset of the interphone, cables and joints of the wall."""
    mesh = FacetMesh()
    for u in (-560, -500):
        plate(mesh, "brushed_steel", 30, 62, 8, 0, 4, u, 560)
        for k in (-22, 22):
            screw(mesh, u, 560 + k, 4, 3.4)
        hook = curve([(u, 556, 4), (u, 550, 30), (u, 556, 52), (u, 580, 62)], 5)
        mesh.bar("brushed_steel", hook, 9, 12)
        body(mesh, "satin_plastic", [((u, 580 + a, 62 + a * 0.2), (b, 0, 0), (0, 0, b)) for a, b in ((0, 4), (3, 8), (8, 9.4), (13, 8), (16, 4))], 14)
    rail = [(470, -240, 0), (470, -240, 46), (470, -226, 60), (470, 326, 60), (470, 340, 46), (470, 340, 0)]
    mesh.bar("window_frame_paint", rail, 27, 16)
    for v in (-240, 340):
        collar(mesh, "window_frame_paint", 470, v, [(0, 30), (7, 30), (9, 28), (9, 14)], 24)
    # Thermostat and switch of the ceiling light.
    frame(mesh, "switch_plastic", [(84, 84, 0), (84, 84, 18), (80, 80, 22)], 7, 4, -490, 200)
    mesh.polygon("switch_plastic", at_height(rounded(80, 80, 5, 4, -490, 200), 22))
    collar(mesh, "satin_plastic", -490, 200, [(22, 22), (30, 21), (32, 19)], 36)
    disc(mesh, "satin_plastic", -490, 200, 32, 19, 36)
    mesh.box("needle_white", (-491, -489), (206, 217), (32, 32.3), without=("bottom",))
    for k in range(9):
        a = math.radians(-120 + k * 30)
        disc(mesh, "joint_shadow", -490 + 30 * math.sin(a), 200 + 30 * math.cos(a), 22.2, 1.4, 8)
    # Two conduits with their collars, up to a box.
    for u, diameter, material in ((-1130, 22, "pipe_steel"), (-1095, 16, "cable_sheath")):
        mesh.bar(material, [(u, FLOOR + 10, 22), (u, 700, 22)], diameter, 14)
    for v in (-760, -400, -40, 320, 640):
        plate(mesh, "brushed_steel", 96, 18, 3, 0, 3, -1112, v)
        mesh.box("brushed_steel", (-1146, -1084), (v - 9, v + 9), (33, 36))
        for u in (-1146, -1084):
            mesh.box("brushed_steel", (u - 1.5, u + 1.5), (v - 9, v + 9), (3, 36))
    plate(mesh, "switch_plastic", 150, 190, 10, 0, 74, -1100, 760)
    for u in (-1160, -1040):
        for v in (680, 840):
            socket_screw(mesh, u, v, 74, 4.6, "screw_steel")
    # Joints of the lining.
    for u in (-600, 520):
        mesh.polygon("joint_shadow", [(u - 1.5, FLOOR + 68, 0.35), (u + 1.5, FLOOR + 68, 0.35), (u + 1.5, 1060, 0.35), (u - 1.5, 1060, 0.35)])
        for v in range(-700, 1000, 280):
            screw(mesh, u + 18, v, 0, 4.2)
    return mesh


def bulkhead(level):
    mesh = FacetMesh()
    mesh.polygon("cab_lining_paint", [(x, z, 0) for x, z in lining()])
    mesh.add(tall_cupboard(level))
    if level:
        mesh.box("cab_door_paint", (-400, 400), (FLOOR, DOOR_TOP + 50), (0, 42), without=("bottom", "front"))
        mesh.box("screen_off", (-210, 210), (FLOOR + 1080, DOOR_TOP - 160), (42, 44), without=("bottom",))
    else:
        for part in (door, extinguisher, ladder, wall_fittings):
            mesh.add(part())
    return on_panel("bulkhead", mesh)


assert PANELS["bulkhead"].u == (1, 0, 0) and PANELS["bulkhead"].origin == (0, BULKHEAD, 0)
