"""The surfaces of the trains and of the buildings, for content/surfaces.ron.

Their colour only varies around a neutral grey: the engine divides it by its average, and does the
same with the roughness, so that both keep the values of the glTF. Heights are in metres, for one
repetition of the size given to `surface`, which is the one recommended in REFERENCES.md. Streaks,
ribs, planks and tiles run along v, and water flows towards +v.
"""

import numpy as np
from scipy.spatial import cKDTree

from drawing import (
    AXIS,
    SIDE,
    U,
    V,
    blocks,
    blurred,
    cells,
    cracks,
    draw_strokes,
    grid_points,
    hollows,
    material,
    mix,
    mix_tone,
    noise,
    random_spots,
    ridges,
    running_joints,
    scratches,
    smooth_step,
    spots,
    spread,
    uneven,
    with_average,
)


def surface(size_metres):
    return material(size_metres, folder="surfaces")


def neutral(color):
    """A colour, or a single tone, around the same grey for all."""
    if color.ndim == 2:
        color = np.repeat(color[..., None], 3, axis=-1)
    return with_average(color, (0.4, 0.4, 0.4))


def smeared(values, length):
    """Drawn out towards +v, over about `length` periods."""
    fall = np.exp(-AXIS / length)
    return np.fft.irfft(np.fft.rfft(values, axis=0) * np.fft.rfft(fall / fall.sum())[:, None], SIDE, axis=0)


# Inside the train.


@surface(0.12)
def grained_plastic(random):
    to_edge, pebble = cells(random, 0, 0.004, grid_points(random, 128, 128, 0.95))
    dome = 1.0 - (1.0 - (to_edge / 0.0030).clip(0.0, 1.0)) ** 2
    size = random.uniform(0.65, 1.0, 128 * 128)[pebble]
    fine = noise(random, 180, 480, 0.2)
    height = 0.00010 * blurred(dome * size, 0.9) + 0.000010 * fine
    rubbed = smooth_step(0.45, 0.75, noise(random, 3, 14))
    dust = (1.0 - dome) * noise(random, 4, 40)
    marks = scratches(random, 60, 0.12)
    tone = 0.93 + 0.08 * dome + 0.10 * dust + 0.10 * marks + 0.03 * (noise(random, 5, 60) - 0.5)
    roughness = 0.62 - 0.07 * dome - 0.08 * rubbed * dome + 0.10 * dust - 0.05 * marks
    return neutral(tone), height, roughness


@surface(0.25)
def smooth_plastic(random):
    marks = scratches(random, 170, 0.16)
    hairlines = scratches(random, 700, 0.05, 0.0002)
    peel = noise(random, 45, 130, 0.6)
    height = 0.000030 * peel + 0.0000012 * noise(random, 250, 500, 0.0) - 0.000006 * marks
    wiped = noise(random, 3, 30, 1.2)
    dust, _ = random_spots(random, 900, (0.0006, 0.0018))
    tone = 1.0 + 0.05 * (noise(random, 3, 20) - 0.5) + 0.07 * marks + 0.07 * smooth_step(0.0, 0.5, dust)
    roughness = 0.36 + 0.16 * (wiped - 0.5) + 0.16 * marks + 0.06 * hairlines + 0.15 * smooth_step(0.0, 0.5, dust)
    return neutral(tone), height, roughness


@surface(0.25)
def rubber(random):
    fine = noise(random, 130, 460, 0.2)
    waves = noise(random, 10, 50)
    dust = smooth_step(0.35, 0.85, noise(random, 4, 160, 0.9))
    specks, _ = random_spots(random, 2600, (0.0006, 0.0020))
    specks = smooth_step(0.0, 0.6, specks)
    nicks, _ = random_spots(random, 60, (0.001, 0.004), 0.006)
    nicks = smooth_step(0.0, 0.5, nicks)
    rubs = scratches(random, 90, 0.10, 0.0006)
    height = 0.000045 * fine + 0.00008 * waves - 0.00015 * nicks
    tone = 0.85 + 0.12 * (fine - 0.5) + 0.32 * dust + 0.45 * specks + 0.35 * rubs - 0.15 * nicks
    roughness = 0.80 + 0.12 * dust + 0.08 * specks - 0.10 * rubs
    return neutral(tone), height, roughness


@surface(0.20)
def leather(random):
    to_edge, pebble = cells(random, 0, 0.007, grid_points(random, 118, 118, 1.3))
    dome = 1.0 - (1.0 - (to_edge / 0.0032).clip(0.0, 1.0)) ** 2
    size = random.uniform(0.6, 1.0, 118 * 118)[pebble]
    bent = noise(random, 9, 34, 0.8, 0.55)
    creases = ridges(bent, 0.035) * smooth_step(0.35, 0.65, noise(random, 4, 14))
    long_creases = ridges(noise(random, 3, 11, 1.0, 0.5), 0.016) * smooth_step(0.4, 0.65, noise(random, 3, 9))
    pores, _ = random_spots(random, 3000, (0.0006, 0.0014))
    pores = smooth_step(0.0, 0.6, pores)
    fine = noise(random, 200, 480, 0.2)
    folds = np.maximum(blurred(creases, 1.6), 1.2 * blurred(long_creases, 1.8))
    height = 0.00015 * blurred(dome * size, 0.8) + 0.000010 * fine - 0.00016 * folds - 0.00004 * pores
    height += 0.0005 * noise(random, 3, 9)
    rubbed = smooth_step(0.4, 0.75, noise(random, 3, 12))
    tone = 0.84 + 0.18 * dome - 0.16 * folds - 0.10 * pores + 0.10 * (noise(random, 3, 30) - 0.5)
    roughness = 0.60 - 0.12 * dome - 0.09 * rubbed * dome + 0.10 * folds
    return neutral(tone), height, roughness


def velour(random, repeats):
    """Tone, height and roughness of a cut pile: tufts in rows, hidden under fibres that lean in every
    direction. A square of 0.1 m, `repeats` times each way."""
    count = 9000 * repeats**2
    to_edge, tuft = cells(random, 0, 0.012 / repeats, grid_points(random, 90 * repeats, 100 * repeats, 0.8))
    tufts = blurred(smooth_step(0.0, 0.0040 / repeats, to_edge), 2.2 / repeats)
    lie, fibre = draw_strokes(random, 10 * count, 0.012 / repeats, 0.0003, 1.2)
    fibre_tone = np.append(random.lognormal(0.0, 0.28, 10 * count), 0.7)[fibre]
    stray, _ = draw_strokes(random, 60 * repeats, 0.05 / repeats, 0.0003, 2.5)
    fuzz = noise(random, 90 * repeats, 470, 0.35)
    rows = 0.5 + 0.5 * np.cos(2.0 * np.pi * (V + 0.004 / repeats * noise(random, 4, 40)) * 50.0 * repeats)
    height = 0.00010 * tufts + 0.00007 * lie + 0.00022 * fuzz + 0.00005 * rows
    height = blurred(height, 0.8) + 0.00025 * noise(random, 4, 16)
    # The pile shines or darkens with the way it was brushed.
    brushed = noise(random, 3, 12, 0.8)
    tone = (0.70 + 0.30 * tufts) * (0.60 + 0.80 * fuzz) * (0.45 + 0.55 * fibre_tone)
    tone = tone * (0.93 + 0.07 * rows) * (0.86 + 0.28 * brushed) * random.uniform(0.92, 1.08, count)[tuft]
    return tone + 0.15 * (stray > 0.0), height, 0.88 + 0.10 * (1.0 - tufts) - 0.06 * (brushed - 0.5)


@surface(0.10)
def seat_fabric(random):
    tone, height, roughness = velour(random, 1)
    return neutral(tone), height, roughness


@surface(0.30)
def floor_vinyl(random):
    """Safety flooring: coloured chips and mineral grains in the mass, under small round studs."""
    studs, _ = spots(grid_points(random, 24, 28, 0.0), 0.0095)
    stud = smooth_step(0.0, 0.45, studs)
    # The sides of a stud keep the dirt, its top is polished by the shoes.
    foot = smooth_step(0.0, 0.10, studs) * (1.0 - smooth_step(0.15, 0.45, studs))
    ring, _ = spots(grid_points(random, 24, 28, 0.0), 0.0135)
    dirt = np.maximum(foot, smooth_step(0.0, 0.3, ring) * (1.0 - stud)) * noise(random, 3, 50)
    grain = noise(random, 220, 500, 0.0)
    tone = 0.92 + 0.12 * (noise(random, 3, 24) - 0.5) + 0.10 * (grain - 0.5)
    for count, sizes, shade in (
        (8000, (0.0012, 0.0040), 0.58),
        (6000, (0.0012, 0.0038), 1.50),
        (2200, (0.0012, 0.0042), 2.20),
        (2600, (0.0008, 0.0022), 0.28),
    ):
        chip, _ = random_spots(random, count, sizes, 0.004)
        tone = mix_tone(tone, shade, smooth_step(0.0, 0.35, chip))
    walked = smooth_step(0.4, 0.7, noise(random, 2, 10))
    rubs = scratches(random, 120, 0.10)
    tone = tone * (1.0 - 0.42 * dirt) + 0.12 * rubs
    height = 0.00035 * stud + 0.000022 * noise(random, 60, 400, 0.4)
    roughness = 0.62 + 0.14 * dirt - 0.10 * walked * (0.4 + 0.6 * stud) + 0.06 * (grain - 0.5) + 0.08 * rubs
    return neutral(tone), blurred(height, 0.7), roughness


@surface(0.20)
def patterned_velour(random):
    """The velour of the AGC: four by four motifs, a slanted dash beside two small parallelograms."""
    ground, height, roughness = velour(random, 2)
    u, v = uneven(random, 0.0035, 60, 300, 0.3)
    row = np.floor(v * 4.0)
    x = ((u * 4.0 + 0.5 * row) % 1.0 - 0.5) * 50.0
    y = (v * 4.0 - row - 0.5) * 50.0
    along, across = (x + y - 11.0) * 0.7071, (x - y + 1.0) * 0.7071
    dash = smooth_step(-0.4, 0.4, np.minimum(12.5 - np.abs(along), 1.1 - np.abs(across)))
    leaning = x + 0.6 * (y + 9.0)
    tall = 3.0 - np.abs(y + 9.0)
    pale, golden = (
        smooth_step(-0.4, 0.4, np.minimum(tall, 2.3 - np.abs(leaning - middle))) for middle in (-7.5, -2.0)
    )
    color = mix(np.ones(3), (2.5, 2.7, 3.0), dash)
    color = mix(mix(color, (3.6, 3.6, 3.5), pale), (3.9, 3.3, 2.1), golden)
    # Darker than the others, so that the motif is not cut at the white of the texture.
    return with_average(color * ground[..., None], (0.22, 0.22, 0.22)), height, roughness


@surface(0.15)
def textured_paint(random):
    """Sprayed structure paint: soft uneven bumps of 1 to 1.8 mm that touch one another."""
    size = random.uniform(0.0045, 0.0088, 10000)
    bumps, bump = spots(grid_points(random, 100, 100, 1.2), size, *uneven(random, 0.006, 40, 200, 0.4))
    bumps = (1.0 - (1.0 - bumps) ** 2) * size[bump] / 0.0088
    lumps, _ = random_spots(random, 420, (0.0035, 0.0070), 0.004)
    fine = noise(random, 200, 480, 0.2)
    height = 0.00014 * blurred(bumps, 0.9) + 0.00006 * np.sqrt(lumps) + 0.000008 * fine
    marks = scratches(random, 26, 0.14, 0.0005)
    specks, _ = random_spots(random, 260, (0.0007, 0.0022), 0.002)
    specks = smooth_step(0.0, 0.4, specks)
    rubbed = smooth_step(0.40, 0.75, noise(random, 2, 12))
    tone = 0.97 + 0.07 * bumps + 0.05 * rubbed + 0.05 * (noise(random, 4, 40) - 0.5) + 0.22 * marks - 0.35 * specks
    roughness = 0.56 - 0.14 * bumps - 0.08 * rubbed + 0.08 * (noise(random, 4, 40) - 0.5) + 0.08 * specks
    return neutral(tone), height, roughness


@surface(0.10)
def coated_fabric(random):
    """Plain weave of 100 threads each way, partly drowned in its coating: bellows and blinds."""
    u, v = uneven(random, 0.0025, 4, 50)
    x, y = u * 100.0, v * 100.0
    warp = np.cos(np.pi * (x % 1.0 - 0.5)) * (0.5 + 0.5 * np.cos(np.pi * (y - 0.5 + np.floor(x))))
    weft = np.cos(np.pi * (y % 1.0 - 0.5)) * (0.5 - 0.5 * np.cos(np.pi * (x - 0.5 + np.floor(y))))
    # The coating fills the gaps, more in some places than in others.
    weave = np.maximum(np.maximum(warp, weft), 0.25 + 0.35 * noise(random, 3, 30))
    is_warp = warp > weft
    warp_tones, weft_tones = random.lognormal(0.0, 0.06, (2, 100))
    threads = np.where(
        is_warp, warp_tones[np.floor(x).astype(int) % 100], weft_tones[np.floor(y).astype(int) % 100]
    )
    # Creases are level.
    slow = noise(random, 3, 18, 1.0, 0.18)
    creases = ridges(slow, 0.05) * smooth_step(0.35, 0.65, noise(random, 2, 7))
    dust = smooth_step(0.30, 0.80, noise(random, 3, 60, 1.0))
    hollows_dust = (1.0 - weave) * dust
    height = 0.00015 * blurred(weave, 0.8) - 0.00025 * blurred(creases, 6.0) + 0.0006 * noise(random, 2, 7)
    height = height + 0.000010 * noise(random, 200, 480, 0.2)
    tone = threads * (0.92 + 0.10 * weave) + 0.30 * hollows_dust + 0.06 * dust - 0.06 * creases
    roughness = 0.84 - 0.10 * weave + 0.12 * hollows_dust - 0.05 * creases
    return neutral(tone), height, roughness


@surface(0.05)
def bristles(random):
    """Nylon hairs of 0.25 mm along v. Some lean across the others."""
    count = 420
    order = np.sort(random.random(count))
    leaning = random.random(count) < 0.10
    sway = np.where(leaning, random.uniform(0.02, 0.07, count), random.uniform(0.0, 0.005, count))[:, None]
    phases = 2.0 * np.pi * random.random((2, count, 1))
    turns = 2.0 * np.pi * AXIS[None, :]
    centres = (
        random.random((count, 1)) + sway * np.sin(turns + phases[0]) + 0.3 * sway * np.sin(2.0 * turns + phases[1])
    )
    centres = centres * SIDE
    half_width = 0.5 * random.uniform(0.20, 0.30, count) * SIDE / 50.0
    height = np.zeros((SIDE, SIDE))
    owner = np.full((SIDE, SIDE), -1)
    rows = np.arange(SIDE)
    for hair in range(count):
        first = np.floor(centres[hair]).astype(int)
        for step in range(-3, 5):
            offset = (first + step + 0.5 - centres[hair]) / half_width[hair]
            inside = np.abs(offset) < 1.0
            columns = (first + step)[inside] % SIDE
            top = 0.15 + 0.60 * order[hair] + 0.25 * np.sqrt(1.0 - offset[inside] ** 2)
            seen = top > height[rows[inside], columns]
            height[rows[inside][seen], columns[seen]] = top[seen]
            owner[rows[inside][seen], columns[seen]] = hair
    tones = np.append(random.lognormal(0.0, 0.12, count), 0.35)[owner]
    dust = noise(random, 4, 60, 1.0, 0.7)
    tone = tones * (0.45 + 0.75 * height) * (0.85 + 0.45 * dust)
    roughness = 0.42 + 0.16 * (dust - 0.5) + 0.40 * (owner < 0)
    return neutral(tone), 0.0002 * blurred(height, 0.6), roughness


@surface(0.30)
def smudged_glass(random):
    """Flat: finger marks, wiping arcs and dust only show in the reflections."""
    wiped, _ = draw_strokes(random, 260, 0.55, 0.0016, 1.6)
    wiped = blurred(wiped, 1.6) * smooth_step(0.35, 0.65, noise(random, 2, 9))
    hands, finger = random_spots(random, 34, (0.018, 0.032), 0.004, 1.0)
    prints = smooth_step(0.0, 0.25, hands) * random.uniform(0.3, 1.0, 34)[finger]
    lines = 0.5 + 0.5 * np.sin(150.0 * hands * (1.0 + 0.3 * noise(random, 8, 30)))
    prints = prints * (0.55 + 0.45 * lines) * smooth_step(0.15, 0.70, noise(random, 12, 60, 0.8))
    film = smooth_step(0.30, 0.90, noise(random, 2, 22, 1.2))
    dust, _ = random_spots(random, 2600, (0.0006, 0.0018), 0.001, 3.0)
    dust = smooth_step(0.0, 0.5, dust)
    marks = scratches(random, 70, 0.12, 0.0002)
    roughness = 0.10 + 0.13 * film + 0.14 * wiped + 0.38 * prints + 0.38 * dust + 0.08 * marks
    height = 0.000006 * noise(random, 3, 12) + 0.000004 * dust
    return neutral(1.0 + 0.03 * film + 0.03 * prints + 0.12 * dust), height, roughness


@surface(0.20)
def speckled_laminate(random):
    _, grain = cells(random, 42000, 0.004)
    speckle = blurred(random.normal(0.0, 1.0, 42000)[grain], 0.6)
    pale, _ = random_spots(random, 2600, (0.0016, 0.0034), 0.003)
    dark, _ = random_spots(random, 2200, (0.0014, 0.0030), 0.003)
    hammered = noise(random, 45, 120, 0.4)
    marks = scratches(random, 70, 0.16)
    wiped = noise(random, 3, 24, 1.1)
    tone = 1.0 + 0.10 * speckle + 0.20 * smooth_step(0.0, 0.4, pale) - 0.22 * smooth_step(0.0, 0.4, dark)
    tone = tone + 0.05 * marks
    height = 0.000020 * hammered - 0.000005 * marks
    return neutral(tone), height, 0.40 + 0.06 * (wiped - 0.5) + 0.03 * (hammered - 0.5) + 0.12 * marks


# Metals.


@surface(0.24)
def floor_plate(random):
    """Checker plate: 1.6 mm high tears, each one across its neighbours."""
    column, row = np.floor(U * 12.0), np.floor(V * 12.0)
    x, y = U * 12.0 - column - 0.5, V * 12.0 - row - 0.5
    rise = np.zeros((SIDE, SIDE))
    # A tear reaches into the cells at its ends.
    for right, down in ((0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)):
        lies_along_u = (column + row + right + down) % 2 == 1
        along = np.where(lies_along_u, x - right, y - down)
        across = np.where(lies_along_u, y - down, x - right)
        half_width = 0.19 * np.maximum(1.0 - (along / 0.66) ** 2, 0.0)
        rise = np.maximum(rise, (half_width - np.abs(across)) / 0.19)
    tear = 1.0 - (1.0 - (1.6 * rise).clip(0.0, 1.0)) ** 2
    tear = blurred(tear, 1.8)
    around = blurred(tear, 9.0) * (1.0 - smooth_step(0.05, 0.4, tear))
    rolled = noise(random, 40, 420, 0.5)
    pits, _ = random_spots(random, 1400, (0.0006, 0.0026), 0.004)
    pits = smooth_step(0.0, 0.5, pits)
    marks = np.maximum(scratches(random, 260, 0.14), scratches(random, 500, 0.05))
    stains = noise(random, 3, 60, 1.1)
    polished = smooth_step(0.55, 0.95, tear)
    dirt = np.clip(1.4 * around + 0.5 * smooth_step(0.5, 0.8, stains), 0.0, 1.0)
    tone = 0.86 + 0.25 * (rolled - 0.5) + 0.42 * polished + 0.16 * marks - 0.30 * pits
    tone = tone * (1.0 - 0.45 * dirt)
    height = 0.0016 * tear + 0.000028 * rolled - 0.00004 * pits - 0.000012 * marks
    roughness = 0.46 + 0.16 * (rolled - 0.5) + 0.22 * dirt - 0.14 * polished - 0.05 * marks + 0.1 * pits
    return neutral(mix((1.0, 0.94, 0.86), (1.0, 1.0, 1.0), 1.0 - dirt) * tone[..., None]), height, roughness


@surface(0.50)
def painted_metal(random):
    peel = noise(random, 70, 190, 0.5)
    dents = noise(random, 3, 10)
    fine = noise(random, 250, 500, 0.0)
    chips, chip = random_spots(random, 170, (0.0006, 0.0040), 0.005, 5.0)
    chips = smooth_step(0.05, 0.30, chips)
    lip = blurred(chips, 1.5) * (1.0 - chips)
    grit, _ = random_spots(random, 500, (0.0007, 0.0016))
    marks = scratches(random, 90, 0.10, 0.0003)
    dust = smooth_step(0.35, 0.9, noise(random, 3, 40, 1.0, 2.5))
    bare = random.uniform(0.35, 1.5, 170)[chip]
    height = 0.000050 * peel + 0.0004 * dents + 0.000002 * fine - 0.00009 * chips
    height += 0.00005 * smooth_step(0.0, 1.0, grit) - 0.000008 * marks
    tone = 1.0 + 0.05 * (noise(random, 2, 12) - 0.5) + 0.09 * dust + 0.10 * marks + 0.10 * lip
    tone = mix_tone(tone, bare, chips)
    roughness = 0.32 + 0.06 * (peel - 0.5) + 0.13 * dust + 0.14 * marks + 0.28 * chips
    return neutral(tone), height, roughness


@surface(0.15)
def brushed_metal(random):
    lines = noise(random, 60, 480, 0.15, 90.0)
    broad = noise(random, 14, 120, 0.5, 60.0)
    short = noise(random, 120, 480, 0.1, 22.0)
    deep = smooth_step(0.70, 0.95, noise(random, 60, 400, 0.3, 45.0))
    smudges = smooth_step(0.45, 0.85, noise(random, 3, 24, 1.2))
    marks = scratches(random, 60, 0.12, 0.0003)
    height = 0.000013 * lines + 0.000009 * short - 0.000016 * deep - 0.000006 * marks
    tone = 1.0 + 0.16 * (lines - 0.5) + 0.12 * (broad - 0.5) + 0.12 * (short - 0.5) - 0.12 * deep
    tone = tone - 0.05 * smudges + 0.06 * marks
    roughness = 0.34 + 0.12 * (lines - 0.5) + 0.12 * (broad - 0.5) + 0.12 * deep + 0.07 * smudges
    return neutral(tone), height, roughness


@surface(0.20)
def cast_metal(random):
    sand = noise(random, 45, 260, 0.9)
    lumps = noise(random, 6, 50, 1.3)
    nodules, _ = random_spots(random, 900, (0.0015, 0.0055), 0.004)
    pits, _ = random_spots(random, 1300, (0.0010, 0.0050), 0.008)
    pits = smooth_step(0.0, 0.7, pits)
    height = 0.00035 * sand + 0.0007 * lumps + 0.00016 * np.sqrt(nodules) - 0.00030 * pits
    height = blurred(height, 0.8)
    level = spread(height)
    # Hands and tools rub the bumps, dust and rust stay in the hollows.
    rubbed = smooth_step(0.50, 0.75, level)
    rust = smooth_step(0.55, 0.80, noise(random, 4, 120, 0.9)) * (1.0 - rubbed)
    tone = 0.85 + 0.30 * rubbed + 0.25 * (noise(random, 100, 480, 0.2) - 0.5)
    color = mix((1.0, 1.0, 1.0), (1.18, 0.86, 0.64), 0.55 * rust) * tone[..., None]
    return neutral(color * hollows(level, 5.0, 1.6)), height, 0.74 - 0.18 * rubbed + 0.14 * rust


@surface(1.0)
def dirty_steel(random):
    """Under the frame: rust and brake dust in brown layers, then grease and water marks."""
    pitted = noise(random, 40, 420, 0.7)
    dust = smooth_step(0.30, 0.72, noise(random, 4, 260, 1.1))
    runs = smooth_step(0.45, 0.80, noise(random, 14, 200, 0.8, 14.0)) * smooth_step(0.3, 0.6, noise(random, 3, 12))
    grease = smooth_step(0.50, 0.82, noise(random, 5, 160, 1.1, 2.2)) * (0.6 + 0.4 * noise(random, 30, 300, 0.7))
    splashes, _ = random_spots(random, 1500, (0.0006, 0.0050), 0.006, 4.0)
    splashes = smooth_step(0.0, 0.35, splashes)
    chips, _ = random_spots(random, 700, (0.0006, 0.0040), 0.006, 3.0)
    chips = smooth_step(0.0, 0.3, chips)
    color = mix((0.60, 0.57, 0.55), (1.10, 0.86, 0.66), dust)
    color = mix(color, (1.45, 0.98, 0.62), 0.45 * smooth_step(0.62, 0.85, noise(random, 6, 300, 0.8)))
    color = mix(color, (1.42, 1.28, 1.12), 0.40 * runs)
    color = mix(color, (1.35, 1.20, 1.02), 0.55 * splashes)
    color = mix(color, (0.42, 0.36, 0.32), 0.8 * chips)
    color = mix(color, (0.30, 0.27, 0.25), 0.80 * grease) * (0.75 + 0.5 * pitted)[..., None]
    crust = noise(random, 60, 480, 0.4)
    height = 0.00022 * pitted + 0.00035 * dust * crust - 0.00025 * chips + 0.00035 * blurred(grease, 3.0)
    roughness = 0.76 + 0.12 * dust + 0.05 * splashes - 0.42 * grease + 0.08 * (pitted - 0.5)
    return neutral(color), blurred(height, 0.6), roughness


@surface(0.40)
def galvanised_steel(random):
    """Zinc crystals of 5 to 30 mm, long and angular, each one turned its own way."""
    count = 1000
    points = random.random((count, 2))
    # Neighbours grow in nearly the same direction, in fans.
    flow = noise(random, 2, 7, 0.5)[(points[:, 1] * SIDE).astype(int), (points[:, 0] * SIDE).astype(int)]
    heading = 7.0 * flow + random.normal(0.0, 0.35, count)
    stretch = random.uniform(1.4, 4.5, count)
    u = U + (noise(random, 12, 200, 0.9) - 0.5) * 0.0015
    places = np.stack([u, V], axis=-1).reshape(-1, 2) % 1.0
    _, near = cKDTree(points, boxsize=1.0).query(places, k=14, workers=-1)
    offset = places[:, None, :] - points[near]
    offset -= np.round(offset)
    along = offset[..., 0] * np.cos(heading[near]) + offset[..., 1] * np.sin(heading[near])
    across = offset[..., 1] * np.cos(heading[near]) - offset[..., 0] * np.sin(heading[near])
    # Straight edges come from this norm, round ones from the usual distance.
    reach = np.abs(along) / stretch[near] + np.abs(across) * 1.3 + 0.25 * np.hypot(along, across)
    best = reach.argmin(axis=1)[:, None]
    crystal = np.take_along_axis(near, best, 1).reshape(SIDE, SIDE)
    across = np.take_along_axis(across, best, 1).reshape(SIDE, SIDE)
    shade = random.normal(0.0, 1.0, count).clip(-1.6, 2.4)[crystal]
    tilt = random.normal(0.0, 0.010, (count, 2))[crystal]
    ribs = np.sin(across * 2.0 * np.pi * 190.0 + 6.0 * noise(random, 10, 60)) * smooth_step(0.0, 1.0, shade)
    clouds = noise(random, 3, 60, 1.2)
    grain = noise(random, 120, 480, 0.2)
    white, _ = random_spots(random, 260, (0.001, 0.007), 0.012, 3.0)
    white = smooth_step(0.0, 0.6, white) * 0.5
    tone = 1.0 + 0.17 * shade + 0.03 * ribs + 0.08 * (clouds - 0.5) + 0.08 * (grain - 0.5) + 0.25 * white
    # The tilt of a crystal is a slope, so its height is taken around the crystal itself.
    local_u, local_v = U - points[crystal, 0], V - points[crystal, 1]
    local_u, local_v = local_u - np.round(local_u), local_v - np.round(local_v)
    height = 0.40 * 0.25 * blurred(tilt[..., 0] * local_u + tilt[..., 1] * local_v, 0.8)
    height += 0.000010 * grain + 0.00012 * noise(random, 5, 40, 1.3)
    roughness = 0.46 - 0.055 * shade + 0.10 * (clouds - 0.5) + 0.25 * white + 0.05 * (grain - 0.5)
    return neutral(tone), height, roughness


@surface(0.10)
def perforated_sheet(random):
    """Holes of 2.8 mm every 5 mm. The bottom of the holes is nearly black."""
    row, column = np.divmod(np.arange(400), 20)
    centres = (np.stack([column, row], axis=-1) + 0.5) / 20.0
    holes, _ = spots(centres, 0.0160)
    hole = smooth_step(0.08, 0.22, holes)
    rim = smooth_step(0.0, 0.10, holes) * (1.0 - hole)
    peel = noise(random, 25, 90, 0.5)
    dust = noise(random, 4, 60, 1.0)
    marks = scratches(random, 50, 0.14, 0.0005)
    tone = 1.0 + 0.08 * (dust - 0.5) + 0.04 * (noise(random, 150, 480, 0.1) - 0.5) + 0.08 * marks
    tone = mix_tone(tone * (1.0 - 0.10 * rim), 0.05, hole)
    height = -0.0005 * blurred(smooth_step(0.0, 0.30, holes), 1.0) + 0.000012 * peel - 0.000003 * marks
    roughness = mix_tone(0.42 + 0.12 * (dust - 0.5) + 0.12 * marks, 0.85, hole)
    return neutral(tone), height, roughness


@surface(1.60)
def ribbed_sheet(random):
    """Eight ribs, 22 mm high every 200 mm, with two small grooves between them."""
    place = np.abs((U * 8.0) % 1.0 - 0.5) * 2.0
    rib = 1.0 - smooth_step(0.20, 0.40, place)
    grooves = 1.0 - smooth_step(0.0, 0.05, np.abs(place - 0.76))
    bulges = noise(random, 3, 9, 0.5)
    runs = noise(random, 20, 260, 0.8, 16.0)
    dirt = smooth_step(0.25, 0.95, noise(random, 4, 220, 1.0, 7.0))
    beside = smooth_step(0.40, 0.44, place) * (1.0 - smooth_step(0.44, 0.62, place))
    dirt = np.clip(dirt * (0.55 + 0.45 * (1.0 - rib)) + 0.40 * beside * runs, 0.0, 1.0)
    specks, _ = random_spots(random, 1600, (0.0005, 0.0026), 0.003, 3.0)
    specks = smooth_step(0.0, 0.5, specks)
    tone = 1.06 + 0.26 * (runs - 0.5) - 0.38 * dirt - 0.22 * specks + 0.06 * rib
    color = mix((1.0, 1.0, 1.0), (1.0, 0.93, 0.83), dirt) * tone[..., None]
    height = 0.022 * rib + 0.0025 * grooves + 0.004 * bulges + 0.00015 * noise(random, 80, 400, 0.3)
    return neutral(color), blurred(height, 1.2), 0.50 + 0.10 * (runs - 0.5) + 0.22 * dirt


@surface(1.0)
def composite_panel(random):
    """Gel coat: a long wave from the mould, the faint print of the glass cloth, and washing marks."""
    wave = noise(random, 4, 22, 1.2)
    weave = np.cos(2.0 * np.pi * 128.0 * U) * np.cos(2.0 * np.pi * 128.0 * V)
    weave = weave * smooth_step(0.35, 0.65, noise(random, 3, 16))
    peel = noise(random, 60, 200, 0.4)
    runs = noise(random, 25, 220, 0.8, 12.0)
    film = noise(random, 3, 50, 1.2)
    hairlines = scratches(random, 500, 0.06, 0.0002)
    stars, _ = random_spots(random, 160, (0.0005, 0.0016), 0.002, 3.0)
    stars = smooth_step(0.0, 0.5, stars)
    height = 0.0007 * wave + 0.000008 * weave + 0.000055 * peel - 0.00005 * stars
    tone = 1.0 + 0.06 * (film - 0.5) + 0.07 * (runs - 0.5) + 0.03 * hairlines - 0.25 * stars
    roughness = 0.28 + 0.12 * (film - 0.5) + 0.07 * (runs - 0.5) + 0.08 * hairlines + 0.2 * stars
    return neutral(tone), height, roughness


@surface(0.15)
def anodised_aluminium(random):
    """Even satin grain without direction, and the faint lines of the extrusion."""
    grain = noise(random, 230, 500, 0.0)
    lines = noise(random, 20, 420, 0.5, 200.0)
    dents, _ = random_spots(random, 14, (0.004, 0.010), 0.002)
    marks = scratches(random, 24, 0.10, 0.0004)
    clouds = noise(random, 3, 20, 1.1)
    height = 0.0000016 * grain + 0.000005 * lines - 0.000025 * smooth_step(0.0, 1.0, dents) - 0.000006 * marks
    tone = 1.0 + 0.05 * (grain - 0.5) + 0.05 * (lines - 0.5) + 0.03 * (clouds - 0.5) - 0.24 * marks
    roughness = 0.35 + 0.10 * (grain - 0.5) + 0.05 * (lines - 0.5) + 0.07 * (clouds - 0.5) + 0.10 * marks
    return neutral(tone), height, roughness


@surface(0.16)
def grooved_aluminium(random):
    """Extruded floor plates: a groove 1.5 mm deep every 8 mm along v."""
    place = np.abs((U * 20.0) % 1.0 - 0.5) * 2.0
    ridge = 1.0 - smooth_step(0.48, 0.74, place)
    bottom = smooth_step(0.66, 0.84, place)
    lines = noise(random, 60, 480, 0.2, 80.0)
    dirt = bottom * (0.55 + 0.60 * noise(random, 12, 200, 0.8, 3.0))
    marks = scratches(random, 320, 0.05, 0.0004) * ridge
    trodden = noise(random, 3, 40, 1.1)
    fine_ribs = 0.5 + 0.5 * np.cos(2.0 * np.pi * 120.0 * U)
    tone = 0.92 + 0.10 * (lines - 0.5) + 0.12 * ridge + 0.14 * marks + 0.08 * (trodden - 0.5)
    color = mix(np.ones(3), (0.92, 0.84, 0.74), dirt.clip(0.0, 1.0)) * (tone * (1.0 - 0.66 * dirt))[..., None]
    height = 0.0015 * ridge + 0.000035 * fine_ribs * ridge + 0.000006 * lines - 0.000012 * marks
    roughness = 0.32 + 0.08 * (lines - 0.5) + 0.40 * dirt + 0.10 * marks + 0.08 * (trodden - 0.5)
    return neutral(color), blurred(height, 0.9), roughness


@surface(0.20)
def worn_steel(random):
    """Bare steel rubbed by other steel: crossed scratches, pits and heat stains."""
    marks = np.maximum(scratches(random, 2600, 0.12, 0.0003), 0.7 * scratches(random, 5000, 0.04, 0.0002))
    deep = scratches(random, 70, 0.16, 0.0008)
    pits, _ = random_spots(random, 700, (0.0008, 0.0050), 0.008, 4.0)
    pits = smooth_step(0.0, 0.4, pits)
    heat = noise(random, 2, 14, 1.0)
    stains = noise(random, 5, 90, 1.1)
    color = mix((0.98, 1.0, 1.03), (1.03, 0.99, 0.93), smooth_step(0.15, 0.85, heat))
    tone = 0.96 + 0.14 * marks + 0.10 * (stains - 0.5) - 0.10 * deep - 0.40 * pits
    height = -0.000006 * marks - 0.000020 * deep - 0.00006 * pits + 0.000010 * noise(random, 30, 200, 0.6)
    height = height + 0.00008 * noise(random, 3, 12)
    roughness = 0.24 + 0.16 * marks + 0.12 * deep + 0.18 * (stains - 0.5) + 0.35 * pits
    return neutral(color * tone[..., None]), height, roughness


@surface(0.03)
def wire_braid(random):
    """Flat strands of 1.5 mm that cross at 45 degrees, each one of six wires, with grease between."""
    first, second = (U + V) * 14.0, (U - V) * 14.0

    def strand(across, along, goes_first):
        parity = np.floor(across) + (0.0 if goes_first else 1.0)
        over = 0.5 + 0.5 * np.cos(np.pi * (along - 0.5 + parity))
        place = across % 1.0
        wires = np.abs(np.sin(np.pi * (place * 6.0 + 0.25 * np.sin(np.pi * along))))
        body = smooth_step(0.0, 0.16, np.minimum(place, 1.0 - place))
        return body * (0.30 + 0.55 * over + 0.15 * np.sqrt(wires)), wires

    one, one_wires = strand(first, second, True)
    other, other_wires = strand(second, first, False)
    top = np.maximum(one, other)
    wires = np.where(one > other, one_wires, other_wires)
    numbers = np.where(one > other, np.floor(first) % 28, 28 + np.floor(second) % 28).astype(int)
    # Strands meet themselves again after half a turn of the texture, hence the 14.
    tones = random.lognormal(0.0, 0.08, 28)[(numbers % 14) + 14 * (numbers >= 28)]
    grease = np.clip(
        1.0 - smooth_step(0.25, 0.75, top) + 0.5 * smooth_step(0.55, 0.8, noise(random, 3, 30)), 0.0, 1.0
    )
    tone = tones * (0.62 + 0.55 * wires) * (0.35 + 0.75 * top) * (1.0 - 0.55 * grease)
    roughness = 0.34 + 0.06 * (1.0 - wires) + 0.42 * grease
    return neutral(tone), 0.00055 * blurred(top, 1.0), roughness


@surface(0.80)
def dusty_paint(random):
    """Paint under the dry brown film of the brakes. The film is what gives the colour."""
    clouds = noise(random, 3, 120, 1.2)
    speckle = noise(random, 120, 480, 0.2)
    crust = noise(random, 40, 300, 0.7)
    runs = smooth_step(0.48, 0.85, noise(random, 18, 200, 0.8, 12.0)) * smooth_step(0.35, 0.65, noise(random, 2, 8))
    rubbed = smooth_step(0.60, 0.72, 0.6 * noise(random, 4, 40, 1.1) + 0.4 * noise(random, 30, 300, 0.7))
    drops, _ = random_spots(random, 900, (0.0006, 0.0036), 0.004, 3.0)
    drops = smooth_step(0.0, 0.5, drops)
    color = mix((0.76, 0.72, 0.68), (1.28, 1.20, 1.08), clouds) * (0.86 + 0.28 * speckle)[..., None]
    color = mix(color, (1.34, 1.24, 1.10), 0.60 * runs)
    color = mix(color, (0.72, 0.68, 0.66), 0.50 * drops)
    color = mix(color, (0.55, 0.60, 0.68), 0.75 * rubbed)
    height = 0.00040 * crust * (1.0 - 0.8 * rubbed) + 0.00012 * speckle - 0.00012 * drops
    height = height + 0.0012 * noise(random, 3, 14)
    roughness = 0.86 + 0.08 * (speckle - 0.5) + 0.06 * runs - 0.34 * rubbed
    return neutral(color), blurred(height, 0.6), roughness


@surface(0.60)
def old_paint(random):
    """Many coats brushed on cast iron, with chips down to the rust, which stains what is under."""
    peel = noise(random, 40, 160, 0.6)
    brush = noise(random, 40, 260, 0.6, 9.0)
    lumps = noise(random, 6, 40, 1.2)
    outline, chip = random_spots(random, 75, (0.0025, 0.0150), 0.010, 2.0)
    chips = smooth_step(0.12, 0.22, outline)
    # An older coat shows around the bare iron.
    older = smooth_step(0.0, 0.06, outline) * (1.0 - chips)
    pinholes, _ = random_spots(random, 500, (0.0006, 0.0020), 0.003, 3.0)
    pinholes = smooth_step(0.0, 0.4, pinholes)
    lip = blurred(chips + 0.5 * older, 2.0) * (1.0 - smooth_step(0.0, 0.06, outline))
    stains = smeared(chips * random.uniform(0.2, 1.0, 75)[chip] + 0.25 * pinholes, 0.07)
    stains = np.clip(7.0 * blurred(stains, 1.5) * (0.5 + noise(random, 30, 200, 0.6, 8.0)), 0.0, 1.0) * (
        1.0 - chips
    )
    grime = smooth_step(0.40, 0.85, noise(random, 3, 120, 1.1, 2.5))
    rust = mix((0.62, 0.36, 0.22), (0.26, 0.17, 0.13), noise(random, 40, 400, 0.6))
    color = np.ones((SIDE, SIDE, 3)) * (1.04 + 0.10 * (brush - 0.5) + 0.08 * (lumps - 0.5))[..., None]
    color = mix(color, (0.76, 0.70, 0.62), 0.60 * grime)
    color = mix(color, (0.90, 0.52, 0.28), 0.75 * stains)
    color = mix(color, (1.12, 1.08, 1.0), 0.6 * older)
    color = mix(mix(color, (0.42, 0.28, 0.20), 0.8 * pinholes), rust, chips)
    height = 0.00016 * peel + 0.00010 * brush + 0.0009 * lumps + 0.00012 * lip - 0.00025 * older
    height = height - chips * (0.00055 - 0.00025 * noise(random, 60, 400, 0.6)) - 0.00015 * pinholes
    roughness = 0.52 + 0.10 * (brush - 0.5) + 0.10 * grime + 0.12 * stains + 0.12 * older + 0.36 * chips
    return neutral(color), blurred(height, 0.6), roughness


# Buildings.


@surface(2.40)
def limestone_blocks(random):
    rows = np.cumsum([0.0, 0.150, 0.175, 0.150, 0.190, 0.160])
    joints = running_joints(random, 6, 4, 0.45)
    u, v = uneven(random, 0.0045, 5, 260, 1.4)
    to_edge, block, _ = blocks(rows, joints, 0.007, u, v)
    stone = smooth_step(0.0014, 0.0032, to_edge)
    worn_edge = stone * (1.0 - smooth_step(0.003, 0.007, to_edge))
    grain = noise(random, 90, 480, 0.4)
    dressed = noise(random, 60, 330, 0.4, 0.35) * smooth_step(0.3, 0.6, noise(random, 5, 30))
    shells, _ = random_spots(random, 1500, (0.0006, 0.0040), 0.007, 3.0)
    shells = smooth_step(0.0, 0.5, shells)
    broken, _ = random_spots(random, 26, (0.006, 0.016), 0.03)
    broken = smooth_step(0.0, 0.5, broken) * worn_edge
    face = random.uniform(-1.0, 1.0, 24)[block]
    height = stone * (0.0060 + 0.0009 * face) + 0.0018 * noise(random, 8, 90, 1.2)
    height += stone * (0.0011 * dressed - 0.0022 * shells - 0.0035 * broken) + 0.0007 * grain
    palette = np.asarray([(1.02, 1.0, 0.95), (1.0, 0.97, 0.92), (1.06, 1.0, 0.90), (0.95, 0.94, 0.92)])
    tint = palette[random.integers(0, 4, 24)] * random.uniform(0.90, 1.08, (24, 1))
    veins = smooth_step(0.55, 0.85, noise(random, 8, 120, 1.0, 0.25))
    soot = smooth_step(0.50, 0.85, noise(random, 3, 90, 1.2, 1.6))
    color = tint[block] * (0.88 + 0.24 * grain - 0.10 * veins - 0.35 * shells)[..., None]
    color = (
        mix((0.90, 0.86, 0.78), color, stone) * (1.0 - 0.10 * (1.0 - smooth_step(0.0, 0.006, to_edge)))[..., None]
    )
    color = mix(color, (0.58, 0.55, 0.51), 0.42 * soot)
    return neutral(color), blurred(height, 0.6), 0.88 + 0.08 * (grain - 0.5) + 0.04 * soot


@surface(2.50)
def render_wall(random):
    grain = noise(random, 110, 480, 0.35)
    floated = noise(random, 14, 160, 1.0, 0.6)
    waves = noise(random, 3, 14)
    crack = cracks(random, 9, 0.0011) * smooth_step(0.56, 0.66, noise(random, 2, 7))
    pores, _ = random_spots(random, 1800, (0.0005, 0.0018), 0.002)
    pores = smooth_step(0.0, 0.5, pores)
    height = 0.0011 * grain + 0.0022 * floated + 0.006 * waves - 0.0012 * pores - 0.0015 * crack
    clouds = noise(random, 3, 60, 1.3)
    runs = smooth_step(0.50, 0.85, noise(random, 16, 160, 0.9, 9.0)) * smooth_step(0.4, 0.7, noise(random, 2, 9))
    tone = 1.0 + 0.18 * (clouds - 0.5) + 0.20 * (grain - 0.5) + 0.12 * (floated - 0.5)
    tone = tone - 0.20 * runs - 0.35 * crack - 0.12 * pores
    color = mix((1.0, 1.0, 1.0), (0.98, 0.94, 0.86), smooth_step(0.4, 0.8, clouds)) * tone[..., None]
    return neutral(color), blurred(height, 0.6), 0.90 + 0.08 * (grain - 0.5)


@surface(2.40)
def concrete_wall(random):
    """Two plywood sheets of 1.2 x 2.4 m, their joints and their tie holes."""
    u, v = uneven(random, 0.0012, 4, 40)
    to_joint, sheet, _ = blocks(np.asarray([0.0]), [[0.0, 0.5]], 0.02, u, v)
    joint = 1.0 - smooth_step(0.0004, 0.0016, to_joint)
    leak = (1.0 - smooth_step(0.0, 0.016, to_joint)) * noise(random, 6, 90)
    ties, _ = spots(np.asarray([(a, b) for a in (0.125, 0.375, 0.625, 0.875) for b in (0.16, 0.5, 0.84)]), 0.0062)
    tie = smooth_step(0.0, 0.35, ties)
    grain = noise(random, 120, 480, 0.3)
    plywood = noise(random, 50, 300, 0.5, 14.0)
    bubbles, _ = random_spots(random, 1700, (0.0005, 0.0032), 0.0015, 5.0)
    bubble = smooth_step(0.0, 0.55, bubbles)
    clouds = noise(random, 3, 80, 1.3)
    mottles = smooth_step(0.45, 0.75, noise(random, 9, 160, 1.0))
    runs = smooth_step(0.52, 0.85, noise(random, 24, 200, 0.8, 14.0)) * smooth_step(0.4, 0.7, noise(random, 2, 8))
    tone = np.asarray([0.98, 1.03])[sheet] + 0.24 * (clouds - 0.5) + 0.12 * (grain - 0.5) + 0.08 * (plywood - 0.5)
    tone = tone - 0.08 * mottles - 0.20 * leak - 0.16 * runs - 0.42 * bubble - 0.30 * joint - 0.42 * tie
    color = mix((1.0, 0.99, 0.96), (0.98, 0.95, 0.89), clouds) * tone[..., None]
    height = 0.00030 * grain + 0.00022 * plywood + 0.0030 * noise(random, 2, 8) - 0.0022 * bubble
    height += 0.0014 * joint * smooth_step(0.4, 0.6, noise(random, 10, 60)) - 0.0008 * joint - 0.009 * tie
    return neutral(color), blurred(height, 0.6), 0.80 + 0.10 * (grain - 0.5) + 0.08 * leak + 0.08 * bubble


@surface(2.0)
def roof_tiles(random):
    """Canal tiles: covers every 222 mm over channels, a row every 333 mm. The slope goes down to +v."""
    columns, courses = 9, 6
    column_edges = np.arange(columns) / columns
    u, v = uneven(random, 0.004, 5, 60)

    def tiles(shift):
        ends = (np.arange(courses) + random.uniform(-0.09, 0.09, (columns, courses))) / courses
        ends = ends + random.uniform(0.0, 1.0, (columns, 1)) * 0.35 / courses
        # The tiles follow v, so both directions are swapped.
        _, tile, down = blocks(column_edges, ends, 0.01, v, (u + shift) % 1.0)
        moves = random.uniform(-1.0, 1.0, (3, columns * courses))[:, tile]
        across = ((u + shift) * columns) % 1.0 - 0.5
        across = across + 0.030 * moves[0] + 0.05 * moves[1] * (down - 0.5)
        return tile, down, across, moves[2]

    tile, down, across, lift = tiles(0.0)
    channel, channel_down, channel_across, channel_lift = tiles(0.5 / columns)
    half_width = 0.315 + 0.065 * down
    arch = np.sqrt(np.maximum(1.0 - (across / half_width) ** 2, 0.0))
    cover = np.where(np.abs(across) < half_width, 0.018 + 0.058 * arch + 0.016 * down + 0.004 * lift, -1.0)
    bowl = -0.050 * np.sqrt(np.maximum(1.0 - (channel_across / 0.46) ** 2, 0.0))
    channel_height = bowl + 0.012 * channel_down + 0.003 * channel_lift
    is_cover = cover > channel_height
    height = np.where(is_cover, cover, channel_height)
    number = np.where(is_cover, tile, columns * courses + channel)
    count = 2 * columns * courses
    palette = np.asarray(
        [(1.15, 0.92, 0.78), (1.05, 0.98, 0.90), (1.25, 1.10, 0.95), (0.80, 0.78, 0.78), (0.98, 0.78, 0.66)]
    )
    tint = palette[random.integers(0, 5, count)] * random.lognormal(0.0, 0.10, (count, 1))
    grain = noise(random, 60, 480, 0.4)
    old = smooth_step(0.46, 0.70, noise(random, 5, 160, 1.0) + 0.10 * (random.random(count)[number] - 0.5))
    lichen = smooth_step(0.60, 0.70, noise(random, 10, 200, 0.9))
    color = tint[number] * (0.78 + 0.44 * grain)[..., None]
    color = mix(color, (0.60, 0.60, 0.60), 0.50 * old)
    color = mix(color, (1.12, 1.18, 1.02), 0.45 * lichen)
    lip = np.where(is_cover, down, channel_down)
    color = color * (0.70 + 0.30 * smooth_step(0.0, 0.10, lip))[..., None]
    color = color * np.where(is_cover, 1.0, 0.78)[..., None] * hollows(height / 0.10, 14.0, 0.9)
    height = blurred(height, 1.1) + 0.0012 * grain + 0.0012 * lichen
    return neutral(color), height, 0.86 + 0.08 * old + 0.05 * (grain - 0.5)


def wood_grain(random, board, along_boards, boards, bend=0.0):
    """Growth rings cut lengthwise, from 0 to 1 for the late wood, and the fibres. Each board comes
    from another place of the tree. The rings go around where `bend` rises."""
    moves = random.random((3, boards))[:, board]
    # Two slow noises read elsewhere for each board, then cut in rings.
    slow = noise(random, 2, 14, 1.4, 7.0)
    rows = ((V + moves[0]) * SIDE).astype(int) % SIDE
    columns = ((U + moves[1]) * SIDE).astype(int) % SIDE
    rings = slow[rows, columns] * 7.0 + (along_boards - 0.5) * (3.0 + 5.0 * moves[2]) + bend
    late = (rings % 1.0) ** 2.2
    late = late * (1.0 - smooth_step(0.90, 1.0, rings % 1.0))
    return late, noise(random, 90, 480, 0.3, 28.0)


@surface(1.20)
def wood_planks(random):
    """Eight planks of 150 mm along v, with the grain, knots and 3 mm gaps."""
    column_edges = np.arange(8) / 8.0
    ends = random.random((8, 1))
    to_edge, board, _ = blocks(column_edges, ends, 0.006, V, U)
    gap = 1.0 - smooth_step(0.0008, 0.0021, to_edge)
    worn_edge = 1.0 - smooth_step(0.0015, 0.0055, to_edge)
    knots = random.random((11, 2))
    knots[:, 0] = (random.integers(0, 8, 11) + random.uniform(0.25, 0.75, 11)) / 8.0
    sizes = random.uniform(0.005, 0.011, 11)
    knot, _ = spots(knots, sizes, *uneven(random, 0.004, 20, 90))
    around, _ = spots(knots, 4.0 * sizes, *uneven(random, 0.030, 8, 60))
    knot = smooth_step(0.0, 0.45, knot)
    late, fibres = wood_grain(random, board, (U * 8.0) % 1.0, 8, 2.6 * around)
    splits = smooth_step(0.80, 0.93, noise(random, 30, 260, 0.6, 26.0))
    stains = noise(random, 3, 50, 1.2, 2.0)
    shade = random.uniform(0.88, 1.12, 8)[board]
    tone = shade * (1.0 - 0.30 * late) * (0.82 + 0.36 * fibres) * (0.88 + 0.24 * stains)
    tone = tone * (1.0 - 0.45 * knot) * (1.0 - 0.40 * splits) * (1.0 - 0.86 * gap) * (1.0 - 0.12 * worn_edge)
    color = mix((1.0, 1.0, 1.0), (1.05, 0.95, 0.85), late) * tone[..., None]
    height = 0.00025 * late + 0.00030 * fibres - 0.0007 * splits - 0.0011 * worn_edge - 0.006 * gap
    height = height + 0.0008 * random.uniform(-1.0, 1.0, 8)[board] + 0.0003 * knot
    roughness = 0.72 + 0.10 * (fibres - 0.5) - 0.10 * late + 0.12 * splits + 0.15 * gap
    return neutral(color), blurred(height, 0.6), roughness


@surface(1.40)
def brick_wall(random):
    """Bricks of 220 x 60 mm with joints of 10 to 13 mm: six per row, twenty rows."""
    u, v = uneven(random, 0.0045, 10, 220, 0.9)
    joints = running_joints(random, 20, 6, 0.06)
    to_edge, brick, _ = blocks(np.arange(20) / 20.0, joints, 0.009, u, v)
    face = smooth_step(0.0034, 0.0058, to_edge)
    grain = noise(random, 80, 480, 0.35)
    sand = noise(random, 160, 480, 0.1)
    palette = np.asarray(
        [(1.12, 0.95, 0.90), (1.0, 0.92, 0.90), (1.22, 1.08, 1.0), (0.80, 0.77, 0.80), (1.08, 0.86, 0.80)]
    )
    tint = palette[random.choice(5, 120, p=(0.30, 0.28, 0.17, 0.08, 0.17))] * random.lognormal(0.0, 0.09, (120, 1))
    fired = smooth_step(0.45, 0.8, noise(random, 14, 90, 0.9))
    chips, _ = random_spots(random, 700, (0.0010, 0.0065), 0.008, 3.0)
    chips = smooth_step(0.0, 0.4, chips) * face
    bloom = smooth_step(0.58, 0.85, noise(random, 4, 160, 1.0))
    color = tint[brick] * (0.78 + 0.44 * grain - 0.16 * fired - 0.22 * chips)[..., None]
    mortar = np.asarray((1.32, 1.52, 1.62)) * (0.80 + 0.40 * sand)[..., None]
    color = mix(mortar, color, face)
    color = mix(color, (1.30, 1.38, 1.42), 0.25 * bloom)
    tilt = random.uniform(-1.0, 1.0, 120)[brick]
    height = face * (0.0050 + 0.0010 * tilt) + 0.0009 * grain + 0.0006 * sand - 0.0022 * chips
    height = height + 0.0014 * noise(random, 10, 90, 1.0)
    return neutral(color), blurred(height, 0.6), 0.86 + 0.08 * (grain - 0.5) + 0.05 * (1.0 - face)


@surface(0.60)
def painted_wood(random):
    """Several coats over the grain, which cracked along it and left bare wood here and there."""
    late, fibres = wood_grain(random, np.zeros((SIDE, SIDE), dtype=int), 0.5 - 0.5 * np.cos(2.0 * np.pi * U), 1)
    brush = noise(random, 50, 300, 0.4, 16.0)
    splits = smooth_step(0.80, 0.92, noise(random, 30, 300, 0.6, 45.0))
    splits = splits * smooth_step(0.45, 0.70, noise(random, 4, 14, 1.0, 2.0))
    flakes = 0.45 * noise(random, 5, 18, 0.8, 1.6) + 0.55 * noise(random, 16, 330, 0.8, 7.0) + 0.03 * late
    flaked = smooth_step(0.712, 0.722, flakes + 0.06 * splits)
    lip = blurred(flaked, 2.0) * (1.0 - flaked)
    dirt = smooth_step(0.4, 0.85, noise(random, 3, 80, 1.1, 2.0))
    paint = 1.0 + 0.10 * (brush - 0.5) - 0.12 * dirt - 0.40 * splits - 0.12 * lip
    wood = (0.62 - 0.18 * late) * (0.75 + 0.5 * fibres)
    color = mix((1.0, 1.0, 1.0), (1.0, 0.92, 0.82), flaked) * mix_tone(paint, wood, flaked)[..., None]
    height = 0.00016 * late + 0.00012 * fibres + 0.00012 * brush * (1.0 - flaked)
    height = height - 0.00030 * flaked - 0.00035 * splits + 0.0006 * noise(random, 3, 12, 1.0, 3.0)
    roughness = mix_tone(0.45 + 0.12 * (brush - 0.5) + 0.14 * dirt + 0.20 * splits, 0.85, flaked)
    return neutral(color), blurred(height, 0.5), roughness


@surface(1.20)
def carved_stone(random):
    """Soft limestone without joints, for what is carved: rain leaves dark runs and lichen on it."""
    grain = noise(random, 90, 480, 0.4)
    worn = noise(random, 8, 90, 1.2)
    chiselled = noise(random, 60, 260, 0.4, 0.3) * smooth_step(0.40, 0.65, noise(random, 3, 14))
    shells, _ = random_spots(random, 3200, (0.0005, 0.0019), 0.005, 2.0)
    shells = smooth_step(0.0, 0.5, shells)
    veins = smooth_step(0.55, 0.85, noise(random, 6, 90, 1.0, 0.3))
    wet = noise(random, 2, 8)
    # Water starts at the bumps, and leaves a line that fades downwards.
    runs = smeared(smooth_step(0.62, 0.90, noise(random, 10, 130, 0.9)), 0.13)
    runs = (
        smooth_step(0.03, 0.24, blurred(runs, 1.0))
        * (0.3 + 0.9 * wet)
        * (0.7 + 0.6 * noise(random, 40, 300, 0.5))
    )
    lichen, _ = random_spots(random, 90, (0.003, 0.018), 0.030, 2.0)
    lichen = smooth_step(0.0, 0.5, lichen) * smooth_step(0.40, 0.60, noise(random, 60, 300, 0.4))
    color = mix((1.10, 1.03, 0.91), (1.0, 0.97, 0.91), worn) * (0.86 + 0.28 * grain)[..., None]
    color = mix(color, (1.12, 0.98, 0.74), 0.25 * veins) * (1.0 - 0.35 * shells)[..., None]
    color = mix(color, (0.42, 0.42, 0.41), 0.62 * runs)
    color = mix(color, (0.62, 0.62, 0.52), 0.55 * lichen)
    height = 0.0014 * worn + 0.0006 * grain + 0.0005 * chiselled - 0.0011 * shells + 0.0002 * lichen
    return neutral(color), blurred(height, 0.6), 0.90 + 0.06 * (grain - 0.5) + 0.03 * runs


@surface(0.60)
def terracotta(random):
    """Bare clay of a single tile, where the tiles themselves are modelled."""
    sand = noise(random, 90, 480, 0.35)
    waves = noise(random, 6, 60, 1.2)
    drawn = noise(random, 30, 200, 0.6, 7.0)
    pits, _ = random_spots(random, 900, (0.0006, 0.0032), 0.004, 3.0)
    pits = smooth_step(0.0, 0.5, pits)
    fired = noise(random, 2, 24, 1.1)
    soot = smooth_step(0.42, 0.95, noise(random, 3, 200, 1.0, 1.8))
    lichen, colony = random_spots(random, 46, (0.007, 0.026), 0.024, 1.6)
    lichen = smooth_step(0.0, 0.35, lichen) * smooth_step(0.30, 0.55, noise(random, 50, 300, 0.4))
    kinds = np.asarray([(1.45, 1.75, 1.75), (1.30, 1.45, 0.95), (0.55, 0.70, 0.80)])[random.integers(0, 3, 46)]
    color = mix((0.86, 0.80, 0.78), (1.20, 1.14, 1.05), smooth_step(0.25, 0.75, fired))
    color = color * (0.78 + 0.44 * sand - 0.30 * pits)[..., None]
    color = mix(color, (0.36, 0.45, 0.52), 0.75 * soot)
    color = mix(color, kinds[colony], 0.60 * lichen)
    height = 0.00055 * sand + 0.0010 * waves + 0.00025 * drawn - 0.0008 * pits + 0.0004 * lichen
    return neutral(color), blurred(height, 0.6), 0.88 + 0.08 * (sand - 0.5) + 0.05 * soot


@surface(1.50)
def dirty_skylight(random):
    """Polyester sheet with glass fibres, yellowed, under dust that the rain drew down the slope."""
    fibres, fibre = draw_strokes(random, 9000, 0.030, 0.0004, 1.0)
    fibre_tones = np.append(random.uniform(0.98, 1.05, 9000), 1.0)[fibre]
    yellowed = noise(random, 3, 26, 1.0, 12.0)
    streaks = noise(random, 14, 300, 0.7, 45.0)
    broad = smooth_step(0.35, 0.95, noise(random, 6, 90, 1.0, 26.0))
    lines = smooth_step(0.72, 0.90, noise(random, 30, 260, 0.6, 60.0))
    dust = noise(random, 20, 400, 0.7)
    leaves, _ = random_spots(random, 26, (0.006, 0.014), 0.014)
    leaves = smooth_step(0.0, 0.3, leaves) * smooth_step(0.35, 0.60, noise(random, 30, 200, 0.6))
    color = mix((1.10, 1.09, 1.06), (1.10, 1.02, 0.84), smooth_step(0.15, 0.85, yellowed))
    tone = fibre_tones * (0.84 + 0.32 * streaks) * (1.0 - 0.32 * broad) * (1.0 - 0.42 * lines)
    tone = tone * (0.90 + 0.20 * dust) * (1.0 - 0.30 * leaves)
    height = 0.00008 * blurred(fibres, 0.8) + 0.00010 * dust * broad + 0.0012 * noise(random, 3, 12)
    roughness = 0.56 + 0.12 * (streaks - 0.5) + 0.14 * broad + 0.10 * lines + 0.08 * leaves
    return neutral(color * tone[..., None]), height, roughness
