"""Moving, clickable and lit parts of the cab: where they are and how they move.

python assets/cad/z27500/cab_parts.py [CAB.ron]

Writes `cab.ron` beside the model and prints the table of REFERENCES.md. The engine reads the file
with crates/railer-game/src/cab/cab_file.rs. Its axes are x to the left, y upwards, z to the front.
"""

import sys
from dataclasses import dataclass
from pathlib import Path

try:
    from .cab_dials import COLUMNS, DIALS, MOVING_ISOLATING_SWITCHES, NAMED_BREAKER_ROW, NAMED_BREAKERS, ROWS, breaker_places, isolating_switch_places
    from .cab_frame import EYE, KVB, KVB_BUTTON_ROW, KVB_BUTTONS, KVB_CAP_TOP, KVB_LAMPS, KVB_SIGNAL, PANELS, world
except ImportError:  # run by a plain Python, outside the package
    from cab_dials import COLUMNS, DIALS, MOVING_ISOLATING_SWITCHES, NAMED_BREAKER_ROW, NAMED_BREAKERS, ROWS, breaker_places, isolating_switch_places
    from cab_frame import EYE, KVB, KVB_BUTTON_ROW, KVB_BUTTONS, KVB_CAP_TOP, KVB_LAMPS, KVB_SIGNAL, PANELS, world

OUTPUT = Path(__file__).resolve().parents[3] / "content-packs/vehicles/z27500/cab.ron"
# The cab model has everything that shows from the seat, except the wiper.
HIDDEN_EXTERIOR_NODES = ("car_m1",)
# Middle of the edge of the desk, a little below its top: what is below gets little light from the windows.
DESK_EDGE = (0, 376, -40)
MEASURED, ESTIMATED = "measured", "estimated"


@dataclass(frozen=True)
class Part:
    node: str
    # In the desk frame, millimetres.
    origin: tuple
    # None for a part that the engine does not know yet.
    represents: str | None
    movement: str = "None"
    axis: tuple = ()
    start: float = 0
    end: float = 0
    value_range: tuple = ()
    place: str = MEASURED
    note: str = ""
    # Node that carries it along.
    parent: str = ""


def engine(vector):
    x, y, z = vector
    return x, z, -y


def number(value):
    text = f"{value:.4f}".rstrip("0").rstrip(".")
    return "0" if text == "-0" else text


def on(panel, u, v, w=0):
    return PANELS[panel].place(u, v, w)


def button(node, represents, panel, u, v, travel=0.004, w=0, note="pressed in", place=MEASURED):
    inwards = tuple(-value for value in PANELS[panel].w)
    return Part(node, on(panel, u, v, w), represents, "Translation", inwards, 0, travel, place=place, note=note)


def needle(node, represents, dial, panel, u, v, w):
    scale = DIALS[dial]
    # Counter-clockwise is positive around an axis that points to the driver.
    return Part(
        node, on(panel, u, v, w), represents, "Rotation", PANELS[panel].w, 0, -scale.sweep, (0, scale.end_value),
        note=f"0 at {scale.zero_angle:g} degrees clockwise from the top, then {scale.sweep:g} degrees clockwise",
    )  # fmt: skip


def bar(node, represents, u, values):
    return Part(
        node, on("right", u, 56, -8), represents, "Translation", PANELS["right"].v, 0, 0.08, values,
        note="ribbon that rises from behind the panel, 80 mm",
    )  # fmt: skip


def breakers():
    for x, y, row, index in breaker_places():
        if row == NAMED_BREAKER_ROW and index < len(NAMED_BREAKERS):
            name = f"breaker_{NAMED_BREAKERS[index][0]}"
            yield Part(
                name, on("breakers", x, y, 2), f'Control("{name}")', "Translation", PANELS["breakers"].w, 0.006, 0,
                place=ESTIMATED, note="round breaker, out when open; which one is where and the 6 mm travel are estimated",
            )  # fmt: skip


def isolating_switches():
    """Knob modelled with its mark upwards: N is to the left, IS to the right."""
    for x, y, row, index in isolating_switch_places():
        name = MOVING_ISOLATING_SWITCHES.get((row, index))
        if name:
            # The automatic sanding is on at position 1, which is the mark N.
            start, end = (-52, 52) if name == "sanding_automatic" else (52, -52)
            yield Part(f"switch_{name}", on("cabinet", x, y, 1.5), f'Control("{name}")', "Rotation", PANELS["cabinet"].w, start, end, note="sealed knob, between N and IS")


def lever_switch(node, name, u, v, note):
    """Lever of the lever box, down at rest and up while held."""
    return Part(node, on("outer_left", u, v, 12), f'Control("{name}")', "Rotation", PANELS["outer_left"].u, 26, -26, place=ESTIMATED, note=note)


def indicator(node, represents, column, row, place=ESTIMATED):
    return Part(node, on("centre", 128 + COLUMNS[column], 45 + ROWS[row], 7.6), represents, place=place, note="on the indicator box; which square is a guess")


def kvb(node, represents, x, y, lift, note, parent=""):
    """Lamp of the KVB panel."""
    return Part(node, on("centre", KVB[0] + x, KVB[1] + y, lift), represents, note=note, parent=parent)


LEFTWARDS = (1, 0, 0)
UPWARDS = (0, 0, 1)
PARTS = [
    Part("lever_power", (-206, 244, 20), "PowerLever", "Rotation", LEFTWARDS, -28, 28, note="continuous, zero notch in the middle; traction forwards as on the sticker; angles estimated"),
    Part("lever_brake", (419, 225, -90), "BrakeLever", "Rotation", (0.925, 0.373, 0), 20, -20, note="release, running, apply, emergency from the front to the rear, 13.3 degrees apart; angles estimated"),
    Part("lever_reverser", (-197, 90, 8), "Reverser", "Rotation", LEFTWARDS, -18, 18, note="reverse, neutral, forward; angles estimated"),
    Part("button_emergency_brake", (527, 312, 0), 'Control("emergency_button")', "Translation", (0, 0, -1), 0, 0.01, note="emergency button BP(URG), pushed down"),
    Part("button_horn", (-310, 140, 14), "Horn", "Rotation", LEFTWARDS, -14, 14, note="joystick: low towards the driver, high forwards; directions estimated"),
    button("button_doors_left", "LeftDoors", "outer_left", -103, -4),
    button("button_doors_right", "RightDoors", "outer_right", 98, 213),
    button("button_acknowledge", "Acknowledge", "desk", 313, -261, 0.005),
    Part("switch_pantograph", (-424.4, 253.1, 6), "Pantograph", "Rotation", UPWARDS, 0, 31, note="knob, from O to N; positions measured on the plate"),
    Part("switch_line_breaker", on("outer_left", -38, -76, 12), "LineBreaker", "Rotation", PANELS["outer_left"].u, 26, -26, place=ESTIMATED, note="third switch of the lever box, down is off; which switch is a guess"),
    Part("switch_headlights", on("rest_front", 96, 15, 1), "Headlights", "Rotation", PANELS["rest_front"].v, -7, 7, note="rocker, O to the left, I to the right"),
    Part("switch_wipers", on("outer_left", -153, -96, 2), "Wipers", "Rotation", PANELS["outer_left"].w, 42, -42, note="knob: 0, I and II"),
    Part("switch_cab_light", on("rest_front", -104, 15, 1), "CabLight", "Rotation", PANELS["rest_front"].v, -7, 7, note="rocker, as the headlights"),
    needle("needle_speed", "Speed", "speed", "centre", -36, 46, 9),
    needle("needle_set_speed", "SetSpeed", "set_speed", "right", -111, -15, 8),
    needle("needle_main_reservoir", "MainReservoirPressure", "main_reservoir", "left", 48, 200, 9),
    needle("needle_brake_pipe", "BrakePipePressure", "brake_pipe", "left", 122, 56, 10),
    needle("needle_equalising_reservoir", "EqualisingReservoirPressure", "brake_pipe", "left", 122, 56, 8),
    needle("needle_brake_cylinder", "BrakeCylinderPressure", "brake_cylinder", "left", 118, -83, 9),
    bar("bar_line_voltage", "LineVoltage", -125, (0, 2000)),
    bar("bar_effort", "Effort", -103, (-120, 120)),
    Part("lamp_doors", on("outer_left", -33, 184, 6), "DoorsLamp", note="red lamp LS(FP)"),
    indicator("lamp_line_breaker", "LineBreakerLamp", 0, 0),
    indicator("lamp_emergency_brake", "EmergencyBrakeLamp", 1, 1),
    indicator("lamp_wheel_slide", "WheelSlideLamp", 2, 1),
    Part("screen_information", on("outer_right", 53, 26, 9.4), "InformationScreen", note="228 x 174 mm"),
    Part("screen_kvb", on("centre", -31, -58, 6.6), "KvbScreen", note="79 x 17 mm, over both windows of the KVB panel"),
    kvb("lamp_signal", "ClosedSignalLamp", *KVB_SIGNAL, 9, "round lamp LS(SF) of the KVB panel, under its hood: signal to acknowledge"),
    kvb("lamp_kvb_speed", "KvbSpeedLamp", *KVB_LAMPS["speed"], 6.1, "lamp V: too fast"),
    kvb("lamp_kvb_brake", "KvbBrakeLamp", *KVB_LAMPS["brake"], 6.1, "lamp of the brake symbol: emergency braking"),
    kvb("lamp_kvb_ground", "KvbGroundLamp", *KVB_LAMPS["ground"], 6.1, "PANNE SOL: failure on the track"),
    kvb("lamp_kvb_train", "KvbTrainLamp", *KVB_LAMPS["train"], 6.1, "PANNE ENGIN: failure on the train"),
    button("button_kvb_pass", "PassClosedSignal", "centre", KVB[0] + KVB_BUTTONS["FC"], KVB[1] + KVB_BUTTON_ROW, 0.0025, KVB_CAP_TOP, "chequered button BP(FC), pressed in; the travel is estimated"),
    kvb("lamp_kvb_pass", "KvbPassLamp", KVB_BUTTONS["FC"], KVB_BUTTON_ROW, KVB_CAP_TOP, "face of this button, white and red; it moves with it", "button_kvb_pass"),
    indicator("lamp_line_breaker_order", 'Value("line_breaker_order")', 1, 0),
    indicator("lamp_traction_off", 'Value("traction_cut")', 2, 0),
    indicator("lamp_brake_released", 'Value("brake_released")', 3, 5),
    indicator("lamp_brake_applied", 'Value("brake_applied")', 4, 5),
    button("button_brake_test_hold", 'Control("brake_test_hold")', "left", -39, -96, note="BP(FIEF), pressed in; the travel is estimated"),
    button("button_sanding", 'Control("sanding")', "desk", -424, -398, 0.002, note="BP-SA, pressed in; the travel is estimated"),
    Part(
        "switch_prepare", on("outer_left", 70, -82), 'Control("prepare")', "Rotation", PANELS["outer_left"].w, 0, -45,
        note="key switch under BATTERIE, turns clockwise while held; the angle is estimated",
    ),  # fmt: skip
    lever_switch("switch_line_breaker_close", "line_breaker_close", -9, -140, "lever under ENCL DJ, our name, in the place of a blank plate"),
    *breakers(),
    *isolating_switches(),
]


def movement(part):
    if part.movement == "None":
        return "None"
    axis = ", ".join(number(value) for value in engine(part.axis))
    unit = "degrees" if part.movement == "Rotation" else "metres"
    return f"{part.movement}(axis: ({axis}), start_{unit}: {number(part.start)}, end_{unit}: {number(part.end)})"


def place(point):
    return ", ".join(number(value / 1000) for value in engine(world(point)))


def cab_file():
    names = ", ".join(f'"{name}"' for name in HIDDEN_EXTERIOR_NODES)
    lines = [
        "// Written by assets/cad/z27500/cab_parts.py. Notes and confidence: assets/cad/z27500/REFERENCES.md.",
        "(",
        "    version: 2,",
        f"    eye_point: ({place(EYE)}),",
        f"    desk_edge: ({place(DESK_EDGE)}),",
        f"    hidden_exterior_nodes: [{names}],",
        "    parts: [",
    ]
    for part in PARTS:
        if part.represents:
            values = f", value_range: ({part.value_range[0]:g}, {part.value_range[1]:g})" if part.value_range else ""
            lines.append(f'        (node: "{part.node}", movement: {movement(part)}, represents: {part.represents}{values}),')
    return "\n".join([*lines, "    ],", ")", ""])


def table():
    lines = ["| Node | Stands for | Movement | Values | Place | Notes |", "|---|---|---|---|---|---|"]
    for part in PARTS:
        values = "{:g} to {:g}".format(*part.value_range) if part.value_range else ""
        lines.append(f"| `{part.node}` | {part.represents or 'nothing yet'} | {movement(part)} | {values} | {part.place} | {part.note} |")
    return "\n".join(lines)


if __name__ == "__main__":
    output = Path(sys.argv[1]) if len(sys.argv) > 1 else OUTPUT
    output.write_text(cab_file(), encoding="utf-8", newline="\n")
    print(table())
