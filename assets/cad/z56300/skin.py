"""Sheets that follow the skin of a car: cut flat, in (s, distance along the skin), then bent."""

import shapely
from shapely.geometry import LineString, Point, Polygon, box

from ..bb26000.sheets import Sheet, polygons_of, rounded
from ..bb63500.surfaces import Face
from ..shared.facets import cross, dot
from ..z27500 import detail_shapes
from .dimensions import BENDS, along, on_skin


def skin_place(s, t, depth=0):
    x, z = on_skin(t, depth)
    return x, s, z


# The left side of a car and the left half of its roof.
SKIN = Face(skin_place)


def area(s0, s1, z0, z1, radius=0, steps=3):
    """Rectangle on the skin, between two heights."""
    shape = box(min(s0, s1), along(z0), max(s0, s1), along(z1))
    return rounded(shape, radius, steps) if radius else shape


def outline(*points):
    """Any outline on the skin: (s, z) corners."""
    return Polygon([(s, along(z)) for s, z in points])


def disc(s, z, radius, steps=8):
    return Point(s, along(z)).buffer(radius, quad_segs=steps)


def frame(shape, width, steps=3):
    """Strip around an outline."""
    return shape.buffer(width, quad_segs=steps).difference(shape)


def split_ring(shape, rows, columns=()):
    """Corners of an outline, counter-clockwise, with one more wherever it crosses a bend."""
    ring = list(shapely.geometry.polygon.orient(shape).exterior.coords)
    points = []
    for a, b in zip(ring, ring[1:]):
        points.append(a)
        crossed = []
        for k, bends in ((1, rows), (0, columns)):
            crossed += [(bend - a[k]) / (b[k] - a[k]) for bend in bends if min(a[k], b[k]) + 0.05 < bend < max(a[k], b[k]) - 0.05]
        points += [(a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share) for share in sorted(crossed)]
    return points


def reveal(mesh, face, material, shape, depth, start=0, rows=BENDS):
    """Sides of a hole, from `start` to `depth` inwards."""
    points = split_ring(shape, rows)
    for a, b in zip(points, points[1:] + points[:1]):
        corners = [face.place(*a, start), face.place(*b, start), face.place(*b, depth), face.place(*a, depth)]
        mesh.patch(material, corners[::-1] if face.is_reversed else corners)


def sheet(mesh, face, material, shape, holes=(), paints=(), depth=0, rows=BENDS, columns=()):
    """`paints` are (finish, shape), the last one on the top: only the sculpted model has them."""
    for piece in polygons_of(shapely.set_precision(shape, 0.01)):
        flat = Sheet(material, piece)
        for paint, place in () if detail_shapes.is_lean else paints:
            flat.paint(paint, place)
        flat.cut(*holes).build(mesh, lambda a, b: face.place(a, b, depth), rows, columns, reverse=face.is_reversed)


def raised(mesh, face, material, shape, height, rows=BENDS, paints=()):
    """Plate that stands on the face, with its edges."""
    for piece in polygons_of(shape):
        sheet(mesh, face, material, piece, depth=-height, rows=rows, paints=paints)
        for ring in (piece, *(Polygon(hole) for hole in piece.interiors)):
            points = split_ring(ring, rows)
            if ring is not piece:
                points.reverse()
            for a, b in zip(points, points[1:] + points[:1]):
                corners = [face.place(*a, 0), face.place(*b, 0), face.place(*b, -height), face.place(*a, -height)]
                mesh.patch(material, corners[::-1] if face.is_reversed else corners)


def groove(mesh, face, line, width=5, material="body_seam", rows=BENDS):
    """Joint between two panels: a thin dark strip just over the sheet, only in the sculpted model."""
    if not detail_shapes.is_lean:
        sheet(mesh, face, material, LineString(line).buffer(width / 2, cap_style="flat", join_style="mitre"), depth=-0.6, rows=rows)


def heads(mesh, face, places, radius=9, material="galvanised"):
    """Countersunk screws, only in the sculpted model."""
    if not detail_shapes.is_lean:
        for s, t in places:
            face.stud(mesh, material, s, t, [(0, radius), (2, radius), (2.5, radius * 0.6)], 8)


def facing(mesh, material, points, direction):
    """Flat outline, seen from the side that `direction` points to."""
    normal = (0, 0, 0)
    for a, b in zip(points, points[1:] + points[:1]):
        normal = tuple(n + c for n, c in zip(normal, cross(a, b)))
    mesh.polygon(material, points if dot(normal, direction) > 0 else points[::-1])
