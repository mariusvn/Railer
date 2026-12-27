"""Shapes for buildings and bridges.

Models are written in metres in the site frame of the REFERENCES.md files: `x` along the building, `b` across it
(positive towards the town) and `h` above the top of the rail. The GLB has X = x, Y = h, Z = b.

Solids are collected by material, so that a model is exported as a handful of parts. Round shapes are faceted on
purpose, to control the triangle count. Parts whose name starts with `smooth_` are shaded smooth by
assets/blender/optimize_building.py.
"""

import math

import build123d as bd
from bd_materials import metals

APPEARANCES = {
    # name: (sRGB colour, metallic, roughness)
    "limestone": ("#B9A687", 0.0, 0.9),
    "grey_stone": ("#8E7D68", 0.0, 0.92),
    "quay_stone": ("#A79F90", 0.0, 0.95),
    "render_ochre": ("#D6A65C", 0.0, 0.92),
    "render_cream": ("#CFB49C", 0.0, 0.92),
    "render_grey": ("#A3988A", 0.0, 0.95),
    "render_white": ("#E6E2D8", 0.0, 0.9),
    "roof_tiles": ("#774A39", 0.0, 0.9),
    "roof_sheet": ("#57565A", 0.2, 0.7),
    "rooflight": ("#EDE6D0", 0.0, 0.6),
    "zinc": ("#8D9092", 0.6, 0.5),
    "joinery": ("#77775A", 0.0, 0.6),
    "window_dark": ("#3D443F", 0.0, 0.4),
    "glass": ("#33424A", 0.0, 0.08),
    "painted_steel_green": ("#3F6152", 0.0, 0.6),
    "painted_steel_pale_green": ("#9DB3A4", 0.0, 0.65),
    "painted_steel_red": ("#7E2C27", 0.0, 0.65),
    "painted_steel_white": ("#DDE0DE", 0.0, 0.5),
    "painted_steel_light_grey": ("#C3CACC", 0.0, 0.55),
    "painted_steel_dark": ("#3A3D3F", 0.1, 0.5),
    "steel_mesh": ("#4B4E50", 0.2, 0.6),
    "concrete": ("#A9A59B", 0.0, 0.92),
    "brick": ("#7D6552", 0.0, 0.92),
    "timber": ("#6B4B3C", 0.0, 0.85),
    "clock_face": ("#F2F0E8", 0.0, 0.4),
    "bare_steel": ("#5F5049", 0.6, 0.6),
}


def material(name):
    colour, metallic, roughness = APPEARANCES[name]
    result = metals.custom_metal(name, density=2000)
    result.pbr = result.pbr.override(color=colour, metalness=metallic, roughness=roughness)
    return result


def to_cad(point):
    x, b, h = point
    return (1000 * x, -1000 * b, 1000 * h)


def polygon(points):
    return bd.Wire.make_polygon([to_cad(point) for point in points], close=True)


def outwards(solid):
    return solid if solid.volume > 0 else bd.Solid(solid.wrapped.Reversed())


def swept(outline, direction, holes=()):
    """Straight extrusion of a flat outline."""
    face = bd.Face(polygon(outline), [polygon(hole) for hole in holes])
    return outwards(bd.Solid.extrude(face, bd.Vector(*to_cad(direction))))


def box(x_range, b_range, h_range):
    (x0, x1), (b0, b1), (h0, h1) = x_range, b_range, h_range
    return swept([(x0, b0, h0), (x1, b0, h0), (x1, b1, h0), (x0, b1, h0)], (0, 0, h1 - h0))


def prism(axis, outline, extent, holes=()):
    """Outline in the two other coordinates, in the order x, b, h."""
    start, end = extent
    index = "xbh".index(axis)

    def lift(point):
        return (*point[:index], start, *point[index:])

    direction = [0, 0, 0]
    direction[index] = end - start
    return swept([lift(point) for point in outline], direction, [[lift(point) for point in hole] for hole in holes])


def beam(start, end, width, depth, side=None):
    """Rectangular bar between two points. `side` is the direction of the width, horizontal by default."""
    start, end = bd.Vector(*start), bd.Vector(*end)
    along = (end - start).normalized()
    if side is None:
        side = (0, 0, 1) if abs(along.Z) < 0.999 else (0, 1, 0)
        side = along.cross(bd.Vector(*side)) if abs(along.Z) < 0.999 else bd.Vector(1, 0, 0)
    side = bd.Vector(*side).normalized() * (width / 2)
    top = along.cross(side).normalized() * (depth / 2)
    corners = [start + side + top, start - side + top, start - side - top, start + side - top]
    return swept([tuple(corner) for corner in corners], tuple(end - start))


def round_bar(start, end, radius, sides=6):
    start, end = bd.Vector(*start), bd.Vector(*end)
    along = (end - start).normalized()
    first = along.cross(bd.Vector(0, 0, 1) if abs(along.Z) < 0.9 else bd.Vector(1, 0, 0)).normalized()
    second = along.cross(first)
    ring = [
        start + first * (radius * math.cos(2 * math.pi * step / sides))
        + second * (radius * math.sin(2 * math.pi * step / sides))
        for step in range(sides)
    ]  # fmt: skip
    return swept([tuple(point) for point in ring], tuple(end - start))


def polyhedron(faces):
    return outwards(bd.Solid(bd.Shell([bd.Face(polygon(face)) for face in faces])))


def upright(x, b, profile, sides=8):
    """Turned shape around a vertical axis. Profile: (height, radius), from bottom to top."""
    def ring(height, radius):
        angles = [2 * math.pi * (step + 0.5) / sides for step in range(sides)]
        return [(x + radius * math.cos(angle), b + radius * math.sin(angle), height) for angle in angles]

    rings = [ring(*point) for point in profile]
    faces = [bd.Face(polygon(rings[0])), bd.Face(polygon(rings[-1]))]
    for lower, upper in zip(rings, rings[1:]):
        for step in range(sides):
            following = (step + 1) % sides
            faces.append(bd.Face(polygon([lower[step], lower[following], upper[following], upper[step]])))
    return outwards(bd.Solid(bd.Shell(faces)))


def arc(centre, radius, start_degrees, end_degrees, steps):
    angles = [math.radians(start_degrees + (end_degrees - start_degrees) * step / steps) for step in range(steps + 1)]
    return [(centre[0] + radius * math.cos(angle), centre[1] + radius * math.sin(angle)) for angle in angles]


def arched(centre, half_width, sill, crown, steps):
    """Outline of a round-headed opening."""
    head = arc((centre, crown - half_width), half_width, 0, 180, steps)
    return [(centre - half_width, sill), (centre + half_width, sill), *head]


def arch_ring(centre, half_width, sill, crown, thickness, steps):
    """Outline of the stone frame around a round-headed opening."""
    inner = arched(centre, half_width, sill, crown, steps)[1:]
    outer = arched(centre, half_width + thickness, sill, crown + thickness, steps)[1:]
    return [*inner, (centre - half_width, sill), (centre - half_width - thickness, sill), *reversed(outer)]


def lattice_post(start, end, width, depth, panels, member=0.09):
    """Two channels joined by zigzag lacing on both faces. `width` is along b, or along x when negative."""
    axis = (0, 1, 0) if width > 0 else (1, 0, 0)
    start, end, axis = bd.Vector(*start), bd.Vector(*end), bd.Vector(*axis)
    across = axis * (abs(width) / 2)
    solids = [beam(tuple(start + side), tuple(end + side), member, depth, tuple(axis)) for side in (across, -across)]
    facing = axis.cross((end - start).normalized()).normalized() * (depth / 2)
    for face in (facing, -facing):
        for panel in range(panels):
            here, there = (across, -across) if panel % 2 else (-across, across)
            low = start + (end - start) * (panel / panels) + here + face
            high = start + (end - start) * ((panel + 1) / panels) + there + face
            solids.append(beam(tuple(low), tuple(high), member * 0.8, member * 0.35, tuple(axis)))
    return solids


def railing(points, height=1.05, spacing=1.6, rails=(1.0, 0.55), radius=0.022):
    """Posts and horizontal rails along a line of points on the walking surface."""
    solids = []
    for start, end in zip(points, points[1:]):
        start, end = bd.Vector(*start), bd.Vector(*end)
        for share in rails:
            lift = bd.Vector(0, 0, height * share)
            solids.append(round_bar(tuple(start + lift), tuple(end + lift), radius, 4))
        if spacing:
            count = max(1, round((end - start).length / spacing))
            for index in range(count + 1):
                foot = start + (end - start) * (index / count)
                solids.append(round_bar(tuple(foot), tuple(foot + bd.Vector(0, 0, height)), radius, 4))
    return solids


class Structure:
    """Solids of one node, sorted by material."""

    def __init__(self, label):
        self.label = label
        self.solids = {}

    def add(self, material_name, *solids, smooth=False):
        self.solids.setdefault((material_name, smooth), []).extend(solids)

    def assembly(self, *children, origin=(0, 0, 0)):
        marker = bd.Box(1, 1, 1).moved(bd.Location(to_cad(origin)))
        marker.label = "origin"
        marker.material = material("limestone")
        parts = [marker]
        for (material_name, smooth), solids in self.solids.items():
            part = bd.Compound(solids)
            part.label = ("smooth_" if smooth else "") + material_name
            part.material = material(material_name)
            parts.append(part)
        return bd.Compound(children=[*parts, *children], label=self.label)
