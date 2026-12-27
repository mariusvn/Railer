"""Materials and shapes shared by the signals. Sources and dimensions: REFERENCES.md.

Metres. `x` is on the right of the driver who looks at the signal, `b` comes towards them and `h` goes up:
X, Z and Y of the finished model.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from lettering import LETTER_STROKES, LETTER_WIDTHS, ribbon  # noqa: E402
from structure_shapes import APPEARANCES, ARRISES, arc, box, loft, prism, round_bar, turned  # noqa: E402

APPEARANCES.update({
    "signal_black": ("#25292A", 0.0, 0.5),
    "signal_white": ("#DEDED6", 0.0, 0.5),
    "signal_visor": ("#1A1C1D", 0.0, 0.65),
    "signal_lamp_case": ("#A9ABA6", 0.1, 0.55),
    "signal_mast": ("#5B5F60", 0.15, 0.65),
    "signal_platform": ("#6A6D6C", 0.3, 0.65),
    "signal_box": ("#C9C8BC", 0.0, 0.6),
    "signal_cable": ("#1B1B1A", 0.0, 0.8),
    "gantry_steel": ("#9BA0A0", 0.1, 0.6),
    "plate_white": ("#E6E5DC", 0.0, 0.5),
    "plate_black": ("#17191A", 0.0, 0.5),
    "plate_back": ("#8E9292", 0.5, 0.55),
    "crocodile_steel": ("#5A463A", 0.35, 0.75),
    "crocodile_contact": ("#A5A19A", 0.9, 0.35),
    "crocodile_insulator": ("#6B5A45", 0.0, 0.8),
    "balise_yellow": ("#C9963A", 0.0, 0.7),
    # Dark glass: the game draws the light over it.
    "lamp_red_1": ("#2B1212", 0.0, 0.12), "lamp_red_2": ("#2B1212", 0.0, 0.12),
    "lamp_yellow_1": ("#2E2210", 0.0, 0.12),
    "lamp_slow_1": ("#2E2210", 0.0, 0.12), "lamp_slow_2": ("#2E2210", 0.0, 0.12),
    "lamp_reminder_1": ("#2E2210", 0.0, 0.12), "lamp_reminder_2": ("#2E2210", 0.0, 0.12),
    "lamp_green": ("#10261E", 0.0, 0.12), "lamp_white": ("#33363A", 0.0, 0.12),
    "lamp_violet": ("#22142C", 0.0, 0.12), "lamp_eyelet": ("#33363A", 0.0, 0.12),
    "lamp_stop_band": ("#4A1513", 0.0, 0.2),
})  # fmt: skip
ARRISES.update({"signal_black": 0.003, "signal_mast": 0.004, "gantry_steel": 0.004, "signal_box": 0.006, "balise_yellow": 0.005})

STROKES = {
    **LETTER_STROKES,
    "P": [[(0.05, 0), (0.05, 1)], [(0.05, 0.95), (0.32, 0.95), *arc((0.32, 0.7), 0.25, 80, -80, 8), (0.32, 0.45), (0.05, 0.45)]],
    "Z": [[(0.02, 0.92), (0.62, 0.92), (0.06, 0.08), (0.68, 0.08)]],
    "f": [[(0.12, 0), (0.12, 0.5), *arc((0.26, 0.54), 0.14, 170, 60, 5)], [(0, 0.38), (0.28, 0.38)]],
}
WIDTHS = {**LETTER_WIDTHS, "P": 0.6, "Z": 0.7, "f": 0.34}


def bolt(point, facing=(0, 1, 0), radius=0.01, length=0.008):
    end = tuple(a + b * length for a, b in zip(point, facing))
    return round_bar(point, end, radius, 6)


def disc(centre, radius, start, end, sides):
    """Cylinder along b."""
    x, h = centre
    return round_bar((x, start, h), (x, end, h), radius, sides)


def lettering(text, centre, height, face, weight=0.09, depth=0.0012, spacing=0.16):
    """Flat letters in front of the plane b = `face`. Centre: (x, h)."""
    width = sum(WIDTHS[letter] for letter in text) + spacing * (len(text) - 1)
    solids, start = [], centre[0] - width * height / 2
    for letter in text:
        place = lambda across, up, left=start: (left + across * height, face, centre[1] + (up - 0.5) * height)
        solids += ribbon(STROKES[letter], place, (0, 1, 0), weight * height, depth)
        start += (WIDTHS[letter] + spacing) * height
    return solids


def rounded_rectangle(half_width, low, high, radius, steps):
    corners = ((half_width, low, -90), (half_width, high, 0), (-half_width, high, 90), (-half_width, low, 180))
    points = []
    for x, h, start in corners:
        centre = (x - radius * (1 if x > 0 else -1), h + radius * (1 if h == low else -1))
        points += arc(centre, radius, start, start + 90, steps)
    return points


def ladder(structure, material, foot, top, half_width, level, side=(1, 0, 0)):
    """Two rails and a rung every 0.3 m."""
    shifted = lambda point, share: tuple(a + b * half_width * share for a, b in zip(point, side))
    sides = (8, 4, 3)[level]
    for share in (-1, 1):
        structure.add(material, round_bar(shifted(foot, share), shifted(top, share), 0.021, sides))
    if level == 2:
        return
    length = sum((a - b) ** 2 for a, b in zip(foot, top)) ** 0.5
    count = int(length / 0.3)
    for index in range(1, count):
        here = tuple(a + (b - a) * index / count for a, b in zip(foot, top))
        structure.add(material, round_bar(shifted(here, -1), shifted(here, 1), 0.012 if level == 0 else 0.016, 6 if level == 0 else 3))


__all__ = ["bolt", "box", "disc", "ladder", "lettering", "loft", "prism", "rounded_rectangle", "turned"]
