"""Flat sheets cut in 2D with any outline, then placed on the body.

Colours are laid on top of each other like paint, and holes go through all of them. Neighbours share
their corners, so that no crack can open between them.
"""

import math

import shapely
from shapely.geometry import MultiPolygon, Polygon, box

from ..z27500 import detail_shapes

GRID = 0.01


def rectangle(first, last, low, high):
    return box(min(first, last), min(low, high), max(first, last), max(low, high))


def rounded(shape, radius, steps=3):
    """The same outline with round corners."""
    return shape.buffer(-radius, join_style="mitre").buffer(radius, quad_segs=steps)


def polygons_of(shape):
    if isinstance(shape, Polygon):
        return [] if shape.is_empty else [shape]
    return [part for part in getattr(shape, "geoms", ()) if isinstance(part, Polygon) and part.area > 0.05]


class Sheet:
    def __init__(self, material, outline):
        self.layers = [(material, shapely.set_precision(Polygon(outline) if not isinstance(outline, Polygon) else outline, GRID))]
        self.outline = self.layers[0][1]

    def paint(self, material, shape):
        self.layers.append((material, shape))
        return self

    def cut(self, *shapes):
        for shape in shapes:
            self.layers.append((None, shape))
        return self

    def regions(self, rows, columns):
        covered, regions = MultiPolygon(), []
        for material, shape in reversed(self.layers):
            visible = shapely.set_precision(shape.intersection(self.outline).difference(covered), GRID)
            covered = covered.union(shape)
            if material:
                regions.append((material, visible))
        first, low, last, high = self.outline.bounds
        rows = [low - 1, *(row for row in sorted(rows) if low < row < high), high + 1]
        columns = [first - 1, *(column for column in sorted(columns) if first < column < last), last + 1]
        for material, shape in regions:
            for bottom, top in zip(rows, rows[1:]):
                for left, right in zip(columns, columns[1:]):
                    piece = shapely.set_precision(shape.intersection(box(left, bottom, right, top)), GRID)
                    for polygon in polygons_of(piece):
                        yield material, polygon

    def build(self, mesh, place, rows=(), columns=(), reverse=False):
        """`rows` and `columns` are the lines where the surface bends."""
        regions = list(self.regions(rows, columns))
        corners = sorted({corner for _, polygon in regions for ring in (polygon.exterior, *polygon.interiors) for corner in ring.coords})
        tree = shapely.STRtree(shapely.points(corners))
        for material, polygon in regions:
            shell = with_corners(polygon.exterior.coords, corners, tree)
            holes = [with_corners(ring.coords, corners, tree) for ring in polygon.interiors]
            for triangle in shapely.constrained_delaunay_triangles(Polygon(shell, holes)).geoms:
                points = list(triangle.exterior.coords)[:3]
                area = (points[1][0] - points[0][0]) * (points[2][1] - points[0][1]) - (points[2][0] - points[0][0]) * (points[1][1] - points[0][1])
                if abs(area) < 1e-3:
                    continue
                if (area > 0) == reverse:
                    points.reverse()
                mesh.polygon(material, [place(*point) for point in points])


def with_corners(ring, corners, tree):
    """The ring with the corners of its neighbours that lie on its edges."""
    result = []
    for start, end in zip(ring, ring[1:]):
        result.append(start)
        length = math.dist(start, end)
        if length < 2 * GRID:
            continue
        found = []
        for index in tree.query(shapely.LineString([start, end]), predicate="dwithin", distance=GRID * 1.5):
            corner = corners[index]
            along = ((corner[0] - start[0]) * (end[0] - start[0]) + (corner[1] - start[1]) * (end[1] - start[1])) / length
            if 2 * GRID < along < length - 2 * GRID:
                found.append((along, corner))
        result += [corner for _, corner in sorted(found)]
    return result


def ring_of(shape):
    """Corners of an outline, counter-clockwise, without the repeated last one."""
    return list(shapely.geometry.polygon.orient(shape).exterior.coords)[:-1]


def reveal(mesh, material, shape, place, depth, start=0, rows=()):
    """Sides of an opening, from the skin inwards."""
    ring = ring_of(shape)
    for a, b in zip(ring, ring[1:] + ring[:1]):
        stops = sorted({0.0, 1.0, *((row - a[1]) / (b[1] - a[1]) for row in rows if min(a[1], b[1]) < row < max(a[1], b[1]))})
        for low, high in zip(stops, stops[1:]):
            p, q = ((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t) for t in (low, high))
            mesh.patch(material, [place(*p, start), place(*q, start), place(*q, depth), place(*p, depth)])


def rim(mesh, material, shape, place, height, width, rows=()):
    """Raised frame around an opening: outer side, face and inner side. `height` stands out of the skin."""
    if detail_shapes.is_lean and height < 8:
        return
    outer = shape.buffer(width, join_style="mitre")
    Sheet(material, outer).cut(shape).build(mesh, lambda a, b: place(a, b, -height), rows)
    ring = ring_of(outer)
    for a, b in zip(ring, ring[1:] + ring[:1]):
        mesh.patch(material, [place(*a, 0), place(*b, 0), place(*b, -height), place(*a, -height)])
    reveal(mesh, material, shape, place, 0, -height, rows)


def seam(mesh, place, points, width=5, material="body_seam", lift=0.6, is_closed=False):
    """Dark line between two sheets. Baked: the game model has it in its texture."""
    if detail_shapes.is_lean:
        return
    line = shapely.LinearRing(points) if is_closed else shapely.LineString(points)
    for polygon in polygons_of(line.buffer(width / 2, cap_style="flat", join_style="mitre")):
        Sheet(material, polygon).build(mesh, lambda a, b: place(a, b, -lift), ROWS)


# Heights where the side bends, for the parts laid on it.
ROWS = (1095, 2050, 3330)
