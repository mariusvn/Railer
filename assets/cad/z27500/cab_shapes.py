"""Small pieces repeated all over the cab. `level` is 0 at full detail and 1 for the view from outside."""

import math

from ..shared import steel_shapes
from ..shared.facets import FacetMesh
from .cab_dials import PRINTS
from .cab_frame import PANELS, cross, dot, subtract, unit
from .cab_materials import MATERIALS, OPACITIES

steel_shapes.APPEARANCES.update(MATERIALS)
steel_shapes.OPACITIES.update(OPACITIES)


def on_panel(name, mesh):
    """From the axes of a panel (u, v, w) to the desk frame."""
    panel = PANELS[name]
    return mesh.mapped(lambda point: panel.place(*point))


def along_panel(name, mesh):
    """Same, for a part whose origin is its own axis."""
    panel = PANELS[name]
    return mesh.mapped(lambda point: panel.direction(*point))


def tilted(mesh, u, v, degrees):
    """Turns a part of a panel counter-clockwise, then places it."""
    turn = math.radians(degrees)
    return mesh.mapped(lambda p: (u + p[0] * math.cos(turn) - p[1] * math.sin(turn), v + p[0] * math.sin(turn) + p[1] * math.cos(turn), p[2]))


def disc(mesh, material, u, v, w, radius, sides):
    mesh.polygon(material, [(u + radius * math.cos(math.tau * k / sides), v + radius * math.sin(math.tau * k / sides), w) for k in range(sides)])


def quad(mesh, material, points):
    """One flat face when it is flat, two triangles otherwise."""
    a, b, c, d = points
    normal = cross(subtract(b, a), subtract(c, a))
    is_flat = abs(dot(normal, subtract(d, a))) < 1e-9 * max(1, math.sqrt(dot(normal, normal)))
    if is_flat and min(math.dist(p, q) for p, q in zip(points, (b, c, d, a))) > 0.01:
        mesh.polygon(material, points)
    else:
        mesh.patch(material, points)


def stack(mesh, material, rings, is_closed=True):
    """Skin through outlines of as many points, each counter-clockwise seen from the end of the stack."""
    count = len(rings[0])
    for low, high in zip(rings, rings[1:]):
        for k in range(count if is_closed else count - 1):
            following = (k + 1) % count
            quad(mesh, material, [low[k], low[following], high[following], high[k]])


def collar(mesh, material, u, v, profile, sides):
    """Open surface of revolution on a panel: (w, radius) from the panel outwards, then to the middle."""
    stack(mesh, material, [[(u + r * math.cos(math.tau * k / sides), v + r * math.sin(math.tau * k / sides), w) for k in range(sides)] for w, r in profile])


def rounded(width, height, radius, steps=4, u=0, v=0):
    """Rectangle with round corners, counter-clockwise."""
    x, y = width / 2 - radius, height / 2 - radius
    points = []
    for quarter, (sx, sy) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        for k in range(steps + 1):
            angle = math.pi / 2 * (quarter + k / steps)
            points.append((u + sx * x + radius * math.cos(angle), v + sy * y + radius * math.sin(angle)))
    return points


def at_height(outline, w):
    return [(u, v, w) for u, v in outline]


def plate(mesh, material, width, height, radius, w0, w1, u=0, v=0, steps=4):
    """Plate with round corners on a panel."""
    outline = rounded(width, height, radius, steps, u, v)
    stack(mesh, material, [at_height(outline, w0), at_height(outline, w1)])
    mesh.polygon(material, at_height(outline, w1))


def frame(mesh, material, rings, radius=4, steps=3, u=0, v=0):
    """Rounded frame: (width, height, w) from the foot outwards, over the lip and down to the face."""
    largest = max(ring[0] for ring in rings)
    outlines = []
    for width, height, w in rings:
        corner = max(0.4, radius - (largest - width) / 2)
        outlines.append(at_height(rounded(width, height, corner, steps, u, v), w))
    stack(mesh, material, outlines)


def pane(mesh, width, height, w, u=0, v=0, material="dial_glass"):
    mesh.polygon(material, at_height([(u - width / 2, v - height / 2), (u + width / 2, v - height / 2), (u + width / 2, v + height / 2), (u - width / 2, v + height / 2)], w))


def body(mesh, material, sections, count=24, power=1.0, ends=True):
    """Solid through rounded sections: (centre, first half axis, second half axis). Below 1, `power` squares the sections."""
    rings = []
    for centre, first, second in sections:
        ring = []
        for k in range(count):
            angle = math.tau * (k + 0.5) / count
            a, b = (math.copysign(abs(value) ** power, value) for value in (math.cos(angle), math.sin(angle)))
            ring.append(tuple(c + a * f + b * s for c, f, s in zip(centre, first, second)))
        rings.append(ring)
    triangles = []
    for low, high in zip(rings, rings[1:]):
        for k in range(count):
            following = (k + 1) % count
            triangles += [[low[k], low[following], high[following]], [low[k], high[following], high[k]]]
    if ends:
        for face in (rings[0][::-1], rings[-1]):
            triangles += [[face[0], b, c] for b, c in zip(face[1:], face[2:])]
    mesh.closed(material, triangles)


def curve(points, steps):
    """Smooth line through points (Catmull-Rom)."""
    padded = [points[0], *points, points[-1]]
    result = []
    for before, start, end, after in zip(padded, padded[1:], padded[2:], padded[3:]):
        for step in range(steps):
            t = step / steps
            result.append(tuple(
                0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3)
                for a, b, c, d in zip(before, start, end, after)
            ))  # fmt: skip
    return [*result, points[-1]]


def slab(mesh, material, points, thickness):
    """Flat sheet with a thickness, given by its visible side. It shows from everywhere."""
    normal = flat_normal(points)
    rear = [tuple(p - thickness * n for p, n in zip(point, normal)) for point in points]
    mesh.polygon(material, points)
    mesh.polygon(material, rear[::-1])
    for k in range(len(points)):
        following = (k + 1) % len(points)
        mesh.polygon(material, [rear[k], rear[following], points[following], points[k]])


def inset(outline, distance):
    """Outline moved inwards, sides kept parallel. Counter-clockwise (u, v)."""
    result = []
    for before, corner, after in zip([outline[-1], *outline], outline, [*outline[1:], outline[0]]):
        sides = []
        for (u0, v0), (u1, v1) in ((before, corner), (corner, after)):
            length = math.hypot(u1 - u0, v1 - v0)
            sides.append((-(v1 - v0) / length, (u1 - u0) / length))
        (a, b), (c, d) = sides
        scale = distance / max(0.35, 1 + a * c + b * d)
        result.append((corner[0] + scale * (a + c), corner[1] + scale * (b + d)))
    return result


def round_corners(outline, radii, steps=5):
    """Replaces corners by arcs: `radii` by index of the corner."""
    result = []
    for index, corner in enumerate(outline):
        radius = radii.get(index)
        if not radius:
            result.append(corner)
            continue
        before, after = outline[index - 1], outline[(index + 1) % len(outline)]
        towards = []
        for other in (before, after):
            length = math.dist(corner, other)
            towards.append(((other[0] - corner[0]) / length, (other[1] - corner[1]) / length))
        (a, b), (c, d) = towards
        half = math.acos(max(-1, min(1, a * c + b * d))) / 2
        reach = radius / math.tan(half)
        start, end = (corner[0] + a * reach, corner[1] + b * reach), (corner[0] + c * reach, corner[1] + d * reach)
        for k in range(steps + 1):
            t = k / steps
            result.append(tuple((1 - t) ** 2 * s + 2 * t * (1 - t) * m + t * t * e for s, m, e in zip(start, corner, end)))
    return result


def panel_plate(mesh, outline, level, material="panel_laminate", gap=1.3, pieces=None, joint=3):
    """Sheet of a panel, 4 mm thick, with a dark joint around it. Counter-clockwise (u, v).

    `pieces` replaces the face when it has holes. `joint` is how far the dark strip goes past the outline.
    """
    if level:
        for piece in pieces or [outline]:
            mesh.polygon(material, at_height(piece, 0))
        return
    edge, outer = inset(outline, gap), inset(outline, -joint)
    stack(mesh, material, [at_height(edge, -4), at_height(edge, 0)])
    stack(mesh, "joint_shadow", [at_height(outer, -4), at_height(edge, -4)])
    if pieces is None:
        mesh.polygon(material, at_height(edge, 0))
        return
    for piece in pieces:
        mesh.polygon(material, at_height([clamp_into(point, outline, edge) for point in piece], 0))


def clamp_into(point, outline, edge):
    """The point of the inset outline when `point` is a corner of the outline, or on one of its sides."""
    for corner, moved in zip(outline, edge):
        if math.dist(point, corner) < 1e-6:
            return moved
    for k in range(len(outline)):
        (a, b), (c, d) = (outline[k], outline[(k + 1) % len(outline)]), (edge[k], edge[(k + 1) % len(edge)])
        length = math.dist(a, b)
        if length and abs(math.dist(a, point) + math.dist(point, b) - length) < 1e-6:
            # At the same u, so that upright cuts stay upright.
            share = (point[0] - c[0]) / (d[0] - c[0]) if abs(d[0] - c[0]) > 1e-3 else math.dist(a, point) / length
            return tuple(p + (q - p) * share for p, q in zip(c, d))
    return point


def printed(mesh, item, level):
    """The printed face of a plate, with its edge. Labels are held by two small screws."""
    outline = item.outline_points()
    face = item.corners(outline)
    mesh.polygon("cab_dials", face)
    if level or item.lift < 1 or item.outline == "round" or item.lift > 5:
        return
    foot = [(u, v, 0) for u, v, _ in face]
    for index in range(len(face)):
        following = (index + 1) % len(face)
        mesh.polygon("label_plate", [foot[index], foot[following], face[following], face[index]])
    if item.name.startswith("label"):
        for side in (-1, 1):
            u, v, w = item.corners([(side * (item.width / 2 - 3.2), 0)])[0]
            collar(mesh, "screw_steel", u, v, [(w, 1.25), (w + 0.5, 1.05), (w + 0.7, 0.5)], 8)
            disc(mesh, "joint_shadow", u, v, w + 0.7, 0.5, 6)


def prints(panel, level):
    mesh = FacetMesh()
    for item in PRINTS:
        if item.panel == panel and not (level and item.name.startswith("label")):
            printed(mesh, item, level)
    return on_panel(panel, mesh)


def screw(mesh, u, v, w=0, radius=4.6, material="screw_steel"):
    """Slotted head. The slot is turned at random, but always the same way."""
    turn = (u * 12.9898 + v * 78.233) % math.pi
    head, sides, half = FacetMesh(), 16, radius * 0.13
    height, depth = radius * 0.36, radius * 0.2
    collar(head, material, 0, 0, [(0, radius * 1.02), (height * 0.55, radius), (height, radius * 0.84)], sides)
    reach, start = radius * 0.84, math.asin(half / (radius * 0.84))
    chord = reach * math.cos(start)
    for side in (1, -1):
        arc = [start + (math.pi - 2 * start) * k / 8 for k in range(9)]
        head.polygon(material, [(side * reach * math.cos(a), side * reach * math.sin(a), height) for a in arc])
        wall = [(-chord, side * half, height), (chord, side * half, height), (chord, side * half, height - depth), (-chord, side * half, height - depth)]
        head.polygon(material, wall[::-side])
    head.polygon("joint_shadow", [(-chord, -half, height - depth), (chord, -half, height - depth), (chord, half, height - depth), (-chord, half, height - depth)])
    # Shadow of the countersink.
    collar(head, "joint_shadow", 0, 0, [(0.12, radius * 1.2), (0.12, radius)], sides)
    mesh.add(tilted(head, u, v, math.degrees(turn)).moved(z=w))


def socket_screw(mesh, u, v, w=0, radius=4.6, material="black_steel"):
    """Head with a hexagonal socket."""
    sides, height, hole = 18, radius * 0.5, radius * 0.5
    collar(mesh, material, u, v, [(w, radius), (w + height * 0.6, radius), (w + height, radius * 0.75), (w + height, hole)], sides)
    collar(mesh, "joint_shadow", u, v, [(w + height, hole), (w + 0.4, hole)], 6)
    disc(mesh, "joint_shadow", u, v, w + 0.4, hole, 6)


def bezel(mesh, u, v, level, radius=17.5, inner=12.5):
    """Black ring around a round button or a lamp."""
    if level:
        collar(mesh, "satin_plastic", u, v, [(0, radius), (4, radius), (6, radius - 2), (6, inner), (2, inner)], 8)
        return
    profile = [(0, radius + 0.7), (1, radius + 0.7), (1.3, radius), (3.6, radius - 0.2), (5, radius - 0.9), (5.8, radius - 2), (6, radius - 3), (5.7, inner + 0.6), (4.8, inner), (0.6, inner)]
    collar(mesh, "satin_plastic", u, v, profile, 32)
    disc(mesh, "joint_shadow", u, v, 0.6, inner, 24)


def breaker_collar(mesh, x, y):
    """Hexagonal nut and threaded collar of a thermal breaker, on the printed board (w = 2). The hole takes a button of radius 6.5."""
    sides, nut_top, top = 12, 4.6, 6
    circle = lambda radius, count, w: [(x + radius * math.cos(math.tau * k / count), y + radius * math.sin(math.tau * k / count), w) for k in range(count)]
    nut, foot = circle(9.8, 6, nut_top), circle(8, sides, nut_top)
    stack(mesh, "satin_plastic", [circle(9.8, 6, 2), nut])
    for k in range(6):
        following = (k + 1) % 6
        mesh.polygon("satin_plastic", [nut[k], nut[following], foot[2 * following], foot[2 * k + 1], foot[2 * k]])
    collar(mesh, "satin_plastic", x, y, [(nut_top, 8), (top, 8), (top, 7.1)], sides)
    collar(mesh, "joint_shadow", x, y, [(top, 7.1), (2, 7.1)], sides)


def cap(material, level=0, radius=12, height=9):
    """Round button in its own axes: the origin is on the panel. The top is slightly hollow."""
    mesh = FacetMesh()
    if level:
        collar(mesh, material, 0, 0, [(0, radius), (height, radius - 1)], 10)
        disc(mesh, material, 0, 0, height, radius - 1, 10)
        return mesh
    sides = 28
    profile = [(0, radius), (height - 1.6, radius), (height - 0.7, radius - 0.3), (height - 0.1, radius - 1), (height, radius - 1.8), (height - 0.5, radius * 0.72), (height - 0.8, radius * 0.4)]
    collar(mesh, material, 0, 0, profile, sides)
    disc(mesh, material, 0, 0, height - 0.8, radius * 0.4, sides)
    return mesh


def fixed_button(mesh, u, v, material, level, radius=12, height=9):
    bezel(mesh, u, v, level, radius + 5.5, radius + 0.5)
    mesh.add(cap(material, level, radius, height).moved(u, v))


def knob(radius=17, height=19):
    """Black rotary knob: a skirt and a grip across it, with a white mark that points to the top."""
    mesh = FacetMesh()
    sides = 32
    collar(mesh, "satin_plastic", 0, 0, [(0, radius), (4, radius), (5.6, radius - 0.8), (6.4, radius - 2.4)], sides)
    disc(mesh, "satin_plastic", 0, 0, 6.4, radius - 2.4, sides)
    grip = lambda width, length, w: at_height(rounded(width, length, width / 2 - 0.01, 5), w)
    long, wide = 2 * radius - 0.5, radius * 0.62
    rings = [grip(wide + 1.6, long, 5.6), grip(wide + 0.4, long, 9), grip(wide - 0.6, long - 0.4, height - 2.4), grip(wide - 1.4, long - 1.4, height - 0.8), grip(wide - 3.4, long - 3.6, height)]
    stack(mesh, "satin_plastic", rings)
    mesh.polygon("satin_plastic", rings[-1])
    mesh.box("needle_white", (-0.75, 0.75), (radius * 0.25, radius - 2.2), (height, height + 0.25), without=("bottom",))
    return mesh


def gauge(mesh, item, radius, level):
    """Round pressure gauge: flange, bezel, printed face behind a glass."""
    u, v, face = item.u, item.v, item.width / 2
    if level:
        collar(mesh, "instrument_black", u, v, [(0, radius), (6, radius - 1), (13, face + 3), (13, face), (item.lift, face)], 12)
        return
    profile = [
        (0, radius + 0.4), (3.8, radius + 0.3), (5, radius - 0.4), (5.6, radius - 1.6), (5.6, face + 4.4), (11.4, face + 4), (12.8, face + 3.4),
        (13.6, face + 2.2), (13.6, face + 1.2), (12.8, face + 0.5), (item.lift, face - 0.2),
    ]  # fmt: skip
    collar(mesh, "instrument_black", u, v, profile, 56)
    for k in range(4):
        angle = math.radians(45 + 90 * k)
        screw(mesh, u + (radius - 3.2) * math.cos(angle), v + (radius - 3.2) * math.sin(angle), 5.6, 1.5)
    disc(mesh, "dial_glass", u, v, 11.9, face + 0.4, 40)


def square_frame(mesh, u, v, width, height, face_width, face_height, depth, face_depth, material="instrument_black", level=0, radius=3.5, glass=False):
    """Instrument housing with a sunken face."""
    lip = min(6, (width - 4 - face_width) / 2, (height - 4 - face_height) / 2)
    if level:
        frame(mesh, material, [(width, height, 0), (width - 3, height - 3, depth), (face_width, face_height, depth), (face_width, face_height, face_depth)], 0.5, 1, u, v)
        return
    rings = [
        (width, height, 0), (width, height, depth - 1.8), (width - 1, height - 1, depth - 0.6), (width - 3.2, height - 3.2, depth),
        (face_width + lip + 1.2, face_height + lip + 1.2, depth), (face_width + lip, face_height + lip, depth - 0.7), (face_width, face_height, face_depth),
    ]  # fmt: skip
    frame(mesh, material, rings, radius, 3, u, v)
    if glass:
        w = depth - 1.6
        share = (depth - 0.7 - w) / (depth - 0.7 - face_depth)
        pane(mesh, face_width + lip * (1 - share), face_height + lip * (1 - share), w, u, v)


def pointer(material, length, tail, width, tip, angle, hub=0):
    """Needle in the axes of its panel, turned to the start of its scale (degrees, clockwise from the top)."""
    mesh = FacetMesh()
    outline = [(width / 2, 0), (tip / 2, length - tip), (0, length), (-tip / 2, length - tip), (-width / 2, 0)]
    if tail:
        outline += [(-width / 2, -tail), (width / 2, -tail)]
    mesh.prism(material, "z", outline, (0, 1.2))
    if hub:
        collar(mesh, "satin_plastic", 0, 0, [(-1, hub), (2.4, hub), (3.1, hub - 0.5), (3.4, hub - 1.6)], 24)
        disc(mesh, "satin_plastic", 0, 0, 3.4, hub - 1.6, 24)
    return turned_to(mesh, angle)


def turned_to(mesh, angle):
    return tilted(mesh, 0, 0, -angle)


def sphere(mesh, material, centre, radius, sides=20, rows=10):
    profile = [(-radius * math.cos(math.pi * k / rows), radius * math.sin(math.pi * k / rows)) for k in range(rows + 1)]
    profile[0], profile[-1] = (-radius, 0), (radius, 0)
    mesh.turned(material, "z", centre, profile, sides)


def flat_normal(points):
    a, b, c = points[:3]
    return unit(cross(subtract(b, a), subtract(c, a)))


def facing(mesh, material, points, towards):
    """Flat or nearly flat outline, turned so that it is seen from `towards`."""
    normal = flat_normal(points)
    side = sum(n * (t - p) for n, t, p in zip(normal, towards, points[0]))
    points = points if side > 0 else points[::-1]
    if len(points) == 4:
        quad(mesh, material, points)
    else:
        mesh.patch(material, points)


def louvres(mesh, material, width, height, count, w, u=0, v=0, depth=9, across=False, thickness=1.4):
    """Slanted blades in a dark opening. `across`: the blades stand upright."""
    blades = FacetMesh()
    long, wide = (height, width) if across else (width, height)
    pitch = wide / count
    pane(blades, long, wide, -depth, material="joint_shadow")
    for index in range(count):
        y = -wide / 2 + (index + 0.5) * pitch
        blades.prism(material, "x", [(y - pitch * 0.34, 0), (y - pitch * 0.34 + thickness, 0), (y + pitch * 0.34, -depth * 0.8), (y + pitch * 0.34 - thickness, -depth * 0.8)], (-long / 2, long / 2))
    mesh.add(tilted(blades, u, v, 90 if across else 0).moved(z=w))


def hinge(mesh, x, y, z0, z1, radius=6, material="brushed_steel"):
    """Upright pin with two knuckle joints."""
    height = z1 - z0
    for k in range(3):
        mesh.turned(material, "z", (x, y, 0), [(z0 + height * k / 3 + 0.4, 0), (z0 + height * k / 3 + 0.4, radius), (z0 + height * (k + 1) / 3 - 0.4, radius), (z0 + height * (k + 1) / 3 - 0.4, 0)], 14)
