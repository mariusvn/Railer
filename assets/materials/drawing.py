"""What the ground materials and the surfaces are drawn with. Everything is periodic."""

import zlib

import numpy as np
from scipy.spatial import cKDTree

SIDE = 1024

materials = {}

AXIS = (np.arange(SIDE) + 0.5) / SIDE
U, V = np.meshgrid(AXIS, AXIS)


def material(period_metres, relief_metres=None, folder=""):
    """`relief_metres` is the difference between the heights 0 and 1. Without it, the heights are drawn
    in metres. The file goes in `folder`."""

    def register(draw):
        materials[draw.__name__] = (draw, period_metres, relief_metres, folder)
        return draw

    return register


def smooth_step(start, end, value):
    progress = np.clip((value - start) / (end - start), 0.0, 1.0)
    return progress * progress * (3.0 - 2.0 * progress)


def mix(first, second, share):
    share = np.asarray(share)
    if share.ndim == 2:
        share = share[..., None]
    return np.asarray(first) * (1.0 - share) + np.asarray(second) * share


def noise(random, coarsest, finest, falloff=1.0, stretch=1.0):
    """Periodic noise from 0 to 1, mostly between 0.2 and 0.8. Sizes are in cells per side. It is
    `stretch` times longer along v."""
    frequency_u = np.fft.rfftfreq(SIDE, 1.0 / SIDE)
    frequency_v = np.fft.fftfreq(SIDE, 1.0 / SIDE)[:, None] * stretch
    frequency = np.maximum(np.hypot(frequency_u, frequency_v), 0.5)
    band = 1.0 / (1.0 + (coarsest / frequency) ** 8) / (1.0 + (frequency / finest) ** 8)
    spectrum = np.fft.rfft2(random.standard_normal((SIDE, SIDE))) * band / frequency**falloff
    spectrum[0, 0] = 0.0
    values = np.fft.irfft2(spectrum, (SIDE, SIDE))
    return np.clip(0.5 + 0.18 * values / values.std(), 0.0, 1.0)


def cells(random, count, distortion=0.0, points=None):
    """Distance to the edge between the two nearest points, in periods, and the nearest point. The
    points are at random unless given."""
    points = random.random((count, 2)) if points is None else points
    axis = (np.arange(SIDE) + 0.5) / SIDE
    u, v = np.meshgrid(axis, axis)
    if distortion > 0.0:
        u = u + (noise(random, 6, 60) - 0.5) * distortion
        v = v + (noise(random, 6, 60) - 0.5) * distortion
    places = np.stack([u, v], axis=-1).reshape(-1, 2) % 1.0
    distances, nearest = cKDTree(points, boxsize=1.0).query(places, k=2, workers=-1)
    shape = (SIDE, SIDE)
    return ((distances[:, 1] - distances[:, 0]) * 0.5).reshape(shape), nearest[:, 0].reshape(shape)


def scatter_stones(random, count, sizes, height, flatness=0.7, bury=0.35):
    """Lays angular stones on `height`, all in periods. Returns the new height, and the number of the
    stone seen at each texel, or -1."""
    height = height.copy()
    owner = np.full((SIDE, SIDE), -1)
    for stone in range(count):
        radius = 0.5 * random.uniform(*sizes)
        reach = int(np.ceil(radius * 1.5 * SIDE))
        column, row = random.integers(0, SIDE, 2)
        offsets = np.arange(-reach, reach + 1)
        x, y = np.meshgrid(offsets / SIDE / radius, offsets / SIDE / radius)
        angle = random.uniform(0.0, np.pi)
        x, y = x * np.cos(angle) + y * np.sin(angle), y * np.cos(angle) - x * np.sin(angle)
        y = y * random.uniform(1.0, 1.5)
        # Broken rock is the inside of a few planes around a ball.
        facet_angles = np.arange(7) * 2.0 * np.pi / 7.0 + random.uniform(-0.4, 0.4, 7)
        steepness = random.uniform(1.2, 3.5, 7)
        distances = random.uniform(0.75, 1.05, 7)
        top = 0.75 + random.uniform(-0.25, 0.25) * x + random.uniform(-0.25, 0.25) * y
        for facet in range(7):
            across = x * np.cos(facet_angles[facet]) + y * np.sin(facet_angles[facet])
            top = np.minimum(top, (distances[facet] - across) * steepness[facet])
        rows = ((row + offsets) % SIDE)[:, None]
        columns = ((column + offsets) % SIDE)[None, :]
        base = np.median(height[rows, columns]) - bury * radius * flatness
        top = np.where(top > 0.0, base + top * radius * flatness, -np.inf)
        seen = top > height[rows, columns]
        height[rows, columns] = np.where(seen, top, height[rows, columns])
        owner[rows, columns] = np.where(seen, stone, owner[rows, columns])
    return height, owner


def draw_strokes(random, count, length, width, curl):
    """Thin blades lying on one another. Returns their height from 0 to 1 and their number, or -1."""
    steps = max(int(length * SIDE * 1.4), 2)
    order = np.linspace(0.0, 1.0, count)
    heading = random.uniform(0.0, 2.0 * np.pi, count)
    turn = random.normal(0.0, curl, count)
    lengths = length * random.uniform(0.5, 1.0, count)
    height = np.zeros((SIDE, SIDE))
    owner = np.full((SIDE, SIDE), -1)
    u, v = random.random((2, count))
    for step in range(steps):
        progress = step / steps
        angle = heading + turn * progress
        u += np.cos(angle) * lengths / steps
        v += np.sin(angle) * lengths / steps
        half_width = width * (1.0 - 0.8 * progress)
        for side in (-1, 0, 1):
            column = ((u - np.sin(angle) * half_width * side) * SIDE).astype(int) % SIDE
            row = ((v + np.cos(angle) * half_width * side) * SIDE).astype(int) % SIDE
            top = 0.25 + 0.75 * order - 0.05 * abs(side)
            higher = top > height[row, column]
            # The strokes are sorted, so that the highest one is written last.
            height[row[higher], column[higher]] = top[higher]
            owner[row[higher], column[higher]] = np.flatnonzero(higher)
    return height, owner


def blurred(values, texels):
    frequency_u = np.fft.rfftfreq(SIDE)
    frequency_v = np.fft.fftfreq(SIDE)[:, None]
    falloff = np.exp(-2.0 * (np.pi * texels) ** 2 * (frequency_u**2 + frequency_v**2))
    return np.fft.irfft2(np.fft.rfft2(values) * falloff, (SIDE, SIDE))


def spread(height):
    """From 0 to 1, and the difference between both in periods."""
    return (height - height.min()) / np.ptp(height)


def hollows(height, texels, strength):
    """How much of the sky a hollow sees. The renderer has no occlusion for details this small."""
    return np.clip(1.0 + (height - blurred(height, texels)) * strength, 0.3, 1.15)[..., None]


def with_average(color, average):
    """Only the ratio between texels is drawn, the average is the one measured or published."""
    return np.clip(color * np.asarray(average) / color.mean(axis=(0, 1)), 0.0, 1.0)


def stone_colors(random, owner, palette, variation):
    count = owner.max() + 2
    chosen = np.asarray(palette)[random.integers(0, len(palette), count)]
    shades = random.lognormal(0.0, variation, (count, 1))
    return (chosen * shades)[owner]


def cracks(random, count, width):
    """1 in the thin, broken lines between `count` plates."""
    to_edge, _ = cells(random, count, 0.018 if count < 100 else 0.008)
    slope_v, slope_u = np.gradient(to_edge, 1.0 / SIDE)
    # Without the slope, the lines would be wider between two far plates.
    distance = to_edge / np.clip(np.hypot(slope_u, slope_v), 0.15, 1.0)
    return 1.0 - smooth_step(0.25 * width, width, distance)


def ridges(values, width):
    """1 on the lines where the noise crosses its middle, which wander like creases."""
    return 1.0 - smooth_step(0.0, width, np.abs(values - 0.5))


def grid_points(random, columns, rows, jitter):
    """Points in staggered rows. `rows` is even."""
    row, column = np.divmod(np.arange(columns * rows), columns)
    moves = random.uniform(-0.5 * jitter, 0.5 * jitter, (2, columns * rows))
    u = (column + 0.25 + 0.5 * (row % 2) + moves[0]) / columns
    v = (row + 0.5 + moves[1]) / rows
    return np.stack([u, v], axis=-1) % 1.0


def spots(points, radii, u=U, v=V):
    """From 1 at the centre of a round spot to 0 at its edge, and the number of the spot."""
    places = np.stack([u, v], axis=-1).reshape(-1, 2) % 1.0
    neighbours = min(4, len(points))
    distances, nearest = cKDTree(points, boxsize=1.0).query(places, k=neighbours, workers=-1)
    depth = 1.0 - distances / np.broadcast_to(radii, len(points))[nearest]
    best = depth.argmax(axis=1)[:, None]
    depth = np.take_along_axis(depth, best, 1).reshape(SIDE, SIDE)
    return depth.clip(0.0, 1.0), np.take_along_axis(nearest, best, 1).reshape(SIDE, SIDE)


def random_spots(random, count, sizes, wobble=0.0, falloff=2.0):
    """Many small spots and a few large ones, with an uneven outline. `sizes` are radii in periods."""
    radii = sizes[0] + (sizes[1] - sizes[0]) * random.random(count) ** falloff
    u = U + (noise(random, 20, 250, 0.7) - 0.5) * wobble
    v = V + (noise(random, 20, 250, 0.7) - 0.5) * wobble
    return spots(random.random((count, 2)), radii, u, v)


def scratches(random, count, length, width=0.0004):
    """1 on thin, nearly straight lines in any direction, fainter for most of them."""
    _, owner = draw_strokes(random, count, length, width, 0.25)
    return blurred(np.append(random.random(count) ** 2, 0.0)[owner], 0.5).clip(0.0, 1.0)


def blocks(row_edges, joints, corner, u=U, v=V):
    """Rows of blocks. `joints` are the ends of the blocks of each row, both in periods from 0 to 1.
    Returns the distance to the edge, at most `corner`, which also rounds the corners, then the number
    of the block, and the place along it from 0 to 1."""
    u, v = u % 1.0, v % 1.0
    row_edges = np.append(row_edges, row_edges[0] + 1.0)
    # The part above the first edge belongs to the last row.
    v = np.where(v < row_edges[0], v + 1.0, v)
    row = np.searchsorted(row_edges, v, side="right") - 1
    to_row_edge = np.minimum(v - row_edges[row], row_edges[row + 1] - v)
    to_joint, along = np.empty_like(u), np.empty_like(u)
    owner = np.empty(u.shape, dtype=int)
    first_number = 0
    for index, row_joints in enumerate(joints):
        inside = row == index
        row_joints = np.sort(np.asarray(row_joints) % 1.0)
        ends = np.concatenate([[row_joints[-1] - 1.0], row_joints, [row_joints[0] + 1.0]])
        place = u[inside]
        block = np.searchsorted(ends, place, side="right") - 1
        to_joint[inside] = np.minimum(place - ends[block], ends[block + 1] - place)
        along[inside] = (place - ends[block]) / (ends[block + 1] - ends[block])
        owner[inside] = first_number + block % len(row_joints)
        first_number += len(row_joints)
    outside = np.hypot(np.maximum(corner - to_joint, 0.0), np.maximum(corner - to_row_edge, 0.0))
    return corner - outside, owner, along


def running_joints(random, rows, count, jitter, shift=0.5):
    """Block ends that never line up from one row to the next."""
    ends = np.arange(count) + random.uniform(-0.5 * jitter, 0.5 * jitter, (rows, count))
    return (ends + shift * (np.arange(rows) % 2)[:, None]) / count


def mix_tone(first, second, share):
    return first * (1.0 - share) + second * share


def uneven(random, amount, coarsest=8, finest=200, falloff=1.1):
    """Places moved a little, in periods, for the edges that are not cut by a machine."""
    return (
        U + (noise(random, coarsest, finest, falloff) - 0.5) * amount,
        V + (noise(random, coarsest, finest, falloff) - 0.5) * amount,
    )


def surface_normals(height, period_metres, relief_metres):
    to_slope = relief_metres * SIDE / (2.0 * period_metres)
    slope_u = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * to_slope
    slope_v = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * to_slope
    normal = np.stack([-slope_u, -slope_v, np.ones_like(height)], axis=-1)
    return normal / np.linalg.norm(normal, axis=-1, keepdims=True)


def halved(values):
    return 0.25 * (values[::2, ::2] + values[1::2, ::2] + values[::2, 1::2] + values[1::2, 1::2])


def to_srgb(linear):
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * np.maximum(linear, 1e-9) ** (1 / 2.4) - 0.055)


def images_of(name):
    """The colour and the surface images of each level, on 8 bits."""
    draw, period_metres, relief_metres, _ = materials[name]
    color, height, roughness = draw(np.random.default_rng(zlib.crc32(name.encode())))
    if relief_metres is None:
        relief_metres, height = np.ptp(height), spread(height)
    normal = surface_normals(height, period_metres, relief_metres)
    color_images, surface_images = [], []
    while True:
        length = np.linalg.norm(normal, axis=-1, keepdims=True)
        # A smaller level hides normals that differ: the surface looks rougher instead.
        variance = np.minimum((1.0 - length[..., 0]) / length[..., 0], 0.5)
        seen_roughness = np.minimum(np.clip(roughness, 0.0, 1.0) ** 4 + variance, 1.0) ** 0.25
        surface = np.concatenate([normal[..., :2] / length * 0.5 + 0.5, seen_roughness[..., None]], axis=-1)
        color_image = np.concatenate([to_srgb(np.clip(color, 0.0, 1.0)), height[..., None]], axis=-1)
        color_images.append(np.round(color_image * 255.0).astype(np.uint8))
        surface_images.append(np.round(surface * 255.0).astype(np.uint8))
        if len(color) == 1:
            return color_images, surface_images
        color, height, normal, roughness = map(halved, (color, height, normal, roughness))
