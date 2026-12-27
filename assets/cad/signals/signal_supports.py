"""What carries the targets: mast, low base, post of the signs, and the parts of a gantry."""

from signal_shapes import bolt, box, ladder, lettering, prism, rounded_rectangle
from structure_shapes import Structure, pipe, round_bar

# Platform of the mast above the ground, which is 0.4 m below the rails: the yellow lamp comes 3.67 m above them.
MAST_TOP = 3.65
MAST_FRONT = 0.222
MAST_HEAD = (0, 0.2, MAST_TOP)
DWARF_TOP = 0.32
DWARF_FRONT = 0.09
SIGN_POST_FRONT = 0.055
POST_TOP = 8.5
BEAM_LENGTH, BEAM_DEPTH, BEAM_HALF = 3.0, 0.7, 0.42
BEAM_FRONT = BEAM_HALF + 0.09
HANGER_FLOOR = -1.5
HANGER_HEAD = (0, 0.6, HANGER_FLOOR)
HANGER_PLATES = (-0.65, 0.86)


def channel(web_at, facing, half_width, flange, thickness):
    """Outline (x, b) of a U-shaped steel section whose web is the plane b = `web_at`."""
    tip, inside = web_at - facing * flange, web_at - facing * thickness
    return [(-half_width, web_at), (half_width, web_at), (half_width, tip), (half_width - thickness, tip),
            (half_width - thickness, inside), (thickness - half_width, inside), (thickness - half_width, tip), (-half_width, tip)]  # fmt: skip


def battened_column(structure, material, half_width, half_depth, low, high, pitch, level):
    """Two channels, web outwards on the front and the rear, joined on both sides by welded plates."""
    if level == 2:
        structure.add(material, box((-half_width, half_width), (-half_depth, half_depth), (low, high)))
        return
    flange = min(0.08, half_depth * 0.4)
    for facing in (1, -1):
        structure.add(material, prism("h", channel(facing * half_depth, facing, half_width, flange, 0.01), (low, high)), plain=True)
    count = max(1, round((high - low) / pitch))
    for index in range(count + 1):
        middle = low + (high - low) * index / count
        ends = (max(low, middle - 0.08), min(high, middle + 0.08))
        for side in (-1, 1):
            structure.add(material, box(sorted((side * half_width, side * (half_width + 0.008))), (0.012 - half_depth, half_depth - 0.012), ends))


def concrete_block(structure, half_x, half_b, top, depth=0.8):
    structure.add("concrete", box((-half_x, half_x), (-half_b, half_b), (-depth, top)))


def base_plate(structure, half_x, half_b, top, level):
    structure.add("signal_mast", box((-half_x, half_x), (-half_b, half_b), (top, top + 0.02)))
    if level == 0:
        for x in (-half_x + 0.05, half_x - 0.05):
            for b in (-half_b + 0.06, half_b - 0.06):
                structure.add("galvanised_steel", bolt((x, b, top + 0.02), (0, 0, 1), 0.024, 0.02), bolt((x, b, top + 0.02), (0, 0, 1), 0.012, 0.05))


def mast(level):
    structure = Structure("mast", level)
    material, half_width, half_depth = "signal_mast", 0.11, MAST_FRONT
    concrete_block(structure, 0.42, 0.5, 0.05)
    battened_column(structure, material, half_width, half_depth, 0.07, MAST_TOP - 0.06, 0.56, level)
    left, right, rear, front = -0.68, 0.56, -0.78, 0.52
    structure.add("signal_platform", box((left, right), (rear, front), (MAST_TOP - 0.008, MAST_TOP)))
    if level == 2:
        structure.add(material, box((left, right), (rear, front), (MAST_TOP - 0.06, MAST_TOP - 0.01)), box((-0.45, -0.15), (-1.2, -1.17), (0, MAST_TOP)))
        return structure
    base_plate(structure, 0.26, 0.36, 0.05, level)
    # Edge of the platform, and the brackets that spread from the mast.
    for x, b in (((left, right), (front - 0.008, front)), ((left, right), (rear, rear + 0.008)), ((left, left + 0.008), (rear, front)), ((right - 0.008, right), (rear, front))):
        structure.add(material, box(x, b, (MAST_TOP - 0.07, MAST_TOP - 0.008)))
    for b in (-half_depth + 0.012, half_depth - 0.012):
        for side, reach in ((-1, -left), (1, right)):
            wing = [(side * half_width, MAST_TOP - 0.36), (side * reach, MAST_TOP - 0.07), (side * reach, MAST_TOP - 0.01), (side * half_width, MAST_TOP - 0.01)]
            structure.add(material, prism("b", wing, (b - 0.005, b + 0.005)))
    for x in (-half_width + 0.012, half_width - 0.012):
        structure.add(material, prism("x", [(-half_depth, MAST_TOP - 0.36), (rear, MAST_TOP - 0.07), (rear, MAST_TOP - 0.01), (-half_depth, MAST_TOP - 0.01)], (x - 0.005, x + 0.005)))
        structure.add(material, prism("x", [(half_depth, MAST_TOP - 0.2), (front, MAST_TOP - 0.07), (front, MAST_TOP - 0.01), (half_depth, MAST_TOP - 0.01)], (x - 0.005, x + 0.005)))
    ladder(structure, material, (-0.36, rear - 0.6, 0.0), (-0.36, rear - 0.015, MAST_TOP + 0.02), 0.19, level)
    guard = lambda points: [(x, b, MAST_TOP + h) for x, b, h in points]
    sides = 8 if level == 0 else 4
    hoops = [guard([(left + 0.03, 0.02, 0), (left + 0.03, 0.02, 0.92), (left + 0.03, rear + 0.05, 0.92), (left + 0.03, rear + 0.03, 0)]),
             guard([(right - 0.03, 0.02, 0), (right - 0.03, 0.02, 0.92), (right - 0.03, rear + 0.03, 0.92), (-0.12, rear + 0.03, 0.92), (-0.12, rear + 0.03, 0)])]  # fmt: skip
    structure.add(material, *(pipe(points, 0.019, sides) for points in hoops), round_bar(*guard([(right - 0.03, rear + 0.03, 0), (right - 0.03, rear + 0.03, 0.92)]), 0.019, sides))
    structure.add(material, round_bar(*guard([(left + 0.03, 0.02, 0.48), (left + 0.03, rear + 0.04, 0.48)]), 0.012, sides),
                  round_bar(*guard([(right - 0.03, 0.02, 0.48), (right - 0.03, rear + 0.03, 0.48)]), 0.012, sides),
                  round_bar(*guard([(right - 0.03, rear + 0.03, 0.48), (-0.12, rear + 0.03, 0.48)]), 0.012, sides))  # fmt: skip
    # Junction box on the side away from the track, with its cables from the ground.
    structure.add("signal_box", box((0.12, 0.32), (-0.2, 0.14), (1.05, 1.62)))
    if level:
        return structure
    structure.add("signal_box", box((0.11, 0.335), (-0.215, 0.155), (1.62, 1.635)), box((0.32, 0.326), (-0.185, 0.125), (1.07, 1.6)))
    structure.add("galvanised_steel", *(bolt((0.326, -0.16, h), (1, 0, 0), 0.012, 0.008) for h in (1.15, 1.5)), box((0.326, 0.34), (0.08, 0.1), (1.28, 1.38)))
    structure.add("signal_cable", pipe([(0.2, -0.05, 1.06), (0.2, -0.05, 0.4), (0.21, -0.08, -0.02)], 0.016, 8), pipe([(0.2, 0.05, 1.63), (0.19, 0.05, 2.0), (0.15, 0.03, 2.3), (0.13, 0.0, 3.4)], 0.014, 8))
    for side in (-1, 1):
        for b in (-0.18, 0.18):
            structure.add(material, prism("b", [(side * 0.11, 0.07), (side * 0.24, 0.07), (side * 0.11, 0.32)], (b - 0.005, b + 0.005)))
        for h in (0.95, 1.9, 2.75):
            structure.add("galvanised_steel", *(bolt((side * 0.118, b, h - 0.02), (side, 0, 0), 0.01, 0.008) for b in (-0.15, 0.15)))
    return structure


# Name plate of the low signal: middle and half size.
DWARF_NAME = ((0.115, 0.215), (0.155, 0.085))


def plate(structure, centre, half, face, material, level, thickness=0.003):
    x, h = centre
    extent = (face, face + thickness)
    if level == 2:
        structure.add(material, box((x - half[0], x + half[0]), extent, (h - half[1], h + half[1])))
        return
    outline = [(x + across, h + up) for across, up in rounded_rectangle(half[0], -half[1], half[1], 0.012, 3 if level == 0 else 1)]
    structure.add(material, prism("b", outline, extent), plain=True)


def text_node(name, centre, half, face, level, material="plate_white"):
    """Rectangle that the game writes on."""
    x, h = centre
    node = Structure(name, level)
    node.add(material, box((x - half[0], x + half[0]), (face, face + 0.0006), (h - half[1], h + half[1])), plain=True)
    return node.assembly()


def dwarf_base(level):
    """Short post on a block of concrete, with the Nf plate and a plate for the name."""
    structure = Structure("dwarf_base", level)
    concrete_block(structure, 0.25, 0.22, 0.04, 0.4)
    battened_column(structure, "signal_mast", 0.1, 0.075, 0.05, DWARF_TOP, 0.3, level)
    plate(structure, (-0.17, 0.215), (0.125, 0.085), DWARF_FRONT, "plate_black", level)
    plate(structure, DWARF_NAME[0], DWARF_NAME[1], DWARF_FRONT, "plate_white", level)
    if level < 2:
        base_plate(structure, 0.17, 0.14, 0.04, level)
        structure.add("signal_white", *lettering("Nf", (-0.17, 0.215), 0.125, DWARF_FRONT + 0.003, 0.1), plain=True)
    if level == 0:
        structure.add("signal_mast", *(box((-0.26, 0.26), (0.07, DWARF_FRONT), (h - 0.012, h + 0.012)) for h in (0.16, 0.27)))
        structure.add("galvanised_steel", *(bolt((x, DWARF_FRONT + 0.003, h), radius=0.008, length=0.004) for x, h in ((-0.27, 0.285), (-0.07, 0.145), (0.02, 0.285), (0.25, 0.145))))
        structure.add("signal_cable", pipe([(0.0, -0.1, DWARF_TOP), (0.02, -0.17, 0.2), (0.03, -0.24, -0.05)], 0.014, 8))
    return structure.assembly(text_node("plate_text", *DWARF_NAME, DWARF_FRONT + 0.0034, level))


def sign_post(level):
    """Rolled steel post for the signs that stand alone."""
    structure = Structure("sign_post", level)
    top, half, front = 3.0, 0.05, SIGN_POST_FRONT
    section = [(-half, front), (half, front), (half, front - 0.009), (0.004, front - 0.009), (0.004, 0.009 - front), (half, 0.009 - front), (half, -front), (-half, -front), (-half, 0.009 - front), (-0.004, 0.009 - front), (-0.004, front - 0.009), (-half, front - 0.009)]
    if level < 2:
        structure.add("signal_mast", prism("h", section, (0.02, top)), plain=True)
        concrete_block(structure, 0.2, 0.2, 0.03, 0.6)
    else:
        structure.add("signal_mast", box((-half, half), (-front, front), (-0.3, top)))
    if level == 0:
        base_plate(structure, 0.13, 0.13, 0.03, level)
        structure.add("signal_mast", box((-0.055, 0.055), (-0.06, 0.06), (top, top + 0.006)))
    return structure


def gantry_post(level):
    """Column of a gantry. The bracket under the beam is on +x: turn the second post half a turn."""
    structure = Structure("gantry_post", level)
    half, low = 0.25, 0.1
    concrete_block(structure, 0.6, 0.6, 0.06, 1.0)
    battened_column(structure, "gantry_steel", half, half, low, POST_TOP - 0.02, 0.9, level)
    structure.add("gantry_steel", box((-0.3, 0.3), (-BEAM_FRONT, BEAM_FRONT), (POST_TOP - 0.03, POST_TOP)))
    if level == 2:
        return structure
    for b in (0.01 - half, half - 0.01):
        structure.add("gantry_steel", prism("b", [(half, POST_TOP - 0.75), (half + 0.75, POST_TOP - 0.08), (half + 0.75, POST_TOP), (half, POST_TOP)], (b - 0.006, b + 0.006)))
    for x in (0.01 - half, half - 0.01):
        for side in (-1, 1):
            edge = side * half
            structure.add("gantry_steel", prism("x", [(edge, POST_TOP - 0.4), (side * BEAM_FRONT, POST_TOP - 0.03), (edge, POST_TOP - 0.03)], (x - 0.006, x + 0.006)))
    structure.add("gantry_steel", prism("b", [(half, POST_TOP - 0.75), (half + 0.75, POST_TOP - 0.08), (half + 0.75, POST_TOP - 0.068), (half, POST_TOP - 0.738)], (-half, half)))
    structure.add("gantry_steel", box((-0.42, 0.42), (-0.42, 0.42), (0.06, 0.1)))
    ladder(structure, "galvanised_steel", (-0.62, 0, 0.0), (-0.45, 0, POST_TOP + BEAM_DEPTH + 0.9), 0.2, level, (0, 1, 0))
    for h in (2.2, 4.8, 7.4):
        for b in (-0.2, 0.2):
            structure.add("galvanised_steel", round_bar((-half, b, h), (-0.6 + h * 0.017, b, h), 0.014, 6 if level == 0 else 3))
    if level == 0:
        for x in (-0.34, 0.34):
            for b in (-0.34, 0.34):
                structure.add("galvanised_steel", bolt((x, b, 0.1), (0, 0, 1), 0.035, 0.03), bolt((x, b, 0.1), (0, 0, 1), 0.018, 0.08))
        for axis in "bx":
            for sign in (-1, 1):
                structure.add("gantry_steel", prism(axis, [(sign * half, 0.1), (sign * 0.4, 0.1), (sign * half, 0.42)], (-0.006, 0.006)))
    return structure


def gantry_beam(level):
    """Two plate girders with oval openings, braced below. The next module starts at x = 3."""
    structure = Structure("gantry_beam", level)
    length, depth = BEAM_LENGTH, BEAM_DEPTH
    if level == 2:
        structure.add("gantry_steel", box((0, length), (-BEAM_HALF - 0.05, BEAM_HALF + 0.05), (0, depth)))
        return structure
    steps = 8 if level == 0 else 3
    outline = rounded_rectangle(0.2, depth / 2 - 0.14, depth / 2 + 0.14, 0.139, steps)
    openings = [[(length * (index + 0.5) / 4 + x, h) for x, h in outline] for index in range(4)]
    for side in (-1, 1):
        web = side * BEAM_HALF
        structure.add("gantry_steel", prism("b", [(0, 0), (length, 0), (length, depth), (0, depth)], (web - 0.006, web + 0.006), openings), plain=True)
        for low in (0, depth - 0.016):
            structure.add("gantry_steel", box((0, length), (web - 0.09, web + 0.09), (low, low + 0.016)))
        for x in (0.0, length / 2, length) if level == 0 else ():
            for face in (-1, 1):
                edge = sorted((web + face * 0.006, web + face * 0.085))
                structure.add("gantry_steel", box((max(0, x - 0.006), min(length, x + 0.006)), edge, (0.016, depth - 0.016)))
    inside = BEAM_HALF - 0.006
    for x in (0.05, length / 2, length - 0.05):
        structure.add("gantry_steel", box((x - 0.04, x + 0.04), (-inside, inside), (0.02, 0.1)))
    for start, end, side in ((0.05, length / 2, 1), (length / 2, length - 0.05, -1)):
        structure.add("gantry_steel", round_bar((start, -side * inside, 0.06), (end, side * inside, 0.06), 0.03, 4))
    if level == 0:
        for side in (-1, 1):
            for x in (0.06, length - 0.06):
                structure.add("gantry_steel", box((x - 0.06, x + 0.06), sorted((side * (BEAM_HALF + 0.006), side * (BEAM_HALF + 0.018))), (0.06, depth - 0.06)))
                structure.add("galvanised_steel", *(bolt((x, side * (BEAM_HALF + 0.018), 0.12 + 0.092 * row), (0, side, 0), 0.014, 0.012) for row in range(6)))
    return structure


def gantry_walkway(level):
    """Grating on top of the beam, with a railing on both sides. The last post belongs to the next module."""
    structure = Structure("gantry_walkway", level)
    length, half = BEAM_LENGTH, 0.5
    structure.add("signal_platform", box((0, length), (-half, half), (0, 0.03)))
    sides = (8, 4, 3)[level]
    for b in (-half + 0.02, half - 0.02):
        if level < 2:
            structure.add("galvanised_steel", box((0, length), (b - 0.004, b + 0.004), (0.03, 0.13)))
        for h in (1.1, 0.6) if level < 2 else (1.1,):
            structure.add("galvanised_steel", round_bar((0, b, h), (length, b, h), 0.02, sides))
        for x in (0, length / 2) if level < 2 else ():
            structure.add("galvanised_steel", box((x, x + 0.045), (b - 0.02, b + 0.02), (0.0, 1.1)))
            if level == 0:
                structure.add("galvanised_steel", box((x - 0.02, x + 0.08), (b - 0.04, b + 0.03), (0.03, 0.04)))
    return structure


def gantry_hanger(level):
    """Basket in front of the beam: the target stands on its floor, the plates are on its left."""
    structure = Structure("gantry_hanger", level)
    left, right, rear, front, floor = -0.8, 0.56, 0.05, 1.0, HANGER_FLOOR
    steel = "galvanised_steel"
    structure.add("signal_platform", box((left, right), (rear, front), (floor - 0.006, floor)))
    structure.add(steel, box((left, right), (front - 0.012, front), (floor - 0.12, floor + 0.05)))
    bars = [((left + 0.03, rear + 0.04), 0.7), ((right - 0.03, rear + 0.04), 0.7), ((HANGER_PLATES[0], HANGER_PLATES[1] - 0.045), 1.2), ((right - 0.03, 0.5), 0.35)]
    for (x, b), top in bars:
        structure.add(steel, box((x - 0.035, x + 0.035), (b - 0.035, b + 0.035), (floor, top)))
    if level == 2:
        return structure
    for x, b in (((left, right), (rear, rear + 0.01)), ((left, left + 0.01), (rear, front)), ((right - 0.01, right), (rear, front))):
        structure.add(steel, box(x, b, (floor - 0.12, floor + 0.05)))
    for x in (left + 0.33, left + 0.8):
        structure.add(steel, box((x - 0.03, x + 0.03), (rear, front), (floor - 0.07, floor - 0.006)))
    sides = 8 if level == 0 else 4
    # Ties to the beam, and the guard rails.
    for (x, b), top in bars[2:]:
        for h in (0.3, 0.08) if top > 1 else (0.3,):
            structure.add(steel, round_bar((x, b, h), (x, 0.0, h), 0.022, sides))
    for h in (-0.5, -1.0):
        structure.add(steel, round_bar((left + 0.03, rear + 0.04, h), (HANGER_PLATES[0], HANGER_PLATES[1] - 0.045, h), 0.017, sides))
        structure.add(steel, round_bar((right - 0.03, rear + 0.04, h), (right - 0.03, 0.5, h), 0.017, sides))
        structure.add(steel, round_bar((right - 0.03, 0.5, h), (right - 0.03, front - 0.03, h - 0.3), 0.017, sides))
    ladder(structure, steel, (0.1, rear + 0.03, floor), (0.1, rear + 0.03, 1.6), 0.2, level)
    if level:
        return structure
    for (x, b), top in bars[:2]:
        for h in (0.06, 0.62):
            structure.add(steel, box((x - 0.07, x + 0.07), (0.0, 0.016), (h - 0.06, h + 0.06)))
            structure.add(steel, *(bolt((x + across, 0.016, h + up), radius=0.011, length=0.01) for across in (-0.05, 0.05) for up in (-0.04, 0.04)))
    # Cross bars behind the plates.
    x, b = HANGER_PLATES
    for h in (-1.02, -0.72, -0.4, -0.06, 0.12, 0.48, 0.65, 1.1):
        structure.add(steel, box((x - 0.24, x + 0.24), (b - 0.01, b), (h - 0.018, h + 0.018)))
    structure.add("signal_cable", pipe([(0.35, rear + 0.05, 0.75), (0.36, rear + 0.08, -0.6), (0.3, rear + 0.12, floor + 0.05), (0.05, 0.4, floor + 0.02)], 0.018, 8))
    structure.add("signal_box", box((0.3, 0.5), (rear + 0.07, rear + 0.2), (-1.0, -0.65)))
    return structure


ATTACHMENTS = {
    "mast": {"head": MAST_HEAD, "sign_1": (0, MAST_FRONT, 2.93), "sign_2": (0, MAST_FRONT, 2.36), "identification": (0, MAST_FRONT, 1.92), "name": (0, MAST_FRONT, 1.67), "block": (0, MAST_FRONT, 1.42)},
    "dwarf_base": {"head": (0, 0, DWARF_TOP)},
    "sign_post": {"sign_1": (0, SIGN_POST_FRONT, 2.5), "sign_2": (0, SIGN_POST_FRONT, 1.72), "identification": (0, SIGN_POST_FRONT, 1.6), "name": (0, SIGN_POST_FRONT, 1.3)},
    "gantry_post": {"beam": (-0.3, 0, POST_TOP)},
    "gantry_beam": {"start": (0, 0, 0), "end": (BEAM_LENGTH, 0, 0), "walkway": (0, 0, BEAM_DEPTH), "hanger": (BEAM_LENGTH / 2, BEAM_FRONT, 0)},
    "gantry_walkway": {"start": (0, 0, 0), "end": (BEAM_LENGTH, 0, 0)},
    "gantry_hanger": {"beam": (0, 0, 0), "head": HANGER_HEAD, "sign_1": (*HANGER_PLATES, 0.87), "sign_2": (*HANGER_PLATES, 0.3), "identification": (*HANGER_PLATES, -0.23), "name": (*HANGER_PLATES, -0.63), "block": (*HANGER_PLATES, -0.91)},
}  # fmt: skip
MODELS = {"mast": mast, "dwarf_base": dwarf_base, "sign_post": sign_post, "gantry_post": gantry_post, "gantry_beam": gantry_beam, "gantry_walkway": gantry_walkway, "gantry_hanger": gantry_hanger}
