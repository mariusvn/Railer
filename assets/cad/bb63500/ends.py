"""One end of the locomotive, made for the front: beam, steps, buffers, coupling, hoses, railing and headlights.

The other end is the same one, turned by half a turn.
"""

from ..bb26000.bent_tube import bent_tube
from ..freight_wagons.running_gear import coupling
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, rod, spindle, tube
from .dimensions import *
from .surfaces import *

PAINT, RAIL, SHADOW = "shunter_grey", "shunter_grey", "deep_shadow"
BEAM, FACE = -FRAME_END, -LENGTH / 2
BUFFER_HEIGHT, BUFFER_SPACING = 1055, 1750
RAIL_Y = BEAM - 95
LAMP = (645, -6735, 1752)
LAMP_RADIUS = 104


def beam(mesh, level):
    """Front plate with its lifting holes, and the edge of the walkway above it."""
    face = front_face(BEAM)
    holes = [disc(x, 1235, 40, finely(3, 6)) for x in (-480, 480)] if level == 0 else []
    low = [(-END_HALF_WIDTH, 900), (-950, 850), (950, 850), (END_HALF_WIDTH, 900)]
    face.sheet(mesh, PAINT, [*low, (END_HALF_WIDTH, PLATFORM), (-END_HALF_WIDTH, PLATFORM)], holes)
    for hole in holes:
        opening(mesh, face, SHADOW, hole, 30, SHADOW)
    rear_face(BEAM + 40).sheet(mesh, SHADOW, [*low, (END_HALF_WIDTH, SILL_BOTTOM), (-END_HALF_WIDTH, SILL_BOTTOM)])
    for a, b in zip(low, low[1:]):
        mesh.patch(PAINT, [(b[0], BEAM, b[1]), (a[0], BEAM, a[1]), (a[0], BEAM + 40, a[1]), (b[0], BEAM + 40, b[1])])
    # Angle under the walkway.
    face.box(mesh, PAINT, (-END_HALF_WIDTH, END_HALF_WIDTH), (SILL_BOTTOM + 20, PLATFORM), 30)
    if level or detail_shapes.is_lean:
        return
    bolts(mesh, "dirty_steel", [(x, BEAM - 30, 1535) for x in (-1100, -820, -480, -160, 160, 480, 820, 1100)], (0, -1, 0), 22, 10, washer=False)


def steps(mesh, side, level):
    """Recess at the corner, with its tread plates staggered like a ladder."""
    inner, outer, first, last = END_HALF_WIDTH, HALF_WIDTH - 10, BEAM, -BOX_END
    wall = side_face(side, inner)
    wall.sheet(mesh, PAINT, [(first + 90, STEP_HEIGHT), (last, STEP_HEIGHT), (last, PLATFORM), (first, PLATFORM), (first, 850)])
    # Plate behind the steps, and the end of the sill above it.
    mesh.box(PAINT, across(side, inner, HALF_WIDTH - 1), (last - 12, last + 1), (STEP_HEIGHT, PLATFORM - 1))
    if level == 2:
        return
    tread = lambda y0, y1, x1, z: mesh.box("step_zinc", across(side, inner, x1), (y0, y1), (z - 8, z + 8))
    tread(first + 90, last - 12, outer + 40, STEP_HEIGHT)
    # Cheek below the beam, which leans outwards to the lowest step.
    mesh.prism(PAINT, "x", [(first + 2, SILL_BOTTOM), (first + 2, 850), (first + 90, STEP_HEIGHT), (last, STEP_HEIGHT), (last, SILL_BOTTOM)], across(side, inner - 12, inner - 2))
    if level:
        return
    tread(last - 250, last - 12, outer - 40, 905)
    tread(first + 30, first + 270, outer - 40, 1260)
    for y0, y1, z in ((last - 250, last - 12, 905), (first + 30, first + 270, 1260)):
        mesh.prism(PAINT, "x", [((y0 + y1) / 2, z - 8), ((y0 + y1) / 2, z - 110), (y1 if z < 1000 else y0, z - 8)][:: 1], across(side, inner, inner + 8))
    if not detail_shapes.is_lean:
        for y0, y1, x1, z in ((first + 100, last - 20, outer + 35, STEP_HEIGHT), (last - 245, last - 20, outer - 45, 905), (first + 40, first + 265, outer - 45, 1260)):
            for k in range(int((y1 - y0) / 30)):
                mesh.box("step_zinc", across(side, inner + 8, x1), (y0 + 30 * k, y0 + 30 * k + 7), (z + 8, z + 14), without=("bottom",))


def buffer(mesh, side, level):
    x, z = side * BUFFER_SPACING / 2, BUFFER_HEIGHT
    chamfered_box(mesh, PAINT, (x - 190, x + 190), (BEAM - 24, BEAM), (z - 160, z + 160), 5)
    bolts(mesh, "dirty_steel", [(x + a, BEAM - 24, z + b) for a in (-155, 155) for b in (-125, 125)], (0, -1, 0), 38, 16)
    length = BEAM - 24 - FACE
    profile = [(0, 148), (22, 148), (30, 126), (350, 126), (352, 138), (392, 138), (394, 108), (length - 60, 104)]
    spindle(mesh, PAINT if level else "shunter_box", (x, BEAM - 24, z), (x, FACE, z), profile if level == 0 else [(0, 126), (392, 126), (length - 50, 104)], 18 if level == 0 else 8)
    half_width, half_height, steps_ = 325, 180, finely(4, 9)
    if level == 2:
        mesh.box("buffer_dark", (x - half_width, x + half_width), (FACE, FACE + 50), (z - half_height, z + half_height))
        return
    outline = detail_shapes.rounded_outline(x - half_width, x + half_width, z - half_height, z + half_height, 150, steps_)
    inner = [(x + (a - x) * 0.55, z + (b - z) * 0.55) for a, b in outline]
    rings = [[(a, y, b) for a, b in points] for y, points in ((FACE + 62, outline), (FACE + 16, outline), (FACE, inner))]
    loft(mesh, "buffer_dark", [ring[::-1] for ring in rings])
    if level == 0 and not detail_shapes.is_lean:
        spot = [(x + 190 * math.cos(t) * (1 + 0.06 * math.sin(5 * t)), FACE - 1, z + 110 * math.sin(t) * (1 + 0.08 * math.cos(3 * t))) for t in (math.tau * k / 28 for k in range(28))]
        mesh.polygon("buffer_grease", spot)


def hose(mesh, x, side, colour, level, height=1060):
    """Cock on the beam, and its hose hung on the hook beside it."""
    z = height
    spindle(mesh, "dirty_steel", (x, BEAM, z), (x, BEAM - 130, z), [(0, 34), (22, 34), (24, 26), (60, 26), (62, 38), (112, 38), (114, 24), (130, 24)], 8)
    lever = [(x, BEAM - 86, z + 34), (x + side * 10, BEAM - 92, z + 130)]
    rod(mesh, colour, *lever, 9, 6)
    tube(mesh, "hose_rubber", [(x, BEAM - 120, z), (x, BEAM - 168, z - 24), (x + side * 8, BEAM - 190, z - 150), (x + side * 2, BEAM - 180, z - 330), (x - side * 30, BEAM - 130, z - 430), (x - side * 66, BEAM - 80, z - 400)], 23, 8, 6)
    spindle(mesh, "dirty_steel", (x - side * 62, BEAM - 84, z - 404), (x - side * 96, BEAM - 30, z - 360), [(0, 27), (20, 36), (52, 36), (62, 24)], 8)


def handrail(mesh, level):
    """Front railing: upright at the corners, then leaning towards the hood."""
    sides = 6 if detail_shapes.is_coarse else 10 if detail_shapes.is_lean else 12
    y = RAIL_Y
    for side in SIDES:
        corner = side * 1430
        path = [(side * 1150, BEAM, 1000), (side * 1290, y - 5, 990), (corner, y, 1005), (corner, y, 2070), (side * 800, y, 2610), (0, y, 2610)]
        bent_tube(mesh, RAIL, path, 17, 90, sides, 5)
        post = side * 345
        bent_tube(mesh, RAIL, [(post, y, 2610), (post, y, 1420), (post, BEAM, 1330)], 15, 60, sides, 4)
        if level == 0:
            front_face(BEAM).box(mesh, RAIL, (post - 22, post + 22), (1285, 1385), 12)
            front_face(BEAM).box(mesh, RAIL, (side * 1150 - 40, side * 1150 + 30), (960, 1040), 12)
            # Grab iron of the shunter under the buffer.
            bent_tube(mesh, RAIL, [(side * 1165, BEAM, 930), (side * 1165, BEAM - 250, 850), (side * 640, BEAM - 250, 850), (side * 640, BEAM, 900)], 13, 60, sides)
    rod(mesh, RAIL, (-1430, y, 2070), (1430, y, 2070), 14, sides)


def lamp_body(mesh, side, level):
    """Headlight on its bracket: bowl, rim and hinge. Its lenses are in `lenses`."""
    x, y, z = side * LAMP[0], LAMP[1], LAMP[2]
    sides = 16 if detail_shapes.is_lean else 36
    bowl = [(0, 138), (26, 144), (34, 138), (60, 130), (130, 104), (180, 62), (200, 20)]
    spindle(mesh, PAINT, (x, y, z), (x, y + 200, z), bowl if level == 0 else [(0, 138), (60, 130), (190, 40)], sides if level == 0 else 8)
    if level:
        return
    ring = lambda r, d: [(x + r * math.cos(math.tau * k / sides), y - d, z + r * math.sin(math.tau * k / sides)) for k in range(sides)]
    for (r0, d0), (r1, d1), paint in (((138, 0), (138, 18), "lamp_rim"), ((138, 18), (110, 24), "lamp_rim"), ((110, 24), (LAMP_RADIUS, 2), "lamp_rim")):
        a, b = ring(r0, d0), ring(r1, d1)
        for k in range(sides):
            j = (k + 1) % sides
            mesh.patch(paint, [a[k], a[j], b[j], b[k]])
    if not detail_shapes.is_lean:
        bolts(mesh, "dirty_steel", [(x + 124 * math.cos(math.tau * k / 8), y - 21, z + 124 * math.sin(math.tau * k / 8)) for k in range(8)], (0, -1, 0), 14, 10, washer=False)
    mesh.box(PAINT, (x - 60, x + 60), (y + 40, y + 130), (PLATFORM, z - 90))
    # Cable.
    tube(mesh, "hose_rubber", [(x + side * 30, y + 150, z - 60), (x + side * 80, y + 130, z - 90), (x + side * 90, y + 130, PLATFORM + 4)], 9, 5, 4)
    # Bracket of the old lantern, at the corner.
    front_face(BEAM).box(mesh, PAINT, (side * 1130 - 24, side * 1130 + 24), (1560, 1690), 60)


def end_gear(level):
    mesh = FacetMesh()
    beam(mesh, level)
    for side in SIDES:
        steps(mesh, side, level)
        buffer(mesh, side, level)
        lamp_body(mesh, side, level)
        if level == 0:
            hose(mesh, side * 575, side, "danger_red", level)
            hose(mesh, side * 385, side, "hook_yellow", level, 1030)
    coupling(mesh, FACE, level)
    handrail(mesh, level)
    return mesh


def lenses(level):
    """Glass of the headlights, and the red ring around it. The engine lights both materials.

    The real lamps turn red behind a filter. The engine gives each light its own material, so the red one is the edge.
    """
    mesh, count = FacetMesh(), (20, 8, 6)[level]
    for side in SIDES:
        x, y, z = side * LAMP[0], LAMP[1] - 3, LAMP[2]
        ring = lambda r, d: [(x + r * math.cos(math.tau * k / count), y - d, z + r * math.sin(math.tau * k / count)) for k in range(count)]
        rings = [(ring(LAMP_RADIUS, 0), "tail_light"), (ring(84, 9), "headlight"), (ring(46, 17), "headlight")]
        for (a, paint), (b, _) in zip(rings, rings[1:]):
            for k in range(count):
                j = (k + 1) % count
                mesh.patch(paint, [a[k], a[j], b[j], b[k]])
        mesh.polygon("headlight", rings[-1][0])
    return mesh
