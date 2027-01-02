"""Synthesises the sounds of the game that do not come from a recording, into content-packs/sounds/.

    uv run --with numpy assets/sounds/generate.py [folder] [output directory]

Without a folder, such as `rain`, it writes all of them. Always gives the same files, and copies the settings.
`recordings.py` makes the others. Loops are periodic by construction, so they have no seam.
"""

import shutil
import sys
import wave
import zlib
from pathlib import Path

import numpy as np

SAMPLE_RATE = 48_000
SOURCE_DIRECTORY = Path(__file__).resolve().parent
OUTPUT_DIRECTORY = Path(sys.argv[2]) if len(sys.argv) > 2 else SOURCE_DIRECTORY.parents[1] / "content-packs" / "sounds"
LOOP_LEVEL_DECIBELS = -20.0
PEAK_LEVEL_DECIBELS = -3.0

loops = {}
one_shots = {}


def loop(name):
    return lambda build: loops.setdefault(name, build)


def one_shot(name):
    return lambda build: one_shots.setdefault(name, build)


def amplitude(decibels):
    return 10.0 ** (decibels / 20.0)


def time_axis(seconds):
    return np.arange(round(seconds * SAMPLE_RATE)) / SAMPLE_RATE


def noise(random, seconds, bands):
    """Periodic noise. Each band is (centre in Hz, width in octaves, decibels)."""
    count = round(seconds * SAMPLE_RATE)
    frequencies = np.maximum(np.fft.rfftfreq(count, 1.0 / SAMPLE_RATE), 1.0)
    magnitude = np.zeros_like(frequencies)
    for centre, width, decibels in bands:
        octaves = np.log2(frequencies / centre)
        # Equal power whatever the centre and the width.
        magnitude += amplitude(decibels) * np.exp(-0.5 * (octaves / width) ** 2) / np.sqrt(centre * width)
    magnitude[frequencies < 20.0] = 0.0
    phases = random.uniform(0.0, 2.0 * np.pi, len(frequencies))
    signal = np.fft.irfft(magnitude * np.exp(1j * phases), count)
    return signal / np.sqrt(np.mean(signal**2))


def tone(seconds, frequency, phase=0.0, vibrato=0.0, vibrato_rate=1.0):
    """Periodic: the frequency is rounded to a whole number of periods in the loop."""
    axis = time_axis(seconds)
    rounded = round(frequency * seconds) / seconds
    rounded_rate = max(round(vibrato_rate * seconds), 1) / seconds
    return np.sin(2.0 * np.pi * rounded * axis + phase + vibrato * np.sin(2.0 * np.pi * rounded_rate * axis))


def lines(random, seconds, partials, vibrato=0.0):
    """Sum of tones given as (frequency in Hz, decibels)."""
    return sum(
        amplitude(decibels)
        * tone(seconds, frequency, random.uniform(0.0, 2.0 * np.pi), vibrato, random.uniform(0.5, 3.0))
        for frequency, decibels in partials
    )


def slow_variation(random, seconds, depth, fastest=6.0):
    """Periodic gain around 1, for sounds that never stay exactly the same."""
    count = round(fastest * seconds)
    signal = sum(tone(seconds, (index + 1) / seconds, random.uniform(0.0, 2.0 * np.pi)) for index in range(count))
    return np.maximum(1.0 + depth * signal / np.sqrt(count / 2.0), 0.0)


def envelope(seconds, points):
    """Points are (seconds, gain), joined by straight lines."""
    return np.interp(time_axis(seconds), *zip(*points))


def ringing(random, seconds, modes, start=0.0):
    """A struck object: modes are (frequency in Hz, decay in seconds, decibels)."""
    axis = time_axis(seconds) - start
    signal = np.zeros_like(axis)
    after = axis >= 0.0
    for frequency, decay, decibels in modes:
        phase = random.uniform(0.0, 0.4)
        signal[after] += (
            amplitude(decibels) * np.sin(2.0 * np.pi * frequency * axis[after] + phase) * np.exp(-axis[after] / decay)
        )
    return signal * np.clip(axis / 0.0008, 0.0, 1.0)


def burst(random, seconds, bands, attack, decay, start=0.0):
    axis = time_axis(seconds) - start
    shape = np.clip(axis / attack, 0.0, 1.0) * np.exp(-np.maximum(axis - attack, 0.0) / decay)
    return noise(random, seconds, bands) * shape


# Z 27500. Tones are built at the speed in km/h given for each file, where its pitch is 1. They are those
# of the departure of a French electric regional train, recorded from a seat (number 760439 in RECORDINGS.md):
# its two gears turn in the ratio computed for this one, which gives the speed. Highs are raised by 3 dB per
# octave for what the body of the coach stops (estimated).


def measured(random, seconds, partials, vibrato=0.0):
    """Partials are (frequency in Hz, decibels in the coach). Each one beats with a close neighbour."""
    tones = [(frequency, decibels + 3.0 * np.log2(frequency / 500.0)) for frequency, decibels in partials]
    neighbours = [(frequency + random.uniform(0.6, 2.4), decibels - 7.0) for frequency, decibels in tones]
    steady = lines(random, seconds, tones + neighbours, vibrato)
    rough = sum(
        amplitude(decibels - 9.0) * noise(random, seconds, [(frequency, 0.012, 0)]) for frequency, decibels in tones
    )
    return steady + rough


@loop("z27500/motor")
def motor(random):
    magnetic = measured(random, 6.0, [(202, -4), (308, -18), (510, -20), (610, -26), (814, -22), (1238, -34), (2444, -43)])
    fan = noise(random, 6.0, [(240, 0.6, 0), (700, 0.6, -5), (2000, 0.8, -12)])
    return magnetic * slow_variation(random, 6.0, 0.15) + 0.35 * fan


@loop("z27500/auxiliary_compressor")
def auxiliary_compressor(random):
    axis = time_axis(3.0)
    stroke = 0.5 + 0.5 * np.sin(2.0 * np.pi * 36.0 * axis) ** 3
    pump = noise(random, 3.0, [(200, 0.4, 0), (560, 0.5, -4), (1800, 0.6, -10), (4800, 0.7, -17)])
    machine = lines(random, 3.0, [(36, -5), (72, -2), (108, -8), (216, -12), (1400, -22)], vibrato=0.1)
    return pump * (0.3 + stroke) + 0.6 * machine


def horn(random, frequency, decibels):
    partials = [(frequency * (index + 1), level) for index, level in enumerate(decibels)]
    reeds = lines(random, 4.0, partials, vibrato=0.06)
    # The membrane never beats twice the same: each tone is a little blurred, more so as it is higher.
    blur = sum(amplitude(level - 13.0) * noise(random, 4.0, [(place, 0.006, 0)]) for place, level in partials)
    breath = noise(random, 4.0, [(frequency * 3, 1.2, 0)])
    return (reeds + blur) * slow_variation(random, 4.0, 0.05, 8.0) + 0.05 * breath


# UIC 644 tones, with the harmonics of the horn of a French electric train (number 855980 in RECORDINGS.md).
@loop("z27500/horn_low")
def horn_low(random):
    return horn(random, 370.0, [0, -10, -9, -7, -14, -13, -19, -22, -25, -29, -33])


@loop("z27500/horn_high")
def horn_high(random):
    return horn(random, 660.0, [0, -3, -6, -13, -17, -22, -26, -30])


# One steady tone, the same on two French regional trains (numbers 760439 and 816293 in RECORDINGS.md).
@loop("z27500/door_warning")
def door_warning(random):
    return loudspeaker(random, lines(random, 2.0, [(1420, 0), (2840, -34), (4260, -40)]))


@loop("z27500/cab_wind")
def cab_wind(random):
    signal = noise(random, 8.0, [(210, 0.8, -2), (620, 0.8, 0), (1700, 0.8, -6), (4200, 0.8, -15)])
    return signal * slow_variation(random, 8.0, 0.15, 2.0)


# On-board safety. The repetition is that of SAM S 703, a French recommendation: 900 Hz for less than half
# a second. No public document gives the tones of the speed control (KVB): they are estimated.


def loudspeaker(random, signal):
    """A small loudspeaker in a hard box, and the first echoes of the cab. Goes round the end: for loops too."""
    count = len(signal)
    frequencies = np.maximum(np.fft.rfftfreq(count, 1.0 / SAMPLE_RATE), 1.0)
    response = 1.0 / (1.0 + (450.0 / frequencies) ** 4) / (1.0 + (frequencies / 6500.0) ** 4)
    for centre, width, decibels in [(950, 0.10, 4), (1650, 0.08, 5), (2900, 0.10, 3), (4300, 0.12, 4)]:
        response *= amplitude(decibels * np.exp(-0.5 * (np.log2(frequencies / centre) / width) ** 2))
    echoes = np.zeros(count)
    echoes[0] = 1.0
    for _ in range(40):
        delay = random.uniform(0.002, 0.045)
        echoes[round(delay * SAMPLE_RATE)] += random.choice([-1.0, 1.0]) * 0.16 * np.exp(-delay / 0.014)
    return np.fft.irfft(np.fft.rfft(signal) * response * np.fft.rfft(echoes), count)


def buzzer(random, seconds, frequency):
    """Driven by a square wave."""
    partials = [(frequency, 0), (3 * frequency, -13), (5 * frequency, -21), (7 * frequency, -30), (2 * frequency, -27)]
    return lines(random, seconds, partials)


@one_shot("z27500/signal_repetition")
def signal_repetition(random):
    beep = buzzer(random, 0.6, 900.0) * envelope(0.6, [(0, 0), (0.004, 1), (0.42, 0.9), (0.44, 0), (0.6, 0)])
    return loudspeaker(random, beep)


@one_shot("z27500/speed_control_beep")
def speed_control_beep(random):
    beep = buzzer(random, 0.25, 1600.0) * envelope(0.25, [(0, 0), (0.004, 1), (0.13, 0.9), (0.15, 0), (0.25, 0)])
    return loudspeaker(random, beep)


@loop("z27500/speed_control_alarm")
def speed_control_alarm(random):
    beep = buzzer(random, 0.4, 1600.0) * envelope(0.4, [(0, 0), (0.005, 1), (0.215, 1), (0.22, 0), (0.4, 0)])
    return loudspeaker(random, beep)


@loop("z27500/speed_control_emergency")
def speed_control_emergency(random):
    return loudspeaker(random, buzzer(random, 1.0, 1600.0))


@loop("z27500/vigilance_tone")
def vigilance_tone(random):
    first = lines(random, 1.0, [(520, 0), (1040, -14), (1560, -20)])
    second = lines(random, 1.0, [(660, 0), (1320, -14), (1980, -20)])
    first_gain = envelope(1.0, [(0, 0), (0.01, 1), (0.48, 1), (0.5, 0), (1.0, 0)])
    second_gain = envelope(1.0, [(0, 0), (0.5, 0), (0.51, 1), (0.99, 1), (1.0, 0)])
    return loudspeaker(random, first * first_gain + second * second_gain)


@loop("z27500/sanding")
def sanding(random):
    air = noise(random, 4.0, [(900, 0.8, -6), (2600, 0.8, -2), (6000, 0.7, 0), (11000, 0.5, -6)])
    grain = noise(random, 4.0, [(3800, 0.12, 0), (7600, 0.12, -4)])
    return air * slow_variation(random, 4.0, 0.25, 6.0) + 0.6 * grain


# Rain. The levels of a drop spread over a wide range, as their sizes do.


def drops(random, seconds, per_second, make_kernel):
    """Periodic. `make_kernel` gives the sound of one drop, a little different each time."""
    count = round(seconds * SAMPLE_RATE)
    spectrum = np.zeros(count // 2 + 1, dtype=complex)
    kernel_count = 24
    for _ in range(kernel_count):
        drop_count = max(round(per_second * seconds / kernel_count), 1)
        impulses = np.zeros(count)
        strengths = random.lognormal(0.0, 0.6, drop_count) * random.choice([-1.0, 1.0], drop_count)
        np.add.at(impulses, random.integers(count, size=drop_count), strengths)
        spectrum += np.fft.rfft(impulses) * np.fft.rfft(make_kernel(), count)
    signal = np.fft.irfft(spectrum, count)
    # The nearest drops are rounded off rather than heard as clicks.
    return 5.0 * np.tanh(signal / np.sqrt(np.mean(signal**2)) / 5.0)


def stereo(build):
    """Two different sides: the rain comes from everywhere."""
    return lambda random: np.stack([build(random), build(random)], axis=1)


def struck_plate(random, modes):
    """`modes` as in `ringing`, on a plate that is not hit twice at the same place."""
    moved = [
        (frequency * random.uniform(0.75, 1.3), decay, decibels + random.normal(0.0, 3.0))
        for frequency, decay, decibels in modes
    ]
    return ringing(random, 0.12, moved)


GLASS_MODES = [(420, 0.009, -4), (950, 0.006, -2), (1900, 0.004, 0), (3600, 0.0025, -5), (6200, 0.0015, -12)]


@loop("rain/windscreen_spray")
@stereo
def rain_windscreen_spray(random):
    blows = drops(random, 12.0, 2500.0, lambda: struck_plate(random, GLASS_MODES))
    roar = noise(random, 12.0, [(300, 0.7, -5), (800, 0.7, -1), (1900, 0.8, 0), (4600, 0.7, -8)])
    return blows + 0.8 * roar * slow_variation(random, 12.0, 0.2, 2.5)


@loop("rain/wheel_spray")
def rain_wheel_spray(random):
    hiss = noise(random, 8.0, [(700, 0.7, -9), (2200, 0.7, -2), (4800, 0.7, 0), (9500, 0.5, -5)])
    return hiss * slow_variation(random, 8.0, 0.3, 8.0)


# At one sweep per second and a half, where its pitch is 1.
@loop("rain/wiper_motor")
def rain_wiper_motor(random):
    machine = lines(
        random, 6.0, [(52, -5), (104, 0), (208, -3), (312, -8), (416, -6), (832, -13), (1245, -17)], vibrato=0.35
    )
    gears = noise(random, 6.0, [(230, 0.4, 0), (830, 0.3, -5), (2100, 0.6, -14)])
    return machine * slow_variation(random, 6.0, 0.1) + 0.7 * gears


@loop("rain/wiper_blade")
def rain_wiper_blade(random):
    rub = noise(random, 9.0, [(240, 0.6, -5), (700, 0.7, 0), (1800, 0.7, -3), (4200, 0.7, -9)])
    return rub * slow_variation(random, 9.0, 0.3, 14.0)


@one_shot("rain/wiper_turn")
def rain_wiper_turn(random):
    flop = ringing(random, 0.25, [(130, 0.022, 0), (270, 0.016, -3), (610, 0.009, -9)])
    rubber = burst(random, 0.25, [(420, 0.7, 0), (1500, 0.7, -8)], 0.003, 0.016)
    linkage = ringing(random, 0.25, [(880, 0.012, -15), (1730, 0.008, -20)], start=0.018)
    return flop + 0.5 * rubber + linkage


def finish(signal, is_loop):
    if signal.ndim == 2:
        return np.stack([finish(side, is_loop) for side in signal.T], axis=1)
    signal = signal - np.mean(signal)
    peak_limit = amplitude(PEAK_LEVEL_DECIBELS)
    if is_loop:
        signal = signal * amplitude(LOOP_LEVEL_DECIBELS) / np.sqrt(np.mean(signal**2))
        assert np.max(np.abs(signal)) <= peak_limit, "the loop is too spiky for its level"
        largest_step = np.max(np.abs(np.diff(signal)))
        assert abs(signal[0] - signal[-1]) <= 1.5 * largest_step, "the loop has a seam"
        return signal
    fade_length = SAMPLE_RATE // 100
    signal[-fade_length:] *= np.linspace(1.0, 0.0, fade_length)
    signal[0] = 0.0
    return signal * peak_limit / np.max(np.abs(signal))


def write(name, signal):
    path = OUTPUT_DIRECTORY / f"{name}.wav"
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "wb") as file:
        file.setnchannels(1 if signal.ndim == 1 else signal.shape[1])
        file.setsampwidth(2)
        file.setframerate(SAMPLE_RATE)
        file.writeframes(np.round(signal * 32767.0).astype("<i2").tobytes())


def main():
    folder = sys.argv[1] if len(sys.argv) > 1 else "*"
    for builds, is_loop in [(loops, True), (one_shots, False)]:
        for name, build in builds.items():
            if folder not in ("*", name.split("/")[0]):
                continue
            signal = finish(build(np.random.default_rng(zlib.crc32(name.encode()))), is_loop)
            write(name, signal)
            print(f"{name}: {len(signal) / SAMPLE_RATE:.2f} s, peak {20 * np.log10(np.max(np.abs(signal))):.1f} dB")
    for settings in SOURCE_DIRECTORY.glob(f"{folder}/sounds.ron"):
        (OUTPUT_DIRECTORY / settings.parent.name).mkdir(parents=True, exist_ok=True)
        shutil.copy(settings, OUTPUT_DIRECTORY / settings.parent.name / "sounds.ron")


if __name__ == "__main__":
    main()
