"""Side wall of the cab, between the joint of the nose and the service door. It goes with the nose: the cab view hides both."""

from shapely.geometry import Polygon

from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import bolts, rod
from .car_body import BENDS, FRAME, GLASS_DEPTH, GREY, RUBBER, SEAM, SHADOW, STEEL, along, foot, joint_line, paint_of, side
from .dimensions import *


def wall_shape():
    low = [(521, SILL_BOTTOM), (1990, SILL_BOTTOM), (2115, SILL_SHALLOW), (CAB_WALL - 0.05, SILL_SHALLOW), (CAB_WALL - 0.05, WALL_TOP)]
    front = [(joint(z), z) for z in (WALL_TOP, 2558, 1231, 1183)]
    return Polygon([(place(s), z) for s, z in low + front]).buffer(0)


def cab_window(shrink=0):
    shape = Polygon([(place(s), z) for s, z in CAB_WINDOW]).buffer(-shrink)
    return rounded(shape, 78 - shrink, finely(3, 6))


def grille_shapes():
    """Frame with cut corners, and its opening."""
    s0, s1, z0, z1 = GRILLE
    cut = 62
    points = [(s0 + cut, z0), (s1 - cut, z0), (s1, z0 + cut), (s1, z1 - cut), (s1 - cut, z1), (s0 + cut, z1), (s0, z1 - cut), (s0, z0 + cut)]
    outer = Polygon([(place(s), z) for s, z in points])
    return outer, outer.buffer(-20, join_style="mitre")


def grille(mesh, face, level):
    """Upright blades of the air intake."""
    (s0, s1, z0, z1), cut, (outer, inner) = GRILLE, 62, grille_shapes()
    if level:
        face.sheet(mesh, "z2_band", outer, depth=-5, rows=BENDS)
        return
    face.plate(mesh, "z2_band", outer.difference(inner), 14)
    opening(mesh, face, SHADOW, inner, 46, SHADOW)
    count = 9
    pitch = (s1 - s0 - 40) / count
    for k in range(count):
        y = place(s0 + 20 + (k + 0.5) * pitch)
        drop = max(0, cut - 20 - min(y - place(s0 + 20), place(s1 - 20) - y))
        profile = [(y - 17, 26), (y - 7, -7), (y + 7, -7), (y + 17, 26)]
        heights = (z0 + 22 + drop, 2050, z1 - 22 - drop)
        for a, b in zip(heights, heights[1:]):
            low, high = ([face.place(p, z, d) for p, d in profile] for z in (a, b))
            for j in range(3):
                points_ = [low[j], low[j + 1], high[j + 1], high[j]]
                mesh.patch("z2_band", points_[::-1] if face.is_reversed else points_)


def cab_wall(level, car, way):
    mesh, face = FacetMesh(), side(way)
    window = cab_window()
    bands = paint_of(car, way) if not detail_shapes.is_lean else []
    shape = wall_shape()
    if level == 2:
        face.sheet(mesh, GREY, shape, [window], rows=BENDS[1:2])
        return mesh
    holes = [window]
    if car == "m" and level == 0:
        holes.append(grille_shapes()[1])
    face.sheet(mesh, GREY, shape, holes, bands, rows=BENDS)
    foot(mesh, face, shape, level)
    # Front edge of the wall below the apron.
    for (sa, za), (sb, zb) in (((521, SILL_BOTTOM), (291, 1183)),):
        a, b = (place(sa), za), (place(sb), zb)
        points = [face.place(*a), face.place(*b), face.place(*b, 50), face.place(*a, 50)]
        mesh.patch("z2_sill", points if not face.is_reversed else points[::-1])
    opening(mesh, face, RUBBER, window, GLASS_DEPTH + 30)
    face.plate(mesh, RUBBER, window.buffer(13).difference(window), 5)
    if car == "m":
        grille(mesh, face, level)
    if level:
        return mesh
    # Sliding pane: its upright, and the handle.
    middle = [(1450, 2560), (1590, 3180)]
    a, b = (face.place(place(s), z, GLASS_DEPTH + 2) for s, z in middle)
    rod(mesh, FRAME, a, b, 11, 5)
    # Gutter over the window, filler cap of the sand, lifting point.
    face.box(mesh, SEAM, (place(1160), place(CAB_WALL)), (3268 - 22, 3268 - 8), 16)
    centre = place(1215), 1342
    face.stud(mesh, "z2_red", *centre, [(0, 88), (10, 88), (12, 74), (20, 70), (22, 26), (30, 22)], finely(12, 28))
    face.box(mesh, STEEL, (centre[0] - 9, centre[0] + 9), (1240, 1290), 22)
    face.box(mesh, STEEL, (centre[0] - 9, centre[0] + 9), (1408, 1436), 18)
    if not detail_shapes.is_lean:
        bolts(mesh, SEAM, [face.place(place(s), 1040) for s in (620, 960, 1290)], (way, 0, 0), 26, 8, washer=False)
        joint_line(mesh, face, (1560, SILL_TOP), (1560, 1180), (CAB_WALL, 1180), width=5)
        joint_line(mesh, face, (330, SILL_TOP + 2), (CAB_WALL, SILL_TOP + 2), width=6)
        joint_line(mesh, face, (joint(3200) + 4, 3200), (joint(2558) + 4, 2558), (joint(1231) + 4, 1231), width=6)
    return mesh


def panes(level):
    """Glass of both side windows."""
    mesh = FacetMesh()
    for way in SIDES:
        side(way).sheet(mesh, "z2_glass", cab_window(-2), depth=GLASS_DEPTH, rows=BENDS)
    return mesh
