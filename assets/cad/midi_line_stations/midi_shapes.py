"""Walls, openings and roofs shared by the stations of the Midi company between Sète and Narbonne.

Frame of every building: `b` 0 on a reference of its own, positive towards the tracks, `h` 0 on the platform.
"""

import math
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "sete_station")]
from lettering import LETTER_STROKES, LETTER_WIDTHS, ribbon  # noqa: E402
from sete_station import Facade  # noqa: E402
from structure_shapes import (  # noqa: E402
    APPEARANCES, ARRISES, arc, arch_ring, arched, box, pipe, polyhedron, prism, round_bar, swept, tile_row, turned,
)

APPEARANCES.update({
    "pale_limestone": ("#D3C6AB", 0.0, 0.9),
    "carved_pale_limestone": ("#D3C6AB", 0.0, 0.9),
    "basalt": ("#4F4943", 0.0, 0.92),
    "ashlar_grey": ("#B3A995", 0.0, 0.93),
    "render_pink": ("#DDB49B", 0.0, 0.92),
    "render_orange": ("#C98A55", 0.0, 0.92),
    "render_beziers": ("#D8C9A8", 0.0, 0.92),
    "render_vias": ("#D6C8AC", 0.0, 0.92),
    "render_coursan": ("#E3D6C0", 0.0, 0.92),
    "render_coursan_low": ("#D9B565", 0.0, 0.92),
    "render_marseillan": ("#E6E4DD", 0.0, 0.92),
    "frame_olive": ("#93763F", 0.0, 0.9),
    "frame_brick_red": ("#A8674F", 0.0, 0.9),
    "clay_tiles": ("#B06A4A", 0.0, 0.9),
    "clay_tile_pieces": ("#B06A4A", 0.0, 0.9),
    "brick": ("#8A4B3B", 0.0, 0.9),
    "joinery_blue": ("#2459A6", 0.0, 0.5),
    "joinery_pale_blue": ("#A9BACB", 0.0, 0.6),
    "joinery_white": ("#DAD9D3", 0.0, 0.55),
    "joinery_grey": ("#4A4E50", 0.1, 0.5),
    "bargeboard_green": ("#33463A", 0.0, 0.7),
    "sign_face_dark": ("#22272C", 0.0, 0.4),
    "letters_dark": ("#4B4038", 0.0, 0.8),
})  # fmt: skip
ARRISES.update({"pale_limestone": 0.014, "carved_pale_limestone": 0.012, "basalt": 0.015, "ashlar_grey": 0.012, "brick": 0.01, "frame_olive": 0.01, "frame_brick_red": 0.01})


class Wall(Facade):
    """A wall whose openings have a stone frame, with the joinery of its station."""

    def __init__(self, structure, axis, face, outwards, stone="carved_pale_limestone", joinery="joinery_blue"):
        super().__init__(structure, axis, face, outwards, structure.level)
        self.stone, self.joinery = stone, joinery
        # Outlines of the openings, and (across, low, high) boxes around them, for the bands that stop there.
        self.holes, self.gaps, self.bands = [], [], []

    def band(self, material, across, heights, proud):
        """Flat course on the wall, interrupted by the openings. Built by `finish`."""
        self.bands.append((material, tuple(across), tuple(heights), proud))

    def finish(self, material, outline, thickness=0.36):
        """The wall itself with its holes, then its bands. To call once every opening is there."""
        self.plate(material, outline, 0, thickness, self.holes if self.level < 2 else (), plain=True)
        for material, (start, end), (low, high), proud in self.bands:
            place = start
            for (near, far), foot, head in sorted(self.gaps) if self.level < 2 else ():
                if far <= place or near >= end or head <= low or foot >= high:
                    continue
                if near > place:
                    self.slab(material, (place, near), (low, high), proud, 0.05)
                span = (max(near, start), min(far, end))
                if foot > low + 0.03:
                    self.slab(material, span, (low, foot), proud, 0.05)
                if head < high - 0.03:
                    self.slab(material, span, (head, high), proud, 0.05)
                place = far
            if place < end:
                self.slab(material, (place, end), (low, high), proud, 0.05)

    def round_opening(self, centre, half, sill, crown, frame, proud=0.06, transoms=(2.3,), solid_to=0.9, is_door=True):
        """Round-headed opening: ring of stone, and doors with a fanlight."""
        if self.level == 2:
            self.plate("window_dark", arched(centre, half, sill, crown, 3), 0.03, 0.02)
            return
        self.holes.append(arched(centre, half + 0.02, sill, crown + 0.02, self.steps))
        self.gaps.append(((centre - half, centre + half), sill, crown))
        self.plate(self.stone, arch_ring(centre, half, sill, crown, frame, self.steps), proud, 0.4)
        if self.level == 0:
            # Second, thinner ring, that makes the moulding.
            self.plate(self.stone, arch_ring(centre, half + frame * 0.55, sill, crown + frame * 0.55, frame * 0.3, self.steps), proud + 0.035, 0.1)
            self.plate(self.stone, [(centre - 0.13, crown - 0.02), (centre + 0.13, crown - 0.02), (centre + 0.2, crown + frame + 0.08), (centre - 0.2, crown + frame + 0.08)], proud + 0.09, 0.1)
            for side in (-1, 1):
                self.slab(self.stone, sorted((centre + side * (half - 0.02), centre + side * (half + frame + 0.05))), (crown - half - 0.09, crown - half + 0.09), proud + 0.06, 0.3)
        springing = crown - half
        self.plate("glass", arched(centre, half, sill, crown, self.steps), -0.3, 0.32, plain=True)
        bar = lambda across, heights, out=-0.24: self.slab(self.joinery, across, heights, out, 0.33, plain=True)
        for height in (*transoms, springing):
            bar((centre - half, centre + half), (height - 0.06, height + 0.06))
        if solid_to:
            bar((centre - half, centre + half), (sill, sill + solid_to), -0.26)
        bar((centre - 0.05, centre + 0.05), (sill, springing))
        if self.level:
            return
        self.plate(self.joinery, arch_ring(centre, half - 0.09, sill, crown - 0.09, 0.09, self.steps), -0.22, 0.34, plain=True)
        for side in (-1, 1):
            middle = centre + side * half / 2
            bar((middle - 0.022, middle + 0.022), (sill, springing + half * 0.8))
            if solid_to:
                self.slab(self.joinery, sorted((centre + side * 0.14, centre + side * (half - 0.16))), (sill + 0.15, sill + solid_to - 0.14), -0.225, 0.3, plain=True)
            if is_door:
                self.structure.add("bare_steel", round_bar(self.point(centre + side * 0.09, -0.17, sill + 1.0), self.point(centre + side * 0.09, -0.17, sill + 1.35), 0.014, 6))

    def square_opening(self, centre, half, low, high, fill, frame=0.22, proud=0.06, sill=0.1, head=0.1, ears=0.0, bars=True):
        """Rectangular opening. Fill: "glass" for a window with its bars, or the material of a shutter or a door."""
        if self.level == 2:
            self.slab("window_dark" if fill == "glass" else fill, (centre - half, centre + half), (low, high), 0.03, 0.02)
            return
        self.gaps.append(((centre - half, centre + half), low, high))
        hole = [(centre - half, low), (centre + half, low), (centre + half, high), (centre - half, high)]
        self.holes.append(hole)
        wide, top, foot = half + frame, high + frame + head, low - sill
        outline = [(centre - wide, foot), (centre + wide, foot), (centre + wide, top), (centre - wide, top)]
        if ears and self.level == 0:
            drop = top - 0.55
            outline = [(centre - wide, foot), (centre + wide, foot), (centre + wide, drop), (centre + wide + ears, drop + 0.12), (centre + wide + ears, top),
                       (centre - wide - ears, top), (centre - wide - ears, drop + 0.12), (centre - wide, drop)]  # fmt: skip
        if frame and sill:
            self.plate(self.stone, outline, proud, 0.3, [hole])
        elif frame:
            # Down to the ground: the frame is open at the foot.
            self.plate(self.stone, [outline[0], hole[0], hole[3], hole[2], hole[1], *outline[1:]], proud, 0.3)
        if fill != "glass":
            self.slab(fill, (centre - half, centre + half), (low, high), -0.12, 0.2, plain=True)
            if self.level == 0 and not fill.startswith("render"):
                # Two leaves with their panels. An opening filled with render is walled up.
                for side in (-1, 1):
                    across = sorted((centre + side * 0.03, centre + side * (half - 0.05)))
                    middle = low + (high - low) * 0.42
                    for heights in ((low + 0.08, middle - 0.04), (middle + 0.04, high - 0.08)):
                        self.slab(fill, across, heights, -0.095, 0.15, plain=True)
            return
        self.slab("glass", (centre - half, centre + half), (low, high), -0.16, 0.18, plain=True)
        if not bars:
            return
        joint = lambda across, heights: self.slab(self.joinery, across, heights, -0.1, 0.19, plain=True)
        joint((centre - 0.04, centre + 0.04), (low, high))
        for height in (low + 0.045, high - 0.045, low + (high - low) * 0.68):
            joint((centre - half, centre + half), (height - 0.045, height + 0.045))
        if self.level == 0:
            for side in (-1, 1):
                joint(sorted((centre + side * (half - 0.08), centre + side * half)), (low, high))

    def railing(self, centre, half, low, height=0.85):
        """Small balcony of an upper window."""
        if self.level:
            return
        for lift in (0.08, height):
            self.structure.add("painted_steel_dark", round_bar(self.point(centre - half, 0.05, low + lift), self.point(centre + half, 0.05, low + lift), 0.018, 5))
        count = round(2 * half / 0.13)
        for index in range(1, count):
            across = centre - half + 2 * half * index / count
            self.structure.add("painted_steel_dark", round_bar(self.point(across, 0.05, low + 0.08), self.point(across, 0.05, low + height), 0.009, 4))

    def chained(self, material, centre, half, heights, course=0.36, proud=0.05, long=0.16):
        """Long and short blocks up each side of an opening or of a pilaster."""
        if self.level:
            return
        count = max(2, round((heights[1] - heights[0]) / course))
        step = (heights[1] - heights[0]) / count
        for index in range(count):
            reach = half + (long if index % 2 else 0)
            for side in (-1, 1):
                self.slab(material, sorted((centre + side * half * 0.8, centre + side * reach)), (heights[0] + index * step + 0.008, heights[0] + (index + 1) * step - 0.008), proud, 0.1)

    def cornice(self, material, across, low, depth, height=0.5):
        if self.level == 2:
            self.slab(material, across, (low, low + height), depth, 0.2)
            return
        steps = [(-0.1, low), (depth * 0.2, low), (depth * 0.2, low + height * 0.3), (depth * 0.35, low + height * 0.4), (depth * 0.6, low + height * 0.52),
                 (depth * 0.65, low + height * 0.6), (depth * 0.9, low + height * 0.66), (depth, low + height * 0.8), (depth, low + height), (-0.1, low + height)]  # fmt: skip
        self.course(material, steps, across)

    def text(self, words, centre, base, height, material="letters_dark", proud=0.02, weight=0.05):
        """Raised letters, read from in front of the wall."""
        if self.level == 2:
            return
        width = sum(height * (LETTER_WIDTHS[letter] + 0.27) for letter in words) - height * 0.27
        # Seen from the outside, `across` grows to the right only on two of the four sides.
        right = 1 if (self.axis == "b") == (self.outwards > 0) else -1
        start, solids = -width / 2, []
        facing = [0, 0, 0]
        facing["xbh".index(self.axis)] = self.outwards
        for letter in words:
            if letter != " ":
                place = lambda along, up, left=start: self.point(centre + right * (left + along * height), proud, base + up * height)
                solids += ribbon(LETTER_STROKES[letter], place, tuple(facing), weight * height / 0.5 / 2, 0.03)
            start += height * (LETTER_WIDTHS[letter] + 0.27)
        self.structure.add(material, *solids, plain=True)

    def clock(self, centre, height, radius, rim="painted_steel_dark", proud=0.05):
        """Dial with its marks and no hands: a fixed hour would be wrong."""
        sides = (28, 12, 8)[self.level]
        disc = lambda size, out: self.plate(*(out[0], arc((centre, height), size, 0, 360 * (1 - 1 / sides), sides - 1), out[1], 0.1), plain=True)
        disc(radius, (rim, proud))
        disc(radius * 0.88, ("clock_face", proud + 0.02))
        for mark in range(12 if self.level == 0 else 0):
            angle = math.radians(30 * mark)
            near, far, half = radius * 0.62, radius * 0.8, radius * (0.045 if mark % 3 == 0 else 0.025)
            along, side = (math.cos(angle), math.sin(angle)), (-math.sin(angle), math.cos(angle))
            corner = lambda reach, shift: (centre + along[0] * reach + side[0] * shift, height + along[1] * reach + side[1] * shift)
            self.plate("painted_steel_dark", [corner(near, -half), corner(far, -half), corner(far, half), corner(near, half)], proud + 0.03, 0.02, plain=True)


class House:
    """Four walls under a roof of two pitches, or a flat top when `ridge` is None, around a dark core seen through the glass."""

    def __init__(self, structure, material, x_range, b_range, eave, ridge=None, foot=-0.6, stone="carved_pale_limestone", joinery="joinery_white"):
        self.structure, self.material, self.x_range, self.b_range = structure, material, x_range, b_range
        self.eave, self.ridge, self.foot = eave, ridge, foot
        self.front = Wall(structure, "b", b_range[1], 1, stone, joinery)
        self.back = Wall(structure, "b", b_range[0], -1, stone, joinery)
        self.left = Wall(structure, "x", x_range[0], -1, stone, joinery)
        self.right = Wall(structure, "x", x_range[1], 1, stone, joinery)

    def build(self, thickness=0.36):
        (x0, x1), (b0, b1), foot, eave = self.x_range, self.b_range, self.foot, self.eave
        peak = [] if self.ridge is None else [(sum(self.b_range) / 2, self.ridge)]
        for wall in (self.front, self.back):
            wall.finish(self.material, [(x0, foot), (x1, foot), (x1, eave), (x0, eave)], thickness)
        for wall in (self.left, self.right):
            wall.finish(self.material, [(b0, foot), (b1, foot), (b1, eave), *peak, (b0, eave)], thickness)
        inset = thickness + 0.01
        self.structure.add("window_dark", box((x0 + inset, x1 - inset), (b0 + inset, b1 - inset), (foot, eave - 0.02)), plain=True)


def roof_tiles_ends(x_range, foot, slope, side, step=0.24, reach=0.3, radius=0.085):
    """Round tiles that show at the eave. Foot: (b, h) of the eave."""
    solids = []
    for index in range(int((x_range[1] - x_range[0]) / step)):
        x = x_range[0] + step * (index + 0.5)
        section = [(x + across, foot[0], foot[1] + height) for across, height in arc((0, 0), radius, 0, 180, 3)]
        solids.append(swept(section, (0, -side * reach, reach * slope)))
    return solids


def gable_roof(structure, x_range, b_range, eaves, ridge, ridge_b, thickness=0.14, has_tiles=True):
    """Two pitches of clay tiles. `eaves`: heights at both ends of `b_range`."""
    for side, edge, eave in ((-1, b_range[0], eaves[0]), (1, b_range[1], eaves[1])):
        structure.add("clay_tiles", prism("x", [(ridge_b, ridge), (edge, eave), (edge, eave - thickness), (ridge_b, ridge - thickness * 1.1)], x_range), plain=True)
        if structure.level == 0 and has_tiles:
            structure.add("clay_tile_pieces", *roof_tiles_ends(x_range, (edge + side * 0.05, eave - 0.02), (ridge - eave) / abs(edge - ridge_b), side))
    if structure.level == 0:
        structure.add("clay_tile_pieces", *tile_row((x_range[0], ridge_b, ridge - 0.03), (x_range[1], ridge_b, ridge - 0.03), 0.13, 6))


def hip_roof(structure, x_range, b_range, eave, ridge, ridge_b, run, gable_ends=(False, False)):
    """Four pitches. `run`: length of the end pitches along x."""
    (x0, x1), (b0, b1) = x_range, b_range
    first, last = x0 + (0 if gable_ends[0] else run), x1 - (0 if gable_ends[1] else run)
    low = [(x0, b0, eave), (x1, b0, eave), (x1, b1, eave), (x0, b1, eave)]
    under = [(x, b, eave - 0.16) for x, b, _ in low]
    left, right = (first, ridge_b, ridge), (last, ridge_b, ridge)
    faces = [[low[0], low[1], right, left], [low[2], low[3], left, right], [low[1], low[2], right], [low[3], low[0], left], under]
    faces += [[low[index], low[(index + 1) % 4], under[(index + 1) % 4], under[index]] for index in range(4)]
    structure.add("clay_tiles", polyhedron(faces), plain=True)
    if structure.level:
        return
    rows = [(left, right)] + [(corner, top) for corner, top in ((low[0], left), (low[3], left), (low[1], right), (low[2], right))]
    for start, end in rows:
        lift = lambda point: (point[0], point[1], point[2] - 0.03)
        structure.add("clay_tile_pieces", *tile_row(lift(start), lift(end), 0.13, 6))
    for side, edge in ((-1, b0), (1, b1)):
        structure.add("clay_tile_pieces", *roof_tiles_ends((x0 + 0.1, x1 - 0.1), (edge + side * 0.05, eave - 0.02), (ridge - eave) / abs(edge - ridge_b), side))


def chimney(structure, x, b, foot, top, half=(0.45, 0.28), material="brick", pots=1):
    structure.add(material, box((x - half[0], x + half[0]), (b - half[1], b + half[1]), (foot, top)))
    if structure.level == 2:
        return
    structure.add(material, box((x - half[0] - 0.07, x + half[0] + 0.07), (b - half[1] - 0.07, b + half[1] + 0.07), (top - 0.28, top - 0.12)))
    for index in range(pots if structure.level == 0 else 0):
        place = x + (index - (pots - 1) / 2) * 0.4
        structure.add("clay_tile_pieces", turned((place, b, top - 0.02), (place, b, top + 0.45), [(0, 0.12), (0.9, 0.1), (0.92, 0.13), (1, 0.13)], 8))


def downpipe(structure, x, b, eave, side, foot=0.0):
    if structure.level == 0:
        structure.add("zinc", pipe([(x, b + side * 0.45, eave - 0.12), (x, b + side * 0.12, eave - 0.6), (x, b + side * 0.12, foot + 0.05)], 0.05, 8))


def gutter(structure, x_range, b, height, side):
    if structure.level < 2:
        section = [(b + side * across, height + up) for across, up in ((0, 0), (0.02, -0.1), (0.09, -0.13), (0.15, -0.08), (0.16, 0.01))]
        structure.add("zinc", prism("x", section, x_range), plain=True)


def sign_board(wall, words, centre, base, width, height=0.38):
    """Enamelled board of the station, without any logo."""
    wall.slab("sign_face_dark", (centre - width / 2, centre + width / 2), (base, base + height), 0.09, 0.02)
    if wall.level == 0:
        wall.text(words, centre, base + height * 0.28, height * 0.42, "sign_letters", 0.09, 0.055)
