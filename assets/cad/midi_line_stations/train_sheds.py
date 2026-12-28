"""Iron train sheds of Béziers and Narbonne, one gabled span each. Sources and confidence: REFERENCES.md.

`x` 0 in the middle, `b` 0 on the wall of the passenger building that carries one side, `h` 0 on the platform.
"""

from dataclasses import dataclass

import midi_shapes  # noqa: F401  paths and looks
from structure_document import publish
from structure_shapes import APPEARANCES, Structure, arc, beam, box, prism, round_bar, upright

APPEARANCES.update({
    "shed_iron_green": ("#4E8468", 0.0, 0.6),
    "shed_iron_dark": ("#3B4540", 0.0, 0.6),
    "shed_roof_white": ("#C9CCCB", 0.1, 0.6),
    "shed_ceiling": ("#8E8A80", 0.0, 0.85),
    "shed_ceiling_brown": ("#6B584A", 0.0, 0.85),
})  # fmt: skip


@dataclass(frozen=True)
class Shed:
    half_length: float
    bays: int
    ridge_b: float
    edge_b: float
    columns_b: float
    valley: float
    ridge: float
    eave: float
    lantern: tuple  # (from, to) in b, and half its length
    iron: str
    ceiling: str
    arcade: bool  # glazed arches under the eave, or a lattice frieze


BEZIERS = Shed(48.7, 12, 8.5, 19.0, 17.6, 7.5, 11.4, 6.85, (5.9, 11.6, 39.0), "shed_iron_green", "shed_ceiling", False)
NARBONNE = Shed(56.9, 14, 11.2, 22.7, 21.6, 8.5, 13.4, 8.2, (7.4, 15.0, 49.0), "shed_iron_dark", "shed_ceiling_brown", True)


def roof_height(shed, b):
    if b < shed.ridge_b:
        return shed.valley + (shed.ridge - shed.valley) * b / shed.ridge_b
    return shed.ridge - (shed.ridge - shed.eave) * (b - shed.ridge_b) / (shed.edge_b - shed.ridge_b)


def sheet(structure, shed, material, b_range, x_range, lift=0.0, thickness=0.06):
    line = [(b, roof_height(shed, b) + lift) for b in b_range]
    structure.add(material, prism("x", line + [(b, height - thickness) for b, height in reversed(line)], x_range), plain=True)


def roof(structure, shed):
    level, half = structure.level, shed.half_length
    near, far, long = shed.lantern
    lift = 0.38
    ends = ((-half, -long), (long, half))
    for b_range in ((0.0, near), (far, shed.edge_b)):
        sheet(structure, shed, "shed_roof_white", b_range, (-half, half), 0.0, 0.05)
        sheet(structure, shed, shed.ceiling, b_range, (-half + 0.05, half - 0.05), -0.055, 0.03)
    for x_range in ends:
        for b_range in ((near, shed.ridge_b), (shed.ridge_b, far)):
            sheet(structure, shed, "shed_roof_white", b_range, x_range, 0.0, 0.05)
            sheet(structure, shed, shed.ceiling, b_range, x_range, -0.055, 0.03)
    # Raised lantern: two glazed strips and a closed ridge.
    cap = 0.55
    for b_range in ((near, shed.ridge_b - cap), (shed.ridge_b + cap, far)):
        sheet(structure, shed, "rooflight", b_range, (-long, long), lift, 0.03)
    for b_range in ((shed.ridge_b - cap, shed.ridge_b), (shed.ridge_b, shed.ridge_b + cap)):
        sheet(structure, shed, "shed_roof_white", b_range, (-long, long), lift + 0.03, 0.06)
    for b in (near, far):
        height = roof_height(shed, b)
        structure.add(shed.iron, box((-long, long), (b - 0.05, b + 0.05), (height - 0.12, height + lift + 0.02)))
    if level == 0:
        count = round(2 * long / 0.98)
        for index in range(count + 1):
            x = -long + 2 * long * index / count
            for low, high in ((near, shed.ridge_b - cap), (shed.ridge_b + cap, far)):
                structure.add(shed.iron, beam((x, low, roof_height(shed, low) + lift - 0.05), (x, high, roof_height(shed, high) + lift - 0.05), 0.035, 0.06), plain=True)
    if shed.arcade and level < 2:
        # Translucent sheets let through the pitch towards the building.
        count = 24 if level == 0 else 12
        for index in range(count):
            x = -long + 2 * long * (index + 0.5) / count
            sheet(structure, shed, "rooflight", (1.4, near - 0.6), (x - 0.5, x + 0.5), 0.02, 0.09)
    structure.add("zinc", box((-half, half), (shed.edge_b - 0.02, shed.edge_b + 0.16), (shed.eave - 0.2, shed.eave - 0.02)))


def truss(structure, shed, x):
    """Rafters of two chords with their struts, held by tie rods."""
    level, iron = structure.level, shed.iron
    line = lambda b, drop: (x, b, roof_height(shed, b) - drop)
    left, right, top = 0.05, shed.columns_b, shed.ridge_b
    if level == 2:
        for start, end in ((left, top), (top, right)):
            structure.add(iron, beam(line(start, 0.3), line(end, 0.3), 0.14, 0.35))
        return
    for start, end in ((left, top), (top, right)):
        structure.add(iron, beam(line(start, 0.17), line(end, 0.17), 0.2, 0.05), beam(line(start, 0.52), line(end, 0.52), 0.16, 0.05))
        panels = 7 if level == 0 else 0
        for index in range(panels):
            low, high = (start + (end - start) * share / panels for share in (index, index + 1))
            structure.add(iron, beam(line(low, 0.19), line(high, 0.5), 0.05, 0.04), beam(line(low, 0.5), line(high, 0.19), 0.05, 0.04), plain=True)
        if not panels:
            structure.add(iron, beam(line(start, 0.35), line(end, 0.35), 0.03, 0.3), plain=True)
    # Polonceau truss: one strut under the middle of each rafter, and the rods.
    collar = min(shed.valley, shed.eave) + 0.75
    inner = (top * 0.62, top + (right - top) * 0.38)
    feet = []
    for start, meet in ((left, inner[0]), (right, inner[1])):
        middle = (start + top) / 2
        joint = (x, middle + (0.32 if start < top else -0.32), roof_height(shed, middle) - 1.45)
        structure.add(iron, beam(line(middle, 0.5), joint, 0.09, 0.09))
        for ends in ((line(start, 0.5), joint), (joint, (x, meet, collar)), ((x, meet, collar), line(top, 0.6)), (joint, line(top, 0.6))):
            structure.add(iron, round_bar(*ends, 0.028, 6 if level == 0 else 4))
        feet.append((x, meet, collar))
    structure.add(iron, round_bar(*feet, 0.028, 6 if level == 0 else 4))


def bracket(structure, shed, x, b, direction, low, high, reach):
    """Curved bracket from a column to a beam."""
    steps = 6 if structure.level == 0 else 3
    outer = arc((reach, low), reach, 180, 90, steps)
    points = [(x + direction * across, low + (height - low) * (high - low) / reach) for across, height in outer]
    outline = points + [(x + direction * reach, high + 0.12), (x, high + 0.12)]
    structure.add(shed.iron, prism("b", outline, (b - 0.025, b + 0.025)), plain=True)


def column_line(structure, shed, places):
    level, iron, b = structure.level, shed.iron, shed.columns_b
    top = roof_height(shed, b) - 0.55
    for x in places:
        if level == 2:
            structure.add(iron, box((x - 0.12, x + 0.12), (b - 0.12, b + 0.12), (-0.05, top)))
            continue
        profile = [(-0.05, 0.3), (0.35, 0.3), (0.42, 0.2), (0.95, 0.19), (1.0, 0.23), (1.08, 0.23), (1.14, 0.155), (4.1, 0.125), (4.15, 0.17), (4.25, 0.19), (4.32, 0.13), (top, 0.13)]
        structure.add(iron, upright(x, b, profile, 12 if level == 0 else 6), smooth=level == 0)
        for direction in (-1, 1):
            if abs(x + direction) < shed.half_length:
                bracket(structure, shed, x, b, direction, 4.3 if shed.arcade else 4.4, 5.5 if shed.arcade else top - 1.05, 1.5 if shed.arcade else 1.1)
        # Arm under the eave.
        structure.add(iron, beam((x, b, top - 0.7), (x, shed.edge_b - 0.1, shed.eave - 0.2), 0.06, 0.1))
    start, end = places[0], places[-1]
    low = 5.62 if shed.arcade else top - 0.95
    for height, size in ((low, 0.14), (top, 0.16)):
        structure.add(iron, box((start, end), (b - 0.09, b + 0.09), (height - size / 2, height + size / 2)))
    pitch = places[1] - places[0]
    if shed.arcade:
        # Upright glazing bars over the arches, and glass behind them.
        structure.add("glass", box((start, end), (b - 0.012, b + 0.012), (low + 0.07, top - 0.08)), plain=True)
        count = round((end - start) / (0.95 if level == 0 else pitch / 2)) if level < 2 else 0
        for index in range(count + 1 if count else 0):
            x = start + (end - start) * index / count
            structure.add(iron, box((x - 0.03, x + 0.03), (b - 0.05, b + 0.05), (low, top)), plain=True)
    else:
        count = round((end - start) / (0.54 if level == 0 else 2.0)) if level < 2 else 0
        for index in range(count):
            left = start + (end - start) * index / count
            right = start + (end - start) * (index + 1) / count
            for first, second in (((left, low), (right, top)), ((left, top), (right, low))):
                structure.add(iron, beam((first[0], b, first[1]), (second[0], b, second[1]), 0.05, 0.03, (0, 1, 0)), plain=True)
            structure.add(iron, box((left - 0.025, left + 0.025), (b - 0.05, b + 0.05), (low, top)), plain=True)


def end_screen(structure, shed, x, side):
    """Glazed gable above a lattice beam, over the tracks."""
    level, iron = structure.level, shed.iron
    base = 6.05 if shed.arcade else 5.75
    beam_top = base + 0.75
    b0, b1 = 0.1, shed.columns_b
    outline = [(b0, beam_top)] + ([(b0, roof_height(shed, b0) - 0.45)] if roof_height(shed, b0) - 0.45 > beam_top + 0.05 else [])
    outline += [(shed.ridge_b, roof_height(shed, shed.ridge_b) - 0.45)]
    outline += [(b1, roof_height(shed, b1) - 0.45)] if roof_height(shed, b1) - 0.45 > beam_top + 0.05 else []
    outline += [(b1, beam_top)]
    structure.add("glass", prism("x", outline[::-1], (x - 0.012, x + 0.012)), plain=True)
    for height in (base, beam_top):
        structure.add(iron, box((x - 0.09, x + 0.09), (b0, b1), (height - 0.06, height + 0.06)))
    if level < 2:
        count = 30 if level == 0 else 10
        for index in range(count):
            low, high = (b0 + (b1 - b0) * share / count for share in (index, index + 1))
            structure.add(iron, beam((x, low, base), (x, high, beam_top), 0.05, 0.04), plain=True)
            if level == 0:
                structure.add(iron, beam((x, low, beam_top), (x, high, base), 0.05, 0.04), plain=True)
        count = 20 if level == 0 else 8
        for index in range(1, count):
            b = b0 + (b1 - b0) * index / count
            if roof_height(shed, b) - 0.5 > beam_top:
                structure.add(iron, box((x - 0.045, x + 0.045), (b - 0.03, b + 0.03), (beam_top, roof_height(shed, b) - 0.4)), plain=True)
    # Verge along the edge of the roof.
    for start, end in ((0.0, shed.ridge_b), (shed.ridge_b, shed.edge_b)):
        line = [(b, roof_height(shed, b) + 0.05) for b in (start, end)]
        edge = x + side * 0.42
        structure.add("shed_roof_white", prism("x", line + [(b, height - 0.42) for b, height in reversed(line)], sorted((edge, edge - side * 0.05))), plain=True)


def train_shed(name, shed):
    def build(level):
        structure = Structure(name, level)
        inset = 0.45
        places = [-shed.half_length + inset + 2 * (shed.half_length - inset) * index / shed.bays for index in range(shed.bays + 1)]
        roof(structure, shed)
        for x in places if level < 2 else places[::3]:
            truss(structure, shed, x)
        column_line(structure, shed, places)
        for x, side in ((places[0], -1), (places[-1], 1)):
            end_screen(structure, shed, x, side)
        # Purlins, whose ends rest on the rafters, and light rafters between the trusses.
        count = {0: 5, 1: 2, 2: 0}[level]
        for start, end in ((0.2, shed.ridge_b), (shed.ridge_b, shed.columns_b)):
            for index in range(count):
                b = start + (end - start) * (index + 0.5) / count
                height = roof_height(shed, b) - 0.12
                structure.add(shed.iron, box((places[0], places[-1]), (b - 0.045, b + 0.045), (height - 0.16, height)), plain=True)
        structure.add(shed.iron, box((places[0], places[-1]), (0.0, 0.12), (shed.valley - 0.62, shed.valley - 0.4)))
        if level == 0:
            for first, second in zip(places, places[1:]):
                for share in (1 / 3, 2 / 3):
                    x = first + (second - first) * share
                    for start, end in ((0.1, shed.ridge_b), (shed.ridge_b, shed.columns_b)):
                        structure.add(shed.iron, beam((x, start, roof_height(shed, start) - 0.13), (x, end, roof_height(shed, end) - 0.13), 0.07, 0.12), plain=True)
        return structure

    return build


MODELS = {"beziers_train_shed": train_shed("beziers_train_shed", BEZIERS), "narbonne_train_shed": train_shed("narbonne_train_shed", NARBONNE)}

if __name__ == "__main__":
    publish(MODELS)
