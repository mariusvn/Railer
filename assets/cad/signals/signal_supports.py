"""What carries the targets: mast, low base, post of the signs, and the parts of a gantry."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from signal_shapes import APPEARANCES, bolt, box, ladder, lettering, prism, rounded_rectangle  # noqa: E402
from structure_shapes import Structure, arc, pipe, round_bar  # noqa: E402

# Weathered light grey of the masts and gantries of Sète.
APPEARANCES.update({"signal_mast": ("#858783", 0.1, 0.65), "gantry_steel": ("#96948F", 0.1, 0.65)})
# The game stands them at the foot of the ballast, this far below the top of the rails.
GROUND = 0.75
# Platform of the mast: the yellow lamp, 0.42 m higher, comes 3.67 m above the rails.
MAST_TOP = 3.25 + GROUND
MAST_FRONT = 0.222
MAST_HEAD = (0, 0.2, MAST_TOP)
DWARF_TOP = GROUND
DWARF_FRONT = 0.09
# Middle of its Nf plate.
DWARF_NF = (-0.122, DWARF_TOP - 0.105)
SIGN_POST_FRONT = 0.055
GANTRY = "gantry_steel"
# The beam starts 7.75 m above the rails: the wires of the catenary go up to 6.9 m.
POST_TOP = 7.75 + GROUND
END_PANEL = 0.34
BEAM_LENGTH, BEAM_DEPTH, BEAM_HALF = 3.0, 0.7, 0.42
BEAM_FRONT = BEAM_HALF + 0.09
# Above the beam: floor of the walkway, then its rails above that floor.
WALKWAY_FLOOR = 0.1
RAILS = (1.05, 0.55)
RAIL_LINE = BEAM_FRONT + 0.003
HANGER_FLOOR = -2.0
HANGER_HEAD = (0, 0.6, HANGER_FLOOR)
HANGER_PLATES = (-0.66, 0.86)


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
    # Junction box, with its cables from the ground.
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


def dwarf_base(level):
    """Short post on a block of concrete, with the Nf plate. The game adds the name beside it."""
    structure = Structure("dwarf_base", level)
    foot, (x, h), (half_x, half_h) = DWARF_TOP - 0.29, DWARF_NF, (0.125, 0.083)
    concrete_block(structure, 0.25, 0.22, foot, 0.4)
    battened_column(structure, "signal_mast", 0.1, 0.075, foot, DWARF_TOP, 0.3, level)
    structure.add("plate_black", box((x - half_x, x + half_x), (DWARF_FRONT, DWARF_FRONT + 0.004), (h - half_h, h + half_h)))
    if level < 2:
        base_plate(structure, 0.17, 0.14, foot, level)
        structure.add("plate_white", *lettering("N", (x - 0.03, h), 0.125, DWARF_FRONT + 0.004, 0.09), *lettering("f", (x + 0.055, h - 0.02), 0.085, DWARF_FRONT + 0.004, 0.08), plain=True)
    if level == 0:
        structure.add("signal_mast", *(box((-0.24, 0.24), (0.07, DWARF_FRONT), (h + shift - 0.012, h + shift + 0.012)) for shift in (-0.05, 0.05)))
        structure.add("galvanised_steel", *(bolt((x + across, DWARF_FRONT + 0.004, h + up), radius=0.007, length=0.003) for across, up in ((-0.1, 0.068), (0.1, -0.068))))
        structure.add("signal_cable", pipe([(0.0, -0.1, DWARF_TOP), (0.02, -0.17, foot + 0.18), (0.03, -0.24, foot - 0.05)], 0.014, 8))
    return structure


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
    """Column of a gantry, the same on both sides of it, with the end panels of the beam that it carries."""
    structure = Structure("gantry_post", level)
    half_x, half_b, low = 0.28, 0.32, 0.1
    concrete_block(structure, 0.55, 0.6, 0.06, 1.0)
    top = POST_TOP - 0.025
    if level == 2:
        structure.add(GANTRY, box((-half_x, half_x), (-half_b, half_b), (low, POST_TOP)))
        return structure
    # Welded H section: the flanges look along the track, the web is seen from the side.
    for side in (-1, 1):
        structure.add(GANTRY, box((-half_x, half_x), sorted((side * half_b, side * (half_b - 0.02))), (low, top)))
    structure.add(GANTRY, box((-0.0075, 0.0075), (0.02 - half_b, half_b - 0.02), (low, top)))
    inside = half_b - 0.02
    for h in (1.5, 3.1, 4.7, 6.3, 7.7):
        for side in (-1, 1):
            structure.add(GANTRY, box(sorted((side * 0.0075, side * (half_x - 0.015))), (-inside, inside), (h, h + 0.012)))
    structure.add(GANTRY, box((-0.4, 0.4), (-0.44, 0.44), (0.06, low)))
    # Bearing plate, then the panels that close the ends of the two girders.
    structure.add(GANTRY, box((-END_PANEL, END_PANEL), (-BEAM_FRONT - 0.01, BEAM_FRONT + 0.01), (top, POST_TOP - 0.002)))
    crown = POST_TOP + BEAM_DEPTH
    for side in (-1, 1):
        web = side * (BEAM_HALF + 0.006)
        structure.add(GANTRY, box((-END_PANEL, END_PANEL), sorted((web, web + side * 0.012)), (POST_TOP, crown)))
        structure.add(GANTRY, box((-END_PANEL, END_PANEL), sorted((side * (BEAM_HALF - 0.12), side * (BEAM_FRONT + 0.006))), (crown + 0.001, crown + 0.013)))
        for x in (-END_PANEL, END_PANEL - 0.012):
            structure.add(GANTRY, box((x, x + 0.012), sorted((web + side * 0.012, web + side * 0.085)), (POST_TOP, crown)))
    # The landing at the end of the walkway, and the rails that close it.
    floor = crown + WALKWAY_FLOOR
    structure.add("signal_platform", box((-END_PANEL, END_PANEL), (-0.5, 0.5), (floor - 0.034, floor - 0.004)))
    sides = 8 if level == 0 else 4
    for h in RAILS:
        structure.add(GANTRY, round_bar((0.02, -RAIL_LINE, floor + h), (0.02, RAIL_LINE, floor + h), 0.017, sides))
    # Ladder along the rear flange, up to the walkway.
    rear = -BEAM_FRONT - 0.26
    ladder(structure, GANTRY, (0, rear, 0.0), (0, rear, floor + 0.95), 0.2, level)
    for h in (1.2, 3.6, 6.0):
        for x in (-0.2, 0.2):
            structure.add(GANTRY, round_bar((x, -half_b, h), (x, rear, h), 0.014, 6 if level == 0 else 3))
    for x in (-0.2, 0.2):
        structure.add(GANTRY, round_bar((x, -BEAM_FRONT, POST_TOP + 0.35), (x, rear, POST_TOP + 0.35), 0.014, 6 if level == 0 else 3))
    if level:
        return structure
    for h in [2.6 + 0.8 * index for index in range(7)] + [POST_TOP + 0.9]:
        hoop = [(across, rear - up, h) for across, up in arc((0, 0.06), 0.33, 0, 180, 12)]
        structure.add(GANTRY, pipe([(0.2, rear, h), *hoop, (-0.2, rear, h)], 0.009, 6))
    for angle in (30, 90, 150):
        x, b = arc((0, 0.06), 0.32, angle, angle + 1, 1)[0]
        structure.add(GANTRY, round_bar((x, rear - b, 2.6), (x, rear - b, POST_TOP + 0.9), 0.009, 6))
    for x in (-0.33, 0.33):
        for b in (-0.36, 0.36):
            structure.add("galvanised_steel", bolt((x, b, low), (0, 0, 1), 0.035, 0.03), bolt((x, b, low), (0, 0, 1), 0.018, 0.08))
    for side in (-1, 1):
        for x in (-0.14, 0.14):
            structure.add(GANTRY, prism("x", [(side * half_b, low), (side * 0.43, low), (side * half_b, 0.4)], (x - 0.006, x + 0.006)))
        structure.add("galvanised_steel", *(bolt((x, side * (BEAM_HALF + 0.018), POST_TOP + h), (0, side, 0), 0.014, 0.012) for x in (-0.24, -0.08, 0.08, 0.24) for h in (0.08, 0.62)))
    # Cables of the signals, in a duct down the web.
    structure.add("signal_mast", box((0.0075, 0.1), (-0.12, 0.06), (0.6, POST_TOP - 0.1)))
    structure.add("signal_cable", *(pipe([(0.05, b, 0.62), (0.06, b, 0.3), (0.12, b * 1.5, -0.05)], 0.017, 8) for b in (-0.08, -0.03, 0.02)))
    return structure


def gantry_beam(level):
    """Two plate girders with a solid web, braced together. The next module starts at x = 3."""
    structure = Structure("gantry_beam", level)
    length, depth = BEAM_LENGTH, BEAM_DEPTH
    if level == 2:
        structure.add(GANTRY, box((0, length), (-BEAM_HALF - 0.05, BEAM_HALF + 0.05), (0, depth)))
        return structure
    for side in (-1, 1):
        web = side * BEAM_HALF
        structure.add(GANTRY, box((0, length), (web - 0.006, web + 0.006), (0.016, depth - 0.016)))
        for low in (0, depth - 0.016):
            structure.add(GANTRY, box((0, length), (web - 0.09, web + 0.09), (low, low + 0.016)))
        for x in (0.75, 1.5, 2.25) if level == 0 else ():
            for face in (-1, 1):
                structure.add(GANTRY, box((x - 0.005, x + 0.005), sorted((web + face * 0.006, web + face * 0.08)), (0.016, depth - 0.016)))
    inside = BEAM_HALF - 0.006
    for x in (0.05, length / 2, length - 0.05):
        structure.add(GANTRY, box((x - 0.04, x + 0.04), (-inside, inside), (0.02, 0.1)))
    for start, end, side in ((0.05, length / 2, 1), (length / 2, length - 0.05, -1)):
        structure.add(GANTRY, round_bar((start, -side * inside, 0.06), (end, side * inside, 0.06), 0.03, 4))
    if level == 0:
        # Tray of the cables between the girders.
        structure.add("galvanised_steel", box((0, length), (-0.3, -0.05), (0.13, 0.135)), *(box((0, length), (b - 0.002, b + 0.002), (0.135, 0.19)) for b in (-0.3, -0.05)))
        structure.add("signal_cable", *(round_bar((0, b, 0.155), (length, b, 0.155), radius, 8) for b, radius in ((-0.26, 0.018), (-0.21, 0.016), (-0.165, 0.02), (-0.11, 0.014))))
    return structure


def gantry_walkway(level):
    """Grating above the beam, with a railing on both sides whose posts go down to its foot."""
    structure = Structure("gantry_walkway", level)
    length, half, floor = BEAM_LENGTH, 0.5, WALKWAY_FLOOR
    structure.add("signal_platform", box((0, length), (-half, half), (floor - 0.03, floor)))
    sides = (8, 4, 3)[level]
    for x in (0.375, 1.125, 1.875, 2.625) if level < 2 else ():
        structure.add(GANTRY, box((x - 0.03, x + 0.03), (-half, half), (0.0, floor - 0.03)))
    for side in (-1, 1):
        b = side * RAIL_LINE
        for h in RAILS if level < 2 else RAILS[:1]:
            structure.add(GANTRY, round_bar((0, b, floor + h), (length, b, floor + h), 0.017, sides))
        if level == 2:
            continue
        for x in (0.75, 2.25):
            # Angle bars, as high as the beam and its railing together.
            structure.add(GANTRY, box((x - 0.025, x + 0.025), sorted((b, b + side * 0.007)), (-BEAM_DEPTH + 0.02, floor + RAILS[0])))
            if level == 0:
                structure.add(GANTRY, box((x - 0.025, x - 0.018), sorted((b, b - side * 0.035)), (0.02, floor + RAILS[0])))
                structure.add("galvanised_steel", *(bolt((x, b + side * 0.007, h), (0, side, 0), 0.012, 0.01) for h in (-BEAM_DEPTH + 0.06, -0.05, floor + RAILS[0] - 0.03, floor + RAILS[1])))
    if level == 0:
        for b in (-half, half):
            structure.add(GANTRY, box((0, length), (b - 0.004, b + 0.004), (floor - 0.04, floor + 0.08)))
    return structure


def gantry_hanger(level):
    """Basket in front of the beam: the target stands on its floor, the plates are on its left."""
    structure = Structure("gantry_hanger", level)
    left, right, rear, front, floor = -0.8, 0.52, 0.06, 1.0, HANGER_FLOOR
    plate_x, plate_b = HANGER_PLATES
    structure.add("signal_platform", box((left, right), (rear, front), (floor - 0.006, floor)))
    structure.add(GANTRY, box((left, right), (front - 0.01, front), (floor - 0.13, floor + 0.05)))
    uprights = [((left + 0.03, rear + 0.03), 0.6), ((right - 0.03, rear + 0.03), 0.6), ((plate_x, plate_b - 0.05), 0.1)]
    for (x, b), top in uprights:
        if level == 2:
            structure.add(GANTRY, box((x - 0.03, x + 0.03), (b - 0.03, b + 0.03), (floor, top)))
            continue
        # Angle bars.
        turn = 1 if x < 0 else -1
        edge = x - turn * 0.03
        structure.add(GANTRY, box(sorted((edge, edge + turn * 0.006)), (b - 0.03, b + 0.03), (floor, top)), box(sorted((edge, edge + turn * 0.06)), (b - 0.03, b - 0.024), (floor, top)))
    if level == 2:
        return structure
    for x, b in (((left, right), (rear, rear + 0.008)), ((left, left + 0.008), (rear, front)), ((right - 0.008, right), (rear, front))):
        structure.add(GANTRY, box(x, b, (floor - 0.13, floor + 0.05)))
    for x in (left + 0.33, left + 0.8):
        structure.add(GANTRY, box((x - 0.03, x + 0.03), (rear, front), (floor - 0.07, floor - 0.006)))
    sides = 8 if level == 0 else 4
    # Slanted ties from the front of the floor to the beam, and the guard rails.
    structure.add(GANTRY, round_bar((right - 0.03, front - 0.05, floor + 0.03), (right - 0.03, rear + 0.03, -0.1), 0.02, sides))
    for h in (-0.02, -0.55, -1.1, -1.6):
        structure.add(GANTRY, round_bar((left + 0.03, rear + 0.03, h), (plate_x, plate_b - 0.06, h), 0.015, sides))
    for h in (-0.95, -1.45):
        structure.add(GANTRY, round_bar((left + 0.03, rear + 0.05, h), (-0.12, rear + 0.05, h), 0.015, sides), round_bar((0.32, rear + 0.05, h), (right - 0.03, rear + 0.05, h), 0.015, sides))
    ladder(structure, GANTRY, (0.1, rear + 0.05, floor), (0.1, rear + 0.05, 1.7), 0.2, level)
    if level:
        return structure
    for (x, b), _ in uprights[:2]:
        for h in (0.06, 0.56):
            structure.add(GANTRY, box((x - 0.07, x + 0.07), (0.0, 0.036), (h - 0.06, h + 0.06)))
            structure.add("galvanised_steel", *(bolt((x + across, 0.036, h + up), radius=0.011, length=0.01) for across in (-0.05, 0.05) for up in (-0.04, 0.04)))
    # Cross bars behind the plates.
    for h in (-0.52, -0.92, -1.1, -1.24):
        structure.add(GANTRY, box((plate_x - 0.1, plate_x + 0.1), (plate_b - 0.02, plate_b), (h - 0.018, h + 0.018)))
    structure.add("signal_cable", pipe([(0.4, rear + 0.05, 0.7), (0.41, rear + 0.08, -0.6), (0.36, rear + 0.12, floor + 0.05), (0.05, 0.4, floor + 0.02)], 0.018, 8))
    structure.add("signal_box", box((0.3, 0.48), (rear + 0.08, rear + 0.2), (-1.3, -0.95)))
    structure.add("galvanised_steel", *(bolt((right - 0.1 - 0.4 * index, front, floor - 0.04), radius=0.011, length=0.01) for index in range(4)))
    return structure


ATTACHMENTS = {
    "mast": {"head": MAST_HEAD, "sign_1": (0, MAST_FRONT, 3.45), "sign_2": (0, MAST_FRONT, 2.53), "identification": (0, MAST_FRONT, 1.92), "name": (0, MAST_FRONT, 1.695), "block": (0, MAST_FRONT, 1.47)},
    "dwarf_base": {"head": (0, 0, DWARF_TOP), "name": (0.115, DWARF_FRONT, DWARF_NF[1])},
    "sign_post": {"sign_1": (0, SIGN_POST_FRONT, 2.5), "sign_2": (0, SIGN_POST_FRONT, 1.65), "identification": (0, SIGN_POST_FRONT, 1.6), "name": (0, SIGN_POST_FRONT, 1.3)},
    "gantry_post": {"beam": (0, 0, POST_TOP)},
    "gantry_beam": {"start": (0, 0, 0), "end": (BEAM_LENGTH, 0, 0), "walkway": (0, 0, BEAM_DEPTH), "hanger": (BEAM_LENGTH / 2, BEAM_FRONT, 0)},
    "gantry_walkway": {"start": (0, 0, 0), "end": (BEAM_LENGTH, 0, 0)},
    "gantry_hanger": {
        "beam": (0, 0, 0), "head": HANGER_HEAD, "sign_1": (-1.18, 0.12, 1.3), "sign_2": (-1.18, 0.12, 0.33),
        "identification": (*HANGER_PLATES, -0.72), "name": (*HANGER_PLATES, -1.17), "block": (*HANGER_PLATES, -1.42),
    },
}  # fmt: skip
MODELS = {"mast": mast, "dwarf_base": dwarf_base, "sign_post": sign_post, "gantry_post": gantry_post, "gantry_beam": gantry_beam, "gantry_walkway": gantry_walkway, "gantry_hanger": gantry_hanger}
