"""Everything around the desk: linings, windscreen frame, ceiling, overhead panels, walls, bulkhead, seat."""

import math

from ..shared.facets import FacetMesh
from .body_shape import front_panel, half_width
from .cab_dials import PRINTS
from .cab_frame import BULKHEAD, CEILING, DESK_FOOT, DESK_HEIGHT, FLOOR, OUTER_JOINT, OVERHEAD_EDGE, PANELS
from .cab_shapes import bezel, collar, disc, facing, fixed_button, knob, loft, on_panel, prints, screw, square_frame
from .train_dimensions import CAB_WINDOW
from .walls import edges, inside, wall

EYE_SIDE = (0, 900, 300)
LINING = 70
GLASS_EDGE = 690
# Heights of the glass between its joints, above the rail.
GLASS_HEIGHTS = (2404, 3330)
WINDOW = (CAB_WINDOW[0] - DESK_FOOT, CAB_WINDOW[1] - DESK_FOOT, CAB_WINDOW[2] - DESK_HEIGHT, CAB_WINDOW[3] - DESK_HEIGHT)
# Frame around the side window: how far it goes past the opening, at the lining and near the skin.
FRAME_WIDTH, FRAME_INSET = 28, 6
# Outer edge of the left overhead panel, in its own axes, from the outer panel to the ceiling.
OVERHEAD_OUTER_EDGE = ((-647, 45), (-498, 629))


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
    shares = (0, 0.25, 1) if level else [k / 12 for k in range(13)]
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
    columns = [("rubber", glass, front), ("rubber", front, seal)]
    if level:
        columns += [("cab_lining", seal, rear)]
    else:
        columns += [("cab_lining", seal, raised), ("cab_lining", raised, trim), ("cab_lining", trim, rear)]
    for index, (material, outer, towards) in enumerate(columns):
        for k in range(steps):
            # The fourth column is a step, seen from behind.
            place = (0, 3000 if index == 3 else towards[k][1], towards[k][2])
            facing(mesh, material, [outer[k], towards[k], towards[k + 1], outer[k + 1]], place)
    facing(mesh, "cab_lining", ceiling_edge(), (0, -100, 900))
    # Ledge with the outlet of the demister, below the glass.
    foot, edge = front[0], glass[0]
    middle = (0, front_panel(GLASS_HEIGHTS[0], 0)[1] - DESK_FOOT + 6, edge[2])
    facing(mesh, "cab_lining", [foot, (0, foot[1], foot[2]), middle, edge], (0, 0, 600))
    if not level:
        a, b = between(foot, edge, 0.35), between(foot, edge, 0.8)
        lift = lambda point, x: (x, point[1] + 1, point[2] + 2)
        facing(mesh, "roof_dark", [lift(a, 560), lift(a, 0), lift(b, 0), lift(b, 560)], (0, 0, 600))
    # Upper joint, up to the glass.
    head, top = front[-1], glass[-1]
    facing(mesh, "rubber", [head, (0, head[1], head[2]), (0, front_panel(GLASS_HEIGHTS[1], 0)[1] - DESK_FOOT + 6, top[2]), top], (0, 0, 500))
    return mesh


def ceiling(level):
    """Left half: rises from the windscreen, then flat and as wide as the car."""
    mesh = FacetMesh()
    front = ceiling_edge()
    for (x0, s0, z0), (x1, s1, z1) in zip(front, front[1:]):
        facing(mesh, "cab_ceiling", [(0, s0, z0), (x0, s0, z0), (x1, s1, z1), (0, s1, z1)], (0, 600, 300))
    wide = wall_x(CEILING)
    corner = overhead_outer(CEILING)
    points = [(0, 182, CEILING), OVERHEAD_EDGE[1], corner, (wide, corner[1], CEILING), (wide, BULKHEAD, CEILING), (0, BULKHEAD, CEILING)]
    mesh.polygon("cab_ceiling", points[::-1])
    if not level:
        # Recessed light and air outlet.
        mesh.box("cab_lining", (330, 520), (560, 1160), (CEILING - 12, CEILING), without=("top",))
        mesh.box("button_white", (350, 500), (580, 1140), (CEILING - 14, CEILING - 12), without=("top",))
        for index in range(6):
            mesh.box("roof_dark", (40, 180), (620 + index * 60, 650 + index * 60), (CEILING - 3, CEILING), without=("top",))
    return mesh


def overhead_outline():
    """Left overhead panel, in its own axes."""
    foot, head = (PANELS["overhead_left"].onto(point) for point in OVERHEAD_EDGE)
    return [foot, head, *OVERHEAD_OUTER_EDGE[::-1]]


def overhead_panels(level):
    mesh = FacetMesh()
    outline = overhead_outline()
    sheet = FacetMesh()
    sheet.polygon("cab_panel", [(u, v, 0) for u, v in outline[::-1]])
    sheet = on_panel("overhead_left", sheet)
    if sheet.polygons["cab_panel"] and not turned_to_driver(sheet):
        sheet = sheet.reversed()
    mesh.add(sheet).add(sheet.mirrored())
    left = FacetMesh()
    # Screens of the outside cameras.
    left.box("black_plastic", (-290, 0), (0, 500), (0, 16), without=("bottom",))
    for v in (126, 380):
        square_frame(left, -166, v, 262, 208, 220, 165, 30, 20)
        left.polygon("screen_off", [(-276, v - 82.5, 20), (-56, v - 82.5, 20), (-56, v + 82.5, 20), (-276, v + 82.5, 20)])
    if not level:
        for u, v in ((-280, 10), (-10, 10), (-10, 254), (-280, 254)):
            screw(left, u, v, 16, 5)
    left = tilted(left, -215, 22, -4)
    fixed_button(left, -164, 173, "button_red", level)
    right = FacetMesh()
    right.box("black_plastic", (-99, 99), (-26, 26), (0, 6), without=("bottom",))
    if not level:
        for index in range(12):
            right.box("roof_dark", (-88 + index * 15, -80 + index * 15), (-19, 19), (5.9, 6.3), without=("bottom",))
    right = tilted(right, 396, 244, 6)
    key = FacetMesh()
    key.box("black_plastic", (-25, 25), (-25, 25), (0, 6), without=("bottom",))
    right.add(tilted(key, 214, 230, 6))
    fixed_button(right, 299, 69, "button_red", level)
    if not level:
        left.add(tilted(knob(), -166, 91, -4).moved(z=1.5))
        right.turned("button_red", "z", (224, 58, 0), [(0, 0), (0, 13), (12, 13), (18, 22), (28, 22), (32, 17), (32, 0)], 24)
        collar(right, "black_plastic", 214, 230, [(6, 17), (12, 16), (12, 11), (8, 11)], 20)
        disc(right, "roof_dark", 214, 230, 8, 11, 16)
        for u, v in ((416, 82), (473, 88)):
            right.add(tilted(knob(14, 15), u, v, 6).moved(z=1.5))
        for u, v in ((-10, 4), (-90, 420)):
            screw(left, u, v)
        for u, v in ((24, 9), (617, 69), (130, 380), (540, 400)):
            screw(right, u, v)
    mesh.add(on_panel("overhead_left", left)).add(on_panel("overhead_right", right))
    return mesh


def tilted(mesh, u, v, degrees):
    """Turns a part of a panel counter-clockwise, then places it."""
    turn = math.radians(degrees)
    return mesh.mapped(lambda p: (u + p[0] * math.cos(turn) - p[1] * math.sin(turn), v + p[0] * math.sin(turn) + p[1] * math.cos(turn), p[2]))


def turned_to_driver(sheet):
    a, b, c = sheet.polygons["cab_panel"][0][:3]
    first, second = [q - p for p, q in zip(a, b)], [q - p for p, q in zip(a, c)]
    normal = (first[1] * second[2] - first[2] * second[1], first[2] * second[0] - first[0] * second[2], first[0] * second[1] - first[1] * second[0])
    return sum(n * (e - p) for n, e, p in zip(normal, EYE_SIDE, a)) > 0


def panel_housing():
    """Left half: closes the gap between the outer panel, the overhead panel and the wall."""
    from .cab_desk import OUTER_FOOT, OUTER_HEAD

    mesh = FacetMesh()
    panel = PANELS["outer_left"]
    foot, head, inner = panel.place(*OUTER_FOOT), panel.place(*OUTER_HEAD), OUTER_JOINT[1]
    low = overhead_outer(OVERHEAD_FOOT_HEIGHT)
    sill = (wall_x(head[2]), 545, head[2])
    towards = (0, 1200, 700)
    # Shelf between both panels, and up to the wall.
    start = between(OVERHEAD_EDGE[0], low, 0.2)
    facing(mesh, "cab_panel", [low, head, inner, start], (0, 700, 900))
    facing(mesh, "cab_dash", [start, inner, (inner[0], 2, 475), (738, 4, 480)], (0, 700, 900))
    facing(mesh, "cab_desk", [low, (wall_x(low[2]), low[1], low[2]), sill, head], (0, 900, 1200))
    # From the outer edge of the overhead panel to the wall.
    heights = [low[2], 660, 740, 930, 1015, CEILING]
    for z0, z1 in zip(heights, heights[1:]):
        a, b = overhead_outer(z0), overhead_outer(z1)
        facing(mesh, "cab_lining", [a, b, (wall_x(z1), b[1], z1), (wall_x(z0), a[1], z0)], (900, 1500, 600))
    # Side seen from the seat, down to the floor.
    facing(mesh, "cab_desk", [foot, head, sill, (wall_x(0), 545, 0)], towards)
    facing(mesh, "cab_cupboard", [(foot[0], foot[1], 0), (wall_x(0), 545, 0), (wall_x(FLOOR), 545, FLOOR), (foot[0], foot[1], FLOOR)], towards)
    return mesh


def side_walls(level):
    """Left half: lining with the frame of the side window."""
    first, last, low, high = WINDOW
    hole = (first - FRAME_WIDTH, last + FRAME_WIDTH, low - FRAME_WIDTH, high + FRAME_WIDTH)
    heights = [FLOOR, -500, -100, hole[2], 200, 420, OVERHEAD_FOOT_HEIGHT, 660, hole[3], 930, 1015, CEILING]
    place = lambda s, z, depth=LINING: (wall_x(z, depth), s, z)
    sheet = FacetMesh()

    def start(z, below):
        return (430 if z < OVERHEAD_FOOT_HEIGHT or z == OVERHEAD_FOOT_HEIGHT and below else overhead_outer(z)[1] - 2), BULKHEAD

    wall(sheet, place, heights, edges([hole]), start, lambda s, z: None if inside([hole], s, z) else "cab_lining")
    mesh = sheet.reversed()
    inset = (first - FRAME_INSET, last + FRAME_INSET, low - FRAME_INSET, high + FRAME_INSET)
    steps = [low, *(z for z in heights if low < z < high), high]
    rings = []
    for (s0, s1, z0, z1), depth in ((hole, LINING), (hole, LINING + 9), ((hole[0] + 14, hole[1] - 14, hole[2] + 14, hole[3] - 14), LINING + 9), (inset, 14)):
        levels = [z0, *steps[1:-1], z1]
        rings.append([place(s, z, depth) for s, z in [*((s1, z) for z in levels), *((s0, z) for z in reversed(levels))]])
    for index, (outer, towards) in enumerate(zip(rings, rings[1:])):
        for k in range(len(outer)):
            following = (k + 1) % len(outer)
            points = [outer[k], outer[following], towards[following], towards[k]]
            mesh.patch("cab_window_frame" if index < 2 else "rubber", points[::-1])
    return mesh


def cabinet(level):
    """Cupboard with switches and circuit breakers below the right window. Its twin on the left is plain."""
    mesh = FacetMesh()
    s0, s1, x0 = 535, 1105, 1000
    profile = [(x0, FLOOR), (x0, -215), (1190, -25), (wall_x(0) + 5, -25)]
    for (xa, za), (xb, zb) in zip(profile, profile[1:]):
        facing(mesh, "cab_cupboard", [(xa, s0, za), (xa, s1, za), (xb, s1, zb), (xb, s0, zb)], (0, 820, 900))
    for s, towards in ((s0, 0), (s1, 2000)):
        facing(mesh, "cab_cupboard", [(x, s, z) for x, z in [*profile, (wall_x(FLOOR), FLOOR)]], (1100, towards, -400))
    return mesh


def breaker_door(level):
    """Door with a window, on the right cabinet."""
    mesh = FacetMesh()
    if level:
        return mesh
    square_frame(mesh, 0, 0, 480, 610, 390, 500, 14, 2, "cab_cupboard")
    for v in (-200, 200):
        mesh.box("cab_cupboard", (-252, -240), (v - 45, v + 45), (0, 18), without=("bottom",))
    collar(mesh, "bare_steel", 215, 40, [(14, 16), (18, 16), (19, 13)], 16)
    disc(mesh, "roof_dark", 215, 40, 19, 13, 16)
    mesh = on_panel("breakers", mesh)
    knobs = FacetMesh()
    for row in range(2):
        for index in range(7):
            if (row, index) != (1, 1):
                small = knob(13, 14).mapped(lambda p, i=index, r=row: (-192 + i * 64 + p[0], 40 - r * 88 + p[1], 1.5 + p[2]))
                knobs.add(small)
    return mesh.add(on_panel("cabinet", knobs))


def bulkhead(level):
    mesh = FacetMesh()
    heights = [FLOOR, -500, -100, 0, 200, 420, 660, 930, 1015, CEILING]
    points = [(wall_x(z), BULKHEAD, z) for z in heights]
    points += [(-x, s, z) for x, s, z in reversed(points)]
    facing_front = points if flat_side(points) < 0 else points[::-1]
    mesh.polygon("cab_lining", facing_front)
    # Door to the passenger area, with a dark window.
    top = FLOOR + 1930
    mesh.box("cab_cupboard", (-400, 400), (BULKHEAD - 30, BULKHEAD), (FLOOR, top + 50), without=("rear", "bottom"))
    mesh.box("cab_lining", (-352, 352), (BULKHEAD - 42, BULKHEAD - 30), (FLOOR + 8, top), without=("rear", "bottom"))
    mesh.box("screen_off", (-210, 210), (BULKHEAD - 44, BULKHEAD - 42), (FLOOR + 1080, top - 160), without=("rear",))
    # Tall cupboard on the left, extinguisher and folded ladder on the right.
    side = [(wall_x(z), z) for z in (FLOOR, -500, -100, 200, 420, 640)]
    mesh.prism("cab_cupboard", "y", [(560, FLOOR), *side, (560, 640)], (1290, BULKHEAD - 1))
    if level:
        return mesh
    mesh.box("rubber", (-226, 226), (BULKHEAD - 45, BULKHEAD - 42), (FLOOR + 1064, top - 144), without=("rear",))
    mesh.box("screen_off", (-210, 210), (BULKHEAD - 46, BULKHEAD - 45), (FLOOR + 1080, top - 160), without=("rear",))
    mesh.bar("bare_steel", [(-300, BULKHEAD - 42, FLOOR + 990), (-300, BULKHEAD - 90, FLOOR + 990), (-190, BULKHEAD - 90, FLOOR + 990)], 18, 8)
    mesh.box("bare_steel", (-325, -275), (BULKHEAD - 50, BULKHEAD - 42), (FLOOR + 890, FLOOR + 1050), without=("rear",))
    mesh.box("black_plastic", (920, 926), (1284, 1290), (FLOOR + 20, 630), without=("rear",))
    for x in (880, 966):
        mesh.box("black_plastic", (x - 12, x + 12), (1276, 1290), (-160, -40), without=("rear",))
    bottle = [(FLOOR + 120, 0), (FLOOR + 120, 66), (FLOOR + 135, 75), (FLOOR + 500, 75), (FLOOR + 545, 55), (FLOOR + 570, 24), (FLOOR + 600, 24), (FLOOR + 600, 0)]
    mesh.turned("button_red", "z", (-700, BULKHEAD - 95, 0), bottle, 18)
    mesh.box("black_plastic", (-730, -670), (BULKHEAD - 115, BULKHEAD - 75), (FLOOR + 600, FLOOR + 650))
    for z in (FLOOR + 220, FLOOR + 430):
        mesh.box("bare_steel", (-778, -622), (BULKHEAD - 100, BULKHEAD), (z, z + 22), without=("rear",))
    for x in (-1000, -880):
        mesh.box("button_red", (x - 14, x + 14), (BULKHEAD - 70, BULKHEAD - 20), (FLOOR + 60, FLOOR + 1500))
    for index in range(6):
        z = FLOOR + 180 + index * 230
        mesh.box("button_red", (-986, -894), (BULKHEAD - 58, BULKHEAD - 32), (z, z + 26))
    return mesh


def flat_side(points):
    """Sign of the s component of the normal of an outline."""
    area = 0
    for (x0, _, z0), (x1, _, z1) in zip(points, points[1:] + points[:1]):
        area += x0 * z1 - x1 * z0
    return -area


def floor(level):
    mesh = FacetMesh()
    half = wall_x(FLOOR)
    mesh.polygon("cab_floor", [(half, -80, FLOOR), (half, BULKHEAD, FLOOR), (-half, BULKHEAD, FLOOR), (-half, -80, FLOOR)])
    if not level:
        for row in range(9):
            for column in range(14):
                x, s = -390 + column * 60 + row % 2 * 30, 1010 + row * 60
                along = 1 if (row + column) % 2 else -1
                outline = [(x - 14, s - 14 * along), (x - 10, s - 17 * along), (x + 14, s + 14 * along), (x + 10, s + 17 * along)]
                area = sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(outline, outline[1:] + outline[:1]))
                mesh.polygon("bare_steel", [(a, b, FLOOR + 1.5) for a, b in (outline if area > 0 else outline[::-1])])
    return mesh


def cushion(mesh, sections, material):
    """Padded shape through rounded sections: (centre, half width, half height, direction up of the section)."""
    count = 20
    rings = []
    for (x, s, z), half_x, half_t, (us, uz) in sections:
        ring = []
        for k in range(count):
            angle = math.tau * k / count + math.pi / count
            a, b = math.cos(angle), math.sin(angle)
            power = 0.5
            a, b = math.copysign(abs(a) ** power, a), math.copysign(abs(b) ** power, b)
            ring.append((x + half_x * a, s + half_t * b * us, z + half_t * b * uz))
        rings.append(ring)
    faces = [rings[0][::-1], rings[-1]]
    triangles = []
    for low, high in zip(rings, rings[1:]):
        for k in range(count):
            following = (k + 1) % count
            triangles += [[low[k], low[following], high[following]], [low[k], high[following], high[k]]]
    for face in faces:
        triangles += [[face[0], b, c] for b, c in zip(face[1:], face[2:])]
    mesh.closed(material, triangles)


def seat(level):
    """Driver's seat. No photo of it was found: general shape only, with the striped arm covers of the photos."""
    mesh = FacetMesh()
    up, back = (0, 1), (-1, 0.2)
    top = -318
    cushion(mesh, [((0, 470, top - 30), 205, 28, up), ((0, 500, top - 26), 235, 46, up), ((0, 700, top - 36), 245, 52, up), ((0, 930, top - 48), 235, 50, up)], "cab_seat")
    cushion(mesh, [((0, 950, top - 40), 205, 50, back), ((0, 965, top + 80), 235, 60, back), ((0, 985, top + 330), 240, 55, back), ((0, 1020, top + 560), 215, 48, back), ((0, 1040, top + 640), 170, 36, back)], "cab_seat")
    cushion(mesh, [((0, 1035, top + 680), 110, 30, back), ((0, 1036, top + 720), 140, 46, back), ((0, 1046, top + 840), 135, 44, back), ((0, 1052, top + 870), 105, 28, back)], "cab_seat")
    mesh.turned("black_plastic", "z", (0, 760, 0), [(FLOOR, 0), (FLOOR, 210), (FLOOR + 25, 200), (FLOOR + 40, 75), (top - 110, 75), (top - 110, 0)], 10 if level else 24)
    mesh.box("black_plastic", (-190, 190), (560, 940), (top - 120, top - 82))
    if level:
        for side in (-1, 1):
            mesh.bar("armrest_dark", [(side * 292, 985, -80), (side * 292, 560, -92)], 66, 6)
        return mesh
    for side in (-1, 1):
        x = side * 292
        mesh.bar("black_plastic", [(side * 225, 1000, -110), (x, 985, -84)], 40, 8)
        stripes = 34
        points = [(x, 985 - 425 * k / stripes, -80 - 12 * k / stripes) for k in range(stripes + 1)]
        rings = []
        for k, (px, ps, pz) in enumerate(points):
            end = min(k, stripes - k)
            radius = 34 * (0.55 if end == 0 else 0.88 if end == 1 else 1)
            rings.append([(px + radius * math.cos(math.tau * j / 12), ps, pz + radius * 0.9 * math.sin(math.tau * j / 12)) for j in range(12)])
        for k, (low, high) in enumerate(zip(rings, rings[1:])):
            material = "armrest_light" if k % 2 else "armrest_dark"
            for j in range(12):
                mesh.polygon(material, [low[j], low[(j + 1) % 12], high[(j + 1) % 12], high[j]])
        mesh.polygon("armrest_dark", rings[0][::-1])
        mesh.polygon("armrest_dark", rings[-1])
    return mesh


def sun_blind(level):
    """Rolled up under the ceiling, with its guide wires and a short length of cloth."""
    mesh = FacetMesh()
    # The wires were measured; the roller is above the photos.
    foot, head = (686, -253, 450), (668, -28, 1015)
    axis = (head[1] + 6, head[2] + 4)
    mesh.turned("cab_blind", "x", (0, *axis), [(-650, 0), (-650, 30), (650, 30), (650, 0)], 10 if level else 20)
    slope = [(b - a) / (head[2] - foot[2]) for a, b in zip(foot, head)]
    at = lambda z: head[1] + slope[1] * (z - head[2])
    low = head[2] - 95
    cloth = [(-640, at(low), low), (640, at(low), low), (640, at(head[2]), head[2]), (-640, at(head[2]), head[2])]
    mesh.polygon("cab_blind", cloth[::-1])
    mesh.polygon("cab_blind", [(x, s - 2, z) for x, s, z in cloth])
    mesh.box("grey_plastic", (-650, 650), (at(low) - 8, at(low) + 6), (low - 16, low))
    if level:
        return mesh
    for side in (-1, 1):
        mesh.bar("bare_steel", [(side * foot[0], *foot[1:]), (side * head[0], *head[1:])], 3.2, 5)
        mesh.box("grey_plastic", sorted((side * 680, side * 696)), (foot[1] - 9, foot[1] + 9), (foot[2] - 12, foot[2] + 10))
        mesh.box("cab_lining", sorted((side * 652, side * 676)), (axis[0] - 40, axis[0] + 40), (axis[1] - 42, axis[1] + 50))
    mesh.turned("black_plastic", "z", (0, at(low), 0), [(low - 44, 0), (low - 44, 8), (low - 20, 5), (low - 16, 0)], 10)
    return mesh


def room(level):
    mesh = FacetMesh()
    for half in (windscreen_frame(level), ceiling(level), panel_housing(), side_walls(level), cabinet(level)):
        mesh.add(both_sides(half))
    for part in (overhead_panels, bulkhead, floor, seat, sun_blind, breaker_door):
        mesh.add(part(level))
    panels = ["overhead_left", "overhead_right"] + ([] if level else ["cabinet", "breakers"])
    for panel in panels:
        mesh.add(prints(panel, level))
    return mesh
