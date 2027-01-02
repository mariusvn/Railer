"""Skeletons, bark tubes and leaf cards. Everything is in metres, with Z up."""

from dataclasses import dataclass, field

import numpy as np

BARK_TILE_METRES = 2.0
# Of the texture. The bark goes on for 32 pixels on each side, for its smaller levels to stay clear of the
# leaves. Must match `BARK_MARGIN` in leaf_textures.py.
BARK_LEFT, BARK_RIGHT = 32 / 1024, 224 / 1024
UP = np.array([0.0, 0.0, 1.0])


def normalized(vectors):
    vectors = np.asarray(vectors, float)
    return vectors / np.maximum(np.linalg.norm(vectors, axis=-1, keepdims=True), 1e-9)


@dataclass
class Mesh:
    """Lists of arrays, joined at the end.

    `wind` holds the share of the sway of the branch, the share of the flutter of the leaf, and the
    phase of the branch, from 0 to 1. `occlusion` multiplies the colour.
    """

    positions: list = field(default_factory=list)
    normals: list = field(default_factory=list)
    texture_coordinates: list = field(default_factory=list)
    occlusion: list = field(default_factory=list)
    wind: list = field(default_factory=list)
    triangles: list = field(default_factory=list)
    vertex_count: int = 0

    def add(self, positions, normals, texture_coordinates, occlusion, wind, triangles):
        self.positions.append(np.asarray(positions, float))
        self.normals.append(np.asarray(normals, float))
        self.texture_coordinates.append(np.asarray(texture_coordinates, float))
        self.occlusion.append(np.asarray(occlusion, float))
        self.wind.append(np.asarray(wind, float))
        self.triangles.append(np.asarray(triangles, int) + self.vertex_count)
        self.vertex_count += len(positions)

    def joined(self):
        return Mesh(
            np.concatenate(self.positions),
            normalized(np.concatenate(self.normals)),
            np.concatenate(self.texture_coordinates),
            np.concatenate(self.occlusion),
            np.concatenate(self.wind),
            np.concatenate(self.triangles),
            self.vertex_count,
        )


@dataclass
class Skeleton:
    """A tree of points. A parent always comes before its children."""

    points: np.ndarray
    parents: np.ndarray
    radii: np.ndarray = None

    def directions(self):
        directions = self.points - self.points[np.maximum(self.parents, 0)]
        directions[self.parents < 0] = UP
        return normalized(directions)

    def steps_to_tip(self):
        steps = np.zeros(len(self.points), int)
        for index in range(len(self.points) - 1, 0, -1):
            parent = self.parents[index]
            if parent >= 0:
                steps[parent] = max(steps[parent], steps[index] + 1)
        return steps

    def compute_radii(self, tip_radius, base_radius, exponent=2.3):
        """The section of a branch is that of all the branches it carries (Leonardo's rule)."""
        loads = np.zeros(len(self.points))
        for index in range(len(self.points) - 1, -1, -1):
            loads[index] = max(loads[index], tip_radius**exponent)
            if self.parents[index] >= 0:
                loads[self.parents[index]] += loads[index]
        radii = loads ** (1 / exponent)
        largest = radii.max()
        # Keeps the tips, and brings the trunk to its wanted size.
        share = np.log(radii / tip_radius) / max(np.log(largest / tip_radius), 1e-9)
        self.radii = tip_radius * (base_radius / tip_radius) ** share


def wavy_line(start, end, wave, step, random):
    """A trunk: goes from one point to another with slow bends."""
    start, end = np.asarray(start, float), np.asarray(end, float)
    count = max(int(np.linalg.norm(end - start) / step), 2)
    progress = np.linspace(0, 1, count + 1)
    offset = np.zeros((count + 1, 3))
    for frequency in (1, 2, 3):
        amplitude = random.normal(0, wave / frequency, 2)
        phase = random.uniform(0, 2 * np.pi, 2)
        curve = np.sin(np.outer(progress, [np.pi * frequency] * 2) + phase) - np.sin(phase)
        offset[:, :2] += curve * amplitude
    return start + np.outer(progress, end - start) + offset


def grow(stems, attractors, step, influence, kill, random, upward=0.0, wander=0.15, most_points=6000):
    """Space colonisation (Runions et al., 2007): branches grow towards the free space of the crown."""
    points, parents = [], []
    for stem in stems:
        first = len(points)
        points.extend(stem)
        parents.extend([-1] + list(range(first, first + len(stem) - 1)))
    points = np.array(points, float)
    parents = np.array(parents, int)
    child_counts = np.bincount(parents[parents >= 0], minlength=len(points))

    def nearest(targets, candidates, offset):
        best = np.full(len(targets), np.inf)
        index = np.zeros(len(targets), int)
        for first in range(0, len(candidates), 512):
            distances = np.linalg.norm(targets[:, None] - candidates[None, first : first + 512], axis=2)
            chunk_best = distances.min(axis=1)
            is_better = chunk_best < best
            best[is_better] = chunk_best[is_better]
            index[is_better] = distances.argmin(axis=1)[is_better] + first + offset
        return best, index

    distances, closest = nearest(attractors, points, 0)
    for _ in range(400):
        is_active = distances < influence
        if not is_active.any() or len(points) > most_points:
            break
        pulls = np.zeros_like(points)
        np.add.at(pulls, closest[is_active], normalized(attractors[is_active] - points[closest[is_active]]))
        growing = np.unique(closest[is_active])
        growing = growing[child_counts[growing] < 3]
        if not len(growing):
            break
        directions = normalized(pulls[growing]) + random.normal(0, wander, (len(growing), 3)) + UP * upward
        new_points = points[growing] + normalized(directions) * step
        gaps, _ = nearest(new_points, points, 0)
        is_new = gaps > step * 0.35
        if not is_new.any():
            break
        new_points, growing = new_points[is_new], growing[is_new]
        offset = len(points)
        points = np.concatenate([points, new_points])
        parents = np.concatenate([parents, growing])
        child_counts = np.concatenate([child_counts, np.zeros(len(growing), int)])
        np.add.at(child_counts, growing, 1)
        new_distances, new_closest = nearest(attractors, new_points, offset)
        is_nearer = new_distances < distances
        distances[is_nearer] = new_distances[is_nearer]
        closest[is_nearer] = new_closest[is_nearer]
        is_free = distances > kill
        attractors, distances, closest = attractors[is_free], distances[is_free], closest[is_free]
        if not len(attractors):
            break
    return Skeleton(points, parents)


def sample_crown(profile, count, random, shell=0.5, lumps=0.25, lump_size=1.5, thickness=0.3):
    """Points in a crown given as (height, radius) pairs. `shell` is how empty it is inside, below a
    `thickness` given as a share of its size."""
    profile = np.array(profile, float)
    low, high = profile[0, 0], profile[-1, 0]
    largest = profile[:, 1].max()
    phases = random.uniform(0, 2 * np.pi, (3, 3))
    waves = random.normal(0, 1, (3, 3)) / lump_size
    kept = []
    while sum(map(len, kept)) < count:
        heights = random.uniform(low, high, count * 4)
        angles = random.uniform(0, 2 * np.pi, count * 4)
        radii = np.interp(heights, profile[:, 0], profile[:, 1])
        distances = np.sqrt(random.uniform(0, 1, count * 4)) * largest
        distances = np.where(distances < radii, distances, np.nan)
        points = np.stack([np.cos(angles) * distances, np.sin(angles) * distances, heights], 1)
        points = points[~np.isnan(points).any(axis=1)]
        radii = np.interp(points[:, 2], profile[:, 0], profile[:, 1])
        noise = sum(np.sin(points @ wave + phase[0]) for wave, phase in zip(waves, phases)) / 3
        depth = np.linalg.norm(points[:, :2], axis=1) / np.maximum(radii, 1e-6)
        # A point is inside when it stays in the crown after being pushed away from the foot of it.
        pushed = (points - [0, 0, low]) / (1 - thickness) + [0, 0, low]
        pushed_radii = np.interp(pushed[:, 2], profile[:, 0], profile[:, 1], right=0)
        is_inside = np.linalg.norm(pushed[:, :2], axis=1) < pushed_radii
        keep = (random.uniform(0, 1, len(points)) > shell * is_inside) & (depth < 1 - lumps * (0.5 + 0.5 * noise))
        kept.append(points[keep])
    return np.concatenate(kept)[:count]


def branch_chains(skeleton):
    """Splits the skeleton into lines, each one following the thickest branch at every fork."""
    children = [[] for _ in skeleton.points]
    for index, parent in enumerate(skeleton.parents):
        if parent >= 0:
            children[parent].append(index)
    waiting = [(None, index) for index, parent in enumerate(skeleton.parents) if parent < 0]
    chains = []
    while waiting:
        origin, index = waiting.pop()
        chain = [] if origin is None else [origin]
        while True:
            chain.append(index)
            if not children[index]:
                break
            thickest, *others = sorted(children[index], key=lambda child: -skeleton.radii[child])
            waiting.extend((index, other) for other in others)
            index = thickest
        chains.append(chain)
    return chains


def sway_shares(skeleton, height):
    """0 on the trunk near the ground, up to 1 at the thinnest ends."""
    thickest = skeleton.radii.max()
    thinness = 1 - np.sqrt(skeleton.radii / thickest)
    return np.clip(thinness * np.clip(skeleton.points[:, 2] / (height * 0.4), 0, 1), 0, 1)


def add_bark(mesh, skeleton, height, thinnest, sides, random, skipped=1, flare=1.35, occlusion=0.75):
    """`sides` maps a radius to the number of sides of its tube."""
    sways = sway_shares(skeleton, height)
    for chain in branch_chains(skeleton):
        radii = skeleton.radii[chain].copy()
        if len(chain) > 1 and skeleton.radii[chain[0]] > skeleton.radii[chain[1]]:
            # A side branch starts inside its parent, with its own size.
            radii[0] = radii[1]
        visible = np.flatnonzero(radii >= thinnest)
        if len(visible) < 2:
            continue
        chain, radii = np.array(chain)[: visible[-1] + 1], radii[: visible[-1] + 1]
        if skipped > 1 and len(chain) > 2 * skipped:
            kept = np.unique(np.append(np.arange(0, len(chain), skipped), len(chain) - 1))
            chain, radii = chain[kept], radii[kept]
        points = skeleton.points[chain]
        side_count = sides(radii.max())
        tangents = normalized(np.gradient(points, axis=0))
        axis = np.array([1.0, 0, 0]) if abs(tangents[0, 0]) < 0.8 else np.array([0, 1.0, 0])
        distances = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
        # The strip starts again at the same angle that it ends: two points there, so that it never leaves its
        # part of the texture.
        repeats = max(1, round(2 * np.pi * radii.max() / 0.9))
        sides_per_strip = max(3, round(side_count / repeats)) if repeats > 1 else side_count
        around = np.tile(np.linspace(0, 1, sides_per_strip + 1), repeats)
        strips = np.repeat(np.arange(repeats), sides_per_strip + 1)
        angles = (strips + around) / repeats * 2 * np.pi
        phase = random.uniform()
        rings, normals, coordinates = [], [], []
        for ring, (point, tangent, radius) in enumerate(zip(points, tangents, radii)):
            side = normalized(axis - tangent * (axis @ tangent))
            other = np.cross(tangent, side)
            axis = side
            if skeleton.parents[chain[0]] < 0:
                radius *= 1 + (flare - 1) * np.exp(-distances[ring] / (3 * radii[0]))
            circle = np.outer(np.cos(angles), side) + np.outer(np.sin(angles), other)
            rings.append(point + circle * radius)
            normals.append(circle)
            coordinates.append(
                np.stack(
                    [
                        BARK_LEFT + around * (BARK_RIGHT - BARK_LEFT),
                        np.full(len(angles), distances[ring] / BARK_TILE_METRES + phase),
                    ],
                    1,
                )
            )
        ring_length = len(angles)
        starts = np.flatnonzero(around < 1)
        corners = (np.arange(len(chain) - 1)[:, None] * ring_length + starts).ravel()
        triangles = np.concatenate(
            [
                np.stack([corners, corners + 1, corners + ring_length], 1),
                np.stack([corners + 1, corners + ring_length + 1, corners + ring_length], 1),
            ]
        )
        sway = np.repeat(sways[chain], ring_length)
        mesh.add(
            np.concatenate(rings),
            np.concatenate(normals),
            np.concatenate(coordinates),
            np.full(len(sway), occlusion),
            np.stack([sway, np.zeros_like(sway), np.full_like(sway, phase)], 1),
            triangles,
        )


@dataclass
class Cards:
    """Flat pieces of branch: `origins` is the middle of their base, `alongs` and `acrosses` are unit."""

    origins: np.ndarray
    alongs: np.ndarray
    acrosses: np.ndarray
    lengths: np.ndarray
    widths: np.ndarray
    normals: np.ndarray
    cells: np.ndarray
    occlusion: np.ndarray
    sways: np.ndarray
    phases: np.ndarray

    def middles(self):
        return self.origins + self.alongs * self.lengths[:, None] * 0.5

    def __len__(self):
        return len(self.origins)

    def reduced(self, share, growth, random):
        """Fewer and larger cards that hide about as much."""
        kept = np.sort(random.permutation(len(self))[: max(int(len(self) * share), 1)])
        fewer = Cards(*(getattr(self, name)[kept] for name in self.__dataclass_fields__))
        middles = fewer.middles()
        fewer.lengths = fewer.lengths * growth
        fewer.widths = fewer.widths * growth
        fewer.origins = middles - fewer.alongs * fewer.lengths[:, None] * 0.5
        return fewer


def card_occlusion(middles, radius, strength, darkest=0.45):
    """How deep each card is in the foliage: counts what is around it, mostly above."""
    counts = np.zeros(len(middles))
    for first in range(0, len(middles), 256):
        offsets = middles[None] - middles[first : first + 256, None]
        distances = np.linalg.norm(offsets, axis=2)
        above = np.clip(offsets[..., 2] / np.maximum(distances, 1e-6) + 0.6, 0, 1.6)
        counts[first : first + 256] = ((distances < radius) * above).sum(axis=1)
    return darkest + (1 - darkest) * np.exp(-strength * counts / max(np.percentile(counts, 90), 1e-6))


def leaf_cards(skeleton, height, options, random):
    """Cards at the ends of the branches."""
    steps = skeleton.steps_to_tip()
    directions = skeleton.directions()
    sways = sway_shares(skeleton, height)
    lowest = options.get("lowest", 0.0)
    candidates = np.flatnonzero((steps <= options["reach"]) & (skeleton.points[:, 2] > lowest))
    count = options["count"]
    chosen = np.concatenate(
        [random.permutation(candidates) for _ in range(count // len(candidates) + 1)]
    )[:count]
    spread, rise = options["spread"], options.get("rise", 0.2)
    alongs = normalized(
        directions[chosen] + random.normal(0, spread, (count, 3)) + UP * rise
    )
    acrosses = normalized(np.cross(alongs, random.normal(0, 1, (count, 3)) + UP * options.get("flat", 0.5)))
    lengths = options["length"] * random.uniform(0.75, 1.25, count)
    widths = lengths * options["aspect"]
    origins = skeleton.points[chosen] - alongs * lengths[:, None] * options.get("sink", 0.15)
    middles = origins + alongs * lengths[:, None] * 0.5
    center = np.array([0, 0, np.average(middles[:, 2]) - options.get("center_drop", 0.0)])
    size = np.maximum(np.abs(middles - center).max(axis=0), 1e-3)
    crown_normals = normalized((middles - center) / size**2)
    clump_centers = skeleton.points[skeleton.parents[chosen]] - directions[chosen] * lengths[:, None] * 0.6
    clump_normals = normalized(middles - clump_centers)
    # Those of the whole crown, rather than of each flat card: the shading shows a volume. They never
    # point far down, where the ground would send some light back.
    normals = normalized(crown_normals + clump_normals * 0.55 + UP * options.get("up", 0.3))
    normals[:, 2] = np.maximum(normals[:, 2], -0.25)
    normals = normalized(normals)
    phases = (np.sin(chosen * 12.9898) * 43758.5453) % 1
    return Cards(
        origins,
        alongs,
        acrosses,
        lengths,
        widths,
        normals,
        random.integers(0, options.get("cells", 4), count),
        card_occlusion(middles, options["occlusion_radius"], options["occlusion"]),
        sways[chosen],
        phases,
    )


def add_cards(mesh, cards, cell_corners, segments=1, droop=0.0, bend_normals=0.3):
    """`cell_corners` holds the left, top, right and bottom of each cell of the texture."""
    count = len(cards)
    if not count:
        return
    rows = segments + 1
    positions = np.zeros((count, rows, 2, 3))
    normals = np.zeros_like(positions)
    coordinates = np.zeros((count, rows, 2, 2))
    flutter = np.zeros((count, rows, 2))
    corners = np.asarray(cell_corners)[cards.cells]
    for row in range(rows):
        progress = row / segments
        middle = cards.origins + cards.alongs * (cards.lengths * progress)[:, None]
        middle = middle - UP * (droop * progress**2 * cards.lengths)[:, None]
        for column, side in enumerate((-0.5, 0.5)):
            positions[:, row, column] = middle + cards.acrosses * (cards.widths * side)[:, None]
            normals[:, row, column] = (
                cards.normals + cards.acrosses * side * bend_normals + cards.alongs * (progress - 0.4) * bend_normals
            )
            coordinates[:, row, column, 0] = np.where(column == 0, corners[:, 0], corners[:, 2])
            coordinates[:, row, column, 1] = corners[:, 3] + (corners[:, 1] - corners[:, 3]) * progress
            flutter[:, row, column] = progress
    first = (np.arange(count)[:, None] * rows * 2 + np.arange(segments) * 2).ravel()
    triangles = np.concatenate(
        [np.stack([first, first + 1, first + 3], 1), np.stack([first, first + 3, first + 2], 1)]
    )
    per_vertex = rows * 2
    mesh.add(
        positions.reshape(-1, 3),
        normals.reshape(-1, 3),
        coordinates.reshape(-1, 2),
        np.repeat(cards.occlusion, per_vertex),
        np.stack(
            [np.repeat(cards.sways, per_vertex), flutter.ravel(), np.repeat(cards.phases, per_vertex)], 1
        ),
        triangles,
    )
