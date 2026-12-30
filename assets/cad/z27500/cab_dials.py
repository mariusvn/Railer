"""Dial faces, labels and printed plates of the cab: one image, `cab_dials.png`.

python assets/cad/z27500/cab_dials.py [IMAGE.png]

Drawing it needs Pillow. The list of printed plates is also used by the model, which builds a surface for
each one, and by assets/blender/optimize.py --unwrap, which finds its place on the image. Everything is
our own drawing: equipment codes as on the real desk, no brand, no logo.
"""

import math
import sys
from dataclasses import dataclass
from pathlib import Path

try:
    from .cab_frame import KVB, KVB_BUTTON_ROW, KVB_BUTTONS, KVB_CAP_TOP, KVB_LAMPS, PANELS, dot, subtract, world
except ImportError:  # loaded by Blender or a plain Python, outside the package
    from cab_frame import KVB, KVB_BUTTON_ROW, KVB_BUTTONS, KVB_CAP_TOP, KVB_LAMPS, PANELS, dot, subtract, world

OUTPUT = Path(__file__).resolve().parents[3] / "content-packs/vehicles/z27500/cab_dials.png"
IMAGE_SIZE = (4096, 4096)
OVERSAMPLING = 2
GAP = 4
PLATE = (214, 214, 207)
INK = (30, 30, 32)
PAPER = (238, 237, 230)
BLACK = (22, 23, 24)
WHITE = (226, 228, 226)
GREY = (120, 124, 124)


@dataclass(frozen=True)
class Dial:
    """Angles in degrees, clockwise from the top."""

    zero_angle: float
    sweep: float
    end_value: float

    def angle(self, value):
        return self.zero_angle + self.sweep * value / self.end_value


DIALS = {
    "speed": Dial(216, 288, 180),
    "set_speed": Dial(240, 240, 180),
    "main_reservoir": Dial(225, 270, 10),
    "brake_pipe": Dial(140, 260, 6),
    "brake_cylinder": Dial(214, 270, 6),
}


@dataclass(frozen=True)
class Print:
    """Flat printed surface on a panel. Lengths in millimetres, `angle` counter-clockwise."""

    name: str
    panel: str
    u: float
    v: float
    width: float
    height: float
    lift: float
    draw: callable
    text: str = ""
    angle: float = 0
    scale: float = 4
    outline: str = "rectangle"

    def corners(self, points):
        turn = math.radians(self.angle)
        return [(self.u + x * math.cos(turn) - y * math.sin(turn), self.v + x * math.sin(turn) + y * math.cos(turn), self.lift) for x, y in points]

    def outline_points(self):
        x, y = self.width / 2, self.height / 2
        if self.outline == "round":
            return [(x * math.cos(math.tau * k / 48), y * math.sin(math.tau * k / 48)) for k in range(48)]
        if self.outline == "arch":
            arc = [(x * math.cos(math.pi * k / 12), y - x + x * math.sin(math.pi * k / 12)) for k in range(13)]
            return [(-x, -y), (x, -y), *arc]
        if self.outline == "corners":
            corner = 5
            arcs = [(sx * (x - corner), sy * (y - corner), quarter) for quarter, (sx, sy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1)))]
            return [(a + corner * math.cos(math.pi / 2 * (q + k / 4)), b + corner * math.sin(math.pi / 2 * (q + k / 4))) for a, b, q in arcs for k in range(5)]
        if self.outline == "elbow":
            return [(-x, y - 30), (-x, -y + 14), (-x + 14, -y), (x, -y), (x, -y + 14), (-x + 48, -y + 14), (-x + 40, -y + 22), (-x + 40, y), (-x, y)]
        return [(-x, -y), (x, -y), (x, y), (-x, y)]


class Canvas:
    """Draws in millimetres from the middle of a print, y upwards."""

    def __init__(self, image, left, top, item):
        from PIL import ImageDraw

        self.draw = ImageDraw.Draw(image)
        self.scale = item.scale * OVERSAMPLING
        self.centre = left * OVERSAMPLING + item.width / 2 * self.scale, top * OVERSAMPLING + item.height / 2 * self.scale
        self.item = item

    def at(self, x, y):
        return self.centre[0] + x * self.scale, self.centre[1] - y * self.scale

    def box(self, x, y, width, height, fill=None, outline=None, line=0.5):
        (x0, y0), (x1, y1) = self.at(x - width / 2, y + height / 2), self.at(x + width / 2, y - height / 2)
        self.draw.rectangle([x0, y0, x1, y1], fill=fill, outline=outline, width=round(line * self.scale))

    def disc(self, x, y, radius, fill=None, outline=None, line=0.5):
        (x0, y0), (x1, y1) = self.at(x - radius, y + radius), self.at(x + radius, y - radius)
        self.draw.ellipse([x0, y0, x1, y1], fill=fill, outline=outline, width=round(line * self.scale))

    def line(self, points, fill, width):
        self.draw.line([self.at(*point) for point in points], fill=fill, width=max(1, round(width * self.scale)), joint="curve")

    def shape(self, points, fill):
        self.draw.polygon([self.at(*point) for point in points], fill=fill)

    def text(self, x, y, text, size, fill=INK, anchor="mm", bold=0.0):
        """`size` is the height of a capital letter, `bold` the extra stroke as a share of it."""
        from PIL import ImageFont

        self.draw.text(self.at(x, y), text, fill=fill, font=ImageFont.load_default(size=size * self.scale * 1.4), anchor=anchor, align="center", stroke_width=round(size * self.scale * bold))

    def polar(self, radius, angle):
        turn = math.radians(angle)
        return radius * math.sin(turn), radius * math.cos(turn)

    def scale_ring(self, dial, radius, small, middle, large, numbers, number_size, number_radius, fill=WHITE):
        """`small`, `middle` and `large` are steps between marks; `numbers` the step between figures."""
        count = round(dial.end_value / small)
        for index in range(count + 1):
            value = index * small
            is_large, is_middle = (abs(value / step - round(value / step)) < 1e-6 for step in (large, middle))
            length, width = (7, 1.1) if is_large else (5, 0.7) if is_middle else (3, 0.45)
            share = radius / 50
            angle = dial.angle(value)
            self.line([self.polar(radius, angle), self.polar(radius - length * share, angle)], fill, width * share)
            if abs(value / numbers - round(value / numbers)) < 1e-6:
                self.text(*self.polar(number_radius, angle), f"{value:g}", number_size, fill)


def draw_label(canvas):
    """Engraved plate. Its screws are in the model."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, PLATE, (150, 150, 144), 0.25)
    for side in (-1, 1):
        canvas.disc(side * (item.width / 2 - 3.2), 0, 1.7, (176, 176, 170))
    lines = item.text.split("\n")
    pitch = (item.height - 3) / len(lines)
    for index, line in enumerate(lines):
        room = (item.width - 13) / max(len(line), 1) / 0.86
        size = min(4.6 if index == 0 else 3.4, room, pitch * 0.78)
        canvas.text(0, (len(lines) / 2 - index - 0.5) * pitch, line, size, bold=0.02)


def draw_plate(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, PLATE)
    lines = canvas.item.text.split("\n")
    for index, line in enumerate(lines):
        canvas.text(0, (len(lines) - 1) * 4 - index * 8, line, 3.4)


def draw_gauge(canvas, dial, numbers=1):
    radius = canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, (24, 25, 26))
    small = dial.end_value / 60
    middle = 0.5 if dial.end_value == 6 else 1
    canvas.scale_ring(dial, radius * 0.88, small, middle, 1, numbers, radius * 0.135, radius * 0.62)
    arc = [canvas.polar(radius * 0.88, dial.angle(dial.end_value * k / 90)) for k in range(91)]
    canvas.line(arc, WHITE, radius * 0.008)
    for index, line in enumerate(("AIR", "bar", "CL 1")):
        canvas.text(0, radius * (0.3 - index * 0.17), line, radius * 0.085, WHITE)


def draw_main_reservoir(canvas):
    draw_gauge(canvas, DIALS["main_reservoir"])
    radius = canvas.item.width / 2
    angle = DIALS["main_reservoir"].angle(7)
    canvas.line([canvas.polar(radius * 0.9, angle), canvas.polar(radius * 0.5, angle)], (214, 62, 30), 1.6)


def draw_brake_pipe(canvas):
    draw_gauge(canvas, DIALS["brake_pipe"])


def draw_brake_cylinder(canvas):
    draw_gauge(canvas, DIALS["brake_cylinder"])


def draw_speed(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (31, 33, 33))
    dial = DIALS["speed"]
    for index in range(73):
        value = index * 2.5
        is_figure, is_ten = value % 20 == 0, value % 10 == 0
        if not is_ten and value % 5:
            continue
        length, width = (6.5, 1.2) if is_figure else (4.6, 0.9) if is_ten else (2.6, 0.7)
        angle = dial.angle(value)
        canvas.line([canvas.polar(48, angle), canvas.polar(48 - length, angle)], WHITE, width)
        if is_figure:
            canvas.text(*canvas.polar(57, angle), f"{value:g}", 5.2, WHITE, bold=0.02)
    canvas.text(4, -20, "km/h", 5, WHITE, bold=0.02)
    canvas.box(6, -33, 20, 14, (176, 170, 156))
    for shift in range(-2, 3):
        x = 6 + shift * 5
        canvas.shape([(max(x - 5, -4), -40), (max(x - 2, -4), -40), (min(x + 5, 16), -26), (min(x + 2, 16), -26)], (190, 72, 38))


def draw_set_speed(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (38, 39, 40))
    canvas.disc(0, 3, 40.5, (78, 82, 83))
    canvas.centre = canvas.at(0, 3)
    canvas.scale_ring(DIALS["set_speed"], 39.5, 5, 10, 20, 20, 4.2, 28.5)
    canvas.text(0, -27, "km/h", 4.6, WHITE)


COLUMNS = (-38, -19, 0, 19, 38)
ROWS = (47, 27, 7, -11, -30, -50)
DIM, PINK = (88, 92, 91), (164, 118, 116)


def draw_indicators(canvas):
    """Every lamp is off here. Those the engine lights are parts of their own, laid over the print."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, BLACK)
    canvas.box(0, -1, 98, 122, outline=(60, 62, 62), line=0.5)
    r1, r2, r3, r4, r5, r6 = ROWS
    c1, c2, c3, c4, c5 = COLUMNS
    for x, text in ((c2, "FR"), (c3, "TT")):
        canvas.line([(x - 5, r1), (x - 1, r1), (x + 4, r1 + 5)], DIM, 0.8)
        canvas.text(x + 1, r1 - 5, text, 3, DIM)
    canvas.disc(c1, r2, 5.5, outline=DIM, line=0.8)
    canvas.box(c4, r2, 11, 7, outline=DIM, line=0.8)
    canvas.shape([(c1 - 5, r3 - 5), (c1 + 5, r3 - 5), (c1, r3 + 6)], DIM)
    canvas.disc(c2, r3, 2.4, DIM)
    canvas.box(c3, r3 + 1, 12, 8, outline=DIM, line=0.9)
    canvas.line([(c3 - 4, r3 - 5), (c3 + 4, r3 - 5)], DIM, 0.9)
    for x in (c4 - 2, c4 + 2):
        canvas.line([(x, r3 - 5), (x, r3 + 5)], DIM, 0.9)
    canvas.box(c5, r3, 11, 8, outline=DIM, line=0.8)
    canvas.box(c1, r4, 12, 12, outline=PINK, line=0.8)
    canvas.line([(c1 - 3, r4 - 4), (c1 + 1, r4), (c1 - 1, r4), (c1 + 3, r4 + 4)], PINK, 0.8)
    canvas.box(c2, r4, 12, 12, (140, 140, 134))
    canvas.disc(c2, r4, 3.5, BLACK)
    canvas.disc(c3, r4, 2.4, DIM)
    canvas.box(c4, r4, 11, 7, outline=DIM, line=0.8)
    canvas.box(c5, r4, 7, 10, outline=DIM, line=0.8)
    for x, text in zip(COLUMNS, ("SOS\nPMR", "SOS\nMOD", "ACQ\nKVB", "SOS\nDAAT", "SOS\nIS")):
        canvas.box(x, r5, 15, 14, PINK)
        for index, line in enumerate(text.split("\n")):
            canvas.text(x, r5 + 3 - index * 6, line, 3, (60, 38, 38))
    canvas.text(c2 - 9, r6 + 3, "FIEF", 3.2, DIM)
    for x, text in ((c4, "D"), (c5, "S")):
        canvas.text(x + 7.4, r6, text, 3, DIM)


def draw_kvb(canvas):
    """The front of the panel, without its lamps, its buttons and its windows, which are parts of their own."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (17, 18, 19))
    for x, y in KVB_LAMPS.values():
        canvas.disc(x, y, 3.5, (6, 6, 7))
    canvas.line([(26.5, 27), (26.5, 2)], WHITE, 0.8)
    canvas.text(19.2, 7.2, "V", 5.2, WHITE, bold=0.04)
    draw_brake_symbol(canvas, 34, 7.2)
    canvas.text(30.8, -8.4, "PANNE", 4.6, WHITE, bold=0.05)
    canvas.line([(30.8, -13.4), (30.8, -34.4)], WHITE, 0.9)
    canvas.text(24.4, -32.8, "SOL", 3.2, WHITE, bold=0.05)
    canvas.text(39.4, -32.8, "ENGIN", 3.2, WHITE, bold=0.05)


def draw_brake_symbol(canvas, x, y):
    """A wheel between two shoes, pressed by an arrow on each side."""
    canvas.disc(x, y, 1.8, outline=WHITE, line=0.6)
    for side in (-1, 1):
        shoe = [(x + side * 3 * math.cos(turn), y + 3 * math.sin(turn)) for turn in (math.radians(-55 + 10 * k) for k in range(12))]
        canvas.line(shoe, WHITE, 0.6)
        canvas.line([(x + side * 6.6, y), (x + side * 4.6, y)], WHITE, 0.6)
        canvas.shape([(x + side * 5.3, y - 1.1), (x + side * 5.3, y + 1.1), (x + side * 3.7, y)], WHITE)


def draw_kvb_cap(canvas):
    name = canvas.item.text
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (222, 222, 214))
    if name != "MV":
        canvas.text(0, 0, name, 3.9 if name != "TEST" else 3.6, (44, 44, 46), bold=0.03)
        return
    canvas.box(0, 0, 13, 13, (165, 108, 172))
    for x, y in ((-5, 5), (5, 5), (5, -5)):
        canvas.disc(x, y, 1.2, (222, 222, 214))


def draw_checker(canvas):
    canvas.box(0, 0, 27, 27, (228, 226, 220))
    canvas.box(6.4, 6.4, 12.4, 12.4, (196, 40, 34))
    canvas.box(-6.4, -6.4, 12.4, 12.4, (196, 40, 34))
    canvas.box(0, 0, 27, 27, None, (120, 118, 114), 0.4)


def draw_rotary(canvas):
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, PLATE)
    name, *marks = item.text.split("|")
    knob = -item.height / 2 + 37
    for mark, angle in zip(marks, (-42, 0, 42) if len(marks) == 3 else (-42, 0)):
        x, y = canvas.polar(23.6, angle)
        canvas.text(x, y + knob, mark, 4, bold=0.03)
        canvas.line([(a, b + knob) for a, b in (canvas.polar(17.6, angle), canvas.polar(19.6, angle))], INK, 0.6)
    canvas.text(0, -item.height / 2 + 6, name, 4, bold=0.02)
    for x, y in ((0, item.height / 2 - 4.5), (-item.width / 2 + 5, -item.height / 2 + 6), (item.width / 2 - 5, -item.height / 2 + 6)):
        canvas.disc(x, y, 1.6, (96, 96, 92))
        canvas.line([(x - 1.2, y - 0.5), (x + 1.2, y + 0.5)], (40, 40, 40), 0.4)


def draw_voltage_scale(canvas):
    canvas.box(0, 0, 17, 82, (196, 198, 194))
    canvas.box(5.5, 40 * (1400 / 1000 - 1), 5, 80 * 800 / 2000, (40, 140, 96))
    for index in range(11):
        y = -40 + index * 8
        canvas.line([(3 if index % 5 else 0, y), (8, y)], INK, 0.7)
    for value in (0, 1, 2):
        canvas.text(5.2, -40 + value * 40 + (4 if value == 0 else -4), str(value), 4)
    canvas.text(5.2, 12, "kV", 3)
    canvas.box(-4, 0, 8, 82, (30, 31, 32))


def draw_effort_scale(canvas):
    canvas.box(0, 0, 17, 82, (196, 198, 194))
    canvas.shape([(8, 0), (8, 40), (1, 40)], (240, 240, 236))
    canvas.shape([(8, 0), (8, -40), (1, -40)], (150, 152, 150))
    for index in range(9):
        y = -40 + index * 10
        canvas.line([(3 if index % 4 else 0, y), (8, y)], INK, 0.7)
    canvas.text(5, 0, "0", 4.4, (196, 40, 30))
    canvas.text(5, 34, "T", 4)
    canvas.text(5, -34, "F", 4)
    canvas.box(-4, 0, 8, 82, (30, 31, 32))


def draw_radio(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (23, 24, 26))
    canvas.box(8, -20, 108, 138, (9, 12, 15), (92, 98, 100), 0.5)

    def key(x, y, width, height, colour=WHITE):
        canvas.box(x, y, width, height, outline=colour, line=0.8)

    for index in range(9):
        y = 42 - index * 15
        key(-59, y, 13, 11.5)
        canvas.text(-60.6, y, "S", 5, WHITE, bold=0.03)
        canvas.text(-56.6, y - 1.2, str(index + 1), 3.4, WHITE)
    canvas.disc(-60, -96, 9, outline=WHITE, line=1)
    canvas.line([(-60, -100), (-60, -92)], WHITE, 1.8)
    for index in range(5):
        x = -28 + index * 17
        key(x, -102, 14, 12)
        canvas.text(x - 2.6, -102, "S", 4.8, WHITE, bold=0.03)
        canvas.text(x + 2.4, -103.2, str(index + 10), 3.2, WHITE)
    orange = (214, 122, 40)
    for x, y in ((-40, 66), (-20, 66), (0, 66), (0, 88)):
        key(x, y, 14, 17, orange)
    canvas.line([(-45, 62), (-35, 62), (-35, 70), (-45, 70), (-35, 62)], orange, 0.7)
    canvas.line([(-25, 62), (-15, 62)], orange, 2)
    canvas.line([(-20, 62), (-20, 71)], orange, 0.8)
    canvas.line([(-4, 61), (0, 66), (4, 61), (-4, 61)], orange, 0.8)
    canvas.line([(-4, 93), (4, 93), (0, 88), (4, 83), (-4, 83), (0, 88), (-4, 93)], orange, 0.8)
    key(20, 66, 14, 17)
    canvas.text(20, 66, "OK", 4.6, WHITE, bold=0.03)
    for x, y, sign in ((38, 57, -1), (38, 77, 1)):
        key(x, y, 14, 17)
        canvas.shape([(x - 3.6, y), (x + 3.6, y), (x, y + sign * 5)], WHITE)
        canvas.line([(x, y), (x, y - sign * 4)], WHITE, 2.4)
    canvas.disc(56, 64, 5.4, outline=GREY, line=0.6)
    canvas.disc(56, 64, 2.6, outline=GREY, line=0.6)
    canvas.line([(49, 64), (63, 64)], GREY, 0.5)
    canvas.line([(56, 57), (56, 71)], GREY, 0.5)
    canvas.box(68.5, -52, 8, 84, PLATE)
    for index, letter in enumerate("ABCDEFGHIJKLMNOPQRSTUVWXYZ"):
        canvas.text(66.6 + index % 2 * 3.8, -14 - index * 2.96, letter, 2.1)


def draw_switch_names(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, BLACK)
    names = (("LS ESSAI", "BL VENT", "BL DJ", "BL CHAUF", "BL CLIM", "BL PORTES", "BATTERIE"), ("FEUX R", "FEUX B", "PHARE", "ENCL DJ", "CABINE", "SALLE", "VEILLE"))
    for row, line in enumerate(names):
        for index, name in enumerate(line):
            x, y = -78 + index * 26, 5 - row * 10
            canvas.box(x, y, 26, 10, outline=(150, 152, 150), line=0.4)
            canvas.text(x, y, name, 2.6, WHITE)


def draw_door_handle_plate(canvas):
    canvas.box(0, 0, 37, 102, PLATE)
    for y in (-44, 44):
        canvas.disc(0, y, 2.4, (90, 90, 88))
    canvas.text(4, 27, "FERMETURE", 2.9)
    canvas.text(5, 16, "RONFLEUR", 2.9)
    canvas.text(0, -26, "Z(CO)FP", 3.6)
    canvas.text(0, -33, "COMM. PORTES", 2.5)


def draw_brake_plate(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, PLATE)
    for index, line in enumerate(("DESSERRAGE", "MARCHE", "SERRAGE", "URGENCE")):
        canvas.text(-canvas.item.width / 2 + 20, 20 - index * 11, line, 4.1 if index else 3.8, bold=0.01)
    canvas.text(24, -canvas.item.height / 2 + 7, "MP-F", 4.4, bold=0.02)


def draw_pantograph_plate(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (22, 23, 25))
    canvas.box(-14, 58, 88, 42, (236, 190, 22))
    canvas.shape([(-24, 60), (-4, 60), (-14, 77)], INK)
    canvas.shape([(-21.4, 61.6), (-6.6, 61.6), (-14, 74)], (236, 190, 22))
    canvas.text(-14, 65.6, "!", 7, bold=0.05)
    canvas.text(-41, 67, "25kV", 6, bold=0.03)
    canvas.text(14, 67, "1,5kV", 6, bold=0.03)
    canvas.text(-14, 53, "VERIFIER", 6, bold=0.04)
    canvas.text(-14, 43, "POSSIBILITE UM", 6, bold=0.04)
    knob = (0, -8)
    for name, angle in (("O", 83), ("N", 114), ("L", 140)):
        turn = math.radians(angle)
        x, y = knob[0] - 43 * math.sin(turn), knob[1] + 43 * math.cos(turn)
        canvas.disc(x, y, 6, (12, 12, 13))
        canvas.text(x, y, name, 6, WHITE, bold=0.03)


def draw_keyboard(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (166, 176, 184))
    line, face = (74, 82, 90), (180, 190, 197)

    def key(x, y, text, width=15):
        canvas.box(x, y, width, 15, face, line, 0.55)
        canvas.text(x, y, text, 5 if len(text) == 1 else 2.8, (44, 50, 58), bold=0.02)

    rows = (("Ech", "1234567890", "Eff"), ("Tab", "AZERTYUIOP", "Ent"), ("Maj", "QSDFGHJKLM", "%"), ("Alt", "WXCVBN,;:!", "Fin"))
    for row, (first, keys, last) in enumerate(rows):
        y, x = 46 - row * 18.4, -96 + row * 3.6
        for index, text in enumerate((first, *keys, last)):
            key(x + index * 16.6, y, text)
    for x, text, width in ((-90, "Ctrl", 15), (-20, "", 96), (58, "<", 15), (75, ">", 15), (92, "OK", 15)):
        key(x, -28, text, width)
    for index in range(8):
        key(-86 + index * 24, -50, f"F{index + 1}", 20)


def draw_wedge(canvas, words):
    """Sticker of the power handle and of the reverser: forwards at the top."""
    canvas.box(0, 0, 24, 82, (222, 224, 220))
    canvas.shape([(-10, 38), (4, 38), (-10, 5)], (40, 42, 44))
    canvas.shape([(-10, -38), (4, -38), (-10, -5)], (40, 42, 44))
    canvas.line([(-10, 2.4), (10, 2.4)], INK, 0.8)
    canvas.line([(-10, -2.4), (10, -2.4)], INK, 0.8)
    for sign, word in zip((1, -1), words):
        for index, letter in enumerate(word):
            canvas.text(8, sign * 22 + (len(word) / 2 - index - 0.5) * 5, letter, 2.8)


def draw_power_sticker(canvas):
    draw_wedge(canvas, ("TRACT", "FREIN"))


def draw_reverser_sticker(canvas):
    draw_wedge(canvas, ("AV", "AR"))


def draw_set_speed_sticker(canvas):
    canvas.box(0, 0, 22, 82, (58, 62, 66))
    canvas.shape([(-8, 38), (8, 38), (-8, 6)], WHITE)
    for y, text in ((-2, "VP"), (-14, "VM"), (-34, "0")):
        canvas.box(-3, y, 12, 4, WHITE)
        canvas.text(8, y, text, 3, WHITE)


def draw_icon(canvas):
    canvas.box(0, 0, 30, 18, (24, 25, 27))
    if canvas.item.text == "headlights":
        canvas.shape([(2, 5), (6, 5), (10, 0), (6, -5), (2, -5)], WHITE)
        canvas.shape([(3.2, 3.6), (5.6, 3.6), (8.4, 0), (5.6, -3.6), (3.2, -3.6)], (24, 25, 27))
        for y in (-4, -1.3, 1.3, 4):
            canvas.line([(-9, y), (-1, y)], WHITE, 0.8)
    else:
        canvas.line([(-5, 0), (-5, 3), (0, 6), (5, 3), (5, 0), (-5, 0)], WHITE, 1)
        for x in (-5, -1.7, 1.7, 5):
            canvas.line([(x, -2), (x * 1.6, -6)], WHITE, 0.8)


def draw_notice(canvas):
    canvas.box(0, 0, 267, 73, (15, 16, 17))
    canvas.text(0, 15, "NOMBRE MAXIMAL DE", 14, WHITE, bold=0.05)
    canvas.text(0, -15, "PERSONNES ADMISES : 4", 14, WHITE, bold=0.05)


def breaker_places(width=390, height=500):
    """Circuit breakers behind the window of the cabinet, from the middle of their board: (x, y, row, index)."""
    missing = {(0, 0), (0, 1), (0, 2), (0, 12), (0, 13), (0, 14), (1, 14)}
    for row in range(4):
        for index in range(15):
            if (row, index) not in missing:
                yield -width / 2 + 34 + index * (width - 68) / 14, height / 2 - 84 - row * 120, row, index


# Breakers of the second row that the game moves, by index: control name after "breaker_" and short printed name (ours).
NAMED_BREAKER_ROW = 1
NAMED_BREAKERS = (
    ("prepare", "Q-BA"), ("cab_lighting", "ECL"), ("converter", "CVS"), ("inverter_1", "OND 1"), ("inverter_2", "OND 2"),
    ("compressor", "COMP"), ("auxiliary_compressor", "COMP\nAUX"), ("track_brake", "FEM"), ("sanding", "SABL"),
    ("speed_control", "KVB"), ("signal_repetition", "RS"), ("vigilance", "VACMA"), ("doors", "PORTES"),
)  # fmt: skip
# Isolating switches that the game turns: (row, index) of the board, and control name.
MOVING_ISOLATING_SWITCHES = {(0, 0): "isolate_vigilance", (0, 1): "isolate_speed_control", (0, 2): "isolate_signal_repetition", (1, 5): "sanding_automatic"}


def draw_breakers(canvas):
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (206, 201, 184))
    for x, y, row, index in breaker_places():
        canvas.box(x, y + 40, 18, 44, (226, 223, 212), (112, 110, 102), 0.6)
        for line in range(3):
            canvas.box(x, y + 52 - line * 8, 11, 2, (92, 90, 84))
        if row == NAMED_BREAKER_ROW and index < len(NAMED_BREAKERS):
            name = NAMED_BREAKERS[index][1]
            size = min(3.4, 15.5 / 0.86 / max(map(len, name.split("\n"))))
            canvas.text(x, y + 23.5 + 2 * name.count("\n"), name, size)
        else:
            canvas.text(x, y + 23.5, f"D{row + 1}{index + 1:02}", 3.4)
        canvas.disc(x, y, 9.5, (120, 116, 106))
    for row in range(4):
        canvas.box(0, item.height / 2 - 14 - row * 120, item.width - 24, 1.2, (122, 118, 108))


def isolating_switch_places():
    for row in range(2):
        for index in range(7):
            if (row, index) != (1, 1):
                yield -192 + index * 64, 40 - row * 88, row, index


def draw_isolating_switches(canvas):
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (216, 211, 194))
    names = ("Z(IS)VACMA", "Z(IS)KVB", "Z(IS)DAAT", "Z(IS)PORTES", "Z(IS)FREIN", "Z(IS)DJ", "Z(IS)CLIM"), ("Z(IS)RAD", "", "Z(IS)PT1", "Z(IS)PT2", "Z(IS)CVS", "Z(IS)SABL", "BP(TEST)")
    for x, y, row, index in isolating_switch_places():
        canvas.box(x, y, 46, 42, (232, 230, 220), (150, 146, 134), 0.5)
        canvas.box(x, y + 31, 54, 13, PLATE, (120, 118, 110), 0.5)
        canvas.text(x, y + 31, names[row][index], min(5, 46 / len(names[row][index]) / 0.86))
        for angle, mark in ((-52, "N"), (52, "IS")):
            a, b = canvas.polar(20, angle)
            canvas.text(x + a, y + b, mark, 3.6)


def draw_memo(canvas):
    """SHEET OF REMINDERS, OUR OWN TEXT."""
    width, height = canvas.item.width, canvas.item.height
    canvas.box(0, 0, width, height, PAPER)
    canvas.text(0, height / 2 - 21, "AIDE-MEMOIRE", 5.6, bold=0.05)
    canvas.line([(-width / 2 + 10, height / 2 - 28), (width / 2 - 10, height / 2 - 28)], INK, 0.5)
    lines = (
        "PRISE DE SERVICE", "- ESSAI DE FREIN COMPLET", "- ESSAI VACMA ET RADIO", "- CONTROLE DES FEUX", "- NIVEAU DE SABLE", "",
        "AVANT DEPART", "- PORTES FERMEES, LAMPE ETEINTE", "- SIGNAL OUVERT, HEURE VERIFIEE", "- AUTORISATION DE DEPART RECUE", "",
        "CHANGEMENT DE CABINE", "- INVERSEUR AU NEUTRE", "- MANIPULATEUR RETIRE", "- FREIN D'IMMOBILISATION SERRE",
    )  # fmt: skip
    for index, line in enumerate(lines):
        is_title = line and line[0] != "-"
        canvas.text(-width / 2 + 11, height / 2 - 39 - index * 9.8, line, 3.7 if is_title else 3.3, (40, 44, 60), "lm", 0.04 if is_title else 0)


def draw_timetable(canvas):
    """Line SHEET WITH ITS COLUMNS LEFT TO FILL IN BY HAND: NO TIME THAT COULD CONTRADICT THE GAME."""
    width, height = canvas.item.width, canvas.item.height
    canvas.box(0, 0, width, height, PAPER)
    canvas.box(0, height / 2 - 20, width - 12, 12, (58, 84, 120))
    canvas.text(0, height / 2 - 20, "AVIGNON - PORT-BOU", 4.8, PAPER, bold=0.04)
    stations = (
        "AVIGNON", "TARASCON", "BEAUCAIRE", "NIMES", "LUNEL", "MONTPELLIER", "FRONTIGNAN", "SETE", "AGDE", "BEZIERS",
        "NARBONNE", "RIVESALTES", "PERPIGNAN", "ELNE", "ARGELES", "COLLIOURE", "PORT-VENDRES", "BANYULS", "CERBERE", "PORT-BOU",
    )  # fmt: skip
    left, top, pitch = -width / 2 + 6, height / 2 - 36, (height - 48) / len(stations)
    columns = (left, left + 62, left + 86, left + 110, width / 2 - 6)
    for x, name in zip(columns, ("GARE", "ARR.", "DEP.", "VOIE")):
        canvas.text(x + 2, top + 4.5, name, 2.9, anchor="lm", bold=0.04)
    for index, name in enumerate(stations):
        y = top - (index + 0.5) * pitch
        if index % 2 == 0:
            canvas.box(0, y, width - 12, pitch, (222, 226, 230))
        canvas.text(left + 2, y, name, 3.5, anchor="lm")
    for index in range(len(stations) + 1):
        canvas.line([(left, top - index * pitch), (-left, top - index * pitch)], GREY, 0.2)
    for x in columns:
        canvas.line([(x, top), (x, top - len(stations) * pitch)], GREY, 0.3)


def draw_extinguisher_label(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (232, 230, 222))
    canvas.box(0, 46, canvas.item.width, 26, (178, 24, 18))
    canvas.text(0, 46, "EXTINCTEUR", 7.4, PAPER, bold=0.05)
    canvas.text(0, 24, "POUDRE ABC - 6 KG", 5, bold=0.04)
    for index, line in enumerate(("1  DEGOUPILLER", "2  PERCUTER", "3  DIRIGER LE JET", "A LA BASE DES FLAMMES")):
        canvas.text(-30, 6 - index * 11, line, 4, anchor="lm")
    canvas.text(0, -48, "VERIFIER LA DATE DE CONTROLE", 3)


def draw_door_notice(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (236, 192, 26))
    canvas.box(0, 0, canvas.item.width - 4, canvas.item.height - 4, None, INK, 1)
    for index, line in enumerate(canvas.item.text.split("\n")):
        canvas.text(0, 7 - index * 14, line, 6.4, bold=0.05)


def label(name, panel, u, v, text, width=43, height=14, angle=0, lift=1.5):
    return Print(name, panel, u, v, width, height, lift, draw_label, text, angle, 9)


# Measured on photos; the texts too small to read are plausible codes.
PRINTS = [
    Print("main_reservoir", "left", 48, 200, 84, 84, 6, draw_main_reservoir, scale=8, outline="round"),
    Print("brake_pipe", "left", 122, 56, 106, 106, 6, draw_brake_pipe, scale=7.5, outline="round"),
    Print("brake_cylinder", "left", 118, -83, 76, 76, 6, draw_brake_cylinder, scale=8, outline="round"),
    Print("speed", "centre", -36, 46, 130, 130, 5, draw_speed, scale=7.5),
    Print("set_speed", "right", -111, -18, 88, 88, 5, draw_set_speed, scale=7.5),
    Print("voltage_scale", "right", -121, 96, 17, 82, -14, draw_voltage_scale, scale=12),
    Print("effort_scale", "right", -99, 96, 17, 82, -14, draw_effort_scale, scale=12),
    Print("indicators", "centre", 128, 45, 118, 132, 7, draw_indicators, scale=7),
    Print("kvb", "centre", *KVB, 186, 72, 6, draw_kvb, scale=7),
    Print("checker", "centre", -155, 39, 27, 27, 11, draw_checker, scale=6),
    Print("coupling", "centre", 139, -76, 54, 74, 1.5, draw_rotary, "Z-LI-COU|I|II", scale=9, outline="arch"),
    Print("brake_test", "left", 32, -93, 56, 74, 1.5, draw_rotary, "Z-TEST-F|S|0|D", scale=9, outline="arch"),
    Print("radio", "right", 33, 102, 160, 236, 8, draw_radio, scale=4.8),
    label("label_main_reservoir", "left", 46, 138, "MA-CP"),
    label("label_brake_pipe", "left", 119, -20, "MA-CG-RE"),
    label("label_brake_cylinder", "left", 118, -138, "MA-CF"),
    label("label_neutral", "left", -161, -129, "BP(N)F\nROBINET"),
    label("label_test_hold", "left", -39, -130, "BP(FIEF)"),
    label("label_checker", "centre", -151, 2, "BP(FC)DAAT", 40, 13),
    label("label_bars", "right", -111, 168, "AG-CA / I-EFF", 44, 13),
    label("label_close", "right", -137, -138, "BP(L)D"),
    label("label_open", "right", -61, -138, "BP(A)D"),
    label("label_alarm", "right", -10, -99, "BP(AL)\nALARME", 48, 18),
    label("label_lighting", "right", 71, -137, "RH-LP\nECLAIRAGE", 48, 17),
    label("label_doors_lamp", "outer_left", -31, 148, "LS(FP)\nPORTES", 45, 17),
    label("label_washer", "outer_left", -153, -43, "BP(LV)\nLAVE VITRE", 48, 16),
    Print("wiper", "outer_left", -153, -97, 54, 72, 1.5, draw_rotary, "Z-EV-LV|0|I|II", scale=9, outline="arch"),
    Print("switch_names", "outer_left", -7, -108, 184, 22, 9.6, draw_switch_names, scale=8),
    Print("door_plate_left", "outer_left", 1, 82, 37, 102, 1.5, draw_door_handle_plate, scale=7),
    Print("door_plate_right", "outer_right", 230, 272, 37, 102, 1.5, draw_door_handle_plate, scale=7),
    label("label_emergency", "desk", -483, -358, "BP(URG)\nURGENCE", 48, 17, 23),
    label("label_forced_release", "desk", -308, -292, "BP(CO)FP", 44, 14, -6),
    label("label_sanding", "desk", -391, -426, "BP-SA\nSABLAGE", 44, 16, 22),
    Print("brake_plate", "desk", -424, -258, 96, 140, 1.2, draw_brake_plate, angle=22, scale=5, outline="elbow"),
    label("label_whistle", "desk", 310, -200, "VV-AVER\nCOMM. AVERTISSEUR\nBP(AC-SF)", 50, 23, -3),
    Print("pantograph_plate", "desk", 428, -246, 131, 170, 6, draw_pantograph_plate, angle=-27, scale=5),
    label("label_pantograph", "desk", 380, -346, "Z-PT\nCOMM. PANTO", 46, 18, -27),
    Print("keyboard", "keyboard", 0, 0, 236, 128, 7, draw_keyboard, scale=5),
    Print("power_sticker", "rest", 146, -57, 24, 82, 0.6, draw_power_sticker, scale=10),
    Print("reverser_sticker", "rest", 150, 98, 24, 82, 0.6, draw_reverser_sticker, scale=10),
    Print("set_speed_sticker", "rest", -145, 23, 22, 82, 0.6, draw_set_speed_sticker, scale=10),
    Print("icon_cab_light", "rest_front", -104, 45, 30, 18, 0.8, draw_icon, "light", scale=10),
    Print("icon_headlights", "rest_front", 96, 45, 30, 18, 0.8, draw_icon, "headlights", scale=10),
    Print("notice", "overhead_right", 442, 170, 267, 73, 2, draw_notice, angle=6, scale=3.5, outline="corners"),
    Print("test_lamp", "overhead_left", -166, 92, 54, 74, 1.5, draw_rotary, "Z-ES|0|I", angle=-4, scale=7, outline="arch"),
    label("label_overhead_red", "overhead_left", -163, 140, "BP(ES)", angle=-4),
    label("label_key", "overhead_right", 217, 195, "Z(CO)RAD", 44, 13, 6),
    label("label_isolating", "overhead_right", 233, 26, "BP(URG)IS", 44, 13, 6),
    label("label_overhead_lamp", "overhead_right", 303, 36, "BP(CO)", 44, 13, 6),
    Print("climate_1", "overhead_right", 416, 82, 54, 74, 1.5, draw_rotary, "Z-CLIM-1|0|I|II", angle=6, scale=7, outline="arch"),
    Print("climate_2", "overhead_right", 473, 88, 54, 74, 1.5, draw_rotary, "Z-CLIM-2|-|0|+", angle=6, scale=7, outline="arch"),
    Print("isolating_switches", "cabinet", 0, 0, 480, 190, 1.5, draw_isolating_switches, scale=2.2),
    Print("memo", "left", -128, 92, 128, 186, 0.7, draw_memo, scale=4.5),
    Print("timetable", "rest", -14, -8, 148, 210, 0.7, draw_timetable, scale=4.6, angle=1.5),
    Print("extinguisher_label", "bulkhead", -700, -140, 78, 118, 1.6, draw_extinguisher_label, scale=4),
    Print("door_notice", "bulkhead", 0, -80, 150, 44, 43, draw_door_notice, "CABINE DE CONDUITE\nACCES INTERDIT", scale=4),
    Print("cupboard_notice", "bulkhead", 742, 250, 120, 40, 369.6, draw_door_notice, "APPAREILLAGE\n400 V", scale=4),
    Print("breakers", "breakers", 0, 0, 390, 500, 2, draw_breakers, scale=1.6),
]
PRINTS += [
    Print(f"kvb_{name.lower()}", "centre", KVB[0] + x, KVB[1] + KVB_BUTTON_ROW, 14, 14, KVB_CAP_TOP, draw_kvb_cap, name, scale=10)
    for name, x in KVB_BUTTONS.items() if name != "FC"
]  # fmt: skip
for panel, u, side in (("outer_left", -103, "GA"), ("outer_left", 42, "DR"), ("outer_right", -5, "GA"), ("outer_right", 98, "DR")):
    PRINTS.append(label(f"label_doors_{panel}_{side}", panel, u, -31 if panel == "outer_left" else 177, f"BP(AUT-OP-{side})\nAUTO. OUV. PORTES", 45, 14))
for panel, u, v in (("outer_left", -30, -31), ("outer_right", 46, 177)):
    PRINTS.append(label(f"label_doors_{panel}", panel, u, v, "BP(A-AUT-OP)\nANNUL. OUV. PORTES", 45, 14))


def packed(prints):
    """Left and top corner of every print on the image, in pixels: each in the free rectangle that it fills best."""
    places, free = {}, [(0, 0, *IMAGE_SIZE)]
    for item in sorted(prints, key=lambda item: (-max(item.height, item.width) * item.scale, item.name)):
        width, height = (math.ceil(length * item.scale) + GAP for length in (item.width, item.height))
        choices = [(min(x1 - x0 - width, y1 - y0 - height), x0, y0) for x0, y0, x1, y1 in free if x0 + width <= x1 and y0 + height <= y1]
        if not choices:
            raise ValueError(f"no room left on the image for {item.name}")
        _, left, top = min(choices)
        right, bottom = left + width, top + height
        places[item.name] = (left + GAP // 2, top + GAP // 2)
        cut = []
        for x0, y0, x1, y1 in free:
            if x0 >= right or x1 <= left or y0 >= bottom or y1 <= top:
                cut.append((x0, y0, x1, y1))
                continue
            pieces = ((x0, y0, left, y1), (right, y0, x1, y1), (x0, y0, x1, top), (x0, bottom, x1, y1))
            cut += [(a, b, c, d) for a, b, c, d in pieces if c > a and d > b]
        is_inside = lambda a, b: a != b and b[0] <= a[0] and b[1] <= a[1] and a[2] <= b[2] and a[3] <= b[3]
        cut = sorted(set(cut))
        free = [one for one in cut if not any(is_inside(one, other) for other in cut)]
    return places


PLACES = packed(PRINTS)


def texture_coordinates(node, position, centre, normal):
    """For assets/blender/optimize.py. Positions in the frame of the motor car, in millimetres."""
    offset = world((0, 0, 0))
    best = None
    for item in PRINTS:
        panel = PANELS[item.panel]
        if dot(normal, panel.w) < 0.9:
            continue
        u, v, w = panel.local(subtract(centre, offset))
        turn = math.radians(-item.angle)
        to_print = lambda a, b: ((a - item.u) * math.cos(turn) - (b - item.v) * math.sin(turn), (a - item.u) * math.sin(turn) + (b - item.v) * math.cos(turn))
        x, y = to_print(u, v)
        if abs(w - item.lift) < 0.4 and abs(x) <= item.width / 2 and abs(y) <= item.height / 2:
            best = item, to_print(*panel.local(subtract(position, offset))[:2])
    if best is None:
        raise ValueError(f"no print at {tuple(round(value) for value in centre)}")
    item, (x, y) = best
    left, top = PLACES[item.name]
    # Half a pixel inside, so that the neighbours never show.
    column = min(max((x + item.width / 2) * item.scale, 0.5), item.width * item.scale - 0.5)
    line = min(max((item.height / 2 - y) * item.scale, 0.5), item.height * item.scale - 0.5)
    return (left + column) / IMAGE_SIZE[0], (top + line) / IMAGE_SIZE[1]


if __name__ == "__main__":
    from PIL import Image

    image = Image.new("RGB", [size * OVERSAMPLING for size in IMAGE_SIZE], (60, 60, 60))
    for item in PRINTS:
        item.draw(Canvas(image, *PLACES[item.name], item))
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else OUTPUT
    image.resize(IMAGE_SIZE, Image.LANCZOS).save(output, optimize=True)
    print(f"{output}: {len(PRINTS)} prints")
