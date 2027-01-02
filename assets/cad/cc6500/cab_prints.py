"""Dial faces and printed plates of the cab: `cab_prints.png`, and its yellow labels, which are finer: `cab_labels.png`.

python assets/cad/cc6500/cab_prints.py DIRECTORY

Everything is our own drawing: equipment codes as on the real desk, no brand, no logo.
"""

import math
import sys
from dataclasses import replace
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.cc6500.cab_frame import (  # noqa: E402
    BATTERY, CLOCK, CONTROLS, DIRECT_BRAKE, DRUM_LIFT, DRUM_RADIUS, DRUM_ROW, DRUM_SIDE, DRUM_WIDTH, EMERGENCY, GAUGES, HORN, KVB, KVB_BUTTONS, KVB_CAP_TOP, KVB_DRUMS, KVB_ROW, METER_HEIGHT, METER_V, METERS, NOTCHES, PANELS, PANTOGRAPH,
    RADIO_FLAPS, REPEATER, REPEATER_LIFT, SPEED_DIAL, WHEELS, dot,
)  # fmt: skip
from assets.cad.z27500 import cab_dials  # noqa: E402
from assets.cad.z27500.cab_dials import INK, WHITE, Canvas, Dial, Print, draw_kvb, draw_kvb_cap, packed  # noqa: E402

OVERSAMPLING = cab_dials.OVERSAMPLING
# By finish.
IMAGE_SIZES = {"cab_prints": (4096, 4096), "cab_labels": (4096, 2048)}
YELLOW, BLUE, FACE, CREAM, RED = (226, 196, 44), (104, 172, 204), (17, 18, 19), (196, 189, 150), (176, 34, 30)
SCALE_RADIUS = 189
DIALS = {"bar_10": Dial(225, 270, 10), "bar_6": Dial(225, 270, 6), "speed": Dial(251, 206, 200)}


def draw_gauge(canvas):
    dial, radius = DIALS[canvas.item.text], canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, FACE)
    canvas.scale_ring(dial, radius * 0.94, 0.1 if dial.end_value == 6 else 0.2, 0.5, 1, 1, radius * 0.14, radius * 0.67)
    canvas.line([canvas.polar(radius * 0.94, dial.angle(dial.end_value * k / 60)) for k in range(61)], WHITE, radius * 0.01)
    canvas.disc(0, 0, radius * 0.36, BLUE)
    canvas.disc(0, 0, radius * 0.17, FACE)
    canvas.text(0, -radius * 0.48, "bar", radius * 0.12, WHITE)
    canvas.box(0, -radius * 0.68, radius * 0.46, radius * 0.14, (186, 188, 184))
    canvas.text(0, -radius * 0.68, "CL 1", radius * 0.075, INK)


def draw_speed(canvas):
    """Face of the speed recorder, with its small clock."""
    dial, radius = DIALS["speed"], canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, FACE)
    for value in range(0, 201, 2):
        is_ten, is_five = value % 20 == 0, value % 10 == 0
        length = 0.13 if is_ten else 0.1 if is_five else 0.07
        angle = dial.angle(value)
        canvas.line([canvas.polar(radius * 0.93, angle), canvas.polar(radius * (0.93 - length), angle)], WHITE, 1.3 if is_five else 0.6)
        if is_ten and value:
            canvas.text(*canvas.polar(radius * 0.69, angle), str(value), radius * 0.1, WHITE, bold=0.02)
    canvas.text(0, radius * 0.38, "km/h", radius * 0.1, WHITE, bold=0.02)
    x, y, small_ = CLOCK[0] - SPEED_DIAL[0], CLOCK[1] - SPEED_DIAL[1], CLOCK[2]
    for k in range(60):
        turn = math.radians(6 * k)
        canvas.line([(x + small_ * math.sin(turn), y + small_ * math.cos(turn)), (x + small_ * (0.82 if k % 5 == 0 else 0.9) * math.sin(turn), y + small_ * (0.82 if k % 5 == 0 else 0.9) * math.cos(turn))], WHITE, 0.5 if k % 5 == 0 else 0.25)
    for k in (3, 6, 9, 12):
        turn = math.radians(30 * k)
        canvas.text(x + small_ * 0.64 * math.sin(turn), y + small_ * 0.64 * math.cos(turn), str(k), 3.6, WHITE)
    # Window of the paper strip below the scale.
    canvas.box(0, -radius * 0.66, radius * 1.25, radius * 0.3, (196, 198, 190))
    for k in range(9):
        canvas.line([(-radius * 0.6, -radius * (0.53 + 0.032 * k)), (radius * 0.6, -radius * (0.53 + 0.032 * k))], (120, 130, 120), 0.3)


def draw_meter(canvas):
    """Upright edgewise meter: its scale on the left, its bar on the right."""
    end, step, unit_ = canvas.item.text.split("|")
    end, step, height = float(end), float(step), canvas.item.height
    canvas.box(0, 0, canvas.item.width, height, FACE)
    low, room = -height / 2 + 7, height - 14
    canvas.box(-11.5, 0, 3, room, WHITE)
    for k in range(21):
        y = low + room * k / 20
        canvas.line([(-10, y), (-4 if k % 5 == 0 else -7, y)], WHITE, 0.6)
    count = round(end / step)
    for k in range(count + 1):
        canvas.text(1.5, low + room * k / count, f"{step * k:g}", 3.3, WHITE, bold=0.02)
    canvas.box(9.5, 0, 6, room, (34, 36, 37))
    canvas.text(1, low + room * 0.06 + 5, unit_, 5, WHITE)


def draw_battery(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, FACE)
    half = canvas.item.width / 2 - 7
    canvas.box(0, 11, 2 * half, 3.4, (216, 214, 200))
    for k in range(26):
        x = -half + 2 * half * k / 25
        canvas.line([(x, 9), (x, 4 if k % 5 == 0 else 6)], WHITE, 0.6)
        if k % 5 == 0:
            canvas.text(x, -1.4, str(5 * k), 3.6, WHITE)
    canvas.text(0, -11, "V", 4, WHITE)


def draw_yellow(canvas):
    """Yellow engraved plate with black letters, as everywhere on this desk."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, YELLOW, (90, 78, 20), 0.3)
    lines = item.text.split("\n")
    pitch = item.height / (len(lines) + 0.35)
    for index, text in enumerate(lines):
        size = min(pitch * 0.58, (item.width - 7) / max(len(text), 1) / 0.86)
        canvas.text(0, ((len(lines) - 1) / 2 - index) * pitch, text, size, INK, bold=0.02)
    for side in (-1, 1):
        canvas.disc(side * (item.width / 2 - 2), 0, 1, (150, 146, 130))


def arc_text(canvas, radius, angle, words, size, colour=WHITE, middle=(0, 0)):
    """Words along the near side of a ring, read by the driver: the angle counts from straight back, to the right."""
    step = size * 0.92 / radius
    first = math.radians(angle) - step * (len(words) - 1) / 2
    from PIL import Image, ImageDraw, ImageFont

    image = canvas.draw._image
    for k, letter in enumerate(words):
        turn = first + step * k
        x, y = canvas.at(middle[0] + radius * math.sin(turn), middle[1] - radius * math.cos(turn))
        pixels = size * canvas.scale * 1.4
        side = round(pixels * 2)
        glyph = Image.new("L", (side, side), 0)
        ImageDraw.Draw(glyph).text((side / 2, side / 2), letter, fill=255, font=ImageFont.load_default(size=pixels), anchor="mm")
        glyph = glyph.rotate(math.degrees(turn), resample=Image.BICUBIC)
        image.paste(colour, (round(x - side / 2), round(y - side / 2)), glyph)


def draw_traction(canvas):
    """Scale of the wheel, a mark every 10 degrees: the traction on the left, the brake on the right."""
    radius, middle = SCALE_RADIUS, canvas.item.v
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (24, 25, 26))
    place = lambda share, angle: (radius * share * math.sin(math.radians(angle)), -radius * share * math.cos(math.radians(angle)) - middle)
    canvas.line([place(0.98, angle) for angle in range(-50, 51, 2)], (190, 186, 150), 1)
    canvas.line([place(0.87, angle) for angle in range(-44, 45, 2)], WHITE, 0.8)
    for side in (-1, 1):
        canvas.shape([place(0.87, side * 50), place(0.89, side * 45), place(0.85, side * 45)], WHITE)
    for k, text in enumerate(("PR", "+", "STOP", "-", "0", "P", "-", "STOP", "+", "FR")):
        angle = -45 + 10 * k
        canvas.line([place(0.87, angle), place(0.895, angle)], WHITE, 0.8)
        arc_text(canvas, radius * 0.935, angle, text, 8, middle=(0, -middle))
    for angle, text in ((-22, "TRACTION"), (22, "FREINAGE")):
        arc_text(canvas, radius * 0.8, angle, text, 9, middle=(0, -middle))


def draw_repeater(canvas):
    """Disc of the numbers of the notches. Each comes to the foot of the disc when it turns."""
    radius = canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, CREAM)
    for k in range(NOTCHES + 1):
        angle = 7.2 * k
        arc_text(canvas, radius * 0.74, angle, str(k), 5 if k < 10 else 3.3, INK)
        turn = math.radians(angle)
        canvas.line([(radius * 0.84 * math.sin(turn), -radius * 0.84 * math.cos(turn)), (radius * 0.96 * math.sin(turn), -radius * 0.96 * math.cos(turn))], INK, 0.5)


def draw_digits(canvas):
    """The ten sides of a wheel of the KVB, 0 at the foot."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (214, 216, 210))
    for digit in range(10):
        y = (digit - 4.5) * DRUM_SIDE
        canvas.text(0, y, str(digit), 7, INK, bold=0.02)
        canvas.line([(-DRUM_WIDTH / 2, y + DRUM_SIDE / 2), (DRUM_WIDTH / 2, y + DRUM_SIDE / 2)], (90, 92, 90), 0.5)


def draw_wheels(canvas):
    """Front of the data panel of the KVB, without its wheels and its switch."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (17, 18, 19))
    for x, text in ((-70, "V"), (-36, "L"), (-3, "D")):
        canvas.text(x, 14, text, 4, WHITE, bold=0.03)
    canvas.box(-34.5, -4, 98, 23, None, (70, 72, 72), 0.5)
    for x, _ in KVB_DRUMS.values():
        canvas.box(x, DRUM_ROW, DRUM_WIDTH + 1.4, DRUM_SIDE + 2, (6, 6, 7))
        for y in (-8.2, 8.2):
            canvas.box(x, DRUM_ROW + y, 5, 2.2, (40, 41, 42), (120, 122, 120), 0.3)
    for x, text in ((56, "VO"), (72, "ME"), (88, "MA")):
        canvas.text(x, 14, text, 3.6, WHITE, bold=0.03)
        canvas.line([(x, 10), (x, 5)], WHITE, 0.6)
    for x in range(22, 48, 4):
        for y in range(-13, 12, 4):
            canvas.disc(x, y, 1.3, (4, 4, 4))


def draw_selector(canvas):
    """Small round scale of a lever on the side of the console."""
    radius = canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, (30, 31, 32))
    marks = canvas.item.text.split("|")
    title = marks.pop(0)
    canvas.text(-radius * 0.34, radius * 0.5, title, 5, WHITE, bold=0.02)
    for k, mark in enumerate(marks):
        angle = (50 + 80 * k / 2) if len(marks) == 3 else (20 + 150 * k / max(1, len(marks) - 1))
        canvas.text(*canvas.polar(radius * 0.72, angle), mark, 6.4 if len(marks) < 5 else 4, WHITE, bold=0.02)
    canvas.shape([(-radius * 0.1, -4), (radius * 0.4, 0), (-radius * 0.1, 4)], (190, 192, 190))


def draw_tumblers(canvas):
    """Names between both rows of switches, as on the desk of CC 6558. Two have a sign of a lamp instead."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (20, 24, 34))
    pitch, half = 27, item.height / 2
    at = lambda column: (column - 4) * pitch
    line = lambda *points: canvas.line(points, (214, 216, 212), 0.45)
    line((-4.5 * pitch, half - 0.4), (4.5 * pitch, half - 0.4), (4.5 * pitch, 0.4 - half), (-4.5 * pitch, 0.4 - half), (-4.5 * pitch, half - 0.4))
    line((-4.5 * pitch, 0), (4.5 * pitch, 0))
    for column in range(8):
        # One frame for both switches of the compressor, one for the projectors.
        line((at(column) + pitch / 2, half * (0.5 if column == 2 else 1)), (at(column) + pitch / 2, 0))
        if column != 5:
            line((at(column) + pitch / 2, 0), (at(column) + pitch / 2, -half))
    names = (
        (0, 6.4, "DISJONCTEUR"), (1, 9, "ENCLENCH."), (1, 4, "D.J."), (2.5, 9.6, "COMPRESSEUR"), (2, 4, "AUTO."), (3, 4, "DIRECT"), (5, 6.4, "CHAUFFAGE"), (6, 9, "VITRE"), (6, 4, "CHAUFFANTE"), (7, 9, "DEMARRAGE"), (7, 4, "SERIE"),
        (1, -10, "CABINE"), (2, -6.4, "PUPITRE"), (3, -4, "FANAL"), (3, -9, "GAUCHE"), (4, -9.6, "FANAL DROIT"), (5.5, -9, "PROJECTEURS"), (7.1, -3, "ANNUL."), (7, -6.6, "ALARME"), (7, -10.2, "VA"), (8, -4, "ESSAI"), (8, -9, "VA"),
    )  # fmt: skip
    for column, y, text in names:
        canvas.text(at(column), y, text, 2.9, WHITE, bold=0.02)
    for column, y in ((0, -6.4), (1, -4.6)):
        # A lamp and its rays.
        canvas.disc(at(column), y, 2, WHITE)
        for k in range(8):
            turn = math.tau * k / 8
            canvas.line([(at(column) + 2.6 * math.cos(turn), y + 2.6 * math.sin(turn)), (at(column) + 4 * math.cos(turn), y + 4 * math.sin(turn))], WHITE, 0.5)


def draw_radio(canvas):
    """Front of the radio from ground to train."""
    item = canvas.item
    half, top = item.width / 2, item.height / 2
    canvas.box(0, 0, item.width, item.height, (186, 188, 185))
    for x, width, text in ((-40, 32, "CANAL"), (22, 62, "TRAIN")):
        canvas.box(x, top - 27, width, 15, (12, 12, 13))
        canvas.text(x, top - 14, text, 3, INK)
    canvas.text(-58, top - 64, "RADIO", 3, INK)
    canvas.text(-58, top - 98, "VOLUME", 3, INK)
    for x, text in ((4, "E"), (34, "S"), (4, "C"), (34, "T")):
        y = top - (50 if text in "ES" else 78)
        canvas.box(x, y, 10, 9, (206, 196, 160), INK, 0.4)
        canvas.text(x, y, text, 4, INK)
    for row, keys in enumerate(("12345", "67890", "ABPWX")):
        for k, key in enumerate(keys):
            x, y = -12 + k * 13, top - 94 - row * 14
            canvas.box(x, y, 10, 10, (206, 196, 160), INK, 0.4)
            canvas.text(x, y, key, 4.4, INK)
    for k in range(5):
        canvas.box(-12 + k * 13, top - 136, 9, 8, (32, 34, 40))
    keys = (("APPEL\nREGU", YELLOW), ("APPEL\nGARE", YELLOW), ("APPEL\nMECAN", YELLOW))
    for k, (text, colour) in enumerate(keys):
        canvas.box(-36, top - 112 - 19 * k, 20, 16, colour, INK, 0.6)
        for j, word in enumerate(text.split("\n")):
            canvas.text(-36, top - 109 - 19 * k - 6 * j, word, 2.8, INK)
    for row in range(3):
        for k in range(3):
            colour = YELLOW if k == 0 or (row == 0 and k == 2) else (34, 35, 37) if k == 1 else (140, 30, 36)
            canvas.box(8 + k * 21, top - 156 - 17 * row, 19, 15, colour, INK, 0.6)
    canvas.box(half - 7, top - 110, 7, 60, (70, 140, 190))


def draw_selector_plate(canvas):
    """Yellow plate of the wipers and washers."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, YELLOW)
    canvas.text(8, 16, "SELECTEUR", 4.6, INK, bold=0.02)
    canvas.text(8, 9, "EV - LV", 4, INK)
    for side in (-1, 1):
        # Arrows from the middle to both places.
        curve = [(side * 31 * math.sin(math.radians(a)), 31 * math.cos(math.radians(a)) - 14) for a in range(50, 81, 5)]
        canvas.line(curve, INK, 1)
        x, y = curve[-1]
        canvas.shape([(x - 2, y + 1), (x + 2, y + 1), (x, y - 4)], INK)
    canvas.text(-32, -14, "G", 5, INK)
    canvas.text(33, -14, "G+D", 5, INK)


def draw_post_plate(canvas):
    """Plate of the cab: its number, both speed limits by gear, and who may ride."""
    item = canvas.item
    top = item.height / 2
    canvas.box(0, 0, item.width, item.height, CREAM)
    canvas.box(0, top - 18, 88, 22, (224, 222, 212))
    canvas.text(0, top - 18, "POSTE", 12, INK, bold=0.03)
    canvas.text(0, top - 62, "6530", 36, INK, bold=0.03)
    canvas.box(0, top - 138, 200, 92, (222, 219, 210))
    canvas.text(0, top - 104, "VITESSE LIMITE", 10, RED, bold=0.03)
    canvas.text(0, top - 134, "Reduction V  200 km/h", 11, RED, bold=0.02)
    canvas.text(0, top - 164, "Reduction M  100 km/h", 11, RED, bold=0.02)
    canvas.box(0, top - 222, 204, 50, (44, 54, 62))
    canvas.text(0, top - 212, "NOMBRE MAXIMAL DE", 10, WHITE)
    canvas.text(0, top - 232, "PERSONNES ADMISES : 3", 10, WHITE)


def draw_sheet(canvas):
    """What to do when a lamp lights. Layout as on the photos, words of our own."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (226, 226, 220), (120, 120, 116), 0.8)
    half, top = item.width / 2, item.height / 2
    canvas.text(0, top - 9, "MESURES A PRENDRE", 5, INK, bold=0.02)
    for row in range(5):
        y = top - 32 - row * (item.height - 36) / 5
        canvas.line([(-half, y + 15), (half, y + 15)], (120, 120, 116), 0.5)
        for k in range(1 if row < 2 else 2):
            canvas.box(-half + 14 + 17 * k, y, 14, 13, (20, 20, 20))
            canvas.text(-half + 14 + 17 * k, y, ("DJ", "URG", "PH1", "PH3", "PH5")[row] if k == 0 else ("", "", "PH2", "PH4", "PH6")[row], 4, (210, 60, 40) if row < 3 else (220, 180, 50))
        for k in range(3):
            canvas.line([(-half + 44, y + 7 - 6 * k), (half - (30 if k == 2 else 6), y + 7 - 6 * k)], (120, 120, 118), 0.9)


def draw_limits(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, YELLOW)
    top = canvas.item.height / 2
    for y, text, size in ((top - 9, "INTENSITES LIMITES", 5), (top - 18, "PAR MOTEUR", 5), (top - 36, "DERNIER CRAN : 1200 A", 3.8), (top - 46, "AUTRES CAS : 1000 A", 3.8)):
        canvas.text(0, y, text, size, INK, bold=0.01)


def draw_hand_brake(canvas):
    """Reminder about the hand brake, with a wheel and an axle."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, YELLOW)
    canvas.disc(-32, 14, 9, outline=INK, line=1.6)
    for k in range(3):
        canvas.line([(-32, 14), (-32 + 9 * math.sin(k * 2.09), 14 + 9 * math.cos(k * 2.09))], INK, 1.4)
    canvas.disc(24, 14, 10, INK)
    canvas.line([(4, 14), (44, 14)], INK, 2)
    canvas.line([(2, 2), (46, 2)], INK, 1.4)
    canvas.text(0, -9, "AVEZ-VOUS PENSE A DESSERRER", 4, INK, bold=0.02)
    canvas.text(0, -18, "LE(S) FREIN(S) A MAIN ?", 4.8, INK, bold=0.03)


def draw_plate(canvas):
    """Dark maker's plate of the recorder, its fields left blank."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (28, 29, 30), (170, 172, 168), 0.8)
    canvas.text(0, 9, "TACHYMETRE ENREGISTREUR", 3.4, WHITE)
    for y in (1, -7):
        canvas.box(6, y, 44, 5, (170, 172, 168))
    canvas.text(-26, 1, "TYPE", 2.8, WHITE)
    canvas.text(-26, -7, "No", 2.8, WHITE)


def draw_pantograph(canvas):
    """Ring of positions around the handle of the pantographs."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (34, 38, 44))
    for angle, text in ((70, "0"), (35, "AV"), (0, "AR"), (-35, "AV+AR")):
        canvas.text(*canvas.polar(31, angle), text, 5 if len(text) < 3 else 3.6, WHITE, bold=0.02)
        canvas.line([canvas.polar(25, angle), canvas.polar(22, angle)], WHITE, 0.8)


def label(name, panel, u, v, text, width=44, height=13, angle=0, lift=1.5):
    return Print(f"label_{name}", panel, u, v, width, height, lift, draw_yellow, text, angle, 16)


def on_desk(name, place, shift, text, width=44, height=13, panel="desk"):
    """Under a control of the desk: `shift` is how far towards the driver."""
    return label(name, panel, -place[0], place[1] - shift, text, width, height)


class ScalePrint(Print):
    """Piece of the disc of the wheel: a rectangle with its foot on the rim."""

    def outline_points(self):
        x, y = self.width / 2, self.height / 2
        reach = math.asin(x / SCALE_RADIUS)
        rim = [(SCALE_RADIUS * math.sin(reach * k / 20), -SCALE_RADIUS * math.cos(reach * k / 20) - self.v) for k in range(-20, 21)]
        return [*rim, (x, y), (-x, y)]


PRINTS = [
    Print("kvb", "gauges", *KVB, 172, 72, 4, draw_kvb, scale=14),
    Print("wheels", "gauges", *WHEELS, 190, 33, 5, draw_wheels, scale=14),
    *(Print(f"gauge_{name}", "gauges", u, v, 2 * (r - 9), 2 * (r - 9), 5, draw_gauge, dial, scale=11, outline="round") for (name, (u, v, r)), dial in zip(GAUGES.items(), ("bar_10", "bar_10", "bar_6"))),
    label("main", "gauges", -30, 24, "ROUGE: CP\nBLANCHE: RE", 46, 15), label("pipe", "gauges", 32, 32, "CONDUITE\nGENERALE", 46, 15), label("cylinder", "gauges", 112, 62, "CYLINDRES\nDE FREIN", 46, 15),
    *(Print(f"meter_{index}", "meters", u, METER_V, 32, METER_HEIGHT, 4, draw_meter, text, scale=10) for index, (u, text) in enumerate(zip(METERS, ("2|0.5|kV", "2|0.5|kA", "2|0.5|kA", "1|0.2|kA", "45|15|V")))),
    *(label(f"meter_{index}", "meters", u, 246, text, 47, 15) for index, (u, text) in enumerate(zip(METERS, ("UL\nVOLT. LIGNE", "A 11\nAMP. MOT. 1", "A 21\nAMP. MOT. 2", "AFR\nAMP. FR. RH", "UBAFR\nVOLT. BA FR")))),
    label("notches", "notches", 50, 268, "IP\nREPET. CRANS", 46, 15), label("battery", "notches", 30, 20, "V-BA\nBATTERIE", 42, 15),
    Print("battery", "notches", 0, 62, 96, 36, 6, draw_battery, scale=10),
    Print("speed", "speed", *SPEED_DIAL, 150, 150, 48, draw_speed, scale=10, outline="round"), Print("recorder", "speed", 0, 42, 78, 30, 48, draw_plate, scale=12),
    ScalePrint("traction", "console", 0, -139, 290, 102, 4.2, draw_traction, scale=8),
    Print("reverser", "console", 186, 74, 62, 62, 22, draw_selector, "AV  AR|AV|0|AR", scale=10, outline="round"), Print("shunt", "console", 190, -26, 62, 62, 22, draw_selector, "TR|0|1|2|3|4|5|6|7|8", scale=10, outline="round"),
    Print("tumblers", "switches", -26, 0, 243, 26, 3.6, draw_tumblers, scale=15),
    label("tumbler_on", "switches", 117, 28, "MARCHE\nARRET", 20, 26), label("tumbler_low", "switches", 117, -28, "MARCHE\nARRET", 20, 26),
    label("volume", "side_box", 20, -44, "VRT-SON-RSO", 50, 12),
    on_desk("surcharge", CONTROLS["screw_button"], 25, "BP(SUR)FPB\nSURCHARGE"), on_desk("socket", CONTROLS["socket"], -44, "ZFPB\nFR. PRINC. BOUT."), on_desk("flow", CONTROLS["big_flow"], 34, "BP(GD)FPB\nGRAND DEBIT", 48, 15),
    on_desk("apply", CONTROLS["brake"], 38, "SERRAGE"), on_desk("release", CONTROLS["brake"], -40, "MP-FPB\nDESSERRAGE"), on_desk("cut_out", CONTROLS["cut_out"], -27, "HVFEP\nISOL. F.E.P."), on_desk("rearm", CONTROLS["rearm"], 32, "BP-FEP\nREARMEMENT"),
    on_desk("alert", CONTROLS["alert"], 30, "TELECOM.\nALERTE", 36), on_desk("light", CONTROLS["desk_light"], 38, "RH(LP)\nLAMPES PUPITRE"), on_desk("acknowledge", CONTROLS["acknowledge"], 30, "BP(AC) SF", 42, 11),
    on_desk("emergency", EMERGENCY, 62, "SERRAGE\nD'URGENCE", panel="side_top"), label("direct_up", "side_top", -DIRECT_BRAKE[0] + 46, DIRECT_BRAKE[1] + 30, "FREIN DIRECT\nDESSERRAGE", 50, 15),
    label("direct_mid", "side_top", -DIRECT_BRAKE[0] - 46, DIRECT_BRAKE[1] + 4, "NEUTRE", 40, 11), label("direct_low", "side_top", -DIRECT_BRAKE[0], DIRECT_BRAKE[1] - 52, "SERRAGE", 42, 11),
    on_desk("horn", HORN, 52, "AVERTISSEUR", 48, 13, "table"), on_desk("pantograph", PANTOGRAPH, 92, "Z-PT\nPANTOGRAPHES", 48, 15, "table"),
    Print("pantograph", "table", -PANTOGRAPH[0], PANTOGRAPH[1], 84, 84, 15, draw_pantograph, scale=8, outline="round"),
    Print("radio", "radio", -106, 118, 148, 208, 9, draw_radio, scale=7), Print("selector", "radio", 118, 98, 86, 44, 3.6, draw_selector_plate, scale=9),
    *(label(f"lights_{name}", "radio", RADIO_FLAPS[name], 197, text, 45, 13) for name, text in (("left", "Z.FRG\nFEU ROUGE G"), ("room", "Z.LM\nSALLE DES MACHINES"), ("right", "Z.FRD\nFEU ROUGE D"))),
    Print("post_plate", "left_wall", 0, 0, 220, 300, 2, draw_post_plate, scale=4), Print("sheet", "post", -12, 60, 128, 176, 1.5, draw_sheet, scale=6), Print("limits", "post", 8, -96, 88, 72, 1.5, draw_limits, scale=8),
    Print("hand_brake", "pillar", 0, -60, 130, 62, 1.5, draw_hand_brake, scale=7),
]  # fmt: skip
# What moves with a part of cab_controls.py: the desk does not have it.
MOVING = [
    *(Print(f"kvb_{name.lower()}", "gauges", KVB[0] + x, KVB[1] + KVB_ROW, 14, 14, KVB_CAP_TOP, draw_kvb_cap, name, scale=18) for name, x in KVB_BUTTONS.items() if name != "FC"),
    Print("repeater", "notches", *REPEATER, 130, 130, REPEATER_LIFT, draw_repeater, scale=6, outline="round"),
]  # fmt: skip
# One image for the ten sides of every wheel of the KVB, see `digit_place`.
DIGITS = Print("digits", "gauges", 0, 0, DRUM_WIDTH, 10 * DRUM_SIDE, 0, draw_digits, scale=18)
# What the image has room for.
SHARE = 0.82
PRINTS, MOVING = ([replace(item, scale=item.scale if item.draw is draw_yellow else item.scale * SHARE) for item in items] for items in (PRINTS, MOVING))
DRAWN = [*PRINTS, *MOVING, DIGITS]
finish_of = lambda item: "cab_labels" if item.draw is draw_yellow else "cab_prints"


def placed():
    """Corner of each print on its image."""
    places, usual = {}, cab_dials.IMAGE_SIZE
    for finish, cab_dials.IMAGE_SIZE in IMAGE_SIZES.items():
        places |= packed([item for item in DRAWN if finish_of(item) == finish])
    cab_dials.IMAGE_SIZE = usual
    return places


PLACES = placed()


def digit_place(node, position, normal):
    """Place on the print of the digits of a corner of a wheel of the KVB."""
    panel, (shift, rest) = PANELS["gauges"], KVB_DRUMS[node]
    turn = math.atan2(dot(normal, panel.v), dot(normal, panel.w))
    digit = (rest + round(math.degrees(turn) / 36)) % 10
    u, v, w = panel.local(tuple(position))
    u, v, w = u - WHEELS[0] - shift, v - WHEELS[1] - DRUM_ROW, w - DRUM_LIFT + DRUM_RADIUS
    return u, (digit - 4.5) * DRUM_SIDE + v * math.cos(turn) - w * math.sin(turn)


def on_image(item, x, y):
    (left, top), (across, down) = PLACES[item.name], IMAGE_SIZES[finish_of(item)]
    # Half a pixel inside, so that the neighbours never show.
    column = min(max((x + item.width / 2) * item.scale, 0.5), item.width * item.scale - 0.5)
    row = min(max((item.height / 2 - y) * item.scale, 0.5), item.height * item.scale - 0.5)
    return (left + column) / across, (top + row) / down


def texture_coordinates(node, position, centre, normal):
    """For assets/blender/optimize.py. Positions in the axes of the locomotive, in millimetres."""
    if node in KVB_DRUMS:
        return on_image(DIGITS, *digit_place(node, position, normal))
    for item in [*PRINTS, *MOVING]:
        panel = PANELS[item.panel]
        if dot(normal, panel.w) < 0.9:
            continue
        turn = math.radians(-item.angle)
        to_print = lambda a, b: ((a - item.u) * math.cos(turn) - (b - item.v) * math.sin(turn), (a - item.u) * math.sin(turn) + (b - item.v) * math.cos(turn))
        u, v, w = panel.local(tuple(centre))
        x, y = to_print(u, v)
        if abs(w - item.lift) < 0.4 and abs(x) <= item.width / 2 and abs(y) <= item.height / 2:
            return on_image(item, *to_print(*panel.local(tuple(position))[:2]))
    raise ValueError(f"no print at {tuple(round(value) for value in centre)}")


if __name__ == "__main__":
    from PIL import Image

    for finish, size in IMAGE_SIZES.items():
        image = Image.new("RGB", [length * OVERSAMPLING for length in size], (60, 60, 60))
        for item in DRAWN:
            if finish_of(item) == finish:
                item.draw(Canvas(image, *PLACES[item.name], item))
        image.resize(size, Image.LANCZOS).save(Path(sys.argv[1]) / f"{finish}.png", optimize=True)
    print(f"{len(DRAWN)} prints")
