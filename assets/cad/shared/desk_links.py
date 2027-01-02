"""What the parts of a desk stand for in the game, apart from where they are and how they move. Read by the cab_parts.py of each vehicle.

A name for `train_control` must be declared by the train, or its cab is refused: see crates/railer-train-parts/src/simple/rules.rs.
"""

from dataclasses import replace


def train_control(name):
    return f'Control("{name}")'


def train_control_at(name, place):
    """A switch of its own for one place of a control: on when the control is there, and back to its first place when clicked again."""
    return f'ControlAt(name: "{name}", place: {place})'


def train_value(name):
    return f'Value("{name}")'


def unused(title="", places=2):
    """Moves and clicks, and changes nothing. Its title says what it is for, and the game adds that it does nothing. No title when nobody
    knows: what it looks like is not one."""
    fields = [*([f'title: "{title}"'] if title else []), *([f"places: {places}"] if places != 2 else [])]
    return f"Unused({', '.join(fields)})"


# Wheels of the data of the train, on the panel of the speed control of the locomotives.
DATA_PANEL = {
    "kvb_wheel_v1": train_control("train_data_speed_1"), "kvb_wheel_v2": train_control("train_data_speed_2"), "kvb_wheel_l": train_control("train_data_length"),
    **{f"kvb_wheel_d{digit}": train_control(f"train_data_deceleration_{digit}") for digit in (1, 2, 3)}, "switch_kvb_class": train_control("train_data_class"),
}  # fmt: skip


def linked(parts, links, still=()):
    """The parts with what they stand for. `links`: node -> what it stands for, or (that, {fields to change}). `still`: nodes that could move, and
    that the game has no value for. Nothing else may be left out: a control that does not answer looks broken."""
    nodes, result = {part.node for part in parts}, []
    assert links.keys() | set(still) <= nodes, f"no such parts: {sorted((links.keys() | set(still)) - nodes)}"
    for part in parts:
        if part.node in links:
            stands_for, changes = links[part.node] if isinstance(links[part.node], tuple) else (links[part.node], {})
            # Only a gauge has values at both ends of its movement.
            is_gauge = stands_for.startswith(("Value", "Clock", "BrakeCylinder", "Speed"))
            part = replace(part, represents=stands_for, **({} if is_gauge else {"value_range": ()}) | changes)
        elif part.represents in ("", "-"):
            assert part.movement == "None" or part.node in still, f"{part.node} moves, and stands for nothing"
            part = replace(part, represents="")
        result.append(part)
    return result
