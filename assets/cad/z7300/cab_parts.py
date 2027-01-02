"""Moving, clickable and lit parts of the cab: where they are and how they move.

python assets/cad/z7300/cab_parts.py CAB.ron

Writes `cab.ron` beside the model and prints the table of REFERENCES.md. The engine reads the file with
crates/railer-game/src/cab/cab_file.rs. Its axes are x to the left, y upwards, z to the front.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb63500.cab_parts import Part, metres, movement  # noqa: E402
from assets.cad.z7300.cab_frame import *  # noqa: E402, F403
from assets.cad.z7300.cab_prints import DIALS  # noqa: E402
from assets.cad.shared.desk_links import linked, train_control, train_control_at, train_value, unused  # noqa: E402

# The nose carries the lamps of its end: the rear cab hides the one of the trailer.
HIDDEN_EXTERIOR_NODES = ("nose_m",)
# Parts carried by another one.
PARENTS = {"lamp_kvb_pass": "button_kvb_pass"}
LEFTWARDS = (1, 0, 0)


def on(panel, u, v, w=0):
    return PANELS[panel].place(u, v, w)


def at_(x, s, z):
    return x, place(s), z


def inwards(panel):
    return tuple(-value for value in PANELS[panel].w)


def needle(node, represents, name, dial, lift, end, note):
    u, v, _ = GAUGES[name]
    scale = DIALS[dial]
    # Counter-clockwise is positive around an axis that points to the driver.
    return Part(node, on("main", u, v, lift), represents, "Rotation", PANELS["main"].w, 0, -scale.sweep * end / scale.end_value, (0, end), note)


def kvb(node, represents, x, y, lift, note):
    return Part(node, on("main", KVB[0] + x, KVB[1] + y, lift), represents, note=note)


def indicator(node, represents, column, row, note):
    return Part(node, on("main", INDICATORS[0] + INDICATOR_COLUMNS[column], INDICATORS[1] + INDICATOR_ROWS[row], 5.8), represents, note=note)


def switch(node, represents, column, row, note):
    return Part(node, on("switches", *switch_place(column, row), 3), represents, "Rotation", PANELS["switches"].u, 20, -32, note=note)


def control(node, panel, spot, kind, note, w=0):
    """Control that looks like others. Its mesh shows it at its start. What it stands for is in LINKS."""
    movement_, axis, start, end = {
        "button": ("Translation", inwards(panel), 0, 0.004),
        "knob": ("Rotation", PANELS[panel].w, 0, -270),
        "handle": ("Rotation", PANELS[panel].w, 0, -90),
        "tumbler": ("Rotation", PANELS[panel].u, 0, -52),
        "lamp": ("None", (), 0, 0),
    }[kind]
    return Part(node, on(panel, *spot, w), "", movement_, axis, start, end, note=note)


def hand(node, lift, note):
    return Part(node, on("main", *CLOCK, lift), "", "Rotation", PANELS["main"].w, 0, -360, note=note)


def scale_mark(node, represents, name, end, note):
    u, v = STRIPS[name]
    return Part(node, on("main", u - 8, v - STRIP_TRAVEL / 2 + 1, 5.8), represents, "Translation", PANELS["main"].v, 0, (STRIP_TRAVEL - 2) / 1000, (0, end), note)


SPEED_START = SPEED[0] - SPEED_WINDOW[0] / 2 + 8

# Words of the plate of the tumblers. Those marked with a star could only be read in part.
TUMBLER_WORDS = {
    "switch_breaker_closing": "ENCLENCH D.J.*", "switch_compressors": "COMPRESSEURS", "switch_service_reset": "REMISE EN SERVICE", "switch_heating": "CHAUFFAGE", "switch_heated_windscreen": "VITRE CHAUFF.",
    "switch_saloon_light": "ECLAIRAGE VOYAG.", "switch_service_hold": "MAINTIEN DU SERVICE", "switch_timetable_light": "FICHE HORAIRE", "switch_panel_light": "PUPITRE", "switch_tail_lights": "FANAUX",
    "switch_cab_heating": "CHAUFF. CABINE*", "button_vigilance_alarm_off": "ANNUL. ALARME V.A.", "button_vigilance_test": "ESSAI V.A.",
}  # fmt: skip
KVB_WORDS = {"validate": ("VAL", "VAL"), "silence": ("MV", "violet button, its sign cannot be read"), "test": ("TEST", "TEST"), "failure": ("SF", "last button on the right, its sign is estimated")}
UNREAD = "its use and its name are estimated"
PARTS = [
    Part("wheel_power", WHEEL, "PowerLever", "Rotation", PANELS["console"].w, 46, -46, note="wheel of the master controller: traction when it turns clockwise, electric brake the other way, as written on its dial; angles read on it"),
    Part("lever_brake", on("table", *BRAKE_LEVER), "BrakeLever", "Rotation", LEFTWARDS, 16, -16, note="ROBINET PBA2SH, short lever in its brass ring: DESSERRAGE forwards, SERRAGE backwards, read on the photos; angles estimated"),
    Part("lever_reverser", WHEEL, "Reverser", "Rotation", PANELS["console"].w, -10, 10, note="bent chrome handle on the right of the wheel; its use as the reverser is estimated"),
    Part("button_emergency_brake", on("table", *EMERGENCY), "EmergencyBrake", "Translation", inwards("table"), 0, 0.01, note="BP(URG), read on the photos"),
    Part("button_horn", on("table", *HORN), "Horn", "Rotation", LEFTWARDS, -12, 12, note="VE(AVER), read on the photos; directions estimated"),
    Part("button_acknowledge", on("table", *ACKNOWLEDGE), "Acknowledge", "Translation", inwards("table"), 0, 0.005, note="BP2(AC)SF, read on the photos"),
    Part("button_doors_left", on("doors", DOOR_BUTTONS["left"], DOOR_ROW), "LeftDoors", "Translation", inwards("doors"), 0, 0.005, note="left button of the box on the shelf: OUVERT. PORTES G, half read on the photo of the Z 9500"),
    Part("button_doors_right", on("doors", DOOR_BUTTONS["right"], DOOR_ROW), "RightDoors", "Translation", inwards("doors"), 0, 0.005, note="right button of the same box: OUVERT. PORTES D"),
    switch("switch_line_breaker", "LineBreaker", 0, 0, "DISJONCTEUR, first of the upper row"),
    switch("switch_pantograph", "Pantograph", 4, 0, "fifth of the upper row: a blank plate on the photos, so its place and its name are estimated"),
    switch("switch_cab_light", "CabLight", 0, 1, "CABINE, first of the lower row"),
    switch("switch_headlights", "Headlights", 4, 1, "PROJECTEURS, two tumblers joined by a bar"),
    Part("switch_wipers", on("right", *RIGHT_LAMPS["wipers"]), "Wipers", "Rotation", PANELS["right"].w, 60, -60, note="knob at the end of the right panel: its use is estimated"),
    needle("needle_main_reservoir", "MainReservoirPressure", "main", "bar_10", 7.6, 10, "red needle of the large gauge: ROUGE-CP"),
    needle("needle_equalising_reservoir", "EqualisingReservoirPressure", "main", "bar_10", 10, 10, "white needle of the large gauge: BLANC-RE"),
    needle("needle_brake_pipe", "BrakePipePressure", "pipe", "bar_10", 7.6, 10, "CONDUITE GENERALE"),
    needle("needle_brake_cylinder", "BrakeCylinderPressure", "cylinder", "bar_6", 7.6, 6, "brake cylinders"),
    Part("needle_speed", on("main", SPEED_START, SPEED[1], 6), "Speed", "Translation", PANELS["main"].u, 0, (SPEED_WINDOW[0] - 16) / 1000, (0, 160), "the real scale slides behind a fixed arrow: here the arrow slides over the scale"),
    scale_mark("bar_line_voltage", "LineVoltage", "voltage", 2000, "VL, line voltage"),
    scale_mark("bar_effort", "Effort", "current", 130, "A, current of the motors: shows the effort until the engine has a current"),
    indicator("lamp_line_breaker", "LineBreakerLamp", 0, 0, "box of the faults: its words are estimated"),
    indicator("lamp_doors", "DoorsLamp", 1, 0, "the same"),
    indicator("lamp_emergency_brake", "EmergencyBrakeLamp", 0, 1, "the same"),
    indicator("lamp_wheel_slide", "WheelSlideLamp", 1, 1, "the same"),
    Part("lamp_signal", on("main", *SIGNAL, 6), "ClosedSignalLamp", note="square lamp beside the speed"),
    kvb("screen_kvb", "KvbScreen", -27.5, 18, 6.6, "both windows of the KVB panel"),
    kvb("lamp_kvb_speed", "KvbSpeedLamp", *KVB_LAMPS["speed"], 4.1, "lamp V: too fast"),
    kvb("lamp_kvb_brake", "KvbBrakeLamp", *KVB_LAMPS["brake"], 4.1, "lamp of the brake symbol"),
    kvb("lamp_kvb_ground", "KvbGroundLamp", *KVB_LAMPS["ground"], 4.1, "PANNE SOL"),
    kvb("lamp_kvb_train", "KvbTrainLamp", *KVB_LAMPS["train"], 4.1, "PANNE ENGIN"),
    Part("button_kvb_pass", on("main", KVB[0] + KVB_BUTTONS["FC"], KVB[1] + KVB_ROW, KVB_CAP_TOP), "PassClosedSignal", "Translation", inwards("main"), 0, 0.0025, note="chequered button BP(FC)"),
    kvb("lamp_kvb_pass", "KvbPassLamp", KVB_BUTTONS["FC"], KVB_ROW, KVB_CAP_TOP + 0.1, "face of this button, it moves with it"),
    Part("lever_direct_brake", on("table", *DIRECT), "", "Rotation", LEFTWARDS, -14, 14, note="long black grip on a flat bar, left of the gauges: that it is the direct brake, and its angles, are estimated"),
    Part("needle_battery", on("main", BATTERY[0] - 38, BATTERY[1], 5.6), "", "Translation", PANELS["main"].u, 0, 0.076, (0, 100), "V-BA BATTERIE, read on the photos"),
    hand("needle_clock_hours", 4.6, "one turn in 12 hours, from 12 o'clock"),
    hand("needle_clock_minutes", 5.9, "one turn in an hour"),
    hand("needle_clock_seconds", 7.2, "red, one turn in a minute"),
    *(control(node, "switches", switch_place(column, row), "tumbler", f"{TUMBLER_WORDS[node].rstrip('*')}{', in part estimated' if '*' in TUMBLER_WORDS[node] else ''}, {('upper', 'lower')[row]} row", 3) for row, nodes in enumerate(TUMBLERS) for column, node in enumerate(nodes) if node in TUMBLER_WORDS),
    *(control(f"button_kvb_{name}", "main", (KVB[0] + KVB_BUTTONS[key], KVB[1] + KVB_ROW), "button", f"KVB panel: {words}", 4) for name, (key, words) in KVB_WORDS.items()),
    control("knob_kvb_volume", "main", VOLUME, "knob", "V(R)Z SON KVB, loudness"),
    control("lamp_vigilance", "main", (INDICATORS[0] + INDICATOR_COLUMNS[0], INDICATORS[1] + INDICATOR_ROWS[2]), "lamp", "box of the faults: its words are estimated", 5.8),
    control("lamp_signal_repetition", "main", (INDICATORS[0] + INDICATOR_COLUMNS[1], INDICATORS[1] + INDICATOR_ROWS[2]), "lamp", "the same", 5.8),
    control("switch_overcharge", "left", LEFT["overcharge"], "button", "yellow button BP(SUR)F SURCHARGE, half read"),
    control("lamp_neutral", "left", LEFT["neutral_lamp"], "lamp", "blue lamp of the neutral of the brake, its plate cannot be read"),
    control("switch_brake_isolation", "left", LEFT["isolate"], "handle", "ZO-FI, white handle on its square plate", 6),
    control("switch_brake_neutral", "left", LEFT["neutral"], "tumbler", "ZENIF: NEUTRE above, NORMAL below, two tumblers joined by a bar", 3),
    control("button_lamp_test", "doors", (0, LAMP_TEST), "button", "only button of the upper box, LAMPES: half read on the photo of the Z 9500", -6),
    control("button_doors_cancel", "doors", (DOOR_BUTTONS["cancel"], DOOR_ROW), "button", "square button between both doors, ANNULATION: half read"),
    control("knob_panel_dimmer", "table", DIMMER, "knob", "left of the wheel: " + UNREAD),
    control("knob_lighting", "table", LAMP_KNOB, "knob", "RHP-LP ECLAIRAGE, read on the photo"),
    control("lamp_alert", "table", TEST, "lamp", "LT(AL) ALERTE, read on the photo of the Z 9500"),
    control("button_alert", "table", ALARM, "button", "Z(AL) ALERTE, read on the same photo"),
    control("button_sanding", "fascia", (-SANDING, 4), "button", "BP-SA SABLAGE, read on the photos"),
    control("button_sanding_off", "fascia", (SANDING, 4), "button", "BP(A)SA ANNUL. SABL., read on the photos"),
    *(control(f"switch_console_{name}", "console", spot, "handle", f"{name} pointer on the right of the housing: no plate on the photos, so its use is unknown") for name, spot in POINTERS.items()),
    *(control(node, "right", (RADIO[0] + RADIO_COLUMN, RADIO[1] + v), "knob" if kind == "knob" else "button", "radio: " + UNREAD, 3) for node, (v, _, kind) in RADIO_BUTTONS.items()),
    control("button_right_white", "right", RIGHT_LAMPS["white"], "button", "white lit button at the right end, no plate"),
    control("button_right_green", "right", RIGHT_LAMPS["green"], "button", "green lit button at the right end, no plate"),
    control("knob_heating", "right", RIGHT_LAMPS["heater"], "knob", UNREAD, 1),
    Part("lever_under_desk", at_(*UNDER_DESK), "", "Rotation", LEFTWARDS, 0, 30, note="black ball on its bar, in the slot of the right cupboard: its use is unknown"),
]

LINKS = {
    "lever_direct_brake": train_control("direct_brake"), "needle_battery": train_value("battery_volts"),
    # The scale goes up to 1 kA.
    "bar_effort": (train_value("traction_current_amperes"), {"value_range": (0, 1000), "note": "A, current of the motors"}),
    "needle_clock_hours": ("ClockHours", {"value_range": (0, 12)}), "needle_clock_minutes": ("ClockMinutes", {"value_range": (0, 60)}), "needle_clock_seconds": ("ClockSeconds", {"value_range": (0, 60)}),
    "switch_breaker_closing": train_control("line_breaker_close"), "switch_compressors": train_control_at("compressor", 1), "switch_service_reset": unused("Back into service"), "switch_heating": unused("Heating"),
    "switch_heated_windscreen": unused("Heated windscreen"), "switch_saloon_light": unused("Saloon light"), "switch_service_hold": unused("Keep in service"), "switch_timetable_light": unused("Light of the timetable"),
    "switch_panel_light": unused("Light of the desk"), "switch_tail_lights": unused("Tail lights"), "switch_cab_heating": unused("Cab heating"),
    "button_vigilance_alarm_off": unused("Cancel the vigilance alarm"), "button_vigilance_test": train_control("vigilance_test"),
    "button_kvb_validate": unused("Speed control, VAL"), "button_kvb_silence": unused("Speed control"), "button_kvb_test": unused("Speed control, test"), "button_kvb_failure": unused("Speed control"),
    "knob_kvb_volume": unused("Loudness of the speed control", 6), "lamp_vigilance": train_value("vigilance_lamp"), "lamp_signal_repetition": train_value("signal_repetition_lamp"),
    "switch_overcharge": train_control("overcharge"), "lamp_neutral": train_value("neutral_lamp"), "switch_brake_isolation": unused("Brake isolation, ZO-FI"), "switch_brake_neutral": train_control("brake_valve_neutral"),
    "button_lamp_test": "LampTest", "button_doors_cancel": unused("Cancel the doors"), "knob_panel_dimmer": unused(places=6), "knob_lighting": unused("Strength of the light", 6),
    "button_alert": unused("Alert"), "button_sanding": train_control("sanding"), "button_sanding_off": train_control("sanding_cancel"),
    "switch_console_upper": unused(), "switch_console_lower": unused(),
    "knob_radio_power": unused("Radio", 6), "button_radio_signal_test": unused("Radio, signal test"), "button_radio_controller": unused("Radio, controller"), "button_radio_station": unused("Radio, station"),
    "knob_radio_channel": unused("Radio, channel", 6), "button_radio_alarm": unused("Radio alarm"), "button_right_white": unused(), "button_right_green": unused(),
    "knob_heating": unused("Heater", 6), "lever_under_desk": unused(),
}  # fmt: skip
PARTS = linked(PARTS, LINKS)


def cab_file():
    names = ", ".join(f'"{name}"' for name in HIDDEN_EXTERIOR_NODES)
    lines = [
        "// Written by assets/cad/z7300/cab_parts.py. Notes and confidence: assets/cad/z7300/REFERENCES.md.",
        "(", "    version: 2,", f"    eye_point: ({metres(EYE)}),", f"    desk_edge: ({metres((DRIVER, place(678), HOOD - 30))}),", f"    hidden_exterior_nodes: [{names}],", "    parts: [",
    ]  # fmt: skip
    for part in PARTS:
        if not part.represents:
            continue
        values = f", value_range: ({part.value_range[0]:g}, {part.value_range[1]:g})" if part.value_range else ""
        lines.append(f'        (node: "{part.node}", movement: {movement(part)}, represents: {part.represents}{values}),')
    return "\n".join([*lines, "    ],", ")", ""])


def table():
    lines = ["| Node | Stands for | Movement | Values | Notes |", "|---|---|---|---|---|"]
    for part in PARTS:
        values = "{:g} to {:g}".format(*part.value_range) if part.value_range else ""
        lines.append(f"| `{part.node}` | {part.represents or '-'} | {movement(part)} | {values} | {part.note} |")
    return "\n".join(lines)


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(cab_file(), encoding="utf-8", newline="\n")
    print(table())
