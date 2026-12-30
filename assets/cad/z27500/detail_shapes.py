"""Small mechanical shapes made of facets: hoses, springs, bolts, dampers, louvres.

They complete the primitives of FacetMesh. Lengths in millimetres, Z up. Every function adds to the
mesh it is given. Inside `with coarse():` the same calls give the first reduced level of detail:
fewer sides, square edges, no bolts. Reducing thin parts automatically would break them.
"""

import math
from contextlib import contextmanager

from ..shared.facets import cross, dot, subtract, unit


is_coarse = False
# Full detail for a game model whose small relief is baked: no bolts, plain boxes and hoses, fewer sides.
is_lean = False


@contextmanager
def lean(wanted=True):
    global is_lean
    before, is_lean = is_lean, wanted
    try:
        yield
    finally:
        is_lean = before


@contextmanager
def coarse(wanted=True):
    global is_coarse
    before, is_coarse = is_coarse, wanted
    try:
        yield
    finally:
        is_coarse = before


def roundness(sides, least=5):
    if is_lean and not is_coarse:
        return max(least, round(sides * 0.7))
    return max(least, round(sides * 0.55)) if is_coarse else sides


def across(side, inner, outer):
    """The same distances from the middle, on one side of the train."""
    return tuple(sorted((side * inner, side * outer)))


def shifted(point, direction, distance):
    return tuple(value + distance * along for value, along in zip(point, direction))


def perpendiculars(direction):
    first = unit(cross(direction, (0, 0, 1) if abs(direction[2]) < 0.9 else (1, 0, 0)))
    return first, cross(direction, first)


def circle(centre, first, second, radius, sides, start=0.0):
    turns = (start + 2 * math.pi * index / sides for index in range(sides))
    return [
        tuple(c + radius * (math.cos(turn) * a + math.sin(turn) * b) for c, a, b in zip(centre, first, second))
        for turn in turns
    ]


def loft(mesh, material, rings, is_open=False):
    """Skin over rings of as many points each. A ring may shrink to a point. `is_open` leaves out the
    first end, for a part that stands on another one."""
    faces = []

    def triangle(a, b, c):
        if math.dist(a, b) > 0.01 and math.dist(b, c) > 0.01 and math.dist(a, c) > 0.01:
            faces.append([a, b, c])

    for first, second in zip(rings, rings[1:]):
        for index in range(len(first)):
            following = (index + 1) % len(first)
            triangle(first[index], first[following], second[following])
            triangle(first[index], second[following], second[index])
    for ring in (rings[-1],) if is_open else (rings[0][::-1], rings[-1]):
        if math.dist(ring[0], ring[1]) > 0.01:
            faces.append(ring)
    mesh.closed(material, faces)


def spindle(mesh, material, start, end, profile, sides=12, is_open=False):
    """Turned part around any axis. The profile lists (distance from `start`, radius)."""
    direction = unit(subtract(end, start))
    first, second = perpendiculars(direction)
    sides = roundness(sides)
    loft(mesh, material, [circle(shifted(start, direction, along), first, second, radius, sides) for along, radius in profile], is_open)


def rod(mesh, material, start, end, radius, sides=10):
    spindle(mesh, material, start, end, [(0, radius), (math.dist(start, end), radius)], sides)


def smooth_path(points, steps):
    """Catmull-Rom curve through the points."""
    if steps < 2 or len(points) < 3:
        return list(points)
    extended = [subtract(tuple(2 * v for v in points[0]), points[1]), *points, subtract(tuple(2 * v for v in points[-1]), points[-2])]
    result = []
    for a, b, c, d in zip(extended, extended[1:], extended[2:], extended[3:]):
        for step in range(steps):
            t = step / steps
            result.append(
                tuple(
                    0.5 * (2 * q + (r - p) * t + (2 * p - 5 * q + 4 * r - s) * t * t + (3 * q - p - 3 * r + s) * t**3)
                    for p, q, r, s in zip(a, b, c, d)
                )
            )
    return [*result, tuple(points[-1])]


def swept(mesh, material, path, radii, sides):
    """Round section following a path, with one radius for each point."""
    directions = [unit(subtract(b, a)) for a, b in zip(path, path[1:])]
    side, _ = perpendiculars(directions[0])
    rings = []
    for index, point in enumerate(path):
        before, after = directions[max(index - 1, 0)], directions[min(index, len(directions) - 1)]
        along = unit(tuple(a + b for a, b in zip(before, after)))
        side = unit(subtract(side, tuple(dot(side, along) * value for value in along)))
        rings.append(circle(point, side, cross(along, side), radii[index], sides))
    loft(mesh, material, rings)


def tube(mesh, material, points, radius, sides=8, steps=4):
    path = smooth_path(points, math.ceil(steps / 2) if is_coarse else min(steps, 3) if is_lean else steps)
    swept(mesh, material, path, [radius] * len(path), roundness(sides, 4))


def resampled(path, spacing):
    lengths = [0.0]
    for a, b in zip(path, path[1:]):
        lengths.append(lengths[-1] + math.dist(a, b))
    count = max(2, round(lengths[-1] / spacing))
    result, segment = [], 0
    for index in range(count + 1):
        target = lengths[-1] * index / count
        while segment < len(path) - 2 and lengths[segment + 1] < target:
            segment += 1
        share = (target - lengths[segment]) / max(lengths[segment + 1] - lengths[segment], 1e-9)
        result.append(tuple(a + (b - a) * share for a, b in zip(path[segment], path[segment + 1])))
    return result


def corrugated_hose(mesh, material, points, radius, pitch=20, sides=6, depth=0.14):
    """Ribbed conduit: every other ring is deeper."""
    if is_coarse or is_lean:
        tube(mesh, material, points, radius, sides, 4)
        return
    path = resampled(smooth_path(points, 8), pitch / 2)
    radii = [radius if index % 2 else radius * (1 - depth) for index in range(len(path))]
    swept(mesh, material, path, radii, sides)


def coil_spring(mesh, material, centre, bottom, top, radius, wire, turns, sides=5, steps=12):
    """Helical spring with a vertical axis."""
    x, y = centre
    if is_coarse:
        sides, steps = 3, 6
    elif is_lean:
        sides, steps = min(sides, 5), min(steps, 10)
    count = round(turns * steps)
    path = [
        (
            x + radius * math.cos(2 * math.pi * index / steps),
            y + radius * math.sin(2 * math.pi * index / steps),
            bottom + wire + (top - bottom - 2 * wire) * index / count,
        )
        for index in range(count + 1)
    ]
    swept(mesh, material, path, [wire] * len(path), sides)


def bolt(mesh, material, position, direction, size=24, height=14, washer=True):
    """Hexagonal head standing on a surface, `size` across its corners. Small ones have no washer."""
    if is_coarse or is_lean:
        return
    direction = unit(direction)
    if washer and size > 24:
        spindle(mesh, material, position, shifted(position, direction, 1), [(-2, size * 0.72), (3, size * 0.72)], 8, is_open=True)
    spindle(mesh, material, position, shifted(position, direction, 1), [(-2, size / 2), (height, size / 2)], 6, is_open=True)


def bolts(mesh, material, positions, direction, size=24, height=14, washer=True):
    for position in positions:
        bolt(mesh, material, position, direction, size, height, washer)


def bolt_circle(centre, axis, radius, count, start=0.0):
    first, second = perpendiculars(unit(axis))
    return circle(centre, first, second, radius, count, start)


def chamfered_box(mesh, material, x_range, y_range, z_range, chamfer=8):
    """Box whose twelve edges catch the light."""
    if is_coarse or is_lean:
        mesh.box(material, x_range, y_range, z_range)
        return
    limits = [sorted(axis) for axis in (x_range, y_range, z_range)]
    chamfer = min(chamfer, *((high - low) * 0.45 for low, high in limits))

    def corner(signs, axis):
        """Point of a corner on the face of an axis."""
        return tuple(
            limits[k][signs[k]] + (0 if k == axis else (chamfer if signs[k] == 0 else -chamfer)) for k in range(3)
        )

    faces = []

    def outwards(points, normal):
        a, b = subtract(points[1], points[0]), subtract(points[2], points[0])
        faces.append(points if dot(cross(a, b), normal) > 0 else points[::-1])

    order = ((0, 0), (1, 0), (1, 1), (0, 1))
    for axis in range(3):
        others = [k for k in range(3) if k != axis]
        for sign in (0, 1):
            points = []
            for pair in order:
                signs = [0, 0, 0]
                signs[axis], signs[others[0]], signs[others[1]] = sign, *pair
                points.append(corner(signs, axis))
            normal = [0, 0, 0]
            normal[axis] = 2 * sign - 1
            outwards(points, normal)
        for pair in order:
            ends = []
            for along in (0, 1):
                signs = [0, 0, 0]
                signs[axis], signs[others[0]], signs[others[1]] = along, *pair
                ends.append((corner(signs, others[0]), corner(signs, others[1])))
            normal = [0, 0, 0]
            normal[others[0]], normal[others[1]] = 2 * pair[0] - 1, 2 * pair[1] - 1
            outwards([ends[0][0], ends[1][0], ends[1][1], ends[0][1]], normal)
    for signs in ((a, b, c) for a in (0, 1) for b in (0, 1) for c in (0, 1)):
        outwards([corner(signs, axis) for axis in range(3)], [2 * sign - 1 for sign in signs])
    for face in faces:
        mesh.polygon(material, face)


def rounded_outline(first, last, low, high, radius, steps=4):
    """Rectangle with round corners, counter-clockwise from its bottom right corner."""
    radius = min(radius, (last - first) / 2, (high - low) / 2)
    points = []
    for x, y, start in ((last - radius, low + radius, -90), (last - radius, high - radius, 0), (first + radius, high - radius, 90), (first + radius, low + radius, 180)):
        for step in range(steps + 1):
            angle = math.radians(start + 90 * step / steps)
            points.append((x + radius * math.cos(angle), y + radius * math.sin(angle)))
    return points


def band(mesh, material, outline, x_range, thickness):
    """Flat steel bent along a line of (y, z) points, such as the flange of a beam. It grows to the
    left of the line, seen from the positive X side."""
    directions = [unit((0, b[0] - a[0], b[1] - a[1])) for a, b in zip(outline, outline[1:])]
    outer = []
    for index, (y, z) in enumerate(outline):
        before, after = directions[max(index - 1, 0)], directions[min(index, len(directions) - 1)]
        middle = unit(tuple(a + b for a, b in zip(before, after)))
        length = thickness / max(0.5, dot(middle, after))
        outer.append((y - middle[2] * length, z + middle[1] * length))
    x0, x1 = x_range
    rings = [[(x0, *a), (x1, *a), (x1, *b), (x0, *b)] for a, b in zip(outline, outer)]
    loft(mesh, material, rings)


def louvres(mesh, material, point, count, depth, thickness=3, lean=0.6):
    """Slanted slats between two edges. `point(along, share, depth)` places a corner: `along` is 0 or
    1, `share` goes from the first slat to the last one."""
    pitch = 1 / count
    for index in range(count):
        low, high = index * pitch, min(1, (index + lean) * pitch)
        a, b = point(0, high, depth), point(1, high, depth)
        c, d = point(1, low, 0), point(0, low, 0)
        e, f = point(1, low + 0.12 * pitch, 0), point(0, low + 0.12 * pitch, 0)
        mesh.patch(material, [d, c, e, f])
        mesh.patch(material, [f, e, b, a])
        mesh.patch(material, [a, b, c, d])


def damper(mesh, start, end, radius=38, body="damper_paint", stem="bare_steel", eye="cast_iron", axis=(1, 0, 0)):
    """Hydraulic damper: `start` is the eye of the body, `end` the eye of the rod."""
    length, direction = math.dist(start, end), unit(subtract(end, start))
    for point in (start, end):
        spindle(mesh, eye, shifted(point, axis, -30), shifted(point, axis, 30), [(0, 28), (4, 32), (56, 32), (60, 28)], 10)
        spindle(mesh, "rubber", shifted(point, axis, -33), shifted(point, axis, 33), [(0, 19), (66, 19)], 8)
        bolt(mesh, "galvanised", shifted(point, axis, 33), axis, 26, 14)
        bolt(mesh, "galvanised", shifted(point, axis, -33), tuple(-v for v in axis), 26, 14)
    middle = length * 0.56
    profile = [(28, radius * 0.5), (34, radius * 0.92), (40, radius), (middle - 6, radius), (middle, radius * 0.9)]
    spindle(mesh, body, start, end, profile, 12)
    cover = [(middle - 30, radius * 1.02), (middle - 28, radius * 1.16), (length - 44, radius * 1.16), (length - 36, radius * 0.9), (length - 30, radius * 0.45)]
    spindle(mesh, body, start, end, cover, 12)
    spindle(mesh, stem, start, end, [(middle - 10, radius * 0.4), (length - 26, radius * 0.4)], 8)
    label = shifted(start, direction, middle * 0.72)
    spindle(mesh, "label_red", label, end, [(0, radius + 0.8), (radius * 1.1, radius + 0.8)], 12)
