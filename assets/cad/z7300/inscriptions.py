"""Numbers, plain texts and small signs, only in the sculpted model. No logo."""

from shapely.geometry import Polygon

from ..bb63500.surfaces import line
from ..freight_wagons.inscriptions import Board, check_digit
from ..shared.facets import FacetMesh
from . import livery
from .car_body import BENDS, side
from .dimensions import *
from .nose import front_face_

NUMBER = {"m": "7368", "r": "17368"}
KIND = {"m": "ZBDu", "r": "ZRBux"}


def european_number(car):
    digits = f"94870{int(NUMBER[car]):06d}"
    shown = f"{digits[:2]} {digits[2:4]} {digits[4:7]}{digits[7:]}"
    return f"{shown}-{check_digit(digits)}"


def on_side(way):
    """Board read from outside: `a` is a distance behind the buffers on the left side, its opposite on the other one."""
    face = side(way)
    return Board(None, lambda a, b, depth: face.place(place(way * a), b, depth), "z2_mark")


class Writer:
    """Texts that start at their end nearest to the reader's left, whatever the side."""

    def __init__(self, mesh, way):
        self.board, self.way = on_side(way), way
        self.board.mesh = mesh

    def text(self, s0, s1, z, size, words, ink="z2_mark", **more):
        """Between two distances behind the buffers: centred there."""
        self.board.text(self.way * (s0 + s1) / 2, z, size, words, ink, lift=0.6, is_centred=True, rows=BENDS, **more)

    def area(self, s0, s1, z0, z1, ink):
        self.board.area(line(*sorted((self.way * s0, self.way * s1)), z0, z1), ink, 1.0, rows=BENDS)

    def frame(self, s0, s1, z0, z1, thickness=5):
        self.board.frame(*sorted((self.way * s0, self.way * s1)), z0, z1, thickness)


def on_cab_wall(car, way):
    mesh = FacetMesh()
    pen = Writer(mesh, way)
    pen.area(560, 1060, 1312, 1356, "z2_yellow")
    pen.text(700, 1000, 1430, 130, NUMBER[car], "z2_white", weight=0.02)
    pen.text(960, 1420, 838, 62, f"{KIND[car]} {NUMBER[car]}", weight=0.01)
    pen.frame(1130, 1390, 912, 966)
    pen.text(1130, 1390, 926, 27, "NIMES")
    pen.text(1560, 1700, 905, 26, "9,7 t")
    pen.text(1560, 1700, 860, 26, "R 125")
    lifting_sign(pen, 640)
    return mesh


def lifting_sign(pen, s):
    """Where the car may be lifted."""
    shape = Polygon([(s - 46, 870), (s, 912), (s + 46, 870), (s + 30, 870), (s, 896), (s - 30, 870)])
    pen.board.area(Polygon([(pen.way * a, b) for a, b in shape.exterior.coords]).buffer(0), "z2_mark", 1.0)


def on_body(car, way, part):
    """Same parts as `car_body.body_side`."""
    mesh = FacetMesh()
    pen = Writer(mesh, way)
    first, second = livery.CAPTION[car]
    if part == 0:
        for words, z, size, shift in (("VIVRE EN", second, 104, 560), ("LANGUEDOC-ROUSSILLON", second - 168, 96, 0)):
            pen.text(first + shift, first + 2050, z, size, words, "z2_white")
        number = (2480, 3420) if car == "m" else (4080, 5160)
        pen.text(*number, 1078, 62, european_number(car), "z2_white", weight=0.01)
        if car == "m":
            pen.text(3700, 4300, 1905, 34, "SERVICE", "z2_white")
            pen.text(3700, 4300, 1858, 30, "CHARGE 1,5 t", "z2_white")
        else:
            pen.text(2520, 2940, 1905, 34, "SERVICE", "z2_white")
        lifting_sign(pen, 3150)
    if part == 1:
        pen.frame(9800, 10120, 850, 930)
        pen.text(9800, 10120, 872, 42, "64 t" if car == "m" else "50 t")
        pen.text(10300, 11000, 880, 30, "24 PL. 1re" if car == "m" else "88 PL. ASSISES")
        pen.text(11500, 11900, 880, 34, "160 km/h")
        for s in (8200, 13100):
            pen.text(s, s + 260, 880, 28, "REV 05.10")
    if part == 2:
        if way == -1 or car == "r":
            for words, z, size in (("VIVRE EN", 1690, 92), ("LANGUEDOC-ROUSSILLON", 1545, 84)):
                pen.text(18100, 20200, z, size, words, "z2_mark")
        lifting_sign(pen, 21600)
        pen.text(19500, 19900, 840 + 80, 28, "1 2")
    if part == 3:
        pen.text(24620, 24790, 940, 24, "EXTREMITE 2")
    return mesh


def on_plate(car):
    mesh = FacetMesh()
    face = front_face_()
    board = Board(mesh, lambda a, b, depth: face.place(a, b, depth), "z2_white")
    board.text(0, 1704, 132, NUMBER[car], lift=0.6, is_centred=True, weight=0.03)
    board.area(line(-250, 250, 1581, 1640), "z2_yellow", 1.0)
    return mesh
