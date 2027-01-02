"""Sides and ceilings of the saloons, by lengths that repeat: the wall with its window, the rounded casing of the rack, the
strip of light, the ceiling. Each one is the left half, around the middle of its length, at its real height."""

from .dimensions import *
from .saloon_layout import BAYS, FRAMES, WINDOW_MARGIN
from .saloon_tools import *
from .skin import facing

CASING_X = 1378
LOW_CEILING, DOOR_CEILING, MIDDLE_CEILING = 2235, 2790, 2960
DARK = "regio_slot"


def middle(z):
    """Both halves of a ceiling cross in the middle of the car and go on above each other: no light between them."""
    return [(20, z), (-30, z + 5)]


def casing(level, foot, ceiling, has_light=True):
    """Rounded casing between the wall and the ceiling: (finish, its line in (x, z)). The strip of light fills the gap."""
    x, count = CASING_X, steps(level, 3, 10)
    bulge = rounded([(x - 92, foot + 10), (x - 150, foot + 24), (x - 372, foot + 150), (x - 386, foot + 190)], 120, count)
    return [
        (DARK, [(x, foot), (x - 72, foot - 8), (x - 92, foot + 10)]),
        ("regio_wall", bulge),
        ("light", [(x - 386, foot + 190), (x - 440, ceiling - 8)]),
        ("regio_ceiling", [(x - 440, ceiling - 8), (x - 520, ceiling), *middle(ceiling)]),
    ]


def high_casing(level):
    x, z = on_skin(along(3800), LINING)
    count = steps(level, 3, 10)
    return [
        (DARK, [(x, z), (x - 66, z - 4), (x - 84, z + 14)]),
        ("regio_wall", rounded([(x - 84, z + 14), (x - 130, z + 24), (x - 330, z + 170), (x - 338, z + 205)], 110, count)),
        ("light", [(x - 338, z + 205), (x - 375, 4046)]),
        ("regio_ceiling", [(x - 375, 4046), (700, 4088), (520, 4143), (300, 4186), *middle(4212)]),
    ]


def soft_corner(level, foot, ceiling, reach):
    """Plain joint between a wall and a ceiling."""
    x = on_skin(along(foot), LINING)[0]
    return [("regio_wall", rounded([(x, foot), (x, ceiling), (x - reach, ceiling)], 400, steps(level, 4, 12))), ("regio_ceiling", [(x - reach, ceiling), *middle(ceiling)])]


def door_head(level):
    """Over a door the ceiling goes up to the top of its opening."""
    return [("regio_wall", rounded([(on_skin(along(2965), LINING)[0], 2965), (1290, 2860), (1236, DOOR_CEILING), (1186, DOOR_CEILING)], 60, steps(level))), ("regio_ceiling", [(1186, DOOR_CEILING), *middle(DOOR_CEILING)])]


# Room: (floor, top of the flat wall, line above it, height of the eye).
ROOMS = {
    "low": (LOW_FLOOR, 1965, lambda level: casing(level, 1965, LOW_CEILING), 1500),
    "high": (HIGH_FLOOR, 3800, high_casing, 3300),
    "middle": (MIDDLE_FLOOR, 2690, lambda level: casing(level, 2690, MIDDLE_CEILING), 2100),
    "door": (DOOR_FLOOR, 2600, lambda level: soft_corner(level, 2600, DOOR_CEILING, 190), 1700),
    "front": (MIDDLE_FLOOR, 2830, lambda level: soft_corner(level, 2830, MIDDLE_CEILING, 130), 2100),
}


def outline_above(level, room, foot, x_end=0):
    """Half section of a room over a height, for the walls across the car."""
    _, top, line, _ = ROOMS[room]
    wall = [on_skin(along(z), LINING) for z in sorted({foot, *(z for _, z in SECTION if foot < z < top), top})]
    above = [(max(x, 0), z) for _, points in line(level) for x, z in points]
    return Polygon([(x_end, foot), *wall, *above, (x_end, foot)]).buffer(0)


def low_section(x_end, top=LOW_CEILING):
    """Left half of the lower room, as a wall across the car."""
    return Polygon([(x_end, LOW_FLOOR), (1095, LOW_FLOOR), (1362, 600), (on_skin(along(1965), LINING)[0], 1965), (1378, top), (x_end, top)])


def lining(mesh, level, room, s0, s1, holes=(), foot=None, top=None):
    """Flat wall, with its skirting and its joints."""
    floor, above, _, _ = ROOMS[room]
    foot, top = foot or max(floor - 12, 600), top or above
    rows = BENDS if level == 0 or room == "high" else ()
    paints = [("regio_skirting", area(s0, s1, foot, max(floor, 600) + 95))] if foot <= max(floor, 600) else []
    sheet(mesh, INNER, "regio_wall", area(s0, s1, foot, top), list(holes), paints, rows=rows)
    if room == "low" and foot == 600:
        surface(mesh, "regio_skirting", [[(1083, s, LOW_FLOOR - 10), (1362, s, 600)] for s in (s0, s1)], (0, (s0 + s1) / 2, 1500))


def wall_details(mesh, s0, s1, foot, top, window=None):
    """Joints and screws, for the bakes."""
    if not is_sculpted():
        return
    for s in (s0 + 2, s1 - 2):
        groove(mesh, INNER, [(s, along(foot)), (s, along(top))], 4, "regio_joint")
    if window:
        low, high = window[2] - 150, window[3] + 20
        groove(mesh, INNER, [(s0, along(low)), (s1, along(low))], 3, "regio_joint")
        for s in (s0 + 45, s1 - 45):
            heads(mesh, INNER, [(s, along(low - 60)), (s, along(high))], 8, "regio_steel")
        # Coat hook beside the window.
        INNER.stud(mesh, "regio_rail", s1 - 90, along(high - 60), [(0, 26), (6, 26), (8, 12), (14, 10), (15, 0)], 16)


def bay(level, name):
    """(painted part, strip of light) of a length of side."""
    room, half, window = BAYS[name]
    mesh, light = FacetMesh(), FacetMesh()
    floor, top, line, eye = ROOMS[room]
    if level == 2:
        holes = [area(*window, 0)] if window else []
        sheet(mesh, INNER, "regio_wall", area(-half, half, max(floor, 600), top), holes, rows=())
        high = top
        light.polygon("saloon_light", [(900, -half, high + 30), (900, half, high + 30), (700, half, high + 90)][::-1])
        return mesh, light
    holes = []
    if window:
        s0, s1, z0, z1 = window
        holes = [area(s0 - WINDOW_MARGIN, s1 + WINDOW_MARGIN, z0 - WINDOW_MARGIN, z1 + WINDOW_MARGIN, 110 if level == 0 else 0, steps(level))]
    lining(mesh, level, room, -half, half, holes)
    wall_details(mesh, -half, half, max(floor, 600), top, window)
    for finish, points in line(level):
        target, name_of = (light, "saloon_light") if finish == "light" else (mesh, coarse_finish(finish) if finish == "regio_ceiling" else finish)
        along_car(target, name_of, points if level == 0 else [points[0], points[-1]] if finish != "regio_ceiling" or room != "high" else [*points[:4], points[-1]], -half, half, (0, 0, eye))
    if is_sculpted():
        for s in (-half + 2, half - 2):
            for finish, points in line(level):
                if finish in ("regio_wall", "regio_ceiling"):
                    lowered = [(x - 0.7, z - 0.7) for x, z in points]
                    along_car(mesh, "regio_joint", lowered, s - 2, s + 2, (0, 0, eye))
    if not light.polygons:
        light = spots(level, half, line(level)[-1][1][-1][1])
    return mesh, light


def spots(level, half, ceiling):
    """Round lamps in a plain ceiling."""
    mesh = FacetMesh()
    for s in (-half / 2, half / 2) if half > 300 else (0,):
        for x in (430, 1010):
            points = [(x + 48 * math.cos(math.pi * k / 5), s + 48 * math.sin(math.pi * k / 5), ceiling - 6) for k in range(0, 10, 1 if level == 0 else 3)]
            mesh.polygon("saloon_light", points[::-1])
    return mesh


def seal(mesh, level):
    """Rubber around a door, behind its leaves: no light between them and the wall."""
    inner, outer = area(-DOOR_HALF + 34, DOOR_HALF - 34, DOOR[0] - 30, DOOR[1] - 30), area(-DOOR_HALF - 2, DOOR_HALF + 2, DOOR[0] - 20, DOOR[1] + 2)
    sheet(mesh, INNER, "regio_rubber", outer, [inner], depth=30, rows=())


def door_bay(level):
    """Length with a door in its middle: its jambs, its head, the ceiling and the posts beside it."""
    mesh, half = FacetMesh(), 950
    if level == 2:
        mesh.polygon("regio_ceiling", [(0, -half, DOOR_CEILING), (1100, -half, DOOR_CEILING), (1100, half, DOOR_CEILING), (0, half, DOOR_CEILING)][::-1])
        return mesh, nothing()
    for low, high in ((-half, -DOOR_HALF), (DOOR_HALF, half)):
        sheet(mesh, INNER, "regio_wall", area(low, high, DOOR_FLOOR, 2965), rows=())
    for finish, points in door_head(level):
        along_car(mesh, coarse_finish(finish) if finish == "regio_ceiling" else finish, points, -half, half, (0, 0, 1700))
    # Where the corner of the next length is lower than this head.
    head = Polygon([(600, 2600), *(on_skin(along(z), LINING) for z in (2600, 2900)), *door_head(level)[0][1], (600, DOOR_CEILING)])
    gap = head.difference(outline_above(level, "door", 2600).buffer(0.05))
    if level == 0:
        seal(mesh, level)
    for s, to_rear in ((-half, True), (half, False)):
        upright(mesh, "regio_wall", gap if gap.geom_type == "Polygon" else max(gap.geoms, key=lambda part: part.area), s, to_rear)
    if level == 0:
        for s in (-1, 1):
            # Dark handrail on each side of the door.
            rail(mesh, level, [(1368, s * 927, 1180), (1318, s * 927, 1210), (1318, s * 927, 2020), (1368, s * 927, 2050)], 13, bend=40)
    if is_sculpted():
        place = lambda a, b, depth: (b, a, DOOR_CEILING + depth)
        panel_line(mesh, lambda a, b, depth: (a, b, DOOR_CEILING + depth), box(140, -700, 1100, 700), 4)
        for k in range(18):
            mesh.box("regio_slot", (160 + k * 24, 172 + k * 24), (-300, 300), (DOOR_CEILING - 1, DOOR_CEILING), without=("top",))
    return mesh, spots(level, half, DOOR_CEILING)


def frame(level, name):
    """Surround of a window, from the wall to the pane. Its sides are soft, with black rubber at the glass."""
    (s0, s1, z0, z1), (o0, o1, p0, p1), opens = FRAMES[name]
    mesh = FacetMesh()
    # The uneven surrounds of the platforms would stretch their texture.
    if level == 2 or (level and "platform" in name):
        return nothing()
    bends = [t for t in BENDS if along(z0) + 130 < t < along(z1) - 130] if level == 0 and z0 > 2900 else []
    count = steps(level)

    def ring(limits, grow, radius, depth):
        """Points at the same shares of every ring, with more of them on the sides where the wall bends."""
        a0, a1, b0, b1 = limits[0] - grow, limits[1] + grow, along(limits[2]) - grow, along(limits[3]) + grow
        corners = rounded_outline(a0, a1, b0, b1, max(radius + grow, 2), count)
        shares_of = [(t - along(p0)) / (along(p1) - along(p0)) for t in bends]
        up = [(a1, b0 + (b1 - b0) * share) for share in shares_of]
        down = [(a0, b) for _, b in up[::-1]]
        first = count + 1
        points = corners[:first] + up + corners[first : 3 * first] + down + corners[3 * first :]
        return [INNER.place(a, b, depth) for a, b in points]

    wide, glass = (o0, o1, p0, p1), (s0, s1, z0, z1)
    middle = on_skin(along((z0 + z1) / 2), 1000)
    eye = (middle[0], (s0 + s1) / 2, middle[1])
    if level:
        surface(mesh, "regio_frame", [ring(wide, 2, 0, -1), ring(glass, 0, 0, 61)], eye, True)
        return mesh
    if is_sculpted():
        rings = [ring(wide, 16, 110, 0)] + [ring(wide, 16 * math.cos(a), 110, -11 * math.sin(a)) for a in (math.pi * k / 12 for k in range(1, 12))] + [ring(wide, -16, 110, 0)]
    else:
        rings = [ring(wide, 16, 110, 0), ring(wide, 5, 110, -10), ring(wide, -12, 110, -4)]
    surface(mesh, "regio_frame", [*rings, ring(glass, 14, 70, 50)], (eye[0] - 600, eye[1], eye[2]), True)
    surface(mesh, "regio_rubber", [ring(glass, 14, 70, 50), ring(glass, 0, 70, 62)], eye, True)
    if opens:
        # Bar below the part that opens.
        bar = z0 + (z1 - z0) * 0.7
        whole = area(s0, s1, z0, z1, 70)
        holes = [area(s0, s1, z0, bar - 24, 70), area(s0, s1, bar + 24, z1, 70)]
        sheet(mesh, INNER, "regio_rubber", whole, holes, depth=60.5)
        sheet(mesh, INNER, "regio_frame", area(s0 + 8, s1 - 8, bar - 20, bar + 20), depth=44)
        for low, high, up in ((bar - 20, bar - 23, False), (bar + 20, bar + 23, True)):
            points = [INNER.place(s, along(z), d) for s, z, d in ((s0 + 8, low, 44), (s1 - 8, low, 44), (s1 - 8, high, 60.5), (s0 + 8, high, 60.5))]
            facing(mesh, "regio_frame", points, (0, 0, 1 if up else -1))
        if is_sculpted():
            for s in (s0 + 120, s1 - 120):
                INNER.box(mesh, "regio_rail", (s - 40, s + 40), (along(bar + 28), along(bar + 62)), 22, 50)
    return mesh


def luggage_rack(level):
    """Steel shelves beside the top of the stairs, 50 cm long, on the left."""
    mesh = FacetMesh()
    if level == 2:
        return nothing()
    x0, x1, half = 420, 1215, 235
    heights = (110, 560, 1000)
    if level:
        for z in heights:
            mesh.polygon("regio_steel", [(x0, -half, z), (x1, -half, z), (x1, half, z), (x0, half, z)])
        return mesh
    for s in (-half, half):
        rail(mesh, 0, [(x0, s, 0), (x0, s, 1180), (x1, s, 1180)], 16, "regio_steel", 8, 70)
        for z in heights:
            rail(mesh, 0, [(x0, s, z), (x1, s, z)], 10, "regio_steel", 6)
    for z in heights:
        for k in range(1, 6):
            x = x0 + k * (x1 - x0) / 6
            rail(mesh, 0, [(x, -half, z), (x, half, z)], 7, "regio_steel", 6)
    return mesh


def bay_parts():
    hard, light = {}, {}
    for name in [*BAYS, "door_bay"]:
        build = door_bay if name == "door_bay" else (lambda level, name=name: bay(level, name))
        hard[name] = lambda level, build=build: build(level)[0]
        light[f"{name}_light"] = lambda level, build=build: build(level)[1]
    return hard, light


HARD, LIGHTS = bay_parts()
HARD |= {name: (lambda level, name=name: frame(level, name)) for name in FRAMES}
HARD["luggage_rack"] = luggage_rack
