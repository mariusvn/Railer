"""Dial faces, screens that the engine does not draw, labels and plates of the cab: one image, `cab_prints.png`.

python assets/cad/z56300/cab_prints.py IMAGE.png

Everything is our own drawing: no brand, no logo.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.z27500.cab_dials import INK, OVERSAMPLING, WHITE, Canvas, Dial, Print, packed  # noqa: E402
from assets.cad.z27500.cab_dials import IMAGE_SIZE  # noqa: E402
from assets.cad.z56300.cab_frame import DIAL, DIAL_RADIUS, DMI, DMI_GLASS, GAUGES, KVB, MONITORS, PANELS, RADIO, RADIO_GLASS, TRAIN_SCREEN, dot  # noqa: E402
from assets.cad.z56300.cab_materials import MATERIALS  # noqa: E402

BLACK, DARK, NIGHT, LINE, GREY = (14, 15, 17), (38, 42, 48), (12, 16, 34), (196, 202, 210), (150, 156, 164)
RED, BLUE = (196, 40, 32), (70, 140, 230)
DIALS = {"speed": Dial(220, 280, 200), "bar_6": Dial(225, 270, 6), "bar_12": Dial(225, 270, 12)}


def draw_dmi(canvas):
    """Glass of the middle screen: the dial of the speed, then the place of the speed control."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, BLACK)
    centre = canvas.centre
    x, y = DIAL[0] - DMI[0], DIAL[1] - DMI[1]
    canvas.centre = canvas.at(x, y)
    canvas.scale_ring(DIALS["speed"], DIAL_RADIUS * 0.96, 5, 10, 20, 20, 5.8, DIAL_RADIUS * 0.7)
    canvas.text(0, -DIAL_RADIUS * 0.45, "km/h", 4.6, GREY)
    canvas.centre = centre
    canvas.text(x - 46, KVB[1] - DMI[1] + 18, "KVB", 5.6, LINE)


def draw_indicators(canvas):
    """Board of the alarms, left of the screen: names under the squares that light up."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (16, 17, 20))
    for column in range(4):
        for row in range(5):
            canvas.box(-48 + column * 32, 68 - row * 34, 25, 25, outline=(44, 48, 54), line=0.6)
    for text, column, row in (("DJ", 0, 1), ("FU", 2, 2), ("PATIN.", 1, 2), ("PORTES", 1, 3), ("SIGNAL", 3, 1)):
        canvas.text(-48 + column * 32, 68 - row * 34 - 9.5, text, 4.2, GREY)


def draw_left_screen(canvas):
    """State of the train: one frame for each car, and keys."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, NIGHT)
    half, top = item.width / 2, item.height / 2
    canvas.line([(-half + 4, top - 26), (half - 26, top - 26)], LINE, 0.7)
    canvas.line([(half - 26, top - 4), (half - 26, -top + 22)], LINE, 0.7)
    canvas.line([(-half + 4, -top + 22), (half - 4, -top + 22)], LINE, 0.7)
    for k in range(6):
        x = -half + 26 + k * 27
        canvas.box(x, 18, 23, 20 if k % 2 == 0 else 26, outline=BLUE, line=1)
        for wheel in (-8, 8):
            canvas.disc(x + wheel, 2, 3, outline=LINE, line=0.8)
        canvas.text(x, -12, str(k + 1), 7, LINE)
    for k, text in enumerate(("TRAIN", "PORTES", "CLIM", "FREIN", "ENERGIE", "MENU")):
        canvas.box(-half + 20 + k * 32, -top + 11, 28, 15, (28, 44, 96), LINE, 0.5)
        canvas.text(-half + 20 + k * 32, -top + 11, text, 5, WHITE)
    canvas.text(-half + 30, top - 14, "442 Cm", 9, WHITE)
    canvas.text(half - 62, top - 14, "1500 V", 8, LINE)


def draw_monitor(canvas):
    """Monitor of the doors: waits for pictures until the train stops."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (22, 25, 34))
    canvas.text(0, 0, "AUCUNE IMAGE", 11, (150, 156, 166))
    canvas.box(item.width / 2 - 8, -item.height / 2 + 7, 4, 4, WHITE)


def draw_views(canvas):
    """Six empty frames, one for each door camera."""
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (18, 20, 28))
    w, h = item.width / 3, item.height / 2
    for k in range(6):
        x, y = (k % 3 - 1) * w, h / 2 - (k // 3) * h
        canvas.box(x, y, w - 3, h - 3, (44 + 5 * (k % 2), 49 + 5 * (k % 2), 58 + 5 * (k % 2)))
        canvas.line([(x - w * 0.4, y - h * 0.3), (x + w * 0.1, y + h * 0.05), (x + w * 0.4, y - h * 0.38)], (76, 82, 92), 1.2)
        canvas.text(x + w * 0.28, y + h * 0.36, f"P{k + 1}", 7, LINE)


def draw_radio(canvas):
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (20, 38, 62))
    for k, text in enumerate(("TRAIN 442", "CANAL 1", "PRET")):
        canvas.text(0, 24 - 20 * k, text, 9, (150, 190, 226))


def draw_gauge(canvas):
    dial, radius = DIALS[canvas.item.text], canvas.item.width / 2
    canvas.box(0, 0, 2 * radius, 2 * radius, BLACK)
    canvas.scale_ring(dial, radius * 0.93, dial.end_value / 30, dial.end_value / 12, dial.end_value / 6, dial.end_value / 6, radius * 0.17, radius * 0.66)
    canvas.text(0, -radius * 0.36, "bar", radius * 0.15, WHITE)
    canvas.text(0, -radius * 0.62, "CF" if dial.end_value == 6 else "CG / CP", radius * 0.14, GREY)


def draw_label(canvas):
    """White letters on the colour of the panel."""
    item = canvas.item
    paint = MATERIALS["desk_slate" if item.panel == "desk" else "panel_charcoal"][0]
    canvas.box(0, 0, item.width, item.height, tuple(int(paint[k : k + 2], 16) for k in (1, 3, 5)))
    lines = item.text.split("|")
    for index, text in enumerate(lines):
        pitch = item.height / len(lines)
        canvas.text(0, ((len(lines) - 1) / 2 - index) * pitch, text, min(pitch * 0.72, item.width / max(len(text), 1) / 0.86), (222, 226, 230))


def draw_lever_plate(canvas):
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (176, 178, 178))
    canvas.box(0, 0, 18, item.height - 14, (24, 25, 27))
    for y, text in ((42, "T"), (0, "0"), (-42, "F")):
        canvas.text(-item.width / 2 + 9, y, text, 9, INK, bold=0.03)
        canvas.line([(12, y), (20, y)], INK, 1)


def draw_plate(canvas):
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (206, 208, 206))
    canvas.text(0, 0, item.text, min(item.height * 0.72, item.width / len(item.text) / 0.72), (176, 32, 36) if "km" in item.text else INK)


def draw_notice(canvas):
    item = canvas.item
    canvas.box(0, 0, item.width, item.height, (228, 228, 222))
    top = item.height / 2
    canvas.box(0, top - 12, item.width, 24, RED)
    canvas.text(0, top - 12, item.text, min(13, item.width / len(item.text) / 0.62), WHITE, bold=0.02)
    for k in range(int((item.height - 44) // 12)):
        canvas.line([(-item.width / 2 + 10, top - 38 - k * 12), (item.width / 2 - 10 - 26 * (k % 3 == 2), top - 38 - k * 12)], (110, 110, 108), 1)


def label(name, panel, u, v, text, width=46, height=9, lift=0.5, scale=16):
    return Print(f"label_{name}", panel, u, v, width, height, lift, draw_label, text, 0, scale)


d = lambda x, s: (-x, 1300 - s)
PRINTS = [
    # Faces of the screens: each one belongs to the node of its screen, see cab_parts.py.
    Print("dmi", "centre", *DMI, *DMI_GLASS, 2.2, draw_dmi, scale=8),
    Print("left_screen", "screen_left", *TRAIN_SCREEN, 211, 158, 2.4, draw_left_screen, scale=6),
    Print("monitor_high", "monitors_left", 0, *MONITORS["high"], 2.4, draw_monitor, scale=2),
    Print("monitor_low", "monitors_left", 0, *MONITORS["low"], 2.4, draw_views, scale=3),
    Print("radio", "side_left", *RADIO, *RADIO_GLASS, 2.4, draw_radio, scale=10),
    # Fixed.
    Print("indicators", "centre", -176, 128, 150, 190, 2.2, draw_indicators, scale=6),
    Print("gauge_cylinder", "side_right", *GAUGES["cylinder"][:2], 70, 70, 8, draw_gauge, "bar_6", scale=16, outline="round"),
    Print("gauge_pipe", "side_right", *GAUGES["pipe"][:2], 70, 70, 8, draw_gauge, "bar_12", scale=16, outline="round"),
    Print("lever_plate", "desk", *d(-225, 1400), 62, 124, 1.8, draw_lever_plate, scale=16),
    Print("number", "monitors_left", 0, 709, 130, 19, 1, draw_plate, "Z 56300 442", scale=16),
    Print("limit", "monitors_right", 0, 710, 150, 17, 1, draw_plate, "V.max. 160km/h", scale=16),
    Print("notice_1", "bulkhead", -900, 1650, 170, 230, 15, draw_notice, "CONSIGNES", scale=4), Print("notice_2", "bulkhead", 880, 1690, 150, 200, 15, draw_notice, "INCENDIE", scale=4),
    label("horn", "desk", *d(-432, 1408), "HAUT|BAS", 30, 18), label("reverser", "desk", *d(-149, 1214), "AV  0  AR", 42, 8), label("acknowledge", "desk", *d(-360, 1472), "ACQUIT", 30, 7), label("acknowledge_left", "desk", *d(300, 1322), "ACQUIT", 30, 7),
    label("pantograph", "desk", *d(385, 1293), "PANTOGRAPHE", 62, 8), label("breaker", "desk", *d(405, 1372), "DISJONCTEUR", 62, 8), label("headlights", "desk", *d(186, 1327), "FANAUX", 30, 7), label("sanding", "desk", *d(66, 1160), "SABLAGE", 26, 6),
    label("blue", "desk", *d(-470, 1436), "PANTO BAS", 36, 7), label("urgency", "desk", *d(352, 1455), "URGENCE", 38, 8), label("doors_row", "desk", *d(246, 1212), "PORTES", 40, 7),
    label("zlicdu", "side_right", 50, 181, "Z(LI)CDU", 40, 7), *(label(f"zlicdu_{text}", "side_right", 50 + u, 212 + v, text, 12, 7) for text, u, v in (("I", -23, 19), ("II", -2, 29), ("III", 22, 21), ("IV", 30, 3))),
    label("test", "side_right", -42, 171, "TEST", 28, 8), label("desk_light", "side_right", 146, 160, "PUPITRE", 36, 7), label("heating", "side_right", -42, 86, "0  min  I", 42, 8), label("heating_sign", "side_right", -42, 27, "VITRE CHAUFF.", 48, 7),
    label("wipers", "side_right", 58, 90, "0  INT  I  II", 52, 8), label("wipers_sign", "side_right", 58, 18, "ESSUIE-GLACE", 46, 7),
    *(label(f"monitors_right_{k}", "monitors_right", u, v, text, 70, 11, 5.5) for k, (u, v, text) in enumerate(((-95, 602, "URGENCE"), (-95, 548, "SOS RADIO"), (115, 470, "PLAFONNIER"), (-50, 274, "MICRO"), (34, 276, "TEST CAB SIGN")))),
]  # fmt: skip
PLACES = packed(PRINTS)


def texture_coordinates(node, position, centre, normal):
    """For assets/blender/optimize.py. Positions in the axes of the front car, in millimetres."""
    from assets.cad.z56300.dimensions import BODY_MIDDLES

    shifted = lambda point: (point[0], point[1] + BODY_MIDDLES[0], point[2])
    for item in PRINTS:
        panel = PANELS[item.panel]
        if dot(normal, panel.w) < 0.9:
            continue
        turn = math.radians(-item.angle)
        to_print = lambda a, b: ((a - item.u) * math.cos(turn) - (b - item.v) * math.sin(turn), (a - item.u) * math.sin(turn) + (b - item.v) * math.cos(turn))
        u, v, w = panel.local(shifted(centre))
        x, y = to_print(u, v)
        if abs(w - item.lift) < 0.45 and abs(x) <= item.width / 2 and abs(y) <= item.height / 2:
            x, y = to_print(*panel.local(shifted(position))[:2])
            left, top = PLACES[item.name]
            # Half a pixel inside, so that the neighbours never show.
            column = min(max((x + item.width / 2) * item.scale, 0.5), item.width * item.scale - 0.5)
            row = min(max((item.height / 2 - y) * item.scale, 0.5), item.height * item.scale - 0.5)
            return (left + column) / IMAGE_SIZE[0], (top + row) / IMAGE_SIZE[1]
    raise ValueError(f"no print at {tuple(round(value) for value in shifted(centre))}")


if __name__ == "__main__":
    from PIL import Image

    image = Image.new("RGB", [size * OVERSAMPLING for size in IMAGE_SIZE], (60, 60, 60))
    for item in PRINTS:
        item.draw(Canvas(image, *PLACES[item.name], item))
    image.resize(IMAGE_SIZE, Image.LANCZOS).save(sys.argv[1], optimize=True)
    print(f"{sys.argv[1]}: {len(PRINTS)} prints")
