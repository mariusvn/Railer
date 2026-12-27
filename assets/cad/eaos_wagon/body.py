"""Body and underframe. Modelled for one side and one end, then turned by 180 degrees for the others.

In this file +X is the side being modelled and +Y its right-hand end seen from outside.
"""

import build123d as bd
from cad import model, paint

from ..shared.steel_shapes import (
    assembly, bar, box, cylinder, finish, half_turn, mirrored, origin_marker, prism, steel, turned,
)  # fmt: skip
from .wagon_dimensions import (
    BUFFER_FACE, BUFFER_HEIGHT, BUFFER_SPACING, CHORD_BOTTOM, CHORD_END, DOOR_CENTRE, DOOR_HALF_WIDTH,
    DOOR_HEIGHTS, DOOR_JAMBS, DRAW_HOOK_HEIGHT, FLOOR_HEIGHT, HALF_LOADING_WIDTH, HALF_WIDTH_OVER_CHORD,
    PIVOT_DISTANCE, RIB_FACE, SHEET_THICKNESS, SIDE_RIBS, SILL_FACE, SILL_HEIGHTS, TOP_HEIGHT, UNDERFRAME_END,
)  # fmt: skip

PAINT = "painted_steel"
YELLOW = "safety_yellow"
GRIMY = "bogie_steel"
SHEET_FACE = HALF_LOADING_WIDTH + SHEET_THICKNESS
SILL_BOTTOM, SILL_TOP = SILL_HEIGHTS
TARPAULIN_RINGS = (208, 321, 400, 484, 575, 709, 811, 941, 1043, 1177, 1268, 1355, 1431, 1545)  # drawing pixels


def around(centre, half_width):
    return (centre - half_width, centre + half_width)


def rusty_inside(sheet, axis):
    paint(sheet, sheet.faces().sort_by(axis)[:1], steel("floor_steel"))
    return sheet


def top_chord():
    heights = (CHORD_BOTTOM, TOP_HEIGHT)
    outer = box("outer", PAINT, around(0, HALF_WIDTH_OVER_CHORD), around(0, CHORD_END), heights)
    top_edges = outer.edges().group_by(bd.Axis.Z)[-1]
    outer = outer.chamfer(55, 63, top_edges)
    # The wall sheets run up inside the chord, so that no gap opens between them in the reduced levels of detail.
    middle_of_sheet = SHEET_THICKNESS / 2
    inner = box(
        "inner", PAINT,
        around(0, HALF_LOADING_WIDTH + middle_of_sheet), around(0, UNDERFRAME_END + middle_of_sheet), heights,
    )  # fmt: skip
    return finish(outer - inner, "top_chord", PAINT)


def side():
    length = (-UNDERFRAME_END, UNDERFRAME_END)
    sheet = box("sheet", PAINT, (HALF_LOADING_WIDTH, SHEET_FACE), length, (FLOOR_HEIGHT - 20, TOP_HEIGHT - 4))
    parts = [
        rusty_inside(sheet, bd.Axis.X),
        box("sill", PAINT, (1330, SILL_FACE), length, SILL_HEIGHTS),
        box("sill_band", PAINT, (SHEET_FACE, SHEET_FACE + 14), length, (SILL_TOP, 1311)),
    ]
    for position in SIDE_RIBS:
        outwards = 1 if position >= 0 else -1
        gusset = [(0, SILL_BOTTOM), (95, SILL_BOTTOM), (95, 1590), (35, 1720), (0, 1720)]
        gusset = [(position + outwards * offset, height) for offset, height in gusset]
        parts.append(box("rib", PAINT, (SHEET_FACE, RIB_FACE), around(position, 40), (SILL_BOTTOM, CHORD_BOTTOM)))
        parts.append(prism("rib_gusset", PAINT, "x", gusset, (SILL_FACE, RIB_FACE - 4)))
    corner = UNDERFRAME_END - 50
    for position in (-corner, *DOOR_JAMBS, corner):
        parts.append(box("post", PAINT, (SHEET_FACE, RIB_FACE), around(position, 50), (SILL_BOTTOM, CHORD_BOTTOM)))
    for pixel in TARPAULIN_RINGS:
        position = (pixel - 876.5) * 9.23
        parts.append(box("tarpaulin_ring", GRIMY, (SILL_FACE, SILL_FACE + 22), around(position, 10), (1095, 1155)))
    for direction in (-1, 1):
        parts += door(direction * DOOR_CENTRE)
        parts += rope_hook(direction * 5645)
        parts.append(bar("side_step", PAINT, [
            (1430, direction * 2312, SILL_BOTTOM), (1430, direction * 2312, 615),
            (1430, direction * 2875, 615), (1430, direction * 2875, SILL_BOTTOM),
        ], 34))  # fmt: skip
    return assembly("side", parts + parking_brake_wheel(-1832) + brake_levers())


def door(centre):
    bottom, top = DOOR_HEIGHTS
    frame_face = SHEET_FACE + 58
    parts = [
        cylinder("lock_bar", GRIMY, "z", (1472, centre, 0), 23, 1130, 3135),
        box("lock_top", GRIMY, (SHEET_FACE, 1505), around(centre, 45), (3070, 3130)),
        box("lock_bottom", GRIMY, (SILL_FACE, 1510), around(centre, 45), (1120, 1190)),
        box("lock_lever", GRIMY, (1490, 1508), (centre, centre + 300), (1345, 1375)),
        box("lock_lever_catch", GRIMY, (frame_face, 1512), around(centre + 230, 22), (1330, 1480)),
    ]
    for direction in (-1, 1):
        def along(start, end):
            return tuple(sorted((centre + direction * start, centre + direction * end)))

        parts += [
            box("door_panel", PAINT, (SHEET_FACE, SHEET_FACE + 30), along(12, DOOR_HALF_WIDTH), DOOR_HEIGHTS),
            box("door_stile", PAINT, (SHEET_FACE, frame_face), along(12, 112), DOOR_HEIGHTS),
            box("door_stile", PAINT, (SHEET_FACE, frame_face), along(DOOR_HALF_WIDTH - 90, DOOR_HALF_WIDTH), DOOR_HEIGHTS),
            box("door_rail", PAINT, (SHEET_FACE, frame_face), along(112, DOOR_HALF_WIDTH - 90), (bottom, bottom + 95)),
            box("door_rail", PAINT, (SHEET_FACE, frame_face), along(112, DOOR_HALF_WIDTH - 90), (top - 95, top)),
        ]
        for height in (1504, 2160, 2806):
            hinge = centre + direction * (DOOR_HALF_WIDTH + 2)
            parts.append(cylinder("hinge", GRIMY, "z", (1478, hinge, 0), 20, height - 60, height + 60))
            parts.append(box("hinge_strap", GRIMY, (frame_face, 1470), along(DOOR_HALF_WIDTH - 110, DOOR_HALF_WIDTH), around(height, 24)))
    return parts


def rope_hook(position):
    outline = mirrored([
        (30, 1085), (30, 945), (58, 935), (70, 975), (100, 975), (98, 910), (60, 872),
    ])  # fmt: skip
    return [
        box("rope_hook_mount", PAINT, (SILL_FACE, 1496), around(position, 60), (1030, 1110)),
        prism("rope_hook", YELLOW, "x", [(position + y, z) for y, z in outline], (1496, 1516)),
    ]


def parking_brake_wheel(position):
    centre = (1490, position, 923)
    ring = [(-11, 170), (-11, 192), (11, 192), (11, 170)]
    parts = [
        turned("brake_wheel_rim", YELLOW, "x", centre, ring),
        cylinder("brake_wheel_hub", YELLOW, "x", centre, 30, -20, 20),
        cylinder("brake_wheel_shaft", GRIMY, "x", centre, 18, -500, -20),
    ]
    for angle in (90, 210, 330):
        spoke = bd.Solid.make_box(12, 24, 160).moved(bd.Location((-6, -12, 15)))
        placed = bd.Location(centre) * bd.Location((0, 0, 0), (angle - 90, 0, 0)) * spoke
        parts.append(finish(placed, "brake_wheel_spoke", YELLOW))
    return parts


def brake_levers():
    frame = [(1420, 1250, SILL_BOTTOM), (1420, 1250, 705), (1420, 2155, 725), (1420, 2155, SILL_BOTTOM)]
    parts = [bar("brake_lever_frame", GRIMY, frame, 26)]
    for position in (1330, 1735, 2040):
        parts.append(box("brake_lever_plate", GRIMY, (1435, 1445), around(position, 55), (650, 770)))
        parts.append(box("brake_lever", YELLOW, (1447, 1460), around(position, 12), (640, 800)))
    return parts


def end():
    face = UNDERFRAME_END
    outside = face + SHEET_THICKNESS
    beam = [(outside, 2175), (6495, 2140), (6495, 2065), (outside, 2040)]
    sheet = box("sheet", PAINT, (-SHEET_FACE, SHEET_FACE), (face, outside), (FLOOR_HEIGHT - 20, TOP_HEIGHT - 4))
    parts = [
        rusty_inside(sheet, bd.Axis.Y),
        box("headstock", PAINT, (-1395, 1395), (face - 90, face), (880, FLOOR_HEIGHT - 5)),
        prism("beam", PAINT, "x", beam, (-1296, 1296)),
        box("shelf_step", PAINT, (-406, 406), (outside, 6535), (1890, 1902)),
        box("shelf_step_lip", PAINT, (-406, 406), (6525, 6535), (1865, 1902)),
    ]
    for side_sign in (-1, 1):
        def across(start, end):
            return tuple(sorted((side_sign * start, side_sign * end)))

        parts += [
            box("corner_post", PAINT, across(1296, 1395), (outside, 6500), (1030, CHORD_BOTTOM)),
            box("post", PAINT, across(406, 555), (outside, 6540), (955, CHORD_BOTTOM)),
            box("foot_step", PAINT, across(620, 873), (outside, 6500), (1470, 1480)),
            box("foot_step_lip", PAINT, across(620, 873), (6490, 6500), (1440, 1480)),
            box("lamp_bracket", PAINT, across(1070, 1130), (outside, 6440), (1440, 1510)),
            grab_rail(side_sign * 880, 2395, 2617),
            bar("coupler_handle", YELLOW, [
                (side_sign * 545, 6390, 865), (side_sign * 575, 6510, 780),
                (side_sign * 920, 6510, 780), (side_sign * 950, 6390, 865),
            ], 26),
            brake_hose(side_sign),
        ]  # fmt: skip
        parts += buffer(side_sign * BUFFER_SPACING / 2)
    parts += [
        grab_rail(0, 2796, 3016),
        bar("corner_handrail", YELLOW, [
            (1335, 6495, 2261), (1335, 6690, 2261), (1335, 6690, 1661), (1335, 6495, 1661),
        ], 32),
        prism("corner_step_hanger", PAINT, "x", [
            (6330, 1000), (6400, 1000), (6440, 800), (6500, 615), (6480, 600), (6420, 780),
        ], (1240, 1300)),
        box("corner_step", GRIMY, (1110, 1440), (6470, 6750), (596, 621)),
    ]  # fmt: skip
    return assembly("end", parts + draw_gear())


def grab_rail(centre, bottom, top):
    left, right = centre - 250, centre + 250
    return bar("grab_rail", YELLOW, [
        (left, 6403, bottom), (left, 6485, bottom), (left, 6485, top),
        (right, 6485, top), (right, 6485, bottom), (right, 6403, bottom),
    ], 24)  # fmt: skip


def brake_hose(side_sign):
    route = [(330, 6390, 930), (335, 6500, 905), (330, 6570, 800), (290, 6590, 680), (230, 6580, 590)]
    return bar("brake_hose", GRIMY, [(side_sign * x, y, z) for x, y, z in route], 42)


def buffer(x):
    head_thickness = 38
    centre = (x, UNDERFRAME_END, BUFFER_HEIGHT)
    casing = [(0, 0), (0, 118), (330, 118), (330, 128), (375, 128), (375, 94), (590, 94), (590, 0)]
    plane = bd.Plane(origin=(x, BUFFER_FACE, BUFFER_HEIGHT), x_dir=(1, 0, 0), z_dir=(0, -1, 0))
    head = finish(bd.extrude(plane * bd.RectangleRounded(450, 340, 70), head_thickness).solid(), "buffer_head", GRIMY)
    paint(head, head.faces().sort_by(bd.Axis.Y)[-1:], steel("bare_steel"))
    base = box("buffer_base", GRIMY, around(x, 170), (UNDERFRAME_END, UNDERFRAME_END + 25), around(BUFFER_HEIGHT, 150))
    return [base, turned("buffer_casing", GRIMY, "y", centre, casing), head]


def draw_gear():
    hook = [
        (6400, 1000), (6555, 985), (6635, 1008), (6655, 1060), (6640, 1112), (6602, 1125),
        (6590, 1085), (6555, 1062), (6528, 1078), (6520, 1108), (6400, 1085),
    ]  # fmt: skip
    pin = (0, 6500, DRAW_HOOK_HEIGHT)
    parts = [
        box("draw_gear_plate", GRIMY, (-298, 298), (6400, 6425), (905, 1205)),
        box("draw_gear_guide", GRIMY, (-85, 85), (6425, 6460), (960, 1125)),
        prism("draw_hook", GRIMY, "x", hook, (-32, 32)),
        cylinder("coupling_pin", GRIMY, "x", pin, 24, -75, 75),
        cylinder("coupling_trunnion", GRIMY, "x", (0, 6500, 868), 30, -80, 80),
        cylinder("coupling_screw", GRIMY, "z", (0, 6500, 0), 24, 690, 868),
        cylinder("coupling_nut", GRIMY, "x", (0, 6500, 700), 30, -80, 80),
        bar("coupling_shackle", GRIMY, [(-62, 6500, 700), (-50, 6500, 560), (50, 6500, 560), (62, 6500, 700)], 34),
    ]
    for x_range in ((-72, -52), (52, 72)):
        parts.append(box("coupling_link", GRIMY, x_range, (6478, 6522), (850, 1060)))
    return parts


def underframe():
    under_floor = FLOOR_HEIGHT - 5
    member = mirrored([(1330, under_floor), (1330, SILL_BOTTOM + 3), (305, 955)])
    parts = [
        box("floor", "floor_steel", (-SHEET_FACE, SHEET_FACE), (-UNDERFRAME_END, UNDERFRAME_END), (under_floor, FLOOR_HEIGHT)),
        cylinder("air_reservoir", GRIMY, "y", (560, 0, 815), 190, 250, 1150),
        cylinder("brake_cylinder", GRIMY, "y", (-560, 0, 800), 205, -650, -150),
        cylinder("brake_cylinder_rod", GRIMY, "y", (-560, 0, 800), 28, -1000, -650),
        cylinder("brake_pull_rod", GRIMY, "y", (0, 0, 800), 22, -3000, 3000),
        box("brake_lever_beam", GRIMY, (-620, 60), (-1030, -990), (785, 815)),
    ]
    for position in (-5460, -3105, -2230, -1090, 0, 1090, 2230, 3105, 5460):
        parts.append(prism("cross_member", PAINT, "y", member, around(position, 30)))
    for side_sign in (-1, 1):
        parts.append(box("centre_sill_web", PAINT, around(side_sign * 256, 8), (-6310, 6310), (892, under_floor)))
        parts.append(box("centre_sill_flange", PAINT, around(side_sign * 256, 58), (-6310, 6310), (878, 892)))
        parts.append(box("stringer", PAINT, around(side_sign * 840, 30), (-4240, 4240), (1030, under_floor)))
        pivot = side_sign * PIVOT_DISTANCE / 2
        parts.append(box("bolster", PAINT, (-1330, 1330), around(pivot, 260), (945, under_floor)))
        parts.append(cylinder("centre_plate", GRIMY, "z", (0, pivot, 0), 155, 898, 945))
        for bearer in (-846, 846):
            parts.append(box("side_bearer_plate", GRIMY, around(bearer, 75), around(pivot, 150), (924, 945)))
    return assembly("underframe", parts)


@model
def body():
    side_part, end_part = side(), end()
    return assembly("body", [
        origin_marker(), underframe(), top_chord(),
        side_part, half_turn("side_opposite", side_part),
        end_part, half_turn("end_opposite", end_part),
    ])  # fmt: skip


if __name__ == "__main__":
    body()
