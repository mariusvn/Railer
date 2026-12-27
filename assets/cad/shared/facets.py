"""Faceted geometry with an exact triangle count. Lengths in millimetres, Z up.

Points are listed counter-clockwise seen from the visible side. Sheets may stay open: the engine
hides back faces, and assets/blender/optimize.py keeps the orientation of open parts.
"""

import math

import build123d as bd
from cad import memo, paint

from .steel_shapes import steel


def subtract(a, b):
    return tuple(i - j for i, j in zip(a, b))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def dot(a, b):
    return sum(i * j for i, j in zip(a, b))


def unit(a):
    length = math.sqrt(dot(a, a))
    return tuple(i / length for i in a)


@memo
def facet_compound(polygons):
    from OCP.BRep import BRep_Builder
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon
    from OCP.gp import gp_Pnt
    from OCP.TopoDS import TopoDS_Compound

    builder, compound = BRep_Builder(), TopoDS_Compound()
    builder.MakeCompound(compound)
    for polygon in polygons:
        outline = BRepBuilderAPI_MakePolygon()
        for point in polygon:
            outline.Add(gp_Pnt(*point))
        outline.Close()
        builder.Add(compound, BRepBuilderAPI_MakeFace(outline.Wire(), True).Face())
    return bd.Compound(compound)


class FacetMesh:
    def __init__(self):
        self.polygons = {}

    def polygon(self, material, points):
        points = [tuple(float(value) for value in point) for point in points]
        self.polygons.setdefault(material, []).append(tuple(points))

    def patch(self, material, points):
        """Outline that may not be flat: a fan of triangles from the first point."""
        for second, third in zip(points[1:], points[2:]):
            if math.dist(points[0], second) > 0.01 and math.dist(second, third) > 0.01 and math.dist(points[0], third) > 0.01:
                self.polygon(material, [points[0], second, third])

    def closed(self, material, faces):
        """Faces of a solid, turned outwards whatever their order, as long as they agree."""
        volume = 0
        for face in faces:
            for second, third in zip(face[1:], face[2:]):
                volume += dot(face[0], cross(second, third))
        for face in faces:
            self.polygon(material, face if volume > 0 else face[::-1])

    def box(self, material, x_range, y_range, z_range, without=()):
        (x0, x1), (y0, y1), (z0, z1) = (sorted(limits) for limits in (x_range, y_range, z_range))
        sides = {
            "bottom": [(x0, y0, z0), (x0, y1, z0), (x1, y1, z0), (x1, y0, z0)],
            "top": [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)],
            "front": [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)],
            "rear": [(x0, y1, z0), (x0, y1, z1), (x1, y1, z1), (x1, y1, z0)],
            "right": [(x0, y0, z0), (x0, y0, z1), (x0, y1, z1), (x0, y1, z0)],
            "left": [(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)],
        }
        for name, points in sides.items():
            if name not in without:
                self.polygon(material, points)

    def prism(self, material, axis, outline, extent):
        """Extrude an outline along "x" (outline in y, z), "y" (in x, z) or "z" (in x, y)."""
        place = {
            "x": lambda point, value: (value, *point),
            "y": lambda point, value: (point[0], value, point[1]),
            "z": lambda point, value: (*point, value),
        }[axis]
        start, end = ([place(point, value) for point in outline] for value in extent)
        faces = [start[::-1], end]
        for index in range(len(outline)):
            following = (index + 1) % len(outline)
            faces.append([start[index], start[following], end[following], end[index]])
        self.closed(material, faces)

    def turned(self, material, axis, centre, profile, sides):
        """Revolve a closed (distance along axis, radius) profile around an axis through centre."""
        frame = {"x": (0, 1, 2), "y": (1, 2, 0), "z": (2, 0, 1)}[axis]

        def ring(distance, radius):
            points = []
            for index in range(sides):
                angle = 2 * math.pi * index / sides
                point = [0, 0, 0]
                for value, target in zip((distance, radius * math.cos(angle), radius * math.sin(angle)), frame):
                    point[target] = centre[target] + value
                points.append(tuple(point))
            return points

        faces = []
        for (start, start_radius), (end, end_radius) in zip(profile, profile[1:] + profile[:1]):
            first, second = ring(start, start_radius), ring(end, end_radius)
            if not start_radius and not end_radius:
                continue
            if not start_radius or not end_radius:
                if start == end:
                    faces.append(first if not end_radius else second[::-1])
                    continue
            for index in range(sides):
                following = (index + 1) % sides
                face = [first[index], first[following], second[following], second[index]]
                if not start_radius:
                    face = [first[0], second[following], second[index]]
                elif not end_radius:
                    face = [first[index], first[following], second[0]]
                faces.append(face)
        self.closed(material, faces)

    def bar(self, material, points, diameter, sides=8):
        """Round bar following a polyline."""
        directions = [unit(subtract(b, a)) for a, b in zip(points, points[1:])]
        side = cross(directions[0], (0, 0, 1) if abs(directions[0][2]) < 0.9 else (1, 0, 0))
        rings = []
        for index, point in enumerate(points):
            before, after = directions[max(index - 1, 0)], directions[min(index, len(directions) - 1)]
            along = unit(tuple(a + b for a, b in zip(before, after)))
            side = unit(subtract(side, tuple(dot(side, along) * value for value in along)))
            up = cross(along, side)
            widening = 1 / max(0.5, dot(along, after))
            rings.append(
                [
                    tuple(
                        centre + diameter / 2 * widening * (math.cos(angle) * a + math.sin(angle) * b)
                        for centre, a, b in zip(point, side, up)
                    )
                    for angle in (2 * math.pi * step / sides for step in range(sides))
                ]
            )
        faces = [rings[0][::-1], rings[-1]]
        for first, second in zip(rings, rings[1:]):
            for index in range(sides):
                following = (index + 1) % sides
                corners = [first[index], first[following], second[following], second[index]]
                faces += [[corners[0], corners[1], corners[2]], [corners[0], corners[2], corners[3]]]
        self.closed(material, faces)

    def add(self, other):
        for material, polygons in other.polygons.items():
            self.polygons.setdefault(material, []).extend(polygons)
        return self

    def moved(self, x=0, y=0, z=0):
        return self.mapped(lambda point: (point[0] + x, point[1] + y, point[2] + z))

    def half_turned(self):
        return self.mapped(lambda point: (-point[0], -point[1], point[2]))

    def mirrored(self):
        """Mirror from left to right, keeping the visible sides visible."""
        return self.mapped(lambda point: (-point[0], point[1], point[2]), reverse=True)

    def reversed(self):
        """The same sheet seen from its other side."""
        return self.mapped(lambda point: point, reverse=True)

    def mapped(self, change, reverse=False):
        result = FacetMesh()
        for material, polygons in self.polygons.items():
            result.polygons[material] = [
                tuple(change(point) for point in (polygon[::-1] if reverse else polygon)) for polygon in polygons
            ]
        return result

    def triangles(self):
        return sum(len(polygon) - 2 for polygons in self.polygons.values() for polygon in polygons)

    def part(self, label):
        """One part whose faces carry their materials, so that shading stays smooth between them."""
        materials = sorted(self.polygons)
        shape = facet_compound(tuple(polygon for material in materials for polygon in self.polygons[material]))
        shape.label = label
        shape.material = steel(materials[0])
        faces, start = shape.faces(), 0
        for material in materials:
            end = start + len(self.polygons[material])
            paint(shape, faces[start:end], steel(material))
            start = end
        return shape
