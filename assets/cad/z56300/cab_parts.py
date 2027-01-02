"""Moving, clickable and lit parts of the cab: where they are and how they move.

python assets/cad/z56300/cab_parts.py CAB.ron

Writes `cab.ron` beside the model and prints the table of REFERENCES.md. The engine reads the file with
crates/railer-game/src/cab/cab_file.rs. Its axes are x to the left, y upwards, z to the front.
"""

import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.z56300.cab_frame import ACKNOWLEDGE, BRAKE, DESK, DIAL, DMI, EMERGENCY, EYE, FLOOR, GAUGES, HORN, INFORMATION, KVB, MONITORS, PANELS, RADIO, SET_SPEED, TRAIN_SCREEN, body_axes, on_desk  # noqa: E402
from assets.cad.z56300.cab_prints import DIALS  # noqa: E402
from assets.cad.shared.desk_links import linked, train_control, train_value, unused  # noqa: E402

# The cab model has everything that shows from the seat, except the wiper.
HIDDEN_EXTERIOR_NODES = ("nose_1",)


@dataclass(frozen=True)
class Part:
    node: str
    # Millimetres: x to the left, s to the rear from the coupler, z up.
    origin: tuple
    # Empty for a control that the game does not know yet: its node is in the model, not in `cab.ron`.
    represents: str
    movement: str = "None"
    axis: tuple = ()
    start: float = 0
    end: float = 0
    value_range: tuple = ()
    note: str = ""
    # Node that carries it along.
    parent: str = ""
    # What cab_controls.py draws, for the controls that look alike: (kind, finish, radius), on a place (u, v, w) of a panel.
    shape: tuple = ()
    panel: str = ""
    spot: tuple = ()


def on(panel, u, v, w=0):
    return PANELS[panel].place(u, v, w)


def needle(node, represents, panel, place, dial, lift, note):
    scale = DIALS[dial]
    # Counter-clockwise is positive around an axis that points to the driver.
    return Part(node, on(panel, *place, lift), represents, "Rotation", PANELS[panel].w, 0, -scale.sweep, (0, scale.end_value), note)


def control(node, panel, place, shape, note, represents="", movement=None):
    """A control that looks like others: `shape` is its kind, its finish and its radius. Its movement follows its kind."""
    u, v, w = (*place, 0)[:3]
    inwards = tuple(-value for value in PANELS[panel].w)
    kind, axis, start, end = movement or {
        "button": ("Translation", inwards, 0, 0.004),
        "key": ("Translation", inwards, 0, 0.001),
        "softkey": ("Translation", inwards, 0, 0.001),
        "handle": ("Rotation", PANELS[panel].w, 40, -40),
        "knob": ("Rotation", PANELS[panel].w, 130, -130),
        "joystick": ("Rotation", PANELS[panel].u, 16, -16),
        "rocker": ("Rotation", PANELS[panel].u, 10, -10),
        "screen": ("None", (), 0, 0),
    }[shape[0]]
    return Part(node, on(panel, u, v, w), represents, kind, axis, start, end, note=note, shape=shape, panel=panel, spot=(u, v, w))


def on_top(node, x, s, shape, note, represents="", movement=None):
    """The same on the desk, from its place on the plan."""
    return control(node, "desk", on_desk(x, s), shape, note, represents, movement)


def alarm(node, represents, column, row, note):
    return Part(node, on("centre", -176 - 48 + column * 32, 128 + 68 - row * 34 + 1, 2.9), represents, note=note)


def kvb(node, represents, x, y, lift, note, parent=""):
    return Part(node, on("centre", DMI[0] + x, DMI[1] + y, lift), represents, note=note, parent=parent)


LEFTWARDS, UPWARDS = (1, 0, 0), (0, 0, 1)
UNREAD = "its sign cannot be read"
PARTS = [
    # Known by the game.
    Part("lever_power", (-225, 1400, DESK - 8), "PowerLever", "Rotation", LEFTWARDS, -26, 26, note="round knob in its slot, T and F on its plate: traction forwards, electric brake backwards; the angles are estimated"),
    Part("lever_brake", (*BRAKE, DESK), "BrakeLever", "Rotation", UPWARDS, 50, -50, note="large knob on the right of the lever; that it is the one of the air brake, and its angles, are estimated"),
    Part("lever_reverser", (-149, 1172, DESK), "Reverser", "Rotation", UPWARDS, 40, -40, note="first of both black knobs on the right of the tray; which one is estimated"),
    Part("button_horn", (*HORN, DESK), "Horn", "Rotation", LEFTWARDS, -14, 14, note="joystick with the two horn signs: low towards the driver, high forwards"),
    Part("button_emergency_brake", (*EMERGENCY, DESK), "EmergencyBrake", "Translation", (0, 0, -1), 0, 0.01, note="red button on the left of the desk"),
    Part("button_acknowledge", (*ACKNOWLEDGE, DESK + 2), "Acknowledge", "Translation", (0, 0, -1), 0, 0.005, note="yellow button on the right, with the sign of a signal"),
    Part("button_acknowledge_left", (300, 1290, DESK + 2), "Acknowledge", "Translation", (0, 0, -1), 0, 0.005, note="the same on the left, with the same sign"),
    control("button_doors_left", "side_left", (64, 66, 3), ("button", "button_yellow", 12), "lit yellow button of the left column; that it opens the doors is estimated", "LeftDoors"),
    on_top("button_doors_right", -575, 1590, ("button", "button_white", 11), "lit button between both arrows, on the right of the desk; that it opens the doors is estimated", "RightDoors"),
    on_top("switch_pantograph", 385, 1262, ("handle", "gloss_plastic", 19), "turning handle with the signs of a pantograph, raised, lowered and emergency", "Pantograph"),
    on_top("switch_line_breaker", 436, 1340, ("handle", "gloss_plastic", 19), "turning handle with the sign of a circuit breaker", "LineBreaker"),
    on_top("switch_headlights", 186, 1291, ("rocker", "gloss_plastic", 12), "flap in its square plate, with the sign of a lamp", "Headlights"),
    control("switch_cab_light", "monitors_right", (115, 508, 6), ("handle", "gloss_plastic", 19), "on the cabinet, with the sign of a ceiling lamp", "CabLight"),
    control("switch_wipers", "side_right", (58, 48, 3), ("handle", "gloss_plastic", 19), "0, intermittent, slow and fast, with the sign of the wiper", "Wipers", ("Rotation", PANELS["side_right"].w, 60, -60)),
    needle("needle_speed", "Speed", "centre", DIAL, "speed", 3.4, "drawn by the screen on the real train; a needle here"),
    needle("needle_set_speed", "SetSpeed", "centre", DIAL, "speed", 2.8, "mark on the edge of the dial"),
    needle("needle_brake_cylinder", "BrakeCylinderPressure", "side_right", GAUGES["cylinder"][:2], "bar_6", 9.5, "upper gauge"),
    needle("needle_brake_pipe", "BrakePipePressure", "side_right", GAUGES["pipe"][:2], "bar_12", 11, "lower gauge, white needle"),
    needle("needle_main_reservoir", "MainReservoirPressure", "side_right", GAUGES["pipe"][:2], "bar_12", 9.2, "lower gauge, red needle"),
    alarm("lamp_line_breaker", "LineBreakerLamp", 0, 1, "its square is estimated"),
    alarm("lamp_emergency_brake", "EmergencyBrakeLamp", 2, 2, "red square FU, read on the photo"),
    alarm("lamp_wheel_slide", "WheelSlideLamp", 1, 2, "its square is estimated"),
    alarm("lamp_doors", "DoorsLamp", 1, 3, "its square is estimated"),
    alarm("lamp_signal", "ClosedSignalLamp", 3, 1, "its square is estimated"),
    Part("screen_information", on("screen_right", *INFORMATION, 2.6), "InformationScreen", note="211 x 158 mm"),
    Part("screen_kvb", on("centre", *KVB, 3), "KvbScreen", note="112 x 25 mm, under the dial: on the real train both share one screen"),
    kvb("lamp_kvb_speed", "KvbSpeedLamp", 46, -38, 2.9, "right of the line of the speed control"),
    kvb("lamp_kvb_brake", "KvbBrakeLamp", 62, -38, 2.9, "right of the line of the speed control"),
    kvb("lamp_kvb_ground", "KvbGroundLamp", 46, -56, 2.9, "right of the line of the speed control"),
    kvb("lamp_kvb_train", "KvbTrainLamp", 62, -56, 2.9, "right of the line of the speed control"),
    Part("button_kvb_pass", on("centre", DMI[0] + 86, DMI[1] - 47, 8), "PassClosedSignal", "Translation", tuple(-value for value in PANELS["centre"].w), 0, 0.0025, note="a key of the screen on the real train"),
    kvb("lamp_kvb_pass", "KvbPassLamp", 86, -47, 8, "face of this button; it moves with it", "button_kvb_pass"),
    # What they stand for is in LINKS. Screens first: each one is a flat face.
    control("screen_dmi", "centre", (*DMI, 2.2), ("screen", "dmi", 0), "204 x 150 mm: the dial, with the line of the speed control below"),
    control("screen_train", "screen_left", (*TRAIN_SCREEN, 2.4), ("screen", "left_screen", 0), "211 x 158 mm: state of the train"),
    control("screen_radio", "side_left", (*RADIO, 2.4), ("screen", "radio", 0), "80 x 84 mm"),
    control("screen_monitor_high", "monitors_left", (0, MONITORS["high"][0], 2.4), ("screen", "monitor_high", 0), "300 x 225 mm: cameras, upper monitor"),
    control("screen_monitor_low", "monitors_left", (0, MONITORS["low"][0], 2.4), ("screen", "monitor_low", 0), "260 x 195 mm: cameras of the doors, lower monitor"),
    # Set speed: six round keys on one plate.
    *(on_top(f"button_set_speed{name}", SET_SPEED[0] + x, SET_SPEED[1] - s, ("button", paint, 6.5), note) for name, x, s, paint, note in (
        ("_up", 0, 38, "satin_plastic", f"top key of the set speed; {UNREAD}"), ("_left", 9, 19, "satin_plastic", f"second row; {UNREAD}"), ("_right", -9, 19, "satin_plastic", f"second row; {UNREAD}"),
        ("", 0, 0, "lens_amber_cap", "lit orange key: set speed on"), ("_down", 0, -19, "satin_plastic", UNREAD), ("_off", 0, -38, "satin_plastic", UNREAD),
    )),
    on_top("button_sanding", 105, 1146, ("joystick", "gloss_plastic", 10), "small lever with the sign of a wheel on sand"),
    *(on_top(f"button_doors_{name}", x, s, ("button", paint, 9.5), f"row of five under the left screen, each with a sign of a door: {note}") for name, x, s, paint, note in (
        ("row_1", 299, 1208, "satin_plastic", "black"), ("row_2", 262, 1186, "lens_white", "white, lit"), ("row_3", 226, 1170, "lens_red_cap", "red"), ("row_4", 189, 1156, "lens_white", "white"), ("row_5", 152, 1146, "satin_plastic", "black"),
    )),
    on_top("switch_right_of_tray", -200, 1177, ("handle", "gloss_plastic", 19), f"second knob on the right of the tray; {UNREAD}"),
    on_top("button_pantograph_lower", -470, 1408, ("button", "blue_cap", 15), "blue button with the sign of a pantograph"),
    on_top("button_arrow_left", -520, 1520, ("button", "lens_white", 11), "arrow to the left, beside the button of the doors"),
    on_top("button_arrow_right", -630, 1668, ("button", "lens_white", 11), "arrow to the right, beside the button of the doors"),
    on_top("button_lip_1", 208, 1446, ("button", "satin_plastic", 12), f"near the edge, on the left; {UNREAD}"),
    on_top("button_headlight_flash", 160, 1441, ("button", "satin_plastic", 12), "near the edge, with the signs of two headlights"),
    # Panel on the right.
    control("button_side_white", "side_right", (-42, 204, 3), ("button", "button_white", 13), "lit white button without a sign"),
    control("switch_zlicdu", "side_right", (50, 212, 3), ("knob", "satin_plastic", 17), "I, II, III, IV, marked Z(LI)CDU", "", ("Rotation", PANELS["side_right"].w, 50, -95)),
    control("button_side_blue", "side_right", (146, 200, 3), ("button", "blue_cap", 14), f"lit blue button; {UNREAD}"),
    control("switch_test", "side_right", (-42, 134, 3), ("handle", "gloss_plastic", 19), "marked TEST, with a sign that cannot be read"),
    control("button_side_train", "side_right", (50, 130, 3), ("button", "lens_white", 13), "white button with the sign of a train"),
    control("switch_desk_light", "side_right", (146, 118, 3), ("handle", "gloss_plastic", 19), "signs of a lamp and of a gauge: light of the instruments"),
    control("switch_window_heating", "side_right", (-42, 56, 3), ("knob", "satin_plastic", 17), "0, min, I, with the sign of heating wires", "", ("Rotation", PANELS["side_right"].w, 40, -50)),
    # Panel on the left: the radio, then two columns of buttons.
    Part("handset_radio", on("side_left", -174, 128, 9), "", "Translation", PANELS["side_left"].w, 0, 0.08, note="telephone of the radio, lifted from its cradle; the travel is estimated"),
    *(control(f"button_radio_{k + 1}", "side_left", (RADIO[0] - 53, RADIO[1] + 40 - 11.4 * k, 2), ("softkey", "satin_plastic", 4.6), f"key S{k + 1} of the radio") for k in range(9)),
    *(control(f"button_radio_{k + 10}", "side_left", (RADIO[0] - 30 + 15 * k, RADIO[1] - 62, 2), ("softkey", "satin_plastic", 4.6), f"key S{k + 10} of the radio") for k in range(5)),
    control("button_radio_alarm", "side_left", (RADIO[0] + 42, RADIO[1] + 62, 2), ("button", "lens_amber_cap", 9), "amber button over the radio"),
    *(control(f"button_side_left_{name}", "side_left", (u, v, 3), ("button", paint, 12), note) for name, u, v, paint, note in (
        ("white", 42, 214, "button_white", "lit white button, top of the first column"), ("red_lit", 52, 140, "lens_red_cap", "lit red button with an arrow and the sign of a door"),
        ("black", 102, 216, "satin_plastic", "black button, between both columns"), ("yellow", 158, 214, "lens_yellow", "top of the second column"),
        ("red", 158, 142, "lens_red_cap", "red button under the sign of a door"), ("yellow_low", 158, 72, "lens_yellow", f"bottom of the second column; {UNREAD}"),
    )),
    # Beside the screens.
    control("button_screen_left_black", "screen_left", (130, 214, 0), ("button", "satin_plastic", 9), f"beside the left screen; {UNREAD}"),
    control("button_screen_left_white", "screen_left", (130, 150, 0), ("button", "lens_white", 9), f"beside the left screen; {UNREAD}"),
    control("button_screen_right_red", "screen_right", (-146, 214, 0), ("button", "lens_red_cap", 8), f"beside the right screen; {UNREAD}"),
    control("switch_dmi_brightness", "centre", (262, 128, 4), ("knob", "satin_plastic", 11), "knob on its scale, on the right of the middle screen; its use is estimated"),
    *(control(f"button_dmi_{row}_{k + 1}", "centre", (DMI[0] - 99 + 22 * k, DMI[1] + side * 87, 2), ("softkey", "satin_plastic", 4.6), f"key {k + 1} of the {row} row of the middle screen") for row, side in (("top", 1), ("bottom", -1)) for k in range(10)),
    *(control(f"button_dmi_{row}_{k + 1}", "centre", (DMI[0] + side * 116, DMI[1] + 46 - 17 * k, 2), ("softkey", "satin_plastic", 4.6), f"key {k + 1} of the {row} column of the middle screen") for row, side in (("left", -1), ("right", 1)) for k in range(6)),
    *(control(f"button_monitor_{name}_{k + 1}", "monitors_left", (-72 + 36 * k, v - height / 2 - 24, 17), ("key", "instrument_black", 8), f"key {k + 1} of the {name} monitor: F, return, more, less, light") for name, (v, _, height) in MONITORS.items() for k in range(5)),
    # Plates of three knobs on both corners of the ledge.
    *(control(f"switch_corner_{name}_{k + 1}", f"corner_{name}", (-42 + 42 * k, 40, 12), ("handle", "gloss_plastic", 14), f"knob {k + 1} of the plate on the {name}; {UNREAD}") for name in ("left", "right") for k in range(3)),
    # Cabinet on the right.
    control("button_overhead_red", "monitors_right", (-95, 640, 5), ("button", "red_cap", 22), "large red button under the sign of a crossed pantograph"),
    control("switch_sos_radio", "monitors_right", (-95, 508, 6), ("handle", "gloss_plastic", 19), "on a white square, marked SOS RADIO; read with difficulty"),
    control("switch_overhead_2", "monitors_right", (-95, 388, 6), ("handle", "gloss_plastic", 19), f"on a white square; {UNREAD}"),
    control("switch_overhead_3", "monitors_right", (20, 388, 6), ("handle", "gloss_plastic", 19), f"in the middle of the upper plate; {UNREAD}"),
    control("switch_overhead_4", "monitors_right", (-118, 246, 6), ("handle", "gloss_plastic", 19), f"top left of the lower plate; {UNREAD}"),
    control("button_overhead_microphone", "monitors_right", (-50, 246, 5), ("button", "lens_red_cap", 12), "red button under the sign of a microphone"),
    control("button_overhead_test", "monitors_right", (30, 250, 5), ("button", "lens_white", 13), "white button marked TEST CAB SIGN"),
    control("button_overhead_yellow", "monitors_right", (-66, 184, 5), ("button", "lens_yellow", 12), UNREAD),
    control("button_overhead_red_2", "monitors_right", (4, 178, 5), ("button", "lens_red_cap", 12), UNREAD),
    control("switch_overhead_volume", "monitors_right", (-112, 118, 6), ("handle", "gloss_plastic", 19), "knob under an arc, with the sign of a gauge; its use is estimated"),
    control("switch_overhead_light", "monitors_right", (-40, 110, 6), ("handle", "gloss_plastic", 19), "knob under an arc, with the sign of a lamp"),
    # Pedals.
    Part("pedal_vigilance", (-150, 1330, FLOOR + 196), "", "Rotation", LEFTWARDS, 0, 8, note="left pedal seen from the seat; its use and its angle are estimated"),
    Part("pedal_horn", (80, 1330, FLOOR + 196), "", "Rotation", LEFTWARDS, 0, 8, note="the maker names a pedal of the horn; its place and its angle are estimated"),
]  # fmt: skip

LINKS = {
    "button_sanding": train_control("sanding"), "pedal_vigilance": train_control("vigilance"), "button_overhead_test": "LampTest", "pedal_horn": unused("Horn pedal"), "handset_radio": unused("Radio handset"),
    # Which key does what is a guess from their places: their signs cannot be read.
    "button_set_speed_up": "SetSpeedUp", "button_set_speed_down": "SetSpeedDown", **{f"button_set_speed{name}": unused("Set speed") for name in ("", "_left", "_right", "_off")},
    **{f"button_doors_row_{k}": unused("Doors") for k in range(1, 6)}, **{f"button_radio_{k}": unused("Radio") for k in range(1, 15)}, "button_radio_alarm": unused("Radio alarm"),
    **{f"button_dmi_{row}_{k}": unused("Middle screen") for row, count in (("top", 10), ("bottom", 10), ("left", 6), ("right", 6)) for k in range(1, count + 1)},
    **{f"button_monitor_{name}_{k}": unused(f"{title} monitor") for name, title in (("high", "Upper"), ("low", "Lower")) for k in range(1, 6)},
    **{f"switch_corner_{name}_{k}": unused() for name in ("left", "right") for k in range(1, 4)},
    "switch_right_of_tray": unused(), "button_pantograph_lower": unused("Pantograph"), "button_arrow_left": unused(), "button_arrow_right": unused(),
    "button_lip_1": unused(), "button_headlight_flash": unused("Flash the headlights"), "button_side_white": unused(), "switch_zlicdu": unused(places=4),
    "button_side_blue": unused(), "switch_test": unused("Test"), "button_side_train": unused(), "switch_desk_light": unused("Light of the instruments"), "switch_window_heating": unused("Heated windscreen", 3),
    "button_side_left_white": unused(), "button_side_left_red_lit": unused("Doors"), "button_side_left_black": unused(),
    "button_side_left_yellow": unused(), "button_side_left_red": unused("Doors"), "button_side_left_yellow_low": unused(),
    "button_screen_left_black": unused(), "button_screen_left_white": unused(), "button_screen_right_red": unused(),
    "switch_dmi_brightness": unused("Middle screen", 6), "button_overhead_red": unused("Pantograph"), "switch_sos_radio": unused("SOS radio"),
    "switch_overhead_2": unused(), "switch_overhead_3": unused(), "switch_overhead_4": unused(), "button_overhead_microphone": unused("Microphone"),
    "button_overhead_yellow": unused(), "button_overhead_red_2": unused(), "switch_overhead_volume": unused(), "switch_overhead_light": unused("Overhead light"),
}  # fmt: skip
PARTS = linked(PARTS, LINKS)


def number(value):
    text = f"{value:.4f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def engine(vector):
    x, y, z = vector
    return ", ".join(number(value) for value in (x, z, -y))


def movement(part):
    if part.movement == "None":
        return "None"
    kind = "degrees" if part.movement == "Rotation" else "metres"
    return f"{part.movement}(axis: ({engine(part.axis)}), start_{kind}: {number(part.start)}, end_{kind}: {number(part.end)})"


def place(point):
    return ", ".join(number(value) for value in body_axes(point))


def cab_file():
    names = ", ".join(f'"{name}"' for name in HIDDEN_EXTERIOR_NODES)
    lines = [
        "// Written by assets/cad/z56300/cab_parts.py. Notes and confidence: assets/cad/z56300/REFERENCES.md.",
        "(", "    version: 2,", f"    eye_point: ({place(EYE)}),", f"    desk_edge: ({place((0, 1480, DESK - 30))}),", f"    hidden_exterior_nodes: [{names}],", "    parts: [",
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
