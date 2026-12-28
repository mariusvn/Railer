"""Industrial buildings and masts seen from the line around La Peyrade and the port of Sète. Sources: REFERENCES.md.

Each model has its own axes, given there. `h` is above the ground. Brand names of the real buildings are left out.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import APPEARANCES, Structure, beam, box, loft, prism, round_bar, swept  # noqa: E402

APPEARANCES.update({
    "cladding_white": ("#D9DBDA", 0.1, 0.6),
    "cladding_grey": ("#B9BEC0", 0.3, 0.5),
    "cladding_beige": ("#BDB6A6", 0.1, 0.7),
    "cladding_blue": ("#6F9FC4", 0.1, 0.6),
    "cladding_slate": ("#6E7F88", 0.2, 0.6),
    "cladding_deep_blue": ("#3D5F8C", 0.1, 0.65),
    "silo_concrete": ("#A8A294", 0.0, 0.93),
    "roof_membrane": ("#A9A9A4", 0.0, 0.85),
    "crane_blue": ("#2F6DA6", 0.1, 0.55),
    "lattice_steel": ("#9EA3A3", 0.4, 0.6),
    "floodlight": ("#5A5F60", 0.2, 0.5),
})  # fmt: skip


def cylinder(x, b, radius, low, high, sides):
    circle = lambda height: [(x + radius * math.cos(2 * math.pi * step / sides), b + radius * math.sin(2 * math.pi * step / sides), height) for step in range(sides)]
    return loft([circle(low), circle(high)], 60)


def block(structure, material, x_range, b_range, height, roof="roof_membrane", parapet=0.5):
    structure.add(material, box(x_range, b_range, (-1, height)))
    structure.add(roof, box((x_range[0] + 0.3, x_range[1] - 0.3), (b_range[0] + 0.3, b_range[1] - 0.3), (height, height + 0.05)), plain=True)
    if structure.level == 0 and parapet:
        for limits in (((x_range[0], x_range[0] + 0.3), b_range), ((x_range[1] - 0.3, x_range[1]), b_range), (x_range, (b_range[0], b_range[0] + 0.3)), (x_range, (b_range[1] - 0.3, b_range[1]))):
            structure.add(material, box(*limits, (height, height + parapet)))


def panels(structure, material, x_range, b, spans, low, high):
    """Bands of another colour on a front square with b."""
    for start, end in spans:
        structure.add(material, box((x_range[0] + start, x_range[0] + end), sorted((b, b + math.copysign(0.12, b))), (low, high)), plain=True)


def waste_plant(level):
    """Energy recovery plant: vaulted hall between lower blocks, with its newer tall building behind."""
    structure = Structure("waste_to_energy_plant", level)
    block(structure, "cladding_white", (-20.5, -1.0), (-9.0, 11.5), 14.0)
    steps = (14, 8, 5)[level]
    half, middle = 8.3, 7.2
    vault = [(middle + half * math.cos(math.pi * step / steps), 23.0 + 7.3 * math.sin(math.pi * step / steps)) for step in range(steps + 1)]
    structure.add("cladding_grey", prism("b", [(middle - half, -1), (middle + half, -1), *vault], (-9.2, 17.5)))
    block(structure, "cladding_white", (15.5, 28.0), (-14.5, 10.8), 25.2)
    block(structure, "cladding_beige", (28.0, 47.2), (-19.0, -3.0), 25.5)
    block(structure, "cladding_grey", (28.0, 34.5), (-3.0, 11.0), 10.2)
    block(structure, "cladding_white", (35.5, 49.5), (3.5, 14.5), 9.2)
    if level < 2:
        panels(structure, "cladding_blue", (15.5, 28.0), 10.9, ((0.3, 3.6), (8.5, 12.2)), 2, 25)
        panels(structure, "cladding_blue", (28.0, 47.2), -19.1, ((12.5, 19.0),), 2, 25)
        structure.add("cladding_blue", box((47.2, 47.32), (-7.5, -3.0), (2, 25)), plain=True)
        structure.add("cladding_slate", box((40, 46.5), (3.38, 3.5), (1, 4)), plain=True)
        for b in (-6, -1, 4, 9):
            structure.add("window_dark", box((-20.62, -20.5), (b - 1.8, b + 1.8), (0, 5.0)), plain=True)
    structure.add("cladding_grey", cylinder(40.0, -6.0, 0.95, 20, 37.0, (12, 8, 5)[level]))
    block(structure, "cladding_slate", (-31.0, 14.0), (-24.0, -11.6), 36.9)
    structure.add("cladding_grey", box((-31.05, 14.05), (-24.05, -11.55), (15.5, 16.6)), plain=True)
    if level < 2:
        structure.add("window_dark", box((-26, -4), (-11.54, -11.48), (32.0, 34.5)), plain=True)
        structure.add("cladding_white", cylinder(-44.0, -18.0, 0.8, -1, 41.0, (10, 6)[level]))
    return structure.assembly()


def grain_silo(level):
    """Two rows of concrete cells under a blue gallery, and the elevator tower."""
    structure = Structure("grain_silo", level)
    sides = (20, 12, 8)[level]
    pitch, radius = 13.2, 7.0
    for index in range(6):
        x = 14.6 + pitch * index
        for b, shift in ((-8.8, 2.0), (6.2, 0.0)):
            structure.add("silo_concrete", cylinder(min(x + shift, 80.5), b, radius, -1, 35.8, sides))
    structure.add("silo_concrete", box((8.0, 86.0), (-6.0, 4.0), (-1, 35.4)))
    structure.add("cladding_deep_blue", box((7.0, 88.5), (-6.6, 4.4), (35.6, 39.3)))
    structure.add("roof_membrane", prism("x", [(-6.8, 39.3), (4.6, 39.3), (-1.1, 39.9)], (7.0, 88.7)), plain=True)
    structure.add("silo_concrete", box((-6.2, 7.2), (-5.4, 6.2), (-1, 49.6)))
    if level < 2:
        for row, height in enumerate((6, 13, 20, 24, 30, 36, 45)):
            for b in (-3.4, 4.2):
                structure.add("window_dark", box((-6.28, -6.2), (b - 0.9, b + 0.9), (height, height + 2.0)), plain=True)
            for x in (-4.3, 5.3):
                structure.add("window_dark", box((x - 0.9, x + 0.9), (6.2, 6.28), (height, height + 2.0)), plain=True)
        # Conveyors towards the quay and the warehouse.
        for start, end in (((-6, 3, 20), (-62, 3, 9)), ((0, 6, 24), (-1, 62, 14)), ((-3, -5, 14), (-10, -52, 12))):
            structure.add("lattice_steel", beam(start, end, 2.2, 1.9), plain=True)
            for share in (0.4, 0.85):
                x, b, height = (first + (last - first) * share for first, last in zip(start, end))
                for lean in (-1.5, 1.5):
                    structure.add("lattice_steel", round_bar((x + lean, b + lean, -1), (x, b, height), 0.16, 4), plain=True)
    return structure.assembly()


def lattice(structure, material, feet, tops, panels, thickness):
    """Four legs, joined by horizontal and slanting bars."""
    for foot, top in zip(feet, tops):
        structure.add(material, beam(foot, top, thickness, thickness), plain=True)
    if structure.level == 2:
        return
    at = lambda leg, share: tuple(a + (b - a) * share for a, b in zip(feet[leg], tops[leg]))
    for panel in range(panels):
        low, high = panel / panels, (panel + 1) / panels
        for leg in range(4):
            other = (leg + 1) % 4
            structure.add(material, beam(at(leg, low), at(other, high), thickness * 0.5, thickness * 0.5), plain=True)
            if structure.level == 0:
                structure.add(material, beam(at(leg, high), at(other, high), thickness * 0.5, thickness * 0.5), plain=True)


def square(half, height, x=0.0, b=0.0):
    return [(x - half, b - half, height), (x + half, b - half, height), (x + half, b + half, height), (x - half, b + half, height)]


def port_crane(level):
    """Slewing crane on a portal, its jib over the quay (+x)."""
    structure = Structure("port_crane", level)
    steel = "crane_blue"
    for x, b, _ in square(5.2, 0):
        structure.add(steel, beam((x, b, 0), (x * 0.45, b * 0.45, 13), 1.0, 1.0), plain=True)
    structure.add(steel, box((-5.8, 5.8), (-5.8, -4.6), (0.4, 1.6)))
    structure.add(steel, box((-5.8, 5.8), (4.6, 5.8), (0.4, 1.6)))
    structure.add(steel, cylinder(0, 0, 2.6, 12.6, 14.6, (12, 8, 6)[level]))
    structure.add("cladding_white", box((-7.5, 2.5), (-2.6, 2.6), (14.6, 18.6)))
    structure.add("glass", box((2.5, 4.4), (0.6, 2.4), (15.2, 17.4)))
    lattice(structure, steel, square(2.0, 18.6, -1.0), square(0.6, 32.0, -2.5), 4, 0.4)
    jib = [(2.4, -1.3, 18.8), (2.4, 1.3, 18.8), (4.2, 1.3, 18.2), (4.2, -1.3, 18.2)]
    lattice(structure, steel, jib, [(22.4, -0.4, 41.2), (22.4, 0.4, 41.2), (23.2, 0.4, 40.6), (23.2, -0.4, 40.6)], 8, 0.32)
    for b in (-0.5, 0.5):
        structure.add(steel, round_bar((-2.5, b, 32), (22.6, b * 0.6, 41), 0.08, 4), plain=True)
        structure.add(steel, beam((-2.5, b, 31.6), (-10.5, b, 22.0), 0.35, 0.35), plain=True)
    structure.add(steel, box((-12.5, -8.5), (-1.6, 1.6), (18.8, 22.4)))
    if level < 2:
        structure.add("floodlight", round_bar((23.0, 0, 40.6), (23.0, 0, 14.0), 0.05, 4), plain=True)
        structure.add("floodlight", box((21.8, 24.2), (-0.9, 0.9), (11.6, 14.0)))
    return structure.assembly()


def floodlight_mast(level):
    """Lattice mast of a yard or a sports ground, with its crown of lamps."""
    structure = Structure("lattice_floodlight_mast", level)
    height = 28.0
    lattice(structure, "lattice_steel", square(0.75, -0.5), square(0.45, height), 14, 0.12)
    structure.add("lattice_steel", box((-1.3, 1.3), (-1.3, 1.3), (height, height + 0.1)), plain=True)
    if level < 2:
        for side in (-1, 1):
            structure.add("lattice_steel", box((-1.3, 1.3), sorted((side * 1.27, side * 1.33)), (height + 1.0, height + 1.06)), plain=True)
            structure.add("lattice_steel", box(sorted((side * 1.27, side * 1.33)), (-1.3, 1.3), (height + 1.0, height + 1.06)), plain=True)
    for side in (-1, 1):
        for place in (-0.95, 0, 0.95) if level == 0 else (0,):
            wide = 0.35 if level == 0 else 1.2
            structure.add("floodlight", box((place - wide, place + wide), sorted((side * 1.35, side * 1.75)), (height - 0.5, height + 0.1)), plain=True)
            structure.add("floodlight", box(sorted((side * 1.35, side * 1.75)), (place - wide, place + wide), (height - 0.5, height + 0.1)), plain=True)
    return structure.assembly()


MODELS = {"waste_to_energy_plant": waste_plant, "grain_silo": grain_silo, "port_crane": port_crane, "lattice_floodlight_mast": floodlight_mast}
