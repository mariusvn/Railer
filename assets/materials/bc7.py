"""Compresses images in BC7 with NumPy alone, for the scripts that must run without the NVIDIA tools.

Only mode 6 is used: one pair of colours with their alpha, on 7 bits and a shared one, and 16 steps between
them. It is a little less precise than nvcompress where a block holds several colours.
"""

import numpy as np

STEPS = np.array([0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64])
BLOCKS_AT_ONCE = 1 << 16


def blocks_of(image):
    """The texels of each block of 4 x 4, whose sides are completed with the last ones."""
    height, width, channels = image.shape
    image = np.pad(image, ((0, -height % 4), (0, -width % 4), (0, 0)), mode="edge")
    rows, columns = image.shape[0] // 4, image.shape[1] // 4
    return image.reshape(rows, 4, columns, 4, channels).swapaxes(1, 2).reshape(-1, 16, channels)


def quantized(ends):
    """The values on 7 bits, and the last bit that they share, which gives the nearest colours."""
    best_values, best_bits, best_errors = None, None, None
    for bit in (0, 1):
        values = np.clip(np.round((ends - bit) / 2.0), 0, 127).astype(np.int64)
        errors = np.sum((values * 2 + bit - ends) ** 2, axis=-1)
        # A texel that is opaque must stay so.
        errors += np.where((ends[..., 3] >= 254.5) & (bit == 0), 1e9, 0.0)
        if best_values is None:
            best_values, best_errors = values, errors
            best_bits = np.zeros(errors.shape, np.int64)
        else:
            is_better = errors < best_errors
            best_values = np.where(is_better[..., None], values, best_values)
            best_bits = np.where(is_better, bit, best_bits)
    return best_values, best_bits


def nearest_steps(texels, ends):
    weights = STEPS[:, None]
    palette = ((64 - weights) * ends[:, None, 0] + weights * ends[:, None, 1] + 32) // 64
    errors = np.sum((texels[:, :, None] - palette[:, None]) ** 2, axis=-1)
    steps = np.argmin(errors, axis=-1)
    return steps, np.take_along_axis(errors, steps[..., None], -1)[..., 0].sum(-1)


def encode(texels):
    texels = texels.astype(np.float64)
    center = texels.mean(1, keepdims=True)
    spread = texels - center
    covariance = np.einsum("bti,btj->bij", spread, spread)
    axis = np.linalg.eigh(covariance)[1][:, :, -1]
    along = np.einsum("bti,bi->bt", spread, axis)
    ends = center + np.stack([along.min(1), along.max(1)], 1)[..., None] * axis[:, None]
    ends = np.clip(ends, 0, 255)
    best = None
    for _ in range(3):
        values, bits = quantized(ends)
        steps, errors = nearest_steps(texels, values * 2 + bits[..., None])
        if best is None:
            best = [values, bits, steps, errors]
        else:
            is_better = errors < best[3]
            for index, new in enumerate((values, bits, steps, errors)):
                shape = is_better.reshape((-1,) + (1,) * (new.ndim - 1))
                best[index] = np.where(shape, new, best[index])
        # The pair of colours that suits these steps best.
        share = STEPS[steps] / 64.0
        first, second = 1.0 - share, share
        a, b, c = (first * first).sum(1), (first * second).sum(1), (second * second).sum(1)
        determinant = a * c - b * b
        is_solvable = determinant > 1e-6
        safe = np.where(is_solvable, determinant, 1.0)[:, None]
        by_first = np.einsum("bt,bti->bi", first, texels)
        by_second = np.einsum("bt,bti->bi", second, texels)
        solved = np.stack(
            [(c[:, None] * by_first - b[:, None] * by_second) / safe,
             (a[:, None] * by_second - b[:, None] * by_first) / safe], 1)
        ends = np.where(is_solvable[:, None, None], np.clip(solved, 0, 255), ends)

    values, bits, steps, _ = best
    # The first step is written without its highest bit.
    is_swapped = steps[:, 0] >= 8
    values = np.where(is_swapped[:, None, None], values[:, ::-1], values)
    bits = np.where(is_swapped[:, None], bits[:, ::-1], bits)
    steps = np.where(is_swapped[:, None], 15 - steps, steps).astype(np.uint64)
    values, bits = values.astype(np.uint64), bits.astype(np.uint64)
    low = np.full(len(texels), 1 << 6, np.uint64)
    place = 7
    for channel in range(4):
        for end in range(2):
            low |= values[:, end, channel] << np.uint64(place)
            place += 7
    low |= bits[:, 0] << np.uint64(63)
    high = bits[:, 1] | steps[:, 0] << np.uint64(1)
    for texel in range(1, 16):
        high |= steps[:, texel] << np.uint64(4 * texel)
    return np.stack([low, high], 1).astype("<u8").tobytes()


def compress(image):
    """The blocks of an RGBA image on 8 bits."""
    texels = blocks_of(image)
    return b"".join(encode(texels[start : start + BLOCKS_AT_ONCE]) for start in range(0, len(texels), BLOCKS_AT_ONCE))
