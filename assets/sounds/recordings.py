"""Cuts real recordings into the sounds of the game, in content-packs/sounds/.

    uv run --with numpy assets/sounds/recordings.py [folder] [output directory]

The recordings are listed in RECORDINGS.md, with their authors and licences. They are read from
content-packs/cache/sound_recordings/, under the names Freesound gives them. Needs ffmpeg.
"""

import subprocess
import sys
import zlib

import numpy as np

from generate import SAMPLE_RATE, SOURCE_DIRECTORY, amplitude, envelope, finish, ringing, write

RECORDINGS_DIRECTORY = SOURCE_DIRECTORY.parents[1] / "content-packs" / "cache" / "sound_recordings"

loops = {}
one_shots = {}


def loop(name):
    return lambda build: loops.setdefault(name, build)


def one_shot(name):
    return lambda build: one_shots.setdefault(name, build)


def read(number, start, seconds, channels=1):
    """`number` is that of the sound on Freesound, or the start of the name of a file."""
    path = next(path for path in RECORDINGS_DIRECTORY.iterdir() if path.name.startswith(f"{number}_"))
    command = ["ffmpeg", "-v", "error", "-ss", str(start), "-i", str(path), "-t", str(seconds)]
    command += ["-ac", str(channels), "-ar", str(SAMPLE_RATE), "-f", "f32le", "-"]
    samples = np.frombuffer(subprocess.run(command, capture_output=True, check=True).stdout, np.float32).astype(float)
    assert len(samples) >= 0.98 * seconds * SAMPLE_RATE * channels, f"{path.name} is too short"
    return samples if channels == 1 else samples.reshape(-1, channels)


def each_side(process):
    def apply(signal, *arguments, **options):
        if signal.ndim == 1:
            return process(signal, *arguments, **options)
        return np.stack([process(side, *arguments, **options) for side in signal.T], axis=1)

    return apply


@each_side
def equalise(signal, points):
    """Points are (frequency in Hz, decibels), joined by straight lines over octaves."""
    padded = np.pad(signal, SAMPLE_RATE // 4, mode="reflect")
    frequencies = np.maximum(np.fft.rfftfreq(len(padded), 1.0 / SAMPLE_RATE), 1.0)
    places, decibels = zip(*points)
    gain = amplitude(np.interp(np.log2(frequencies), np.log2(places), decibels))
    return np.fft.irfft(np.fft.rfft(padded) * gain, len(padded))[SAMPLE_RATE // 4 : -SAMPLE_RATE // 4]


def keep(signal, lowest, highest=20_000.0):
    return equalise(signal, [(lowest / 2, -48), (lowest, 0), (highest, 0), (highest * 2, -48)])


@each_side
def even_out(signal, seconds, amount=1.0):
    """Removes the changes of level slower than `seconds`."""
    length = round(seconds * SAMPLE_RATE)
    window = np.hanning(length) / np.sum(np.hanning(length))
    count = len(signal) + 2 * length
    padded = np.pad(signal**2, length, mode="reflect")
    size = count + length
    power = np.fft.irfft(np.fft.rfft(padded, size) * np.fft.rfft(window, size), size)
    level = np.sqrt(np.maximum(power[length + length // 2 :][: len(signal)], 1e-12))
    return signal * (np.mean(level) / level) ** amount


@each_side
def without_tones(signal, tones, width=45.0):
    """Brings narrow bands down to the level of their surroundings."""
    size, hop = 4096, 1024
    window = np.sqrt(np.hanning(size + 1)[:-1])
    padded = np.pad(signal, size)
    frequencies = np.fft.rfftfreq(size, 1.0 / SAMPLE_RATE)
    result = np.zeros_like(padded)
    for start in range(0, len(padded) - size, hop):
        spectrum = np.fft.rfft(padded[start : start + size] * window)
        magnitude = np.abs(spectrum)
        for frequency in tones:
            distance = np.abs(frequencies - frequency)
            around = np.median(magnitude[(distance > width) & (distance < 4 * width)])
            inside = distance <= width
            spectrum[inside] *= np.minimum(1.0, around / np.maximum(magnitude[inside], 1e-12))
        result[start : start + size] += np.fft.irfft(spectrum, size) * window * hop * 2 / size
    return result[size:-size]


@each_side
def soften_peaks(signal, decibels=13.0):
    """Rounds off what stands out of the average level by more than this."""
    limit = amplitude(decibels) * np.sqrt(np.mean(signal**2))
    return limit * np.tanh(signal / limit)


def seamless(signal, fade_seconds):
    """What follows the end of the loop fades out over its start."""
    fade = round(fade_seconds * SAMPLE_RATE)
    rising = np.sin(np.linspace(0.0, np.pi / 2, fade, endpoint=False))
    falling = np.cos(np.linspace(0.0, np.pi / 2, fade, endpoint=False))
    if signal.ndim == 2:
        rising, falling = rising[:, None], falling[:, None]
    result = signal[:-fade].copy()
    result[:fade] = result[:fade] * rising + signal[-fade:] * falling
    return result


def cut(number, start, seconds, points, channels=1):
    """A passage whose level follows `points`, as in `envelope`."""
    signal = read(number, start, seconds, channels)
    shape = envelope(seconds, points)[: len(signal)]
    return signal * (shape if channels == 1 else shape[:, None])


def slower(signal, factor):
    """Played slower, so also deeper."""
    places = np.arange(round(len(signal) * factor)) / factor
    return np.interp(places, np.arange(len(signal)), signal)


def place(seconds, *parts):
    """Parts are (start in seconds, gain, signal)."""
    result = np.zeros(round(seconds * SAMPLE_RATE))
    for start, gain, signal in parts:
        first = round(start * SAMPLE_RATE)
        kept = signal[: len(result) - first]
        result[first : first + len(kept)] += gain * kept
    return result


def normal(signal):
    return signal / np.max(np.abs(signal))


# Rolling. The two gangways are open on the bogies: the closest to a microphone under the train.


@loop("generic/rolling_low")
def rolling_low(random):
    signal = equalise(read(611184, 4.0, 11.0), [(25, -24), (40, 0), (600, 0), (2400, -16)])
    return seamless(soften_peaks(even_out(signal, 0.8, 0.7)), 2.0)


@loop("generic/rolling_medium")
def rolling_medium(random):
    signal = equalise(read(200457, 70.0, 12.0), [(30, -18), (70, -4), (200, 0), (3000, 0), (8000, -4)])
    return seamless(soften_peaks(even_out(signal, 0.5, 0.8)), 2.0)


@loop("generic/rolling_high")
def rolling_high(random):
    # The bogies that pass one after the other are evened out: a source of the game is a single one.
    passing = keep(read(569650, 6.3, 9.0), 120.0)
    return seamless(soften_peaks(even_out(passing, 0.12)), 1.5)


@loop("generic/flange_squeal")
def flange_squeal(random):
    return seamless(soften_peaks(even_out(keep(read(700035, 1.0, 13.5), 1200.0), 1.0, 0.5)), 1.5)


@loop("generic/brake_rub")
def brake_rub(random):
    return seamless(soften_peaks(even_out(keep(read(237939, 21.4, 6.5), 250.0), 0.4, 0.8)), 1.5)


@loop("generic/brake_squeal")
def brake_squeal(random):
    return seamless(soften_peaks(even_out(keep(read(335037, 25.0, 6.2), 900.0), 0.6, 0.7)), 1.2)


# Axles of a regional train over a joint, with the microphone beside the rail.
AXLE_KNOCKS = [1.452, 1.662, 3.022, 3.242]


def knock(index, seconds=0.2):
    points = [(0, 0), (0.006, 1), (0.05, 0.8), (seconds - 0.01, 0), (seconds, 0)]
    return normal(cut(529791, AXLE_KNOCKS[index] - 0.012, seconds, points))


@one_shot("generic/joint")
def joint(random):
    return equalise(knock(0), [(40, 0), (160, 3), (4000, 0), (12000, -6)])


@one_shot("generic/switch")
def switch(random):
    knocks = place(0.5, (0.0, 1.0, knock(1)), (0.036, 0.85, knock(2)), (0.11, 0.45, knock(3)))
    return equalise(knocks, [(40, 2), (160, 4), (4000, 0), (12000, -6)])


@loop("generic/air_exhaust")
def air_exhaust(random):
    return seamless(even_out(keep(read(56625, 44.4, 4.9), 500.0), 0.5), 0.9)


@loop("generic/air_fill")
def air_fill(random):
    hiss = equalise(read(457294, 9.8, 4.6), [(200, -30), (500, 0), (3000, 0), (9000, -12)])
    return seamless(even_out(hiss, 0.3), 0.9)


@one_shot("generic/emergency_vent")
def emergency_vent(random):
    points = [(0, 0), (0.004, 1), (1.5, 0.8), (2.2, 0)]
    rush = normal(slower(cut(457294, 0.0, 2.2, points), 1.6))
    return rush + 0.5 * ringing(random, len(rush) / SAMPLE_RATE, [(82, 0.07, 0), (210, 0.03, -4)])


@loop("generic/wind")
def wind(random):
    # In Perpignan, gusts of 85 km/h.
    return seamless(soften_peaks(even_out(keep(read(773670, 185.0, 34.0, 2), 50.0), 6.0, 0.5), 11.0), 4.0)


@loop("generic/level_crossing_bell")
def level_crossing_bell(random):
    # The hammer strikes every 37.4 ms: the loop and its fade last a whole number of strikes.
    strike = 0.0374
    return seamless(keep(read(784644, 3.2, 200 * strike), 350.0), 12 * strike)


# Motors of the Z 27500: the departure of a French electric regional train, recorded from a seat. Each loop is
# a passage played at a varying rate, so that the train seems to hold its speed, where only the tones of the
# motor are kept. The speeds, in km/h, come from the pitch of the gears.
DEPARTURE = 760439
DEPARTURE_SPEEDS = [
    (20.0, 20.6), (21.0, 23.1), (22.0, 25.5), (23.0, 28.0), (24.0, 30.0), (25.0, 31.9), (26.0, 34.2), (27.0, 37.0),
    (28.0, 38.2), (29.0, 39.7), (30.0, 40.8), (31.0, 42.3), (32.0, 44.2), (33.0, 46.4), (34.0, 47.6), (35.0, 49.9),
    (36.0, 52.3), (37.0, 54.6), (38.0, 57.0), (39.0, 59.3), (40.0, 60.6), (41.0, 61.8), (42.0, 63.6), (43.0, 65.0),
    (44.0, 66.5), (46.0, 69.1), (48.0, 72.7), (50.0, 75.9), (52.0, 79.3), (54.0, 81.7), (56.0, 84.2), (58.0, 86.9),
    (60.0, 89.5), (64.0, 94.2), (68.0, 98.5), (72.0, 102.2), (76.0, 106.2), (80.0, 109.3), (84.0, 113.5),
    (88.0, 117.0), (92.0, 120.0), (96.0, 122.9), (100.0, 125.8),
]


def at_constant_rate(signal, start, rates, reference):
    """`rates` are (time in the recording, rate); those of the result are all `reference`."""
    moments, values = zip(*rates)
    rate = np.interp(start + np.arange(len(signal)) / SAMPLE_RATE, moments, values)
    turned = np.cumsum(rate) / SAMPLE_RATE
    return np.interp(np.arange(turned[0], turned[-1], reference / SAMPLE_RATE), turned, signal)


def only_tones(signal, tones, width=14.0):
    """Tones are (frequency in Hz, half width in Hz) or a frequency. The coach stops 3 dB more per octave (estimated)."""
    frequencies = np.maximum(np.fft.rfftfreq(len(signal), 1.0 / SAMPLE_RATE), 1.0)
    gain = np.zeros(len(frequencies))
    for tone in tones:
        centre, half_width = tone if isinstance(tone, tuple) else (tone, width)
        gain = np.maximum(gain, np.exp(-0.5 * ((frequencies - centre) / half_width) ** 4))
    return np.fft.irfft(np.fft.rfft(signal) * gain * amplitude(3.0 * np.log2(frequencies / 500.0)), len(signal))


def held_speed(start, seconds, speed, tones, fade):
    signal = at_constant_rate(read(DEPARTURE, start, seconds), start, DEPARTURE_SPEEDS, speed)
    return seamless(soften_peaks(even_out(only_tones(signal, tones), 1.0, 0.7)), fade)


# The carrier of the inverter does not move below 20 km/h. Its two side tones do, by 3.35 Hz per km/h on each side:
# `inverter_side` is played twice, a little too low and a little too high.
@loop("z27500/inverter_start")
def inverter_start(random):
    return seamless(even_out(only_tones(read(DEPARTURE, 15.4, 4.6), [1100, 2200, 3300], 5.0), 0.8, 0.7), 0.8)


@loop("z27500/inverter_side")
def inverter_side(random):
    return seamless(even_out(only_tones(read(DEPARTURE, 15.4, 4.6), [1100], 7.0), 0.8, 0.7), 0.8)


@loop("z27500/inverter_pattern_1")
def inverter_pattern_1(random):
    return held_speed(20.7, 2.5, 24.0, [261, 473, 521, (614, 18), (1510, 130)], 0.6)


@loop("z27500/inverter_pattern_2")
def inverter_pattern_2(random):
    tones = [334, 356, 482, 518, 706, 850, 870, 908, 976, 1092, 1170, 1282, 1657, 2328, 3602, 3958]
    return held_speed(23.5, 7.3, 35.0, tones, 1.2)


@loop("z27500/inverter_pattern_3")
def inverter_pattern_3(random):
    tones = [510, 740, 926, 1020, 1112, (1310, 35), 1482, (1668, 30), 1852, 2038, 2224, 2398, 2780]
    return held_speed(31.2, 7.6, 50.0, tones, 1.2)


@loop("z27500/inverter_pattern_4")
def inverter_pattern_4(random):
    tones = [600, 914, 1216, 1520, 1672, 1813, 2112, 2402, 2740, 3222, 3546]
    return held_speed(39.9, 12.0, 75.0, tones, 2.0)


@loop("z27500/gear")
def gear(random):
    return held_speed(68.0, 25.0, 100.0, [(398, 16), 796], 3.0)


@loop("z27500/gear_fast")
def gear_fast(random):
    return held_speed(42.0, 17.0, 100.0, [(1108, 34), (2216, 50)], 2.5)


# Z 27500. Equipment of other trains, as no recording of this one was found.


@loop("z27500/auxiliaries")
def auxiliaries(random):
    # A French electric train that waits in a station, from the platform.
    return seamless(soften_peaks(keep(read(855980, 58.0, 16.0), 45.0, 5000.0)), 2.5)


@loop("z27500/compressor")
def compressor(random):
    return seamless(soften_peaks(keep(read(349145, 7.0, 10.0), 35.0)), 1.5)


@one_shot("z27500/compressor_stop")
def compressor_stop(random):
    return keep(cut(349145, 29.7, 3.2, [(0, 0), (0.15, 1), (2.0, 1), (3.19, 0), (3.2, 0)]), 35.0)


@loop("z27500/cab_ventilation")
def cab_ventilation(random):
    return seamless(soften_peaks(equalise(read(758061, 11.2, 14.0), [(40, -20), (90, 0), (1500, 0), (8000, -12)])), 2.0)


@loop("z27500/cab_rumble")
def cab_rumble(random):
    # Inside a train between Toulouse and Carcassonne.
    signal = equalise(read(816293, 1171.0, 16.0), [(22, -24), (35, 0), (700, 0), (2500, -12)])
    return seamless(soften_peaks(even_out(signal, 1.0, 0.5)), 2.5)


# The door without its beeps: the game plays the warning apart.
def door(start, seconds, beep, points):
    signal = without_tones(read(854373, start, seconds), [beep * order for order in range(1, 11)], 60.0)
    return keep(signal * envelope(seconds, points)[: len(signal)], 50.0)


@one_shot("z27500/door_open")
def door_open(random):
    return door(1.4, 3.2, 1499.5, [(0, 0), (0.05, 1), (2.9, 1), (3.19, 0), (3.2, 0)])


@one_shot("z27500/door_close")
def door_close(random):
    return door(9.15, 3.2, 1899.3, [(0, 0), (0.3, 2), (2.5, 2), (2.62, 1), (2.9, 0.9), (3.19, 0), (3.2, 0)])


@one_shot("z27500/door_lock")
def door_lock(random):
    return equalise(contact(50, 0.3), [(60, 0), (400, 3), (3000, -3), (8000, -12)])


# A 90 A contactor and its relay, closing then opening.
CONTACTOR_TIMES = {22: 21.88, 34: 34.34, 39: 38.96, 50: 49.85}


def contact(moment, seconds):
    points = [(0, 0), (0.004, 1), (seconds * 0.5, 0.7), (seconds - 0.005, 0), (seconds, 0)]
    return normal(cut(807384, CONTACTOR_TIMES[moment] - 0.02, seconds, points))


@one_shot("z27500/contactor")
def contactor(random):
    return contact(22, 0.35)


@one_shot("z27500/line_breaker")
def line_breaker(random):
    # The same, much larger.
    heavy = normal(slower(contact(39, 0.4), 2.2))
    return place(0.9, (0.0, 1.0, heavy), (0.0, 0.5, contact(34, 0.35)))


# Steel against steel between two coaches, in a station.
def steel(moment, seconds=0.5):
    points = [(0, 0), (0.005, 1), (seconds * 0.6, 0.6), (seconds - 0.01, 0), (seconds, 0)]
    return normal(keep(cut(198605, moment - 0.015, seconds, points), 60.0))


def valve(seconds, points):
    return normal(keep(cut(56625, 44.4, seconds, points), 700.0))


@one_shot("z27500/pantograph_raise")
def pantograph_raise(random):
    air = valve(3.4, [(0, 0), (0.05, 1), (2.6, 0.6), (3.1, 0.1), (3.4, 0)])
    return place(4.0, (0.0, 0.12, air), (3.0, 1.0, steel(28.53)), (3.13, 0.4, steel(14.73)))


@one_shot("z27500/pantograph_lower")
def pantograph_lower(random):
    air = valve(2.0, [(0, 0), (0.02, 1), (0.6, 0.35), (2.0, 0)])
    return place(3.0, (0.0, 0.2, air), (1.9, 1.0, slower(steel(8.52), 1.3)))


@one_shot("z27500/track_brake")
def track_brake(random):
    return place(0.9, (0.0, 1.0, slower(steel(6.26), 1.5)))


# Buffers that meet, then what swings and settles. Dry: the game adds the place.
def heavy_thump(random, seconds):
    return ringing(random, seconds, [(46, 0.13, 0), (78, 0.09, -2), (134, 0.05, -5)])


@one_shot("generic/coupling")
def coupling(random):
    return place(
        1.5,
        (0.0, 1.0, slower(steel(6.27), 1.8)),
        (0.0, 0.5, steel(25.84)),
        (0.0, 0.9, normal(heavy_thump(random, 0.6))),
        (0.17, 0.4, slower(steel(7.09), 1.4)),
        (0.36, 0.22, steel(45.71)),
        (0.66, 0.12, slower(steel(44.47), 1.2)),
    )


# The fundamental of a diesel engine at full power, in Hz, as its locomotive comes closer.
FULL_POWER_RATES = [
    (19.0, 10.2), (19.5, 10.74), (20.0, 11.22), (20.5, 11.6), (21.0, 12.0), (21.5, 12.32), (22.0, 12.64), (22.5, 12.88),
    (23.0, 12.9), (23.5, 12.78), (24.0, 12.7), (25.2, 12.72),
]


@loop("bb63500/engine_power")
def engine_power(random):
    # One microphone, at a constant engine speed and a constant level: the game moves it by itself.
    signal = at_constant_rate(read(332411, 19.1, 6.0), 19.1, FULL_POWER_RATES, 12.75)
    signal = equalise(signal, [(25, -18), (45, 0), (400, 0), (1000, 5), (3000, 6), (7000, -4), (12000, -24)])
    return seamless(soften_peaks(even_out(signal, 0.6)), 1.2)


@loop("bb63500/engine_idle")
def engine_idle(random):
    return seamless(soften_peaks(keep(read(57758, 10.8, 14.0), 30.0)), 2.0)


# Locomotives. Their exact series are rarely recorded: RECORDINGS.md says which train each sound comes from.


def held_tone(number, start, seconds, rates, reference, tones, fade, evenness=0.7):
    """As `held_speed`, for a recording whose `rates` follow one of its tones, in Hz."""
    signal = at_constant_rate(read(number, start, seconds), start, rates, reference)
    return seamless(soften_peaks(even_out(only_tones(signal, tones), 0.8, evenness)), fade)


# The chopper of a BB 22200, which has the motors of the BB 7200: 302.8 Hz and all its harmonics.
@loop("bb7200/chopper")
def chopper(random):
    signal = only_tones(read("commons_rambouillet", 0.3, 7.4), [302.8 * order for order in range(1, 13)], 6.0)
    return seamless(even_out(signal, 0.8, 0.8), 1.4)


# Its blowers, which start as it leaves. The train moves away: the pitch is held.
BLOWER_RATES = [
    (12.0, 733), (12.4, 750), (12.8, 763), (13.2, 772), (14.0, 779), (14.8, 773), (15.6, 762), (16.4, 753), (17.2, 749),
]


@loop("bb7200/blowers")
def blowers(random):
    signal = at_constant_rate(read("commons_rambouillet", 12.1, 5.0), 12.1, BLOWER_RATES, 770.0)
    tones = only_tones(signal, [(262, 6), (350, 6), (770, 12), (1336, 14), (1378, 8), (1540, 14)])
    air = equalise(signal, [(150, -30), (300, -4), (1500, 0), (4000, -8), (9000, -24)])
    mixed = tones / np.std(tones) + 0.9 * air / np.std(air)
    return seamless(soften_peaks(even_out(mixed, 0.6)), 1.0)


# The blowers of a Russian 3,000 V locomotive, with direct current motors and resistors too.
@loop("cc6500/blowers")
def resistor_blowers(random):
    signal = read(580462, 3.75, 3.1)
    tones = only_tones(signal, [76.3 * order for order in range(2, 19)], 5.0)
    # Its own air is full of clicks.
    air = equalise(read(758061, 20.0, 3.1), [(100, -30), (220, 0), (1200, 0), (3500, -10), (8000, -30)])
    mixed = tones / np.std(tones) + 1.1 * air / np.std(air)
    return seamless(soften_peaks(even_out(mixed, 0.5)), 0.7)


# Direct current motors and their gears: the departure of a Russian suburban train. The tone followed is the
# third of a series, and is given 18 km/h from the acceleration of the train (estimated).
DIRECT_CURRENT_RATES = [
    (10.0, 113.6), (10.5, 118.5), (11.0, 132.6), (11.45, 159.9), (11.9, 183.6), (12.4, 200.9), (12.9, 224.3),
    (13.35, 245.8), (13.8, 267.0), (14.3, 288.5), (14.8, 315.1), (15.25, 337.5), (15.7, 359.1), (16.2, 375.3),
]


@loop("z7300/motor")
def direct_current_motor(random):
    tones = [100.0 * order for order in range(1, 19)] + [216, 414, 496]
    return held_tone(705005, 10.6, 5.6, DIRECT_CURRENT_RATES, 300.0, [(tone, 9) for tone in tones], 1.2)


# Synchronous motors fed by thyristors, as those of the BB 26000: a TGV that leaves a station.
SYNCHRONOUS_RATES = [
    (46.0, 232), (48.0, 262), (50.0, 270), (52.0, 276), (54.0, 284), (56.0, 291), (60.0, 297), (68.0, 300), (72.0, 308),
]


@loop("bb26000/motor")
def synchronous_motor(random):
    return held_tone(469398, 50.0, 22.0, SYNCHRONOUS_RATES, 300.0, [(300, 15), (562, 20), (790, 22)], 3.0)


# Inverter of a double-deck train, as it leaves: a fixed carrier, then pulses whose number falls three times.
@loop("z56300/inverter_start")
def double_deck_start(random):
    tones = [164, 234, 388, 491, 2128, 2374, 2456, 2540, 2617]
    return seamless(even_out(only_tones(read(90345, 104.2, 2.6), tones, 7.0), 0.5, 0.7), 0.6)


DOUBLE_DECK_RATES = [
    [(106.9, 206), (107.5, 240), (108.0, 276), (108.5, 335), (109.0, 410), (109.6, 500)],
    [(109.7, 355), (110.0, 368), (110.4, 394), (110.7, 422), (111.0, 460), (111.3, 500), (111.5, 517)],
    [(111.4, 410), (111.8, 424), (112.1, 440), (112.4, 462), (112.9, 496), (113.2, 530), (113.5, 560)],
]


@loop("z56300/inverter_pattern_1")
def double_deck_pattern_1(random):
    tones = [(400, 22), (800, 30), (1200, 36), 136]
    return held_tone(90345, 107.0, 2.5, DOUBLE_DECK_RATES[0], 400.0, tones, 0.6)


@loop("z56300/inverter_pattern_2")
def double_deck_pattern_2(random):
    tones = [225, (440, 20), 576, (1344, 24), (2084, 30)]
    return held_tone(90345, 109.75, 1.7, DOUBLE_DECK_RATES[1], 450.0, tones, 0.4)


@loop("z56300/inverter_pattern_3")
def double_deck_pattern_3(random):
    tones = [250, (498, 20), (1008, 18), (1250, 20), (1500, 24), (2534, 30)]
    return held_tone(90345, 111.45, 2.0, DOUBLE_DECK_RATES[2], 500.0, tones, 0.5)


# One step of the resistors: a large contactor, on each change of notch.
@one_shot("cc6500/notch")
def heavy_notch(random):
    return place(0.45, (0.0, 1.0, slower(contact(34, 0.3), 1.45)), (0.03, 0.3, contact(50, 0.2)))


@one_shot("z7300/notch")
def light_notch(random):
    return place(0.3, (0.0, 1.0, slower(contact(50, 0.25), 1.1)))


@loop("rain/ground_light")
def rain_ground_light(random):
    return seamless(soften_peaks(keep(np.stack([read(200273, start, 17.0) for start in (16.6, 36.6)], axis=1), 300.0)), 2.0)


@loop("rain/ground_heavy")
def rain_ground_heavy(random):
    return seamless(soften_peaks(keep(read(243629, 15.8, 17.0, 2), 120.0)), 2.0)


@loop("rain/cab_roof")
def rain_cab_roof(random):
    return seamless(soften_peaks(keep(read(650774, 56.0, 17.0, 2), 70.0)), 2.0)


@loop("rain/windscreen_drops")
def rain_windscreen_drops(random):
    return seamless(soften_peaks(keep(read(346642, 2.2, 17.0, 2), 150.0)), 2.0)


@loop("rain/wiper_squeak")
def rain_wiper_squeak(random):
    return seamless(soften_peaks(even_out(keep(read(180274, 1.5, 26.0), 1100.0), 0.25)), 1.0)


def main():
    folder = sys.argv[1] if len(sys.argv) > 1 else "*"
    for builds, is_loop in [(loops, True), (one_shots, False)]:
        for name, build in builds.items():
            if folder in ("*", name.split("/")[0]):
                signal = finish(build(np.random.default_rng(zlib.crc32(name.encode()))), is_loop)
                write(name, signal)
                print(f"{name}: {len(signal) / SAMPLE_RATE:.2f} s, peak {20 * np.log10(np.max(np.abs(signal))):.1f} dB")


if __name__ == "__main__":
    main()
