"""Draws the neutral default livery and the template for other liveries.

python assets/cad/z27500/livery.py [output folder [folder for the finish]]

The finish is what livery.painted is made of: where the dust dulls the paint.

Needs Pillow and NumPy. Joints, signs and small texts are part of the model: they stay sharp and go
with any livery. The projection is described in livery_projection.py. Colours are invented: no
operator, region or manufacturer uses this scheme.
"""

import math
import sys
from pathlib import Path

import numpy as np
import side_layout as layout
from livery_projection import CAP_ORIGINS, IMAGE_SIZE, PANEL_HALF_WIDTH, PIXELS_PER_MILLIMETRE, SEAM_POSITION, STRIP_MARGIN, STRIP_PITCH
from livery_projection import along_strip, cap_pixel, height_on_strip, side_start, strip_pixel
from PIL import Image, ImageDraw, ImageFont
from train_dimensions import *

OUTPUT = Path(__file__).resolve().parents[3] / "content-packs/vehicles/z27500"
OVERSAMPLING = 2
BODY = (196, 199, 200)
SKIRT = (84, 89, 93)
SKIRT_TOP = 905
FAIRING = (134, 139, 142)
ROOF_CAP = (142, 146, 148)
LAMP_HOUSING = (226, 228, 227)
NUMBER = (72, 77, 81)
ACCENT = (58, 100, 108)
BAND = (20, 22, 24)
SLOT = (34, 36, 37)
DUST = (112, 96, 78)
BRAKE_DUST = (84, 58, 40)
SOOT = (52, 50, 48)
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


def lamp_housing(strip):
    """Light almond around the lamps, from the middle of the front panel to its point on the side."""
    corner = lambda z: along_strip(PANEL_HALF_WIDTH, 0, z)
    tip = lambda z: corner(z) + 1010 * math.sqrt(max(0, 1 - abs((z - 1690) / 200) ** 1.7))
    rows = range(1476, 1893, 8)
    points = [strip.point(-100, z) for z in (1476, 1860)][::-1]
    points += [strip.point(tip(min(max(z, 1490), 1890)), z) for z in rows]
    strip.draw.polygon(points, fill=LAMP_HOUSING)


def noise(shape, cell, random):
    """Soft noise between 0 and 1. `cell` is the size of its spots in pixels, down and along."""
    rows, columns = (max(2, math.ceil(size / step) + 2) for size, step in zip(shape, cell))
    grid = Image.fromarray((random.random((rows, columns)) * 255).astype(np.uint8))
    return np.asarray(grid.resize(shape[::-1], Image.BICUBIC), dtype=np.float32) / 255


def layered_noise(shape, cell, random):
    return sum(noise(shape, (cell[0] / 2**k, cell[1] / 2**k), random) * 0.5 ** (k + 1) for k in range(3)) / 0.875


def fade(values, start, end):
    """0 at `start`, 1 at `end`, smooth between."""
    share = np.clip((values - start) / (end - start), 0, 1)
    return share * share * (3 - 2 * share)


def weathered(image):
    """Light use: dust thrown up from the track, brake dust near the bogies, rain marks, soot.
    Returns the image, and how much of the paint is covered."""
    random = np.random.default_rng(27500)
    pixels = np.asarray(image, dtype=np.float32).copy()
    covered = np.zeros(pixels.shape[:2], dtype=np.float32)
    rows = STRIP_PITCH - 12
    table = [(height_on_strip(z) * PIXELS_PER_MILLIMETRE, z) for z in range(3935, 239, -5)]
    heights = np.interp(np.arange(rows) - STRIP_MARGIN, *zip(*table))[:, None]
    ends = np.arange(IMAGE_SIZE[0], dtype=np.float32) / PIXELS_PER_MILLIMETRE
    for row in range(4):
        on_left, rear_half = row < 2, row % 2 == 1
        # Distance from the nearest end of the train, as in Strip.motor().
        along = (ends[::-1] if rear_half == on_left else ends)[None, :] - SEAM_POSITION + CAB_SEAM
        shape = (rows, IMAGE_SIZE[0])
        clouds, streaks = layered_noise(shape, (90, 240), random), layered_noise(shape, (255, 7), random)
        fine = noise(shape, (2, 2), random)
        grime = {
            DUST: fade(heights, 1100, 260) * (0.35 + 0.55 * clouds) * (0.75 + 0.5 * streaks) * 1.1,
            BRAKE_DUST: sum(
                np.exp(-(((along - pivot) / (1900 if motor else 1700)) ** 2)) for pivot, motor in ((MOTOR_PIVOT, True), (MOTOR_CAR_LENGTH, False), (TRAIN_LENGTH / 2, False))
            ) * fade(heights, 1500, 420) * (0.15 + 0.6 * clouds) * 0.7,
            SOOT: np.maximum(fade(heights, 2500, 3540) * fade(streaks, 0.52, 0.85) * 0.32, fade(heights, 3500, 3935) * (0.1 + 0.3 * clouds)),
        }  # fmt: skip
        band = pixels[row * STRIP_PITCH : row * STRIP_PITCH + rows]
        for colour, share in grime.items():
            share = np.broadcast_to(np.clip(share, 0, 0.8), shape)[..., None]
            band += (np.array(colour, dtype=np.float32) - band) * share
            under = covered[row * STRIP_PITCH : row * STRIP_PITCH + rows]
            under += (1 - under) * share[..., 0]
        band *= (0.985 + 0.03 * fine + 0.03 * (clouds - 0.5))[..., None]
    top = 4 * STRIP_PITCH - 12
    caps = pixels[top:]
    clouds = layered_noise(caps.shape[:2], (45, 60), random)
    caps += (np.array(SOOT, dtype=np.float32) - caps) * (0.1 + 0.16 * clouds)[..., None]
    covered[top:] = 0.2 + 0.4 * clouds
    return Image.fromarray(np.clip(pixels, 0, 255).astype(np.uint8)), covered


def save_finish(folder, livery, covered):
    """Images for assets/materials/pack_painted.py: clean paint shines, dust dulls it. livery.png
    still gives the colour. No relief: the slight waves of real sheets are too weak for its 8 bits."""
    size = (2048, 1024)
    dull = Image.fromarray((np.clip(covered, 0, 1) * 255).astype(np.uint8)).resize(size, Image.LANCZOS)
    roughness = 0.3 + 0.6 * np.asarray(dull, dtype=np.float32) / 255
    folder.mkdir(parents=True, exist_ok=True)
    livery.resize(size, Image.LANCZOS).save(folder / "livery_color.png")
    Image.new("RGB", size, (128, 128, 255)).save(folder / "livery_normal.png")
    finish = np.stack([np.ones_like(roughness), roughness, np.zeros_like(roughness)], axis=-1)
    Image.fromarray(np.clip(finish * 255, 0, 255).astype(np.uint8)).save(folder / "livery_orm.png")


def write_number(image, strip, number="27501"):
    """Number of the set on the front panel. Each strip holds half of the panel, and the middle of
    the panel moves along the strip with the height: the text is laid row by row."""
    scale = PIXELS_PER_MILLIMETRE * OVERSAMPLING
    font = ImageFont.load_default(size=round(250 * scale))
    width, height = round(1000 * scale) // 2 * 2, round(240 * scale)
    drawing = Image.new("L", (width, height))
    ImageDraw.Draw(drawing).text((width / 2, height / 2), number, fill=255, font=font, anchor="mm", stroke_width=2)
    is_first_half = strip.point(0, 1690)[0] > strip.point(1000, 1690)[0]
    for row in range(height):
        z = 1690 + (height / 2 - row) / scale
        middle, y = (round(value) for value in strip.point(along_strip(0, 0, z), z))
        half = drawing.crop((0, row, width // 2, row + 1) if is_first_half else (width // 2, row, width, row + 1))
        image.paste(NUMBER, (middle - width // 2 if is_first_half else middle, y), half)


def default_livery():
    image = Image.new("RGB", [size * OVERSAMPLING for size in IMAGE_SIZE], BODY)
    draw = ImageDraw.Draw(image)
    end = 38000
    for strip in strips(draw):
        strip.area(-100, end, 240, SKIRT_TOP, fill=SKIRT)
        strip.area(strip.motor(CAB_SEAM), end, 1108, 1150, fill=ACCENT)
        strip.area(strip.motor(CAB_SEAM), end, FAIRING_BOTTOM, 3935, fill=FAIRING)
        strip.area(lambda z: strip.motor(1900 + (z - 1830) * 0.42), strip.motor(4010), *HIGH_BAND, fill=BAND)
        lamp_housing(strip)
        for door in strip.doors():
            strip.area(*door, fill=ACCENT)
        for rectangle in strip.bands() + strip.windows():
            strip.area(*rectangle, fill=BAND)
        for slot in strip.slots():
            strip.area(*slot, fill=SLOT)
        write_number(image, strip)
    for rear in (False, True):
        draw.polygon(cap_outline(rear), fill=ROOF_CAP)
    return weathered(image.resize(IMAGE_SIZE, Image.LANCZOS))


def template():
    image = Image.new("RGB", [size * OVERSAMPLING for size in IMAGE_SIZE], (255, 255, 255))
    draw = ImageDraw.Draw(image)
    font = ImageFont.load_default(size=33 * OVERSAMPLING)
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
        draw.text((x + 510, y + 330), name, fill=(0, 0, 0), font=font, anchor="mm")
    notes = "Blue: edge of the front panel and end of the rounded corner. Red: doors. Dark grey: windows. Light grey: glossy black bands, not painted."
    draw.text((1350 * OVERSAMPLING, 2850 * OVERSAMPLING), notes, fill=(0, 0, 0), font=font, anchor="lm")
    return image


if __name__ == "__main__":
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else OUTPUT
    folder.mkdir(parents=True, exist_ok=True)
    livery, covered = default_livery()
    livery.save(folder / "livery.png", optimize=True)
    if len(sys.argv) > 2:
        save_finish(Path(sys.argv[2]), livery, covered)
    template().resize(IMAGE_SIZE, Image.LANCZOS).save(folder / "livery_template.png", optimize=True)
