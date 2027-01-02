"""Moving, clickable and lit parts of the cab: where they are and how they move.

python assets/cad/bb26000/cab_parts.py CAB.ron

Writes `cab.ron` beside the model and prints the table of REFERENCES.md. The engine reads the file
with crates/railer-game/src/cab/cab_file.rs. Its axes are x to the left, y upwards, z to the front.
"""

import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb26000.cab_frame import (  # noqa: E402
    DESK, EYE, GAUGES, INDICATOR_COLUMNS, INDICATOR_ROWS, INDICATORS, KVB, KVB_BUTTONS, KVB_CAP_TOP, KVB_LAMPS, KVB_ROW, KVB_SIGNAL, PANELS, SPEED_DIAL, STRIPS, WHEEL,
)  # fmt: skip
from assets.cad.bb26000.cab_prints import DIALS  # noqa: E402
from assets.cad.bb26000.cab_small_parts import SMALL_PARTS  # noqa: E402
from assets.cad.shared.desk_links import DATA_PANEL, linked, train_control, train_value, unused  # noqa: E402

# The cab model has everything that shows from the seat, except the wipers.
HIDDEN_EXTERIOR_NODES = ("cab_front",)
DESK_EDGE = (560, -7165, DESK - 40)


@dataclass(frozen=True)
class Part:
    node: str
    # In the axes of the locomotive, millimetres.
    origin: tuple
    # Empty for a part that the engine has no value for: see cab_small_parts.py.
    represents: str
    movement: str = "None"
    axis: tuple = ()
    start: float = 0
    end: float = 0
    value_range: tuple = ()
    note: str = ""
    # Node that carries it along.
    parent: str = ""


def on(panel, u, v, w=0):
    return PANELS[panel].place(u, v, w)


def needle(node, represents, dial, place, end, note):
    panel, u, v, w = place
    scale = DIALS[dial]
    # Counter-clockwise is positive around an axis that points to the driver.
    return Part(node, on(panel, u, v, w), represents, "Rotation", PANELS[panel].w, 0, -scale.sweep * end / scale.end_value, (0, end), note)


def indicator(node, represents, column, row, note):
    return Part(node, on("kvb", INDICATORS[0] + INDICATOR_COLUMNS[column], INDICATORS[1] + INDICATOR_ROWS[row], 7.6), represents, note=note)


def kvb(node, represents, x, y, lift, note, parent=""):
    return Part(node, on("kvb", KVB[0] + x, KVB[1] + y, lift), represents, note=note, parent=parent)


LEFTWARDS, UPWARDS = (1, 0, 0), (0, 0, 1)
(MAIN_U, MAIN_V, _), (CYLINDER_U, CYLINDER_V, _), (EQUAL_U, EQUAL_V, _) = GAUGES.values()
inwards = lambda panel: tuple(-value for value in PANELS[panel].w)
PARTS = [
    Part("wheel_power", WHEEL, "PowerLever", "Rotation", PANELS["console"].w, 100, -100, note="wheel: electric brake to the left, traction to the right, zero in the middle; the real one starts from a stop, angles estimated"),
    Part("lever_brake", (893, -7366, DESK + 2), "BrakeLever", "Rotation", LEFTWARDS, -18, 18, note="PBL lever: release forwards, application backwards; angles estimated"),
    Part("lever_reverser", on("console", -170, 20, -26), "Reverser", "Rotation", PANELS["console"].w, -22, 22, note="cone on the left of the console; which handle is the reverser is estimated"),
    Part("button_emergency_brake", (1118, -7126, DESK), 'EmergencyBrake', "Translation", (0, 0, -1), 0, 0.01, note="BP(URG), read on the photo"),
    Part("button_horn", (128, -7360, DESK), "Horn", "Rotation", LEFTWARDS, -12, 12, note="VA-AVER, read on the photo: low towards the driver, high forwards, directions estimated"),
    Part("button_acknowledge", (188, -7230, DESK), "Acknowledge", "Translation", (0, 0, -1), 0, 0.005, note="BP(AC)SF ACQUITTEMENT, read on the photo"),
    Part("switch_line_breaker", (-50, -7137, DESK + 3), "LineBreaker", "Rotation", UPWARDS, 0, -55, note="knob with a red top: which one is the breaker is estimated"),
    Part("switch_pantograph", (-157, -7075, DESK + 3), "Pantograph", "Rotation", UPWARDS, 0, -45, note="second knob of the plate, estimated"),
    Part("switch_headlights", on("low_left", 6, 66, 2), "Headlights", "Rotation", PANELS["low_left"].u, 24, -10, note="Z-LF of the row of switches; which one is estimated"),
    Part("switch_cab_light", on("low_left", -126, 66, 2), "CabLight", "Rotation", PANELS["low_left"].u, 24, -10, note="Z-LI, first of the row"),
    Part("switch_wipers", on("switches", 88, 58, 2), "Wipers", "Rotation", PANELS["switches"].w, 45, -45, note="large pale knob: its real use was not found"),
    needle("needle_main_reservoir", "MainReservoirPressure", "bar_10", ("gauges", MAIN_U, MAIN_V, 7), 10, "red needle of the upper gauge"),
    needle("needle_brake_pipe", "BrakePipePressure", "bar_10", ("gauges", MAIN_U, MAIN_V, 9.5), 10, "white needle of the upper gauge"),
    needle("needle_brake_cylinder", "BrakeCylinderPressure", "bar_6", ("gauges", CYLINDER_U, CYLINDER_V, 8), 6, "MAN-CYL-F"),
    needle("needle_equalising_reservoir", "EqualisingReservoirPressure", "bar_10", ("gauges", EQUAL_U, EQUAL_V, 8), 10, "estimated: the photo reads 5 bar"),
    needle("needle_speed", "Speed", "speed", ("switches", SPEED_DIAL[0], SPEED_DIAL[1] - 12, 7), 200, "small dial from 0 to 200 km/h. The digital speedometer stays off"),
    Part("bar_line_voltage", on("switches", STRIPS[0] - 2.2, 164, 1.6), "LineVoltage", "Translation", PANELS["switches"].v, 0, 0.082, (0, 2000), "first strip, a red mark that slides along it; which one is estimated"),
    Part("bar_effort", on("switches", STRIPS[1] - 2.2, 164, 1.6), "Effort", "Translation", PANELS["switches"].v, 0, 0.082, (0, 320), "second strip, estimated"),
    indicator("lamp_line_breaker", "LineBreakerLamp", 0, 0, "which square is estimated"),
    indicator("lamp_emergency_brake", "EmergencyBrakeLamp", 0, 1, "which square is estimated"),
    indicator("lamp_doors", "DoorsLamp", 1, 1, "which square is estimated"),
    indicator("lamp_wheel_slide", "WheelSlideLamp", 0, 2, "square PATIN; its place is estimated"),
    kvb("screen_kvb", "KvbScreen", -27.5, 18, 6.6, "both windows of the KVB panel"),
    kvb("lamp_signal", "ClosedSignalLamp", *KVB_SIGNAL, 9, "round lamp LS(SF) in its housing"),
    kvb("lamp_kvb_speed", "KvbSpeedLamp", *KVB_LAMPS["speed"], 6.1, "lamp V: too fast"),
    kvb("lamp_kvb_brake", "KvbBrakeLamp", *KVB_LAMPS["brake"], 6.1, "lamp of the brake symbol"),
    kvb("lamp_kvb_ground", "KvbGroundLamp", *KVB_LAMPS["ground"], 6.1, "PANNE SOL"),
    kvb("lamp_kvb_train", "KvbTrainLamp", *KVB_LAMPS["train"], 6.1, "PANNE ENGIN"),
    Part("button_kvb_pass", on("kvb", KVB[0] + KVB_BUTTONS["FC"], KVB[1] + KVB_ROW, KVB_CAP_TOP), "PassClosedSignal", "Translation", inwards("kvb"), 0, 0.0025, note="chequered button BP(FC)"),
    kvb("lamp_kvb_pass", "KvbPassLamp", KVB_BUTTONS["FC"], KVB_ROW, KVB_CAP_TOP + 0.1, "face of this button, it moves with it", "button_kvb_pass"),
]


def small(item):
    kind, axis, start, end = item.movement or ("None", "", 0, 0)
    share = 0.001 if kind == "Translation" else 1
    return Part(item.node, on(item.panel, *item.place), "", kind, getattr(PANELS[item.panel], axis) if axis else (), start * share, end * share, item.value_range, item.note)


LINKS = DATA_PANEL | {
    # Its plate says Z(VI), the set speed. The wipers are then Z-EV, on the right.
    "switch_wipers": (train_control("set_speed"), {"start": 135, "end": -135, "note": "large pale knob Z(VI), set speed"}), "button_washer": ("Wipers", {"note": "Z-EV, wipers"}),
    "switch_desk_light": unused("Desk light"), "button_lamp_test": "LampTest", "needle_clock_hours": "ClockHours", "needle_clock_minutes": "ClockMinutes", "needle_clock_seconds": "ClockSeconds",
    "button_main_pipe_isolation": unused("Main pipe isolation"), "switch_brake_valve_isolation": train_control("brake_valve_neutral"), "lamp_overcharge": train_value("overcharge_lamp"), "lamp_neutral": train_value("neutral_lamp"),
    "button_kvb_validate": train_control("train_data_validate"), "button_kvb_silence": unused("Speed control, MV"), "button_kvb_test": unused("Speed control, test"), "button_kvb_failure": unused("Speed control, SF"),
    "lamp_ls_pt": train_value("pantograph_raised"), "lamp_signal_repeater": train_value("signal_repetition_lamp"), "lamp_cp": train_value("compressor_running"), "lamp_sa": train_value("sanding_active"),
    "screen_speed": "DigitalSpeed", "button_speed_minus": unused("Digital speedometer, minus"), "button_speed_plus": unused("Digital speedometer, plus"),
    "bar_current_1": (train_value("traction_current_amperes"), {"value_range": (0, 2000)}), "bar_current_2": (train_value("second_traction_current_amperes"), {"value_range": (0, 2000)}),
    "switch_pantograph_selection": unused("Choice of the pantograph"), "switch_line_breaker_lock": "LineBreaker", "switch_line_breaker_close": train_control("line_breaker_close"), "switch_compressor": train_control("compressor"),
    "switch_fans": unused("Fans"), "switch_heating": unused("Heating"), "switch_lighting": unused("Lighting"), "switch_bv": unused(), "button_right_panel": unused(),
    "switch_machine_light": unused("Machine room light"), "switch_tail_lights": unused("Tail lights"), "switch_cab_heating": unused("Cab heating"), "switch_high_beam": unused("High beam"), "switch_demister": unused("Demister"),
    "button_sanding": train_control("sanding"), "button_sanding_off": train_control("sanding_cancel"), "button_brake_release": unused("Brake release"), "button_quick_fill": train_control("quick_filling"),
    "knob_volume_kvb": unused("Loudness of the speed control", 6), "knob_volume_radio": unused("Loudness of the radio", 6), "knob_heating": unused("Strength of the cab heating", 6),
    "button_radio_red": unused("Radio"), "button_radio_green": unused("Radio"), "button_radio_call": unused("Radio"), "button_radio_alarm": unused("Radio alarm"),
    "lever_direct_brake": train_control("direct_brake"), "lever_electric_brake": unused(), "lever_console_right": unused(places=3),
}  # fmt: skip
PARTS = linked([*PARTS, *(small(item) for item in SMALL_PARTS)], LINKS)


def number(value):
    text = f"{value:.4f}".rstrip("0").rstrip(".")
    return "0" if text == "-0" else text


def engine(vector):
    x, y, z = vector
    return ", ".join(number(value) for value in (x, z, -y))


def movement(part):
    if part.movement == "None":
        return "None"
    unit = "degrees" if part.movement == "Rotation" else "metres"
    return f"{part.movement}(axis: ({engine(part.axis)}), start_{unit}: {number(part.start)}, end_{unit}: {number(part.end)})"


def metres(point):
    return engine([value / 1000 for value in point])


def cab_file():
    names = ", ".join(f'"{name}"' for name in HIDDEN_EXTERIOR_NODES)
    lines = [
        "// Written by assets/cad/bb26000/cab_parts.py. Notes and confidence: assets/cad/bb26000/REFERENCES.md.",
        "(", "    version: 2,", f"    eye_point: ({metres(EYE)}),", f"    desk_edge: ({metres(DESK_EDGE)}),", f"    hidden_exterior_nodes: [{names}],", "    parts: [",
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
