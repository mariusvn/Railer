"""Train shed of Sète station: two gabled spans over the four tracks. Sources and confidence: REFERENCES.md.

`b` is measured from the row of columns between the two spans, positive towards the passenger building, whose
wall carries the southern span. `h` 0 is the top of the rail.
"""

from pathlib import Path

from cad import export, model

from structure_shapes import (
    Structure, arc, arch_ring, arched, beam, box, prism, round_bar, upright,
)  # fmt: skip

RAW_EXPORTS = Path(__file__).resolve().parents[3] / "build/cad"

BAY = 3.928
HALF_LENGTH = 12.5 * BAY
ROOF_END = HALF_LENGTH + 0.25
SPAN = 16.6
PLATFORM = 0.55
EAVE, RIDGE = 7.78, 11.1
SLOPE = (RIDGE - EAVE) / (SPAN / 2)
ROOFLIGHT_HALF_WIDTH, ROOFLIGHT_HALF_LENGTH = 2.95, 10 * BAY
TRUSSES = [BAY * (index - 12.5) for index in range(26)]
# Two columns stand one bay apart in the middle, the others two bays apart.
COLUMNS = [side * BAY * (0.5 + 2 * index) for side in (-1, 1) for index in range(7)]
NORTH_WALL = -SPAN + 0.35
# Faces that carry the brackets: the arcade to the north, the passenger building to the south.
WALL_FACE = {-1: SPAN - 0.35, 1: SPAN - 0.05}
WALL_THICKNESS = 0.8
# Bays of the north arcade, counted from the west end, that are closed by joinery.
CLOSED_BAYS = (15, 16)
GREEN, PALE = "painted_steel_green", "painted_steel_pale_green"


def is_column(x):
    return any(abs(x - column) < 0.01 for column in COLUMNS)


def roof_height(b):
    """Height of the top of the roof, `b` from -SPAN to SPAN."""
    from_ridge = abs(abs(b) - SPAN / 2)
    return RIDGE - from_ridge * SLOPE


def roofs(structure, level):
    thickness = 0.1
    for side in (-1, 1):
        ridge = side * SPAN / 2
        for direction in (-1, 1):
            def sheet(material, near, far, across):
                points = [(ridge + direction * offset, RIDGE - offset * SLOPE) for offset in (near, far)]
                outline = points + [(b, height - thickness) for b, height in reversed(points)]
                structure.add(material, prism("x", outline, across))

            eave = SPAN / 2
            if side * direction > 0:
                eave += 0.15 if side > 0 else 0.35
            sheet("roof_sheet", ROOFLIGHT_HALF_WIDTH, eave, (-ROOF_END, ROOF_END))
            for end in (-1, 1):
                sheet("roof_sheet", 0, ROOFLIGHT_HALF_WIDTH, sorted((end * ROOFLIGHT_HALF_LENGTH, end * ROOF_END)))
            sheet("rooflight", 0, ROOFLIGHT_HALF_WIDTH, (-ROOFLIGHT_HALF_LENGTH, ROOFLIGHT_HALF_LENGTH))
        if level < 2:
            structure.add("zinc", prism("x", [(ridge - 0.3, RIDGE - 0.1), (ridge, RIDGE + 0.05), (ridge + 0.3, RIDGE - 0.1)],
                                        (-ROOF_END, ROOF_END)))  # fmt: skip
    # Gutter between the shed and the roof of the passenger building.
    structure.add("zinc", box((-HALF_LENGTH, HALF_LENGTH), (SPAN - 0.1, SPAN + 0.4), (EAVE - 0.3, EAVE - 0.06)))
    if level < 2:
        structure.add("zinc", box((-ROOF_END, ROOF_END), (-0.25, 0.25), (EAVE - 0.35, EAVE - 0.02)))


def purlins(structure, level):
    length = (-HALF_LENGTH, HALF_LENGTH)
    offsets = (0, 1.45, 2.9, 4.3, 5.7, 7.1) if level == 0 else (0, 2.9, 5.7)
    for side in (-1, 1):
        for offset in offsets:
            for direction in (-1, 1) if offset else (1,):
                top = RIDGE - offset * SLOPE - 0.1
                centre = side * SPAN / 2 + direction * offset
                structure.add(GREEN, box(length, (centre - 0.05, centre + 0.05), (top - 0.16, top)))


def truss(structure, x, side, level):
    """Rafters, trussed by struts and tie rods, on brackets."""
    ridge = side * SPAN / 2
    top = lambda offset: RIDGE - offset * SLOPE - 0.4
    peak = (x, ridge, top(0))
    for direction in (-1, 1):
        at_wall = direction == side
        reach = WALL_FACE[side] - SPAN / 2 if at_wall else SPAN / 2 - 0.12
        foot = (x, ridge + direction * reach, top(reach))
        structure.add(GREEN, beam(peak, foot, 0.13, 0.28))
        if level == 0:
            middle = SPAN / 4
            strut_top = (x, ridge + direction * middle, top(middle) - 0.1)
            strut_foot = (x, ridge + direction * (middle - 0.32), top(middle) - 0.95)
            structure.add(GREEN, beam(strut_top, strut_foot, 0.07, 0.07))
            for start, end in ((foot, strut_foot), (peak, strut_foot)):
                structure.add(GREEN, round_bar(start, end, 0.022, 3))
            if direction > 0:
                mirrored = (x, ridge - (strut_foot[1] - ridge), strut_foot[2])
                structure.add(GREEN, round_bar(strut_foot, mirrored, 0.022, 3))
        bracket(structure, x, ridge, direction, at_wall, foot, level)


def bracket(structure, x, ridge, direction, at_wall, foot, level):
    """Curved bracket under the foot of a rafter, on a wall post or on the beam over the columns."""
    plane = direction * WALL_FACE[direction] if at_wall else ridge + direction * (SPAN / 2 - 0.1)
    bottom = 5.35 if at_wall else 5.8
    if level == 0:
        steps = 4
        curve = arc((plane - direction * 1.15, bottom), 1.15, 0 if direction > 0 else 180, 75 if direction > 0 else 105, steps)
        for start, end in zip(curve, curve[1:]):
            structure.add(GREEN, beam((x, *start), (x, *end), 0.07, 0.09))
    if at_wall:
        inside = plane - direction * 0.18
        structure.add(GREEN, box((x - 0.08, x + 0.08), sorted((plane, inside)), (bottom - 0.25, foot[2] + 0.05)))
        if is_column(x) and abs(x) < HALF_LENGTH - 1 and level < 2:
            structure.add(GREEN, round_bar((x, inside, PLATFORM), (x, inside, bottom), 0.07, 6 if level == 0 else 4))


def columns(structure, level):
    """Slender cast columns on octagonal pedestals."""
    profiles = [
        [(PLATFORM, 0.22), (0.63, 0.22), (0.66, 0.19), (1.07, 0.19), (1.10, 0.23), (1.17, 0.23), (1.26, 0.15),
         (1.48, 0.13), (1.51, 0.155), (1.61, 0.155), (1.64, 0.125), (4.65, 0.105), (4.7, 0.14), (4.8, 0.14),
         (4.85, 0.11), (5.25, 0.12), (5.5, 0.22), (5.6, 0.22)],
        [(PLATFORM, 0.21), (1.2, 0.21), (1.5, 0.13), (5.25, 0.11), (5.6, 0.22)],
        [(PLATFORM, 0.14), (5.6, 0.14)],
    ]  # fmt: skip
    for x in COLUMNS:
        structure.add(GREEN if abs(x) < HALF_LENGTH - 1 else PALE, upright(x, 0, profiles[level], (8, 6, 4)[level]))


def valley_beam(structure, level):
    """Slotted beam over the columns, arched between them."""
    length = (-HALF_LENGTH, HALF_LENGTH)
    structure.add(GREEN, box(length, (-0.11, 0.11), (7.05, 7.4)))
    if level == 2:
        structure.add(GREEN, box(length, (-0.05, 0.05), (6.1, 7.05)))
        return
    for x, following in zip(TRUSSES, TRUSSES[1:]):
        haunch = lambda position: 0.52 if is_column(position) else 0.12
        low, high = 6.12 - haunch(x), 6.12 - haunch(following)
        boom = [(x, low), (x + 0.45, low + 0.55 * haunch(x)), (x + 1.2, 6.12), (following - 1.2, 6.12),
                (following - 0.45, high + 0.55 * haunch(following)), (following, high)]  # fmt: skip
        for (x0, h0), (x1, h1) in zip(boom, boom[1:]):
            structure.add(GREEN, beam((x0, 0, h0), (x1, 0, h1), 0.2, 0.13))
        structure.add(GREEN, box((x - 0.13, x + 0.13), (-0.09, 0.09), (low, 7.1)))
        count = 18 if level == 0 else 3
        for index in range(1, count):
            position = x + BAY * index / count
            width = 0.09 if index == count / 2 else 0.045
            bottom = next(h0 + (h1 - h0) * (position - x0) / (x1 - x0)
                          for (x0, h0), (x1, h1) in zip(boom, boom[1:]) if x0 <= position <= x1)  # fmt: skip
            structure.add(GREEN, box((position - width, position + width), (-0.02, 0.02), (bottom, 7.08)))
    structure.add(GREEN, box((HALF_LENGTH - 0.13, HALF_LENGTH), (-0.09, 0.09), (5.6, 7.1)))


def gable(structure, end, side, level):
    """Slotted beam and open fins that close the top of each opening."""
    x = end * HALF_LENGTH
    near, far = sorted((side * 0.1, side * WALL_FACE[side]))
    low, high = 6.75, 7.5
    rafter = lambda b: roof_height(b) - 0.42
    edge = lambda b: roof_height(b) + 0.02
    ridge = side * SPAN / 2
    outer = side * (SPAN + (-0.05 if side > 0 else 0.35))
    verge = [(0, edge(0)), (ridge, edge(ridge)), (outer, edge(outer))]
    if side < 0:
        verge[2] = (outer, RIDGE - (abs(outer) - SPAN / 2) * SLOPE + 0.02)
    face = x + end * 0.27
    lower = [(b, height - 0.36) for b, height in reversed(verge)]
    structure.add("painted_steel_red", prism("x", verge + lower, sorted((face, face + end * 0.05))))
    if level < 2:
        cap = [(b, height + 0.1) for b, height in verge] + [(b, height - 0.03) for b, height in reversed(verge)]
        structure.add("zinc", prism("x", cap, sorted((face - end * 0.35, face + end * 0.1))))
    if level == 2:
        structure.add(PALE, box((x - 0.06, x + 0.06), (near, far), (low, high)))
        for index in range(1, 6):
            b = near + (far - near) * index / 6
            if rafter(b) > high + 0.2:
                structure.add(PALE, box((x - 0.04, x + 0.04), (b - 0.09, b + 0.09), (high, rafter(b))))
        return
    for bottom, top in ((low, low + 0.13), (high - 0.13, high)):
        structure.add(PALE, box((x - 0.1, x + 0.1), (near, far), (bottom, top)))
    panels = 8
    for panel in range(panels):
        start = near + (far - near) * panel / panels
        width = (far - near) / panels
        structure.add(PALE, box((x - 0.05, x + 0.05), (start - 0.08, start + 0.08), (low, high)))
        for index in range(1, 8 if level == 0 else 1):
            b = start + width * index / 7.6 + 0.04
            structure.add(PALE, box((x - 0.02, x + 0.02), (b - 0.05, b + 0.05), (low + 0.1, high - 0.1)))
    count = 16 if level == 0 else 8
    spacing = (far - near) / count
    material = GREEN if level == 0 else PALE
    for index in range(count):
        b = near + spacing * index
        if index and rafter(b) > high:
            half = 0.10 if index % 2 == 0 else 0.045
            structure.add(PALE, prism("x", [(b - half, high), (b + half, high), (b + half * 0.45, rafter(b)),
                                            (b - half * 0.45, rafter(b))], (x - 0.05, x + 0.05)))  # fmt: skip
        if level:
            continue
        # Round head between two fins.
        left, right = b + 0.06, b + spacing - 0.06
        radius = (right - left) / 2
        crown = min(rafter(left), rafter(right)) - 0.12
        if crown - radius < high:
            continue
        head = arc(((left + right) / 2, crown - radius), radius, 0, 180, 5)
        structure.add(material, prism("x", [(right, rafter(right)), *head, (left, rafter(left))][::-1], (x - 0.03, x + 0.03)))
    structure.add(GREEN, beam((x, 0, rafter(0)), (x, ridge, rafter(ridge)), 0.14, 0.22))
    structure.add(GREEN, beam((x, ridge, rafter(ridge)), (x, side * (SPAN - 0.3), rafter(side * (SPAN - 0.3))), 0.14, 0.22))


def north_arcade(structure, level):
    """Masonry wall with 25 open arches, ochre inside and grey outside."""
    inside, outside = NORTH_WALL, NORTH_WALL - WALL_THICKNESS
    middle = (inside + outside) / 2
    across, top = (-HALF_LENGTH, HALF_LENGTH), EAVE - 0.25
    outline = [(across[0], -0.3), (across[1], -0.3), (across[1], top), (across[0], top)]
    half_width, crown, frame = 0.925, 4.75, 0.37
    steps = (16, 5, 3)[level]
    arches = [BAY * (index - 12) for index in range(25)]
    overlap = frame - 0.05 if level < 2 else 0
    holes = [arched(x, half_width + overlap, PLATFORM, crown + overlap, steps) for x in arches]
    structure.add("render_ochre", prism("b", outline, (middle if level < 2 else outside, inside), holes))
    if level < 2:
        structure.add("render_grey", prism("b", outline, (outside, middle), holes))
    structure.add("limestone", box((-HALF_LENGTH - 0.1, HALF_LENGTH + 0.1), (outside - 0.3, middle), (top - 0.35, top)))
    for end in (-1, 1):
        x = end * HALF_LENGTH
        pier = sorted((x - end * 0.75, x + end * 0.1))
        structure.add("limestone", box(pier, (outside - 0.1, inside + 0.1), (-0.3, top - 0.3)))
        if level < 2:
            capital = sorted((x - end * 0.85, x + end * 0.3))
            structure.add("limestone", box(capital, (outside - 0.4, inside + 0.15), (top - 0.3, top)))
            structure.add("limestone", box(capital, (outside - 0.2, inside + 0.15), (top - 1.0, top - 0.85)))
    if level == 2:
        return
    for x in arches:
        structure.add("grey_stone", prism("b", arch_ring(x, half_width, PLATFORM, crown, frame, steps), (outside - 0.05, inside + 0.06)))
    layers = [(5.5, 7.5, 0.05), (5.5, 5.62, 0.1), (6.0, 6.08, 0.09), (6.55, 6.68, 0.14)]
    for bottom, height, proud in layers if level == 0 else layers[:1]:
        structure.add("limestone", box(across, (inside - 0.1, inside + proud), (bottom, height)))
    for index in range(26):
        start = -HALF_LENGTH if index == 0 else arches[index - 1] + half_width + frame
        end = HALF_LENGTH if index == 25 else arches[index] - half_width - frame
        structure.add("limestone", box((start, end), (inside - 0.1, inside + 0.05), (PLATFORM - 0.1, 1.25)))
    for bay in CLOSED_BAYS:
        joinery(structure, arches[bay], half_width, crown, middle, steps)


def joinery(structure, x, half_width, crown, plane, steps):
    left, right, springing = x - half_width, x + half_width, crown - half_width
    structure.add("glass", prism("b", arched(x, half_width, PLATFORM, crown, steps), (plane - 0.01, plane + 0.01)))
    for bottom, top in ((PLATFORM, PLATFORM + 1.05), (springing - 0.5, springing)):
        structure.add("joinery", box((left, right), (plane - 0.05, plane + 0.05), (bottom, top)))
    for offset, width in ((0, 0.07), (-half_width / 2, 0.02), (half_width / 2, 0.02)):
        structure.add("joinery", box((x + offset - width, x + offset + width), (plane - 0.04, plane + 0.04), (PLATFORM, springing)))


def shed(level):
    structure = Structure("sete_train_shed")
    roofs(structure, level)
    if level < 2:
        purlins(structure, level)
    for x in TRUSSES if level == 0 else TRUSSES[1::3] if level == 1 else ():
        for side in (-1, 1):
            truss(structure, x, side, level)
    columns(structure, level)
    valley_beam(structure, level)
    for end in (-1, 1):
        for side in (-1, 1):
            gable(structure, end, side, level)
    north_arcade(structure, level)
    return structure.assembly()


@model
def sete_train_shed():
    shape = shed(0)
    size = shape.bounding_box().size
    assert abs(size.X - 98.7e3) < 900, f"length is {size.X}, BD TOPO gives 98.7 m"
    return shape


@model
def sete_train_shed_lod1():
    return shed(1)


@model
def sete_train_shed_lod2():
    return shed(2)


if __name__ == "__main__":
    for detail in (sete_train_shed, sete_train_shed_lod1, sete_train_shed_lod2):
        export(detail(), RAW_EXPORTS / f"{detail.__name__}.glb")
