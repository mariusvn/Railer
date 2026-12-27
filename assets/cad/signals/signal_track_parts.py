"""Crocodile and KVB balises, between the rails. Sources and dimensions: REFERENCES_SUPPORTS.md.

Origin: middle of the track, at the top of the rails.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from signal_shapes import ARRISES, bolt, box, prism, rounded_rectangle  # noqa: E402
from structure_shapes import Structure, loft, moulding, pipe  # noqa: E402

RUSTED, POLISHED, INSULATOR = "crocodile_steel", "crocodile_contact", "crocodile_insulator"
TOP = 0.07
WAVED = 1.0
WAVES = 7
STRAP_HALF = 0.05
# Side view of the flat straps of the ends: (b, h) of their top.
STRAP = [(WAVED - 0.02, TOP - 0.003), (1.32, TOP - 0.003), (1.35, TOP - 0.008), (1.62, -0.145)]
SUPPORT = 1.08


def crocodile(level):
    structure = Structure("crocodile", level)
    if level == 2:
        structure.add(RUSTED, box((-STRAP_HALF, STRAP_HALF), (-WAVED, WAVED), (TOP - 0.05, TOP)))
    else:
        steps = WAVES * (10, 4)[level]
        for middle in (-0.032, 0, 0.032):
            path = [(middle + 0.015 * math.sin(2 * math.pi * WAVES * step / steps), WAVED * (2 * step / steps - 1), TOP) for step in range(steps + 1)]
            structure.add(RUSTED, moulding(path, [(-0.003, -0.05), (0.003, -0.05), (0.003, -0.0015), (-0.003, -0.0015)], (0, 0, 1)), smooth=True)
            structure.add(POLISHED, moulding(path, [(-0.0031, -0.0015), (0.0031, -0.0015), (0.0025, 0), (-0.0025, 0)], (0, 0, 1)), smooth=True)
    for end in (-1, 1):
        under = [(b - 0.006, h - 0.012) for b, h in STRAP]
        side = [(end * b, h) for b, h in STRAP + under[::-1]]
        structure.add(RUSTED, prism("x", side, (-STRAP_HALF, STRAP_HALF)))
        structure.add(POLISHED, box((-0.04, 0.04), sorted((end * (WAVED + 0.02), end * 1.3)), (TOP - 0.003, TOP - (0.0022, 0.002, 0.001)[level])), plain=True)
        support(structure, end * SUPPORT, end, level)
    if level == 0:
        for end in (-1, 1):
            structure.add(RUSTED, *(box((x - 0.004, x + 0.004), sorted((end * 0.9, end * 1.3)), (TOP - 0.055, TOP - 0.015)) for x in (-0.044, 0.044)))
            structure.add("signal_white", prism("x", [(end * b, h) for b, h in ((1.44, -0.0005), (1.61, -0.136), (1.608, -0.139), (1.438, -0.0035))], (-0.045, 0.045)), plain=True)
        structure.add("signal_cable", pipe([(0.03, 1.02, 0.02), (0.07, 0.98, -0.05), (0.12, 0.9, -0.13), (0.4, 0.86, -0.17), (0.72, 0.84, -0.19), (1.1, 0.8, -0.24)], 0.012, 8))
    return structure


def support(structure, b, end, level):
    """Steel angle from rail to rail, with the insulated brackets that hold the strips."""
    reach = 0.7
    if level == 2:
        structure.add(RUSTED, box((-reach, reach), (b - 0.03, b + 0.03), (-0.15, -0.1)))
        return
    structure.add(RUSTED, prism("x", [(b, -0.15), (b + end * 0.06, -0.15), (b + end * 0.06, -0.143), (b + end * 0.007, -0.143), (b + end * 0.007, -0.09), (b, -0.09)], (-reach, reach)))
    structure.add(INSULATOR, box((-0.07, 0.07), sorted((b + end * 0.008, b + end * 0.055)), (-0.143, -0.06)))
    for side in (-1, 1):
        inner, outer = side * 0.049, side * 0.057
        structure.add(RUSTED, box(sorted((inner, outer)), (b - 0.045, b + 0.045), (-0.06, TOP - 0.018)))
        structure.add(RUSTED, box(sorted((inner, side * 0.12)), (b - 0.045, b + 0.045), (-0.068, -0.06)))
        if level == 0:
            structure.add("galvanised_steel", *(bolt((outer, b + shift, 0.02), (side, 0, 0), 0.012, 0.012) for shift in (-0.022, 0.022)))
            structure.add("galvanised_steel", bolt((side * 0.09, b, -0.06), (0, 0, 1), 0.013, 0.014), bolt((side * 0.64, b + end * 0.035, -0.143), (0, 0, 1), 0.013, 0.014))


# Two sleepers carry each of them, 0.6 m apart like in the track.
BALISE_SPACING = 3.0
BALISE_HALF = (0.24, 0.25)
SLEEPER_TOP = -0.18


def balises(level):
    structure = Structure("balises", level)
    for middle in (-BALISE_SPACING / 2, BALISE_SPACING / 2):
        balise(structure, middle, level)
    return structure


def balise(structure, middle, level):
    half_x, half_b = BALISE_HALF
    low, top = SLEEPER_TOP + 0.012, SLEEPER_TOP + 0.052
    if level == 2:
        structure.add("balise_yellow", box((-half_x, half_x), (middle - half_b, middle + half_b), (low, top)))
        return
    steps = (3, 1)[level]
    outline = lambda inset, height: [(x, middle + b, height) for x, b in rounded_rectangle(half_x - inset, inset - half_b, half_b - inset, 0.03 - inset * 0.4, steps)]
    structure.add("balise_yellow", loft([outline(0.02, low), outline(0, low + 0.012), outline(0, top - 0.004), outline(0.004, top), outline(0.014, top), outline(0.018, top - 0.008)]), plain=True)
    for x in (-0.17, 0.17):
        structure.add("galvanised_steel", box((x - 0.025, x + 0.025), (middle - 0.37, middle + 0.37), (SLEEPER_TOP, low)))
    if level:
        return
    for index in range(1, 6):
        share = 2 * index / 6 - 1
        structure.add("balise_yellow", box((share * half_x - 0.003, share * half_x + 0.003), (middle - half_b + 0.017, middle + half_b - 0.017), (top - 0.0085, top - 0.003)), plain=True)
        structure.add("balise_yellow", box((0.017 - half_x, half_x - 0.017), (middle + share * half_b - 0.003, middle + share * half_b + 0.003), (top - 0.0085, top - 0.0032)), plain=True)
    for x in (-0.1, 0.1):
        structure.add("signal_black", bolt((x, middle, top - 0.008), (0, 0, 1), 0.017, 0.022), bolt((x, middle, top + 0.014), (0, 0, 1), 0.009, 0.014))
    structure.add("signal_cable", pipe([(half_x - 0.01, middle + 0.1, low + 0.02), (half_x + 0.05, middle + 0.12, low + 0.02), (half_x + 0.12, middle + 0.2, SLEEPER_TOP - 0.02), (0.6, middle + 0.28, -0.2), (0.75, middle + 0.3, -0.21), (1.15, middle + 0.3, -0.25)], 0.011, 8))


ARRISES["crocodile_steel"] = 0.002
MODELS = {"crocodile": crocodile, "balises": balises}
