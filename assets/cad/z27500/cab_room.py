"""Everything around the desk: linings, windscreen frame, ceiling, overhead panels, walls, floor and sun blinds.

The bulkhead is in cab_bulkhead.py, the seat in cab_seat.py.
"""

import math

from ..shared.facets import FacetMesh
from .body_shape import front_panel, half_width
from .cab_bulkhead import bulkhead
from .cab_desk import OUTER_FOOT, OUTER_HEAD
from .cab_dials import MOVING_ISOLATING_SWITCHES, NAMED_BREAKER_ROW, NAMED_BREAKERS, breaker_places, isolating_switch_places
from .cab_frame import BULKHEAD, CEILING, DESK_FOOT, DESK_HEIGHT, FLOOR, OUTER_JOINT, OVERHEAD_EDGE, PANELS, Panel, cross, subtract
from .cab_letters import letters
from .cab_seat import seat
from .cab_shapes import (
    at_height, breaker_collar, collar, curve, disc, facing, fixed_button, flat_normal, frame, knob, louvres, on_panel, pane, panel_plate, plate, prints,
    round_corners, rounded, screw, slab, socket_screw, square_frame, tilted,
)  # fmt: skip
from .train_dimensions import CAB_WINDOW
from .walls import edges, inside, wall

LINING = 70
GLASS_EDGE = 690
# Heights of the glass between its joints, above the rail.
GLASS_HEIGHTS = (2404, 3330)
WINDOW = (CAB_WINDOW[0] - DESK_FOOT, CAB_WINDOW[1] - DESK_FOOT, CAB_WINDOW[2] - DESK_HEIGHT, CAB_WINDOW[3] - DESK_HEIGHT)
# Frame around the side window: how far it goes past the opening, at the lining and near the skin.
FRAME_WIDTH, FRAME_INSET = 28, 6
# Left overhead panel, in its own axes: its lower inner corner, and its outer edge from the outer panel to the
# ceiling. The lower edge hides the top of the outer panel: no daylight between them.
OVERHEAD_INNER_FOOT = (23.8, -21)
OVERHEAD_OUTER_EDGE = ((-656.7, 7), (-498, 629))
# Screens of the outside cameras, in a box turned on the left overhead panel: the place and angle of the box.
CAMERA_BOX = (-215, 26, -4)


def wall_x(z, depth=LINING):
    """Half width of the cab behind the lining, at a height of the desk frame."""
    return half_width(z + DESK_HEIGHT) - depth


def overhead_outer(z):
    """Point of the outer edge of the overhead panel at a height."""
    low, high = (PANELS["overhead_left"].place(*corner) for corner in OVERHEAD_OUTER_EDGE)
    return between(low, high, (z - low[2]) / (high[2] - low[2]))


OVERHEAD_FOOT_HEIGHT = PANELS["overhead_left"].place(*OVERHEAD_OUTER_EDGE[0])[2]


def between(a, b, share):
    return tuple(p + (q - p) * share for p, q in zip(a, b))


def both_sides(half):
    return FacetMesh().add(half).add(half.mirrored())


def on(panel, mesh):
    return mesh.mapped(lambda point: panel.place(*point))


def windscreen_edge(share):
    """Edge of the glass and front edge of the lining on the left, from the foot (0) to the head (1).

    The lining is straight, as on the photos. The exterior glass bulges in front of it: the black joint
    between them is wider at mid-height than the real one.
    """
    x, s, z = front_panel(GLASS_HEIGHTS[0] + (GLASS_HEIGHTS[1] - GLASS_HEIGHTS[0]) * share, GLASS_EDGE)
    s, z = s - DESK_FOOT, z - DESK_HEIGHT
    foot, head = (674, -1236, 3), (674, -439, 926)
    # A little behind the glass of the car, so that no two faces touch.
    return (x, s + 6, z - 6), between(foot, head, share)


def ceiling_edge():
    """Left edge of the sloping part of the ceiling, from the windscreen to the overhead panel."""
    return [windscreen_edge(1)[1], (697, -300, 985), (684, -60, 1062), OVERHEAD_EDGE[1]]


def windscreen_frame(level):
    """Left half: black joint, flat lining between the glass and the overhead panel, ledge under the glass."""
    mesh = FacetMesh()
    shares = (0, 0.25, 1) if level else [k / 24 for k in range(25)]
    steps = len(shares) - 1
    glass, front, rear = [], [], []
    for share in shares:
        edge, joint = windscreen_edge(share)
        glass.append(edge)
        front.append(joint)
        low, high = ((693, -150, 330), OVERHEAD_EDGE[0]) if share <= 0.25 else OVERHEAD_EDGE
        rear.append(between(low, high, share / 0.25 if share <= 0.25 else (share - 0.25) / 0.75))
    seal = [between(a, b, 0.018) for a, b in zip(front, rear)]
    trim = [between(a, b, 0.09) for a, b in zip(front, rear)]
    raised = [(x - 9, s, z) for x, s, z in trim]
    lifted = [(x - 9, s, z) for x, s, z in seal]
    columns = [("rubber_seal", glass, front), ("rubber_seal", front, seal)]
    if level:
        columns += [("cab_lining_paint", seal, rear)]
    else:
        columns += [("cab_lining_paint", seal, lifted), ("cab_lining_paint", lifted, raised), ("cab_lining_paint", raised, trim), ("cab_lining_paint", trim, rear)]
    for index, (material, outer, towards) in enumerate(columns):
        for k in range(steps):
            # The third and fifth columns are the sides of the raised strip.
            place = (0, 3000 if index == 4 else -4000 if index == 2 and not level else towards[k][1], towards[k][2])
            facing(mesh, material, [outer[k], towards[k], towards[k + 1], outer[k + 1]], place)
    facing(mesh, "cab_lining_paint", ceiling_edge(), (0, -100, 900))
    # Ledge below the glass.
    foot, edge = front[0], glass[0]
    middle = (0, front_panel(GLASS_HEIGHTS[0], 0)[1] - DESK_FOOT + 6, edge[2])
    facing(mesh, "cab_lining_paint", [foot, (0, foot[1], foot[2]), middle, edge], (0, 0, 600))
    # Upper joint, up to the glass.
    head, top = front[-1], glass[-1]
    crown = (0, front_panel(GLASS_HEIGHTS[1], 0)[1] - DESK_FOOT + 6, top[2])
    facing(mesh, "rubber_seal", [head, (0, head[1], head[2]), crown, top], (0, 0, 500))
    if level:
        return mesh
    # Rounded lip of the seal.
    mesh.bar("rubber_seal", [(x - 2, s, z) for x, s, z in front], 15, 10)
    mesh.bar("rubber_seal", [head, (0, *head[1:])], 15, 10)
    mesh.bar("rubber_seal", [(foot[0] + 20, foot[1], foot[2] - 1), (0, foot[1], foot[2] - 1)], 13, 10)
    mesh.bar("rubber_seal", [(edge[0], edge[1] + 9, edge[2] + 3), (0, middle[1] + 9, middle[2] + 3)], 13, 10)
    for share in (0.12, 0.5, 0.88):
        index = round(share * steps)
        studs = FacetMesh()
        socket_screw(studs, 0, 0, 1.2, 4.4, "screw_steel")
        normal = flat_normal([trim[index], rear[index], trim[index - 1]])
        normal = normal if normal[0] < 0 else tuple(-value for value in normal)
        mesh.add(on(Panel(between(trim[index], rear[index], 0.12), normal), studs))
    return mesh


def demister():
    """Perforated outlet of the warm air below the glass, in three parts."""
    foot, edge = windscreen_edge(0)[1], windscreen_edge(0)[0]
    slope = Panel(between((0, *foot[1:]), (0, *edge[1:]), 0.56), cross((-1, 0, 0), subtract((0, *edge[1:]), (0, *foot[1:]))), (0, -1, 0))
    if slope.w[2] < 0:
        slope = Panel(slope.origin, tuple(-value for value in slope.w), (0, -1, 0))
    mesh = FacetMesh()
    height = math.dist(foot[1:], edge[1:]) * 0.42
    plate(mesh, "perforated_steel", 1150, height, 3, 0.4, 2.4)
    for zone in (-385, 0, 385):
        rows = 5
        for row in range(rows):
            for column in range(30):
                u = zone - 150 + column * 10 + row % 2 * 5
                disc(mesh, "joint_shadow", u, (row - (rows - 1) / 2) * height / (rows + 1), 2.55, 3.1, 6)
        for side in (-1, 1):
            screw(mesh, zone + side * 172, height * 0.24, 2.4, 3.2)
    return on(slope, mesh)


CEILING_PANEL = Panel((0, 900, CEILING), (0, 0, -1), (0, -1, 0))


def groove(mesh, u0, v0, u1, v1, width=3, w=0.35):
    """Joint between two sheets, drawn as a dark line. Upright or level."""
    along_u = abs(u1 - u0) > abs(v1 - v0)
    dx, dy = (0, width / 2) if along_u else (width / 2, 0)
    (u0, u1), (v0, v1) = sorted((u0, u1)), sorted((v0, v1))
    mesh.polygon("joint_shadow", [(u0 - dx, v0 - dy, w), (u1 + dx, v0 - dy, w), (u1 + dx, v1 + dy, w), (u0 - dx, v1 + dy, w)])


def ceiling(level):
    """Left half: rises from the windscreen, then flat and as wide as the car."""
    mesh = FacetMesh()
    front = ceiling_edge()
    for (x0, s0, z0), (x1, s1, z1) in zip(front, front[1:]):
        facing(mesh, "cab_ceiling_paint", [(0, s0, z0), (x0, s0, z0), (x1, s1, z1), (0, s1, z1)], (0, 600, 300))
    wide = wall_x(CEILING)
    corner = overhead_outer(CEILING)
    points = [(0, 182, CEILING), OVERHEAD_EDGE[1], corner, (wide, corner[1], CEILING), (wide, BULKHEAD, CEILING), (0, BULKHEAD, CEILING)]
    mesh.polygon("cab_ceiling_paint", points[::-1])
    if level:
        return mesh
    fittings = FacetMesh()
    # Light: a frame, a ribbed diffuser.
    frame(fittings, "cab_ceiling_paint", [(196, 640, 0), (196, 640, 14), (190, 634, 18), (168, 612, 18), (164, 608, 9)], 14, 5, 430, 30)
    pane(fittings, 164, 608, 9, 430, 30, "light_diffuser")
    for index in range(12):
        fittings.prism("light_diffuser", "y", [(430 - 78 + index * 13, 9), (430 - 65.5 + index * 13, 9), (430 - 71.8 + index * 13, 13)], (-272, 332))
    for u in (430 - 90, 430 + 90):
        for v in (-272, 332):
            socket_screw(fittings, u, v, 17, 3.6, "screw_steel")
    # Joints of the sheets, with their screws.
    groove(fittings, 262, -745, 262, 700)
    groove(fittings, 262, 420, wide, 420)
    groove(fittings, 262, -360, wide, -360)
    for v in range(-680, 700, 230):
        screw(fittings, 276, v, 0, 4.2)
    mesh.add(on(CEILING_PANEL, fittings))
    return mesh


def ceiling_fittings():
    """Air outlet, loudspeaker, trap and reading lamp, in the middle."""
    mesh = FacetMesh()
    frame(mesh, "cab_ceiling_paint", [(330, 300, 0), (330, 300, 8), (326, 296, 11), (300, 270, 11), (298, 268, 0.6)], 10, 4, 0, 60)
    louvres(mesh, "cab_ceiling_paint", 298, 268, 12, 10, 0, 60, 9)
    for u in (-157, 157):
        for v in (-82, 202):
            screw(mesh, u, v, 11, 3.6)
    # Loudspeaker.
    collar(mesh, "satin_plastic", 0, -240, [(0, 72), (6, 72), (10, 68), (10, 62), (7, 60)], 44)
    disc(mesh, "satin_plastic", 0, -240, 7, 60, 44)
    for ring in range(1, 6):
        count = ring * 7
        for k in range(count):
            angle = math.tau * k / count
            disc(mesh, "joint_shadow", ring * 10.4 * math.cos(angle), -240 + ring * 10.4 * math.sin(angle), 7.2, 2.6, 6)
    # Trap with its two locks.
    plate(mesh, "cab_ceiling_paint", 440, 330, 12, 0.6, 6, 0, -510)
    frame(mesh, "joint_shadow", [(448, 338, 0.5), (440, 330, 0.5)], 14, 4, 0, -510)
    for u in (-190, 190):
        collar(mesh, "brushed_steel", u, -510, [(6, 13), (8, 13), (9, 12)], 24)
        disc(mesh, "brushed_steel", u, -510, 9, 12, 24)
        mesh.box("joint_shadow", (u - 7, u + 7), (-511.4, -508.6), (9, 9.2), without=("bottom",))
    # Reading lamp: a ball in a ring, turned towards the desk.
    u, v = -150, 560
    collar(mesh, "satin_plastic", u, v, [(0, 52), (6, 52), (10, 48), (10, 40), (4, 37)], 40)
    aim = (0, 0.42, 0.9)
    stations = [(-12, 36), (6, 36), (20, 33), (30, 28), (34, 26), (34, 23), (28, 22)]
    rings = [[(u + r * math.cos(a), v + aim[1] * w + r * math.sin(a) * aim[2], aim[2] * w - r * math.sin(a) * aim[1]) for a in (math.tau * k / 32 for k in range(32))] for w, r in stations]
    for low, high in zip(rings, rings[1:]):
        for k in range(32):
            mesh.patch("satin_plastic", [low[k], low[(k + 1) % 32], high[(k + 1) % 32], high[k]])
    mesh.polygon("light_diffuser", rings[-1])
    return on(CEILING_PANEL, mesh)


def overhead_outline(level):
    """Left overhead panel, in its own axes, with its round lower corners. Counter-clockwise."""
    outline = [OVERHEAD_INNER_FOOT, PANELS["overhead_left"].onto(OVERHEAD_EDGE[1]), *OVERHEAD_OUTER_EDGE[::-1]]
    return outline if level else round_corners(outline, {0: 13, 3: 6})


def camera_screens(level):
    """Screens of the outside cameras, one above the other in a box."""
    mesh = FacetMesh()
    if level:
        mesh.box("satin_plastic", (-290, 0), (0, 500), (0, 16), without=("bottom",))
    else:
        plate(mesh, "satin_plastic", 290, 500, 6, 0, 16, -145, 250)
    for v in (126, 380):
        if level:
            square_frame(mesh, -166, v, 262, 208, 220, 165, 30, 20, level=1)
        else:
            rings = [(262, 214, 16), (262, 214, 27), (259, 211, 30.4), (256, 208, 31), (238, 184, 31), (234, 180, 30), (222, 167, 23), (220, 165, 20)]
            frame(mesh, "moulded_plastic", rings, 7, 4, -152, v)
            for index in range(6):
                plate(mesh, "satin_plastic", 12, 6, 1.4, 31, 32.4, -152 - 60 + index * 19, v - 98.5)
            disc(mesh, "lamp_unused", -152 + 78, v - 98.5, 31.2, 2, 12)
        pane(mesh, 220, 165, 20, -166 if level else -152, v, "screen_off")
    if not level:
        for u, v in ((-280, 10), (-10, 10), (-10, 254), (-280, 254), (-10, 490), (-280, 490)):
            socket_screw(mesh, u, v, 16, 5, "screw_steel")
    u, v, turn = CAMERA_BOX
    return tilted(mesh, u, v, turn)


def loudspeaker():
    mesh = FacetMesh()
    frame(mesh, "satin_plastic", [(202, 58, 0), (202, 58, 5), (199, 55, 7), (176, 42, 7), (175, 41, 0.6)], 5, 4)
    louvres(mesh, "satin_plastic", 175, 41, 26, 6.4, depth=5, across=True, thickness=1.6)
    for u in (-94, 94):
        for v in (-22, 22):
            screw(mesh, u, v, 7, 3.2)
    return mesh


def overhead_panels(level):
    mesh = FacetMesh()
    outline = overhead_outline(level)
    sheet = FacetMesh()
    panel_plate(sheet, outline, level, joint=9)
    sheet = on_panel("overhead_left", sheet)
    mesh.add(sheet).add(sheet.mirrored())
    left = camera_screens(level)
    fixed_button(left, -164, 173, "button_red", level)
    right = FacetMesh()
    if level:
        speaker = FacetMesh()
        speaker.box("satin_plastic", (-99, 99), (-26, 26), (0, 6), without=("bottom",))
        right.add(tilted(speaker, 396, 244, 6))
        fixed_button(right, 299, 69, "button_red", level)
    else:
        right.add(tilted(loudspeaker(), 396, 244, 6))
        fixed_button(right, 299, 69, "button_red", level)
        key = FacetMesh()
        frame(key, "satin_plastic", [(50, 50, 0), (50, 50, 4), (48, 48, 6)], 4, 4)
        key.polygon("satin_plastic", at_height(rounded(48, 48, 3, 4), 6))
        collar(key, "satin_plastic", 0, 0, [(6, 17.6), (12, 17), (13.4, 15.8), (13.4, 12), (8, 11)], 36)
        collar(key, "chrome", 0, 0, [(8, 11), (11, 9.6), (11, 8.4)], 28)
        disc(key, "chrome", 0, 0, 11, 8.4, 28)
        key.box("joint_shadow", (-1.2, 1.2), (-5, 5), (11, 11.15), without=("bottom",))
        right.add(tilted(key, 214, 230, 6))
        left.add(tilted(knob(), -166, 91, -4).moved(z=1.5))
        mushroom = [(0, 0), (0, 15.5), (3, 15.5), (4, 13), (12, 13), (16, 18), (19, 21.4), (23, 22), (27, 21), (30, 17.6), (32, 11), (32.6, 0)]
        right.turned("button_red", "z", (224, 58, 0), mushroom, 40)
        for u, v in ((416, 82), (473, 88)):
            right.add(tilted(knob(14, 17), u, v, 6).moved(z=1.5))
        for u, v in ((-10, 4), (-90, 420)):
            screw(left, u, v)
        for u, v in ((30, 9), (628, 47), (130, 380), (540, 400)):
            screw(right, u, v)
        speed_limit = FacetMesh()
        for triangle in letters():
            speed_limit.polygon("sticker_red", at_height(triangle, 0.25))
        right.add(tilted(speed_limit, 130, 124, 6))
        # Clips of the notice.
        for x, y in ((-122, 28), (122, 28), (-122, -28), (122, -28)):
            stud = FacetMesh()
            screw(stud, x, y, 2, 2.6)
            right.add(tilted(stud, 442, 170, 6))
    mesh.add(on_panel("overhead_left", left)).add(on_panel("overhead_right", right))
    return mesh


def screen(mesh, material, points, thickness=3):
    """Closes a gap: the outline and its other side, a little behind. It hides the light from everywhere."""
    for second, third in zip(points[1:], points[2:]):
        slab(mesh, material, [points[0], second, third], thickness)


def panel_housing(level):
    """Left half: closes the gaps between the outer panel, the overhead panel, the dash and the wall."""
    mesh = FacetMesh()
    panel, overhead = PANELS["outer_left"], PANELS["overhead_left"]
    foot, head, inner = panel.place(*OUTER_FOOT), panel.place(*OUTER_HEAD), OUTER_JOINT[1]
    low, start = overhead.place(*OVERHEAD_OUTER_EDGE[0], -4), overhead.place(*OVERHEAD_INNER_FOOT, -4)
    sill = (wall_x(head[2]), 532, head[2])
    towards = (0, 1200, 700)
    # Underside of the overhead panel, back to the top of the outer panel and to the dash.
    screen(mesh, "panel_laminate", [start, low, head, inner])
    screen(mesh, "desk_skin", [low, (wall_x(low[2]) + 4, low[1], low[2]), (sill[0] + 4, *sill[1:]), head])
    # Strip behind the foot of the overhead panel, for an eye below its edge.
    lip = [overhead.place(u, v + 26, -6) for u, v in ((OVERHEAD_OUTER_EDGE[0][0] + 14, OVERHEAD_OUTER_EDGE[0][1]), OVERHEAD_INNER_FOOT)]
    screen(mesh, "joint_shadow", [low, start, lip[1], lip[0]])
    # Behind the corner where the lining, the end of the dash and the overhead panel meet.
    screen(mesh, "cab_lining_paint", [(706, -430, 280), (706, -430, 640), (706, -92, 640), (706, -92, 400)][::-1])
    screen(mesh, "dash_skin", [(716, -100, 640), (716, -100, 430), (762, 10, 430), (762, 10, 500)])
    # From the outer edge of the overhead panel to the wall.
    heights = [low[2], 660, 740, 930, 1015, CEILING]
    for z0, z1 in zip(heights, heights[1:]):
        a, b = overhead_outer(z0), overhead_outer(z1)
        facing(mesh, "cab_lining_paint", [a, b, (wall_x(z1), b[1], z1), (wall_x(z0), a[1], z0)], (900, 1500, 600))
    # Side seen from the seat, down to the floor.
    facing(mesh, "desk_skin", [foot, head, sill, (wall_x(0), 532, 0)], towards)
    facing(mesh, "cupboard_paint", [(foot[0], foot[1], 0), (wall_x(0), 532, 0), (wall_x(FLOOR), 532, FLOOR), (foot[0], foot[1], FLOOR)], towards)
    if level:
        return mesh
    # Push button and screws of the side.
    middle = tuple(sum(axis) / 4 for axis in zip(foot, head, sill, (wall_x(0), 532, 0)))
    normal = flat_normal([foot, head, sill])
    normal = normal if normal[1] > 0 else tuple(-value for value in normal)
    side = Panel(middle, normal)
    fittings = FacetMesh()
    fixed_button(fittings, 0, 86, "button_white", 0)
    plate(fittings, "label_plate", 40, 13, 0.6, 0, 1.5, 0, 52, 1)
    for v in (-150, 190):
        screw(fittings, 0 if v < 0 else 20, v)
    return mesh.add(on(side, fittings))


def side_walls(level):
    """Left half: lining with the frame of the side window."""
    first, last, low, high = WINDOW
    hole = (first - FRAME_WIDTH, last + FRAME_WIDTH, low - FRAME_WIDTH, high + FRAME_WIDTH)
    heights = [FLOOR, -500, -100, hole[2], 200, 420, OVERHEAD_FOOT_HEIGHT, 660, hole[3], 930, 1015, CEILING]
    place = lambda s, z, depth=LINING: (wall_x(z, depth), s, z)
    sheet = FacetMesh()

    def start(z, below):
        return (430 if z < OVERHEAD_FOOT_HEIGHT or z == OVERHEAD_FOOT_HEIGHT and below else overhead_outer(z)[1] - 2), BULKHEAD

    wall(sheet, place, heights, edges([hole]), start, lambda s, z: None if inside([hole], s, z) else "cab_lining_paint")
    mesh = sheet.reversed()
    shrunk = lambda distance: (hole[0] + distance, hole[1] - distance, hole[2] + distance, hole[3] - distance)
    inset = (first - FRAME_INSET, last + FRAME_INSET, low - FRAME_INSET, high + FRAME_INSET)
    steps = [low, *(z for z in heights if low < z < high), high]
    # Navy frame, a groove, the sash behind it, then the rubber up to the glass.
    if level:
        outlines = [(hole, LINING, None), (hole, LINING + 9, "window_frame_paint"), (shrunk(14), LINING + 9, "window_frame_paint"), (inset, 14, "rubber_seal")]
    else:
        outlines = [
            (shrunk(-6), LINING, None), (shrunk(-6), LINING + 10, "window_frame_paint"), (shrunk(-3), LINING + 13, "window_frame_paint"),
            (shrunk(11), LINING + 13, "window_frame_paint"), (shrunk(13), LINING + 6, "window_frame_paint"), (shrunk(15), LINING + 6, "rubber_seal"),
            (shrunk(16), LINING - 8, "rubber_seal"), (shrunk(18), LINING - 8, "window_frame_paint"), (shrunk(20), LINING - 24, "window_frame_paint"), (inset, 14, "rubber_seal"),
        ]  # fmt: skip
    rings = []
    for (s0, s1, z0, z1), depth, _ in outlines:
        levels = [z0, *steps[1:-1], z1]
        rings.append([place(s, z, depth) for s, z in [*((s1, z) for z in levels), *((s0, z) for z in reversed(levels))]])
    for index, (outer, towards) in enumerate(zip(rings, rings[1:])):
        for k in range(len(outer)):
            following = (k + 1) % len(outer)
            points = [outer[k], outer[following], towards[following], towards[k]]
            mesh.patch(outlines[index + 1][2], points[::-1])
    if not level:
        mesh.add(wall_fittings(hole))
    return mesh


def wall_strip(mesh, material, s, z0, z1, width, lift, thickness=0):
    """Upright strip on the wall, following its curve."""
    cuts = [z0, *(z for z in (-500, -100, 0, 70, 200, 420, 660, 740, 800, 930, 1015) if z0 < z < z1), z1]
    for low, high in zip(cuts, cuts[1:]):
        points = [(wall_x(z) - lift, a, z) for a, z in ((s - width / 2, low), (s + width / 2, low), (s + width / 2, high), (s - width / 2, high))]
        facing(mesh, material, points, (0, s, (low + high) / 2))


def wall_fittings(hole):
    """Left half: joints and screws of the lining, blind of the side window, handle of the sash, handrail."""
    mesh = FacetMesh()
    first, last, low, high = hole
    for s in (first - 62, last + 62):
        wall_strip(mesh, "joint_shadow", s, -25 if s < 1000 else FLOOR + 70, CEILING - 2, 3, 0.4)
        for z in (20, 260, 500, 860, 1060):
            stud = FacetMesh()
            screw(stud, 0, 0, 0, 4.2)
            z_next = z + 20
            slope = Panel((wall_x(z), s + (18 if s > 1000 else -18), z), (-(z_next - z), 0, wall_x(z_next) - wall_x(z)))
            mesh.add(on(slope, stud))
    # Two locks at the head of the frame, as on the photo of the cabinet.
    for s in (first + 40, last - 40):
        z = low - 20
        mesh.turned("chrome", "x", (0, s, z), wall_boss(wall_x(z), 13, 10), 20)
    # Handle of the sash.
    middle, z = (first + last) / 2, low + 44
    x = wall_x(z, 58)
    grip = [(x + 14, middle - 52, z), (x - 10, middle - 52, z), (x - 22, middle - 44, z), (x - 22, middle + 44, z), (x - 10, middle + 52, z), (x + 14, middle + 52, z)]
    mesh.bar("satin_plastic", grip, 13, 12)
    # Roller blind of the side window: box, end cheeks, a short length of cloth, its bar and its tab.
    z = high + 42
    x = wall_x(z) - 30
    profile = [(x + 32, z - 26), (x - 22, z - 26), (x - 30, z - 18), (x - 30, z + 12), (x - 18, z + 28), (x + 32 - 14, z + 30)]
    mesh.prism("cab_lining_paint", "y", profile, (first - 4, last + 4))
    for s in (first - 4, last + 4):
        mesh.prism("satin_plastic", "y", [(x + 30, z - 28), (x - 23, z - 28), (x - 32, z - 19), (x - 32, z + 13), (x - 19, z + 30), (x + 16, z + 32)], sorted((s, s + math.copysign(5, s - middle))))
    bottom = z - 62
    slab(mesh, "blind_cloth", [(x + 2, last - 10, z - 24), (x + 2, first + 10, z - 24), (x + 2 + 12, first + 10, bottom), (x + 2 + 12, last - 10, bottom)], 1.2)
    mesh.bar("satin_aluminium", [(x + 14, first + 8, bottom), (x + 14, last - 8, bottom)], 11, 12)
    mesh.box("satin_plastic", (x + 10, x + 14), (middle - 14, middle + 14), (bottom - 34, bottom - 4))
    # Rounded trims in the corners of the lining.
    corner = [(wall_x(z) - 1, BULKHEAD - 1, z) for z in (FLOOR, -500, -100, 0, 200, 420, 660, 740, 930, 1015, CEILING)]
    mesh.bar("cab_lining_paint", corner, 16, 10)
    mesh.bar("cab_ceiling_paint", [(wall_x(CEILING) - 1, overhead_outer(CEILING)[1], CEILING - 1), corner[-1], (0, BULKHEAD - 1, CEILING - 1)], 16, 10)
    mesh.bar("cab_ceiling_paint", [(x - 1, s, z - 1) for x, s, z in ceiling_edge()], 13, 10)
    # Handrail behind the window.
    s = last + 130
    rail = [(wall_x(z) - reach, s, z) for z, reach in ((-60, 0), (-60, 44), (-46, 58), (100, 58), (300, 58), (500, 58), (690, 58), (704, 44), (704, 0))]
    mesh.bar("window_frame_paint", rail, 27, 16)
    for z in (-60, 704):
        mesh.turned("window_frame_paint", "x", (0, s, z), wall_boss(wall_x(z), 9, 30), 24)
    return mesh


def wall_boss(x, length, radius):
    """Short cylinder on the left wall, along x."""
    return [(x + 6, 0), (x - length, 0), (x - length, radius - 1.5), (x - length + 1.5, radius), (x + 6, radius)]


def cabinet(level):
    """Cupboard with switches and circuit breakers below the right window. Its twin on the left is plain."""
    mesh = FacetMesh()
    s0, s1, x0 = 535, 1105, 1000
    profile = [(x0, FLOOR), (x0, -215), (1190, -25), (wall_x(0) + 5, -25)]
    for (xa, za), (xb, zb) in zip(profile, profile[1:]):
        facing(mesh, "cupboard_paint", [(xa, s0, za), (xa, s1, za), (xb, s1, zb), (xb, s0, zb)], (0, 820, 900))
    for s, towards in ((s0, 0), (s1, 2000)):
        facing(mesh, "cupboard_paint", [(x, s, z) for x, z in [*profile, (wall_x(FLOOR), FLOOR)]], (1100, towards, -400))
    if not level:
        # Step of checker plate in front, held by a row of screws.
        mesh.prism("cab_floor_plate", "y", [(x0 + 2, FLOOR), (x0 + 2, FLOOR + 74), (x0 - 60, FLOOR + 66), (x0 - 74, FLOOR + 50), (x0 - 74, FLOOR)], (s0 + 4, s1 - 4))
        top = FacetMesh()
        for k in range(7):
            screw(top, -245 + k * 81, 0, 0, 5)
        mesh.add(on(Panel((x0 - 26, 820, FLOOR + 70.6), (-8, 0, 62), (1, 0, 0)), top))
    return mesh


def cabinet_doors():
    """Doors of both cabinets, the switches and the breakers of the right one."""
    mesh = FacetMesh()
    right = FacetMesh()
    # Frame, door with its window, hinges and lock.
    frame(right, "joint_shadow", [(494, 624, 0.5), (484, 614, 0.5)], 6, 3)
    rings = [(484, 614, 0), (484, 614, 13), (480, 610, 15), (404, 514, 15), (400, 510, 13), (394, 504, 13), (390, 500, 2)]
    frame(right, "cupboard_paint", rings, 6, 4)
    frame(right, "rubber_seal", [(404, 514, 14), (402, 512, 16.4), (394, 504, 16.4), (391, 501, 12)], 6, 4)
    pane(right, 392, 502, 13.4, material="clear_cover")
    for x, y, row, index in breaker_places():
        breaker_collar(right, x, y)
        if row == NAMED_BREAKER_ROW and index < len(NAMED_BREAKERS):
            continue
        collar(right, "satin_plastic", x, y, [(2, 6.5), (6.3, 6.5), (6.8, 6)], 14)
        disc(right, "satin_plastic", x, y, 6.8, 6, 14)
        if (row + index) % 5 == 0:
            collar(right, "button_red", x, y, [(6.8, 4), (9.4, 4), (10, 3)], 10)
            disc(right, "button_red", x, y, 10, 3, 10)
    for v in (-230, 230):
        right.turned("brushed_steel", "y", (-246, 0, 10), [(v - 34, 0), (v - 34, 6), (v + 34, 6), (v + 34, 0)], 14)
        for k in (-22, 22):
            screw(right, -229, v + k, 15, 3.6)
    collar(right, "brushed_steel", 219, 40, [(15, 16), (18, 16), (19.4, 14.6), (19.4, 9)], 30)
    disc(right, "joint_shadow", 219, 40, 17, 9, 20)
    right.box("brushed_steel", (217.4, 220.6), (33, 47), (17, 19.4), without=("bottom",))
    mesh.add(on_panel("breakers", right))
    cover = FacetMesh()
    for x, y, row, index in isolating_switch_places():
        if (row, index) == (1, 6):
            fixed_button(cover, x, y, "button_white", 0, 11)
            continue
        if (row, index) not in MOVING_ISOLATING_SWITCHES:
            cover.add(tilted(knob(14, 18), x, y, -52 if (row + index) % 6 else 52).moved(z=1.5))
        # Lead seal on its red thread.
        thread = [(x + 5, y - 9, 13), (x + 11, y - 17, 15), (x + 13, y - 25, 8), (x + 9, y - 21, 3)]
        cover.bar("button_red", curve(thread, 3), 1.1, 5)
        cover.turned("brushed_steel", "z", (x + 13, y - 26, 0), [(5, 0), (5, 3.6), (8, 3.6), (8, 0)], 12)
    # Hinged cover of clear acrylic, with the plugs of its fixings.
    frame(cover, "clear_cover", [(504, 208, 0), (504, 208, 42), (500, 204, 46)], 12, 5)
    cover.polygon("clear_cover", at_height(rounded(500, 204, 10, 5), 46))
    for u in (-160, 160):
        plate(cover, "switch_plastic", 74, 22, 3, 46, 49, u, 92)
        cover.turned("brushed_steel", "x", (0, 108, 40), [(u - 36, 0), (u - 36, 6), (u + 36, 6), (u + 36, 0)], 14)
        for k in (-22, 22):
            screw(cover, u + k, 91, 49, 4)
    plate(cover, "switch_plastic", 60, 18, 3, 40, 50, 0, -104)
    mesh.add(on_panel("cabinet", cover))
    left = FacetMesh()
    frame(left, "joint_shadow", [(494, 624, 0.5), (484, 614, 0.5)], 6, 3)
    plate(left, "cupboard_paint", 484, 614, 6, 0.5, 15)
    louvres(left, "cupboard_paint", 260, 90, 7, 15.4, 0, -220, 7)
    for v in (-230, 230):
        left.turned("brushed_steel", "y", (246, 0, 10), [(v - 34, 0), (v - 34, 6), (v + 34, 6), (v + 34, 0)], 14)
    collar(left, "brushed_steel", -205, 40, [(15, 16), (18, 16), (19.4, 14.6), (19.4, 9)], 30)
    disc(left, "joint_shadow", -205, 40, 17, 9, 20)
    left.box("brushed_steel", (-206.6, -203.4), (33, 47), (17, 19.4), without=("bottom",))
    # Tray for small things on the slope of the left cabinet.
    twin = FacetMesh()
    frame(twin, "satin_plastic", [(330, 120, 0), (330, 120, 12), (326, 116, 15), (316, 106, 15), (308, 98, 2)], 14, 5, 60, -10)
    pane(twin, 308, 98, 2, 60, -10, "rubber_seal")
    return mesh.add(on(left_panel("breakers"), left)).add(on(left_panel("cabinet"), twin))


def left_panel(name):
    """The panel of the right side, seen in a mirror, with its axes still to the right and upwards."""
    source = PANELS[name]
    flip = lambda a: (-a[0], a[1], a[2])
    return Panel(flip(source.origin), flip(source.w))


def floor(level):
    mesh = FacetMesh()
    half = wall_x(FLOOR)
    mesh.polygon("cab_floor_vinyl", [(half, -80, FLOOR), (half, BULKHEAD, FLOOR), (-half, BULKHEAD, FLOOR), (-half, -80, FLOOR)])
    if level:
        return mesh
    ground = Panel((0, 0, FLOOR), (0, 0, 1), (0, -1, 0))
    fittings = FacetMesh()
    # Trap of checker plate in its frame, with two rings.
    frame(fittings, "satin_aluminium", [(640, 420, 0), (640, 420, 1.6), (636, 416, 2.6), (612, 392, 2.6), (610, 390, 0.4)], 10, 4, 0, -1290)
    plate(fittings, "cab_floor_plate", 606, 386, 7, 0.4, 3, 0, -1290)
    for u in (-240, 240):
        frame(fittings, "brushed_steel", [(76, 40, 3), (76, 40, 4.4), (72, 36, 5), (58, 22, 5), (56, 20, 3.1)], 8, 4, u, -1290)
        pane(fittings, 56, 20, 3.1, u, -1290, "joint_shadow")
        fittings.bar("brushed_steel", [(u - 25, -1290, 5), (u + 25, -1290, 5)], 6, 10)
    for u in (-290, 0, 290):
        for v in (-1110, -1470):
            screw(fittings, u, v, 3, 5)
    # Metal strip along the footrest.
    plate(fittings, "satin_aluminium", 520, 34, 2, 0, 3, 0, -346)
    for u in (-220, -75, 75, 220):
        screw(fittings, u, -346, 3, 4)
    mesh.add(on(ground, fittings))
    # Skirting along the walls and the bulkhead.
    for side in (-1, 1):
        x = side * (half - 1)
        mesh.box("rubber_seal", sorted((x, x - side * 7)), (1105, BULKHEAD), (FLOOR, FLOOR + 68), without=("bottom",))
        mesh.box("rubber_seal", sorted((side * 440, x)), (BULKHEAD - 7, BULKHEAD), (FLOOR, FLOOR + 68), without=("bottom",))
    return mesh


def sun_blind(level):
    """Rolled up under the ceiling, with its guide wires and a short length of cloth."""
    mesh = FacetMesh()
    # The wires were measured; the roller is above the photos.
    foot, head = (686, -253, 450), (668, -28, 1015)
    axis = (head[1] + 6, head[2] + 4)
    mesh.turned("blind_cloth", "x", (0, *axis), [(-650, 0), (-650, 30), (650, 30), (650, 0)], 10 if level else 36)
    slope = [(b - a) / (head[2] - foot[2]) for a, b in zip(foot, head)]
    at = lambda z: head[1] + slope[1] * (z - head[2])
    low = head[2] - 95
    cloth = [(-640, at(low), low), (640, at(low), low), (640, at(head[2]), head[2]), (-640, at(head[2]), head[2])]
    mesh.polygon("blind_cloth", cloth[::-1])
    mesh.polygon("blind_cloth", [(x, s - 2, z) for x, s, z in cloth])
    if level:
        mesh.box("brushed_steel", (-650, 650), (at(low) - 8, at(low) + 6), (low - 16, low))
        return mesh
    mesh.bar("satin_aluminium", [(-652, at(low) - 1, low - 8), (652, at(low) - 1, low - 8)], 17, 16)
    for side in (-1, 1):
        mesh.turned("satin_plastic", "x", (0, at(low) - 1, low - 8), drum(side * 650, side * 676, 11), 20)
        mesh.bar("brushed_steel", [(side * foot[0], *foot[1:]), (side * head[0], *head[1:])], 3, 8)
        # Clamp of the wire: a block on its bracket, and a nut.
        x, s, z = side * foot[0], foot[1], foot[2]
        mesh.box("pipe_steel", (x - 9, x + 9), (s - 10, s + 10), (z - 14, z + 9))
        mesh.box("pipe_steel", (x - 3 + side * 8, x + 3 + side * 8), (s - 14, s + 14), (z - 34, z + 9))
        mesh.turned("brushed_steel", "z", (x, s, 0), [(z + 9, 0), (z + 9, 6), (z + 15, 6), (z + 15, 0)], 6)
        mesh.turned("brushed_steel", "y", (x - side * 1, 0, z - 3), [(s + 9, 0), (s + 9, 5), (s + 13, 4.4), (s + 13, 0)], 16)
        # Bracket of the roller.
        cheek = [(axis[0] - 42, axis[1] - 36), (axis[0] + 30, axis[1] - 44), (axis[0] + 42, axis[1] - 30), (axis[0] + 42, axis[1] + 50), (axis[0] - 42, axis[1] + 50)]
        mesh.prism("cab_lining_paint", "x", cheek, sorted((side * 654, side * 672)))
        mesh.turned("brushed_steel", "x", (0, *axis), drum(side * 642, side * 653, 12), 20)
    # Knob and cord.
    mesh.bar("cable_sheath", [(0, at(low), low - 16), (0, at(low) + 1, low - 60)], 2.4, 8)
    mesh.turned("satin_plastic", "z", (0, at(low) + 1, 0), [(low - 92, 0), (low - 92, 6), (low - 88, 9), (low - 76, 9.6), (low - 64, 6), (low - 58, 3), (low - 58, 0)], 24)
    return mesh


def drum(a, b, radius):
    a, b = sorted((a, b))
    return [(a, 0), (a, radius), (b, radius), (b, 0)]


def room(level):
    mesh = FacetMesh()
    for half in (windscreen_frame(level), ceiling(level), panel_housing(level), side_walls(level), cabinet(level)):
        mesh.add(both_sides(half))
    for part in (overhead_panels, bulkhead, floor, seat, sun_blind):
        mesh.add(part(level))
    if not level:
        for part in (demister, ceiling_fittings, cabinet_doors):
            mesh.add(part())
    panels = ["overhead_left", "overhead_right", "bulkhead"] + ([] if level else ["cabinet", "breakers"])
    for panel in panels:
        mesh.add(prints(panel, level))
    return mesh
