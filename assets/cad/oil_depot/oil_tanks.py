"""Tanks of the oil depot of Frontignan, one shape in the sizes of the depot. Sources: REFERENCES.md.

The origin is in the middle of the tank, on the ground.
"""

import math
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import APPEARANCES, Structure, beam, loft, polyhedron, round_bar  # noqa: E402

APPEARANCES.update({
    "tank_shell": ("#D3D2CA", 0.0, 0.6),
    "tank_roof": ("#CFCDC2", 0.0, 0.65),
    "tank_dome": ("#A8AEB2", 0.4, 0.45),
    "tank_steel": ("#A39A8C", 0.1, 0.7),
})  # fmt: skip


@dataclass
class Tank:
    diameter: float
    # Top of the shell.
    height: float
    roof: str
    # Of the middle of the roof, or of the floating roof.
    roof_height: float


TANKS = {
    "cone_28m_oil_tank": Tank(27.7, 19.4, "cone", 21.8),
    "cone_31m_oil_tank": Tank(31.0, 19.2, "cone", 21.8),
    "open_28m_oil_tank": Tank(27.5, 18.4, "floating", 14.3),
    "open_31m_oil_tank": Tank(30.9, 18.4, "floating", 12.0),
    "open_42m_oil_tank": Tank(42.5, 15.2, "floating", 13.5),
    "open_50m_oil_tank": Tank(50.0, 15.2, "floating", 10.0),
    "dome_50m_oil_tank": Tank(50.5, 19.2, "dome", 26.7),
    "open_70m_oil_tank": Tank(70.0, 15.5, "floating", 12.0),
    "dome_71m_oil_tank": Tank(70.9, 15.0, "dome", 24.0),
    "open_82m_oil_tank": Tank(82.0, 15.0, "floating", 12.0),
    "cone_17m_oil_tank": Tank(16.9, 17.1, "cone", 18.4),
    "cone_7m_oil_tank": Tank(6.6, 7.5, "cone", 8.3),
}


def ring(radius, height, sides):
    return [(radius * math.cos(2 * math.pi * step / sides), radius * math.sin(2 * math.pi * step / sides), height) for step in range(sides)]


def hoop(structure, material, inner, outer, low, high, sides):
    """Ring of a rectangular section."""
    rings = [ring(*point, sides) for point in ((inner, low), (outer, low), (outer, high), (inner, high))]
    faces = []
    for index, lower in enumerate(rings):
        upper = rings[(index + 1) % 4]
        faces += [[lower[step], lower[(step + 1) % sides], upper[(step + 1) % sides], upper[step]] for step in range(sides)]
    structure.add(material, polyhedron(faces, 60), plain=True)


def tank(sizes, name):
    def build(level):
        structure = Structure(name, level)
        radius, height = sizes.diameter / 2, sizes.height
        sides = (48 if radius > 10 else 24, 32 if radius > 10 else 12, 20 if radius > 10 else 8)[level]
        if sizes.roof == "floating":
            hoop(structure, "tank_shell", radius - 0.12, radius, -0.8, height, sides)
            structure.add("tank_roof", loft([ring(radius - 0.12, sizes.roof_height - 0.4, sides), ring(radius - 0.12, sizes.roof_height, sides)], 60))
        else:
            structure.add("tank_shell", loft([ring(radius, -0.8, sides), ring(radius, height, sides)], 60))
            roof(structure, sizes, radius, sides)
        if level < 2:
            # Stiffening walkway around the top, then a smaller ring.
            hoop(structure, "tank_shell", radius - 0.01, radius + 0.75, height - 1.1, height - 0.95, sides)
            if radius > 12:
                hoop(structure, "tank_shell", radius - 0.01, radius + 0.25, height * 0.62, height * 0.62 + 0.15, sides)
        if level == 0:
            hoop(structure, "tank_steel", radius + 0.7, radius + 0.74, height - 0.05, height + 0.0, sides)
            stairs(structure, radius, height - 1.0)
        return structure.assembly()

    return build


def roof(structure, sizes, radius, sides):
    material = "tank_dome" if sizes.roof == "dome" else "tank_roof"
    steps = {"cone": (0, 1), "dome": ((0, 0.25, 0.5, 0.75, 1), (0, 0.5, 1), (0, 1))[structure.level]}[sizes.roof]
    rise = sizes.roof_height - sizes.height
    rings = []
    for share in steps:
        reach = max(0.02, 1 - share)
        climb = 1 - reach**2 if sizes.roof == "dome" else share
        rings.append(ring((radius + 0.1) * reach, sizes.height + rise * climb, sides))
    structure.add(material, loft([ring(radius + 0.1, sizes.height - 0.15, sides), *rings], 60))
    if structure.level < 2:
        structure.add("tank_steel", round_bar((0.8, 0, sizes.roof_height - 0.4), (0.8, 0, sizes.roof_height + 1.0), 0.35, 8))


def stairs(structure, radius, top):
    """Up along the shell: two strings and a handrail."""
    run = top / math.tan(math.radians(40))
    parts = max(6, round(run / 2.0))
    start = math.radians(200)
    for inset, rise, width, depth in ((0.08, 0, 0.05, 0.28), (0.85, 0, 0.05, 0.28), (0.85, 1.05, 0.05, 0.05), (0.46, 0.02, 0.75, 0.04)):
        points = []
        for step in range(parts + 1):
            angle = start + run * step / parts / radius
            points.append(((radius + inset) * math.cos(angle), (radius + inset) * math.sin(angle), top * step / parts + rise))
        for first, second in zip(points, points[1:]):
            structure.add("tank_steel", beam(first, second, width, depth), plain=True)


MODELS = {name: tank(sizes, name) for name, sizes in TANKS.items()}
