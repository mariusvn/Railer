"""Flat faces of the body, and what stands on them. A face places (a, b, depth): `a` and `b` along it, `depth` inwards."""

import math

from shapely.geometry import Point

from ..bb26000.sheets import Sheet, polygons_of, rectangle, rounded
from ..shared.facets import cross, dot
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import loft, spindle


class Face:
    def __init__(self, place, is_reversed=False):
        self.place, self.is_reversed = place, is_reversed

    def sheet(self, mesh, material, shape, holes=(), bands=(), depth=0, rows=()):
        """`bands` are (material, shape) painted over it: only the sculpted model has them."""
        sheet = Sheet(material, shape)
        for paint, area in () if detail_shapes.is_lean else bands:
            sheet.paint(paint, area)
        sheet.cut(*holes).build(mesh, lambda a, b: self.place(a, b, depth), rows, reverse=self.is_reversed)

    def box(self, mesh, material, a_range, b_range, height, depth=0, without_back=True):
        """Block that stands `height` out of the face."""
        (a0, a1), (b0, b1) = sorted(a_range), sorted(b_range)
        low, high = ([self.place(a, b, d) for a, b in ((a0, b0), (a1, b0), (a1, b1), (a0, b1))] for d in (depth, depth - height))
        self.skin(mesh, material, low, high)

    def skin(self, mesh, material, low, high, has_top=True):
        """Sides between two outlines of as many points, and the outer one."""
        count = len(low)
        faces = [[low[k], low[(k + 1) % count], high[(k + 1) % count], high[k]] for k in range(count)]
        if has_top:
            faces.append(high)
        for face in faces:
            if self.is_reversed:
                face = face[::-1]
            if len(face) == 4:
                mesh.patch(material, face)
            else:
                mesh.polygon(material, face)

    def plate(self, mesh, material, shape, height, depth=0):
        """Any outline, raised."""
        for polygon in polygons_of(shape if hasattr(shape, "geom_type") else Sheet(material, shape).outline):
            self.sheet(mesh, material, polygon, depth=depth - height)
            for index, ring in enumerate((polygon.exterior, *polygon.interiors)):
                points = list(ring.coords)[:-1]
                if ring.is_ccw != (index == 0):
                    points.reverse()
                low, high = ([self.place(a, b, d) for a, b in points] for d in (depth, depth - height))
                self.skin(mesh, material, low, high, has_top=False)

    def stud(self, mesh, material, a, b, profile, sides=8):
        """Turned part that stands on the face: (height, radius) from it outwards."""
        spindle(mesh, material, self.place(a, b, 0), self.place(a, b, -1), profile, sides)


def side_face(side, half_width):
    return Face(lambda y, z, depth=0: (side * (half_width - depth), y, z), side < 0)


def front_face(y):
    return Face(lambda x, z, depth=0: (x, y + depth, z))


def rear_face(y):
    return Face(lambda x, z, depth=0: (x, y - depth, z), True)


def top_face(z):
    return Face(lambda x, y, depth=0: (x, y, z - depth))


def bottom_face(z):
    return Face(lambda x, y, depth=0: (x, y, z + depth), True)


def disc(a, b, radius, steps=8):
    return Point(a, b).buffer(radius, quad_segs=steps)


def line(a0, a1, b0, b1):
    return rectangle(a0, a1, b0, b1)


def louvres(mesh, face, material, a_range, b_range, count, height=20, shadow="deep_shadow"):
    """Pressed slats, open downwards."""
    (a0, a1), (low, high) = sorted(a_range), sorted(b_range)
    pitch = (high - low) / count
    for k in range(count):
        foot, head = low + k * pitch, low + (k + 0.72) * pitch
        place = face.place
        faces = [
            (material, [place(a0, head, 0), place(a0 + 14, foot, -height), place(a1 - 14, foot, -height), place(a1, head, 0)]),
            (shadow, [place(a0, foot, 0), place(a1, foot, 0), place(a1 - 14, foot, -height), place(a0 + 14, foot, -height)]),
            (material, [place(a0, foot, 0), place(a0 + 14, foot, -height), place(a0, head, 0)]),
            (material, [place(a1, foot, 0), place(a1, head, 0), place(a1 - 14, foot, -height)]),
        ]
        for paint, corners in faces:
            mesh.patch(paint, corners[::-1] if face.is_reversed else corners)


def opening(mesh, face, material, shape, depth, floor=None):
    """Sides of a hole from the face inwards, and its bottom."""
    ring = list(shape.exterior.coords)[:-1]
    if not shape.exterior.is_ccw:
        ring.reverse()
    for a, b in zip(ring, ring[1:] + ring[:1]):
        corners = [face.place(*a, 0), face.place(*b, 0), face.place(*b, depth), face.place(*a, depth)]
        mesh.patch(material, corners[::-1] if face.is_reversed else corners)
    if floor:
        face.sheet(mesh, floor, shape, depth=depth)


def facing(mesh, material, points, direction):
    """Flat or nearly flat outline, seen from the side it is told to look at."""
    normal = [0, 0, 0]
    for a, b in zip(points, points[1:] + points[:1]):
        normal = [n + c for n, c in zip(normal, cross(a, b))]
    mesh.patch(material, points if dot(normal, direction) > 0 else points[::-1])


def arc(centre, radius, start, end, steps):
    return [(centre[0] + radius * math.cos(math.radians(start + (end - start) * k / steps)), centre[1] + radius * math.sin(math.radians(start + (end - start) * k / steps))) for k in range(steps + 1)]


def finely(rough, fine):
    """A number of steps, for the game or for the sculpted model."""
    return rough if detail_shapes.is_lean or detail_shapes.is_coarse else fine


__all__ = ["Face", "Sheet", "arc", "bottom_face", "disc", "facing", "finely", "front_face", "line", "loft", "louvres", "opening", "rear_face", "rectangle", "rounded", "side_face", "top_face"]
