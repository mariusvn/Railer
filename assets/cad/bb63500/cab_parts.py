"""Moving, clickable and lit parts of the cab: where they are and how they move.

python assets/cad/bb63500/cab_parts.py CAB.ron

Writes `cab.ron` beside the model and prints the table of REFERENCES.md. The engine reads the file with
crates/railer-game/src/cab/cab_file.rs. Its axes are x to the left, y upwards, z to the front.
"""

import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from assets.cad.bb63500.cab_frame import *  # noqa: E402, F403
from assets.cad.bb63500.cab_frame import AMMETER, BUTTONS, DESK_HALF, EYE, FRONT_WALL, GAUGES, HUB, LEVERS, PANELS, RADIO_PLACES, REAR_EYE, REAR_WALL, RECORDER_CLOCK, RECORDER_DIAL, SWITCH_STEP, SWITCHES, TABLE_EDGE, VALVE, VALVE_TOP  # noqa: E402
from assets.cad.bb63500.cab_prints import DIALS  # noqa: E402
from assets.cad.shared.desk_links import linked, train_control, train_value, unused  # noqa: E402

# The cab model has everything that shows from the seats, except the wipers.
HIDDEN_EXTERIOR_NODES = ("cab",)


@dataclass(frozen=True)
class Part:
    node: str
    # In the axes of the locomotive, millimetres.
    origin: tuple
    # Empty for a part that the engine has no value for: it is in the model, and does not move.
    represents: str
    movement: str = "None"
    axis: tuple = ()
    start: float = 0
    end: float = 0
    value_range: tuple = ()
    note: str = ""


def on(panel, u, v, w=0):
    return PANELS[panel].place(u, v, w)


def needle(node, represents, name, dial, lift, end, note):
    u, v, _ = GAUGES[name]
    scale = DIALS[dial]
    # Counter-clockwise is positive around an axis that points to the driver.
    return Part(node, on("dials", u, v, lift), represents, "Rotation", PANELS["dials"].w, 0, -scale.sweep * end / scale.end_value, (0, end), note)


def lamp(node, represents, u, v, note):
    return Part(node, on("table", u, v, 9), represents, note=note)


LEFTWARDS, UPWARDS, REARWARDS = (1, 0, 0), (0, 0, 1), (0, 1, 0)
inwards = lambda panel: tuple(-value for value in PANELS[panel].w)
PARTS = [
    Part("lever_brake", (*VALVE, VALVE_TOP), "BrakeLever", "Rotation", UPWARDS, 62, -48, note="handle of the H7A valve; angles estimated"),
    Part("button_emergency_brake", on("table", *BUTTONS["emergency"], 8), "EmergencyBrake", "Translation", inwards("table"), 0, 0.008, note="not on the photos: a red button added for the game"),
    Part("button_horn", (420, 3330, 3590), "Horn", "Translation", (0, 0, -1), 0, 0.045, note="pulled by a cord under the ceiling, as on the photos; the grip is estimated"),
    Part("switch_wipers", (900, FRONT_WALL + 62, 3590), "Wipers", "Rotation", REARWARDS, 0, 200, note="yellow hand wheel over the left pane, read on the photo"),
    needle("needle_main_reservoir", "MainReservoirPressure", "main", "bar_10", 9.5, 10, "red needle of the large gauge"),
    needle("needle_brake_pipe", "BrakePipePressure", "main", "bar_10", 11.5, 10, "white needle of the large gauge"),
    needle("needle_equalising_reservoir", "EqualisingReservoirPressure", "equalising", "bar_10", 9.5, 10, "small gauge on the left: what it shows is estimated"),
    needle("needle_brake_cylinder", "BrakeCylinderPressure", "cylinder", "bar_6", 9.5, 6, "small gauge on the right of the large one"),
    Part("needle_engine_speed", on("dials", *GAUGES["engine"][:2], 9.5), "", "Rotation", PANELS["dials"].w, 0, -270, (0, 2000), "speed of the diesel engine"),
    Part("needle_charge", on("dials", *GAUGES["charge"][:2], 9.5), "", "Rotation", PANELS["dials"].w, 0, -260, (0, 10), "charge of the battery"),
    Part("needle_traction", on("dials", AMMETER[0], AMMETER[1] - 62, 10.5), "Effort", "Rotation", PANELS["dials"].w, 0, -64, (0, 167), "ammeter of the traction motors: shows the effort until the engine has a current"),
    Part("needle_speed", on("recorder", *RECORDER_DIAL, 4), "Speed", "Rotation", PANELS["recorder"].w, 0, -256, (0, 150), "speed recorder on the front wall"),
    lamp("lamp_wheel_slide", "WheelSlideLamp", -182, 58, "slipping wheels, left post"),
    lamp("lamp_wheel_slide_right", "WheelSlideLamp", 182, 58, "slipping wheels, right post"),
    lamp("lamp_signal", "ClosedSignalLamp", -182, 108, "signal repetition: its place is estimated"),
    lamp("lamp_emergency_brake", "EmergencyBrakeLamp", -128, 108, "its place is estimated"),
    # A lamp needs a finish that gives light (EMISSIVE) once it is in cab.ron, not before: it would never go out.
    lamp("lamp_diesel_fault", "", 182, 108, "fault of the diesel engine, right post; its place is estimated"),
    Part("switch_fan", on("dials", 404, 58, 7), "", "Rotation", PANELS["dials"].w, 0, -90, note="fan of the cab; its label is estimated"),
    Part("switch_lighting", on("dials", 404, -50, 7), "", "Rotation", PANELS["dials"].w, 0, 90, note="lighting; its label is estimated"),
    Part("button_desk_lamp", on("dials", -360, 66, 7), "", "Translation", inwards("dials"), 0, 0.004, note="beside the lamp of the desk, in the upper left corner"),
    Part("switch_recorder", on("recorder", 0, -84, 6), "", "Rotation", PANELS["recorder"].w, 0, -90, note="lock of the lid of the speed recorder"),
    Part("needle_clock_hours", on("recorder", *RECORDER_CLOCK, 2.6), "", "Rotation", PANELS["recorder"].w, 0, -360, (0, 12), "clock in the speed recorder"),
    Part("needle_clock_minutes", on("recorder", *RECORDER_CLOCK, 3.2), "", "Rotation", PANELS["recorder"].w, 0, -360, (0, 60), "clock in the speed recorder; it has no hand for the seconds"),
    *(Part(node, place, "", *(("Translation", (0, -1, 0), 0, 0.003) if node.startswith("button") else ("Rotation", REARWARDS, 0, -270)), note="front of the radio; what it does is estimated") for node, place in RADIO_PLACES.items()),
]
for side, name in ((1, "left"), (-1, "right")):
    post = "first" if side > 0 else "second"
    PARTS += [
        Part(f"lever_power_{name}", (side * HUB[0], *LEVERS), "PowerLever", "Rotation", LEFTWARDS, 38, -88, note=f"outer lever of the {post} post: braking forwards, traction backwards; angles estimated"),
        Part(f"lever_reverser_{name}", (side * HUB[0], *LEVERS), "Reverser", "Rotation", LEFTWARDS, -24, 24, note=f"inner lever of the {post} post"),
        Part(f"button_acknowledge_{name}", on("table", side * BUTTONS["vigilance"][0], BUTTONS["vigilance"][1], 8), "Acknowledge", "Translation", inwards("table"), 0, 0.005, note="vigilance button, in its guard"),
        Part(f"switch_headlights_{name}", on("table", *SWITCHES[name], 14), "Headlights", "Rotation", PANELS["table"].u, 50, 0, note="first of the row"),
        *(Part(f"button_{button}_{name}", on("table", side * BUTTONS[place][0], BUTTONS[place][1], 6), "", "Translation", inwards("table"), 0, 0.004, note=note) for button, place, note in (("fuel_pump", "pump", "fuel pump"), ("start", "start", "starts the diesel engine"), ("stop", "stop", "stops the diesel engine"), ("shunt", "shunt", "weakening of the field"))),
        lamp(f"lamp_shunt_{name}", "", side * -236, 58, "field weakened; its place is estimated"),
        Part(f"switch_tail_lights_{name}", on("table", SWITCHES[name][0] + SWITCH_STEP, SWITCHES[name][1], 14), "", "Rotation", PANELS["table"].u, 50, 0, note="second of the row; its label is estimated"),
        Part(f"switch_desk_light_{name}", on("table", SWITCHES[name][0] + 2 * SWITCH_STEP, SWITCHES[name][1], 14), "", "Rotation", PANELS["table"].u, 50, 0, note="third of the row; its label is estimated"),
        Part(f"switch_general_{name}", (side * (DESK_HALF + 34), LEVERS[0] + 6, LEVERS[1] - 190), "", "Rotation", LEFTWARDS, 0, side * 90, note="general switch, turned with a key on its square end"),
        Part(f"switch_cab_light_{name}", on("table", SWITCHES[name][0] + 3 * SWITCH_STEP, SWITCHES[name][1], 14), "CabLight", "Rotation", PANELS["table"].u, 50, 0, note="last of the row"),
    ]

LINKS = {
    "needle_engine_speed": train_value("engine_speed_rpm"), "needle_charge": train_value("battery_charge_amperes"),
    # The scale is printed in hundreds of amperes.
    "needle_traction": (train_value("traction_current_amperes"), {"value_range": (0, 1500), "note": "ammeter of the traction motors"}),
    "needle_clock_hours": "ClockHours", "needle_clock_minutes": "ClockMinutes",
    "switch_fan": unused("Cab fan"), "switch_lighting": unused("Lighting"), "button_desk_lamp": unused("Desk lamp"), "switch_recorder": unused("Lid of the speed recorder"),
    **{f"button_radio_{k}": unused("Radio") for k in (1, 2, 3)}, **{f"knob_radio_{k}": unused("Radio", 6) for k in (1, 2, 3)},
    **{f"{node}_{name}": link for name in ("left", "right") for node, link in {
        "button_fuel_pump": train_control("fuel_pump"), "button_start": train_control("engine_start"), "button_stop": train_control("engine_stop"), "lamp_shunt": train_value("field_weakened"),
        # It works by itself in the game.
        "button_shunt": unused("Field weakening"), "switch_tail_lights": unused("Tail lights"), "switch_desk_light": unused("Desk light"), "switch_general": unused("General switch"),
    }.items()},
}  # fmt: skip
PARTS = linked(PARTS, LINKS)


def number(value):
    text = f"{value:.4f}".rstrip("0").rstrip(".")
    return "0" if text == "-0" else text


def engine(vector):
    x, y, z = vector
    return ", ".join(number(value) for value in (x, z, -y))


def movement(part):
    if part.movement == "None":
        return "None"
    kind = "degrees" if part.movement == "Rotation" else "metres"
    return f"{part.movement}(axis: ({engine(part.axis)}), start_{kind}: {number(part.start)}, end_{kind}: {number(part.end)})"


def metres(point):
    return engine([value / 1000 for value in point])


def cab_file():
    names = ", ".join(f'"{name}"' for name in HIDDEN_EXTERIOR_NODES)
    lines = [
        "// Written by assets/cad/bb63500/cab_parts.py. Notes and confidence: assets/cad/bb63500/REFERENCES.md.",
        "(", "    version: 2,", f"    eye_point: ({metres(EYE)}),", f"    desk_edge: ({metres((EYE[0], FRONT_WALL + 20, 2840))}),", f"    hidden_exterior_nodes: [{names}],", "    parts: [",
    ]  # fmt: skip
    for part in PARTS:
        if not part.represents:
            continue
        values = f", value_range: ({part.value_range[0]:g}, {part.value_range[1]:g})" if part.value_range else ""
        lines.append(f'        (node: "{part.node}", movement: {movement(part)}, represents: {part.represents}{values}),')
    # Second post, towards the small hood: the cab itself does not turn.
    lines += ["    ],", f"    rear_post: (eye_point: ({metres(REAR_EYE)}), desk_edge: ({metres((REAR_EYE[0], REAR_WALL - 20, 2840))})),", ")", ""]
    return "\n".join(lines)


def table():
    lines = ["| Node | Stands for | Movement | Values | Notes |", "|---|---|---|---|---|"]
    for part in PARTS:
        values = "{:g} to {:g}".format(*part.value_range) if part.value_range else ""
        lines.append(f"| `{part.node}` | {part.represents or '-'} | {movement(part)} | {values} | {part.note} |")
    return "\n".join(lines)


if __name__ == "__main__":
    Path(sys.argv[1]).write_text(cab_file(), encoding="utf-8", newline="\n")
    print(table())
