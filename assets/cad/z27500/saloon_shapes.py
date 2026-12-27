"""Shapes shared by the parts of the saloon. Parts of a side are made on the left, where x is positive."""

import math

from ..shared.facets import cross, dot, subtract, unit
from .body_shape import SECTION, half_width
from .car_body import WALL_THICKNESS

# Of the round bars, and the turn of a bent one from one ring to the next, in degrees.
SIDES = 16
BEND_STEP = 7


def lining(s, z, depth=0):
    """Point of the inner wall, `depth` towards the aisle."""
    return half_width(z) - WALL_THICKNESS - depth, s, z


def section_levels(low, high):
    return [low, *(z for z, _ in SECTION if low < z < high), high]


def rounded(points, radius, steps=3, closed=False):
    """Polyline or outline, in 2 or 3 dimensions, with its corners replaced by arcs of `steps` segments."""
    count, result = len(points), []
    for index, corner in enumerate(points):
        if not closed and index in (0, count - 1):
            result.append(corner)
            continue
        before, after = points[index - 1], points[(index + 1) % count]
        # A little less than half an edge, so that two arcs never share a point.
        reach = min(radius, math.dist(before, corner) * 0.49, math.dist(corner, after) * 0.49)
        start, end = (
            tuple(c + (o - c) * reach / math.dist(corner, other) for c, o in zip(corner, other)) for other in (before, after)
        )
        for step in range(steps + 1):
            t = step / steps
            result.append(tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * c + t * t * b for a, c, b in zip(start, corner, end)))
    return result


def bent(points, radius, step=BEND_STEP):
    """Axis of a tube: straight parts joined by arcs of a circle."""
    result, last = [tuple(points[0])], len(points) - 1
    for index in range(1, last):
        before, corner, after = points[index - 1 : index + 2]
        incoming, outgoing = unit(subtract(corner, before)), unit(subtract(after, corner))
        turn = math.acos(min(max(dot(incoming, outgoing), -1), 1))
        # A corner may use the whole edge towards an end of the tube, and half of an edge between two corners.
        shares = (0.98 if index == 1 else 0.49, 0.98 if index == last - 1 else 0.49)
        reach = min(radius * math.tan(turn / 2), math.dist(before, corner) * shares[0], math.dist(corner, after) * shares[1])
        towards_centre = unit(subtract(outgoing, incoming))
        depth = reach / math.sin(turn / 2)
        centre = tuple(c + depth * d for c, d in zip(corner, towards_centre))
        start = subtract(tuple(c - reach * d for c, d in zip(corner, incoming)), centre)
        end = subtract(tuple(c + reach * d for c, d in zip(corner, outgoing)), centre)
        count = math.ceil(math.degrees(turn) / step)
        for k in range(count + 1):
            a, b = (math.sin(part * turn) / math.sin(turn) for part in (1 - k / count, k / count))
            result.append(tuple(c + a * p + b * q for c, p, q in zip(centre, start, end)))
    return [*result, tuple(points[-1])]


def loft(mesh, materials, rings, closed=False, hollow=False):
    """Skin between rings of as many points, seen from outside, or from its hollow side. `materials` is a name, or a function of
    the strip along the ring and of the place of the ring."""
    material_of = materials if callable(materials) else lambda strip, ring: materials
    quads, outwards = [], 0
    for index, (first, second) in enumerate(zip(rings, rings[1:])):
        points = first + second
        centre = tuple(sum(axis) / len(points) for axis in zip(*points))
        for strip in range(len(first) - (0 if closed else 1)):
            following = (strip + 1) % len(first)
            quad = [first[strip], first[following], second[following], second[strip]]
            normal = cross(subtract(quad[2], quad[0]), subtract(quad[3], quad[1]))
            outwards += dot(normal, subtract(quad[0], centre))
            quads.append((material_of(strip, index), quad))
    for material, quad in quads:
        mesh.patch(material, quad if (outwards > 0) != hollow else quad[::-1])


def tube(mesh, material, points, diameter, sides=SIDES):
    mesh.bar(material, points, diameter, sides)


def both_sides(mesh, material, points):
    mesh.polygon(material, points)
    mesh.polygon(material, points[::-1])


def upright(mesh, material, s, outline):
    """Flat panel across the car. `outline` is in (x, z), counter-clockwise for a viewer who looks to the rear."""
    mesh.polygon(material, [(x, s, z) for x, z in outline])


def rectangle(x0, x1, z0, z1):
    return [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]


def disc(centre, radius, sides=12):
    return [
        (centre[0] + radius * math.cos(2 * math.pi * step / sides), centre[1] + radius * math.sin(2 * math.pi * step / sides))
        for step in range(sides)
    ]


def frame(mesh, material, outline, inner, extent):
    """Ring between two outlines of as many points, extruded along the car."""
    count = len(outline)
    for index in range(count):
        following = (index + 1) % count
        corners = [outline[index], outline[following], inner[following], inner[index]]
        mesh.prism(material, "y", corners, extent)


def band(mesh, material, first, last, low, high, depth=0, lip=None):
    """Sheet that follows the inner wall. With a `lip`, its edges go back to that depth."""
    levels = section_levels(low, high)
    for bottom, top in zip(levels, levels[1:]):
        ends = [lining(first, bottom, depth), lining(first, top, depth), lining(last, top, depth), lining(last, bottom, depth)]
        mesh.polygon(material, ends)
        if lip is not None:
            back = [lining(first, bottom, lip), lining(first, top, lip), lining(last, top, lip), lining(last, bottom, lip)]
            mesh.polygon(material, [ends[1], ends[0], back[0], back[1]])
            mesh.polygon(material, [ends[3], ends[2], back[2], back[3]])
    if lip is not None:
        for z, up in ((low, False), (high, True)):
            edge = [lining(first, z, lip), lining(first, z, depth), lining(last, z, depth), lining(last, z, lip)]
            mesh.polygon(material, edge[::-1] if up else edge)


def along(mesh, material, profile, first, last):
    """Sheet with one (x, z) profile, extruded along the car. Seen from below when the profile goes to the middle."""
    for (x0, z0), (x1, z1) in zip(profile, profile[1:]):
        mesh.polygon(material, [(x0, first, z0), (x1, first, z1), (x1, last, z1), (x0, last, z0)])


def floor_sheet(mesh, material, x0, x1, first, last, z, z_last=None):
    z_last = z if z_last is None else z_last
    mesh.polygon(material, [(x0, first, z), (x1, first, z), (x1, last, z_last), (x0, last, z_last)])


# Letters of the information display, seven rows of five dots.
LETTERS = {
    "A": "01110100011000111111100011000110001", "B": "11110100011000111110100011000111110",
    "D": "11110100011000110001100011000111110", "E": "11111100001000011110100001000011111",
    "I": "01110001000010000100001000010001110", "N": "10001110011010110011100011000110001",
    "O": "01110100011000110001100011000101110", "R": "11110100011000111110101001001010001",
    "U": "10001100011000110001100011000101110", "V": "10001100011000110001100010101000100",
}  # fmt: skip


def dotted_text(mesh, material, s, x, z, pitch, text):
    """Text of a dot display for a viewer who looks to the rear, from its lower left corner."""
    for position, letter in enumerate(text):
        dots = LETTERS.get(letter, "")
        for index, dot_state in enumerate(dots):
            if dot_state == "1":
                left, bottom = x + (position * 6 + index % 5) * pitch, z + (6 - index // 5) * pitch
                upright(mesh, material, s, rectangle(left, left + pitch * 0.8, bottom, bottom + pitch * 0.8))


SEGMENTS = {"1": "bc", "2": "abged"}


def digit(mesh, material, s, x, z, height, value):
    """Digit made of straight strokes."""
    width, stroke = height * 0.55, height * 0.16
    middle = z + (height - stroke) / 2
    strokes = {
        "a": (0, width, z + height - stroke, z + height),
        "b": (width - stroke, width, middle, z + height),
        "c": (width - stroke, width, z, middle + stroke),
        "d": (0, width, z, z + stroke),
        "e": (0, stroke, z, middle + stroke),
        "g": (0, width, middle, middle + stroke),
    }
    for name in SEGMENTS[value]:
        x0, x1, z0, z1 = strokes[name]
        upright(mesh, material, s, rectangle(x + x0, x + x1, z0, z1))
