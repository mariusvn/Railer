"""Dial faces, labels and printed plates of the cab: one image, `cab_prints.png`.

python assets/cad/bb26000/cab_prints.py IMAGE.png

Everything is our own drawing: equipment codes as on the real desk, no brand, no logo.
"""

import math
import sys
from dataclasses import replace
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb26000.cab_frame import (  # noqa: E402
    GAUGES, INDICATOR_COLUMNS, INDICATOR_ROWS, INDICATORS, KVB, KVB_BUTTONS, KVB_CAP_TOP, KVB_ROW, PANELS, SPEED_DIAL, STRIPS, dot,
)  # fmt: skip
from assets.cad.bb26000.cab_small_parts import DRUM_RADIUS, DRUM_V, DRUM_W, DRUM_WIDTH, DRUMS, lamp_squares  # noqa: E402
from assets.cad.z27500 import cab_dials  # noqa: E402
from assets.cad.z27500.cab_dials import INK, WHITE, Canvas, Dial, Print, draw_kvb, draw_kvb_cap, packed  # noqa: E402

IMAGE_SIZE, OVERSAMPLING = cab_dials.IMAGE_SIZE, cab_dials.OVERSAMPLING
YELLOW, LIME, BLUE = (222, 206, 60), (196, 222, 26), (112, 176, 200)
DIALS = {"bar_10": Dial(225, 270, 10), "bar_6": Dial(225, 270, 6), "speed": Dial(246, 228, 200)}


def draw_gauge(canvas):
    dial = DIALS[canvas.item.text]
    radius = canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, (18, 19, 20))
    step = 0.1 if dial.end_value == 6 else 0.2
    canvas.scale_ring(dial, radius * 0.94, step, 0.5, 1, 1, radius * 0.15, radius * 0.66)
    canvas.disc(0, 0, radius * 0.36, BLUE)
    canvas.disc(0, 0, radius * 0.19, (18, 19, 20))
    canvas.text(0, -radius * 0.5, "bar", radius * 0.12, WHITE)
    canvas.box(0, -radius * 0.7, radius * 0.4, radius * 0.13, (176, 178, 174))
    canvas.text(0, -radius * 0.7, "CL 1", radius * 0.075, INK)


def draw_speed(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (24, 25, 26))
    dial = DIALS["speed"]
    canvas.centre = canvas.at(0, -12)
    for value in range(0, 201, 5):
        length, width = (7, 0.9) if value % 50 == 0 else (5, 0.7) if value % 10 == 0 else (3, 0.5)
        angle = dial.angle(value)
        canvas.line([canvas.polar(39, angle), canvas.polar(39 - length, angle)], WHITE, width)
        if value % 50 == 0:
            canvas.text(*canvas.polar(26.5, angle), str(value), 4.4, WHITE, bold=0.02)
    arc = [canvas.polar(39, dial.angle(200 * k / 80)) for k in range(81)]
    canvas.line(arc, WHITE, 0.4)
    canvas.text(0, 12, "km/h", 4.4, WHITE, bold=0.02)


def draw_clock(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (24, 25, 26))
    for index in range(60):
        angle = index * 6
        length = 6.5 if index % 5 == 0 else 5
        canvas.line([canvas.polar(33, angle), canvas.polar(33 - length, angle)], WHITE, 1.3 if index % 5 == 0 else 0.7)
    for text, angle in (("12", 0), ("3", 90), ("6", 180), ("9", 270)):
        canvas.text(*canvas.polar(21.5, angle), text, 4.2, WHITE)


def draw_strip(canvas):
    name, end, unit = canvas.item.text.split("|")
    height = canvas.item.height
    canvas.box(0, 0, canvas.item.width, height, (30, 31, 32))
    canvas.box(-2.2, 0, 5.4, height - 8, (12, 12, 13))
    for index in range(21):
        y = -height / 2 + 6 + index * (height - 12) / 20
        canvas.line([(1.4, y), (4.6 if index % 5 == 0 else 3, y)], WHITE, 0.5)
    canvas.text(4.2, height / 2 - 3, end, 2.4, WHITE)
    canvas.text(4.2, -height / 2 + 3, "0", 2.4, WHITE)
    canvas.text(-3.4, height / 2 - 2.4, unit, 2.2, YELLOW)


def draw_indicators(canvas):
    """Dark frame of the lamp box. Each lamp is a part of its own, laid over it."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (14, 14, 15))
    for y in INDICATOR_ROWS:
        for x in INDICATOR_COLUMNS:
            canvas.box(x, y, 20, 18, (24, 23, 24), (46, 45, 45), 0.4)


def draw_square(canvas):
    """A lamp of the box, off."""
    name = canvas.item.text
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (27, 26, 27))
    canvas.text(0, 0, name, 3.4 if len(name) < 5 else 2.8, (92, 76, 73))


def draw_digits(canvas):
    """Ten faces of a drum, side by side."""
    item, step = canvas.item, canvas.item.width / 10
    canvas.box(0, 0, item.width, item.height, (26, 27, 28))
    for digit in range(10):
        canvas.text(-item.width / 2 + (digit + 0.5) * step, 0, str(digit), 7, WHITE, bold=0.03)


def draw_small(canvas):
    """Black engraved plate with yellow letters, as everywhere on this desk."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (20, 21, 22))
    lines = item.text.split("\n")
    pitch = item.height / (len(lines) + 0.35)
    for index, line in enumerate(lines):
        size = min(pitch * 0.62, (item.width - 3) / max(len(line), 1) / 0.86)
        canvas.text(0, ((len(lines) - 1) / 2 - index) * pitch, line, size, YELLOW, bold=0.02)


def draw_speed_box(canvas):
    """Front of the digital speedometer, off: its figures belong to a function that the engine does not have."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (22, 23, 24))
    canvas.box(-2, 6, 124, 46, (11, 13, 14), (48, 50, 51), 0.6)
    for x, text in ((-78, "-"), (78, "+")):
        canvas.draw.ellipse([*canvas.at(x - 9, 14 + 13), *canvas.at(x + 9, 14 - 13)], fill=(224, 226, 224))
        canvas.box(x, 14, 9, 2.4, INK)
        if text == "+":
            canvas.box(x, 14, 2.4, 9, INK)
    canvas.draw.ellipse([*canvas.at(-8, -26 + 4), *canvas.at(8, -26 - 4)], fill=(206, 214, 220))
    for x in (-22, 22):
        canvas.disc(x, -26, 3, (58, 60, 60))


def draw_wheels(canvas):
    """Settings of the train for the speed control: length, brakes, deceleration."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (17, 18, 19))
    for x, text in ((-70, "V"), (-36, "L"), (-4, "D")):
        canvas.text(x, 13, text, 4, WHITE, bold=0.03)
    for x, _ in DRUMS.values():
        canvas.box(x, -4, 10, 18, (4, 4, 4), (70, 72, 72), 0.4)
    for x, text in ((56, "VO"), (72, "ME"), (88, "MA")):
        canvas.text(x, 13, text, 3.6, WHITE, bold=0.03)
        canvas.line([(x, 9), (x, 3)], WHITE, 0.8)
    for x in range(26, 46, 4):
        for y in range(-11, 8, 4):
            canvas.disc(x, y, 1.1, (4, 4, 4))


def draw_grid(canvas):
    """Holes of a loudspeaker, in a hexagon."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (46, 45, 43))
    for row in range(-4, 5):
        count = 9 - abs(row)
        for index in range(count):
            canvas.disc((index - (count - 1) / 2) * 9.6, row * 8.3, 3.7, (8, 8, 8), (30, 29, 28), 0.5)


def draw_intensity(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (16, 17, 18))
    canvas.box(0, 0, canvas.item.width - 14, canvas.item.height - 9, LIME)
    half = (canvas.item.width - 20) / 2
    for y in (4, 1):
        canvas.line([(-half, y), (half - 14, y + 3)], INK, 0.4)
    canvas.shape([(half - 9, -8), (half, -8), (half - 3, 7)], INK)
    canvas.text(28, -5.4, "INTENSITE", 4, INK)


def draw_round(canvas):
    """Position of the wheel, seen through a round hole of the console."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (24, 25, 26))
    canvas.disc(-4, 0, 6.5, LIME)
    canvas.line([(-4, 0), (17, 0)], LIME, 2.4)
    canvas.shape([(-24, -14), (-15, -11), (-17, -5), (-25, -7)], LIME)


def draw_gate(canvas):
    """Plate of the brake lever: neutral, release, running, application."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (22, 23, 24))
    for x, y, text in ((14, 22, "D"), (28, 14, "N"), (28, 0, "M"), (14, -14, "S"), (28, -24, "S")):
        canvas.text(x, y, text, 5.6, YELLOW, bold=0.03)
    canvas.line([(20, 22), (20, -22)], YELLOW, 1)
    canvas.line([(20, 14), (24, 14)], YELLOW, 1)
    canvas.line([(20, 0), (24, 0)], YELLOW, 1)


def draw_direct(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (22, 23, 24))
    canvas.text(27, 20, "D", 5.6, YELLOW, bold=0.03)
    canvas.text(27, -20, "S", 5.6, YELLOW, bold=0.03)
    canvas.line([(27, 13), (27, -13)], YELLOW, 1)


def draw_rotary_plate(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (26, 27, 29))
    for centre, marks in ((-62, (("O", -52), ("N", -18), ("PMG", 18), ("S", 52))), (62, (("O", -40), ("1,5kV", 0), ("25kV", 40)))):
        for text, angle in marks:
            turn = math.radians(180 - angle)
            canvas.text(centre + 45 * math.sin(turn), 6 + 45 * math.cos(turn), text, 5 if len(text) < 3 else 3.6, YELLOW, bold=0.02)


def draw_volume(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (22, 23, 24))
    for index in range(6):
        angle = -80 + index * 34
        canvas.line([canvas.polar(25, angle), canvas.polar(20, angle)], WHITE, 0.8)
        canvas.text(*canvas.polar(28, angle), str(index), 4, WHITE)


def draw_radio(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (28, 29, 31))
    orange = (214, 122, 40)
    for x, y, colour in ((-46, 6, orange), (-30, 6, orange), (-14, 6, orange), (-14, 24, orange), (4, 6, WHITE), (22, 14, WHITE), (-46, -16, WHITE), (-30, -16, WHITE), (-14, -16, WHITE), (4, -16, WHITE)):
        canvas.box(x, y, 13, 15, outline=colour, line=0.8)
        canvas.line([(x - 3, y), (x + 3, y)], colour, 0.9)
    canvas.disc(54, 14, 17, (60, 14, 12))


def draw_post(canvas):
    """Number, speed limit and brake letter painted on the corner post."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (126, 138, 146))
    canvas.text(0, 120, "26165", 32, INK, bold=0.03)
    canvas.text(0, 78, "VITESSE LIMITE", 13, INK, bold=0.01)
    canvas.text(0, 46, "200 Km/h", 15, INK, bold=0.02)
    canvas.disc(0, -40, 48, outline=INK, line=5)
    canvas.line([(-14, -66), (-6, -14)], INK, 7)
    canvas.line([(22, -14), (-8, -44), (18, -66)], INK, 7)


def draw_sheet(canvas):
    """Reminder of what to do in case of a failure. Layout as on the photos, words of our own."""
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (232, 232, 224), (150, 150, 144), 0.8)
    half, top = canvas.item.width / 2 - 8, canvas.item.height / 2
    canvas.box(0, top - 14, 2 * half, 18, None, INK, 0.6)
    canvas.text(0, top - 11, "INCIDENTS DEMANDANT", 4.6, INK)
    canvas.text(0, top - 19, "UNE MESURE IMMEDIATE", 4.6, INK)
    for index in range(6):
        y = top - 42 - index * 27
        if y < -top + 12:
            break
        canvas.box(-half + 16, y, 26, 16, (28, 28, 30) if index < 2 else None, INK, 0.5)
        if index < 2:
            canvas.text(-half + 16, y, "STOP" if index else "ALERTE", 4, (206, 60, 40))
        for line in range(3):
            canvas.line([(-half + 40, y + 6 - line * 6), (half - (14 if line == 2 else 2), y + 6 - line * 6)], (120, 120, 118), 0.8)


def draw_failure(canvas):
    canvas.box(0, 0, canvas.item.width, canvas.item.height, (20, 20, 20))
    canvas.text(0, 68, "MALAISE DU CONDUCTEUR", 5.4, YELLOW, bold=0.02)
    canvas.text(0, 58, "POUR ARRETER LE TRAIN", 4.2, YELLOW)
    canvas.disc(-22, 20, 20, outline=YELLOW, line=1.4)
    canvas.line([(-60, -2), (60, -2), (48, 34), (8, 34)], YELLOW, 1.4)
    for index, text in enumerate(("APPUYER A FOND SUR", "UN BOUTON ROUGE", "PUIS BAISSER LES", "PANTOGRAPHES")):
        canvas.text(8, -20 - index * 14, text, 5, YELLOW)
    for y, text in ((-26, "1"), (-54, "2")):
        canvas.disc(-58, y, 7, outline=YELLOW, line=1.2)
        canvas.text(-58, y, text, 6, YELLOW)


def small(name, panel, u, v, text, width=44, height=15, angle=0):
    return Print(f"label_{name}", panel, u, v, width, height, 1.5, draw_small, text, angle, 12)


PRINTS = [
    Print("grid_left", "speaker_left", 0, 218, 92, 82, 0.6, draw_grid, scale=5.5),
    Print("grid_right", "speaker_right", 0, 212, 92, 82, 0.6, draw_grid, scale=5.5),
    Print("clock", "speaker_left", 0, 112, 74, 74, 4, draw_clock, scale=9),
    small("lamp_white", "speaker_left", -30, 18, "BP(LI)\nECLAIR PUPITRE"), small("lamp_test", "speaker_left", 30, 18, "BP(TEST)\nESSAI LAMPES"),
    *(Print(f"gauge_{name}", "gauges", u, v, 2 * (r - 9), 2 * (r - 9), 5, draw_gauge, dial, scale=13, outline="round") for (name, (u, v, r)), dial in zip(GAUGES.items(), ("bar_10", "bar_6", "bar_10"))),
    small("man_cp", "gauges", 78, 158, "MAN-CP-RE", 40, 9), small("man_cf", "gauges", 3, 59, "MAN-CYL-F", 40, 9),
    small("isolate", "gauges", -84, 7.5, "BP(IS)CP\nARMEMENT", 46, 12), small("pbl", "gauges", -28, 7.5, "Z(IS)PBL\nREARMEMENT", 46, 12), small("neutral", "gauges", 28, 7.5, "LS(S)\nSURCHARGE", 46, 12), small("train_line", "gauges", 82, 7.5, "LS(N)\nTEMOIN NEUTRE", 46, 12),
    Print("indicators", "kvb", *INDICATORS, 188, 92, 7, draw_indicators, scale=9),
    Print("kvb", "kvb", *KVB, 172, 72, 4, draw_kvb, scale=11),
    Print("wheels", "kvb", 0, 28, 196, 34, 5, draw_wheels, scale=11),
    Print("speed_box", "speed", 0, 146, 184, 78, 20, draw_speed_box, scale=8),
    *(Print(f"strip_{index}", "switches", u, 205, 15, 92, 1.4, draw_strip, text, scale=16) for index, (u, text) in enumerate(zip(STRIPS, ("U|2|kV", "F|320|kN", "I1|2|kA", "I2|2|kA")))),
    Print("speed_dial", "switches", *SPEED_DIAL, 92, 92, 4, draw_speed, scale=13),
    *(small(f"switch_{index}", "switches", -92 + index * 32, 106, text, 30, 12) for index, text in enumerate(("Z(PT)", "BL(DJ)", "Z(EN)DJ", "BL(CP)", "BL(VE)"))),
    *(small(f"switch_low_{index}", "switches", -28 + index * 32, 24, text, 30, 12) for index, text in enumerate(("Z(CH)", "Z(LI)", "Z(BV)"))),
    small("set_speed", "switches", 88, 92, "Z(VI)", 40, 11),
    Print("intensity", "lid_front", 0, 0, 176, 28, 1.6, draw_intensity, scale=10),
    Print("round_left", "console", 124, 10, 56, 38, 6.2, draw_round, scale=9, outline="round"), Print("round_right", "console", 118, -72, 56, 38, 6.2, draw_round, scale=9, outline="round"),
    Print("gate", "desk", -893, 7436, 84, 66, 2, draw_gate, scale=9, angle=18), Print("direct", "desk", -1010, 7322, 84, 66, 2, draw_direct, scale=9, angle=26),
    small("emergency", "desk", -1086, 7116, "BP(URG)\nURGENCE", 50, 16, 30), small("gauge_big", "desk", -905, 7530, "BP(GD)\nGRAND DEBIT", 46, 15, 10),
    small("acknowledge", "desk", -168, 7250, "BP(AC)SF\nACQUITTEMENT", 52, 16, -14), small("horn", "desk", -108, 7362, "VA-AVER\nAVERTISSEUR", 52, 16, -20),
    Print("rotary_plate", "desk", 104, 7176, 262, 116, 3, draw_rotary_plate, scale=5, angle=-30),
    small("direction", "desk", 32, 7098, "Z-LB  DJ", 52, 13, -30), small("pantograph", "desk", 138, 7036, "Z-PT  PANTO", 52, 13, -30),
    *(small(f"low_{index}", "low_left", -126 + index * 33, 98, text, 32, 14) for index, text in enumerate(("Z-LI\nCABINE", "Z-LM\nMACHINE", "Z-LFR\nF.ROUGE", "Z-CH\nCABINE", "Z-LF\nFANAUX", "Z-LP\nPHARES", "Z-DES\nDESEMB"))),
    small("sanding", "low_left", 134, 119, "BP-SA\nSABLAGE", 48, 12), small("sanding_off", "low_left", 134, 46, "BP(A)SA\nANNUL SABLAGE", 48, 16), small("brake_slide", "low_left", 134, -30, "BP(D)F\nDESSER FREIN", 48, 16),
    small("volume_kvb", "low_left", -118, 2, "VR(SON)KVB", 52, 13), small("volume_radio", "low_left", -118, -68, "VR(SON)RAD", 52, 13),
    Print("volume_1", "low_left", -62, 4, 62, 62, 1, draw_volume, scale=6, outline="round"), Print("volume_2", "low_left", -62, -66, 62, 62, 1, draw_volume, scale=6, outline="round"),
    small("heating", "low_right", -72, 78, "RH-TAC\nCHAUF CABINE", 58, 17), Print("heating_scale", "low_right", -72, 14, 92, 92, 1, draw_volume, scale=5, outline="round"),
    Print("radio", "low_right", 62, 22, 150, 76, 3, draw_radio, scale=6), small("foot", "low_right", -140, 44, "Z-EV\nLAVE GLACE", 46, 16),
    Print("post", "post", 0, 150, 200, 330, 1, draw_post, scale=3.6), Print("sheet", "post", 4, -140, 150, 210, 2, draw_sheet, scale=5),
    Print("failure", "post_middle", 0, 0, 132, 176, 1.5, draw_failure, scale=6),
]  # fmt: skip
PRINTS += [Print(f"kvb_{name.lower()}", "kvb", KVB[0] + x, KVB[1] + KVB_ROW, 14, 14, KVB_CAP_TOP, draw_kvb_cap, name, scale=12) for name, x in KVB_BUTTONS.items() if name != "FC"]
PRINTS += [Print(f"square_{node}", "kvb", u, v, 19, 17, 7.6, draw_square, name, scale=12) for node, name, u, v in lamp_squares()]
# Out of reach of every face: only the drums use it.
PRINTS.append(Print("digits", "kvb", 0, 0, 10 * DRUM_WIDTH, 2 * DRUM_RADIUS * math.tan(math.pi / 10), -1000, draw_digits, scale=16))
# Carried by parts of their own, not by the desk.
ON_PARTS = {item.name for item in PRINTS if item.name == "digits" or item.name.startswith(("square_", "kvb_"))}


# What the image has room for.
PRINTS = [replace(item, scale=item.scale * 0.82) for item in PRINTS]
PLACES = packed(PRINTS)


def on_drum(node, position, centre):
    """The face of the drum which holds `centre`, on the print of the ten digits."""
    digits = next(item for item in PRINTS if item.name == "digits")
    u0, at_rest = DRUMS[node]
    (_, v, w), (u, b, c) = (PANELS["kvb"].local(tuple(point)) for point in (centre, position))
    face = round(math.degrees(math.atan2(w - DRUM_W, v - DRUM_V) - math.pi / 2) / 36)
    turn = math.radians(-36 * face)
    x, y = u - u0, (b - DRUM_V) * math.cos(turn) - (c - DRUM_W) * math.sin(turn)
    left, top = PLACES["digits"]
    column = ((at_rest + face) % 10) * DRUM_WIDTH + min(max(x + DRUM_WIDTH / 2, 0.1), DRUM_WIDTH - 0.1)
    return (left + column * digits.scale) / IMAGE_SIZE[0], (top + min(max(digits.height / 2 - y, 0.1), digits.height - 0.1) * digits.scale) / IMAGE_SIZE[1]


def texture_coordinates(node, position, centre, normal):
    """For assets/blender/optimize.py. Positions in the axes of the locomotive, in millimetres."""
    if node in DRUMS:
        return on_drum(node, position, centre)
    for item in PRINTS:
        panel = PANELS[item.panel]
        if dot(normal, panel.w) < 0.9:
            continue
        turn = math.radians(-item.angle)
        to_print = lambda a, b: ((a - item.u) * math.cos(turn) - (b - item.v) * math.sin(turn), (a - item.u) * math.sin(turn) + (b - item.v) * math.cos(turn))
        u, v, w = panel.local(tuple(centre))
        x, y = to_print(u, v)
        if abs(w - item.lift) < 0.4 and abs(x) <= item.width / 2 and abs(y) <= item.height / 2:
            x, y = to_print(*panel.local(tuple(position))[:2])
            left, top = PLACES[item.name]
            # Half a pixel inside, so that the neighbours never show.
            column = min(max((x + item.width / 2) * item.scale, 0.5), item.width * item.scale - 0.5)
            line = min(max((item.height / 2 - y) * item.scale, 0.5), item.height * item.scale - 0.5)
            return (left + column) / IMAGE_SIZE[0], (top + line) / IMAGE_SIZE[1]
    raise ValueError(f"no print at {tuple(round(value) for value in centre)}")


if __name__ == "__main__":
    from PIL import Image

    image = Image.new("RGB", [size * OVERSAMPLING for size in IMAGE_SIZE], (60, 60, 60))
    for item in PRINTS:
        item.draw(Canvas(image, *PLACES[item.name], item))
    image.resize(IMAGE_SIZE, Image.LANCZOS).save(sys.argv[1], optimize=True)
    print(f"{sys.argv[1]}: {len(PRINTS)} prints")
