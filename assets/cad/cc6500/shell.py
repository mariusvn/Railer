"""Surfaces shared by the middle of the body and the cabs: sides with their livery, roof slope, and the plan of the front."""

import shapely
from shapely.geometry import Point, Polygon

from ..bb26000.bent_tube import bent_tube
from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh, cross, dot, subtract
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, rod, spindle, tube
from .dimensions import *

GREY, RED, ORANGE, SLATE, ROOF, SEAM = "tee_grey", "tee_red", "tee_orange", "tee_slate", "roof_slate", "body_seam"
SHADOW = "deep_shadow"


def body_face(side, out=0):
    """One side, with (y, z) along it. It follows the narrowing of the cabs."""
    return Face(lambda y, z, depth=0: (side * (half_width(y) + out - depth), y, z), side < 0)


def ahead(points):
    """From distances ahead of the middle to y."""
    return Polygon([(-d, z) for d, z in points])


def livery():
    """Bands of one side, for its front half: (finish, shape) painted over the grey."""
    outer, inner = ahead(ARROW_OUTER), ahead(ARROW_INNER)
    slate = ahead([(7300, EAVES), (9400, EAVES), (9400, SLATE_LOW), (6725, SLATE_LOW)])
    notch = ahead([(6840, EAVES), (7300, EAVES), (6725, 2606), (6300, 2447), (6935, RED_TOP)])
    upper = ahead([(0, RED_TOP), (6935, RED_TOP), (6840, EAVES), (0, EAVES)])
    return [(SLATE, slate), (ORANGE, outer), (RED, inner), (ORANGE, notch), (ORANGE, upper), (RED, ahead([(-10, 1100), (9500, 1100), (9500, STRIPE_TOP), (-10, STRIPE_TOP)]))]


def outward(mesh, material, points, inside):
    """Turned so that it is seen from the side opposite to a point."""
    points = [point for k, point in enumerate(points) if math.dist(point, points[k - 1]) > 0.01]
    if len(points) < 3:
        return
    normal = [0, 0, 0]
    for a, b in zip(points, points[1:] + points[:1]):
        normal = [n + c for n, c in zip(normal, cross(a, b))]
    middle = [sum(axis) / len(points) for axis in zip(*points)]
    mesh.patch(material, points if dot(normal, subtract(middle, inside)) > 0 else points[::-1])


def strips(mesh, material, rows, inside):
    """Skin between lines of as many points each."""
    for low, high in zip(rows, rows[1:]):
        for a, b, c, d in zip(low, low[1:], high[1:], high):
            outward(mesh, material, [a, b, c, d], inside)


def visor_side(y, z):
    """Half width of the slope of the roof."""
    return half_width(y) + LIP - ROOF_SLOPE * (z - LIP_TOP)


def seam(mesh, face, points, width=5, lift=0.7, is_closed=False, material=SEAM):
    """Dark joint between two sheets, only in the sculpted model."""
    if detail_shapes.is_lean or detail_shapes.is_coarse:
        return
    line_ = shapely.LinearRing(points) if is_closed else shapely.LineString(points)
    face.sheet(mesh, material, line_.buffer(width / 2, cap_style="flat", join_style="mitre"), depth=-lift)


def handrail(mesh, points, feet, material="rail_steel", radius=17, bend=45, sides=12):
    """Bent bar; `feet` are its plates: (place on the skin, half sizes along y and z)."""
    bent_tube(mesh, material, points, radius, bend, sides)
    for (x, y, z), (half_y, half_z) in feet:
        side = 1 if x > 0 else -1
        chamfered_box(mesh, material, across(side, abs(x) - 2, abs(x) + 9), (y - half_y, y + half_y), (z - half_z, z + half_z), 3)
        bolts(mesh, "galvanised", [(side * (abs(x) + 9), y, z + way * half_z * 0.5) for way in SIDES], (side, 0, 0), 20, 8, washer=False)
