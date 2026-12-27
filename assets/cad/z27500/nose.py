"""Front of a motor car: rounded corners, front panel, windscreen, lamps, coupler, deflector, wiper.

`y` is the distance from the coupler face. The left half is modelled, then mirrored.
"""

import math

from ..shared.facets import FacetMesh
from .body_shape import SKIRT_END, corner_depth, front_edge, front_panel, half_width, nose_angle, nose_corner, nose_end, nose_half_width
from .car_body import GLASS_DEPTH, WALL_THICKNESS
from .train_dimensions import *
from .walls import edges, inside, opening, pane, wall

SCREEN = (690, 2400, 3425)
LAMP_HEIGHT = 1687
HEAD_LAMP = 1015
TAIL_LAMP = 605
LAMP_ROWS = (1530, 1845)
NOSE_HEIGHTS = {
    0: [270, 330, 420, 550, 645, 740, 835, 930, 1040, 1150, 1250, 1350, 1475, 1500, 1530, 1600, 1687, 1770, 1845, 1860,
        1935, 2008, 2022, 2100, 2220, 2340, 2400, 2450, 2600, 2750, 2895, 3040, 3120, 3160, 3235, 3310, 3425, 3510, 3540,
        3620, 3700, 3760, 3790, 3855, 3885, 3910, 3925, 3935],
    1: [270, 420, 550, 740, 930, 1150, 1475, 1530, 1845, 2100, 2400, 2750, 3120, 3310, 3425, 3540, 3700, 3790, 3885, 3935],
    2: [270, 550, 930, 1475, 1860, 2400, 2750, 3120, 3425, 3540, 3700, 3790, 3885, 3935],
}  # fmt: skip
ANGLES = {
    0: [0, 5, 12, 19, 26, 33.5, 43, 54, 66, 78, 90],
    1: [0, 5, 19, 33.5, 57, 90],
    2: [0, 25, 55, 90],
}
PANEL_COLUMNS = {0: [0, 246, 254, 450, 690, 760, 800], 1: [0, 450, 690, 800], 2: [0, 690, 800]}
RECESS_END = 1700
# The cone sticks out of the coupler face, and the length of the train is measured over it.
COUPLER_CONE = 90


def corner_place(z, angle):
    x, s = nose_corner(z, angle)
    return x, s, z


def corner_point(x, z):
    return corner_place(z, nose_angle(z, x))


def panel_point(x, z):
    return front_panel(z, x)


def angle_around(centre, point):
    return math.atan2(point[2] - centre[1], point[0] - centre[0]) % (2 * math.pi)


def fill_around(mesh, material, border, ring, centre):
    """Surface between a border and a ring, both counter-clockwise around the centre."""
    border = sorted(border, key=lambda point: angle_around(centre, point))
    ring = sorted(ring, key=lambda point: angle_around(centre, point))
    outer = [(angle_around(centre, point), point) for point in border]
    inner = [(angle_around(centre, point), point) for point in ring]
    turn = 2 * math.pi
    outer.append((outer[0][0] + turn, outer[0][1]))
    inner.append((inner[0][0] + turn, inner[0][1]))
    i = j = 0
    while i < len(outer) - 1 or j < len(inner) - 1:
        if j == len(inner) - 1 or (i < len(outer) - 1 and outer[i + 1][0] <= inner[j + 1][0]):
            mesh.polygon(material, [outer[i][1], outer[i + 1][1], inner[j][1]])
            i += 1
        else:
            mesh.polygon(material, [outer[i][1], inner[j + 1][1], inner[j][1]])
            j += 1


def lamp(mesh, surface, centre, lens_position, border, lens, housing, sides=24):
    """Round recess in a surface, with a flat-mounted lens that faces the track."""
    x, z = centre
    circle = [(math.cos(2 * math.pi * k / sides), math.sin(2 * math.pi * k / sides)) for k in range(sides)]
    rim = [surface(x + 152 * c, z + 152 * d) for c, d in circle]
    fill_around(mesh, housing, border, rim, centre)

    def ring(radius, y):
        return [(x + radius * c, y, z + radius * d) for c, d in circle]

    back, glass = ring(134, lens_position), ring(116, lens_position - 14)
    bezel, glass = glass, ring(106, lens_position - 8)
    for index in range(sides):
        following = (index + 1) % sides
        mesh.patch(housing, [rim[index], rim[following], back[following], back[index]])
        mesh.patch("rubber", [back[index], back[following], bezel[following], bezel[index]])
        mesh.patch("bare_steel", [bezel[index], bezel[following], glass[following], glass[index]])
        mesh.polygon(lens, [glass[index], glass[following], (x, lens_position - 32, z)])


def corner(level):
    mesh = FacetMesh()
    heights, angles = NOSE_HEIGHTS[level], ANGLES[level]
    lamp_angles = (5, 33.5)
    border = []
    for low, high in zip(heights, heights[1:]):
        in_lamp = level == 0 and LAMP_ROWS[0] <= low < LAMP_ROWS[1]
        for first, last in zip(angles, angles[1:]):
            if in_lamp and lamp_angles[0] <= first < lamp_angles[1]:
                continue
            mesh.patch("livery", [corner_place(z, a) for z, a in ((low, first), (low, last), (high, last), (high, first))])
    if level == 0:
        rows = [z for z in heights if LAMP_ROWS[0] <= z <= LAMP_ROWS[1]]
        turns = [angle for angle in angles if lamp_angles[0] <= angle <= lamp_angles[1]]
        border = [corner_place(z, a) for z in rows for a in lamp_angles]
        border += [corner_place(z, a) for z in LAMP_ROWS for a in turns[1:-1]]
        lamp(mesh, corner_point, (HEAD_LAMP, LAMP_HEIGHT), 606, border, "headlight", "livery")
    else:
        disc(mesh, corner_point, (HEAD_LAMP, LAMP_HEIGHT), 125, "headlight", 16 - 5 * level, 55)

    def place(s, z, depth=0):
        return nose_half_width(z) - depth, s, z

    def limits(z, below):
        end = CAB_SEAM if z > 930 or not below else 2850
        return front_edge(z) + corner_depth(z), end if z >= 930 else nose_end(z)

    window = CAB_WINDOW
    holes = [window] if level < 2 else []
    wall(
        mesh, place, heights, edges(holes), limits,
        lambda s, z: ("window_band" if level else None) if inside(holes, s, z) else "livery",
    )  # fmt: skip
    if level == 0:
        opening(mesh, place, window, heights, WALL_THICKNESS, "rubber")
        pane(mesh, place, window, heights, GLASS_DEPTH)
    if level < 2:
        # Inner side of the skirt and of the coupler opening.
        rows = [z for z in heights if z <= 930]
        for low, high in zip(rows, rows[1:]):
            points = [(nose_half_width(z) - 40, s, z) for s, z in ((1500, low), (nose_end(low), low), (nose_end(high), high), (1500, high))]
            mesh.patch("roof_dark", points[::-1])
        rows = [z for z in heights if 420 <= z <= 1475]
        for low, high in zip(rows, rows[1:]):
            mesh.patch("skirt_paint", [
                (PANEL_HALF_WIDTH, front_edge(low), low), (PANEL_HALF_WIDTH, front_edge(high), high),
                (640, front_edge(high) + 620, high), (640, front_edge(low) + 620, low),
            ])  # fmt: skip
    return mesh


def disc(mesh, surface, centre, radius, material, sides, lift):
    x, z = centre
    points = [
        surface(x + radius * math.cos(2 * math.pi * k / sides), z + radius * math.sin(2 * math.pi * k / sides))
        for k in range(sides)
    ]
    mesh.patch(material, [(a, b - lift, c) for a, b, c in points])


def panel_material(level, x, z):
    if z < 1860:
        return "livery"
    if 2008 < z < 2022:
        return "roof_dark"
    if z < 2340:
        return "roof_dark" if level == 0 and 246 < x < 254 and z > 2022 else "dark_panel"
    if z > 3510:
        return "livery"
    if level == 0 and x > 760:
        return "dark_panel"
    if level == 0 and x < SCREEN[0] and SCREEN[1] < z < SCREEN[2]:
        return "glass"
    return "window_band"


def panel(level):
    """Left half of the central panel, up to the roof."""
    mesh = FacetMesh()
    heights = [z for z in NOSE_HEIGHTS[level] if z >= 1475]
    columns = PANEL_COLUMNS[level]
    for low, high in zip(heights, heights[1:]):
        for first, last in zip(columns, columns[1:]):
            if level == 0 and first in (450, 690) and LAMP_ROWS[0] <= low < LAMP_ROWS[1]:
                continue
            material = panel_material(level, (first + last) / 2, (low + high) / 2)
            mesh.patch(material, [front_panel(z, x) for x, z in ((first, low), (last, low), (last, high), (first, high))])
    if level == 0:
        rows = [z for z in heights if LAMP_ROWS[0] <= z <= LAMP_ROWS[1]]
        border = [front_panel(z, x) for z in rows for x in (450, 760)]
        border += [front_panel(z, 690) for z in LAMP_ROWS]
        lamp(mesh, panel_point, (TAIL_LAMP, LAMP_HEIGHT), 482, border, "tail_light", "livery")
    else:
        disc(mesh, panel_point, (TAIL_LAMP, LAMP_HEIGHT), 125, "tail_light", 16 - 5 * level, 25)
    # Flat end of the roof cap, up to the seam behind the cab.
    for first, last in zip(columns, columns[1:]):
        front = [front_panel(3935, x) for x in (first, last)]
        rear = [(x, CAB_SEAM, front_panel(3935, x)[2]) for x in (last, first)]
        mesh.patch("livery", [*front, *rear])
    return mesh


def top_lamp(level):
    mesh = FacetMesh()
    sides = 24 if level == 0 else 10
    centre_height = 3690
    slope = (front_edge(3700) - front_edge(3680)) / 20
    length = math.hypot(1, slope)
    for radius, lift, material in ((172, 3, "roof_dark"), (155, 6, "headlight"))[level:]:
        points = []
        for k in range(sides):
            angle = 2 * math.pi * k / sides
            x, y, z = front_panel(centre_height + radius * math.sin(angle) / length, radius * math.cos(angle))
            points.append((x, y - lift / length, z + lift * slope / length))
        x, y, z = front_panel(centre_height, 0)
        centre = (x, y - lift / length, z + lift * slope / length)
        for a, b in zip(points, points[1:] + points[:1]):
            mesh.polygon(material, [a, b, centre])
    return mesh


def roof_shroud():
    """Dark cover between the roof cap and the roof equipment, and the end of the cab shell."""
    mesh = FacetMesh()
    outline = [(CAB_SEAM, ROOF_DECK), (CAB_SEAM, 3975), (3620, 3975), (3960, 3800), (3960, ROOF_DECK)]
    mesh.prism("skirt_paint", "x", outline, (-800, 800))
    heights = [ROOF_DECK, 3540, 3700, 3790, 3885, 3935]
    points = [(half_width(z), CAB_SEAM, z) for z in heights]
    points += [(-x, y, z) for x, y, z in reversed(points)]
    mesh.polygon("roof_dark", points[::-1])
    mesh.polygon("roof_dark", [(x, y - 5, z) for x, y, z in points])
    return mesh


def deflector(level):
    """Obstacle deflector: a scoop that joins the skirt on both sides."""
    mesh = FacetMesh()
    steps = {0: 10, 1: 4, 2: 2}[level]

    def lip(share, z, back):
        return 935 * share, 430 + 420 * abs(share) ** 2.6 + back, z

    profile = [
        lambda t: lip(t, 175, 25),
        lambda t: lip(t, 210, 0),
        lambda t: lip(t, 330 - 60 * t**2, 70),
        lambda t: lip(t, 460 - 170 * t**2, 200),
        lambda t: lip(t, 560 - 260 * t**2.4, 420),
    ]
    if level == 2:
        profile = [profile[1], profile[3], profile[4]]
    for index in range(steps):
        first, last = index / steps, (index + 1) / steps
        for low, high in zip(profile, profile[1:]):
            mesh.patch("skirt_paint", [low(first), low(last), high(last), high(first)])
        if level < 2:
            below = [lip(first, 175, 25), lip(last, 175, 25), lip(last, 230, 700), lip(first, 230, 700)]
            mesh.patch("roof_dark", below[::-1])
    return mesh


def recess():
    """Dark space around the coupler, open to the front."""
    mesh = FacetMesh()
    top = [(-790, 430, 1440), (790, 430, 1440), (790, 1000, 1180), (-790, 1000, 1180)]
    mesh.polygon("roof_dark", top[::-1])
    mesh.polygon("roof_dark", [(-790, 1000, 1180), (-790, RECESS_END, 1180), (790, RECESS_END, 1180), (790, 1000, 1180)])
    mesh.polygon("roof_dark", [(-1100, RECESS_END, 300), (1100, RECESS_END, 300), (1100, RECESS_END, 1180), (-1100, RECESS_END, 1180)])
    for side in (-1, 1):
        points = [(side * 640, 700, 1440), (side * 640, RECESS_END, 1440), (side * 640, RECESS_END, 300), (side * 640, 1000, 300)]
        mesh.polygon("roof_dark", points if side > 0 else points[::-1])
    mesh.box("dark_panel", (-770, 770), (395, 470), (1350, 1480), without=("rear",))
    return mesh


def coupler(level):
    """Automatic coupler: faceplate with cone and cup, electrical head above, hoses and hand lever."""
    mesh = FacetMesh()
    steel, dark = "coupler_steel", "cast_iron"
    if level == 2:
        mesh.box(steel, (-290, 290), (20, 260), (830, 1420))
        return mesh
    mesh.box(steel, (-300, 300), (40, 230), (1215, 1425))
    mesh.box(steel, (-290, 290), (20, 130), (845, 1200))
    mesh.box(dark, (-170, 170), (130, 420), (880, 1160))
    mesh.turned(dark, "y", (0, 0, 1020), [(420, 0), (420, 105), (RECESS_END, 105), (RECESS_END, 0)], 10)
    sides = 20 if level == 0 else 10
    # Seen from the front the cone is on the left, so on the right side of the train.
    mesh.turned(steel, "y", (-140, 0, 1020), [(20, 0), (20, 130), (-10, 118), (-75, 70), (-90, 0)], sides)
    mesh.turned("roof_dark", "y", (142, 0, 1020), [(19, 0), (19, 128), (12, 128), (12, 0)], sides)
    mesh.turned(steel, "y", (142, 0, 1020), [(20, 128), (20, 142), (6, 142), (6, 128)], sides)
    if level:
        return mesh
    for side in (-1, 1):
        mesh.box(dark, sorted((side * 300, side * 325)), (60, 210), (1080, 1395))
        mesh.box(dark, sorted((side * 420, side * 620)), (300, 520), (1230, 1330))
        mesh.turned(steel, "y", (side * 235, 0, 890), [(20, 0), (20, 22), (5, 22), (5, 0)], 8)
        mesh.turned(steel, "y", (side * 235, 0, 1160), [(20, 0), (20, 22), (5, 22), (5, 0)], 8)
    mesh.turned(dark, "y", (0, 0, 1155), [(20, 0), (20, 32), (0, 30), (0, 0)], 10)
    mesh.turned(dark, "y", (0, 0, 885), [(20, 0), (20, 32), (0, 30), (0, 0)], 10)
    mesh.box(dark, (-330, 330), (60, 125), (800, 845))
    mesh.turned("safety_yellow", "y", (-335, 0, 950), [(60, 0), (60, 32), (25, 32), (25, 0)], 10)
    mesh.bar(steel, [(20, 70, 850), (90, 0, 800), (290, -20, 650)], 34, 6)
    for x0, x1, low, y in ((-330, -480, 470, 210), (-240, -330, 520, 170), (-170, 160, 560, 260), (250, 420, 500, 200), (190, 330, 560, 280)):
        middle = (x0 + x1) / 2
        points = [
            (x0, y - 60, 840), (x0 + (x0 - middle) * 0.15, y, 690), (x0 + (middle - x0) * 0.4, y + 40, low + 40),
            (middle, y + 90, low), (x1 + (middle - x1) * 0.4, y + 160, low + 50), (x1, y + 300, 720), (x1, y + 480, 960),
        ]  # fmt: skip
        mesh.bar("rubber", points, 58, 7)
    return mesh


def cab_shell():
    """Inner side of the cab body, only there so that the sky does not show through it."""
    mesh = FacetMesh()

    def is_window(polygon):
        inner = max(point[0] for point in polygon) <= SCREEN[0]
        return inner and all(SCREEN[1] <= point[2] <= SCREEN[2] for point in polygon)

    front = panel(1)
    shell = corner(1).polygons["livery"] + front.polygons["livery"] + front.polygons["dark_panel"]
    shell += [polygon for polygon in front.polygons["window_band"] if not is_window(polygon)]
    mesh.polygons["roof_dark"] = [polygon for polygon in shell if min(point[2] for point in polygon) >= HIGH_FLOOR - 120]
    wall(
        mesh, lambda s, z: (half_width(z), s, z), [1250, 1500, 2100, 2450, 2750, 3040, 3310, 3540], [],
        lambda z, below: (CAB_SEAM, CAB_BULKHEAD), lambda s, z: "roof_dark",
    )  # fmt: skip
    # Kept off the outer skin: two faces on the same corners would be merged into one.
    return mesh.reversed().mapped(lambda point: (point[0] * 0.985, point[1] + 12, point[2] - 10))


def camera_pod():
    """Outside camera of the driver, above the first window."""
    mesh = FacetMesh()
    rings = [(-190, 10, 25), (-150, 60, 62), (-60, 105, 92), (60, 105, 88), (150, 70, 55), (215, 10, 14)]
    sides = 10
    points = []
    for along, width, height in rings:
        ring = []
        for k in range(sides + 1):
            angle = -math.pi / 2 + math.pi * k / sides
            ring.append((half_width(3370 + height * math.sin(angle)) - 4 + width * math.cos(angle), 5130 + along, 3370 + height * math.sin(angle)))
        points.append(ring)
    for first, second in zip(points, points[1:]):
        for k in range(sides):
            mesh.patch("bare_steel", [first[k], second[k], second[k + 1], first[k + 1]])
    return mesh


def nose(level):
    half = corner(level).add(panel(level))
    if level == 0:
        half.add(cab_shell()).add(camera_pod())
    mesh = FacetMesh().add(half).add(half.mirrored())
    mesh.add(top_lamp(min(level, 1))).add(roof_shroud()).add(coupler(level).moved(y=COUPLER_CONE)).add(recess())
    scoop = deflector(level)
    mesh.add(scoop).add(scoop.mirrored())
    if level == 0:
        # Antenna and whistle on the roof cap.
        mesh.prism("roof_equipment", "x", [(2620, 3965), (2760, 3975), (2740, 4015), (2690, 4015)], (-250, -225))
        mesh.turned("roof_equipment", "z", (180, 2450, 0), [(3930, 0), (3930, 60), (3975, 60), (3990, 0)], 10)
    return mesh


WIPER_PIVOT = (0, 2285)


def wiper(level):
    """Pantograph wiper, parked on the right half of the windscreen. Local origin: the pivot."""
    mesh = FacetMesh()
    px, pz = WIPER_PIVOT
    origin = front_panel(pz, px)

    def on_glass(x, z, lift):
        a, b, c = front_panel(z, x)
        return a - origin[0], b - origin[1] - lift, c - origin[2] + lift * 0.45

    sides = (6, 4, 3)[level]
    if level == 0:
        mesh.turned("rubber", "y", (0, 0, 0), [(10, 0), (10, 48), (-45, 40), (-45, 0)], 10)
    for shift in (0, 55) if level < 2 else (0,):
        points = [(shift * 0.6, -30, -shift * 0.5), on_glass(-190 + shift, 2560, 55), on_glass(-400 + shift, 2790, 45)]
        mesh.bar("rubber", points if level < 2 else points[::2], 22, sides)
    blade = [on_glass(x, z, 26) for x, z in ((-400, 2405), (-392, 2620), (-384, 2835), (-376, 3050))]
    mesh.bar("rubber", blade if level < 2 else blade[::3], 26, sides)
    return mesh
