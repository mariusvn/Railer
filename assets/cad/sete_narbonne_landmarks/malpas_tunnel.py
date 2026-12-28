"""Portal of the Malpas tunnel, the same at both ends, and its vault. Sources and confidence: REFERENCES.md.

`x` 0 is the face of the portal and grows out of the tunnel, along the line. `b` 0 midway between the tracks, `h` 0 on the rail.
"""

import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parents[1] / name) for name in ("shared", "sete_station")]
from structure_document import publish  # noqa: E402
from structure_shapes import APPEARANCES, ARRISES, Solid, Structure, arc, box, polyhedron, prism  # noqa: E402

APPEARANCES.update({
    "tunnel_stone": ("#6E675C", 0.0, 0.95),
    "tunnel_dressed_stone": ("#7E776A", 0.0, 0.95),
    "tunnel_rubble": ("#A39B8D", 0.0, 0.95),
    "tunnel_lining": ("#3E3A35", 0.0, 0.97),
})  # fmt: skip
ARRISES.update({"tunnel_stone": 0.03, "tunnel_dressed_stone": 0.03})
STONE, DRESSED, RUBBLE = "tunnel_stone", "tunnel_dressed_stone", "tunnel_rubble"
RADIUS, SPRINGING, FOOT = 4.3, 2.15, -1.2
# The line climbs towards Sète: 0.95 m between the portals, 507 m apart.
SLOPE = 0.95 / 507


def opening(grow, steps):
    """Horseshoe outline (b, h) from the foot on the left, over the crown, to the right."""
    size = RADIUS + grow
    curve = arc((0, SPRINGING), size, 0, 180, steps)[::-1]
    return [(-size + 0.12, FOOT), *curve, (size - 0.12, FOOT)]


def malpas_tunnel_portal(level):
    structure = Structure("malpas_tunnel_portal", level)
    steps = (24, 12, 6)[level]
    half, cornice, top, inside = 6.25, 7.55, 8.55, -14.0
    face = opening(0, steps)
    # Head wall.
    wall = [(-half, FOOT), *face, (half, FOOT), (half, cornice), (-half, cornice)]
    structure.add(STONE, prism("x", wall, (-1.0, 0.0)), plain=True)
    structure.add(DRESSED, box((-0.9, 0.32), (-half - 0.2, half + 0.2), (cornice, cornice + 0.34)))
    structure.add(STONE, box((-0.8, 0.02), (-half, half), (cornice + 0.34, top)))
    structure.add(DRESSED, box((-0.95, 0.22), (-half - 0.15, half + 0.15), (top, top + 0.3)))
    # Vault behind it, open at the back into the tunnel of the engine.
    outer = opening(0.7, steps)
    structure.add("tunnel_lining", prism("x", outer + face[::-1], (inside, -0.98)), plain=True)
    if level < 2:
        # Ring of rock-faced stones, and dressed courses on both sides of it.
        count = 25 if level == 0 else 1
        if level == 1:
            structure.add(DRESSED, prism("x", opening(0.72, steps) + face[::-1], (-0.1, 0.1)), plain=True)
        else:
            for index in range(count):
                low, high = (180 * (index + shift) / count for shift in (0.035, 0.965))
                line = lambda size: arc((0, SPRINGING), size, low, high, 2)
                long = 0.82 if index % 2 == 0 else 0.68
                structure.add(DRESSED, prism("x", line(RADIUS) + line(RADIUS + long)[::-1], (-0.1, 0.13 if index % 2 else 0.17)))
            for side in (-1, 1):
                for row in range(6):
                    low = -0.75 + row * 0.48
                    structure.add(DRESSED, box((-0.1, 0.12), sorted((side * (RADIUS - 0.02), side * (RADIUS + (0.85 if row % 2 else 0.6)))), (low + 0.015, low + 0.465)))
                for row in range(18):
                    low = -0.75 + row * 0.46
                    reach = half - (1.0 if row % 2 else 0.65)
                    if low + 0.45 < cornice:
                        structure.add(DRESSED, box((-0.1, 0.1), sorted((side * reach, side * (half + 0.03))), (low + 0.012, low + 0.448)))
    # Rubble walls along the cutting, leaning back, lower as they leave the portal.
    for side in (-1, 1):
        inner = half - 0.55
        far, near_top, far_top = 15.0, top - 0.2, 1.6
        lean = lambda height: side * (inner + 0.18 * (height - FOOT))
        front = [(0.0, lean(FOOT), FOOT), (far, lean(FOOT), FOOT), (far, lean(far_top), far_top), (0.0, lean(near_top), near_top)]
        back = [(x, b + side * 0.8, h) for x, b, h in front]
        faces = [front, back] + [[front[index], front[(index + 1) % 4], back[(index + 1) % 4], back[index]] for index in range(4)]
        structure.add(RUBBLE, polyhedron(faces), plain=True)
        coping = [(-0.05, lean(near_top) - side * 0.12, near_top), (far + 0.1, lean(far_top) - side * 0.12, far_top), (far + 0.1, lean(far_top) + side * 0.9, far_top), (-0.05, lean(near_top) + side * 0.9, near_top)]
        cap = [(x, b, h + 0.25) for x, b, h in coping]
        structure.add(DRESSED, polyhedron([coping, cap] + [[coping[index], coping[(index + 1) % 4], cap[(index + 1) % 4], cap[index]] for index in range(4)]))
        if level == 0:
            structure.add("concrete", prism("x", [(side * (inner - 0.75), -0.75), (side * (inner + 0.1), -0.75), (side * (inner + 0.1), 0.05), (side * (inner - 0.2), 0.05)], (0.1, far)))
    # Second wall, higher and further back, that holds the slope.
    structure.add(RUBBLE, box((-4.4, -3.7), (-half - 1.6, half + 1.6), (top - 1.5, top + 2.0)))
    structure.add(DRESSED, box((-4.5, -3.5), (-half - 1.75, half + 1.75), (top + 2.0, top + 2.28)))
    return structure


def malpas_tunnel_bore(level):
    """The vault between the two portals, whose own vaults it overlaps a little. `x` 0 in the middle, growing towards Sète."""
    structure = Structure("malpas_tunnel_bore", level)
    steps, half_length = (24, 12, 6)[level], 241.0
    # A little wider than the vault of the portals, so that the two surfaces never touch.
    inner, outer = opening(0.05, steps), opening(0.7, steps)
    pieces = 1 if level == 2 else 20
    for index in range(pieces):
        x0, x1 = (-half_length + 2 * half_length * share / pieces for share in (index, index + 1))
        structure.add("tunnel_lining", prism("x", outer + inner[::-1], (x0, x1)), plain=True)
        if level == 0:
            # Joint of the vault, and a refuge on each side.
            structure.add("tunnel_stone", prism("x", opening(0.06, steps) + opening(0.0, steps)[::-1], (x0 - 0.2, x0 + 0.2)), plain=True)
            middle = (x0 + x1) / 2
            for side in (-1, 1):
                wall = side * (RADIUS - 0.09)
                structure.add("window_dark", box((middle - 0.7, middle + 0.7), sorted((wall, wall + side * 0.2)), (-0.6, 1.45)), plain=True)
                for low, high, near, far in ((1.45, 1.7, middle - 0.95, middle + 0.95), (-0.6, 1.45, middle - 0.95, middle - 0.7), (-0.6, 1.45, middle + 0.7, middle + 0.95)):
                    structure.add("tunnel_dressed_stone", box((near, far), sorted((wall - side * 0.06, wall + side * 0.2)), (low, high)), plain=True)
    if level < 2:
        for side in (-1, 1):
            structure.add("concrete", box((-half_length, half_length), sorted((side * (RADIUS - 0.55), side * (RADIUS + 0.1))), (-0.9, -0.35)), plain=True)
            structure.add("painted_steel_dark", box((-half_length, half_length), sorted((side * (RADIUS - 0.12), side * RADIUS)), (1.95, 2.1)), plain=True)
    climb = lambda loop: [(x, b, h + x * SLOPE) for x, b, h in loop]
    for material, solids in structure.solids.items():
        structure.solids[material] = [Solid([[climb(loop) for loop in face] for face in solid.faces], solid.crease) for solid in solids]
    return structure


MODELS = {"malpas_tunnel_portal": malpas_tunnel_portal, "malpas_tunnel_bore": malpas_tunnel_bore}

if __name__ == "__main__":
    publish(MODELS)
