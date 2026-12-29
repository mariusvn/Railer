"""Bridges, tunnel and city walls between Nîmes and Avignon. Sources and confidence: REFERENCES.md.

`x` along the line towards Sète, `b` to its right, 0 midway between the two tracks, `h` 0 on the top of the rail. The city
walls have their own frame: `b` 0 on the outer face, towards the station, `h` 0 on the grass.
"""

import math
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "sete_station")]
from structure_document import publish  # noqa: E402
from structure_shapes import APPEARANCES, ARRISES, Solid, Structure, arc, beam, box, polyhedron, prism, upright  # noqa: E402

APPEARANCES.update({
    "rhone_concrete": ("#A39A87", 0.0, 0.93),
    "rhone_stone": ("#BDB091", 0.0, 0.94),
    "rhone_dressed_stone": ("#C6BA9C", 0.0, 0.93),
    "beaucaire_stone": ("#C4B697", 0.0, 0.95),
    "beaucaire_dressed_stone": ("#CABD9F", 0.0, 0.94),
    "durance_stone": ("#D0BE96", 0.0, 0.94),
    "durance_dressed_stone": ("#C9BDA2", 0.0, 0.94),
    "bridge_concrete": ("#B3AC9D", 0.0, 0.92),
    "bridge_concrete_dark": ("#8F897C", 0.0, 0.95),
    "tunnel_stone": ("#9C917C", 0.0, 0.95),
    "tunnel_dressed_stone": ("#A79C86", 0.0, 0.95),
    "tunnel_lining": ("#3E3A35", 0.0, 0.97),
    "high_speed_ballast": ("#8A857B", 0.0, 0.95),
    "avignon_wall_stone": ("#C5AC7E", 0.0, 0.95),
    "avignon_wall_dressed": ("#BBA47A", 0.0, 0.95),
    "tunnel_shade": ("#1B1A18", 0.0, 1.0),
    "canopy_white": ("#D8DAD8", 0.1, 0.5),
})  # fmt: skip
ARRISES.update({name: 0.02 for name in ("rhone_stone", "rhone_dressed_stone", "beaucaire_dressed_stone", "durance_dressed_stone", "tunnel_dressed_stone", "avignon_wall_dressed")})
ARRISES.update({"rhone_concrete": 0.015, "bridge_concrete": 0.015})

DECK_TOP = -0.79
STEEL, CONCRETE = "galvanised_steel", "bridge_concrete"


def under_arch(centre, half, crown, rise, steps):
    """Underside of a segmental or round arch, from left to right."""
    size = (half**2 + rise**2) / (2 * rise)
    reach = math.degrees(math.asin(min(1, half / size)))
    return arc((centre, crown - size), size, 90 + reach, 90 - reach, steps)


def ring(centre, half, crown, rise, thick, steps):
    inner = under_arch(centre, half, crown, rise, steps)
    size = (half**2 + rise**2) / (2 * rise)
    reach = math.degrees(math.asin(min(1, half / size)))
    return inner + arc((centre, crown - size), size + thick, 90 - reach, 90 + reach, steps)


def outwards(b, side, near, far):
    return sorted((b + side * near, b + side * far))


def rails(structure, x_range, b, foot, heights, spacing, material=STEEL):
    """Plain railing: bars along the edge and thin posts."""
    for height in heights:
        structure.add(material, box(x_range, (b - 0.025, b + 0.025), (foot + height - 0.025, foot + height + 0.025)), plain=True)
    if structure.level == 2:
        return
    count = max(1, round((x_range[1] - x_range[0]) / (spacing * (1 if structure.level == 0 else 3))))
    for index in range(count + 1):
        x = x_range[0] + 0.03 + (x_range[1] - x_range[0] - 0.06) * index / count
        structure.add(material, box((x - 0.03, x + 0.03), (b - 0.032, b + 0.032), (foot, foot + heights[-1])), plain=True)


# Rhône ---------------------------------------------------------------------------------------------------------------

RHONE_PITCH, RHONE_DECK = 70.7, 5.55
TURRET, TURRET_B, RIVER_BED = 5.5, 6.6, -17.0


def rhone_rail_bridge_span(level):
    """One of the seven concrete arches of the bridge, between two turrets: slatted spandrels, cornice, railing."""
    structure = Structure("rhone_rail_bridge_span", level)
    steps = (32, 14, 7)[level]
    concrete, half, crown, rise = "rhone_concrete", 30.6, -2.05, 5.7
    ends = (-RHONE_PITCH / 2 + 4.6, RHONE_PITCH / 2 - 4.6)
    curve = under_arch(0, half, crown, rise, steps)
    # Vault, then the walls that rise from it, a little further in than its edges.
    vault = curve + under_arch(0, half + 0.02, crown + 0.85, rise - 0.55, steps)[::-1]
    structure.add(concrete, prism("b", vault, (-RHONE_DECK + 0.1, RHONE_DECK - 0.1)), plain=True)
    top = -1.05
    over = under_arch(0, half - 0.05, crown + 0.55, rise - 0.4, steps)
    for side in (-1, 1):
        wall = outwards(0, side, RHONE_DECK - 0.95, RHONE_DECK - 0.4)
        structure.add(concrete, prism("b", [(ends[0], over[0][1]), *over, (ends[1], over[-1][1]), (ends[1], top), (ends[0], top)], wall), plain=True)
        # Cornice in two steps, and the kerb under the railing.
        structure.add(concrete, box(ends, outwards(0, side, RHONE_DECK - 1.0, RHONE_DECK - 0.12), (top, -0.72)))
        structure.add(concrete, box(ends, outwards(0, side, RHONE_DECK - 0.7, RHONE_DECK + 0.08), (-0.72, -0.4)))
        structure.add(concrete, box(ends, outwards(0, side, RHONE_DECK - 0.45, RHONE_DECK - 0.1), (-0.4, 0.02)))
        rails(structure, ends, side * (RHONE_DECK - 0.27), 0.02, (0.4, 0.75, 1.1), 2.0, "painted_steel_light_grey")
        if level == 2:
            continue
        # Uprights of the spandrels, and the boards of the panels between them.
        size = ((half - 0.05) ** 2 + (rise - 0.4) ** 2) / (2 * (rise - 0.4))
        under = lambda x: crown + 0.55 - size + math.sqrt(size**2 - x**2)
        count = 16
        for index in range(count + 1):
            x = ends[0] + 0.2 + (ends[1] - ends[0] - 0.4) * index / count
            low = under(max(-half + 0.1, min(half - 0.1, x)))
            if top - low > 0.35:
                structure.add(concrete, box((x - 0.17, x + 0.17), outwards(0, side, RHONE_DECK - 0.6, RHONE_DECK - 0.2), (low, top)), plain=True)
        if level == 0:
            rows = 11
            for row in range(rows):
                height = top - 0.35 - row * 0.45
                reach = size**2 - (height - 0.12 - (crown + 0.55 - size)) ** 2
                inner = math.sqrt(reach) if reach > 0 else 0
                for end in (-1, 1):
                    if inner < abs(ends[0]) - 0.5 and inner < half:
                        structure.add(concrete, box(sorted((end * (inner + 0.1), end * (abs(ends[0]) - 0.1))), outwards(0, side, RHONE_DECK - 0.5, RHONE_DECK - 0.33), (height - 0.16, height + 0.16)), plain=True)
    structure.add(concrete, box(ends, (-RHONE_DECK + 0.95, RHONE_DECK - 0.95), (DECK_TOP - 0.3, DECK_TOP)), plain=True)
    return structure


def turret_pier(structure, x, with_foot=True):
    """Stone pier with a round tower at each end, higher than the deck."""
    level = structure.level
    sides = (40, 20, 10)[level]
    stone, dressed = "rhone_stone", "rhone_dressed_stone"
    structure.add(stone, box((x - 4.75, x + 4.75), (-TURRET_B, TURRET_B), (RIVER_BED, DECK_TOP - 0.02)), plain=True)
    for side in (-1, 1):
        b = side * TURRET_B

        def tower(profile, material):
            # Half a turn only: the tracks pass between the two halves.
            angles = [math.pi * step / (sides // 2) for step in range(sides // 2 + 1)]
            for (low, first), (high, second) in zip(profile, profile[1:]):
                plan = lambda radius, height: [(x + radius * math.cos(angle), b + side * radius * math.sin(angle), height) for angle in angles]
                lower, upper = plan(first, low), plan(second, high)
                if side < 0:
                    lower, upper = lower[::-1], upper[::-1]
                faces = [lower[::-1], upper] + [[lower[index], lower[(index + 1) % len(lower)], upper[(index + 1) % len(lower)], upper[index]] for index in range(len(lower))]
                structure.add(material, polyhedron(faces, 40), plain=True)

        tower([(RIVER_BED, TURRET + 0.45), (-11.6, TURRET + 0.45)], stone)
        tower([(-11.6, TURRET), (0.05, TURRET)], stone)
        tower([(-0.75, TURRET + 0.2), (-0.45, TURRET + 0.2)], dressed)
        tower([(0.05, TURRET + 0.28), (0.5, TURRET + 0.28)], dressed)
        if level < 2:
            tower([(-8.4, TURRET + 0.14), (-8.0, TURRET + 0.14)], dressed)
            tower([(-0.95, TURRET + 0.1), (-0.75, TURRET + 0.1)], dressed)
            # Parapet that leaves the top of the tower open.
            count = 12 if level == 0 else 6
            for index in range(count):
                first, last = (math.pi * share / count for share in (index, index + 1))
                corner = lambda radius, angle: (x + radius * math.cos(angle), b + side * radius * math.sin(angle))
                structure.add(dressed, prism("h", [corner(TURRET + 0.1, first), corner(TURRET + 0.1, last), corner(TURRET - 0.35, last), corner(TURRET - 0.35, first)], (0.5, 1.1)), plain=True)
        if level == 0:
            # Carved panel facing the river, and square shafts where the tower meets the arches.
            structure.add(dressed, box((x - 1.0, x + 1.0), outwards(b, side, TURRET - 0.4, TURRET + 0.12), (-6.1, -3.6)))
            structure.add(stone, box((x - 0.7, x + 0.7), outwards(b, side, TURRET - 0.3, TURRET + 0.17), (-5.8, -3.9)))
    if with_foot:
        for side in (-1, 1):
            points = [(x - 8.6, side * 4.0), (x - 8.6, side * 10.5), (x - 4.6, side * 15.5), (x + 4.6, side * 15.5), (x + 8.6, side * 10.5), (x + 8.6, side * 4.0)]
            structure.add("concrete", prism("h", points, (RIVER_BED, -13.4)))
        structure.add("concrete", box((x - 8.6, x + 8.6), (-4.0, 4.0), (RIVER_BED, -13.4)))


def rhone_rail_bridge_pier(level):
    structure = Structure("rhone_rail_bridge_pier", level)
    turret_pier(structure, 0.0)
    return structure


def rhone_rail_bridge_end(level):
    """Last turret, then two round arches of stone over the bank. `x` 0 on the turret, growing away from the river."""
    structure = Structure("rhone_rail_bridge_end", level)
    turret_pier(structure, 0.0, False)
    steps = (16, 8, 4)[level]
    stone, dressed, foot, far = "rhone_stone", "rhone_dressed_stone", -11.5, 31.0
    arches = [(9.6, 3.4), (18.4, 3.4)]
    line = [(4.5, foot)]
    for centre, half in arches:
        line += [(centre - half, foot), *under_arch(centre, half, -2.6, half, steps), (centre + half, foot)]
    line += [(far, foot), (far, DECK_TOP), (4.5, DECK_TOP)]
    structure.add(stone, prism("b", line, (-RHONE_DECK, RHONE_DECK)), plain=True)
    for side in (-1, 1):
        structure.add(stone, box((4.7, far), outwards(0, side, RHONE_DECK - 0.5, RHONE_DECK - 0.02), (DECK_TOP, 0.35)), plain=True)
        structure.add(dressed, box((4.7, far + 0.1), outwards(0, side, RHONE_DECK - 0.62, RHONE_DECK + 0.14), (0.35, 0.58)))
        structure.add(dressed, box((4.7, far), outwards(0, side, RHONE_DECK - 0.2, RHONE_DECK + 0.22), (-0.95, -0.62)))
        for x0, x1 in ((22.6, 25.2), (28.4, 31.0)):
            structure.add(stone, box((x0, x1), outwards(0, side, RHONE_DECK - 0.1, RHONE_DECK + 0.7), (foot, -0.95)))
            structure.add(dressed, box((x0 - 0.1, x1 + 0.1), outwards(0, side, RHONE_DECK - 0.62, RHONE_DECK + 0.85), (-0.95, -0.62)))
        for centre, half in arches if level < 2 else ():
            structure.add(dressed, prism("b", ring(centre, half, -2.6, half, 0.6, steps), outwards(0, side, RHONE_DECK - 0.1, RHONE_DECK + 0.08)), plain=True)
    return structure


# Beaucaire viaduct ---------------------------------------------------------------------------------------------------

ARCH_PITCH, ARCH_HALF, ARCH_CROWN = 11.2, 4.2, -1.95
VIADUCT_HALF, VIADUCT_FOOT = 4.4, -13.0


def viaduct_edges(structure, x_range):
    stone = "beaucaire_dressed_stone"
    for side in (-1, 1):
        structure.add(stone, box(x_range, outwards(0, side, VIADUCT_HALF - 0.3, VIADUCT_HALF + 0.3), (-0.95, -0.62)))
        structure.add("beaucaire_stone", box(x_range, outwards(0, side, VIADUCT_HALF - 0.38, VIADUCT_HALF + 0.05), (-0.62, 0.02)), plain=True)
        structure.add(stone, box(x_range, outwards(0, side, VIADUCT_HALF - 0.45, VIADUCT_HALF + 0.15), (0.02, 0.22)))
        rails(structure, x_range, side * (VIADUCT_HALF - 0.1), 0.22, (0.42, 0.82), 1.9)


def beaucaire_viaduct_section(level):
    """Three of the 27 round arches. Nine sections follow the curve of the line."""
    structure = Structure("beaucaire_viaduct_section", level)
    steps = (20, 10, 5)[level]
    stone, dressed = "beaucaire_stone", "beaucaire_dressed_stone"
    half_length = ARCH_PITCH * 1.5
    centres = [ARCH_PITCH * index for index in (-1, 0, 1)]
    line = [(-half_length, VIADUCT_FOOT)]
    for centre in centres:
        line += [(centre - ARCH_HALF, VIADUCT_FOOT), *under_arch(centre, ARCH_HALF, ARCH_CROWN, ARCH_HALF, steps), (centre + ARCH_HALF, VIADUCT_FOOT)]
    line += [(half_length, VIADUCT_FOOT), (half_length, DECK_TOP), (-half_length, DECK_TOP)]
    structure.add(stone, prism("b", line, (-VIADUCT_HALF, VIADUCT_HALF)), plain=True)
    viaduct_edges(structure, (-half_length, half_length))
    if level == 2:
        return structure
    springing = ARCH_CROWN - ARCH_HALF
    for centre in centres:
        for side in (-1, 1):
            if level == 1:
                structure.add(dressed, prism("b", ring(centre, ARCH_HALF, ARCH_CROWN, ARCH_HALF, 0.75, steps), outwards(0, side, VIADUCT_HALF - 0.1, VIADUCT_HALF + 0.09)), plain=True)
                continue
            # Long and short voussoirs under a projecting course.
            count = 23
            for index in range(count):
                low, high = (180 * (index + shift) / count for shift in (0.03, 0.97))
                stones = lambda size: arc((centre, springing), size, low, high, 1)
                structure.add(dressed, prism("b", stones(ARCH_HALF) + stones(ARCH_HALF + (0.78 if index % 2 else 0.66))[::-1], outwards(0, side, VIADUCT_HALF - 0.1, VIADUCT_HALF + 0.07)), plain=True)
            structure.add(dressed, prism("b", arc((centre, springing), ARCH_HALF + 0.78, 0, 180, steps) + arc((centre, springing), ARCH_HALF + 0.95, 180, 0, steps), outwards(0, side, VIADUCT_HALF - 0.1, VIADUCT_HALF + 0.15)), plain=True)
    pier = ARCH_PITCH / 2 - ARCH_HALF
    for edge in range(4):
        x = -half_length + ARCH_PITCH * edge
        across = (max(-half_length, x - pier - 0.1), min(half_length, x + pier + 0.1))
        for low, high, proud in ((springing - 0.38, springing, 0.13), (VIADUCT_FOOT, -10.6, 0.12)):
            for side in (-1, 1):
                structure.add(dressed, box(across, outwards(0, side, VIADUCT_HALF - 0.1, VIADUCT_HALF + proud), (low, high)))
            for end, inside in ((across[0], edge > 0), (across[1], edge < 3)):
                if inside:
                    structure.add(dressed, box(sorted((end, end + (0.2 if end < x else -0.2))), (-VIADUCT_HALF + 0.1, VIADUCT_HALF - 0.1), (low, high)), plain=True)
        # Corbel stones left from the building of the arches.
        if level == 0:
            for step in range(5):
                b = -3.2 + 1.6 * step
                for direction in (-1, 1):
                    face = x + direction * pier
                    if abs(face) < half_length:
                        structure.add(dressed, box(sorted((face - direction * 0.1, face + direction * 0.28)), (b - 0.2, b + 0.2), (springing - 0.95, springing - 0.6)))
    return structure


def beaucaire_viaduct_end(level):
    """Solid end against the bank. `x` 0 on the last pier, growing away from the arches."""
    structure = Structure("beaucaire_viaduct_end", level)
    length = 12.0
    outline = [(0, VIADUCT_FOOT), (3.0, VIADUCT_FOOT), (length, -4.0), (length, DECK_TOP), (0, DECK_TOP)]
    structure.add("beaucaire_stone", prism("b", outline, (-VIADUCT_HALF, VIADUCT_HALF)), plain=True)
    viaduct_edges(structure, (0, length))
    for side in (-1, 1):
        structure.add("beaucaire_stone", box((0.4, 2.8), outwards(0, side, VIADUCT_HALF - 0.1, VIADUCT_HALF + 0.35), (VIADUCT_FOOT, -0.95)))
    return structure


# Durance viaduct -----------------------------------------------------------------------------------------------------

DURANCE_PITCH, DURANCE_HALF = 23.4, 4.75
DURANCE_BED = -10.6


def durance_edges(structure, x_range, is_solid):
    """Cornice on its small brackets, then a low kerb with a railing, or the stone parapet of the ends."""
    level, dressed = structure.level, "durance_dressed_stone"
    for side in (-1, 1):
        structure.add(dressed, box(x_range, outwards(0, side, DURANCE_HALF - 0.4, DURANCE_HALF + 0.42), (-0.62, -0.32)))
        structure.add(dressed, box(x_range, outwards(0, side, DURANCE_HALF - 0.4, DURANCE_HALF + 0.12), (-0.86, -0.62)), plain=True)
        if level == 0:
            count = round((x_range[1] - x_range[0]) / 0.9)
            for index in range(count):
                x = x_range[0] + (x_range[1] - x_range[0]) * (index + 0.5) / count
                structure.add(dressed, box((x - 0.14, x + 0.14), outwards(0, side, DURANCE_HALF - 0.05, DURANCE_HALF + 0.34), (-0.92, -0.62)), plain=True)
        if is_solid:
            structure.add("durance_stone", box(x_range, outwards(0, side, DURANCE_HALF - 0.45, DURANCE_HALF + 0.08), (-0.32, 0.55)), plain=True)
            structure.add(dressed, box(x_range, outwards(0, side, DURANCE_HALF - 0.55, DURANCE_HALF + 0.18), (0.55, 0.78)))
        else:
            structure.add(dressed, box(x_range, outwards(0, side, DURANCE_HALF - 0.4, DURANCE_HALF + 0.2), (-0.32, -0.05)))
            rails(structure, x_range, side * (DURANCE_HALF + 0.05), -0.05, (0.55, 1.05), 1.8)


def durance_viaduct_section(level):
    """Three of the 21 flat arches; seven sections make the bridge."""
    structure = Structure("durance_viaduct_section", level)
    steps = (20, 10, 5)[level]
    stone, dressed = "durance_stone", "durance_dressed_stone"
    half_length, half, crown, rise = DURANCE_PITCH * 1.5, 10.5, -1.75, 3.7
    centres = [DURANCE_PITCH * index for index in (-1, 0, 1)]
    line = [(-half_length, DURANCE_BED)]
    for centre in centres:
        line += [(centre - half, DURANCE_BED), *under_arch(centre, half, crown, rise, steps), (centre + half, DURANCE_BED)]
    line += [(half_length, DURANCE_BED), (half_length, DECK_TOP), (-half_length, DECK_TOP)]
    structure.add(stone, prism("b", line, (-DURANCE_HALF, DURANCE_HALF)), plain=True)
    durance_edges(structure, (-half_length, half_length), False)
    springing = crown - rise
    for centre in centres if level < 2 else ():
        for side in (-1, 1):
            structure.add(dressed, prism("b", ring(centre, half, crown, rise, 0.8, steps), outwards(0, side, DURANCE_HALF - 0.1, DURANCE_HALF + 0.07)), plain=True)
    for edge in range(4):
        x = -half_length + DURANCE_PITCH * edge
        nose = [(across, away) for across, away in arc((0, 0), 1.35, 0, 180, (10, 6, 3)[level])]
        for side in (-1, 1):
            clip = lambda value: max(-half_length, min(half_length, value))
            plan = lambda grow: [(clip(x + across * grow), side * (DURANCE_HALF - 0.05 + away * grow)) for across, away in nose]
            structure.add(stone, prism("h", plan(1.0), (DURANCE_BED, springing + 0.1)), plain=True)
            structure.add(dressed, prism("h", plan(1.14), (springing + 0.1, springing + 0.42)), plain=True)
            if level < 2:
                structure.add(dressed, prism("h", plan(0.7), (springing + 0.42, springing + 0.75)), plain=True)
                structure.add(dressed, prism("h", plan(1.25), (DURANCE_BED, -8.4)), plain=True)
    return structure


def durance_viaduct_end(level):
    """Thick abutment with its road arch, 21 m long. `x` 0 on the first pier, growing away from the river."""
    structure = Structure("durance_viaduct_end", level)
    steps = (12, 6, 3)[level]
    stone, dressed, length, foot = "durance_stone", "durance_dressed_stone", 21.0, -8.5
    centre, half, crown, rise = 12.2, 2.35, -2.35, 0.75
    line = [(0, DURANCE_BED), (4.0, DURANCE_BED), (4.0, foot), (centre - half, foot), *under_arch(centre, half, crown, rise, steps), (centre + half, foot), (length, foot), (length, DECK_TOP), (0, DECK_TOP)]
    structure.add(stone, prism("b", line, (-DURANCE_HALF - 0.45, DURANCE_HALF + 0.45)), plain=True)
    durance_edges_half = DURANCE_HALF + 0.45
    for side in (-1, 1):
        structure.add(dressed, box((0, length), outwards(0, side, DURANCE_HALF, durance_edges_half + 0.45), (-0.62, -0.32)))
        structure.add(dressed, box((0, length), outwards(0, side, DURANCE_HALF, durance_edges_half + 0.12), (-0.86, -0.62)), plain=True)
        structure.add(stone, box((0, length), outwards(0, side, durance_edges_half - 0.45, durance_edges_half + 0.08), (-0.32, 0.62)), plain=True)
        structure.add(dressed, box((0, length + 0.05), outwards(0, side, durance_edges_half - 0.55, durance_edges_half + 0.2), (0.62, 0.86)))
        if level == 0:
            for index in range(24):
                x = 0.45 + index * 0.87
                structure.add(dressed, box((x - 0.14, x + 0.14), outwards(0, side, durance_edges_half - 0.05, durance_edges_half + 0.36), (-0.92, -0.62)), plain=True)
        if level < 2:
            structure.add(dressed, prism("b", ring(centre, half, crown, rise, 0.55, steps), outwards(0, side, durance_edges_half - 0.1, durance_edges_half + 0.05)), plain=True)
            # Long and short stones at the corner towards the river.
            for row in range(12):
                reach = 0.95 if row % 2 else 0.6
                structure.add(dressed, box((-0.05, reach), outwards(0, side, durance_edges_half - 0.4, durance_edges_half + 0.05), (-6.9 + row * 0.5, -6.42 + row * 0.5)))
        # Return wall that goes down with the bank.
        outline = [(length, foot), (length + 9.0, -3.0), (length + 9.0, -1.2), (length, 0.3)]
        structure.add(stone, prism("b", outline, outwards(0, side, durance_edges_half - 0.6, durance_edges_half)), plain=True)
    return structure


# Beaucaire tunnel ----------------------------------------------------------------------------------------------------

BORE, SPRINGING, TUNNEL_FOOT = 4.1, 2.1, -1.2
SLOPE = 2.4 / 300


def opening(grow, steps):
    """Outline (b, h) from the foot on the left, over the crown, to the right."""
    size = BORE + grow
    return [(-size + 0.1, TUNNEL_FOOT), *arc((0, SPRINGING), size, 0, 180, steps)[::-1], (size - 0.1, TUNNEL_FOOT)]


def portal(structure, half, top):
    """Head wall with its ring of voussoirs, cornice and parapet, and the start of the vault."""
    level = structure.level
    steps = (24, 12, 6)[level]
    stone, dressed = "tunnel_stone", "tunnel_dressed_stone"
    face = opening(0, steps)
    wall = [(-half, TUNNEL_FOOT), *face, (half, TUNNEL_FOOT), (half, top), (-half, top)]
    structure.add(stone, prism("x", wall, (-1.2, 0.0)), plain=True)
    structure.add("tunnel_lining", prism("x", opening(0.7, steps) + face[::-1], (-12.0, -1.18)), plain=True)
    structure.add(dressed, box((-1.3, 0.3), (-half, half), (top, top + 0.4)))
    if level == 1:
        structure.add(dressed, prism("x", opening(0.75, steps) + face[::-1], (-0.1, 0.1)), plain=True)
    if level:
        return
    count = 21
    for index in range(count):
        low, high = (180 * (index + shift) / count for shift in (0.03, 0.97))
        line = lambda size: arc((0, SPRINGING), size, low, high, 2)
        structure.add(dressed, prism("x", line(BORE) + line(BORE + (0.95 if index == count // 2 else 0.78))[::-1], (-0.1, 0.24 if index == count // 2 else 0.12)))
    for side in (-1, 1):
        for row in range(6):
            low = -0.75 + row * 0.47
            structure.add(dressed, box((-0.1, 0.1), sorted((side * (BORE - 0.02), side * (BORE + (0.9 if row % 2 else 0.62)))), (low + 0.012, low + 0.458)))


def beaucaire_tunnel_east_portal(level):
    """Mouth towards Tarascon: a wide wall across a cutting in the rock. `x` 0 on the wall, growing out of the tunnel."""
    structure = Structure("beaucaire_tunnel_east_portal", level)
    half, top = 7.4, 9.0
    portal(structure, half, top)
    stone, dressed = "tunnel_stone", "tunnel_dressed_stone"
    structure.add(stone, box((-1.0, -0.3), (-half, half), (top + 0.4, top + 1.2)), plain=True)
    structure.add(dressed, box((-1.1, -0.2), (-half, half), (top + 1.2, top + 1.45)))
    for side in (-1, 1):
        # The wall goes on over the rock, stepping up the slope.
        for near, far, low, high in ((half, 11.2, 0.8, top + 0.1), (11.2, 15.2, 4.2, top + 1.0)):
            structure.add(stone, box((-1.1, -0.1), sorted((side * near, side * far)), (low - 2.0, high)), plain=True)
            structure.add(dressed, box((-1.25, 0.12), sorted((side * near, side * (far + 0.1))), (high, high + 0.35)))
        structure.add(stone, box((-0.1, 0.55), sorted((side * (half - 1.3), side * half)), (TUNNEL_FOOT, top)))
    return structure


def beaucaire_tunnel_west_portal(level):
    """Mouth towards Nîmes: the line leaves between two high walls, 92 m long, that go down with the ground."""
    structure = Structure("beaucaire_tunnel_west_portal", level)
    inner = 4.95
    stone, dressed = "tunnel_stone", "tunnel_dressed_stone"
    # Wider than the cutting: the side walls lean back and must not leave a gap.
    half = inner + 1.3
    portal(structure, half, 9.2)
    # The head wall goes on up to the ground, 17 m above the rails, over the cornice.
    structure.add(stone, box((-1.2, -0.12), (-half, half), (9.6, 16.6)), plain=True)
    structure.add(dressed, box((-1.35, 0.1), (-half - 0.1, half + 0.1), (16.6, 17.0)))
    tops = [(0, 16.2), (10, 15.0), (20, 13.9), (30, 12.7), (40, 11.6), (50, 10.6), (60, 9.4), (70, 8.4), (80, 6.9), (92, 5.2)]
    height = lambda x: next(low + (high - low) * (x - start) / (end - start) for (start, low), (end, high) in zip(tops, tops[1:]) if start <= x <= end)
    lean = 0.06
    cuts = [0.0, 23.0, 46.0, 69.0, 92.0]
    for side in (-1, 1):
        for start, end in zip(cuts, cuts[1:]):
            low, high = height(start), height(end)
            at = lambda level_height, away=0.0: side * (inner + lean * (level_height - TUNNEL_FOOT) + away)
            front = [(start, at(TUNNEL_FOOT), TUNNEL_FOOT), (end, at(TUNNEL_FOOT), TUNNEL_FOOT), (end, at(high), high), (start, at(low), low)]
            back = [(x, b + side * 1.0, h) for x, b, h in front]
            structure.add(stone, polyhedron([front, back] + [[front[index], front[(index + 1) % 4], back[(index + 1) % 4], back[index]] for index in range(4)]), plain=True)
            under = [(start, at(low, -0.18), low), (end, at(high, -0.18), high), (end, at(high, 1.1), high), (start, at(low, 1.1), low)]
            over = [(x, b, h + 0.3) for x, b, h in under]
            structure.add(dressed, polyhedron([under, over] + [[under[index], under[(index + 1) % 4], over[(index + 1) % 4], over[index]] for index in range(4)]))
        if level == 0:
            for index in range(1, 12):
                x = index * 7.6
                foot = side * (inner + 0.1)
                structure.add("tunnel_shade", box((x - 0.06, x + 0.06), sorted((foot - side * 0.02, foot + side * 0.4)), (0.3, 0.46)), plain=True)
            structure.add("concrete", box((0.15, 92.0), sorted((side * (inner - 0.6), side * (inner + 0.1))), (-1.0, -0.3)))
    return structure


def beaucaire_tunnel_bore(level):
    """The vault between the two portals: bare rock in places, sprayed concrete in others. `x` 0 in the middle."""
    structure = Structure("beaucaire_tunnel_bore", level)
    steps, half_length = (24, 12, 6)[level], 139.0
    pieces = 1 if level == 2 else 16
    outer = opening(0.75, steps)
    for index in range(pieces):
        x0, x1 = (-half_length + 2 * half_length * share / pieces for share in (index, index + 1))
        inner = opening(0.05 + (0.06 if index % 3 == 1 else 0.0), steps)
        structure.add("tunnel_lining", prism("x", outer + inner[::-1], (x0, x1)), plain=True)
        if level == 0:
            middle = (x0 + x1) / 2
            for side in (-1, 1):
                wall = side * (BORE - 0.04)
                structure.add("window_dark", box((middle - 0.7, middle + 0.7), sorted((wall, wall + side * 0.25)), (-0.6, 1.45)), plain=True)
                for low, high, near, far in ((1.45, 1.7, middle - 0.95, middle + 0.95), (-0.6, 1.45, middle - 0.95, middle - 0.7), (-0.6, 1.45, middle + 0.7, middle + 0.95)):
                    structure.add("tunnel_dressed_stone", box((near, far), sorted((wall - side * 0.06, wall + side * 0.25)), (low, high)), plain=True)
    if level < 2:
        for side in (-1, 1):
            structure.add("concrete", box((-half_length, half_length), sorted((side * (BORE - 0.55), side * (BORE + 0.02))), (-0.9, -0.35)), plain=True)
            structure.add("painted_steel_dark", box((-half_length, half_length), sorted((side * (BORE - 0.1), side * (BORE + 0.02))), (1.9, 2.05)), plain=True)
    climb = lambda loop: [(x, b, h + x * SLOPE) for x, b, h in loop]
    for material, solids in structure.solids.items():
        structure.solids[material] = [Solid([[climb(loop) for loop in face] for face in solid.faces], solid.crease) for solid in solids]
    return structure


# High-speed line -----------------------------------------------------------------------------------------------------


def pont_du_gard_high_speed_bridge(level):
    """Four tracks and two platforms of the Nîmes - Montpellier line, on one concrete deck, square over the tracks.

    `x` 0 in the middle of the deck. The platforms and their canopies show from below."""
    structure = Structure("pont_du_gard_high_speed_bridge", level)
    half, ends, soffit, deck = 19.15, (-52.0, 58.0), 6.0, 7.35
    structure.add(CONCRETE, box((-half + 1.2, half - 1.2), ends, (soffit, deck)), plain=True)
    for side in (-1, 1):
        # Edge that thins out, white screen and handrail.
        outline = [(side * (half - 1.2), soffit + 0.35), (side * half, soffit + 0.85), (side * half, deck + 0.35), (side * (half - 1.2), deck + 0.35)]
        structure.add(CONCRETE, prism("b", outline, ends))
        edge = side * (half - 0.12)
        for height in (0.45, 1.15):
            structure.add("painted_steel_white", box((edge - 0.035, edge + 0.035), ends, (deck + 0.35 + height - 0.035, deck + 0.35 + height + 0.035)), plain=True)
        count = {0: 55, 1: 18, 2: 0}[level]
        for index in range(count + 1 if count else 0):
            b = ends[0] + 0.05 + (ends[1] - ends[0] - 0.1) * index / count
            structure.add("painted_steel_white", box((edge - 0.04, edge + 0.04), (b - 0.04, b + 0.04), (deck + 0.3, deck + 1.5)), plain=True)
        platform = sorted((side * (half - 0.4), side * (half - 6.4)))
        structure.add("concrete", box(platform, ends, (deck, deck + 1.05)))
        # Canopy of the platform.
        span, top = (-24.0, 30.0), deck + 4.9
        structure.add("canopy_white", prism("b", [(side * (half - 0.5), top + 0.5), (side * (half - 5.6), top), (side * (half - 5.6), top - 0.14), (side * (half - 0.5), top + 0.3)], span))
        for index in range(7 if level < 2 else 3):
            b = span[0] + 1.5 + (span[1] - span[0] - 3.0) * index / (6 if level < 2 else 2)
            x = side * (half - 1.6)
            structure.add("painted_steel_light_grey", box((x - 0.1, x + 0.1), (b - 0.1, b + 0.1), (deck + 1.05, top + 0.3)))
            structure.add("painted_steel_light_grey", beam((side * (half - 0.7), b, top + 0.24), (side * (half - 5.4), b, top - 0.2), 0.1, 0.16))
    structure.add("high_speed_ballast", box((-half + 6.6, half - 6.6), ends, (deck, deck + 0.55)), plain=True)
    for x in (-9.0, -7.57, -4.1, -2.67, 2.67, 4.1, 7.57, 9.0) if level < 2 else ():
        structure.add("bare_steel", box((x - 0.036, x + 0.036), ends, (deck + 0.55, deck + 0.72)), plain=True)
    # Piers beside the platforms and beyond: a row of round columns under a cross beam.
    for b in (-32.0, -12.2, 12.2, 34.0):
        structure.add(CONCRETE, box((-half + 1.6, half - 1.6), (b - 0.75, b + 0.75), (soffit - 0.8, soffit)))
        for index in range(6):
            x = (index - 2.5) * 6.4
            structure.add(CONCRETE, upright(x, b, [(-1.6, 0.55), (soffit - 0.8, 0.55)], (18, 10, 6)[level]), smooth=True)
    for b, side in ((ends[0], -1), (ends[1], 1)):
        structure.add(CONCRETE, box((-half + 0.4, half - 0.4), sorted((b, b - side * 1.2)), (-1.0, soffit)))
        structure.add(CONCRETE, box((-half + 1.15, half - 1.15), sorted((b - side * 0.02, b + side * 0.6)), (-1.0, deck + 0.35)))
        for end in (-1, 1):
            outline = [(b, deck + 0.35), (b + side * 9.0, deck - 3.8), (b + side * 9.0, -1.0), (b, -1.0)]
            structure.add(CONCRETE, prism("x", outline, sorted((end * (half - 0.4), end * (half - 0.9)))))
    return structure


def avignon_covered_trench(level):
    """Western mouth of the covered trench of the high-speed line, which passes under the bridge of the line to Avignon.

    `x` along the high-speed line, 0 at the mouth, growing out of it towards Lyon. `h` 0 is the ground beside the trench."""
    structure = Structure("avignon_covered_trench", level)
    half, floor, far = 6.3, -8.6, 78.0
    for side in (-1, 1):
        structure.add(CONCRETE, box((-24.0, far), sorted((side * half, side * (half + 0.8))), (floor, 0.95)), plain=True)
        structure.add(CONCRETE, box((-24.0, far), sorted((side * (half - 0.12), side * (half + 0.92))), (0.95, 1.2)))
        rails(structure, (0.3, far), side * (half + 0.4), 1.2, (0.55, 1.05), 2.0)
        if level < 2:
            structure.add("bridge_concrete_dark", box((0.0, far), sorted((side * (half - 1.1), side * half)), (floor, floor + 0.75)), plain=True)
            for index in range(13 if level == 0 else 0):
                x = 3.0 + 6.0 * index
                structure.add("bridge_concrete_dark", box((x - 0.03, x + 0.03), sorted((side * (half - 0.015), side * (half + 0.1))), (floor + 0.75, 0.95)), plain=True)
    structure.add("high_speed_ballast", box((-24.0, far), (-half, half), (floor - 0.4, floor + 0.3)), plain=True)
    for b in (-2.97, -1.53, 1.53, 2.97) if level < 2 else ():
        structure.add("bare_steel", box((-24.0, far), (b - 0.036, b + 0.036), (floor + 0.3, floor + 0.48)), plain=True)
    # Roof slab with its two rows of vents, a service room beside it, and the dark of the tunnel behind.
    structure.add(CONCRETE, box((-24.0, 0.0), (-half - 0.8, half + 0.8), (0.5, 1.75)))
    structure.add(CONCRETE, box((-24.0, 0.15), (-half - 0.9, half + 0.9), (1.75, 2.0)))
    for x in (-15.0, -7.0):
        for b in (-3.0, 0.0, 3.0):
            structure.add("steel_mesh", box((x - 1.6, x + 1.6), (b - 0.9, b + 0.9), (2.0, 2.08)), plain=True)
            structure.add("bridge_concrete_dark", box((x - 1.8, x + 1.8), (b - 1.1, b + 1.1), (2.0, 2.04)), plain=True)
    structure.add("tunnel_shade", box((-24.2, -23.8), (-half, half), (floor, 0.5)), plain=True)
    structure.add(CONCRETE, box((-16.0, -4.0), (half + 0.9, half + 7.5), (-0.4, 3.0)))
    structure.add(CONCRETE, box((-16.2, -3.8), (half + 0.85, half + 7.7), (3.0, 3.25)))
    structure.add("joinery", box((-4.05, -3.94), (half + 3.2, half + 4.4), (0.0, 2.1)), plain=True)
    return structure


# City walls ----------------------------------------------------------------------------------------------------------


def battlements(structure, x_range, b_range, low, wide=1.55, gap=0.85, merlon=1.15, axis="x"):
    """Merlons with a sloping top on a wall. Whole ones only, at both ends."""
    start, end = x_range
    count = max(1, round((end - start + gap) / (wide + gap)))
    wide = (end - start - gap * (count - 1)) / count
    for index in range(count):
        low_x = start + index * (wide + gap)
        span = (low_x, low_x + wide)
        body, cap = (span, b_range), ((span[0] - 0.04, span[1] + 0.04), (b_range[0] - 0.06, b_range[1] + 0.06))
        if axis == "b":
            body, cap = body[::-1], cap[::-1]
        structure.add("avignon_wall_stone", box(*body, (low, low + merlon)), plain=True)
        if structure.level < 2:
            structure.add("avignon_wall_dressed", box(*cap, (low + merlon, low + merlon + 0.14)))


def machicolation(structure, x_range, face, low, high, out, axis="b"):
    """Row of three-step corbels joined by small pointed arches, that carries a parapet. `axis` is the way it faces."""
    level = structure.level
    count = max(2, round((x_range[1] - x_range[0]) / 1.12) + 1)
    side = 1 if out > 0 else -1
    pitch = (x_range[1] - x_range[0] - 0.34) / (count - 1)
    turn = lambda across, away: (across, away) if axis == "b" else (away, across)
    if level < 2:
        for index in range(count):
            x = x_range[0] + 0.17 + pitch * index
            for step in range(3 if level == 0 else 1):
                top = low + (high - low) * 0.62 - step * 0.34
                reach = abs(out) * (1 - step * 0.3)
                structure.add("avignon_wall_dressed", box(*turn((x - 0.17, x + 0.17), sorted((face - side * 0.05, face + side * reach))), (top - 0.33 if level == 0 else top - 0.8, top)), plain=True)
            if index < count - 1:
                left, right = x + 0.17, x + pitch - 0.17
                spring, peak = low + (high - low) * 0.62, high - 0.06
                middle = (left + right) / 2
                curve = [(left, spring), (left + 0.05, spring + (peak - spring) * 0.55), (middle, peak), (right - 0.05, spring + (peak - spring) * 0.55), (right, spring)]
                outline = [(left - 0.17, spring), *curve, (right + 0.17, spring), (right + 0.17, high), (left - 0.17, high)]
                structure.add("avignon_wall_dressed", prism(axis, outline, sorted((face + out - side * 0.35, face + out))), plain=True)
    else:
        structure.add("avignon_wall_dressed", box(*turn(x_range, sorted((face, face + out * 0.6))), (low, high)), plain=True)


def avignon_wall_section(level):
    """24 m of the 14th-century wall, with its walkway. Outside at positive `b`."""
    structure = Structure("avignon_wall_section", level)
    half, walk = 12.0, 6.3
    structure.add("avignon_wall_stone", box((-half, half), (-2.4, 0.0), (-1.0, walk)), plain=True)
    structure.add("avignon_wall_dressed", box((-half, half), (-0.5, 0.12), (walk - 0.35, walk - 0.1)))
    structure.add("avignon_wall_stone", box((-half, half), (-0.62, 0.0), (walk, walk + 0.75)), plain=True)
    battlements(structure, (-half + 0.42, half - 0.42), (-0.6, -0.02), walk + 0.75)
    # Batter of the foot, and the corbels of the walkway towards the town.
    structure.add("avignon_wall_stone", prism("x", [(-0.05, -1.0), (0.35, -1.0), (0.0, 1.5), (-0.05, 1.5)], (-half, half)), plain=True)
    structure.add("avignon_wall_dressed", box((-half, half), (-2.85, -2.35), (walk - 0.25, walk)), plain=True)
    if level == 0:
        for index in range(12):
            x = -half + 1.0 + 2.0 * index
            structure.add("avignon_wall_dressed", box((x - 0.15, x + 0.15), (-2.8, -2.35), (walk - 0.75, walk - 0.25)), plain=True)
        for x in (-6.0, 6.0):
            structure.add("tunnel_shade", box((x - 0.05, x + 0.05), (-0.1, 0.012), (3.2, 4.4)), plain=True)
    return structure


def avignon_wall_tower(level):
    """Square tower that stands out of the wall by 4.9 m, open towards the town."""
    structure = Structure("avignon_wall_tower", level)
    half, out, top, stone = 4.1, 4.7, 7.9, "avignon_wall_stone"
    structure.add(stone, box((-half, half), (-2.4, out), (-1.0, top)), plain=True)
    structure.add(stone, prism("x", [(out - 0.05, -1.0), (out + 0.4, -1.0), (out, 1.5), (out - 0.05, 1.5)], (-half, half)), plain=True)
    reach, floor = 0.62, top + 0.55
    machicolation(structure, (-half - reach, half + reach), out, top - 1.25, floor, reach)
    for side in (-1, 1):
        machicolation(structure, (0.0, out), side * half, top - 1.25, floor, side * reach, "x")
    wall = 0.5
    structure.add(stone, box((-half - reach, half + reach), (out + reach - wall, out + reach), (floor, floor + 0.7)), plain=True)
    battlements(structure, (-half - reach, half + reach), (out + reach - wall + 0.02, out + reach - 0.02), floor + 0.7, 1.5, 0.85)
    for side in (-1, 1):
        b_side = sorted((side * (half + reach), side * (half + reach - wall)))
        structure.add(stone, box(b_side, (-2.4, out + reach - wall), (floor, floor + 0.7)), plain=True)
        battlements(structure, (-2.4, out + reach - wall - 0.85), (b_side[0] + 0.02, b_side[1] - 0.02), floor + 0.7, 1.4, 0.85, axis="b")
        structure.add(stone, box(sorted((side * half, side * (half + reach))), (-2.4, 0.0), (top - 0.3, floor)), plain=True)
    structure.add(stone, box((-half, half), (-2.4, out), (top, floor)), plain=True)
    if level < 2:
        # Blocked window in the front, slits on the sides.
        frame = [(-0.75, 3.2), (0.75, 3.2), (0.75, 4.6), (0.0, 5.35), (-0.75, 4.6)]
        inner = [(-0.55, 3.35), (0.55, 3.35), (0.55, 4.5), (0.0, 5.05), (-0.55, 4.5)]
        structure.add("avignon_wall_dressed", prism("b", frame, (out - 0.05, out + 0.06), [inner]), plain=True)
        for side in (-1, 1):
            structure.add("tunnel_shade", box(sorted((side * (half - 0.1), side * (half + 0.012))), (2.3, 2.42), (3.4, 4.8)), plain=True)
    return structure


def avignon_saint_roch_gate(level):
    """Porte Saint-Roch: a tall gatehouse with a pointed arch between two lower wings, all on machicolations."""
    structure = Structure("avignon_saint_roch_gate", level)
    stone, dressed = "avignon_wall_stone", "avignon_wall_dressed"
    steps = (10, 5, 2)[level]
    half, out, top, reach = 5.3, 5.2, 9.2, 0.65
    # Pointed arch: two arcs struck from the opposite springings.
    wide, spring = 2.4, 3.1
    rise = lambda grow: [(wide + grow - (2 * wide + grow) * (1 - math.cos(math.radians(60) * step / steps)), spring + (2 * wide + grow) * math.sin(math.radians(60) * step / steps)) for step in range(steps + 1)]
    right = [(max(0.0, x), h) for x, h in rise(0.0)]
    right[-1] = (0.0, right[-1][1])
    arch = [(wide, -1.0), *right, *[(-x, h) for x, h in reversed(right[:-1])], (-wide, -1.0)]
    structure.add(stone, prism("b", [(-half, -1.0), (-half, top), (half, top), (half, -1.0), *arch], (-3.0, out)), plain=True)
    if level < 2:
        grown = [(x * 1.0 + 0.45 * (x / wide if x > 0.3 else 0), h + 0.45 * (1 - x / wide)) for x, h in right]
        grown[-1] = (0.0, right[-1][1] + 0.55)
        outer = [(wide + 0.45, -1.0), *grown, *[(-x, h) for x, h in reversed(grown[:-1])], (-wide - 0.45, -1.0)]
        structure.add(dressed, prism("b", arch[::-1] + outer, (out - 0.1, out + 0.1)), plain=True)
    floor = top + 0.55
    machicolation(structure, (-half - reach, half + reach), out, top - 1.25, floor, reach)
    wall = 0.55
    structure.add(stone, box((-half, half), (-3.0, out), (top, floor)), plain=True)
    structure.add(stone, box((-half - reach, half + reach), (out + reach - wall, out + reach), (floor, floor + 1.0)), plain=True)
    battlements(structure, (-half - reach, half + reach), (out + reach - wall + 0.02, out + reach - 0.02), floor + 1.0, 1.7, 0.9, 1.3)
    for side in (-1, 1):
        across = sorted((side * (half + reach), side * (half + reach - wall)))
        machicolation(structure, (0.6, out), side * half, top - 1.25, floor, side * reach, "x")
        structure.add(stone, box(across, (0.6, out + reach - wall), (floor, floor + 1.0)), plain=True)
        battlements(structure, (0.6, out + reach - wall - 0.9), (across[0] + 0.02, across[1] - 0.02), floor + 1.0, 1.5, 0.9, 1.3, axis="b")
        # Lower wing, a little set back.
        near, far, wing_out, wing_top = side * half, side * (half + 5.2), 3.6, 6.9
        span = sorted((near, far))
        structure.add(stone, box(span, (-2.4, wing_out), (-1.0, wing_top)), plain=True)
        machicolation(structure, (span[0] + (reach if side > 0 else 0), span[1] - (0 if side > 0 else reach)), wing_out, wing_top - 1.25, wing_top + 0.55, reach)
        structure.add(stone, box(span, (-2.4, wing_out), (wing_top, wing_top + 0.55)), plain=True)
        structure.add(stone, box(span, (wing_out + reach - wall, wing_out + reach), (wing_top + 0.55, wing_top + 1.2)), plain=True)
        battlements(structure, (span[0] + (reach + 0.1 if side > 0 else 0), span[1] - (0 if side > 0 else reach + 0.1)), (wing_out + reach - wall + 0.02, wing_out + reach - 0.02), wing_top + 1.2)
    return structure


MODELS = {
    name: globals()[name]
    for name in (
        "rhone_rail_bridge_span", "rhone_rail_bridge_pier", "rhone_rail_bridge_end", "beaucaire_viaduct_section", "beaucaire_viaduct_end",
        "durance_viaduct_section", "durance_viaduct_end", "beaucaire_tunnel_east_portal", "beaucaire_tunnel_west_portal", "beaucaire_tunnel_bore",
        "pont_du_gard_high_speed_bridge", "avignon_covered_trench", "avignon_wall_section", "avignon_wall_tower", "avignon_saint_roch_gate",
    )
}  # fmt: skip

if __name__ == "__main__":
    publish(MODELS)
