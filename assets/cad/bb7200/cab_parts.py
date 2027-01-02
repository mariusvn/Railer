"""Moving, clickable and lit parts of the cab: where they are and how they move.

python assets/cad/bb7200/cab_parts.py CAB.ron

Writes `cab.ron` beside the model and prints the table of REFERENCES.md. The engine reads the file with
crates/railer-game/src/cab/cab_file.rs. Its axes are x to the left, y upwards, z to the front.
"""

import sys
from dataclasses import replace
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb26000 import cab_parts as written  # noqa: E402
from assets.cad.bb26000.cab_parts import Part, metres, movement  # noqa: E402
from assets.cad.bb7200.cab_frame import *  # noqa: E402, F403
from assets.cad.bb7200.cab_prints import DIALS  # noqa: E402
from assets.cad.shared.desk_links import DATA_PANEL, linked, train_control, train_control_at, train_value, unused  # noqa: E402

# The cab model has everything that shows from the seat, except the wipers. This node carries the lamps, at each end.
HIDDEN_EXTERIOR_NODES = ("cab_front",)
DESK_EDGE = (DRIVER, -6884, TABLE)
on = lambda panel, u, v, w=0: PANELS[panel].place(u, v, w)
LEFTWARDS, UPWARDS, DOWNWARDS = (1, 0, 0), (0, 0, 1), (0, 0, -1)


def needle(node, represents, name, dial, lift, note):
    scale, (u, v, _) = DIALS[dial], GAUGES[name]
    # Counter-clockwise is positive around an axis that points to the driver.
    return Part(node, on("gauges", u, v, lift), represents, "Rotation", PANELS["gauges"].w, 0, -scale.sweep, (0, scale.end_value), note)


def strip(node, represents, column, end, note, row=0):
    return Part(node, on("meters", STRIP_COLUMNS[column] - 4, STRIP_ROWS[row] - 38, 4.3), represents, "Translation", PANELS["meters"].v, 0, 0.078, (0, end), note)


def signal(node, represents, name, note):
    u, v = SIGNAL_SQUARES[name]
    return Part(node, on("gauges", SIGNAL_BOX[0] + u, SIGNAL_BOX[1] + v, 7.6), represents, note=note)


def kvb(node, represents, x, y, lift, note, parent=""):
    return Part(node, on("gauges", KVB[0] + x, KVB[1] + y, lift), represents, note=note, parent=parent)


def switch(node, represents, index, row, note):
    return Part(node, on("box", SWITCH_FIRST + index * SWITCH_STEP, SWITCH_ROWS[row], 2), represents, "Rotation", PANELS["box"].u, 24, -10, note=note)


PARTS = [
    Part("wheel_power", WHEEL, "PowerLever", "Rotation", PANELS["console"].w, 100, -100, note="wheel: traction to the right of its middle. The angles and the brake side are estimated"),
    Part("lever_brake", (*BRAKE, TABLE + 4), "BrakeLever", "Rotation", LEFTWARDS, -22, 22, note="driver's brake valve: release forwards, application backwards, read on the photo; angles estimated"),
    Part("lever_reverser", (*REVERSER, TABLE + 4), "Reverser", "Rotation", LEFTWARDS, 18, -18, note="ball lever in its brown boot, forwards for forwards"),
    Part("button_emergency_brake", (*EMERGENCY, TABLE), "EmergencyBrake", "Translation", DOWNWARDS, 0, 0.01, note="red mushroom in the left corner, as on BB 22209R"),
    Part("button_horn", (*HORN, TABLE), "Horn", "Rotation", LEFTWARDS, -12, 12, note="thin lever with a black grip: what it does is estimated"),
    Part("button_acknowledge", (*ACKNOWLEDGE, TABLE), "Acknowledge", "Translation", DOWNWARDS, 0, 0.006, note="yellow button, REARMEMENT"),
    Part("switch_pantograph", (*KEYS[0], TABLE), "Pantograph", "Rotation", UPWARDS, 0, -60, note="left chromed key, estimated"),
    switch("switch_line_breaker", "LineBreaker", 0, 0, "DISJONCTEUR, first tumbler of the upper row, read on the photo"),
    switch("switch_headlights", "Headlights", 5.5, 1, "PROJECTEURS, two linked tumblers of the lower row, read on the photo"),
    switch("switch_cab_light", "CabLight", 0, 1, "CABINE, first of the lower row, read on the photo"),
    Part("switch_wipers", on("wing", -28, 186, 2), "Wipers", "Rotation", PANELS["wing"].w, 60, -60, note="large knob in a yellow crown, ESSUIE VITRES, read on the photo"),
    needle("needle_main_reservoir", "MainReservoirPressure", "main", "bar_10", 7, "red needle of the large gauge"),
    needle("needle_brake_pipe", "BrakePipePressure", "main", "bar_10", 9.5, "white needle of the large gauge"),
    needle("needle_equalising_reservoir", "EqualisingReservoirPressure", "pipe", "bar_10", 7, "middle gauge, estimated: the photo reads 5 bar"),
    needle("needle_brake_cylinder", "BrakeCylinderPressure", "cylinder", "bar_6", 7, "small gauge from 0 to 6"),
    Part("needle_speed", on("meters", SPEED_DIAL[0], SPEED_DIAL[1], 7), "Speed", "Rotation", PANELS["meters"].w, 0, -240, (0, 220), "dial from 0 to 220 km/h. The digital speedometer stays off"),
    strip("bar_line_voltage", "LineVoltage", 0, 2100, "first upright instrument, kV on the photo: a red mark slides along its scale"),
    strip("bar_effort", "Effort", 1, 295, "second one: on the real desk the current of motor 1, here the effort until the game knows it"),
    signal("lamp_line_breaker", "LineBreakerLamp", "line_breaker", "signal box, upper left; which symbol is estimated"),
    signal("lamp_emergency_brake", "EmergencyBrakeLamp", "emergency_brake", "signal box, top; which symbol is estimated"),
    signal("lamp_doors", "DoorsLamp", "doors", "signal box, lower left; which symbol is estimated"),
    signal("lamp_wheel_slide", "WheelSlideLamp", "wheel_slide", "signal box, lower right; which symbol is estimated"),
    kvb("screen_kvb", "KvbScreen", -27.5, 18, 6.6, "both windows of the KVB panel"),
    kvb("lamp_signal", "ClosedSignalLamp", *KVB_SIGNAL, 9, "round lamp in its housing"),
    kvb("lamp_kvb_speed", "KvbSpeedLamp", *KVB_LAMPS["speed"], 6.1, "lamp V: too fast"),
    kvb("lamp_kvb_brake", "KvbBrakeLamp", *KVB_LAMPS["brake"], 6.1, "lamp of the brake symbol"),
    kvb("lamp_kvb_ground", "KvbGroundLamp", *KVB_LAMPS["ground"], 6.1, "PANNE SOL"),
    kvb("lamp_kvb_train", "KvbTrainLamp", *KVB_LAMPS["train"], 6.1, "PANNE ENGIN"),
    Part("button_kvb_pass", on("gauges", KVB[0] + KVB_BUTTONS["FC"], KVB[1] + KVB_ROW, KVB_CAP_TOP), "PassClosedSignal", "Translation", tuple(-value for value in PANELS["gauges"].w), 0, 0.0025, note="chequered button"),
    kvb("lamp_kvb_pass", "KvbPassLamp", KVB_BUTTONS["FC"], KVB_ROW, KVB_CAP_TOP + 0.1, "face of this button, it moves with it", "button_kvb_pass"),
]




def turn(node, panel, u, v, w, start, end, note, axis="w"):
    return Part(node, on(panel, u, v, w), "-", "Rotation", getattr(PANELS[panel], axis), start, end, note=note)


def push(node, origin, note, depth=0.005, way=DOWNWARDS):
    return Part(node, origin, "-", "Translation", way, 0, depth, note=note)


inwards = lambda panel: tuple(-value for value in PANELS[panel].w)
SWITCH_NOTES = {
    "switch_line_breaker_closing": "ENCLENCH. D.J., read", "switch_compressor_auto": "COMPRESSEUR AUTO, read", "switch_compressor_direct": "COMPRESSEUR DIRECT, read", "switch_fan": "VENTILATEUR, read",
    "switch_heating": "CHAUFFAGE, read", "switch_heated_windscreen": "label not readable: estimated", "switch_tail_lights": "label not readable: estimated", "switch_timetable_light": "FICHE HORAIRE, read",
    "switch_desk_light": "PUPITRE, read", "switch_lamp_left": "FANAL GAUCHE, read", "switch_lamp_right": "FANAL DROIT, half read", "button_vigilance_alarm_off": "ANNUL ALARME V.A., half read", "button_vigilance_test": "ESSAI V.A., half read",
}  # fmt: skip
PARTS += [
    Part("lever_direct_brake", (*DIRECT, TABLE + 8), "-", "Rotation", LEFTWARDS, -14, 14, note="thin lever in a yellow ring, MP.F DIRECT: release forwards, application backwards"),
    Part("lever_set_speed", (*SET_SPEED, TABLE), "-", "Rotation", UPWARDS, 0, -116, note="arm with a ball on the right: F brake, 0, T traction, then a scale of speeds (V.I.). Scale and angles estimated"),
    Part("index_set_speed", (*SET_SPEED, TABLE), "-", note="mark at the foot of that lever, over the scale: it turns with it", parent="lever_set_speed"),
    push("button_quick_fill", (*QUICK_FILL, TABLE + 2), "BP (GD) FPB, GRAND DEBIT, read"),
    push("button_fep_reset", (*FEP_RESET, TABLE + 2), "green button of the right plate: what it does is estimated"),
    push("button_lamp_test", (*LAMP_TEST, TABLE + 2), "brown button beside the wheel, without a label: estimated"),
    push("button_brake_release", (*RELEASE, TABLE + 2), "black button on the right, label not readable: estimated"),
    push("button_sanding", (SANDING[0], SANDING[1] + 15, TABLE - 50), "left chromed button of the front edge, SABLAGE, half read", way=(0, -1, 0)),
    push("button_sanding_off", (SANDING_OFF[0], SANDING_OFF[1] + 15, TABLE - 50), "right one, label not readable: estimated", way=(0, -1, 0)),
    push("button_washer", on("wing", 52, 128, 0), "black button under the knob of the wipers: estimated", way=inwards("wing")),
    push("button_radio_alarm", on("screen", 60, 306, 0), "red button with its lead seal, at the top of the radio", way=inwards("screen")),
    Part("lamp_overcharge", (*OVERCHARGE_LAMP, TABLE + 2), "-", note="orange lamp over the switch of the overcharge, lit on the photo"),
    Part("switch_overcharge", (*OVERCHARGE, TABLE + 6), "-", "Rotation", LEFTWARDS, 16, -16, note="Z SUR FPB, SURCHARGE FPB, read"),
    Part("switch_fep_isolation", (*FEP_ISOLATION, TABLE + 8), "-", "Rotation", LEFTWARDS, 0, 60, note="grey bow, ISOL - FEP, half read"),
    Part("switch_right_key", (*KEYS[1], TABLE), "-", "Rotation", UPWARDS, 0, -60, note="right chromed key, without a readable label"),
    turn("handle_switch_box", "box", 156, 24, 0, 0, 60, "grey handle on the right of the switch box: its use was not found"),
    turn("knob_desk_light", "wing", -58, 278, 1, 130, -130, "white knob in its yellow crown: estimated"),
    turn("knob_defrost", "wing", -28, 86, 0, 0, -270, "black lobed knob: estimated"),
    *(turn(f"switch_isolation_{k + 1}", "switches", u, 262, 5.4, 18, -18, "isolating switch, its lead seal is left out", "u") for k, u in enumerate((-58, -8, 42))),
    turn("knob_right_wing", "switches", -30, 184, 1, 30, -30, "black knob under a strip marked 1 and 0: its use was not found"),
    turn("knob_train_heating", "switches", -18, 122, 1, 96, -96, "white lobed knob in a yellow crown: estimated"),
    Part("knob_cab_heating", (110, HEATER[1][1] + 2, HEATER[2][1] - 84), "-", "Rotation", (0, 1, 0), 120, -120, note="knob of the grey box, from blue to red"),
    Part("handle_cab_heating", (110, HEATER[1][1] + 4, HEATER[2][0] + 58), "-", "Rotation", LEFTWARDS, 0, 40, note="black handle of the grey box: movement estimated"),
    Part("handset_radio", on("switches", -91, 234, 0), "-", "Translation", PANELS["switches"].w, 0, 0.25, note="telephone of the radio, lifted off its rest"),
    turn("switch_kvb_class", "gauges", WHEELS[0] + CLASS_KNOB[0], WHEELS[1] + CLASS_KNOB[1], 5, 50, -50, "VO, ME, MA: at rest on ME"),
    Part("screen_speed", on("speed", DIGITS[0], DIGITS[1] + 5, 16.6), "-", note="window of the digital speedometer, a flat face"),
    *(turn(f"needle_clock_{name}", "speed", *CLOCK, 4.4 + k * 1.3, angle, angle - 360, "one turn. At rest it shows 10:08:02") for k, (name, angle) in enumerate(CLOCK_ANGLES.items())),
    needle("needle_brake_cylinder_2", "-", "cylinder", "bar_6", 9, "second needle of the small gauge, one for each bogie: two show on the photo"),
    strip("bar_current_motor_2", "-", 2, 1.5, "third instrument: current of motor 2, in kA"),
    strip("bar_current_field_1", "-", 1, 0.9, "lower row: current of the field of motor 1, in kA, label half read", 1),
    strip("bar_current_field_2", "-", 2, 3.3, "lower row: current of the field of motor 2, in kA, label half read", 1),
    *(signal(f"lamp_{name}", "-", name, note) for name, note in (("ventilation", "upper right sign, not readable: estimated"), ("brake_applied", "sign of the brake, in the middle"), ("sanding", "small lower left sign: estimated"), ("fep", "FEP, read"))),
    *(push(f"button_kvb_{name.lower()}", on("gauges", KVB[0] + u, KVB[1] + KVB_ROW, KVB_CAP_TOP), f"button {name}", 0.0025, inwards("gauges")) for name, u in KVB_BUTTONS.items() if name != "FC"),
    *(replace(turn(f"kvb_wheel_{name}", "gauges", WHEELS[0] + u, WHEELS[1] - 4, DRUM_LIFT - DRUM_RADIUS, 36 * digit, 36 * digit - 324, f"ten digits, {digit} at rest", "u"), value_range=(0, 9)) for name, (u, digit) in DRUMS.items()),
    *(switch(node, "-", index, row, SWITCH_NOTES[node]) for node, index, row in TUMBLERS),
]

LINKS = DATA_PANEL | {
    "lever_direct_brake": train_control("direct_brake"),
    # Its scale starts at F, then 0, then T, where the speed is left to the driver.
    "lever_set_speed": (train_control("set_speed"), {"start": -23.2}),
    "button_quick_fill": train_control("quick_filling"), "button_fep_reset": unused("Electropneumatic brake"), "button_lamp_test": "LampTest", "button_brake_release": unused(),
    "button_sanding": train_control("sanding"), "button_sanding_off": train_control("sanding_cancel"), "button_washer": unused("Windscreen washer"), "button_radio_alarm": unused("Radio alarm"),
    "lamp_overcharge": train_value("overcharge_lamp"), "switch_overcharge": train_control("overcharge"),
    # The bow is down in service, and raised to isolate.
    "switch_fep_isolation": (train_control("electropneumatic_brake"), {"start": 60, "end": 0}),
    "switch_right_key": unused(), "handle_switch_box": unused(), "knob_desk_light": unused("Desk light", 6), "knob_defrost": unused("Defrosting", 6),
    **{f"switch_isolation_{k}": unused("Isolating switch") for k in (1, 2, 3)}, "knob_right_wing": unused(), "knob_train_heating": unused("Train heating", 6),
    "knob_cab_heating": unused("Warmth of the heater", 6), "handle_cab_heating": unused("Heater"), "handset_radio": unused("Radio handset"),
    "screen_speed": "DigitalSpeed", "needle_clock_hours": ("ClockHours", {"value_range": (0, 12)}), "needle_clock_minutes": ("ClockMinutes", {"value_range": (0, 60)}), "needle_clock_seconds": ("ClockSeconds", {"value_range": (0, 60)}),
    "needle_brake_cylinder_2": "BrakeCylinderPressure",
    "bar_effort": (train_value("traction_current_amperes"), {"value_range": (0, 1500), "note": "second upright instrument: current of motor 1"}), "bar_current_motor_2": (train_value("second_traction_current_amperes"), {"value_range": (0, 1500)}),
    "lamp_brake_applied": train_value("brakes_applied"), "lamp_sanding": train_value("sanding_active"), "lamp_fep": train_value("electropneumatic_lamp"),
    "button_kvb_val": train_control("train_data_validate"), "button_kvb_mv": unused("Speed control, MV"), "button_kvb_test": unused("Speed control, test"), "button_kvb_sf": unused("Speed control, SF"),
    "switch_line_breaker_closing": train_control("line_breaker_close"), "switch_compressor_auto": train_control_at("compressor", 1), "switch_compressor_direct": train_control_at("compressor", 2), "switch_fan": unused("Fans"),
    "switch_heating": unused("Heating"), "switch_heated_windscreen": unused("Heated windscreen"), "switch_tail_lights": unused("Tail lights"), "switch_timetable_light": unused("Light of the timetable"),
    "switch_desk_light": unused("Light of the desk"), "switch_lamp_left": unused("Left front lamp"), "switch_lamp_right": unused("Right front lamp"),
    "button_vigilance_alarm_off": unused("Cancel the vigilance alarm"), "button_vigilance_test": train_control("vigilance_test"),
}  # fmt: skip
PARTS = linked(PARTS, LINKS, still=("bar_current_field_1", "bar_current_field_2"))


def cab_file():
    names = ", ".join(f'"{name}"' for name in HIDDEN_EXTERIOR_NODES)
    lines = [
        "// Written by assets/cad/bb7200/cab_parts.py. Notes and confidence: assets/cad/bb7200/REFERENCES.md.",
        "(", "    version: 2,", f"    eye_point: ({metres(EYE)}),", f"    desk_edge: ({metres(DESK_EDGE)}),", f"    hidden_exterior_nodes: [{names}],", "    parts: [",
    ]  # fmt: skip
    for part in PARTS:
        if not part.represents:
            continue
        values = f", value_range: ({part.value_range[0]:g}, {part.value_range[1]:g})" if part.value_range else ""
        lines.append(f'        (node: "{part.node}", movement: {movement(part)}, represents: {part.represents}{values}),')
    return "\n".join([*lines, "    ],", ")", ""])


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(cab_file(), encoding="utf-8", newline="\n")
    written.PARTS = PARTS
    print(written.table())
