"""Plates of the signals and signs beside the tracks. Sources and dimensions: REFERENCES_SUPPORTS.md.

Origin: the middle of the back. The drawings are given for a board whose half size is 1.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from signal_shapes import APPEARANCES, STROKES, WIDTHS, bolt, box, prism, rounded_rectangle  # noqa: E402
from lettering import ribbon  # noqa: E402
from structure_shapes import Structure, arc, loft  # noqa: E402

APPEARANCES.update({"sign_cream": ("#DDD9C4", 0.0, 0.45), "sign_housing": ("#4A4E4E", 0.1, 0.6)})
WHITE, BLACK, CREAM = "plate_white", "plate_black", "sign_cream"
BACK = 0.018
FACE = 0.021
# In front of the face, for what is drawn on it: farther apart where the depth is less precise.
RELIEF = (0.0008, 0.0016, 0.006)


def mirrored(points):
    """The other half of an outline, below."""
    return points + [(x, -up) for x, up in reversed(points)]


def rotated(points):
    return [(-up, x) for x, up in points]


def rectangle(left, right, low, high):
    return [(left, low), (right, low), (right, high), (left, high)]


def letters(text, height, half_stroke, centre=(0, 0)):
    """Strokes of a text as (points, height, half width, left, middle)."""
    width = sum(WIDTHS[letter] for letter in text) + 0.18 * (len(text) - 1)
    left, result = centre[0] - width * height / 2, []
    for letter in text:
        result.append((STROKES[letter], height, half_stroke, left, centre[1]))
        left += (WIDTHS[letter] + 0.18) * height
    return result


# Two half pantographs, one above the other, on their way down.
PANTOGRAPH_MAST = rectangle(-0.14, 0.15, -0.62, 0.8)
PANTOGRAPH_WHITE = [PANTOGRAPH_MAST, rectangle(-0.39, 0.77, 0.24, 0.51), rectangle(-0.75, 0.41, -0.29, -0.02)]
PANTOGRAPH_BLACK = [rectangle(-0.26, 0.77, 0.29, 0.455), rectangle(-0.75, 0.276, -0.235, -0.065)]
BOW = [(-0.84, 0.11), (-0.8, 0.27), (-0.73, 0.42), (-0.5, 0.31), (-0.25, 0.235), (0, 0.21), (0.25, 0.235), (0.5, 0.31), (0.73, 0.42), (0.8, 0.27), (0.84, 0.11)]
BOWS = [BOW, [(x, -up) for x, up in BOW]]
BULGE = [(-0.42, 0.35), (-0.45, 0.31), (-0.6, 0.23), (-0.71, 0.14), (-0.76, 0.06)]
LOZENGE_HALF = [(0.42, 0.42), (-0.42, 0.42), *BULGE]
LOZENGE = [(-x, up) for x, up in reversed(BULGE)] + LOZENGE_HALF
LOZENGE = LOZENGE + [(x, -up) for x, up in reversed(LOZENGE)]
CUT_BARS = [rectangle(-0.31, -0.09, -0.12, 0.31), rectangle(0.1, 0.32, -0.12, 0.31), rectangle(-0.31, 0.32, -0.33, -0.21)]
CUT_END = [[(-0.31, -0.31), (0.32, -0.31), (0.32, 0.31), (0.1, 0.31), (0.1, -0.09), (-0.1, -0.09), (-0.1, 0.31), (-0.31, 0.31)]]
CHEVRON = [(-0.72, 0.42), (0, -0.34), (0.72, 0.42), (0.72, 0.02), (0, -0.74), (-0.72, 0.02)]


def board(structure, half, ground, level, border=None, corner=0.02, is_diamond=False):
    """Folded sheet on two rails. `border`: material, distance to the edge and width."""
    half_x, half_h = half
    steps = (4, 2, 1)[level]

    def outline(inset):
        points = rounded_rectangle(half_x - inset, inset - half_h, half_h - inset, max(0.004, corner - inset * 0.5), steps)
        if is_diamond:
            points = [((x - h) * 0.70711, (x + h) * 0.70711) for x, h in points]
        return points

    if level == 2:
        structure.add("plate_back", prism("b", outline(0), (0, FACE - 0.003)), plain=True)
        structure.add(ground, prism("b", outline(0), (FACE - 0.003, FACE)), plain=True)
    else:
        structure.add("plate_back", prism("b", outline(0), (BACK, FACE - 0.001)), plain=True)
        structure.add(ground, prism("b", outline(0), (FACE - 0.001, FACE)), plain=True)
        reach = 0.6 if is_diamond else 0.86
        for h in (-0.5 * half_h, 0.5 * half_h):
            structure.add("galvanised_steel", box((-reach * half_x, reach * half_x), (0, BACK), (h - 0.015, h + 0.015)))
    if border:
        material, inset, width = border
        structure.add(material, prism("b", outline(inset), (FACE, FACE + RELIEF[level]), [outline(inset + width)]), plain=True)
    if level == 0:
        places = [(0, half_h * 0.8), (0, -half_h * 0.8)] if half_x > 0.15 else [(0, half_h - 0.014), (0, 0.014 - half_h)]
        structure.add("galvanised_steel", *(bolt((x, FACE, h), radius=0.007, length=0.003) for x, h in places))


def draw(structure, material, shapes, half, level, layer=1):
    front = FACE + layer * RELIEF[level]
    for outline in shapes:
        structure.add(material, prism("b", [(x * half, h * half) for x, h in outline], (FACE, front)), plain=True)


def write(structure, material, text, level):
    for strokes, height, half_stroke, left, middle in text:
        place = lambda across, up, left=left, height=height, middle=middle: (left + across * height, FACE, middle + (up - 0.5) * height)
        structure.add(material, *ribbon(strokes, place, (0, 1, 0), half_stroke, RELIEF[level]), plain=True)


def text_node(name, half, ground, level):
    """What the game writes on: the colour of its material is that of the plate."""
    node = Structure(name, level)
    node.add(ground, box((-half[0], half[0]), (FACE, FACE + RELIEF[level] / 2), (-half[1], half[1])), plain=True)
    return node.assembly()


def model(name, half, ground, border=None, text=None, node=None, is_diamond=False, corner=0.02, shapes=()):
    """`shapes`: material, outlines and layer. `node`: name and half size of the rectangle to write on."""

    def at_level(level):
        structure = Structure(name, level)
        board(structure, half, ground, level, border, corner, is_diamond)
        for material, outlines, layer in shapes:
            draw(structure, material, outlines, half[0], level, layer)
        if text:
            write(structure, WHITE if ground == BLACK else BLACK, text, level)
        return structure.assembly(text_node(node[0], node[1], ground, level)) if node else structure

    return at_level


def stop_board(level):
    """Guidon d'arrêt: the band of a hooded light box, dark while it is off, above its GA plate."""
    structure = Structure("sign_stop_board", level)
    low, high, half = -0.04, 0.38, 0.33
    structure.add("sign_housing", box((-half, half), (0.02, 0.24), (low, high)))
    structure.add(BLACK, box((-half + 0.03, half - 0.03), (0.24, 0.242), (low + 0.03, high - 0.03)))
    structure.add("lamp_stop_band", box((-0.25, 0.25), (0.242, 0.246 if level < 2 else 0.255), (0.12, 0.22)))
    # Hood: a roof and two cheeks that open towards the driver.
    hood = [(0.24, high), (0.24, high + 0.012), (0.62, high + 0.09), (0.62, high + 0.078)]
    structure.add("sign_housing", prism("x", hood, (-half - 0.04, half + 0.04)))
    for side in (-1, 1):
        edge = side * half
        cheek = [[(edge, 0.24, low), (edge, 0.24, high), (edge + side * 0.04, 0.62, high + 0.08), (edge + side * 0.04, 0.5, low + 0.1)]]
        cheek.append([(x + side * 0.006, b, h) for x, b, h in cheek[0]])
        structure.add("sign_housing", loft(cheek))
    plate = Structure("ga", level)
    board(plate, (0.17, 0.13), WHITE, level, (BLACK, 0.006, 0.008), 0.012)
    write(plate, BLACK, letters("GA", 0.17, 0.014), level)
    for material, solids in plate.solids.items():
        for solid in solids:
            lowered(solid, 0.2)
        structure.solids.setdefault(material, []).extend(solids)
    if level < 2:
        structure.add("galvanised_steel", box((-0.05, 0.05), (0, 0.03), (-0.3, high)))
    if level == 0:
        structure.add("signal_box", box((half, half + 0.012), (0.06, 0.2), (0.05, 0.3)))
        structure.add("galvanised_steel", *(bolt((x, 0.24, h), radius=0.008, length=0.006) for x in (-half + 0.015, half - 0.015) for h in (low + 0.02, high - 0.02)))
        structure.add("signal_cable", *cable())
    return structure


def cable():
    from structure_shapes import pipe

    return [pipe([(-0.2, 0.08, -0.035), (-0.2, 0.08, -0.12), (-0.08, 0.04, -0.2), (-0.06, 0.012, -0.34)], 0.01, 8)]


def lowered(solid, distance):
    """Moves a solid down, in place."""
    move = lambda loop: [(x, b, h - distance) for x, b, h in loop]
    if hasattr(solid, "outline"):
        solid.outline, solid.holes = move(solid.outline), [move(hole) for hole in solid.holes]
    else:
        solid.faces = [[move(loop) for loop in face] for face in solid.faces]


MAST_PLATE = (0.11, 0.15)
SQUARE = (0.25, 0.25)
WHITE_EDGE = (WHITE, 0.004, 0.022)
BLACK_EDGE = (BLACK, 0.004, 0.014)
NF = [*letters("N", 0.18, 0.016, (-0.027, 0)), *letters("f", 0.12, 0.009, (0.069, -0.03))]


def symbol(name, *shapes):
    return model(name, SQUARE, BLACK, WHITE_EDGE, shapes=shapes)


MODELS = {
    "plate_nf": model("plate_nf", MAST_PLATE, BLACK, text=NF, corner=0.006),
    "plate_f": model("plate_f", MAST_PLATE, BLACK, text=letters("F", 0.2, 0.016), corner=0.006),
    "plate_pr": model("plate_pr", MAST_PLATE, BLACK, text=letters("PR", 0.12, 0.011), corner=0.006),
    "plate_a": model("plate_a", MAST_PLATE, WHITE, BLACK_EDGE, text=letters("A", 0.18, 0.014), corner=0.006),
    "plate_name": model("plate_name", (0.11, 0.075), WHITE, node=("plate_text", (0.1, 0.06)), corner=0.006),
    "sign_announcement": model("sign_announcement", (0.325, 0.325), CREAM, (BLACK, 0.006, 0.014), node=("sign_text", (0.21, 0.17)), is_diamond=True),
    "sign_start": model("sign_start", SQUARE, BLACK, WHITE_EDGE, node=("sign_text", (0.2, 0.17))),
    "sign_zone_start": model("sign_zone_start", SQUARE, BLACK, WHITE_EDGE, text=letters("Z", 0.28, 0.025)),
    "sign_zone_end": model("sign_zone_end", SQUARE, BLACK, WHITE_EDGE, text=letters("R", 0.28, 0.025)),
    "sign_stop_board": stop_board,
    "sign_plate": model("sign_plate", SQUARE, BLACK, node=("sign_text", (0.22, 0.17))),
    "sign_pantograph_announcement": symbol("sign_pantograph_announcement", (WHITE, PANTOGRAPH_WHITE, 1), (BLACK, PANTOGRAPH_BLACK, 2)),
    "sign_pantograph_down": symbol("sign_pantograph_down", (WHITE, BOWS, 1)),
    "sign_pantograph_end": symbol("sign_pantograph_end", (WHITE, [rotated(bow) for bow in BOWS], 1)),
    "sign_current_cut": symbol("sign_current_cut", (WHITE, [LOZENGE], 1), (BLACK, CUT_BARS, 2)),
    "sign_current_end": symbol("sign_current_end", (WHITE, [rotated(LOZENGE)], 1), (BLACK, CUT_END, 2)),
    "sign_sidings": model("sign_sidings", SQUARE, BLACK, WHITE_EDGE, text=letters("G", 0.27, 0.022)),
    "sign_chevron": model("sign_chevron", SQUARE, WHITE, BLACK_EDGE, shapes=[(BLACK, [CHEVRON], 1)]),
}
# Texts of the signs that have a model of their own, for the manifest.
WRITES = {
    "sign_pantograph_announcement": "BP DIS", "sign_pantograph_down": "BP EXE", "sign_pantograph_end": "BP FIN",
    "sign_current_cut": "CC EXE", "sign_current_end": "CC FIN", "sign_sidings": "G", "sign_chevron": "CHEVRON",
}  # fmt: skip
