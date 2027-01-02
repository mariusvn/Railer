"""Smaller controls and lamps of the desk: where they are and how they look. What they stand for is in `LINKS` of cab_parts.py. Plain
Python, read by cab_parts.py, cab_controls.py and cab_prints.py.
"""

import re
from dataclasses import dataclass

from assets.cad.bb26000.cab_frame import INDICATOR_COLUMNS, INDICATOR_NAMES, INDICATOR_ROWS, INDICATORS, KVB, KVB_BUTTONS, KVB_CAP_TOP, KVB_ROW


@dataclass(frozen=True)
class Small:
    node: str
    panel: str
    place: tuple
    # Name of a shape of cab_controls.SHAPES, and what it takes.
    shape: str
    values: tuple
    # Along or around an axis of the panel: (kind, axis, start, end), millimetres or degrees.
    movement: tuple = ()
    value_range: tuple = ()
    note: str = "its label is estimated"


PRESSED = ("Translation", "w", 0, -4)
FLIPPED = ("Rotation", "u", 24, -10)
TURNED = ("Rotation", "w", 0, -270)
button = lambda node, panel, u, v, material, radius, height, note: Small(node, panel, (u, v, 0), "cap", (material, radius, height), PRESSED, note=note)
tumbler = lambda node, panel, u, v, w, is_up, note: Small(node, panel, (u, v, w), "flap", (is_up,), FLIPPED, note=note)

# Wheels of the data of the train, on the panel of the speed control: node, place along the panel, digit at rest (locomotive alone).
DRUM_RADIUS, DRUM_WIDTH = 13.8, 9
DRUM_V, DRUM_W = 24, 5 + 2.2 - DRUM_RADIUS
DRUMS = {"kvb_wheel_v1": (-76, 1), "kvb_wheel_v2": (-65, 0), "kvb_wheel_l": (-36, 0), "kvb_wheel_d1": (-13, 0), "kvb_wheel_d2": (-3, 5), "kvb_wheel_d3": (7, 7)}
MEANINGS = {"v": "top speed, tens of km/h", "l": "length, hundreds of metres", "d": "deceleration, cm/s2"}
# Squares of the lamp box that cab_parts.py already has: (column, row).
KNOWN_LAMPS = {(0, 0), (0, 1), (1, 1), (0, 2)}

# Squares that the game lights: a finish of their own instead of their print.
LIT_SQUARES = ("lamp_ls_pt", "lamp_signal_repeater", "lamp_cp", "lamp_sa")


def lamp_squares():
    """Node, label and place of the other squares."""
    for row, names in enumerate(INDICATOR_NAMES):
        for column, name in enumerate(names):
            if (column, row) not in KNOWN_LAMPS:
                node = "lamp_signal_repeater" if name == "SIGNAL" else "lamp_" + re.sub(r"[^a-z0-9]+", "_", name.lower()).strip("_")
                yield node, name, INDICATORS[0] + INDICATOR_COLUMNS[column], INDICATORS[1] + INDICATOR_ROWS[row]


SMALL_PARTS = [
    button("switch_desk_light", "speaker_left", -30, 46, "button_white", 11, 8, "BP(LI) ECLAIR PUPITRE, read on the photo"),
    button("button_lamp_test", "speaker_left", 30, 46, "lens_amber", 11, 8, "BP(TEST) ESSAI LAMPES, read on the photo"),
    *(Small(f"needle_clock_{name}", "speaker_left", (0, 112, lift), "hand", values, ("Rotation", "w", 0, -360), (0, end), "clock of the desk") for name, lift, values, end in (
        ("hours", 5, ("needle_white", 16, 4, 2.4), 12), ("minutes", 6.4, ("needle_white", 24, 5, 1.8), 60), ("seconds", 7.8, ("sticker_red", 27, 8, 0.9), 60))),
    button("button_main_pipe_isolation", "gauges", -84, 32, "gloss_plastic", 11, 8, "BP(IS)CP ARMEMENT"),
    Small("switch_brake_valve_isolation", "gauges", (-28, 32, 0), "turned_switch", (), ("Rotation", "w", 0, 90), note="Z(IS)PBL REARMEMENT"),
    Small("lamp_overcharge", "gauges", (28, 32, 0), "lens", ("lamp_overcharge_lens", 11, 8), note="LS(S) SURCHARGE"),
    Small("lamp_neutral", "gauges", (82, 32, 0), "lens", ("lamp_neutral_lens", 11, 8), note="LS(N) TEMOIN NEUTRE"),
    *(Small(f"button_kvb_{node}", "kvb", (KVB[0] + KVB_BUTTONS[name], KVB[1] + KVB_ROW, KVB_CAP_TOP), "kvb_button", (), ("Translation", "w", 0, -2.5), note=f"button {name} of the speed control")
      for node, name in (("validate", "VAL"), ("silence", "MV"), ("test", "TEST"), ("failure", "SF"))),
    *(Small(node, "kvb", (u, DRUM_V, DRUM_W), "drum", (), ("Rotation", "u", 36 * digit, 36 * (digit - 9)), (0, 9), f"{MEANINGS[node.split('_')[2][0]]}: shows {digit} at rest") for node, (u, digit) in DRUMS.items()),
    Small("switch_kvb_class", "kvb", (72, 22, 5), "slider", (), ("Translation", "u", -16, 16), (0, 2), "class of the train, VO, ME or MA; its shape is estimated"),
    *(Small(node, "kvb", (u, v, 7.6), *(("lit_square", ("square_amber", name)) if node in LIT_SQUARES else ("square_print", ())), note=f"square {name} of the lamp box; its place is estimated") for node, name, u, v in lamp_squares()),
    Small("screen_speed", "speed", (-2, 152, 20.4), "screen", (122, 44), note="window of the digital speedometer, off"),
    Small("button_speed_minus", "speed", (-78, 160, 20), "oval", (False,), ("Translation", "w", 0, -2), note="minus of the digital speedometer"),
    Small("button_speed_plus", "speed", (78, 160, 20), "oval", (True,), ("Translation", "w", 0, -2), note="plus of the digital speedometer"),
    *(Small(node, "switches", (u, 164, 1.6), "ribbon", (), ("Translation", "v", 0, 82), (0, 2), note) for node, u, note in (("bar_current_1", -48.2, "third strip: current of the first motor, kA"), ("bar_current_2", -25.2, "fourth strip: current of the second motor, kA"))),
    *(tumbler(node, "switches", -92 + index * 32, 132, 1, index % 2 == 0, note) for index, (node, note) in enumerate((
        ("switch_pantograph_selection", "Z(PT)"), ("switch_line_breaker_lock", "BL(DJ)"), ("switch_line_breaker_close", "Z(EN)DJ"), ("switch_compressor", "BL(CP)"), ("switch_fans", "BL(VE)")))),
    *(tumbler(node, "switches", -28 + index * 32, 52, 1, index != 1, note) for index, (node, note) in enumerate((("switch_heating", "Z(CH)"), ("switch_lighting", "Z(LI)"), ("switch_bv", "Z(BV): its use was not found")))),
    button("button_right_panel", "speaker_right", 24, 66, "button_white", 14, 12, "its use was not found"),
    *(tumbler(node, "low_left", -126 + index * 33, 66, 2, index % 3 != 1, note) for index, node, note in (
        (1, "switch_machine_light", "Z-LM MACHINE"), (2, "switch_tail_lights", "Z-LFR F.ROUGE"), (3, "switch_cab_heating", "Z-CH CABINE"), (5, "switch_high_beam", "Z-LP PHARES"), (6, "switch_demister", "Z-DES DESEMB"))),
    button("button_sanding", "low_left", 134, 92, "gloss_plastic", 14, 11, "BP-SA SABLAGE"),
    button("button_sanding_off", "low_left", 134, 16, "gloss_plastic", 14, 11, "BP(A)SA ANNUL SABLAGE"),
    button("button_brake_release", "low_left", 134, -60, "button_red", 14, 11, "BP(D)F DESSER FREIN"),
    Small("knob_volume_kvb", "low_left", (-62, 4, 0), "volume", (), TURNED, note="VR(SON)KVB"),
    Small("knob_volume_radio", "low_left", (-62, -66, 0), "volume", (), TURNED, note="VR(SON)RAD"),
    Small("button_radio_red", "low_left", (14, -18, 10), "key", ("button_red",), ("Translation", "w", 0, -2), note="red key of the radio"),
    Small("button_radio_green", "low_left", (58, -26, 10), "key", ("button_green",), ("Translation", "w", 0, -2), note="green key of the radio"),
    button("button_radio_call", "low_left", 26, -70, "satin_plastic", 12, 9, "below the keys of the radio"),
    Small("knob_heating", "low_right", (-72, 14, 0), "heating", (), TURNED, note="RH-TAC CHAUF CABINE"),
    button("button_washer", "low_right", -140, 72, "button_white", 14, 11, "Z-EV LAVE GLACE"),
    Small("button_radio_alarm", "low_right", (116, 36, 0), "alarm", (), ("Translation", "w", 0, -3), note="red and white button of the radio"),
    button("button_quick_fill", "desk", -905, 7560, "button_green", 14, 10, "BP(GD) GRAND DEBIT, read on the photo"),
    Small("lever_direct_brake", "desk", (-1010, 7322, 2), "direct_brake", (), ("Rotation", "u", 18, -18), note="lever beside the emergency button, D to S on its plate; that it is the direct brake is estimated"),
    Small("lever_electric_brake", "console", (150, -96, -22), "curved_lever", (), ("Rotation", "w", -15, 15), note="curved lever on the right of the wheel; its use is estimated"),
    Small("lever_console_right", "console", (166, -26, -26), "cone", (), ("Rotation", "w", -22, 22), note="cone on the right of the console, like the one of the reverser; its use was not found"),
]
