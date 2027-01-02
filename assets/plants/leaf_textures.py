"""The texture of each species: a strip of bark on the left, and pieces of branch in cells.

Leaves are modelled one by one, then rendered flat. Nothing comes from a photo: colours were
chosen by eye, from the references.
"""

from pathlib import Path

import bpy
import numpy as np

from plant_geometry import UP, normalized
from rendering import add_mesh_object, create_flat_material, render_flat, reset_scene, save_png

SIDE = 1024
BARK_WIDTH = 256
# Pixels on each side of the bark that repeat those of the other side.
BARK_MARGIN = 32
MARGIN = 0.02


def linear(red, green, blue):
    """From the usual 0 to 255 values."""
    encoded = np.array([red, green, blue]) / 255
    return np.where(encoded <= 0.04045, encoded / 12.92, ((encoded + 0.055) / 1.055) ** 2.4)


class Twig:
    """Coloured triangles in a cell, x to the right, y along the branch and z towards the viewer."""

    def __init__(self, random):
        self.random = random
        self.positions, self.colors, self.triangles = [], [], []
        self.vertex_count = 0

    def add(self, positions, colors, triangles):
        self.positions.append(np.asarray(positions, float))
        self.colors.append(np.broadcast_to(np.asarray(colors, float), (len(positions), 3)))
        self.triangles.append(np.asarray(triangles, int) + self.vertex_count)
        self.vertex_count += len(positions)

    def vary(self, color, amount=0.18):
        """Another leaf of the same plant: lighter or darker, and more or less yellow."""
        shade = np.exp(self.random.normal(0, amount))
        warmth = self.random.normal(0, amount * 0.35)
        return np.clip(np.asarray(color) * shade * [1 + warmth, 1, 1 - warmth], 0, 0.9)

    def ribbon(self, points, widths, color, tip_color=None, crease=0.12):
        points = np.asarray(points, float)
        widths = np.asarray(widths, float)
        sides = np.cross(normalized(np.gradient(points, axis=0)), UP)
        offsets = normalized(sides) * widths[:, None] / 2
        progress = np.linspace(0, 1, len(points))[:, None]
        colors = np.asarray(color) * (1 - progress) + np.asarray(color if tip_color is None else tip_color) * progress
        positions = np.concatenate([points - offsets, points + [0, 0, widths.max() * 0.15], points + offsets])
        shades = np.concatenate([colors * (1 - crease), colors * (1 + crease), colors])
        count = len(points)
        first = np.arange(count - 1)
        triangles = []
        for left, right in ((0, count), (count, 2 * count)):
            triangles.append(np.stack([first + left, first + right, first + right + 1], 1))
            triangles.append(np.stack([first + left, first + right + 1, first + left + 1], 1))
        self.add(positions, shades, np.concatenate(triangles))

    def leaf(self, base, direction, length, width, color, bend=0.15, shape=0.75, points=7):
        """A simple blade, widest in its middle."""
        progress = np.linspace(0, 1, points)
        direction = normalized(direction)
        side = np.cross(direction, UP)
        curve = bend * self.random.normal() * length * progress**2
        middle = np.asarray(base) + np.outer(progress * length, direction) + np.outer(curve, side)
        widths = width * np.sin(np.pi * np.clip(progress * 0.94 + 0.03, 0, 1)) ** shape
        self.ribbon(middle, widths, color)

    def lobed_leaf(self, base, angle, size, color, lobes, depth, teeth):
        """A palmate leaf, such as those of the plane tree and of the vine. `angle` is from y."""
        turns = np.linspace(-0.86 * np.pi, 0.86 * np.pi, 61)
        spacing = 0.86 * np.pi * 2 / lobes
        outline = 1 - depth * (0.5 - 0.5 * np.cos(2 * np.pi * (turns + spacing / 2 + 0.86 * np.pi) / spacing + np.pi))
        outline *= 1 - 0.38 * (np.abs(turns) / np.pi) ** 1.5
        outline += teeth * (np.arange(61) % 2 - 0.5)
        tilt = self.random.uniform(0.55, 1.0)
        local = np.stack([np.sin(turns) * outline * tilt, np.cos(turns) * outline], 1) * size * 0.62
        local[:, 1] += size * 0.1
        cosine, sine = np.cos(angle), np.sin(angle)
        rotated = local @ np.array([[cosine, -sine], [sine, cosine]])
        lift = self.random.normal(0, 0.12) * local[:, 0]
        rim = np.column_stack([rotated, lift]) + base
        color = self.vary(color)
        # Lighter along the veins, which go to the ends of the lobes.
        veins = 0.5 + 0.5 * np.cos(2 * np.pi * (turns + 0.86 * np.pi) / spacing + np.pi)
        inner = rim * 0.55 + np.asarray(base) * 0.45
        positions = np.concatenate([[base], inner, rim])
        shades = np.concatenate([[color * 1.5], color * (0.9 + 0.35 * veins[:, None]), color * (0.92 + 0.08 * veins[:, None])])
        index = np.arange(60)
        self.add(
            positions,
            shades,
            np.concatenate(
                [
                    np.stack([np.zeros(60, int), index + 1, index + 2], 1),
                    np.stack([index + 1, index + 62, index + 63], 1),
                    np.stack([index + 1, index + 63, index + 2], 1),
                ]
            ),
        )

    def stem(self, start, end, width, color, wave=0.04, points=9):
        start, end = np.asarray(start, float), np.asarray(end, float)
        progress = np.linspace(0, 1, points)
        line = start + np.outer(progress, end - start)
        side = np.cross(normalized(end - start), UP)
        length = np.linalg.norm(end - start)
        line += np.outer(np.sin(progress * np.pi) * self.random.normal(0, wave) * length, side)
        self.ribbon(line, np.linspace(width, width * 0.4, points), color)
        return line


def rotated(angle):
    """A direction in the cell, from y, clockwise."""
    return np.array([np.sin(angle), np.cos(angle), 0.0])


def pine(needle_length, color, wood, tufts, needles, stiffness):
    def draw(twig, width, height):
        random = twig.random
        main = twig.stem([0, 0, 0], [random.normal(0, 0.05) * width, height * 0.72, 0], 0.012, wood)
        ends = [(main[-1], random.normal(0, 0.15))]
        for index in range(tufts):
            origin = main[2 + int(index / tufts * 6)]
            side = 1 if index % 2 else -1
            angle = side * random.uniform(0.45, 0.95)
            length = random.uniform(0.16, 0.34) * height
            line = twig.stem(origin, origin + rotated(angle) * length, 0.006, wood)
            ends.append((line[-1], angle))
            ends.append((line[-4], angle + side * 0.3))
        for end, angle in ends:
            tuft_color = twig.vary(color, 0.12)
            for _ in range(needles):
                along = random.uniform(0, 1)
                base = end - rotated(angle) * along * needle_length * 0.9 + [0, 0, random.uniform(0, 0.03)]
                opening = random.normal(0, 1.05 - 0.55 * stiffness) * (0.55 + along)
                length = needle_length * random.uniform(0.7, 1.05)
                direction = rotated(angle + opening) * [1, 1, 0] + [0, 0, random.uniform(-0.1, 0.4)]
                middle = base + direction * length * 0.5
                side = np.cross(direction, UP) * random.normal(0, 0.05) * length
                line = [base, middle + side, base + direction * length]
                shade = twig.vary(tuft_color, 0.16)
                twig.ribbon(line, [0.0017, 0.0019, 0.0008], shade, shade * 1.15)

    return draw


def cypress(color, wood):
    def draw(twig, width, height):
        random = twig.random

        def spray(origin, angle, length, thickness, depth):
            line = twig.stem(origin, origin + rotated(angle) * length, thickness, wood if depth == 0 else twig.vary(color, 0.14), 0.05)
            if depth == 3:
                return
            count = int((13, 9, 7)[depth])
            for index in range(count):
                progress = (index + 0.5) / count
                side = 1 if index % 2 else -1
                start = line[min(int(progress * 8), 8)] + [0, 0, random.uniform(-0.004, 0.012)]
                child = length * (0.52, 0.42, 0.42)[depth] * (1.1 - 0.75 * progress) * random.uniform(0.8, 1.2)
                spray(start, angle + side * random.uniform(0.35, 0.75), child, max(thickness * 0.55, 0.0024), depth + 1)

        spray(np.array([0.0, 0, 0]), random.normal(0, 0.05), height * 0.93, 0.006, 0)

    return draw


def lobed(size, color, wood, leaves, lobes, depth, teeth):
    def draw(twig, width, height):
        random = twig.random
        main = twig.stem([0, 0, 0], [random.normal(0, 0.08) * width, height * 0.74, 0], 0.009, wood)
        order = random.permutation(leaves)
        for layer, index in enumerate(order):
            progress = (index + 0.6) / leaves
            origin = main[min(int(progress * 9), 8)]
            side = 1 if index % 2 else -1
            angle = side * random.uniform(0.5, 1.35) * (1.15 - 0.6 * progress)
            leaf_size = size * random.uniform(0.7, 1.15) * (1.1 - 0.35 * progress)
            stalk = twig.stem(origin, origin + rotated(angle) * leaf_size * random.uniform(0.35, 0.75), 0.003, np.asarray(color) * 1.3)
            end = stalk[-1] + [0, 0, 0.004 * layer + 0.01]
            twig.lobed_leaf(end, angle + random.normal(0, 0.45), leaf_size, color, lobes, depth, teeth)

    return draw


def small_leaves(length, width, colors, wood, shoots, pairs, spread=0.9, spines=0.0):
    """Olive, kermes oak and mastic: pairs of leaves along thin shoots. `colors` has weights."""

    def draw(twig, cell_width, height):
        random = twig.random
        shades = [color for color, _ in colors]
        weights = np.array([weight for _, weight in colors], float)
        weights /= weights.sum()
        main = twig.stem([0, 0, 0], [random.normal(0, 0.1) * cell_width, height * 0.88, 0], 0.005, wood)
        lines = [(main, 0.0)]
        for index in range(shoots):
            side = 1 if index % 2 else -1
            angle = side * random.uniform(0.4, 0.85)
            origin = main[int(1 + index / shoots * 6)]
            line = twig.stem(origin, origin + rotated(angle) * height * random.uniform(0.28, 0.46), 0.003, wood)
            lines.append((line, angle))
        for line, angle in lines:
            for pair in range(pairs):
                start = line[0] + (line[-1] - line[0]) * (pair + 0.7) / pairs
                nearest = line[min(int((pair + 0.7) / pairs * 8.99), 8)]
                start = (start + nearest) / 2
                for side in (-1, 1):
                    color = twig.vary(shades[random.choice(len(shades), p=weights)], 0.16)
                    leaf_angle = angle + side * random.uniform(0.5, 1.1) * spread
                    size = length * random.uniform(0.65, 1.15)
                    base = start + [0, 0, random.uniform(0, 0.012)]
                    direction = rotated(leaf_angle) + [0, 0, random.uniform(-0.3, 0.5)]
                    if spines:
                        progress = np.linspace(0, 1, 13)
                        widths = width / length * size * np.sin(np.pi * np.clip(progress * 0.9 + 0.07, 0, 1)) ** 0.6
                        widths *= 1 + spines * np.where(np.arange(13) % 2, 1, -1)
                        twig.ribbon(base + np.outer(progress * size, normalized(direction)), widths, color)
                    else:
                        twig.leaf(base, direction, size, width / length * size, color)
            twig.leaf(line[-1], rotated(angle), length, width, twig.vary(shades[0]))

    return draw


def tamarisk(color, wood):
    def draw(twig, width, height):
        random = twig.random
        main = twig.stem([0, 0, 0], [random.normal(0, 0.12) * width, height * 0.8, 0], 0.005, wood, 0.08)
        for index in range(26):
            side = 1 if index % 2 else -1
            origin = main[min(int(index / 26 * 9), 8)]
            angle = side * random.uniform(0.25, 0.8)
            shade = twig.vary(color, 0.15)
            line = twig.stem(origin, origin + rotated(angle) * height * random.uniform(0.18, 0.36), 0.0028, shade * 0.9, 0.1)
            for step in range(22):
                start = line[min(int(step / 22 * 9), 8)] + rotated(angle) * random.uniform(0, 0.02)
                turn = random.choice([-1, 1]) * random.uniform(0.25, 0.7)
                tip = start + rotated(angle + turn) * random.uniform(0.02, 0.06) + [0, 0, random.uniform(0, 0.01)]
                twig.ribbon([start, tip], [0.0026, 0.0014], twig.vary(shade, 0.12))

    return draw


def reed(leaf_color, dry_color, plume_color):
    def draw(twig, width, height):
        random = twig.random
        for stem_index in range(4):
            foot = (stem_index - 1.5) * width * 0.16 + random.normal(0, 0.01)
            top = height * random.uniform(0.78, 0.93)
            is_dry = random.uniform() < 0.3
            color = twig.vary(dry_color if is_dry else leaf_color, 0.12)
            head = [foot + random.normal(0, 0.12) * width, top, 0]
            line = twig.stem([foot, 0, 0], head, 0.009, (np.asarray(dry_color) + color) / 2, 0.02, 17)
            for index in range(9):
                progress = 0.18 + index / 9 * 0.72
                start = line[int(progress * 16)] + [0, 0, random.uniform(0, 0.03)]
                side = 1 if (index + stem_index) % 2 else -1
                length = height * random.uniform(0.13, 0.2)
                turn = np.linspace(0.25, random.uniform(0.9, 1.7), 8) * side
                steps = np.array([rotated(angle) for angle in turn]) * length / 8
                blade = start + np.concatenate([[np.zeros(3)], np.cumsum(steps, axis=0)])
                widths = 0.022 * np.sin(np.pi * np.linspace(0.12, 0.98, 9)) ** 0.7
                shade = twig.vary(dry_color if progress < 0.35 else color, 0.15)
                twig.ribbon(blade, widths, shade, shade * 1.1)
            plume = twig.vary(plume_color, 0.1)
            for _ in range(130):
                along = random.uniform(0, 1)
                start = np.array(head) + [random.normal(0, 0.006), along * height * 0.07 - 0.02, random.uniform(0, 0.02)]
                angle = random.normal(0.35, 0.35) * random.choice([-1, 1], p=[0.35, 0.65])
                tip = start + rotated(angle) * random.uniform(0.03, 0.09) * (1.2 - along * 0.8)
                twig.ribbon([start, (start + tip) / 2, tip], [0.003, 0.006, 0.002], twig.vary(plume, 0.15))

    return draw


def glasswort(green, red, wood):
    def draw(twig, width, height):
        random = twig.random
        main = twig.stem([0, 0, 0], [random.normal(0, 0.1) * width, height * 0.6, 0], 0.006, wood)
        for index in range(22):
            origin = main[min(int(index / 22 * 9), 8)] + [random.normal(0, 0.02) * width, 0, 0]
            angle = random.normal(0, 0.55)
            length = height * random.uniform(0.2, 0.42)
            reddish = np.clip(random.beta(1.2, 2.2), 0, 1)
            color = twig.vary(np.asarray(green) * (1 - reddish) + np.asarray(red) * reddish, 0.12)
            # Swollen joints, one above the other, bending upwards.
            joints = 9
            turns = angle * np.linspace(1, 0.3, joints)
            steps = np.array([rotated(turn) for turn in turns]) * length / joints
            points = origin + np.concatenate([[np.zeros(3)], np.cumsum(steps, axis=0)])
            for joint in range(joints):
                start, end = points[joint], points[joint + 1]
                line = start + np.outer(np.linspace(0, 1.05, 5), end - start) + [0, 0, 0.002 * index]
                size = 0.0062 * (1.1 - 0.35 * joint / joints)
                twig.ribbon(line, size * np.array([0.6, 1.0, 1.15, 1.05, 0.6]), color, np.asarray(color) * 1.2, 0.2)

    return draw


def periodic_noise(shape, cells, random):
    """Smooth noise from -1 to 1 that repeats on both axes. `cells` is a number of rows and columns."""
    rows, columns = cells
    grid = random.uniform(-1, 1, (rows, columns))
    row = np.arange(shape[0]) / shape[0] * rows
    column = np.arange(shape[1]) / shape[1] * columns
    top, left = row.astype(int), column.astype(int)
    down = (row - top)[:, None]
    right = (column - left)[None]
    down, right = down * down * (3 - 2 * down), right * right * (3 - 2 * right)
    corner = lambda r, c: grid[np.ix_((top + r) % rows, (left + c) % columns)]
    return (corner(0, 0) * (1 - right) + corner(0, 1) * right) * (1 - down) + (
        corner(1, 0) * (1 - right) + corner(1, 1) * right
    ) * down


def plates(shape, cells, random):
    """Distance to the edges of the plates of a cracked bark, 0 in the cracks, and a value per plate."""
    rows, columns = cells
    points = np.stack(np.meshgrid(np.arange(rows), np.arange(columns), indexing="ij"), -1).reshape(-1, 2)
    points = points + 0.5 + random.uniform(-0.45, 0.45, points.shape)
    values = random.uniform(0, 1, len(points))
    row = np.arange(shape[0]) / shape[0] * rows
    column = np.arange(shape[1]) / shape[1] * columns
    column_grid = column[None] + periodic_noise(shape, (rows * 2, columns * 2), random) * 0.25
    first = np.full(shape, np.inf)
    second = np.full(shape, np.inf)
    owner = np.zeros(shape, int)
    for index, (point_row, point_column) in enumerate(points):
        offset_row = np.abs(row - point_row)
        offset_row = np.minimum(offset_row, rows - offset_row)
        offset_column = np.abs(column_grid - point_column)
        offset_column = np.minimum(offset_column, columns - offset_column)
        distance = np.sqrt(offset_row[:, None] ** 2 + offset_column**2)
        is_first = distance < first
        second = np.where(is_first, first, np.minimum(second, distance))
        owner[is_first] = index
        first = np.minimum(first, distance)
    return np.clip((second - first) * 3.2, 0, 1), values[owner]


def bark_image(description, random):
    """Linear colours of the strip, which covers 0.9 m by 2 m."""
    shape = (SIDE, BARK_WIDTH - 2 * BARK_MARGIN)
    colors = [linear(*color) for color in description["colors"]]
    grain = sum(periodic_noise(shape, (8 * 2**k, 16 * 2**k), random) / 1.5**k for k in range(4)) / 2.4
    if description["kind"] == "patches":
        # Flakes that fell one after the other, each one showing a younger and paler bark with a ragged edge.
        ragged = 0.35 * periodic_noise(shape, (90, 46), random) + 0.2 * periodic_noise(shape, (210, 110), random)
        image = np.broadcast_to(colors[1], (*shape, 3)).copy()
        for cells, limit, color, strength in [
            ((26, 9), 0.15, colors[0], 0.55),
            ((20, 7), 0.35, colors[0], 1.0),
            ((34, 12), 0.5, colors[2], 0.75),
            ((60, 22), 0.55, (colors[0] + colors[1]) / 2, 0.8),
            ((70, 26), 0.62, colors[2], 0.6),
        ]:
            height = periodic_noise(shape, cells, random) + 0.5 * periodic_noise(shape, tuple(2 * c for c in cells), random)
            above = height + ragged - limit
            tone = color * (1 + 0.12 * periodic_noise(shape, (40, 20), random)[..., None])
            image += (tone - image) * (strength * np.clip(above * 9, 0, 1))[..., None]
            # The thickness of what is left around.
            image *= 1 - 0.3 * np.exp(-((above / 0.05) ** 2))[..., None]
        return image * (1 + 0.16 * grain[..., None])
    if description["kind"] == "plates":
        edge, value = plates(shape, description["cells"], random)
        fine_edge, _ = plates(shape, [2 * count for count in description["cells"]], random)
        relief = np.clip(edge * 1.6, 0, 1) * (0.75 + 0.25 * np.clip(fine_edge * 2, 0, 1))
        plate = colors[0] + (colors[1] - colors[0]) * value[..., None]
        image = colors[2] + (plate - colors[2]) * relief[..., None]
        return image * (1 + 0.3 * grain[..., None])
    # Long vertical fibres.
    fibres = periodic_noise(shape, (6, 40), random) + 0.7 * periodic_noise(shape, (10, 90), random)
    share = np.clip(0.5 + 0.45 * fibres, 0, 1)[..., None]
    crack = np.clip(periodic_noise(shape, (5, 26), random) * 3 - 1.2, 0, 1)[..., None]
    image = colors[0] * (1 - share) + colors[1] * share
    return (image * (1 - crack) + colors[2] * crack) * (1 + 0.2 * grain[..., None])


def cell_corners(columns, rows):
    """Left, top, right and bottom of each cell, as texture coordinates from the top left corner."""
    first = BARK_WIDTH / SIDE
    width, height = (1 - first) / columns, 1 / rows
    inset = 2 / SIDE
    return [
        (first + column * width + inset, row * height + inset, first + (column + 1) * width - inset, (row + 1) * height - inset)
        for row in range(rows)
        for column in range(columns)
    ]


def fill_transparent(colors, alpha):
    """Extends the colours of the leaves around them, so that smaller levels do not mix the background."""
    if colors.shape[0] == 1:
        return colors
    weights = alpha[..., None]
    pairs = lambda image: image.reshape(image.shape[0] // 2, 2, image.shape[1] // 2, 2, -1)
    total = pairs(weights).sum(axis=(1, 3))
    smaller = pairs(colors * weights).sum(axis=(1, 3)) / np.maximum(total, 1e-6)
    smaller = fill_transparent(smaller, np.clip(total[..., 0] * 4, 0, 1))
    spread = np.repeat(np.repeat(smaller, 2, axis=0), 2, axis=1)
    known = np.clip(weights * 4, 0, 1)
    return colors * known + spread * (1 - known)


def build_texture(path: Path, options, random):
    """`options` holds `cells` (columns, rows), `cell_height` in metres, `draw` and `bark`."""
    columns, rows = options["cells"]
    cell_width_pixels, cell_height_pixels = (SIDE - BARK_WIDTH) // columns, SIDE // rows
    cell_height = options["cell_height"]
    cell_width = cell_height * cell_width_pixels / cell_height_pixels
    reset_scene()
    material = create_flat_material(shades_with_occlusion=0.12 * cell_height)
    for index in range(columns * rows):
        twig = Twig(random)
        usable = 1 - 2 * MARGIN
        options["draw"](twig, cell_width * usable, cell_height * usable)
        positions = np.concatenate(twig.positions)
        # Everything stays in its cell: the few leaves that go out are pushed back in.
        positions[:, 0] = np.clip(positions[:, 0], -cell_width * usable / 2, cell_width * usable / 2)
        positions[:, 1] = np.clip(positions[:, 1], 0, cell_height * usable) + cell_height * MARGIN
        column, row = index % columns, index // columns
        positions[:, 0] += (column + 0.5) * cell_width
        positions[:, 1] += (rows - 1 - row) * cell_height
        add_mesh_object(
            f"twig_{index}", positions, np.concatenate(twig.triangles), material, {"flat_color": np.concatenate(twig.colors)}
        )
    size = (cell_width * columns, cell_height * rows)
    rendered = render_flat((size[0] / 2, size[1] / 2), size, (cell_width_pixels * columns, SIDE), samples=48)
    alpha = rendered[..., 3]
    colors = rendered[..., :3] / np.maximum(alpha[..., None], 1e-4)
    texture = np.ones((SIDE, SIDE, 4))
    strip = np.clip(bark_image(options["bark"], random), 0, 1)
    texture[:, :BARK_WIDTH, :3] = np.take(strip, np.arange(BARK_WIDTH) - BARK_MARGIN, axis=1, mode="wrap")
    texture[:, BARK_WIDTH:, 3] = alpha
    leaves = np.zeros((SIDE, SIDE, 3))
    leaf_alpha = np.zeros((SIDE, SIDE))
    leaves[:, BARK_WIDTH:], leaf_alpha[:, BARK_WIDTH:] = colors, alpha
    texture[:, BARK_WIDTH:, :3] = fill_transparent(leaves, leaf_alpha)[:, BARK_WIDTH:]
    save_png(path, texture)
    bpy.data.meshes.remove(bpy.data.meshes[0])
