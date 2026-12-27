"""Draws the neutral default livery and the template for other liveries.

python assets/cad/z27500/livery.py

Needs Pillow. The projection is described in livery_projection.py. Colours are invented: no
operator, region or manufacturer uses this scheme.
"""

import math
from pathlib import Path

import side_layout as layout
from livery_projection import CAP_ORIGINS, IMAGE_SIZE, PANEL_HALF_WIDTH, SEAM_POSITION, cap_pixel, along_strip, side_start, strip_pixel
from PIL import Image, ImageDraw, ImageFont
from train_dimensions import *

OUTPUT = Path(__file__).resolve().parents[3] / "content-packs/vehicles/z27500"
OVERSAMPLING = 2
BODY = (198, 201, 202)
SKIRT = (98, 103, 107)
FAIRING = (150, 154, 156)
ROOF_CAP = (120, 124, 126)
ACCENT = (58, 100, 108)
BAND = (20, 22, 24)
SLOT = (34, 36, 37)
JOINT = (128, 132, 134)
TRAILER_MIDDLE = MOTOR_CAR_LENGTH + TRAILER_LENGTH / 2
HEIGHTS = [270, 420, 550, 740, 930, 1150, 1340, 1500, 1830, 2100, 2340, 2600, 2750, 2900, 3040, 3120, 3310, 3425, 3540, 3700, 3820, 3885, 3935]


class Strip:
    """One of the four strips, painted with distances from the nearest end of the train."""

    def __init__(self, draw, on_left, rear_half):
        self.draw = draw
        self.place = (int(rear_half) + (0 if on_left else 2), rear_half == on_left)
        # The second motor car is turned: its left side is the right side of the first one.
        self.motor_side = "left" if on_left != rear_half else "right"
        self.trailer_direction = -1 if rear_half else 1

    def point(self, along, z):
        x, y = strip_pixel(self.place, along, z)
        return x * OVERSAMPLING, y * OVERSAMPLING

    def motor(self, s):
        return SEAM_POSITION + s - CAB_SEAM

    def rows(self, low, high):
        return [low, *(z for z in HEIGHTS if low < z < high), high]

    def area(self, first, last, low, high, **style):
        """Area between two positions along the strip, each a number or a function of the height."""
        first, last = (edge if callable(edge) else (lambda z, value=edge: value) for edge in (first, last))
        rows = self.rows(low, high)
        points = [self.point(first(z), z) for z in rows] + [self.point(last(z), z) for z in reversed(rows)]
        self.draw.polygon(points, **style)

    def line(self, points, fill, width):
        self.draw.line([self.point(*point) for point in points], fill=fill, width=width)

    def motor_rectangles(self, rectangles):
        return [(self.motor(first), self.motor(last), low, high) for first, last, low, high in rectangles]

    def trailer_rectangles(self, rectangles):
        middle = self.motor(TRAILER_MIDDLE)
        result = []
        for first, last, low, high in rectangles:
            ends = sorted(middle + self.trailer_direction * value for value in (first, last))
            result.append((*ends, low, high))
        return result

    def doors(self):
        return self.motor_rectangles([layout.MOTOR_DOOR]) + self.trailer_rectangles([layout.TRAILER_DOOR])

    def windows(self):
        windows = self.motor_rectangles([*layout.motor_car_windows(self.motor_side), CAB_WINDOW])
        return windows + self.trailer_rectangles(layout.trailer_windows())

    def bands(self):
        return self.motor_rectangles(layout.motor_car_bands(self.motor_side)) + self.trailer_rectangles(layout.trailer_bands())

    def slots(self):
        return self.motor_rectangles(layout.motor_car_slots()) + self.trailer_rectangles(layout.trailer_slots())

    def joints(self):
        """Visible seams between body panels, as lines of (along, height)."""
        seam, corner = self.motor(CAB_SEAM), lambda z: along_strip(PANEL_HALF_WIDTH, 0, z)
        lines = [
            [(seam, z) for z in self.rows(930, 3935)],
            [(corner(1340), 1340), (self.motor(3550), 1340)],
            [(self.motor(2000), 1340), (self.motor(1950), 930), (self.motor(1700), 420)],
            [(self.motor(3550), FAIRING_BOTTOM), (self.motor(20770), FAIRING_BOTTOM)],
            [(self.motor(6350), 930), (self.motor(20770), 930)],
        ]
        # Lamp housing, pointed towards the rear.
        tip = lambda z: corner(z) + 1010 * math.sqrt(max(0, 1 - abs((z - 1690) / 200) ** 1.7))
        lines.append([(tip(z), z) for z in range(1490, 1891, 10)])
        lines.append([(corner(z), z) for z in self.rows(1475, 1860)])
        middle = self.motor(TRAILER_MIDDLE)
        lines.append([(middle - 7470, FAIRING_BOTTOM), (middle + 7470, FAIRING_BOTTOM)])
        for s in (11300, 13400, 18800):
            lines.append([(self.motor(s), z) for z in self.rows(930, FAIRING_BOTTOM)])
        for offset in (-5450, -1150, 1150, 5450):
            lines.append([(middle + offset, z) for z in self.rows(2450, FAIRING_BOTTOM)])
        for first, last, low, high in ((2450, 3120, 1500, 2440), (1500, 1780, 640, 900), (9200, 9700, 480, 800), (14500, 15100, 480, 800)):
            corners = [(first, low), (last, low), (last, high), (first, high), (first, low)]
            lines.append([(self.motor(s), z) for s, z in corners])
        return lines


def strips(draw):
    return [Strip(draw, on_left, rear_half) for on_left in (True, False) for rear_half in (False, True)]


def cap_outline(rear):
    ends = [(1700, -PANEL_HALF_WIDTH - 40), (1700, PANEL_HALF_WIDTH + 40), (3600, PANEL_HALF_WIDTH + 40), (3600, -PANEL_HALF_WIDTH - 40)]
    points = [cap_pixel(TRAIN_LENGTH - s if rear else s, x) for s, x in ends]
    return [(x * OVERSAMPLING, y * OVERSAMPLING) for x, y in points]


def default_livery():
    image = Image.new("RGB", [size * OVERSAMPLING for size in IMAGE_SIZE], BODY)
    draw = ImageDraw.Draw(image)
    end = 38000
    for strip in strips(draw):
        strip.area(-100, end, 240, 900, fill=SKIRT)
        strip.area(-100, end, 1010, 1100, fill=ACCENT)
        strip.area(strip.motor(CAB_SEAM), end, FAIRING_BOTTOM, 3935, fill=FAIRING)
        strip.area(lambda z: strip.motor(1900 + (z - 1830) * 0.42), strip.motor(4010), *HIGH_BAND, fill=BAND)
        for door in strip.doors():
            strip.area(*door, fill=ACCENT)
        for rectangle in strip.bands() + strip.windows():
            strip.area(*rectangle, fill=BAND)
        for slot in strip.slots():
            strip.area(*slot, fill=SLOT)
        for joint in strip.joints():
            strip.line(joint, JOINT, 2)
    for rear in (False, True):
        draw.polygon(cap_outline(rear), fill=ROOF_CAP)
    return image


def template():
    image = Image.new("RGB", [size * OVERSAMPLING for size in IMAGE_SIZE], (255, 255, 255))
    draw = ImageDraw.Draw(image)
    font = ImageFont.load_default(size=22 * OVERSAMPLING)
    names = ("Left side, M1 and R1", "Left side, R2 and M2", "Right side, M1 and R1", "Right side, R2 and M2")
    for strip, name in zip(strips(draw), names):
        front = lambda z: along_strip(0, 0, z)
        corner = lambda z: along_strip(PANEL_HALF_WIDTH, 0, z)
        side = lambda z: strip.motor(side_start(z))
        rear = strip.motor(layout.MOTOR_CAR_END)
        middle = strip.motor(TRAILER_MIDDLE)
        strip.area(front, rear, 420, 3885, outline=(0, 0, 0), width=3)
        strip.area(middle + layout.TRAILER_END, middle - layout.TRAILER_END, 420, 3885, outline=(0, 0, 0), width=3)
        for line in (corner, side):
            strip.line([(line(z), z) for z in strip.rows(420, 3885)], (60, 110, 200), 2)
        for rectangle in strip.slots():
            strip.area(*rectangle, outline=(170, 170, 170), width=1)
        for joint in strip.joints():
            strip.line(joint, (140, 140, 140), 2)
        for rectangle in strip.bands():
            strip.area(*rectangle, fill=(226, 226, 226), outline=(0, 0, 0), width=2)
        for rectangle in strip.windows():
            strip.area(*rectangle, fill=(180, 180, 180), outline=(0, 0, 0), width=2)
        for rectangle in strip.doors():
            strip.area(*rectangle, outline=(200, 60, 30), width=4)
        x, y = strip.point(strip.motor(9300), 1700)
        draw.text((x, y), name, fill=(0, 0, 0), font=font, anchor="mm")
    for rear, name in enumerate(("Roof cap M1", "Roof cap M2")):
        draw.polygon(cap_outline(bool(rear)), outline=(0, 0, 0), width=3)
        x, y = (value * OVERSAMPLING for value in CAP_ORIGINS[rear])
        draw.text((x + 340, y + 220), name, fill=(0, 0, 0), font=font, anchor="mm")
    notes = "Blue: edge of the front panel and end of the rounded corner. Red: doors. Dark grey: windows. Light grey: glossy black bands, not painted."
    draw.text((900 * OVERSAMPLING, 1900 * OVERSAMPLING), notes, fill=(0, 0, 0), font=font, anchor="lm")
    return image


if __name__ == "__main__":
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for name, image in (("livery", default_livery()), ("livery_template", template())):
        image.resize(IMAGE_SIZE, Image.LANCZOS).save(OUTPUT / f"{name}.png", optimize=True)
