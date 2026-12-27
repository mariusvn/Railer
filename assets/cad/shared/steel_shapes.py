"""Shape and material helpers. Lengths in millimetres, Z up."""

import math

import build123d as bd
from bd_materials import metals

APPEARANCES = {
    # name: (sRGB colour, metallic, roughness)
    "painted_steel": ("#74402F", 0.0, 0.75),
    "floor_steel": ("#6A4B36", 0.1, 0.9),
    "bogie_steel": ("#574C43", 0.2, 0.8),
    "bare_steel": ("#A39E97", 0.9, 0.35),
    "safety_yellow": ("#D6A216", 0.0, 0.6),
    "livery": ("#FFFFFF", 0.0, 0.35),
    "window_band": ("#0C0E10", 0.0, 0.12),
    "dark_panel": ("#2B2E31", 0.0, 0.5),
    "skirt_paint": ("#5F6468", 0.1, 0.5),
    "cast_iron": ("#3A3733", 0.4, 0.65),
    "coupler_steel": ("#45484A", 0.5, 0.5),
    "rubber": ("#141414", 0.0, 0.9),
    "roof_equipment": ("#4A4C4C", 0.2, 0.75),
    "roof_dark": ("#1D1E1E", 0.1, 0.85),
    "headlight": ("#D5D9DB", 0.1, 0.15),
    "tail_light": ("#4F0F10", 0.0, 0.2),
    "carbon": ("#1A1A1A", 0.0, 0.7),
    "insulator": ("#7A3B26", 0.0, 0.3),
    "interior_floor": ("#4B4F55", 0.0, 0.85),
    "interior_wall": ("#C9C7BF", 0.0, 0.7),
    "interior_ceiling": ("#DEDDD8", 0.0, 0.8),
    "interior_seat": ("#3C5668", 0.0, 0.9),
    "glass": ("#1A2226", 0.0, 0.05),
}
OPACITIES = {"glass": 0.35}


def steel(material_name):
    colour, metallic, roughness = APPEARANCES[material_name]
    material = metals.custom_metal(material_name, density=7850)
    material.pbr = material.pbr.override(color=colour, metalness=metallic, roughness=roughness)
    if material_name in OPACITIES:
        material.pbr = material.pbr.override(opacity=OPACITIES[material_name])
    return material


def finish(shape, label, material_name):
    shape.label = label
    shape.material = steel(material_name)
    return shape


def box(label, material_name, x_range, y_range, z_range):
    sizes = [high - low for low, high in (x_range, y_range, z_range)]
    corner = bd.Location((x_range[0], y_range[0], z_range[0]))
    return finish(bd.Solid.make_box(*sizes).moved(corner), label, material_name)


def prism(label, material_name, axis, outline, extent, hole=None):
    """Extrude an outline along "x" (outline in y, z) or "y" (outline in x, z)."""
    start, end = extent
    if axis == "x":
        to_space, direction = (lambda point: (start, *point)), (end - start, 0, 0)
    else:
        to_space, direction = (lambda point: (point[0], start, point[1])), (0, end - start, 0)
    wires = [
        bd.Wire.make_polygon([to_space(point) for point in points], close=True)
        for points in (outline, hole)
        if points
    ]
    return finish(bd.Solid.extrude(bd.Face(wires[0], wires[1:]), bd.Vector(direction)), label, material_name)


def side_count(radius):
    """Facets of a round part. Multiples of 4 put a vertex at the very bottom."""
    return next(sides for limit, sides in ((40, 10), (130, 16), (250, 24), (math.inf, 32)) if radius <= limit)


def turned(label, material_name, axis, centre, profile, sides=None):
    """Revolve a closed (distance along axis, radius) profile around an axis through centre.

    The result is faceted on purpose: the mesher then adds no triangle of its own, and
    assets/blender/optimize.py shades the facets smooth.
    """
    sides = sides or side_count(max(radius for _, radius in profile))
    frame = {"x": (0, 1, 2), "y": (1, 2, 0), "z": (2, 0, 1)}[axis]

    def ring(distance, radius):
        points = []
        for index in range(sides):
            angle = 2 * math.pi * index / sides
            local = (distance, radius * math.cos(angle), radius * math.sin(angle))
            point = [0, 0, 0]
            for value, target in zip(local, frame):
                point[target] = centre[target] + value
            points.append(tuple(point))
        return points

    def polygon(points):
        return bd.Wire.make_polygon(points, close=True)

    faces = []
    for (start, start_radius), (end, end_radius) in zip(profile, profile[1:] + profile[:1]):
        if start == end:
            wires = [polygon(ring(start, radius)) for radius in sorted((start_radius, end_radius), reverse=True) if radius]
            faces.append(bd.Face(wires[0], wires[1:]))
        elif start_radius or end_radius:
            first, second = ring(start, start_radius), ring(end, end_radius)
            for index in range(sides):
                following = (index + 1) % sides
                faces.append(bd.Face(polygon([first[index], first[following], second[following], second[index]])))
    return finish(bd.Solid(bd.Shell(faces)), label, material_name)


def cylinder(label, material_name, axis, centre, radius, start, end):
    return turned(label, material_name, axis, centre, [(start, 0), (start, radius), (end, radius), (end, 0)])


def bar(label, material_name, points, diameter):
    """Round bar following a polyline, with mitred corners."""
    path = bd.Polyline(*points)
    section = bd.Plane(origin=points[0], z_dir=path % 0) * bd.RegularPolygon(diameter / 2, side_count(diameter / 2))
    return finish(bd.sweep(section, path=path, transition=bd.Transition.RIGHT).solid(), label, material_name)


def mirrored(points):
    """Close a half outline given for positive first coordinates, from top to bottom."""
    return points + [(-first, second) for first, second in reversed(points) if first]


def origin_marker():
    """Tells assets/blender/optimize.py where the origin of a moving part is. Removed there."""
    return finish(bd.Box(1, 1, 1), "origin", "bogie_steel")


def assembly(label, children):
    return bd.Compound(children=children, label=label)


def half_turn(label, shape):
    turned_shape = shape.moved(bd.Location((0, 0, 0), (0, 0, 180)))
    turned_shape.label = label
    return turned_shape
