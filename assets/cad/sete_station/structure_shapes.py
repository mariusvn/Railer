"""Shapes for buildings and bridges.

Models are written in metres in the site frame of the REFERENCES.md files: `x` along the building, `b` across it
(positive towards the town) and `h` above the top of the rail. The GLB has X = x, Y = h, Z = b.

A solid keeps its real polygons, holes included, and assets/blender/optimize_building.py turns them into a mesh.
This is why these scripts do not use the CAD kernel: it only exports loose triangles, where rounded edges and
smooth shading are no longer possible, and it is slow with the thousands of rivets and tiles of a station.

Edges below `crease` degrees are shaded smooth. At full detail, `Structure.add` cuts the sharp edges of the
materials listed in ARRISES, so that they catch the light.
"""

import math

APPEARANCES = {
    # name: (sRGB colour, metallic, roughness)
    "limestone": ("#B9A687", 0.0, 0.9),
    # Single dressed stones, whose joints are modelled: no joints from a texture on them.
    "carved_limestone": ("#B9A687", 0.0, 0.9),
    "carved_grey_stone": ("#8E7D68", 0.0, 0.92),
    "carved_weathered_stone": ("#A39A8A", 0.0, 0.95),
    "grey_stone": ("#8E7D68", 0.0, 0.92),
    "quay_stone": ("#A79F90", 0.0, 0.95),
    "render_ochre": ("#D6A65C", 0.0, 0.92),
    "render_cream": ("#CFB49C", 0.0, 0.92),
    "render_grey": ("#A3988A", 0.0, 0.95),
    "render_white": ("#E6E2D8", 0.0, 0.9),
    "roof_tiles": ("#774A39", 0.0, 0.9),
    "ridge_tiles": ("#7F4F3C", 0.0, 0.9),
    "weathered_stone": ("#A39A8A", 0.0, 0.95),
    "sign_letters": ("#EDEBE4", 0.0, 0.5),
    "roof_sheet": ("#5A5859", 0.2, 0.7),
    # The same roof with its ribs modelled, so that it does not get them a second time from a texture.
    "corrugated_roof": ("#5A5859", 0.2, 0.7),
    "rooflight": ("#E8D9AC", 0.0, 0.6),
    "zinc": ("#85888A", 0.5, 0.6),
    "joinery": ("#77775A", 0.0, 0.6),
    "window_dark": ("#3D443F", 0.0, 0.4),
    "glass": ("#33424A", 0.0, 0.08),
    "painted_steel_green": ("#3F6152", 0.0, 0.6),
    "painted_steel_pale_green": ("#9DB3A4", 0.0, 0.65),
    "painted_steel_red": ("#7E2C27", 0.0, 0.65),
    "painted_steel_white": ("#DDE0DE", 0.0, 0.5),
    "painted_steel_light_grey": ("#C3CACC", 0.0, 0.55),
    "painted_steel_dark": ("#3A3D3F", 0.1, 0.5),
    "steel_mesh": ("#4B4E50", 0.2, 0.6),
    "concrete": ("#A9A59B", 0.0, 0.92),
    "brick": ("#7D6552", 0.0, 0.92),
    "timber": ("#6B4B3C", 0.0, 0.85),
    "clock_face": ("#F2F0E8", 0.0, 0.4),
    "bare_steel": ("#5F5049", 0.6, 0.6),
    "painted_cast_iron": ("#456B5B", 0.0, 0.5),
    "painted_cast_iron_pale": ("#9DB3A4", 0.0, 0.55),
    "galvanised_steel": ("#A9AEAF", 0.5, 0.5),
    "lamp_housing": ("#8B8C88", 0.1, 0.55),
    "lamp_glass": ("#E9E8DF", 0.0, 0.3),
    "speaker_box": ("#3A3431", 0.0, 0.6),
    "loudspeaker": ("#CFCDBD", 0.0, 0.5),
    "loudspeaker_mesh": ("#2C2E30", 0.3, 0.7),
}

# Width of the cut on the edges of each material, at full detail.
ARRISES = {
    "limestone": 0.014,
    "carved_limestone": 0.014,
    "carved_grey_stone": 0.012,
    "carved_weathered_stone": 0.012,
    "grey_stone": 0.012,
    "weathered_stone": 0.012,
    "quay_stone": 0.03,
    "concrete": 0.012,
    "painted_steel_green": 0.005,
    "painted_steel_pale_green": 0.005,
    "painted_steel_white": 0.008,
    "painted_steel_light_grey": 0.01,
    "painted_steel_dark": 0.005,
    "painted_cast_iron": 0.006,
    "painted_cast_iron_pale": 0.006,
    "joinery": 0.006,
}
# Plates and bars thinner than this keep their plain edges.
THINNEST_BEVELED = 0.03
CREASE = 50


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def subtract(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def scale(a, factor):
    return (a[0] * factor, a[1] * factor, a[2] * factor)


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def length(a):
    return math.sqrt(dot(a, a))


def unit(a):
    return scale(a, 1 / length(a))


def between(start, end, share):
    return add(start, scale(subtract(end, start), share))


def area_vector(loop):
    total = (0, 0, 0)
    for first, second in zip(loop, loop[1:] + loop[:1]):
        total = add(total, cross(subtract(first, loop[0]), subtract(second, loop[0])))
    return scale(total, 0.5)


def across_and_up(along):
    """Two directions square with `along` and with each other."""
    first = unit(cross(along, (0, 0, 1) if abs(along[2]) < 0.9 else (1, 0, 0)))
    return first, cross(along, first)


class Solid:
    """Faces seen from outside in a right-handed frame of x, b, h. A face is an outline and its holes."""

    def __init__(self, faces, crease=CREASE):
        self.faces, self.crease = faces, crease

    def beveled(self, _width):
        return self

    def points(self):
        return (point for face in self.faces for loop in face for point in loop)


def distinct(loop):
    kept = [point for index, point in enumerate(loop) if math.dist(point, loop[index - 1]) > 1e-5]
    return [tuple(float(value) for value in point) for point in kept]


def shrunk(loop, normal, width):
    """The loop moved into the material, which is on its left seen against `normal`."""
    result = []
    for index, point in enumerate(loop):
        before = cross(normal, unit(subtract(point, loop[index - 1])))
        after = cross(normal, unit(subtract(loop[(index + 1) % len(loop)], point)))
        result.append(add(point, scale(add(before, after), width / max(0.4, 1 + dot(before, after)))))
    return result


def without_corners(loop, width):
    """Cuts the corners sharper than the crease, wide enough to survive a `shrunk` of the same width."""
    result = []
    for index, point in enumerate(loop):
        before, after = subtract(point, loop[index - 1]), subtract(loop[(index + 1) % len(loop)], point)
        turn = math.acos(max(-1, min(1, dot(unit(before), unit(after)))))
        cut = width * max(1, 1.4 * math.tan(turn / 4) / max(0.01, math.cos(turn / 2)))
        if turn < math.radians(CREASE) or min(length(before), length(after)) < 3 * cut:
            result.append(point)
        else:
            result += [subtract(point, scale(unit(before), cut)), add(point, scale(unit(after), cut))]
    return result


class Sweep(Solid):
    """Straight extrusion of a flat outline."""

    def __init__(self, outline, direction, holes=(), crease=CREASE, has_ends=True):
        self.outline, self.holes = distinct(outline), [distinct(hole) for hole in holes]
        self.direction, self.crease = tuple(direction), crease
        self.normal = unit(area_vector(self.outline))
        if dot(self.normal, self.direction) < 0:
            self.outline.reverse()
            self.normal = scale(self.normal, -1)
        for hole in self.holes:
            if dot(area_vector(hole), self.normal) > 0:
                hole.reverse()
        self.width, self.has_ends = 0, has_ends

    def beveled(self, width):
        thickness = dot(self.normal, self.direction)
        middle = area_vector(self.outline)
        perimeter = sum(math.dist(a, b) for a, b in zip(self.outline, self.outline[1:] + self.outline[:1]))
        narrowest = min(thickness, 2 * length(middle) / perimeter)
        shortest = min(math.dist(a, b) for loop in (self.outline, *self.holes) for a, b in zip(loop, loop[1:] + loop[:1]))
        width = min(width, narrowest / 6, shortest / 2.5)
        if width < 0.002 or narrowest < THINNEST_BEVELED or self.crease > CREASE:
            return self
        result = Sweep(self.outline, self.direction, self.holes)
        result.outline = without_corners(result.outline, width)
        result.width = width
        return result

    @property
    def faces(self):
        loops = [self.outline, *self.holes]
        if self.width:
            share = self.width / dot(self.normal, self.direction)
            inner = [shrunk(loop, self.normal, self.width) for loop in loops]
            levels = [(inner, 0), (loops, share), (loops, 1 - share), (inner, 1)]
        else:
            levels = [(loops, 0), (loops, 1)]
        rings = [[[add(point, scale(self.direction, share)) for point in loop] for loop in group] for group, share in levels]
        faces = [[loop[::-1] for loop in rings[0]], rings[-1]] if self.has_ends else []
        for lower, upper in zip(rings, rings[1:]):
            for low, high in zip(lower, upper):
                for index in range(len(low)):
                    after = (index + 1) % len(low)
                    faces.append([[low[index], low[after], high[after], high[index]]])
        return faces


def swept(outline, direction, holes=()):
    return Sweep(outline, direction, holes)


def box(x_range, b_range, h_range):
    (x0, x1), (b0, b1), (h0, h1) = (sorted(limits) for limits in (x_range, b_range, h_range))
    # Extruded along its longest side, whose edges are the ones that show.
    corners = lambda axis: {
        "x": ([(x0, b0, h0), (x0, b1, h0), (x0, b1, h1), (x0, b0, h1)], (x1 - x0, 0, 0)),
        "b": ([(x0, b0, h0), (x1, b0, h0), (x1, b0, h1), (x0, b0, h1)], (0, b1 - b0, 0)),
        "h": ([(x0, b0, h0), (x1, b0, h0), (x1, b1, h0), (x0, b1, h0)], (0, 0, h1 - h0)),
    }[axis]
    return Sweep(*corners(max(zip((x1 - x0, b1 - b0, h1 - h0), "xbh"))[1]))


def prism(axis, outline, extent, holes=()):
    """Outline in the two other coordinates, in the order x, b, h."""
    start, end = extent
    index = "xbh".index(axis)

    def lift(point):
        return (*point[:index], start, *point[index:])

    direction = [0, 0, 0]
    direction[index] = end - start
    return Sweep([lift(point) for point in outline], direction, [[lift(point) for point in hole] for hole in holes])


def beam(start, end, width, depth, side=None):
    """Rectangular bar between two points. `side` is the direction of the width, horizontal by default."""
    along = unit(subtract(end, start))
    if side is None:
        side = cross(along, (0, 0, 1)) if abs(along[2]) < 0.999 else (1, 0, 0)
    side = scale(unit(side), width / 2)
    top = scale(unit(cross(along, side)), depth / 2)
    corners = [add(add(start, side), top), add(subtract(start, side), top),
               subtract(subtract(start, side), top), subtract(add(start, side), top)]  # fmt: skip
    return Sweep(corners, subtract(end, start))


def rolled(start, end, section, up=(0, 0, 1)):
    """Rolled steel bar. Section: (across, up) points, `across` on the right when looking along the bar."""
    along = unit(subtract(end, start))
    right = unit(cross(along, up))
    top = cross(right, along)
    outline = [add(start, add(scale(right, across), scale(top, height))) for across, height in section]
    return Sweep(outline, subtract(end, start))


def i_section(width, depth, flange=0.014, web=0.012):
    """Hung under the line that joins the two ends."""
    half, core = width / 2, web / 2
    return [(-half, 0), (half, 0), (half, -flange), (core, -flange), (core, flange - depth), (half, flange - depth),
            (half, -depth), (-half, -depth), (-half, flange - depth), (-core, flange - depth), (-core, -flange), (-half, -flange)]  # fmt: skip


def circle(centre, radius, along, sides, phase=0.0):
    first, second = across_and_up(along)
    turn = lambda step: 2 * math.pi * (step + phase) / sides
    return [add(centre, add(scale(first, radius * math.cos(turn(step))), scale(second, radius * math.sin(turn(step))))) for step in range(sides)]


def round_bar(start, end, radius, sides=6):
    direction = subtract(end, start)
    return Sweep(circle(start, radius, unit(direction), sides), direction, crease=80 if sides > 4 else CREASE)


def loft(rings, crease=CREASE):
    """Skin over rings of the same number of points, closed at both ends."""
    faces = [[rings[0][::-1]], [rings[-1]]]
    for lower, upper in zip(rings, rings[1:]):
        for index in range(len(lower)):
            after = (index + 1) % len(lower)
            faces.append([[lower[index], lower[after], upper[after], upper[index]]])
    return oriented(faces, crease)


def pipe(points, radius, sides=8):
    """Round bar along a line of points."""
    directions = [unit(subtract(b, a)) for a, b in zip(points, points[1:])]
    side, rings = across_and_up(directions[0])[0], []
    for index, point in enumerate(points):
        before, after = directions[max(index - 1, 0)], directions[min(index, len(directions) - 1)]
        along = unit(add(before, after))
        side = unit(subtract(side, scale(along, dot(side, along))))
        up = cross(along, side)
        rings.append([add(point, add(scale(side, radius * math.cos(angle)), scale(up, radius * math.sin(angle))))
                      for angle in (2 * math.pi * step / sides for step in range(sides))])  # fmt: skip
    return loft(rings, 80)


def moulding(path, profile, facing, closed=False):
    """Profile pushed along a line of points, with mitred corners.

    `facing` is the direction in which the moulding stands out, the same everywhere. Profile: outline of
    (sideways, outwards) points, `sideways` on the left of the path seen from outside.
    """
    facing = unit(facing)
    path = [tuple(float(value) for value in point) for point in path]
    rings, count = [], len(path)
    for index, point in enumerate(path):
        before = subtract(point, path[index - 1]) if index or closed else None
        after = subtract(path[(index + 1) % count], point) if index < count - 1 or closed else None
        sides = [cross(facing, unit(step)) for step in (before or after, after or before)]
        side = add(*sides)
        side = scale(side, 1 / max(0.4, 1 + dot(*sides)))
        rings.append([add(point, add(scale(side, sideways), scale(facing, outwards))) for sideways, outwards in profile])
    if not closed:
        return loft(rings)
    faces = []
    for index, lower in enumerate(rings):
        upper = rings[(index + 1) % count]
        for step in range(len(profile)):
            after = (step + 1) % len(profile)
            faces.append([[lower[step], lower[after], upper[after], upper[step]]])
    return oriented(faces)


def oriented(faces, crease=CREASE):
    """Closed solid from faces that agree with each other, turned outwards."""
    volume = 0
    for face in faces:
        for loop in face:
            volume += dot(loop[0], area_vector(loop)) / 3
    if volume < 0:
        faces = [[loop[::-1] for loop in face] for face in faces]
    return Solid(faces, crease)


def polyhedron(faces, crease=CREASE):
    """Closed solid from flat faces without holes, listed in any order."""
    key = lambda point: tuple(round(value, 5) for value in point)
    faces = [distinct(face) for face in faces]
    edges = {}
    for index, face in enumerate(faces):
        for first, second in zip(face, face[1:] + face[:1]):
            edges.setdefault(frozenset((key(first), key(second))), []).append((index, key(first)))
    turned, waiting = {0: False}, [0]
    while waiting:
        index = waiting.pop()
        for first, second in zip(faces[index], faces[index][1:] + faces[index][:1]):
            for other, start in edges[frozenset((key(first), key(second)))]:
                if other not in turned:
                    turned[other] = turned[index] ^ (start == key(first))
                    waiting.append(other)
    assert len(turned) == len(faces), "the faces of a polyhedron do not touch each other"
    return oriented([[face[::-1] if turned[index] else face] for index, face in enumerate(faces)], crease)


def upright(x, b, profile, sides=8, corner=0.0):
    """Turned shape around a vertical axis. Profile: (height, radius), from bottom to top.

    `corner` cuts the edges of a many-sided shape on this width, for a column that has flat sides.
    """
    angles = [2 * math.pi * (step + 0.5) / sides for step in range(sides)]

    def ring(height, radius):
        if not corner:
            return [(x + radius * math.cos(angle), b + radius * math.sin(angle), height) for angle in angles]
        share = corner / (2 * radius * math.sin(math.pi / sides))
        corners = [(x + radius * math.cos(angle), b + radius * math.sin(angle), height) for angle in angles]
        return [point for index, here in enumerate(corners)
                for point in (between(here, corners[index - 1], share), between(here, corners[(index + 1) % sides], share))]  # fmt: skip

    return loft([ring(*point) for point in profile], 30 if corner else 60 if sides > 5 else CREASE)


def turned(start, end, profile, sides=8):
    """Turned shape between two points. Profile: (share of the way, radius)."""
    along = unit(subtract(end, start))
    return loft([circle(between(start, end, share), radius, along, sides) for share, radius in profile], 60 if sides > 6 else 80)


def tile_row(start, end, radius, sides=8):
    """Ridge or hip of a tiled roof: tapered half-round tiles, each over the end of the one before."""
    count = max(1, round(math.dist(start, end) / 0.4))
    step = scale(subtract(end, start), 1 / count)
    return [turned(add(start, scale(step, index)), add(start, scale(step, index + 1.12)), [(0, radius * 0.82), (1, radius)], sides) for index in range(count)]


def tile_ends(x_range, foot, slope, axis_sign, reach=0.35, radius=0.08):
    """Cover tiles that show at the eaves, at the pitch of the tile texture. Foot: (b, h) of the eave."""
    pitch = 2 / 9
    solids = []
    for index in range(math.ceil(x_range[0] / pitch), math.floor(x_range[1] / pitch)):
        x = pitch * (index + 0.5)
        section = [(x + across, foot[0], foot[1] + height) for across, height in arc((0, 0), radius, 0, 180, 4)]
        solids.append(swept(section, (0, -axis_sign * reach, reach * slope)))
    return solids


def rivet(point, facing, radius=0.013, sides=5):
    """Round head, open underneath: five triangles, which smooth shading rounds off."""
    top = add(point, scale(facing, radius * 0.75))
    foot = circle(point, radius, facing, sides)
    faces = [[[foot[index], foot[(index + 1) % sides], top]] for index in range(sides)]
    return Solid(faces, 180)


def rivets(start, end, facing, spacing=0.12, radius=0.013):
    count = max(1, round(math.dist(start, end) / spacing))
    return [rivet(between(start, end, (index + 0.5) / count), facing, radius) for index in range(count)]


def dome(centre, facing, radius, depth, sides=16, rings=3, crease=80):
    """Part of a ball in front of a plane, closed at the back."""
    levels = [math.pi / 2 * step / rings for step in range(rings)] + [math.pi / 2 * 0.96]
    return loft([circle(add(centre, scale(facing, depth * math.sin(angle))), radius * math.cos(angle), facing, sides) for angle in levels], crease)


def arc(centre, radius, start_degrees, end_degrees, steps):
    angles = [math.radians(start_degrees + (end_degrees - start_degrees) * step / steps) for step in range(steps + 1)]
    return [(centre[0] + radius * math.cos(angle), centre[1] + radius * math.sin(angle)) for angle in angles]


def arched(centre, half_width, sill, crown, steps):
    """Outline of a round-headed opening."""
    head = arc((centre, crown - half_width), half_width, 0, 180, steps)
    return [(centre - half_width, sill), (centre + half_width, sill), *head]


def slot(centre, half_width, low, high, steps=4):
    """Outline of an upright slot with round ends."""
    return arc((centre, high - half_width), half_width, 0, 180, steps) + arc((centre, low + half_width), half_width, 180, 360, steps)


def arch_ring(centre, half_width, sill, crown, thickness, steps):
    """Outline of the stone frame around a round-headed opening."""
    inner = arched(centre, half_width, sill, crown, steps)[1:]
    outer = arched(centre, half_width + thickness, sill, crown + thickness, steps)[1:]
    return [*inner, (centre - half_width, sill), (centre - half_width - thickness, sill), *reversed(outer)]


def wall_moulding(axis, face, outwards, path, profile):
    """Moulding on a wall. Path: (across, height) points, counter-clockwise when `across` grows to the right."""
    path = [(across, face, height) if axis == "b" else (face, across, height) for across, height in path]
    if (axis == "b") == (outwards < 0):
        path.reverse()
    return moulding(path, profile, (0, outwards, 0) if axis == "b" else (outwards, 0, 0))


def arch_moulding(axis, face, outwards, opening, profile, steps):
    """Moulding around a round-headed opening. Opening: centre, half width, sill, crown. Profile: see `moulding`,
    `sideways` away from the opening."""
    centre, half_width, sill, crown = opening
    path = [(centre + half_width, sill), *arc((centre, crown - half_width), half_width, 0, 180, steps), (centre - half_width, sill)]
    return wall_moulding(axis, face, outwards, path, profile)


def lattice_post(start, end, width, depth, panels, member=0.09):
    """Two channels joined by zigzag lacing on both faces. `width` is along b, or along x when negative."""
    axis = (0, 1, 0) if width > 0 else (1, 0, 0)
    across = scale(axis, abs(width) / 2)
    solids = [beam(add(start, side), add(end, side), member, depth, axis) for side in (across, scale(across, -1))]
    facing = scale(unit(cross(axis, unit(subtract(end, start)))), depth / 2)
    for face in (facing, scale(facing, -1)):
        for panel in range(panels):
            here, there = (across, scale(across, -1)) if panel % 2 else (scale(across, -1), across)
            low = add(add(between(start, end, panel / panels), here), face)
            high = add(add(between(start, end, (panel + 1) / panels), there), face)
            solids.append(beam(low, high, member * 0.8, member * 0.35, axis))
    return solids


def railing(points, height=1.05, spacing=1.6, rails=(1.0, 0.55), radius=0.022, sides=4):
    """Posts and horizontal rails along a line of points on the walking surface."""
    solids = []
    for start, end in zip(points, points[1:]):
        for share in rails:
            lift = (0, 0, height * share)
            solids.append(round_bar(add(start, lift), add(end, lift), radius, sides))
        if spacing:
            count = max(1, round(math.dist(start, end) / spacing))
            for index in range(count + 1):
                foot = between(start, end, index / count)
                solids.append(round_bar(foot, add(foot, (0, 0, height)), radius, sides))
    return solids


class Structure:
    """Solids of one node, sorted by material."""

    def __init__(self, label, level=0):
        self.label, self.level = label, level
        self.solids, self.children, self.origin = {}, (), (0, 0, 0)

    def add(self, material_name, *solids, smooth=False, plain=False):
        """`plain` keeps the sharp edges, for shapes whose outline is already rounded."""
        if smooth:
            for solid in solids:
                solid.crease = 80
        elif self.level == 0 and not plain and material_name in ARRISES:
            solids = [solid.beveled(ARRISES[material_name]) for solid in solids]
        self.solids.setdefault(material_name, []).extend(solids)

    def assembly(self, *children, origin=(0, 0, 0)):
        self.children, self.origin = children, origin
        return self

    def extent(self, axis):
        values = [point["xbh".index(axis)] for solids in self.solids.values() for solid in solids for point in solid.points()]
        return min(values), max(values)
