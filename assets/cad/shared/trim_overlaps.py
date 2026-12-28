# /// script
# dependencies = ["numpy>=2", "shapely>=2.1"]
# ///
"""Removes z-fighting: where two faces turned the same way lie in the same plane, only one is kept.

uv run assets/cad/shared/trim_overlaps.py MODEL [MODEL ...]

Runs between `cad run` and Blender, on `build/cad/<model>.faces.json`. The covered part of the larger face is cut
away, so nothing changes to the eye. The cut faces become triangles. Prints what is left, and exits with 1 if it is
not nothing.
"""

import json
import sys
from pathlib import Path

import numpy as np
import shapely
from shapely import STRtree
from shapely.geometry import Polygon

FOLDER = Path(__file__).resolve().parents[3] / "build" / "cad"
# Metres between two planes under which they flicker, and under which none is in front of the other.
GAP, SAME_PLANE = 0.004, 0.0005
# Smallest overlap that shows, in square metres.
LEAST_AREA = 1e-5
TRANSPARENT = {"glass", "rooflight", "steel_mesh"}


class Face:
    def __init__(self, solid, place, material, loops):
        self.solid, self.place, self.material = solid, place, material
        self.loops = [np.array(loop) for loop in loops]
        outline = self.loops[0] - self.loops[0][0]
        normal = np.cross(outline, np.roll(outline, -1, axis=0)).sum(axis=0) / 2
        size = np.linalg.norm(normal)
        self.normal = normal / size if size > 1e-9 else None
        self.offset = float(self.normal @ self.loops[0][0]) if size > 1e-9 else 0.0
        self.is_cut = False

    def flatten(self, axes):
        self.shape = Polygon(self.loops[0] @ axes.T, [loop @ axes.T for loop in self.loops[1:]]).buffer(0)
        self.area = self.shape.area

    def wins(self, other):
        """The outer one stays, then the one that is not transparent, then the smaller, which is the detail."""
        if abs(self.offset - other.offset) > SAME_PLANE:
            return self.offset > other.offset
        rank = lambda face: (face.material in TRANSPARENT, round(face.area, 6), -face.solid, face.place)
        return rank(self) < rank(other)


def plane_axes(normal):
    first = np.cross(normal, np.eye(3)[np.argmin(np.abs(normal))])
    first /= np.linalg.norm(first)
    return np.array((first, np.cross(normal, first)))


def overlaps(faces):
    """Pairs that cover each other, among faces of about the same direction, with the axes of their planes."""
    groups = {}
    for face in faces:
        if face.normal is not None:
            groups.setdefault(tuple(np.round(face.normal, 3) + 0.0), []).append(face)
    for members in groups.values():
        axes = plane_axes(members[0].normal)
        for face in members:
            face.flatten(axes)
        first, second = STRtree([face.shape for face in members]).query([face.shape for face in members], predicate="intersects")
        for one, two in zip(first, second):
            if one < two and abs(members[one].offset - members[two].offset) <= GAP:
                if members[one].shape.intersection(members[two].shape).area > LEAST_AREA:
                    yield members[one], members[two], axes


def triangles_of(face, axes, corners):
    """What is left of a cut face, back in space, on the corners that already exist."""
    result = []
    for triangle in shapely.constrained_delaunay_triangles(face.shape).geoms:
        flat = np.array(triangle.exterior.coords)[:3]
        turn = (flat[1][0] - flat[0][0]) * (flat[2][1] - flat[0][1]) - (flat[1][1] - flat[0][1]) * (flat[2][0] - flat[0][0])
        if abs(turn) < 1e-7:
            continue
        points = []
        for across, up in flat if turn > 0 else flat[::-1]:
            point = axes[0] * across + axes[1] * up + face.normal * face.offset
            distances = np.abs(corners - point).max(axis=1)
            nearest = int(np.argmin(distances))
            points.append((corners[nearest] if distances[nearest] < 2e-5 else np.round(point, 6)).tolist())
        result.append([points])
    return result


def list_faces(solids):
    return [Face(number, place, material, loops) for number, (material, _, faces) in enumerate(solids) for place, loops in enumerate(faces)]


def trim(solids):
    faces = list_faces(solids)
    cut = {}
    for one, two, axes in list(overlaps(faces)):
        loser, winner = (two, one) if one.wins(two) else (one, two)
        cut.setdefault((loser.solid, loser.place), (loser, axes, []))[2].append(winner)
    replaced = {}
    for key, (loser, axes, winners) in cut.items():
        loser.left = loser.shape.difference(shapely.union_all([winner.shape for winner in winners]))
    for key, (loser, axes, winners) in cut.items():
        loser.shape = loser.left
        # Slivers thinner than 0.2 mm come from rounding.
        pieces = [piece for piece in getattr(loser.shape, "geoms", [loser.shape]) if piece.geom_type == "Polygon" and not piece.buffer(-1e-4).is_empty]
        corners = np.concatenate([loop for face in (loser, *winners) for loop in face.loops])
        loser.shape = shapely.MultiPolygon(pieces)
        replaced[key] = triangles_of(loser, axes, corners) if pieces else []
    result = []
    for number, (material, crease, loops_of_faces) in enumerate(solids):
        kept = []
        for place, loops in enumerate(loops_of_faces):
            kept += replaced.get((number, place), [loops])
        if kept:
            result.append([material, crease, kept])
    return result, len(cut)


def main():
    has_overlap = False
    for name in sys.argv[1:]:
        path = FOLDER / f"{name}.faces.json"
        document = json.loads(path.read_text())
        for level, record in enumerate(document["levels"]):
            record["solids"], count = trim(record["solids"])
            left = [(one, two) for one, two, _ in overlaps(list_faces(record["solids"]))]
            area = sum(one.shape.intersection(two.shape).area for one, two in left)
            print(f"{name} level {level}: {count} faces cut, {len(left)} overlaps left, {area:.4f} m2", flush=True)
            for one, two in left[:3]:
                print(f"  {one.material} / {two.material} near {one.loops[0][0].tolist()}")
            has_overlap |= bool(left)
        path.write_text(json.dumps(document))
    sys.exit(has_overlap)


if __name__ == "__main__":
    main()
