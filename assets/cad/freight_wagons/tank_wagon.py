"""Zacns of 95 m³ for petrol and diesel. Dimensions and their sources: REFERENCES.md.

`half` is the front half of the body: assemble.py adds the same one turned, which shares its texture. `details` is what
only exists once: ladder and platform of the front end, walkway, manhole, outlets and brake equipment.
"""

import math
from dataclasses import dataclass

from ..bb26000.markings import write
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, rod, spindle, swept, tube
from . import running_gear
from .inscriptions import Board
from .running_gear import SIDES, slab

SILL, SILL_HEIGHTS = 1310, (940, 1160)
PANEL_FACE, PANEL_SIZE = 1420, (2000, 910)
ROWS = range(-1400, 2400, 60)


@dataclass(frozen=True)
class Tank:
    """Millimetres. The ends are half ellipsoids, `cap` deep. The board starts at `panel`: its rear edge, its foot."""

    length: float
    pivot: float
    radius: float
    axis: float
    end: float
    cap: float
    rings: tuple
    saddle: tuple
    panel: tuple
    paint: str
    band: str

    @property
    def face(self):
        return -self.length / 2

    @property
    def beam(self):
        return self.face + running_gear.BUFFER_LENGTH

    def cap_y(self, radius):
        return -self.end - self.cap * math.sqrt(max(0, 1 - (radius / self.radius) ** 2))

    def on_side(self, side):
        """Place of a point of the side: along the wagon as the reader sees it, along the arc from the axis, depth."""

        def place(along, arc, depth):
            angle, radius = arc / self.radius, self.radius - depth
            return side * radius * math.cos(angle), side * along, self.axis + radius * math.sin(angle)

        return place

    def on_cap(self, x, z, depth):
        return x, self.cap_y(math.hypot(x, z - self.axis)) + depth, z

    def on_panel(self, along, height, depth):
        return PANEL_FACE - depth, self.panel[0] + along, self.panel[1] + height


FUEL = Tank(17000, 5730, 1450, 2720, 7030, 400, (-1000, -3000, -5000), (-6900, -4350, -3960), (-7430, 1200), "tank_grey", "tank_white")


def tank(mesh, shape, level):
    is_lean = detail_shapes.is_lean
    sides = (36, 20, 12)[level] if is_lean or level else 120
    rings = [(0, shape.radius, shape.band), (-200, shape.radius, shape.paint)]
    for belt in shape.rings if level == 0 else ():
        profile = ((45, 0), (30, 28), (-30, 28), (-45, 0))
        rings += [(belt + y, shape.radius + out, shape.paint) for y, out in profile]
    shares = (1, 0.9, 0.62, 0) if level else (1, 0.965, 0.87, 0.7, 0.4, 0) if is_lean else [math.cos(math.pi / 2 * k / 16) for k in range(17)]
    rings += [(shape.cap_y(shape.radius * share), shape.radius * share, shape.paint) for share in shares]
    circle = lambda radius, k: (radius * math.cos(math.tau * k / sides), radius * math.sin(math.tau * k / sides) + shape.axis)
    for (y, radius, material), (next_y, next_radius, _) in zip(rings, rings[1:]):
        for k in range(sides):
            (ax, az), (bx, bz) = circle(radius, k), circle(radius, k + 1)
            (cx, cz), (dx, dz) = circle(next_radius, k + 1), circle(next_radius, k)
            corners = [(ax, y, az), (bx, y, bz), (cx, next_y, cz), (dx, next_y, dz)]
            mesh.polygon(material, corners if next_radius > 1 else corners[:3])
    if is_lean:
        return
    # Welds between the sheets, and the long one of each sheet.
    for y in (-2000, -4000, -6000, -shape.end):
        ring = [(shape.radius * math.cos(math.tau * k / 120), y, shape.axis + shape.radius * math.sin(math.tau * k / 120)) for k in range(121)]
        swept(mesh, "tank_weld", ring, [5] * len(ring), 5)
    for index, (start, end) in enumerate(((-210, -2000), (-2000, -4000), (-4000, -6000), (-6000, -shape.end))):
        angle = math.radians(38 if index % 2 else 52)
        for side in SIDES:
            x, z = side * shape.radius * math.cos(angle), shape.axis + shape.radius * math.sin(angle)
            rod(mesh, "tank_weld", (x, start, z), (x, end, z), 5, 5)


def underframe(mesh, shape, level):
    (low, high), (rear, front, tip) = SILL_HEIGHTS, shape.saddle
    for side in SIDES:
        mesh.box("wagon_black", across(side, SILL - 75, SILL), (shape.beam + 60, 0), (low, high), without=("rear", "front"))
        # Saddle: a side plate on the sill and a shelf welded on the tank.
        shelf = 1620
        mesh.prism("wagon_black", "x", [(rear, high), (front, high), (tip, shelf), (rear, shelf)], across(side, SILL - 30, SILL - 10))
        mesh.prism("wagon_black", "y", [(side * x, z) for x, z in ((900, shelf - 12), (SILL + 40, shelf - 12), (SILL + 40, shelf + 6), (900, shelf + 6))], (rear, tip + 60))
        if level == 0:
            for y in (rear + 20, -shape.pivot, front - 250):
                mesh.prism("wagon_black", "y", [(side * 980, 1180), (side * (SILL - 30), 1180), (side * (SILL - 30), shelf - 12), (side * 960, shelf - 12)], (y - 8, y + 8))
            running_gear.rope_hook(mesh, side, shape.face + 1330)
    mesh.box("wagon_black", (-SILL, SILL), (shape.beam, shape.beam + 80), (850, 1234))
    if level < 2:
        mesh.box("wagon_black", (-230, 230), (shape.beam + 80, -shape.pivot + 730), (905, 1150), without=("front",))
        mesh.box("wagon_black", (-SILL + 75, SILL - 75), (-shape.pivot - 250, -shape.pivot + 250), (960, 1500), without=("top",))
        mesh.box("wagon_black", (-SILL + 75, SILL - 75), (-2680, -2560), (980, 1140))
    if level == 0:
        bolts(mesh, "wagon_black", [(x, shape.beam, z) for x in (-330, -250, 250, 330) for z in (930, 1040, 1150)], (0, -1, 0), 34, 13)
        for y in (-7000, -6400, -5000, -4400, -3400, -1700):
            bolts(mesh, "wagon_black", [(side * SILL, y, z) for side in SIDES for z in (985, 1115)], (1, 0, 0), 26, 10)


def panel(mesh, shape, level, write_on):
    """Board with the numbers, the loads and the danger plates, on the left of each side."""
    (first, low), (length, height) = shape.panel, PANEL_SIZE
    mesh.box("panel_black", (PANEL_FACE - 14, PANEL_FACE), (first, first + length), (low, low + height))
    if level == 0:
        for y in (first + 350, first + length - 350):
            mesh.box("wagon_black", (SILL - 10, PANEL_FACE - 14), (y - 30, y + 30), (low + 20, low + 80))
    if not detail_shapes.is_lean:
        write_on(Board(mesh, shape.on_panel))


def fuel_board(board):
    # Above: behind the number that the game hangs there.
    board.text(1000, 730, 90, "SUD CITERNES", is_centred=True, weight=0.02)
    board.text(1000, 620, 52, "F-34200 SETE", is_centred=True)
    board.labels(50, 60)
    board.text(60, 440, 40, "95 000 l", weight=0.015)
    board.text(60, 370, 40, "24 380 kg", weight=0.015)
    board.identity(470, 62, "SUDCI", "33877836142", "Zacns")
    board.text(470, 60, 34, "REV 14.05.25")
    board.loads(1040, 400, (("A", "39,6"), ("B", "47,6"), ("C", "57,6"), ("D", "65,6")))
    board.flammable(1265, 200, "3")
    board.danger(1545, 60, "33", "1203")


def side_markings(mesh, shape):
    """Owner, tank code and length, laid on the tank and on the sill."""
    for side in SIDES:
        place = shape.on_side(side)
        start = -4000 if side > 0 else 4000
        write(mesh, place, start, 250, 330, "SUDCI", "owner_blue", is_centred=True, weight=0.04, rows=ROWS)
        write(mesh, place, start, 130, 62, "SUD CITERNES", "owner_blue", is_centred=True, rows=ROWS)
        sill = lambda a, b, depth, side=side: (side * (SILL - depth), side * a, b)
        write(mesh, sill, -5250 if side > 0 else 6700, 1020, 70, "17,0 m" if side > 0 else "R 35 m", "marking_white", rows=(), is_centred=True)
    place = shape.on_side(-1)
    write(mesh, place, 5150, -60, 70, "L4BH", "marking_dark", rows=ROWS)
    write(mesh, place, 5150, -190, 42, "PRESSION MAX. DE SERVICE 1,5 bar", "marking_dark", rows=ROWS)
    write(mesh, place, 5150, -270, 42, "VIDANGE PAR LE BAS", "marking_dark", rows=ROWS)


def end_markings(mesh, shape):
    Board(mesh, shape.on_cap).warnings(700, 2960, range(1300, 4200, 60))


def half(level):
    mesh = FacetMesh()
    tank(mesh, FUEL, level)
    underframe(mesh, FUEL, level)
    panel(mesh, FUEL, level, fuel_board)
    mesh.add(running_gear.end_gear(FUEL.face, level))
    if not detail_shapes.is_lean:
        side_markings(mesh, FUEL)
    return mesh


def ladder_to_top(mesh, level):
    if level == 2:
        return
    floor = running_gear.PLATFORM_HEIGHT
    ladder = [(-7740, floor), (-7740, 3150), (-7640, 3560), (-7420, 3930), (-7080, 4215)]
    edges = (-130, 350)
    for x in edges:
        for (ya, za), (yb, zb) in zip(ladder, ladder[1:]):
            mesh.closed("step_zinc", slab(x - 7, x + 7, ya, za, yb, zb, 48))
    lengths = [math.dist(a, b) for a, b in zip(ladder, ladder[1:])]
    count = round(sum(lengths) / 290)
    for k in range(1, count):
        place, index = k * sum(lengths) / count, 0
        while place > lengths[index]:
            place, index = place - lengths[index], index + 1
        share = place / lengths[index]
        y, z = (a + (b - a) * share for a, b in zip(ladder[index], ladder[index + 1]))
        if detail_shapes.is_lean:
            mesh.box("step_zinc", edges, (y - 13, y + 13), (z - 13, z + 13), without=("left", "right"))
        else:
            rod(mesh, "step_zinc", (edges[0], y, z), (edges[1], y, z), 14, 12)
    if level == 0:
        for x in (edges[0] - 90, edges[1] + 90):
            loop = [(-7760, 2700), (-7930, 2760), (-7930, 3260), (-7800, 3680), (-7560, 4050), (-7220, 4262), (-7060, 4225)]
            tube(mesh, "step_zinc", [(x, y, z) for y, z in loop], 15, 5 if detail_shapes.is_lean else 12, 1)
        # Socket of the tail lamp.
        chamfered_box(mesh, "tank_grey", (860, 1000), (FUEL.cap_y(980) - 90, FUEL.cap_y(980) + 60), (2560, 2740), 6)


def top(mesh, shape, level):
    """Walkway, manhole with its four toggles and filling pipe."""
    for x0, x1, first, last, height in ((-220, 220, -7120, -1150, 4250), (370, 780, -1150, 1450, 4205)):
        mesh.box("step_zinc", (x0, x1), (first, last), (height - 30, height))
        if level == 2:
            continue
        if not detail_shapes.is_lean:
            for k in range(int((last - first) / 40)):
                mesh.box("step_zinc", (x0 + 6, x1 - 6), (first + 10 + k * 40, first + 18 + k * 40), (height, height + 6), without=("bottom",))
        for y in range(int(first) + 200, int(last), 1500 if level == 0 else 9000):
            surface = shape.axis + math.sqrt(shape.radius**2 - max(abs(x0), abs(x1)) ** 2)
            mesh.box("tank_grey", (x0 + 30, x1 - 30), (y - 25, y + 25), (surface - 20, height - 30), without=("bottom", "top"))
    if level == 2:
        return
    sides = 20 if detail_shapes.is_lean else 32
    spindle(mesh, "tank_grey", (0, 200, 4140), (0, 200, 4262), [(0, 290), (76, 290), (77, 330), (104, 330), (122, 240)], sides, is_open=True)
    spindle(mesh, "tank_grey", (0, -520, 4140), (0, -520, 4250), [(0, 105), (70, 105), (71, 140), (100, 140)], 14, is_open=True)
    if level == 0:
        for k in range(4):
            angle = math.tau * (k + 0.5) / 4
            x, y = 345 * math.cos(angle), 200 + 345 * math.sin(angle)
            spindle(mesh, "step_zinc", (x, y, 4170), (x, y, 4275), [(0, 24), (105, 24)], 9, is_open=True)
            rod(mesh, "step_zinc", (x - 55, y, 4262), (x + 55, y, 4262), 11, 6)


def equipment(mesh, shape, level):
    """Under the tank: outlets on both sides, air reservoir, distributor and pipes."""
    for side in SIDES:
        rod(mesh, "wagon_grey", (0, 0, 980), (side * 1190, 0, 800), 72, 9 if level == 0 else 7)
        spindle(mesh, "step_zinc", (side * 1180, 0, 800), (side * 1340, 0, 800), [(0, 78), (20, 78), (22, 108), (60, 108), (64, 92), (160, 92)], 16, is_open=True)
        if level == 0:
            for y in (-310, 310):
                mesh.box("wagon_black", across(side, 1180, 1240), (y - 35, y + 35), (690, 1480))
            tube(mesh, "danger_red", [(side * 1130, 150, 900), (side * 1290, 150, 900), (side * 1330, 260, 900)], 12, 6, 1)
    if level == 2:
        return
    spindle(mesh, "wagon_grey", (0, 0, 1290), (0, 0, 860), [(0, 190), (130, 190), (200, 130), (430, 130)], 11)
    ends = [(0, 0), (30, 120), (110, 200), (1270, 200), (1350, 120), (1380, 0)] if level == 0 else [(0, 120), (90, 200), (1290, 200), (1380, 120)]
    spindle(mesh, "wagon_black", (870, -4150, 640), (870, -2770, 640), ends, 16 if detail_shapes.is_lean else 28)
    rod(mesh, "wagon_black", (330, shape.beam + 120, 930), (330, -shape.beam - 120, 930), 19, 6)
    if level:
        return
    for y in (-3850, -3070):
        mesh.box("wagon_black", (845, 895), (y - 25, y + 25), (835, 1000))
    chamfered_box(mesh, "wagon_grey", (560, 900), (-2150, -1780), (620, 930), 10)
    spindle(mesh, "wagon_grey", (730, -1960, 640), (730, -1960, 520), [(0, 95), (70, 95), (110, 50)], 9, is_open=True)
    spindle(mesh, "wagon_black", (-700, 2300, 700), (-700, 3000, 700), [(0, 0), (1, 178), (560, 178), (600, 60), (700, 40)], 14)
    for side in SIDES:
        # Changeover plates of the brake, with their red handles.
        mesh.box("marking_white", across(side, SILL + 4, SILL + 16), (side * 1750 - 160, side * 1750 + 160), (760, 930))
        rod(mesh, "danger_red", (side * (SILL + 30), side * 1750, 850), (side * (SILL + 30), side * 1750 + 130, 790), 13, 6)
        striped_bar(mesh, side, shape.face)


def striped_bar(mesh, side, face):
    """Yellow and black handle of the parking brake, on the sill of the front end."""
    x, first, last = side * (SILL + 34), face + 810, face + 1580
    if detail_shapes.is_lean:
        rod(mesh, "hook_yellow", (x, first, 1085), (x, last, 1085), 19, 7)
        return
    for k in range(10):
        a, b = (first + (last - first) * (k + step) / 10 for step in (0, 1))
        rod(mesh, "plate_black" if k % 2 else "hook_yellow", (x, a, 1085), (x, b, 1085), 19, 12)


def details(level):
    mesh = FacetMesh()
    running_gear.platform(mesh, FUEL.face, level)
    ladder_to_top(mesh, level)
    top(mesh, FUEL, level)
    equipment(mesh, FUEL, level)
    if not detail_shapes.is_lean:
        end_markings(mesh, FUEL)
    return mesh
