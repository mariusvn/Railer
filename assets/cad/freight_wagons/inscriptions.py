"""What is written on the wagons, shared by all: numbers, loads, danger plates. Owners and numbers are invented.

`place(along, height, depth)` puts a point on the surface that carries them. Only the sculpted models have them.
"""

from ..bb26000.markings import write
from ..bb26000.sheets import Sheet, rectangle

WHITE = "marking_white"


def flat_side(side, across):
    """The long side of a wagon, read from outside: along the wagon to the right, height, depth."""
    return lambda along, height, depth: (side * (across - depth), side * along, height)


def check_digit(number):
    """Of the twelve digits of a European wagon number, doubled one in two."""
    total = 0
    for index, digit in enumerate(int(character) for character in number if character.isdigit()):
        value = digit * (2 if index % 2 == 0 else 1)
        total += value // 10 + value % 10
    return -total % 10


class Board:
    def __init__(self, mesh, place, ink=WHITE):
        self.mesh, self.place, self.ink = mesh, place, ink

    def lifted(self, lift):
        return lambda a, b, depth: self.place(a, b, depth - lift)

    def text(self, a, b, size, words, ink=None, lift=0, **more):
        write(self.mesh, self.lifted(lift), a, b, size, words, ink or self.ink, rows=more.pop("rows", ()), **more)

    def area(self, shape, ink=None, lift=1.2, rows=()):
        Sheet(ink or self.ink, shape).build(self.mesh, lambda a, b: self.place(a, b, -lift), rows)

    def frame(self, a0, a1, b0, b1, thickness=6, ink=None):
        for box in ((a0, a1, b0, b0 + thickness), (a0, a1, b1 - thickness, b1), (a0, a0 + thickness, b0, b1), (a1 - thickness, a1, b0, b1)):
            self.area(rectangle(*box), ink)

    def identity(self, a, b, owner, number, kind, size=62):
        """Four lines: exchange regime, country and owner, number, type. `b` is the foot of the lowest one."""
        exchange, country, rest = number[:2], number[2:4], number[4:]
        digit = check_digit(number)
        self.text(a, b + size * 5.9, size, f"{exchange} RIV", weight=0.02)
        self.text(a, b + size * 4.4, size, f"{country} F-{owner}", weight=0.02)
        self.text(a, b + size * 2.6, size * 1.3, f"{rest[:4]} {rest[4:]}-{digit}", weight=0.025)
        self.text(a, b + size * 1.0, size, kind, weight=0.02)

    def loads(self, a, b, tonnes, size=1.0):
        """Largest loads by class of line."""
        step, row = 92 * size, 55 * size
        for k, (letter, value) in enumerate((("", "S"), *tonnes)):
            left = a + k * step
            self.frame(left, left + step, b, b + row, 4 * size)
            self.text(left + step / 2, b + 15 * size, 25 * size, value, is_centred=True)
            if letter:
                self.frame(left, left + step, b + row, b + 2 * row, 4 * size)
                self.text(left + step / 2, b + row + 13 * size, 30 * size, letter, is_centred=True)

    def labels(self, a, b, width=350, height=270):
        """Holder of the way bills, behind wire netting."""
        self.frame(a, a + width, b, b + height, 12)
        for k in range(1, int(width / 25)):
            self.area(rectangle(a + k * 25 - 1.5, a + k * 25 + 1.5, b + 6, b + height - 6), "galvanised", 3)
        for k in range(1, int(height / 25)):
            self.area(rectangle(a + 6, a + width - 6, b + k * 25 - 1.5, b + k * 25 + 1.5), "galvanised", 3)

    def flammable(self, a, b, division, half=177):
        """Red diamond with its flame, `a` and `b` in its middle."""
        diamond = lambda size: [(a - size, b), (a, b - size), (a + size, b), (a, b + size)]
        self.area(diamond(half), "danger_red", 2)
        outer, inner = (Sheet("danger_red", diamond(half - step)).outline for step in (12, 17))
        self.area(outer.difference(inner), "plate_black", 3)
        flame = ((-34, 10), (34, 10), (58, 42), (46, 84), (30, 62), (26, 112), (-8, 80), (-18, 126), (-44, 84), (-50, 60), (-60, 44))
        self.area([(a + x, b + y) for x, y in flame], "plate_black", 3)
        self.area(rectangle(a - 62, a + 62, b - 12, b), "plate_black", 3)
        self.text(a, b - 120, 54, division, "plate_black", 3, is_centred=True)

    def danger(self, a, b, hazard, substance):
        """Orange plate of 400 x 300 mm."""
        self.area(rectangle(a, a + 400, b, b + 300), "plate_black", 2)
        self.area(rectangle(a + 12, a + 388, b + 12, b + 144), "plate_orange", 3)
        self.area(rectangle(a + 12, a + 388, b + 156, b + 288), "plate_orange", 3)
        for foot, words in ((172, hazard), (28, substance)):
            self.text(a + 200, b + foot, 100, words, "plate_black", 3, is_centred=True, weight=0.03)

    def warnings(self, a, b, rows=()):
        """About the wires above and the steps, from the foot of the lowest sign."""
        import shapely

        for foot, plate, sign in ((440, None, "sign_yellow"), (230, "sign_blue", "sign_yellow"), (0, "sign_blue", "danger_red")):
            foot += b
            if plate:
                self.area(rectangle(a - 110, a + 110, foot - 12, foot + 205), plate, 1.2, rows)
            if sign == "sign_yellow":
                self.area([(a - 100, foot), (a + 100, foot), (a, foot + 180)], "plate_black", 2.4, rows)
                self.area([(a - 76, foot + 14), (a + 76, foot + 14), (a, foot + 150)], sign, 3.4, rows)
                self.area([(a + x, foot + y) for x, y in ((4, 78), (24, 78), (-10, 24), (2, 66), (-20, 66), (14, 112))], "plate_black", 4.4, rows)
            else:
                disc = shapely.Point(a, foot + 96).buffer(90)
                self.area(disc, WHITE, 2.4, rows)
                bar = shapely.LineString([(a - 62, foot + 158), (a + 62, foot + 34)]).buffer(9, cap_style="flat")
                self.area(rectangle(a - 9, a + 9, foot + 55, foot + 135), "plate_black", 3, rows)
                self.area(disc.difference(disc.buffer(-18)).union(bar.intersection(disc)), sign, 3.8, rows)
