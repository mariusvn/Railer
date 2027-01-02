"""Between the bogies, under the floor: cases of both cars, tanks, pipes, and the floor itself."""

from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, spindle, tube
from .dimensions import *

FRAME, GREY, SHADOW = "z2_bogie", "z2_wall_grey", "z2_shadow"
# (sides, first, last, foot, top, kind), behind the buffers. Read on the photos from the line of the sides and their shadows.
CASES = {
    "m": [((1, -1), 7050, 8600, 400, "ribs"), ((1,), 8700, 10800, 330, "doors"), ((-1,), 8700, 11600, 360, "ribs"), ((1, -1), 11750, 13300, 420, "doors"), ((1, -1), 13420, 15900, 330, "ribs"), ((1,), 16000, 17700, 380, "doors"), ((-1,), 16100, 18100, 420, "ribs")],
    "r": [((1, -1), 9350, 12900, 420, "ribs"), ((1,), 13200, 14600, 560, "doors"), ((-1,), 14900, 16200, 520, "doors")],
}


def case(mesh, way, s0, s1, foot, kind, level):
    """Hanging box, with its cut foot, its doors or its ribs."""
    y0, y1, top, outer = place(s0), place(s1), 960, 1250
    outline = [(way * 500, top), (way * outer, top), (way * outer, foot + 120), (way * (outer - 110), foot), (way * 500, foot)]
    mesh.prism(FRAME, "y", outline if way > 0 else outline[::-1], (y0, y1))
    if level:
        return
    face = side_face(way, outer)
    count = max(2, round((s1 - s0) / 620))
    pitch = (y1 - y0) / count
    for k in range(count):
        a, b = y0 + k * pitch + 24, y0 + (k + 1) * pitch - 24
        if kind == "doors":
            face.plate(mesh, FRAME, line(a, b, foot + 150, top - 40), 14)
            if not detail_shapes.is_lean:
                for h in (foot + 200, top - 90):
                    face.stud(mesh, "z2_steel", b - 40, h, [(14, 15), (24, 12)], 8)
        else:
            face.box(mesh, FRAME, (a, a + 46), (foot + 130, top - 10), 26)
            if not detail_shapes.is_lean:
                face.box(mesh, SHADOW, (a + 90, b - 20), (top - 190, top - 180), 2)
                face.box(mesh, FRAME, (a + 90, b - 20), (foot + 200, foot + 260), 9)


def tank(mesh, way, s0, s1, level):
    """Air reservoir in its hoops, with the sagging cradle that the trailer shows."""
    y0, y1, x, z = place(s0), place(s1), way * 900, 690
    spindle(mesh, FRAME, (x, y0, z), (x, y1, z), [(0, 60), (30, 170), (80, 200), (y1 - y0 - 80, 200), (y1 - y0 - 30, 170), (y1 - y0, 60)], 8 if level else finely(12, 28))
    if level:
        return
    for y in (y0 + 250, y1 - 250):
        tube(mesh, FRAME, [(x - 230, y, 960), (x - 225, y, 690), (x - 130, y, 480), (x + 130, y, 480), (x + 225, y, 690), (x + 230, y, 960)], 16, 5, 3)


def cradle(mesh, way, s0, s1):
    """Bent strap below a light case, as under the trailer."""
    x = way * 1150
    for shift in (0, 90):
        tube(mesh, FRAME, [(x - way * shift, place(s0), 950), (x - way * shift, place(s0 + 130), 560), (x - way * shift, place(s0 + 420), 400), (x - way * shift, place(s1 - 420), 400), (x - way * shift, place(s1 - 130), 560), (x - way * shift, place(s1), 950)], 20, 6, 3)
    mesh.box(FRAME, across(way, 820, 1160), (place(s0 + 260), place(s1 - 260)), (470, 900))


def floor_pan(mesh, car, level):
    """Dark floor above everything, and the long girders behind the sides."""
    first, last = place(640), place(BODY_END - 20)
    stops = [first, *(place(s) for door in DOORS[car] for s in door), last]
    for k, (a, b) in enumerate(zip(stops, stops[1:])):
        # Narrower between the steps of the doors.
        half = 760 if k % 2 else 1362
        facing(mesh, SHADOW, [(-half, a, 985), (half, a, 985), (half, b, 985), (-half, b, 985)], (0, 0, -1))
    for way in SIDES:
        # Inner face of the sides: seen below the cars, from the other side of the line.
        (front0, front1), (rear0, rear1) = DOORS[car]
        for s0, s1, low in ((640, 1990, SILL_BOTTOM), (1990, front0, SILL_SHALLOW), (front1, rear0 - 5900, 800), (rear0 - 5900, rear0, SILL_SHALLOW), (rear1, BODY_END - 20, 800)):
            facing(mesh, SHADOW, [(way * 1365, place(s0), low), (way * 1365, place(s1), low), (way * 1365, place(s1), 985), (way * 1365, place(s0), 985)], (-way, 0, 0))
        if level < 2:
            for s0, s1 in ((front0 + 1200, rear0 - 5900),):
                mesh.box(FRAME, across(way, 1040, 1100), (place(s0), place(s1)), (880, 984), without=("top",))
    if level == 2:
        return
    for s in range(7200, 18400, 1120):
        mesh.box(FRAME, (-1040, 1040), (place(s), place(s + 90)), (890, 984), without=("top",))


def underframe(level, car):
    mesh = FacetMesh()
    floor_pan(mesh, car, level)
    for ways, s0, s1, foot, kind in CASES[car]:
        for way in ways:
            case(mesh, way, s0, s1, foot, kind, level)
    if level == 2:
        return mesh
    if car == "r":
        for way in SIDES:
            cradle(mesh, way, 18650, 20550) if level == 0 else mesh.box(FRAME, across(way, 820, 1160), (place(18800), place(20400)), (420, 900))
        tank(mesh, 1, 16400, 18300, level)
        tank(mesh, -1, 16500, 18300, level)
        tank(mesh, -1, 7400, 9100, level)
    if level == 0:
        for way in SIDES:
            tube(mesh, FRAME, [(way * 620, place(5800), 930), (way * 620, place(12000), 925), (way * 620, place(19000), 930)], 24, 6, 1)
            tube(mesh, "hose_rubber", [(way * 420, place(6000), 940), (way * 430, place(12000), 930), (way * 420, place(19000), 940)], 34, 6, 1)
    return mesh

