"""Train shed of Sète station: two gabled spans over the four tracks. Sources and confidence: REFERENCES.md.

`b` is measured from the row of columns between the two spans, positive towards the passenger building, whose
wall carries the southern span. `h` 0 is the top of the rail.
"""

import math

from sete_mouldings import entablature_profile, frame_profile, plinth_profile
from structure_shapes import (
    Structure, Sweep, arc, arch_moulding, arch_ring, arched, beam, box, dome, i_section, moulding, pipe, prism, rivets,
    rolled, round_bar, slot, swept, turned, upright,
)  # fmt: skip

BAY = 3.928
HALF_LENGTH = 12.5 * BAY
ROOF_END = HALF_LENGTH + 0.25
SPAN = 16.6
PLATFORM = 0.55
EAVE, RIDGE = 7.78, 11.1
SLOPE = (RIDGE - EAVE) / (SPAN / 2)
ROOFLIGHT_HALF_WIDTH, ROOFLIGHT_HALF_LENGTH = 2.95, 10 * BAY
TRUSSES = [BAY * (index - 12.5) for index in range(26)]
ARCHES = [BAY * (index - 12) for index in range(25)]
# Two columns stand one bay apart in the middle, the others two bays apart.
COLUMNS = sorted(side * BAY * (0.5 + 2 * index) for side in (-1, 1) for index in range(7))
NORTH_WALL = -SPAN + 0.35
# Faces that carry the brackets: the arcade to the north, the passenger building to the south.
WALL_FACE = {-1: SPAN - 0.35, 1: SPAN - 0.05}
WALL_THICKNESS = 0.8
# Bays of the north arcade, counted from the west end, that are closed by joinery.
CLOSED_BAYS = (15, 16)
GREEN, PALE = "painted_steel_green", "painted_steel_pale_green"
CAST, PALE_CAST = "painted_cast_iron", "painted_cast_iron_pale"
# Depth of the top and of the bottom of the rafters under the top of the roof.
RAFTER_TOP, RAFTER_BOTTOM = 0.26, 0.58
# Riveted beam over the columns: crown of its arches, foot on the columns, top of the slots, upper girder.
ARCH_CROWN, ARCH_FOOT, WEB_TOP, GIRDER_TOP = 6.18, 5.6, 7.08, 7.43


def is_column(x):
    return any(abs(x - column) < 0.01 for column in COLUMNS)


def roof_height(b):
    """Height of the top of the roof, `b` from -SPAN to SPAN."""
    from_ridge = abs(abs(b) - SPAN / 2)
    return RIDGE - from_ridge * SLOPE


def ribbed_sheet(slope, near, far, start, ribs, pitch, rib, thickness, drop):
    """Metal sheet with ribs down the slope. Slope: (ridge, direction). Rib: (share of the pitch, height) points."""
    ridge, direction = slope
    line = [(start + pitch * (index + share), height) for index in range(ribs) for share, height in rib] + [(start + pitch * ribs, rib[0][1])]
    top = RIDGE - near * SLOPE - drop
    outline = [(x, ridge + direction * near, top + height) for x, height in line]
    outline += [(x, ridge + direction * near, top + height - thickness) for x, height in reversed(line)]
    # The ends are hidden by the flashings and the gutters.
    return Sweep(outline, (0, direction * (far - near), (near - far) * SLOPE), has_ends=False)


def flat_sheet(slope, near, far, across, thickness=0.1, drop=0.0):
    ridge, direction = slope
    points = [(ridge + direction * offset, RIDGE - offset * SLOPE - drop) for offset in (near, far)]
    return prism("x", points + [(b, height - thickness) for b, height in reversed(points)], across)


def roofs(structure, level):
    rib = [(0, 0), (0.66, 0), (0.73, 0.035), (0.93, 0.035)]
    wave = [(share, 0.024 * math.cos(2 * math.pi * share)) for share in (0, 0.25, 0.5, 0.75)]
    for side in (-1, 1):
        ridge = side * SPAN / 2
        for direction in (-1, 1):
            slope = (ridge, direction)
            eave = SPAN / 2
            if side * direction > 0:
                eave += 0.15 if side > 0 else 0.35
            if level:
                structure.add("roof_sheet", flat_sheet(slope, ROOFLIGHT_HALF_WIDTH, eave, (-ROOF_END, ROOF_END)))
                for end in (-1, 1):
                    structure.add("roof_sheet", flat_sheet(slope, 0, ROOFLIGHT_HALF_WIDTH, sorted((end * ROOFLIGHT_HALF_LENGTH, end * ROOF_END))))
                structure.add("rooflight", flat_sheet(slope, 0, ROOFLIGHT_HALF_WIDTH, (-ROOFLIGHT_HALF_LENGTH, ROOFLIGHT_HALF_LENGTH)))
                continue
            for bay in range(25):
                start = TRUSSES[bay]
                lit = abs(ARCHES[bay]) < ROOFLIGHT_HALF_LENGTH
                structure.add("corrugated_roof", ribbed_sheet(slope, ROOFLIGHT_HALF_WIDTH - 0.06 if lit else 0, eave, start, 18, BAY / 18, rib, 0.06, 0.04))
                if lit:
                    structure.add("rooflight", ribbed_sheet(slope, 0.05, ROOFLIGHT_HALF_WIDTH + 0.02, start, 16, BAY / 16, wave, 0.012, 0.0))
                    for lap in range(1, 6):
                        structure.add(PALE, flat_sheet(slope, 0.08, ROOFLIGHT_HALF_WIDTH, (start + lap * BAY / 6 - 0.012, start + lap * BAY / 6 + 0.012), 0.02, 0.045))
            for end in (-1, 1):
                structure.add("corrugated_roof", flat_sheet(slope, 0, eave, sorted((end * HALF_LENGTH, end * ROOF_END)), 0.08, 0.02))
                structure.add("zinc", flat_sheet(slope, 0, ROOFLIGHT_HALF_WIDTH, sorted((end * (ROOFLIGHT_HALF_LENGTH - 0.05), end * (ROOFLIGHT_HALF_LENGTH + 0.2))), 0.03, -0.045))
            structure.add("zinc", flat_sheet(slope, ROOFLIGHT_HALF_WIDTH - 0.1, ROOFLIGHT_HALF_WIDTH - 0.04, (-ROOFLIGHT_HALF_LENGTH, ROOFLIGHT_HALF_LENGTH), 0.06, -0.01))
        if level == 0:
            cap = [(ridge - 0.32, RIDGE - 0.1), (ridge - 0.32, RIDGE - 0.07), (ridge - 0.1, RIDGE + 0.02), *arc((ridge, RIDGE + 0.04), 0.07, 180, 0, 8),
                   (ridge + 0.1, RIDGE + 0.02), (ridge + 0.32, RIDGE - 0.07), (ridge + 0.32, RIDGE - 0.1), (ridge, RIDGE + 0.02)]  # fmt: skip
            structure.add("zinc", prism("x", cap, (-ROOF_END, ROOF_END)))
        elif level == 1:
            structure.add("zinc", prism("x", [(ridge - 0.3, RIDGE - 0.1), (ridge, RIDGE + 0.05), (ridge + 0.3, RIDGE - 0.1)], (-ROOF_END, ROOF_END)))
    gutters(structure, level)


def gutters(structure, level):
    """One between the shed and the passenger building, one over the columns, one along the north eave."""
    trough = lambda low, high, bottom, top, wall=0.02: [
        (low, bottom), (high, bottom), (high, top), (high - wall, top), (high - wall, bottom + wall),
        (low + wall, bottom + wall), (low + wall, top), (low, top)]  # fmt: skip
    if level:
        structure.add("zinc", box((-HALF_LENGTH, HALF_LENGTH), (SPAN - 0.1, SPAN + 0.4), (EAVE - 0.3, EAVE - 0.06)))
        if level == 1:
            structure.add("zinc", box((-ROOF_END, ROOF_END), (-0.25, 0.25), (EAVE - 0.35, EAVE - 0.02)))
        return
    structure.add("zinc", prism("x", trough(SPAN - 0.1, SPAN + 0.4, EAVE - 0.3, EAVE - 0.06), (-HALF_LENGTH, HALF_LENGTH)))
    structure.add("zinc", prism("x", trough(-0.25, 0.25, EAVE - 0.35, EAVE - 0.08), (-ROOF_END, ROOF_END)))
    centre = (-SPAN - 0.44, roof_height(-SPAN) - 0.24)
    half_round = arc(centre, 0.09, 180, 360, 8) + arc(centre, 0.078, 360, 180, 8)
    structure.add("zinc", prism("x", half_round, (-ROOF_END, ROOF_END)))
    outside = NORTH_WALL - WALL_THICKNESS
    for index in range(1, 25, 4):
        x = TRUSSES[index]
        line = [(centre[0], centre[1] - 0.06), (centre[0], centre[1] - 0.2), (outside - 0.38, 6.95), (outside - 0.09, 6.55), (outside - 0.09, 0)]
        structure.add("zinc", pipe([(x, b, height) for b, height in line], 0.05, 10))
        for height in (0.6, 2.6, 4.6, 6.3):
            structure.add("galvanised_steel", upright(x, outside - 0.09, [(height, 0.056), (height + 0.03, 0.056)], 10))
            structure.add("galvanised_steel", box((x - 0.01, x + 0.01), (outside - 0.09, outside), (height, height + 0.03)))


def purlins(structure, level):
    reach = HALF_LENGTH + 0.24 if level == 0 else HALF_LENGTH
    offsets = (0, 1.45, 2.9, 4.3, 5.7, 7.1)
    for side in (-1, 1):
        for offset in offsets:
            for direction in (-1, 1) if offset else (1,):
                top = RIDGE - offset * SLOPE - 0.1
                centre = side * SPAN / 2 + direction * offset
                # Only the ridge beam is still in red lead paint.
                material = GREEN if offset else "painted_steel_red"
                if level:
                    structure.add(material, box((-reach, reach), (centre - 0.05, centre + 0.05), (top - 0.16, top)))
                    continue
                structure.add(material, rolled((-reach, centre, top), (reach, centre, top), i_section(0.09, 0.16, 0.012, 0.01)))
                for x in TRUSSES[1:-1] if offset else ():
                    # Cleat bolted to the rafter, below the purlin on the downhill side.
                    low = centre + direction * 0.05
                    structure.add(GREEN, prism("x", [(low, top - 0.17), (low + direction * 0.09, top - 0.2), (low + direction * 0.015, top - 0.02), (low, top - 0.02)], (x - 0.05, x + 0.05)), plain=True)


def truss(structure, x, side, level):
    """Rafters, trussed by cast struts and tie rods, on brackets."""
    ridge = side * SPAN / 2
    top = lambda offset, drop=RAFTER_TOP: RIDGE - offset * SLOPE - drop
    centre_line = 0.42
    peak = (x, ridge, top(0, centre_line))
    strut = {}
    # The fins of the gable carry the rafters of both ends: no struts and rods there.
    at_gable = abs(x) > HALF_LENGTH - 0.1
    for direction in (-1, 1):
        at_wall = direction == side
        reach = WALL_FACE[side] - SPAN / 2 if at_wall else SPAN / 2 - 0.12
        place = lambda offset, drop: (x, ridge + direction * offset, top(offset, drop))
        if level:
            structure.add(GREEN, beam(place(0, 0.4), place(reach, 0.4), 0.13, 0.28))
        else:
            structure.add(GREEN, rolled(place(0, RAFTER_TOP), place(reach, RAFTER_TOP), i_section(0.16, 0.3, 0.014, 0.014)))
        bracket(structure, x, side, direction, at_wall, level)
        if at_gable:
            continue
        strut_top, strut_foot = place(SPAN / 4, RAFTER_BOTTOM - 0.02), place(SPAN / 4 - 0.36, 1.42)
        strut[direction] = strut_foot
        rods = ((place(reach - 0.35, 0.5), strut_foot), (peak, strut_foot))
        if level:
            structure.add(GREEN, beam(strut_top, strut_foot, 0.07, 0.07))
            for start, end in rods:
                structure.add(GREEN, round_bar(start, end, 0.022, 3))
        else:
            structure.add(CAST, turned(strut_top, strut_foot, [(0, 0.075), (0.04, 0.075), (0.09, 0.035), (0.5, 0.05), (0.88, 0.033), (0.95, 0.055), (1, 0.055)], 8))
            structure.add(CAST, round_bar((x - 0.09, *strut_foot[1:]), (x + 0.09, *strut_foot[1:]), 0.06, 10))
            structure.add(CAST, round_bar((x - 0.125, *strut_foot[1:]), (x + 0.125, *strut_foot[1:]), 0.028, 6))
            for start, end in rods:
                structure.add(GREEN, tie_rod(start, end))
            gusset(structure, x, [place(reach - 0.02, 0.3), place(reach - 0.02, 0.62), place(reach - 0.55, 0.62), place(reach - 0.75, 0.3)])
    if at_gable:
        return
    if level:
        structure.add(GREEN, round_bar(strut[-1], strut[1], 0.022, 3))
        return
    structure.add(GREEN, tie_rod(strut[-1], strut[1]))
    # Hanger that keeps the long tie level, and the plates that join the rafters.
    structure.add(GREEN, round_bar((x, ridge, strut[1][2]), (x, ridge, top(0, 0.6)), 0.011, 6))
    gusset(structure, x, [(x, ridge + across, top(abs(across), drop)) for across, drop in ((-0.6, 0.3), (0, 0.3), (0.6, 0.3), (0.45, 0.6), (0, 0.72), (-0.45, 0.6))])


def tie_rod(start, end):
    """Round bar with the thicker sleeve of its thread near both ends."""
    share = 0.3 / math.dist(start, end)
    sleeve = [(0, 0.03), (share * 0.95, 0.03), (share, 0.017)]
    return turned(start, end, sleeve + [(1 - place, radius) for place, radius in reversed(sleeve)], 5)


def gusset(structure, x, outline):
    """Riveted plates on both sides of the web of a rafter."""
    for side in (-1, 1):
        plane = x + side * 0.007
        structure.add(GREEN, swept([(plane, b, height) for _, b, height in outline], (side * 0.012, 0, 0)))
        middle = [sum(point[axis] for point in outline) / len(outline) for axis in (1, 2)]
        inner = [(plane + side * 0.012, *(value + (centre - value) * 0.22 for value, centre in zip(point[1:], middle))) for point in outline]
        for start, end in zip(inner, inner[1:] + inner[:1]):
            structure.add(GREEN, *rivets(start, end, (side, 0, 0), 0.3, 0.016))


def bracket(structure, x, side, direction, at_wall, level):
    """Curved bracket under the foot of a rafter, on a wall post or on the beam over the columns."""
    ridge = side * SPAN / 2
    plane = direction * (WALL_FACE[direction] - 0.18) if at_wall else ridge + direction * (SPAN / 2 - 0.1)
    radius, last = 1.45, 74
    along = radius * (1 - math.cos(math.radians(last)))
    under = RIDGE - (abs(plane - ridge) - along) * SLOPE - RAFTER_BOTTOM + 0.03
    bottom = under - radius * math.sin(math.radians(last))
    centre = (plane - direction * radius, bottom)
    curve = arc(centre, radius, 0 if direction > 0 else 180, last if direction > 0 else 180 - last, 8 if level == 0 else 3)
    if level:
        for start, end in zip(curve, curve[1:]):
            structure.add(GREEN, beam((x, *start), (x, *end), 0.07, 0.09))
    else:
        tee = [(0, -0.05), (0.014, -0.05), (0.014, -0.0095), (0.1, -0.0095), (0.1, 0.0095), (0.014, 0.0095), (0.014, 0.05), (0, 0.05)]
        path = [(x, *point) for point in (curve if direction < 0 else curve[::-1])]
        structure.add(CAST, moulding(path, tee, (1, 0, 0)))
        # Straight stay between the bracket and the corner, with a ring on it.
        middle, corner = curve[4], (plane, under + 0.12)
        structure.add(CAST, beam((x, *middle), (x, *corner), 0.02, 0.05, (1, 0, 0)), plain=True)
    if at_wall:
        wall_post(structure, x, direction, bottom, under, level)


def wall_post(structure, x, direction, bottom, top, level):
    face = direction * WALL_FACE[direction]
    inside = face - direction * 0.18
    foot = 5.3
    piped = is_column(x) and abs(x) < HALF_LENGTH - 1
    if level:
        structure.add(GREEN, box((x - 0.08, x + 0.08), (face, inside), (foot, top + 0.1)))
        if piped:
            structure.add(GREEN, round_bar((x, inside, PLATFORM), (x, inside, foot), 0.07, 6))
        return
    structure.add(CAST, box((x - 0.075, x + 0.075), (face, inside), (foot, roof_height(face) - RAFTER_TOP - 0.02)))
    for height, proud in ((foot, 0.05), (5.86, 0.035), (bottom - 0.05, 0.05)):
        collar = [(0, 0), (proud * 0.6, 0.015), (proud, 0.05), (proud, 0.09), (0, 0.12)]
        outline = [(direction * -across + inside, height + rise) for across, rise in collar]
        structure.add(CAST, prism("x", outline, (x - 0.075 - proud, x + 0.075 + proud)), plain=True)
        for side in (-1, 1):
            structure.add(CAST, box((x + side * 0.074, x + side * (0.075 + proud)), (face, inside), (height + 0.02, height + 0.09)), plain=True)
    # Panel between the collars, held by bolts.
    structure.add(CAST, box((x - 0.045, x + 0.045), (inside, inside - direction * 0.014), (foot + 0.17, 5.82)))
    for height in (foot + 0.22, 5.77):
        structure.add(CAST, *rivets((x, inside - direction * 0.014, height), (x, inside - direction * 0.014, height + 0.01), (0, -direction, 0), 1, 0.018))
    middle = face - direction * 0.11
    if piped:
        shaft = [(PLATFORM, 0.13), (0.62, 0.13), (0.66, 0.105), (1.02, 0.105), (1.05, 0.125), (1.09, 0.125), (1.14, 0.085), (1.2, 0.075),
                 (3.1, 0.072), (3.12, 0.09), (3.18, 0.09), (3.2, 0.07), (4.98, 0.066), (5.0, 0.09), (5.06, 0.09), (5.1, 0.075), (5.22, 0.1), (foot, 0.11)]  # fmt: skip
        structure.add(CAST, upright(x, middle, shaft, 10))
    else:
        finial = [(4.8, 0.008), (4.84, 0.03), (4.88, 0.012), (4.93, 0.05), (4.99, 0.06), (5.04, 0.035), (5.08, 0.07), (5.2, 0.085), (foot, 0.1)]
        structure.add(CAST, upright(x, middle, finial, 10))


def columns(structure, level):
    """Slender cast columns with eight sides, on pedestals. They also bring down the rain water."""
    if level:
        profile = [(PLATFORM, 0.21), (1.2, 0.21), (1.5, 0.13), (5.25, 0.11), (5.6, 0.2)] if level == 1 else [(PLATFORM, 0.14), (5.6, 0.14)]
        for x in COLUMNS:
            structure.add(CAST if abs(x) < HALF_LENGTH - 1 else PALE_CAST, upright(x, 0, profile, (8, 4)[level - 1], 0.03 if level == 1 else 0))
        return
    profile = [
        (PLATFORM, 0.232), (0.62, 0.232), (0.65, 0.222), (0.665, 0.208), (1.13, 0.208), (1.15, 0.226), (1.21, 0.228),
        (1.225, 0.215), (1.25, 0.19), (1.265, 0.186), (1.28, 0.196), (1.305, 0.2), (1.33, 0.196), (1.345, 0.186), (1.39, 0.158),
        (1.45, 0.14), (1.53, 0.133), (1.6, 0.132), (1.61, 0.148), (1.645, 0.15), (1.66, 0.134), (1.8, 0.134),
        (1.81, 0.148), (1.845, 0.148), (1.855, 0.128), (4.74, 0.112), (4.755, 0.13), (4.785, 0.13),
        (4.8, 0.113), (4.98, 0.113), (4.995, 0.128), (5.025, 0.128), (5.04, 0.116), (5.17, 0.116), (5.185, 0.132),
        (5.215, 0.132), (5.23, 0.124), (5.36, 0.13), (5.46, 0.155), (5.5, 0.175),
    ]  # fmt: skip
    for index, x in enumerate(COLUMNS):
        paint = CAST if abs(x) < HALF_LENGTH - 1 else PALE_CAST
        structure.add(paint, upright(x, 0, profile, 8, 0.022))
        structure.add(paint, box((x - 0.2, x + 0.2), (-0.16, 0.16), (5.5, 5.6)))
        # Fluted bands: upright fillets on each side.
        for low, high, radius in ((1.655, 1.805, 0.134), (5.035, 5.175, 0.116)):
            flat = radius * math.cos(math.pi / 8)
            for face in range(8):
                angle = math.pi / 4 * face
                out, along = (math.cos(angle), math.sin(angle)), (-math.sin(angle), math.cos(angle))
                for shift in (-0.036, -0.012, 0.012, 0.036) if low < 2 else (-0.03, 0, 0.03):
                    centre = [out[axis] * flat + along[axis] * shift * radius / 0.134 for axis in (0, 1)]
                    structure.add(paint, beam((x + centre[0], centre[1], low), (x + centre[0], centre[1], high), 0.011, 0.014, (*along, 0)))
        # Leaf brackets of the capital.
        for side in (-1, 1):
            leaf = [(0.09, 5.2), (0.13, 5.22), (0.16, 5.3), (0.2, 5.4), (0.27, 5.47), (0.33, 5.5), (0.33, 5.58), (0.09, 5.58)]
            structure.add(paint, prism("b", [(x + side * across, height) for across, height in leaf], (-0.055, 0.055)))
            structure.add(paint, prism("x", [(side * across * 0.75, height) for across, height in leaf], (x - 0.045, x + 0.045)))
        for height in (2.45, 3.3, 4.2):
            radius = 0.128 - (height - 1.855) * 0.0055 + 0.004
            structure.add("galvanised_steel", upright(x, 0, [(height, radius), (height + 0.018, radius)], 8, 0.022))
        column_equipment(structure, x, 1 if index % 2 else -1, floodlight=index % 2 == 0)


def column_equipment(structure, x, side, floodlight):
    """Loudspeaker on its plate, with its cable, and a floodlight on every other column."""
    conduit = [(x + 0.1, side * 0.085, height) for height in (1.95, 5.15)]
    structure.add("galvanised_steel", round_bar(*conduit, 0.011, 6))
    face = side * 0.13
    structure.add("galvanised_steel", box((x - 0.06, x + 0.3), (face, face + side * 0.006), (2.86, 3.04)))
    structure.add("loudspeaker", box((x - 0.05, x + 0.04), (face, face + side * 0.05), (2.9, 3.0)))
    front = (0, side, 0)
    centre = (x + 0.17, face, 2.95)
    structure.add("loudspeaker", turned(centre, (centre[0], face + side * 0.09, 2.95), [(0, 0.07), (0.6, 0.088), (0.9, 0.092), (1, 0.088)], 16))
    structure.add("loudspeaker_mesh", dome((centre[0], face + side * 0.088, 2.95), front, 0.074, 0.02, 16, 2))
    if floodlight:
        arm = [(x, side * 0.1, 4.62), (x, side * 0.32, 4.62), (x, side * 0.42, 4.56)]
        structure.add("lamp_housing", pipe(arm, 0.025, 8))
        high_bay_light(structure, (x, side * 0.42, 4.33))


def high_bay_light(structure, centre):
    """Old round floodlight: a metal bowl over a glass dome."""
    x, b, height = centre
    bowl = [(height, 0.185), (height + 0.015, 0.2), (height + 0.05, 0.2), (height + 0.1, 0.185), (height + 0.17, 0.13), (height + 0.21, 0.07), (height + 0.27, 0.06), (height + 0.28, 0.03)]
    structure.add("lamp_housing", upright(x, b, bowl, 12))
    structure.add("lamp_glass", dome((x, b, height + 0.002), (0, 0, -1), 0.17, 0.09, 12, 3))


def arch_height(x):
    """Underside of the beam over the columns: one arch from each column to the next."""
    after = next((column for column in COLUMNS if column >= x - 1e-6), COLUMNS[-1])
    before = max((column for column in COLUMNS if column <= x + 1e-6), default=COLUMNS[0])
    if after == before or abs(x) > HALF_LENGTH:
        return ARCH_FOOT
    share = abs(2 * (x - before) / (after - before) - 1)
    return ARCH_CROWN - (ARCH_CROWN - ARCH_FOOT) * share**2.4


def valley_beam(structure, level):
    """Riveted beam over the columns: a web with rounded slots, arched between them, under a box girder."""
    length = (-HALF_LENGTH, HALF_LENGTH)
    if level == 2:
        structure.add(GREEN, box(length, (-0.11, 0.11), (7.05, 7.4)))
        structure.add(GREEN, box(length, (-0.05, 0.05), (6.1, 7.05)))
        return
    if level == 1:
        structure.add(GREEN, box(length, (-0.11, 0.11), (WEB_TOP - 0.03, GIRDER_TOP)))
    else:
        structure.add(GREEN, rolled((length[0], 0, GIRDER_TOP), (length[1], 0, GIRDER_TOP), i_section(0.24, GIRDER_TOP - WEB_TOP + 0.03, 0.016, 0.07)))
    steps = 10 if level == 0 else 5
    for x, following in zip(TRUSSES, TRUSSES[1:]):
        bottom = [(x + BAY * step / steps, arch_height(x + BAY * step / steps)) for step in range(steps + 1)]
        slots, pitch = [], 0.148
        for middle in (x + 0.13 + 0.92, following - 0.13 - 0.92):
            for index in range(12):
                centre = middle + (index - 5.5) * pitch
                slots.append(slot(centre, 0.041, max(arch_height(centre - 0.04), arch_height(centre + 0.04)) + 0.13, 7.0, 3 if level == 0 else 2))
        structure.add(GREEN, prism("b", [*bottom, (following, WEB_TOP), (x, WEB_TOP)], (-0.01, 0.01), slots))
        path = [(position, 0, height) for position, height in bottom]
        tee = [(0, -0.1), (0.014, -0.1), (0.014, -0.024), (0.085, -0.024), (0.085, 0.024), (0.014, 0.024), (0.014, 0.1), (0, 0.1)]
        structure.add(GREEN, moulding(path, tee, (0, -1, 0)))
        structure.add(GREEN, box((x - 0.12, x + 0.12), (-0.09, 0.09), (arch_height(x), WEB_TOP)))
        centre = x + BAY / 2
        structure.add(GREEN, box((centre - 0.045, centre + 0.045), (-0.035, 0.035), (arch_height(centre) + 0.01, WEB_TOP)))
        if level:
            continue
        for side in (-1, 1):
            facing = (0, side, 0)
            for (x0, h0), (x1, h1) in zip(bottom, bottom[1:]):
                structure.add(GREEN, *rivets((x0, side * 0.024, h0 + 0.05), (x1, side * 0.024, h1 + 0.05), facing, 0.216))
            structure.add(GREEN, *rivets((x + 0.12, side * 0.01, 7.045), (following - 0.12, side * 0.01, 7.045), facing, 0.216))
            for height in (WEB_TOP + 0.03, GIRDER_TOP - 0.07):
                structure.add(GREEN, *rivets((x, side * 0.035, height), (following, side * 0.035, height), facing, 0.216))
            for edge in (-0.085, 0.085):
                structure.add(GREEN, *rivets((x + edge, side * 0.09, arch_height(x) + 0.08), (x + edge, side * 0.09, WEB_TOP - 0.03), facing, 0.15))
            structure.add(GREEN, *rivets((centre, side * 0.035, arch_height(centre) + 0.12), (centre, side * 0.035, WEB_TOP - 0.03), facing, 0.15))
    structure.add(GREEN, box((HALF_LENGTH - 0.13, HALF_LENGTH), (-0.09, 0.09), (5.6, WEB_TOP)))


def verge(structure, end, side, level):
    """Red board with a scalloped edge, under a zinc capping."""
    x = end * HALF_LENGTH
    edge = lambda b: RIDGE - abs(abs(b) - SPAN / 2) * SLOPE + 0.02
    ridge = side * SPAN / 2
    face = x + end * 0.27
    depth = sorted((face, face + end * 0.03))
    for near, far in ((side * 0.02, ridge), (ridge, side * (SPAN + (-0.05 if side > 0 else 0.35)))):
        corners = [(near, edge(near)), (far, edge(far))]
        if level:
            structure.add("painted_steel_red", prism("x", corners + [(b, height - 0.36) for b, height in reversed(corners)], depth))
        else:
            count = round(abs(far - near) / 0.15)
            pitch = (far - near) / count
            tongue = [(0.04, 0.34), (0.14, 0.41), (0.86, 0.41), (0.96, 0.34)]
            lower = [(near + pitch * (index + share), edge(near + pitch * (index + share)) - drop)
                     for index in range(count) for share, drop in tongue]  # fmt: skip
            holes = [arc((near + pitch * (index + 0.5), edge(near + pitch * (index + 0.5)) - 0.33), 0.02, 0, 270, 3) for index in range(count)]
            structure.add("painted_steel_red", prism("x", corners + lower[::-1], depth, holes))
        if level < 2:
            cap = [(b, height + 0.1) for b, height in corners] + [(b, height - 0.03) for b, height in reversed(corners)]
            structure.add("zinc", prism("x", cap, sorted((face - end * 0.35, face + end * 0.08))))


def gable(structure, end, side, level):
    """Slotted beam and open fins that close the top of each opening."""
    x = end * HALF_LENGTH
    near, far = sorted((side * 0.1, side * WALL_FACE[side]))
    low, high = 6.75, 7.5
    rafter = lambda b: roof_height(b) - 0.42
    ridge = side * SPAN / 2
    verge(structure, end, side, level)
    wall = side * (SPAN - 0.3)
    if level == 2:
        structure.add(PALE, box((x - 0.06, x + 0.06), (near, far), (low, high)))
        for index in range(1, 6):
            b = near + (far - near) * index / 6
            if rafter(b) > high + 0.2:
                structure.add(PALE, box((x - 0.04, x + 0.04), (b - 0.09, b + 0.09), (high, rafter(b))))
        return

    # Beam: a web with rounded slots, deeper at both ends, between angles.
    width = far - near
    haunch = lambda b: 0.3 * max(0, 1 - min(b - near, far - b) / 1.4) ** 2
    stations = [near + width * share for share in (0, 0.02, 0.04, 0.06, 0.085, 0.5, 0.915, 0.94, 0.96, 0.98, 1)]
    bottom = [(b, low - haunch(b)) for b in stations]
    panels = 8
    slots = [slot(near + width * (panel + (index + 1) / 7) / panels, 0.055, low + 0.115, high - 0.105, 4 if level == 0 else 2)
             for panel in range(panels) for index in range(6)]  # fmt: skip
    structure.add(PALE, prism("x", [*bottom, (far, high), (near, high)], (x - 0.008, x + 0.008), slots))
    structure.add(PALE, box((x - 0.1, x + 0.1), (near, far), (high - 0.012, high)))
    structure.add(PALE, *(box((x + face * 0.008, x + face * 0.02), (near, far), (high - 0.09, high - 0.01)) for face in (-1, 1)))
    tee = [(0, -0.1), (0.012, -0.1), (0.012, -0.02), (0.08, -0.02), (0.08, 0.02), (0.012, 0.02), (0.012, 0.1), (0, 0.1)]
    structure.add(PALE, moulding([(x, *point) for point in bottom], tee, (1, 0, 0)))
    for panel in range(panels + 1):
        b = near + width * panel / panels
        structure.add(PALE, box((x - 0.045, x + 0.045), (b - 0.035, b + 0.035), (low - haunch(min(max(b, near), far)), high - 0.01)))
    if level == 0:
        for face in (-1, 1):
            facing = (face, 0, 0)
            plane = x + face * 0.02
            for (b0, h0), (b1, h1) in zip(bottom, bottom[1:]):
                structure.add(PALE, *rivets((plane, b0, h0 + 0.048), (plane, b1, h1 + 0.048), facing, 0.2))
            structure.add(PALE, *rivets((plane, near, high - 0.05), (plane, far, high - 0.05), facing, 0.2))
            for panel in range(panels + 1):
                b = near + width * panel / panels
                structure.add(PALE, *rivets((x + face * 0.045, b, low + 0.1), (x + face * 0.045, b, high - 0.1), facing, 0.16))

    count = 16
    spacing = width / count
    for index in range(count):
        b = near + spacing * index
        if index and rafter(b) > high:
            structure.add(PALE, box((x - 0.035, x + 0.035), (b - 0.008, b + 0.008), (high, rafter(b))), box((x - 0.008, x + 0.008), (b - 0.035, b + 0.035), (high, rafter(b))))
            if index % 2 == 0 and level == 0:
                fin(structure, x, end, b, high, rafter(b))
        # Round head between two fins.
        left, right = b + 0.03, b + spacing - 0.03
        radius = (right - left) / 2
        crown = min(rafter(left), rafter(right)) - 0.1
        if crown - radius * 0.9 < high:
            continue
        head = [((left + right) / 2 + (across - (left + right) / 2), height) for across, height in
                arc(((left + right) / 2, crown - radius), radius, 0, 180, 10 if level == 0 else 5)]  # fmt: skip
        structure.add(PALE, prism("x", [(right, rafter(right)), *head, (left, rafter(left))][::-1], (x - 0.008, x + 0.008)))
        if level == 0:
            path = [(x, *point) for point in head[::-1]]
            structure.add(PALE, moulding(path, [(0, -0.04), (0.01, -0.04), (0.01, 0.04), (0, 0.04)], (1, 0, 0)))
    for start, stop in ((0, ridge), (ridge, wall)):
        line = [(x, b, roof_height(b) - 0.3) for b in (start, stop)]
        structure.add(GREEN, rolled(*line, i_section(0.16, 0.26, 0.014, 0.014)) if level == 0 else beam(*line, 0.14, 0.22))
        if level == 0:
            for face in (-1, 1):
                for drop in (0.34, 0.5):
                    structure.add(GREEN, *rivets(*((x + face * 0.007, b, roof_height(b) - drop) for b in (start, stop)), (face, 0, 0), 0.2, 0.015))
    if level == 0:
        for height in (8.35, 9.3):
            reach = (roof_height(ridge) - 0.42 - height) / SLOPE
            structure.add(PALE, round_bar((x, ridge - min(reach, SPAN / 2 - 0.2), height), (x, ridge + min(reach, SPAN / 2 - 0.4), height), 0.013, 6))


def fin(structure, x, end, b, low, top):
    """Stiffening plate behind a mullion, wide at its foot, with two holes."""
    height = min(top - low - 0.05, 1.9)
    inwards = lambda depth: x - end * (0.03 + depth)
    edge = [(0.36, 0), (0.33, 0.12), (0.27, 0.5), (0.2, 0.55), (0.21, 0.62), (0.13, 0.95), (0.06, 1)]
    outline = [(inwards(0), low)] + [(inwards(depth), low + height * share) for depth, share in edge] + [(inwards(0), low + height)]
    holes = [arc((inwards(depth), low + height * share), radius, 0, 324, 9) for depth, share, radius in ((0.17, 0.12, 0.07), (0.14, 0.32, 0.05))]
    structure.add(PALE, prism("b", outline, (b - 0.006, b + 0.006), holes if height > 0.7 else ()))


def north_arcade(structure, level):
    """Masonry wall with 25 open arches, ochre inside and grey outside."""
    inside, outside = NORTH_WALL, NORTH_WALL - WALL_THICKNESS
    middle = (inside + outside) / 2
    across, top = (-HALF_LENGTH, HALF_LENGTH), EAVE - 0.25
    outline = [(across[0], -0.3), (across[1], -0.3), (across[1], top), (across[0], top)]
    half_width, crown, frame = 0.925, 4.75, 0.37
    steps = (16, 8, 3)[level]
    overlap = frame - 0.05 if level < 2 else 0
    holes = [arched(x, half_width + overlap, PLATFORM, crown + overlap, steps) for x in ARCHES]
    structure.add("render_ochre", prism("b", outline, (middle if level < 2 else outside, inside), holes))
    if level < 2:
        structure.add("render_grey", prism("b", outline, (outside, middle), holes))
    if level:
        structure.add("carved_limestone", box((-HALF_LENGTH - 0.1, HALF_LENGTH + 0.1), (outside - 0.3, middle), (top - 0.35, top)))
    else:
        cornice = [(middle, top - 0.5), (outside - 0.04, top - 0.5), (outside - 0.04, top - 0.4), (outside - 0.09, top - 0.36), (outside - 0.1, top - 0.28),
                   (outside - 0.16, top - 0.22), (outside - 0.26, top - 0.18), (outside - 0.26, top - 0.08), (outside - 0.3, top - 0.05), (outside - 0.3, top), (middle, top)]  # fmt: skip
        structure.add("carved_limestone", prism("x", cornice, (-HALF_LENGTH - 0.1, HALF_LENGTH + 0.1)))
    for end in (-1, 1):
        end_pier(structure, end, outside, inside, top, level)
    if level == 2:
        return
    for x in ARCHES:
        opening = (x, half_width, PLATFORM, crown)
        structure.add("carved_grey_stone", prism("b", arch_ring(x, half_width, PLATFORM, crown, frame, steps), (outside - 0.05, inside + 0.045)))
        if level == 0:
            # Stepped mouldings of the frame, and the stones on which the arch springs.
            structure.add("carved_grey_stone", arch_moulding("b", inside + 0.04, 1, opening, frame_profile(frame), steps))
            structure.add("carved_grey_stone", arch_moulding("b", outside - 0.045, -1, opening, frame_profile(frame), steps // 2))
            for side in (-1, 1):
                edges = sorted((x + side * (half_width - 0.012), x + side * (half_width + frame + 0.02)))
                structure.add("carved_grey_stone", box(edges, (outside - 0.09, inside + 0.095), (crown - half_width - 0.1, crown - half_width + 0.05)))
    if level:
        structure.add("carved_limestone", box(across, (inside - 0.1, inside + 0.05), (5.5, 7.5)))
    else:
        structure.add("carved_limestone", prism("x", [(inside + out, height) for out, height in entablature_profile(5.5, 7.52)], across))
    for index in range(26):
        start = -HALF_LENGTH if index == 0 else ARCHES[index - 1] + half_width + frame
        end = HALF_LENGTH if index == 25 else ARCHES[index] - half_width - frame
        if level:
            structure.add("carved_limestone", box((start, end), (inside - 0.1, inside + 0.05), (PLATFORM - 0.1, 1.25)))
        else:
            structure.add("carved_limestone", prism("x", [(inside + out, height) for out, height in plinth_profile(PLATFORM - 0.1, 1.25)], (start, end)))
            structure.add("carved_limestone", box((start, end), (outside - 0.05, outside + 0.1), (-0.3, 1.0)))
    for bay in CLOSED_BAYS:
        joinery(structure, ARCHES[bay], half_width, crown, middle, steps, level)
    if level == 0:
        wall_equipment(structure)


def end_pier(structure, end, outside, inside, top, level):
    x = end * HALF_LENGTH
    pier = sorted((x - end * 0.75, x + end * 0.1))
    capital = sorted((x - end * 0.85, x + end * 0.3))
    if level:
        structure.add("carved_limestone", box(pier, (outside - 0.1, inside + 0.1), (-0.3, top - 0.3)))
        if level < 2:
            structure.add("carved_limestone", box(capital, (outside - 0.4, inside + 0.15), (top - 0.3, top)))
            structure.add("carved_limestone", box(capital, (outside - 0.2, inside + 0.15), (top - 1.0, top - 0.85)))
        return
    # Dressed blocks, with an open joint between them.
    heights = [-0.3, 0.55, 1.05, 1.55, 2.05, 2.55, 3.05, 3.55, 4.05, 4.55, 5.05, 5.55, 6.05, top - 0.95]
    for index, (low, high) in enumerate(zip(heights, heights[1:])):
        grow = 0.05 if index == 0 else 0
        structure.add("carved_limestone", box((pier[0] - grow, pier[1] + grow), (outside - 0.1 - grow, inside + 0.1 + grow), (low, high)))
    for low, high, grow in ((top - 1.0, top - 0.95, 0.04), (top - 0.95, top - 0.88, 0.08), (top - 0.88, top - 0.82, 0.04), (top - 0.82, top - 0.36, 0),
                            (top - 0.36, top - 0.28, 0.05), (top - 0.28, top - 0.2, 0.12), (top - 0.2, top - 0.06, 0.22), (top - 0.06, top + 0.02, 0.27)):  # fmt: skip
        structure.add("carved_limestone", box((pier[0] - grow, pier[1] + grow), (outside - 0.1 - grow, inside + 0.1 + min(grow, 0.12)), (low, high)))


def wall_equipment(structure):
    """Floodlights, cables and their clips on both walls, above the arches."""
    for direction in (-1, 1):
        face = direction * (WALL_FACE[direction])
        inwards = -direction
        for height, radius in ((5.4, 0.014), (5.35, 0.01)):
            line = face + inwards * 0.03
            for x in TRUSSES[:-1]:
                structure.add("galvanised_steel", round_bar((x + 0.13, line, height), (x + BAY - 0.13, line, height), radius, 6))
        for x in ARCHES:
            for shift in (-1.2, 0, 1.2):
                structure.add("galvanised_steel", box((x + shift - 0.012, x + shift + 0.012), (face, face + inwards * 0.048), (5.31, 5.425)))
        for x in ARCHES[1::2]:
            arm = [(x, face, 6.32), (x, face + inwards * 0.3, 6.36), (x, face + inwards * 0.38, 6.3)]
            structure.add("lamp_housing", pipe(arm, 0.022, 8), box((x - 0.07, x + 0.07), (face, face + inwards * 0.16), (6.24, 6.4)))
            high_bay_light(structure, (x, face + inwards * 0.38, 6.05))


def joinery(structure, x, half_width, crown, plane, steps, level):
    left, right, springing = x - half_width, x + half_width, crown - half_width
    structure.add("glass", prism("b", arched(x, half_width, PLATFORM, crown, steps), (plane - 0.01, plane + 0.01)))
    bar = lambda across, heights, thickness: structure.add("joinery", box(across, (plane - thickness, plane + thickness), heights))
    bar((left, right), (PLATFORM, PLATFORM + 1.05), 0.035)
    bar((left, right), (springing - 0.5, springing), 0.05)
    bar((x - 0.07, x + 0.07), (PLATFORM, springing), 0.05)
    for offset in (-half_width / 2, half_width / 2):
        bar((x + offset - 0.02, x + offset + 0.02), (PLATFORM + 1.05, crown - 0.13), 0.03)
    if level:
        return
    structure.add("joinery", prism("b", arch_ring(x, half_width - 0.08, PLATFORM, crown - 0.08, 0.08, steps), (plane - 0.05, plane + 0.05)))
    for height in (2.05, 2.55, 3.05, crown - 0.45):
        bar((left, right), (height - 0.015, height + 0.015), 0.028)
    for side in (-1, 1):
        for shift in (0.29, 0.69):
            centre = x + side * shift
            for face in (-1, 1):
                structure.add("joinery", box((centre - 0.13, centre + 0.13), (plane + face * 0.034, plane + face * 0.05), (PLATFORM + 0.2, PLATFORM + 0.9)))


def shed(level):
    structure = Structure("sete_train_shed", level)
    roofs(structure, level)
    if level < 2:
        purlins(structure, level)
        for x in TRUSSES:
            for side in (-1, 1):
                truss(structure, x, side, level)
    columns(structure, level)
    valley_beam(structure, level)
    for end in (-1, 1):
        for side in (-1, 1):
            gable(structure, end, side, level)
    north_arcade(structure, level)
    start, end = structure.extent("x")
    assert abs(end - start - 98.7) < 0.9, f"length is {end - start}, BD TOPO gives 98.7 m"
    return structure.assembly()


MODELS = {"sete_train_shed": shed}
