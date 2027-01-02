"""Moving, clickable and lit parts of the cab: where they are and how they move.

python assets/cad/cc6500/cab_parts.py CAB.ron

Writes `cab.ron` beside the model and prints the table of REFERENCES.md. The engine reads the file with
crates/railer-game/src/cab/cab_file.rs. Its axes are x to the left, y upwards, z to the front.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb26000.cab_parts import Part, metres, movement  # noqa: E402
from assets.cad.cc6500.cab_frame import (  # noqa: E402
    APRON_BUTTONS, BATTERY, BATTERY_ROOM, CLOCK, CONTROLS, DESK, DESK_FRONT, DIRECT_BRAKE, DRIVER, DRUM_LIFT, DRUM_RADIUS, DRUM_ROW, EMERGENCY, EYE, FLOOR, GAUGES, HEATING_KNOB, HORN, KVB, KVB_BUTTONS, KVB_CAP_TOP, KVB_DRUMS, KVB_LAMPS,
    KVB_ROW, KVB_SIGNAL, LAMP_COLUMNS, LAMP_ROWS, METER_HEIGHT, METER_V, METERS, NOTCHES, PANELS, PANTOGRAPH, RADIO_ALARM, RADIO_FLAPS, RADIO_KNOBS, REPEATER, REPEATER_LIFT, SCREEN, SOUND_KNOB, SPEED_DIAL, STRIP_KEY, TABLE, TUMBLER_ROWS,
    TUMBLERS, WHEEL, WHEELS, WIPER_BUTTONS, WIPER_FLOW, WIPER_SELECTOR,
)  # fmt: skip
from assets.cad.cc6500.cab_prints import DIALS  # noqa: E402
from assets.cad.shared.desk_links import DATA_PANEL, linked, train_control, train_control_at, train_value, unused  # noqa: E402

# The cab model has everything that shows from the seat, except the wipers. This node carries the lamps of the nose.
HIDDEN_EXTERIOR_NODES = ("cab_front",)


def on(panel, u, v, w=0):
    return PANELS[panel].place(u, v, w)


def needle(node, represents, dial, place, end, note):
    panel, u, v, w = place
    scale = DIALS[dial]
    # Counter-clockwise is positive around an axis that points to the driver.
    return Part(node, on(panel, u, v, w), represents, "Rotation", PANELS[panel].w, 0, -scale.sweep * end / scale.end_value, (0, end), note)


def lamp(node, represents, column, row, note):
    return Part(node, on("gauges", SCREEN[0] + LAMP_COLUMNS[column], SCREEN[1] + LAMP_ROWS[row], 5), represents, note=note)


def kvb(node, represents, x, y, lift, note, parent=""):
    return Part(node, on("gauges", KVB[0] + x, KVB[1] + y, lift), represents, note=note, parent=parent)


def bar(node, represents, index, values, note):
    return Part(node, on("meters", METERS[index] + 9.5, METER_V - METER_HEIGHT / 2 + 7, 4.6), represents, "Translation", PANELS["meters"].v, 0, (METER_HEIGHT - 14) / 1000, values, note)


def standing(name, lift=0):
    x, ahead = CONTROLS[name]
    return x, -ahead, DESK + lift


def flap(node, represents, place, note):
    """Tumbler: down when it is off, up when it is on."""
    return Part(node, on(*place), represents, "Rotation", PANELS[place[0]].u, 0, -76, note=note)


def tumbler(node, represents, column, row, note):
    u = TUMBLERS[column] if isinstance(column, int) else (TUMBLERS[5] + TUMBLERS[6]) / 2
    return flap(node, represents, ("switches", u, TUMBLER_ROWS[row], 4), note)


def button(node, place, note, travel=0.004):
    return Part(node, on(*place), "", "Translation", tuple(-value for value in PANELS[place[0]].w), 0, travel, note=note)


def knob(node, place, start, end, note, represents="", values=()):
    return Part(node, on(*place), represents, "Rotation", PANELS[place[0]].w, start, end, values, note)


def at_desk(name, lift):
    x, ahead = CONTROLS[name]
    return "desk", -x, ahead, lift


def drum(node):
    shift, rest = KVB_DRUMS[node]
    place = on("gauges", WHEELS[0] + shift, WHEELS[1] + DRUM_ROW, DRUM_LIFT - DRUM_RADIUS)
    return Part(node, place, "", "Rotation", PANELS["gauges"].u, -36 * rest, 36 * (9 - rest), (0, 9), f"data of the KVB, one digit every 36 degrees. {rest} at rest")


LEFTWARDS, UPWARDS, DOWNWARDS = (1, 0, 0), (0, 0, 1), (0, 0, -1)
inwards = tuple(-value for value in PANELS["gauges"].w)
PARTS = [
    Part("wheel_power", WHEEL, "PowerLever", "Rotation", PANELS["console"].w, 45, -45, note="traction wheel: its green index goes to PR on the left for the traction, to FR on the right for the rheostatic brake. One mark every 10 degrees: PR + STOP - 0 P - STOP + FR. Its middle is between 0 and P. The real one springs back to its stops and moves the camshaft notch by notch: here the place of the wheel is the effort"),
    Part("lever_reverser", on("console", 0, 52, -6), "Reverser", "Rotation", PANELS["console"].w, -20, 20, note="small lever on the left of the console, forward, neutral, backward"),
    Part("lever_shunt", on("console", 0, -26, 8), "", "Rotation", PANELS["console"].w, 0, 60, note="weakening of the field, eight notches"),
    Part("lever_brake", standing("brake", 2), "BrakeLever", "Rotation", LEFTWARDS, -18, 18, note="lever of the PBL 2 valve: release forwards, application backwards, as on its plates; angles estimated"),
    Part("lever_direct_brake", (DIRECT_BRAKE[0], -DIRECT_BRAKE[1], DESK + 8), "", "Rotation", LEFTWARDS, -14, 14, note="brake of the locomotive alone"),
    Part("button_emergency_brake", (EMERGENCY[0], -EMERGENCY[1], DESK + 9), "EmergencyBrake", "Translation", DOWNWARDS, 0, 0.012, note="red mushroom of the emergency application"),
    Part("button_horn", (HORN[0], -HORN[1], TABLE), "Horn", "Rotation", LEFTWARDS, -12, 12, note="lever on the right table: low towards the driver, high forwards, directions estimated"),
    Part("button_acknowledge", standing("acknowledge", 2), "Acknowledge", "Translation", DOWNWARDS, 0, 0.005, note="yellow button BP(AC)SF"),
    Part("switch_pantograph", (PANTOGRAPH[0], -PANTOGRAPH[1], TABLE + 15.5), "Pantograph", "Rotation", UPWARDS, -70, 0, note="removable handle Z-PT: 0, front, rear, both. Only the rear one goes up"),
    tumbler("switch_line_breaker", "LineBreaker", 0, 0, "DISJONCTEUR"),
    tumbler("switch_line_breaker_close", "", 1, 0, "ENCLENCH. D.J., held until the breaker closes, springs back"),
    tumbler("switch_compressor_auto", "", 2, 0, "COMPRESSEUR AUTO."),
    tumbler("switch_compressor_direct", "", 3, 0, "COMPRESSEUR DIRECT"),
    tumbler("switch_heating", "", 5, 0, "CHAUFFAGE"),
    tumbler("switch_heated_windscreen", "", 6, 0, "VITRE CHAUFFANTE"),
    tumbler("switch_series_start", "", 7, 0, "DEMARRAGE SERIE"),
    tumbler("switch_gauge_light", "", 0, 1, "only the sign of a lamp: lamps of the instruments, estimated"),
    tumbler("switch_cab_light", "CabLight", 1, 1, "sign of a lamp, then a word that ends in INE: CABINE, estimated"),
    tumbler("switch_desk_light", "", 2, 1, "PUPITRE"),
    tumbler("switch_front_lamp_left", "", 3, 1, "FANAL GAUCHE"),
    tumbler("switch_front_lamp_right", "", 4, 1, "FANAL DROIT"),
    tumbler("switch_headlights", "Headlights", 5.5, 1, "PROJECTEURS, two tumblers joined by a bar"),
    tumbler("button_vigilance_alarm_off", "", 7, 1, "ANNUL. ALARME VA, a tumbler"),
    tumbler("button_vigilance_test", "", 8, 1, "ESSAI VA, a tumbler"),
    knob("switch_desk_key", ("switches", *STRIP_KEY, 2.4), 0, -90, "lock at the right end of the strip, no label: key of the desk, estimated"),
    knob("switch_wipers", ("radio", *WIPER_FLOW, 0), 0, 270, "valve marked + and -, its arrow goes to the +: speed of the wipers", "Wipers"),
    knob("switch_wiper_selection", ("radio", *WIPER_SELECTOR, 3.6), 100, -100, "SELECTEUR EV-LV: G, left windscreen, on the left, G+D, both, on the right, off in the middle"),
    button("button_wipers", ("radio", *WIPER_BUTTONS["wipers"], 1), "EV, wipers"),
    button("button_washer", ("radio", *WIPER_BUTTONS["washer"], 1), "LV, washer"),
    flap("switch_tail_light_left", "", ("radio", RADIO_FLAPS["left"], 162, 3), "FEU ROUGE G"),
    flap("switch_engine_room_light", "", ("radio", RADIO_FLAPS["room"], 162, 3), "SALLE DES MACHINES, two tumblers joined by a bar"),
    flap("switch_tail_light_right", "", ("radio", RADIO_FLAPS["right"], 162, 3), "FEU ROUGE D"),
    knob("switch_radio_mode", ("radio", *RADIO_KNOBS["mode"], 8.6), 40, -40, "RADIO, marked A, M1, M2"),
    knob("switch_radio_volume", ("radio", *RADIO_KNOBS["volume"], 8.6), 135, -135, "VOLUME"),
    button("button_radio_alarm", ("radio", *RADIO_ALARM, 8.6), "red button of the radio. Its keys stay printed"),
    knob("switch_sound_volume", ("side_box", *SOUND_KNOB, 0.6), 75, -75, "VRT-SON-RSO, loudness of the repetition of the signals, 1 to 6"),
    Part("lamp_overcharge", on(*at_desk("surcharge", 8.2)), "", note="orange lamp marked S"),
    button("switch_overcharge", at_desk("screw_button", 5.2), "BP(SUR)FPB, a push button"),
    knob("switch_brake_valve", at_desk("socket", 1.4), 90, -180, "ZFPB: NEUTRE, RETRAIT, ISOLEMENT, SERVICE, one every 90 degrees, with its removable handle. Order of the places estimated"),
    button("button_quick_fill", at_desk("big_flow", 2.2), "BP(GD)FPB, large flow"),
    button("button_fep_reset", at_desk("rearm", 2.2), "BP-FEP"),
    flap("switch_fep_isolation", "", at_desk("cut_out", 9), "HVFEP"),
    button("button_telecom_alert", at_desk("alert", 4.2), "TELECOM. ALERTE"),
    knob("switch_telecom", at_desk("alert_off", 4.2), 0, 90, "rotary switch with a white bar. Its label could not be read"),
    knob("switch_desk_light_level", at_desk("desk_light", 1), 135, -135, "RH(LP), strength of the lamps of the desk"),
    knob("switch_gauge_light_level", at_desk("wipers", 0), 135, -135, "milled knob in the corner, no readable label: lamps of the instruments, estimated"),
    button("button_apron_left", ("apron", *APRON_BUTTONS["left"], 1), "push button on the front edge, label not readable: sand or vigilance"),
    button("button_apron_right", ("apron", *APRON_BUTTONS["right"], 1), "the same on the right"),
    Part("switch_heating_level", HEATING_KNOB, "", "Rotation", (0, 1, 0), 135, -135, note="on the heater below the right table"),
    Part("pedal_vigilance", (608, -8358, FLOOR + 90), "", "Rotation", LEFTWARDS, 0, 7, note="VEILLE AUTO"),
    Part("pedal_floor_button", (980, -8380, FLOOR + 128), "", "Translation", DOWNWARDS, 0, 0.012, note="red button of the round box on the platform, use unknown"),
    Part("drum_notches", on("notches", *REPEATER, REPEATER_LIFT), "", "Rotation", PANELS["notches"].w, 0, -7.2 * NOTCHES, (0, NOTCHES), "repeater of the notches, 1 to 28 in series-parallel, 29 to 48 in parallel. Its numbers are estimated: the photos only show some of them"),
    needle("needle_main_reservoir", "MainReservoirPressure", "bar_10", ("gauges", *GAUGES["main"][:2], 7), 10, "red needle of the large gauge, as on its plate"),
    needle("needle_equalising_reservoir", "EqualisingReservoirPressure", "bar_10", ("gauges", *GAUGES["main"][:2], 9.4), 10, "white needle of the large gauge, as on its plate"),
    needle("needle_brake_pipe", "BrakePipePressure", "bar_10", ("gauges", *GAUGES["pipe"][:2], 7.6), 10, "gauge in the middle"),
    needle("needle_brake_cylinder", "BrakeCylinderPressure", "bar_6", ("gauges", *GAUGES["cylinder"][:2], 7.6), 6, "gauge from 0 to 6 bar, first bogie"),
    needle("needle_brake_cylinder_2", "", "bar_6", ("gauges", *GAUGES["cylinder"][:2], 9.6), 6, "the same, second bogie"),
    needle("needle_speed", "Speed", "speed", ("speed", *SPEED_DIAL, 50.4), 200, "speed recorder"),
    Part("needle_clock_hours", on("speed", *CLOCK[:2], 48.7), "", "Rotation", PANELS["speed"].w, 0, -360, (0, 12), "small clock of the recorder. It has no hand for the seconds"),
    Part("needle_clock_minutes", on("speed", *CLOCK[:2], 49.5), "", "Rotation", PANELS["speed"].w, 0, -360, (0, 60), ""),
    bar("bar_line_voltage", "LineVoltage", 0, (0, 2000), "UL, volts of the line"),
    bar("bar_motor_1", "Effort", 1, (0, 217), "current of motor group 1: follows the effort, 1.2 kA at 130 kN, estimated"),
    bar("bar_motor_2", "Effort", 2, (0, 217), "the same for group 2"),
    bar("bar_brake_current", "", 3, (), "current of the rheostatic brake, up to 1,000 A"),
    bar("bar_brake_battery", "", 4, (0, 45), "UBAFR, battery of the rheostatic brake"),
    Part("bar_battery", on("notches", BATTERY[0] - BATTERY_ROOM / 2, BATTERY[1] + 5.5, 6.7), "", "Translation", PANELS["notches"].u, 0, BATTERY_ROOM / 1000, (0, 125), "V-BA, battery"),
    lamp("lamp_line_breaker", "LineBreakerLamp", 0, 0, "sign of an open breaker, red"),
    lamp("lamp_rheostat_zero", "", 1, 0, "sign of a resistor and 0, violet: camshaft at its first notch, estimated"),
    lamp("lamp_wheel_slide", "WheelSlideLamp", 2, 0, "spiral with an arrow, red: a wheel that slips, estimated"),
    lamp("lamp_cb", "", 3, 0, "CB, red, meaning not found"),
    *(lamp(f"lamp_oil_pump_{pump}", "", (pump - 1) // 2, 2 - pump % 2, f"PH{pump}, oil pump, {'red' if pump < 3 else 'yellow'}") for pump in range(1, 7)),
    lamp("lamp_fep", "", 3, 1, "FEP, electropneumatic brake, yellow"),
    lamp("lamp_battery", "", 3, 2, "sign of a battery, yellow"),
    kvb("screen_kvb", "KvbScreen", -27.5, 18, 6.6, "both windows of the KVB panel"),
    kvb("lamp_signal", "ClosedSignalLamp", *KVB_SIGNAL, 9, "round lamp LS(SF) in its housing"),
    kvb("lamp_kvb_speed", "KvbSpeedLamp", *KVB_LAMPS["speed"], 6.1, "lamp V: too fast"),
    kvb("lamp_kvb_brake", "KvbBrakeLamp", *KVB_LAMPS["brake"], 6.1, "lamp of the brake symbol"),
    kvb("lamp_kvb_ground", "KvbGroundLamp", *KVB_LAMPS["ground"], 6.1, "PANNE SOL"),
    kvb("lamp_kvb_train", "KvbTrainLamp", *KVB_LAMPS["train"], 6.1, "PANNE ENGIN"),
    *(button(node, ("gauges", KVB[0] + KVB_BUTTONS[name], KVB[1] + KVB_ROW, KVB_CAP_TOP), f"{name} button of the KVB", 0.0025) for name, node in (("VAL", "button_kvb_validate"), ("MV", "button_kvb_mv"), ("TEST", "button_kvb_test"), ("SF", "button_kvb_sf"))),
    *(drum(node) for node in KVB_DRUMS),
    knob("switch_kvb_class", ("gauges", WHEELS[0] + 72, WHEELS[1] - 5, 5.2), 45, -45, "VO, ME, MA: three places. ME at rest"),
    Part("button_kvb_pass", on("gauges", KVB[0] + KVB_BUTTONS["FC"], KVB[1] + KVB_ROW, KVB_CAP_TOP), "PassClosedSignal", "Translation", inwards, 0, 0.0025, note="chequered button BP(FC)"),
    kvb("lamp_kvb_pass", "KvbPassLamp", KVB_BUTTONS["FC"], KVB_ROW, KVB_CAP_TOP + 0.1, "face of this button, it moves with it", "button_kvb_pass"),
]

LINKS = DATA_PANEL | {
    "lever_shunt": train_control("field_weakening"), "lever_direct_brake": train_control("direct_brake"), "switch_line_breaker_close": train_control("line_breaker_close"), "switch_series_start": train_control("series_start"),
    "switch_compressor_auto": train_control_at("compressor", 1), "switch_compressor_direct": train_control_at("compressor", 2),
    "switch_heating": unused("Heating"), "switch_heated_windscreen": unused("Heated windscreen"), "switch_gauge_light": unused("Light of the instruments"), "switch_desk_light": unused("Desk light"),
    "switch_front_lamp_left": unused("Left front lamp"), "switch_front_lamp_right": unused("Right front lamp"), "button_vigilance_alarm_off": unused("Cancel the vigilance alarm"), "button_vigilance_test": train_control("vigilance_test"),
    "switch_desk_key": unused("Desk key"), "switch_wiper_selection": unused("Windscreens to wipe", 3), "button_wipers": unused("Wipers"), "button_washer": unused("Windscreen washer"),
    "switch_tail_light_left": unused("Left tail light"), "switch_tail_light_right": unused("Right tail light"), "switch_engine_room_light": unused("Machine room light"),
    "switch_radio_mode": unused("Radio mode", 3), "switch_radio_volume": unused("Radio volume", 6), "button_radio_alarm": unused("Radio alarm"), "switch_sound_volume": unused("Loudness of the signal repetition", 6),
    "lamp_overcharge": train_value("overcharge_lamp"), "switch_overcharge": train_control("overcharge"), "button_quick_fill": train_control("quick_filling"),
    "switch_brake_valve": (train_control("brake_valve_neutral"), {"start": -180, "end": 90}),
    "button_fep_reset": unused("Electropneumatic brake"), "switch_fep_isolation": train_control("electropneumatic_brake"), "button_telecom_alert": unused("Telecom alert"), "switch_telecom": unused(),
    "switch_desk_light_level": unused("Strength of the desk light", 6), "switch_gauge_light_level": unused(places=6), "switch_heating_level": unused("Heater", 6),
    # Their plates cannot be read: as on the BB 7200, whose desk is the closest.
    "button_apron_left": train_control("sanding"), "button_apron_right": train_control("sanding_cancel"),
    "pedal_vigilance": train_control("vigilance"), "pedal_floor_button": unused(),
    "drum_notches": train_value("traction_notch"), "needle_brake_cylinder_2": "BrakeCylinderPressure", "needle_clock_hours": "ClockHours", "needle_clock_minutes": "ClockMinutes",
    # Their scales go up to 2 kA and 1 kA.
    "bar_motor_1": (train_value("traction_current_amperes"), {"value_range": (0, 2000), "note": "current of motor group 1"}), "bar_motor_2": (train_value("second_traction_current_amperes"), {"value_range": (0, 2000), "note": "current of motor group 2"}),
    "bar_brake_current": (train_value("brake_current_amperes"), {"value_range": (0, 1000)}), "bar_battery": train_value("battery_volts"),
    "lamp_rheostat_zero": train_value("resistors_in_circuit"), "lamp_fep": train_value("electropneumatic_lamp"), **{f"lamp_oil_pump_{pump}": train_value(f"oil_pump_lamp_{pump}") for pump in range(1, 7)},
    "button_kvb_validate": train_control("train_data_validate"), "button_kvb_mv": unused("Speed control, MV"), "button_kvb_test": unused("Speed control, test"), "button_kvb_sf": unused("Speed control, SF"),
}  # fmt: skip
PARTS = linked(PARTS, LINKS, still=("bar_brake_battery",))


def cab_file():
    names = ", ".join(f'"{name}"' for name in HIDDEN_EXTERIOR_NODES)
    lines = [
        "// Written by assets/cad/cc6500/cab_parts.py. Notes and confidence: assets/cad/cc6500/REFERENCES.md.",
        "(", "    version: 2,", f"    eye_point: ({metres(EYE)}),", f"    desk_edge: ({metres((DRIVER, DESK_FRONT, DESK))}),", f"    hidden_exterior_nodes: [{names}],", "    parts: [",
    ]  # fmt: skip
    for part in PARTS:
        # Parts without a value in the engine are in the model, and do not move.
        if part.represents:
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
