"""Synthesises the temporary sounds of the game into content-packs/sounds/.

    uv run --with numpy assets/sounds/generate.py [folder] [output directory]

Without a folder, such as `rain`, it writes all of them. Always gives the same files. A recording can replace any of them: keep its name, and do not run this
script again on that folder. Loops are periodic by construction, so they have no seam.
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


# Rolling: contact noise shaped by the sleepers (low), the rail (middle) and the wheels (high).


@loop("generic/rolling_low")
def rolling_low(random):
    signal = noise(random, 8.0, [(45, 0.6, 0), (95, 0.5, -1), (210, 0.6, -5), (520, 0.8, -12), (1500, 0.8, -26)])
    return signal * slow_variation(random, 8.0, 0.22)


@loop("generic/rolling_medium")
def rolling_medium(random):
    signal = noise(
        random,
        8.0,
        [(70, 0.6, -3), (190, 0.6, -2), (430, 0.5, -1), (820, 0.45, 0), (1350, 0.35, -5), (2500, 0.6, -15)],
    )
    return signal * slow_variation(random, 8.0, 0.16)


@loop("generic/rolling_high")
def rolling_high(random):
    broad = noise(
        random,
        8.0,
        [(90, 0.7, -5), (420, 0.6, -4), (900, 0.4, 0), (1500, 0.35, -1), (2400, 0.4, -5), (4300, 0.7, -14)],
    )
    wheels = noise(random, 8.0, [(1720, 0.02, 0), (2640, 0.015, -2), (3580, 0.012, -5), (4620, 0.012, -10)])
    return broad * slow_variation(random, 8.0, 0.1) + 0.16 * wheels * slow_variation(random, 8.0, 0.3)


@loop("generic/flange_squeal")
def flange_squeal(random):
    whistle = lines(random, 8.0, [(2310, 0), (2318, -5), (4622, -11), (6930, -18), (3740, -12)], vibrato=0.8)
    grinding = noise(random, 8.0, [(2300, 0.15, 0), (3700, 0.2, -4), (6500, 0.5, -8)])
    return whistle * slow_variation(random, 8.0, 0.55, 9.0) + 0.35 * grinding * slow_variation(random, 8.0, 0.5)


@loop("generic/brake_rub")
def brake_rub(random):
    signal = noise(random, 6.0, [(260, 0.6, -4), (900, 0.7, 0), (2600, 0.7, -5), (5200, 0.6, -13)])
    return signal * slow_variation(random, 6.0, 0.25, 10.0)


@loop("generic/brake_squeal")
def brake_squeal(random):
    whistle = lines(random, 6.0, [(1840, 0), (1846, -4), (3683, -9), (5522, -15), (2790, -8)], vibrato=0.5)
    groan = noise(random, 6.0, [(180, 0.4, -4), (1850, 0.08, 0), (3700, 0.1, -8)])
    return whistle * slow_variation(random, 6.0, 0.4, 5.0) + 0.4 * groan


@loop("generic/air_fill")
def air_fill(random):
    signal = noise(random, 4.0, [(420, 0.5, -7), (1900, 0.6, 0), (4200, 0.6, -3), (8500, 0.5, -10)])
    return signal * slow_variation(random, 4.0, 0.12, 12.0)


@loop("generic/air_exhaust")
def air_exhaust(random):
    signal = noise(random, 4.0, [(700, 0.6, -8), (2800, 0.6, -2), (5600, 0.6, 0), (10500, 0.5, -5)])
    return signal * slow_variation(random, 4.0, 0.1, 12.0)


@loop("generic/wind")
def wind(random):
    low = noise(random, 12.0, [(120, 0.9, 0), (320, 0.8, -6)]) * slow_variation(random, 12.0, 0.45, 0.7)
    high = noise(random, 12.0, [(900, 0.8, 0), (2600, 0.9, -7)]) * slow_variation(random, 12.0, 0.6, 1.2)
    return low + 0.2 * high


# Struck by its hammer about three times per second. The pitch is estimated.
BELL_MODES = [(940, 0.24, 0), (1905, 0.17, -4), (2870, 0.11, -9), (4410, 0.06, -15), (946, 0.22, -8)]


@loop("generic/level_crossing_bell")
def level_crossing_bell(random):
    strikes = 6
    signal = np.zeros(round(2.0 * SAMPLE_RATE))
    for index in range(strikes):
        blow = ringing(random, 2.0, BELL_MODES) + 0.25 * burst(random, 2.0, [(3200, 0.9, 0)], 0.0008, 0.004)
        # What still rings at the end of the loop goes on at its start.
        signal += random.uniform(0.9, 1.0) * np.roll(blow, len(signal) * index // strikes)
    return signal


JOINT_MODES = [(68, 0.050, 0), (142, 0.035, -3), (315, 0.022, -5), (830, 0.014, -9), (1720, 0.030, -20), (2640, 0.025, -24)]


@one_shot("generic/joint")
def joint(random):
    knock = ringing(random, 0.35, JOINT_MODES)
    contact = burst(random, 0.35, [(420, 0.9, 0), (1700, 0.8, -6)], 0.001, 0.012)
    return knock + 0.35 * contact


@one_shot("generic/switch")
def switch(random):
    first = ringing(random, 0.6, JOINT_MODES)
    second = 0.75 * ringing(random, 0.6, JOINT_MODES, start=0.034)
    steel = ringing(random, 0.6, [(560, 0.09, -14), (1130, 0.07, -16), (1960, 0.05, -20)], start=0.004)
    scrape = burst(random, 0.6, [(700, 0.8, 0), (2600, 0.7, -6)], 0.004, 0.05)
    return first + second + steel + 0.3 * scrape


@one_shot("generic/emergency_vent")
def emergency_vent(random):
    rush = noise(random, 3.5, [(300, 0.8, -6), (1300, 0.8, 0), (3600, 0.8, -1), (8000, 0.6, -6)])
    shape = envelope(3.5, [(0, 0), (0.008, 1), (0.25, 0.8), (1.2, 0.35), (2.6, 0.06), (3.5, 0)])
    return rush * shape + ringing(random, 3.5, [(95, 0.05, 6), (240, 0.03, 0)])


# Z 27500. Tones are built at the speed in km/h given for each file, where its pitch is 1:
# 1 Hz of motor current per km/h (two pole pairs, estimated), 49.3 motor turns per second at 100 km/h.


def switching_pattern(random, pulses, current_frequency):
    carrier = pulses * current_frequency
    partials = [(carrier, -9)]
    for order, decibels in [(2, 0), (4, -8), (8, -18)]:
        partials += [(carrier + side * order * current_frequency, decibels) for side in (-1, 1)]
    for order, decibels in [(1, -5), (5, -13), (7, -15)]:
        partials += [(2 * carrier + side * order * current_frequency, decibels) for side in (-1, 1)]
    partials += [(6 * current_frequency, -14), (3 * carrier + 2 * current_frequency, -17)]
    audible = [(frequency, decibels) for frequency, decibels in partials if frequency > 40]
    return lines(random, 4.0, audible, vibrato=0.05)


@loop("z27500/inverter_start")
def inverter_start(random):
    signal = lines(
        random,
        4.0,
        [(686, 0), (714, 0), (700, -8), (672, -11), (728, -11), (1393, -6), (1407, -6), (2086, -15), (2114, -15)],
    )
    return signal + 0.04 * noise(random, 4.0, [(1400, 1.0, 0)])


# The number of pulses per period falls as the train speeds up, so the pitch climbs and drops back.
for pattern_number, (pulse_count, reference_speed) in enumerate([(45, 18), (27, 33), (15, 55), (9, 90)], 1):
    loops[f"z27500/inverter_pattern_{pattern_number}"] = (
        lambda random, pulses=pulse_count, current=reference_speed: switching_pattern(random, pulses, current)
    )


@loop("z27500/motor")
def motor(random):
    slots = 44 * 49.3
    magnetic = lines(
        random,
        6.0,
        [(200, -8), (600, 0), (1200, -5), (1800, -13), (slots, -7), (slots - 200, -9), (slots + 200, -11)],
        vibrato=0.15,
    )
    fan = noise(random, 6.0, [(240, 0.6, 0), (700, 0.6, -5), (2000, 0.8, -12)])
    return magnetic * slow_variation(random, 6.0, 0.1) + 0.35 * fan


@loop("z27500/gear")
def gear(random):
    partials = []
    for mesh, decibels, shaft in [(1120, 0, 49.3), (395, -4, 10.5)]:
        partials += [(mesh, decibels), (2 * mesh, decibels - 9), (3 * mesh, decibels - 17)]
        partials += [(mesh + side * shaft, decibels - 10) for side in (-1, 1)]
    signal = lines(random, 6.0, partials, vibrato=0.3)
    return signal + 0.3 * noise(random, 6.0, [(1100, 0.3, 0), (420, 0.3, -3)])


@loop("z27500/auxiliaries")
def auxiliaries(random):
    hum = lines(random, 6.0, [(100, -2), (200, -6), (300, -6), (600, -9), (1200, -15), (2000, -20)])
    fans = noise(random, 6.0, [(170, 0.4, -2), (480, 0.6, 0), (1300, 0.8, -7), (3500, 0.7, -16)])
    blades = lines(random, 6.0, [(287, -10), (294, -12), (574, -18)], vibrato=0.3)
    return 0.35 * hum + 0.8 * fans + 0.5 * blades


@loop("z27500/compressor")
def compressor(random):
    axis = time_axis(4.0)
    stroke = 0.5 + 0.5 * np.sin(2.0 * np.pi * 24.0 * axis) ** 3
    pump = noise(random, 4.0, [(120, 0.4, 0), (380, 0.5, -3), (1250, 0.6, -8), (3400, 0.7, -15)])
    machine = lines(random, 4.0, [(24, -4), (48, 0), (72, -6), (96, -5), (144, -9), (288, -13), (980, -20)], vibrato=0.1)
    return pump * (0.3 + stroke) + 0.6 * machine


@loop("z27500/auxiliary_compressor")
def auxiliary_compressor(random):
    axis = time_axis(3.0)
    stroke = 0.5 + 0.5 * np.sin(2.0 * np.pi * 36.0 * axis) ** 3
    pump = noise(random, 3.0, [(200, 0.4, 0), (560, 0.5, -4), (1800, 0.6, -10), (4800, 0.7, -17)])
    machine = lines(random, 3.0, [(36, -5), (72, -2), (108, -8), (216, -12), (1400, -22)], vibrato=0.1)
    return pump * (0.3 + stroke) + 0.6 * machine


@one_shot("z27500/compressor_stop")
def compressor_stop(random):
    rundown = noise(random, 1.8, [(110, 0.5, 0), (350, 0.5, -5)]) * envelope(1.8, [(0, 0), (0.01, 0.5), (0.5, 0), (1.8, 0)])
    unloading = burst(random, 1.8, [(2200, 0.7, -2), (5200, 0.6, 0)], 0.01, 0.22, start=0.3)
    return rundown + unloading


def horn(random, frequency):
    decibels = [-6, 0, -1, -4, -6, -10, -12, -16, -19, -23, -27]
    reeds = lines(random, 4.0, [(frequency * (index + 1), level) for index, level in enumerate(decibels)], vibrato=0.12)
    beating = lines(random, 4.0, [((frequency + 1.5) * (index + 1), level - 9) for index, level in enumerate(decibels)])
    breath = noise(random, 4.0, [(frequency * 4, 0.9, 0)])
    return reeds + beating + 0.06 * breath


# UIC 644 tones.
@loop("z27500/horn_low")
def horn_low(random):
    return horn(random, 370.0)


@loop("z27500/horn_high")
def horn_high(random):
    return horn(random, 660.0)


@one_shot("z27500/pantograph_raise")
def pantograph_raise(random):
    air = noise(random, 4.0, [(1500, 0.7, -3), (4200, 0.7, 0)])
    air = 0.25 * air * envelope(4.0, [(0, 0), (0.05, 1), (2.6, 0.7), (3.1, 0.1), (4, 0)])
    contact = ringing(random, 4.0, [(180, 0.06, 0), (470, 0.08, -3), (1240, 0.1, -9), (2900, 0.05, -14)], start=3.0)
    bounce = 0.4 * ringing(random, 4.0, [(190, 0.05, 0), (480, 0.07, -3), (1260, 0.08, -9)], start=3.13)
    arc = 0.3 * burst(random, 4.0, [(3000, 0.8, 0), (7500, 0.6, -2)], 0.001, 0.03, start=3.0)
    return air + contact + bounce + arc


@one_shot("z27500/pantograph_lower")
def pantograph_lower(random):
    air = 0.35 * burst(random, 3.0, [(1800, 0.7, -2), (5000, 0.7, 0)], 0.01, 0.6)
    landing = ringing(random, 3.0, [(120, 0.09, 0), (330, 0.07, -3), (910, 0.08, -10)], start=1.9)
    return air + landing


@one_shot("z27500/line_breaker")
def line_breaker(random):
    snap = ringing(random, 0.7, [(105, 0.07, 0), (290, 0.05, -2), (740, 0.03, -5), (1900, 0.03, -10)])
    armature = 0.5 * ringing(random, 0.7, [(410, 0.04, 0), (1350, 0.03, -5)], start=0.045)
    return snap + armature + 0.3 * burst(random, 0.7, [(2500, 1.0, 0)], 0.001, 0.02)


@loop("z27500/door_warning")
def door_warning(random):
    beep = lines(random, 0.5, [(1960, 0), (3920, -14), (5880, -18)])
    return beep * envelope(0.5, [(0, 0), (0.006, 1), (0.244, 1), (0.25, 0), (0.5, 0)])


def door_travel(random, seconds, pitch_start, pitch_end):
    pitch = np.linspace(pitch_start, pitch_end, round(seconds * SAMPLE_RATE))
    phase = 2.0 * np.pi * np.cumsum(pitch) / SAMPLE_RATE
    actuator = np.sin(phase) + 0.5 * np.sin(2.0 * phase + 1.0) + 0.25 * np.sin(3.0 * phase)
    slide = noise(random, seconds, [(260, 0.6, 0), (900, 0.7, -4), (3200, 0.7, -12)])
    shape = envelope(seconds, [(0, 0), (0.25, 1), (seconds - 0.6, 0.8), (seconds - 0.25, 0), (seconds, 0)])
    return (0.18 * actuator + 0.5 * slide) * shape


@one_shot("z27500/door_open")
def door_open(random):
    release = ringing(random, 3.0, [(210, 0.04, 0), (640, 0.03, -4), (1700, 0.02, -9)])
    puff = 0.4 * burst(random, 3.0, [(2600, 0.7, 0), (6000, 0.6, -3)], 0.01, 0.15, start=0.02)
    stop = 0.7 * ringing(random, 3.0, [(130, 0.06, 0), (380, 0.04, -4)], start=2.7)
    return release + puff + door_travel(random, 3.0, 150, 230) + stop


@one_shot("z27500/door_close")
def door_close(random):
    seal = 0.9 * ringing(random, 3.0, [(95, 0.08, 0), (240, 0.05, -3), (620, 0.03, -9)], start=2.65)
    return door_travel(random, 3.0, 230, 160) + seal


@one_shot("z27500/door_lock")
def door_lock(random):
    bolt = ringing(random, 0.4, [(320, 0.03, 0), (890, 0.025, -2), (2150, 0.02, -7)])
    return bolt + 0.6 * ringing(random, 0.4, [(410, 0.03, 0), (1180, 0.02, -3)], start=0.07)


@loop("z27500/cab_ventilation")
def cab_ventilation(random):
    air = noise(random, 8.0, [(140, 0.6, 0), (380, 0.6, -4), (1000, 0.8, -10), (2800, 0.8, -20)])
    return air * slow_variation(random, 8.0, 0.05) + 0.12 * lines(random, 8.0, [(118, 0), (236, -5), (354, -12)])


@loop("z27500/cab_rumble")
def cab_rumble(random):
    signal = noise(random, 8.0, [(38, 0.5, 0), (72, 0.4, -1), (150, 0.5, -6), (330, 0.6, -13), (760, 0.6, -20)])
    return signal * slow_variation(random, 8.0, 0.25)


@loop("z27500/cab_wind")
def cab_wind(random):
    signal = noise(random, 8.0, [(210, 0.8, -2), (620, 0.8, 0), (1700, 0.8, -6), (4200, 0.8, -15)])
    return signal * slow_variation(random, 8.0, 0.15, 2.0)


# On-board safety. The repetition is that of SAM S 703, a French recommendation: 900 Hz for less than half
# a second. No public document gives the tones of the speed control (KVB): they are estimated.


def buzzer(random, seconds, frequency):
    """A small loudspeaker behind the desk, driven by a square wave."""
    partials = [(frequency, 0), (3 * frequency, -13), (5 * frequency, -21), (7 * frequency, -30), (2 * frequency, -27)]
    return lines(random, seconds, partials)


@one_shot("z27500/signal_repetition")
def signal_repetition(random):
    return buzzer(random, 0.45, 900.0) * envelope(0.45, [(0, 0), (0.004, 1), (0.42, 0.9), (0.44, 0), (0.45, 0)])


@one_shot("z27500/speed_control_beep")
def speed_control_beep(random):
    return buzzer(random, 0.16, 1600.0) * envelope(0.16, [(0, 0), (0.004, 1), (0.13, 0.9), (0.15, 0), (0.16, 0)])


@loop("z27500/speed_control_alarm")
def speed_control_alarm(random):
    beep = buzzer(random, 0.4, 1600.0)
    return beep * envelope(0.4, [(0, 0), (0.005, 1), (0.215, 1), (0.22, 0), (0.4, 0)])


@loop("z27500/speed_control_emergency")
def speed_control_emergency(random):
    return buzzer(random, 1.0, 1600.0)


@loop("z27500/vigilance_tone")
def vigilance_tone(random):
    first = lines(random, 1.0, [(520, 0), (1040, -14)])
    second = lines(random, 1.0, [(660, 0), (1320, -14)])
    first_gain = envelope(1.0, [(0, 0), (0.01, 1), (0.48, 1), (0.5, 0), (1.0, 0)])
    second_gain = envelope(1.0, [(0, 0), (0.5, 0), (0.51, 1), (0.99, 1), (1.0, 0)])
    return first * first_gain + second * second_gain


@loop("z27500/sanding")
def sanding(random):
    air = noise(random, 4.0, [(900, 0.8, -6), (2600, 0.8, -2), (6000, 0.7, 0), (11000, 0.5, -6)])
    grain = noise(random, 4.0, [(3800, 0.12, 0), (7600, 0.12, -4)])
    return air * slow_variation(random, 4.0, 0.25, 6.0) + 0.6 * grain


@one_shot("z27500/contactor")
def contactor(random):
    clack = ringing(random, 0.25, [(640, 0.012, 0), (1450, 0.008, -6), (2900, 0.005, -12)])
    snap = burst(random, 0.25, [(1800, 0.6, 0), (4500, 0.6, -6)], 0.0008, 0.004)
    return clack + 0.5 * snap


@one_shot("z27500/track_brake")
def track_brake(random):
    clang = ringing(random, 0.8, [(180, 0.09, 0), (420, 0.06, -4), (1100, 0.035, -9), (2300, 0.02, -15)])
    clank = burst(random, 0.8, [(900, 0.8, 0), (3000, 0.7, -5)], 0.0015, 0.02)
    return clang + 0.6 * clank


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


def drop_on_ground(random):
    centre = random.uniform(1800.0, 6000.0)
    splash = burst(random, 0.06, [(centre, 0.6, 0), (centre / 4.0, 0.7, -9)], 0.0006, random.uniform(0.0015, 0.005))
    if random.random() < 0.3:
        # The bubble left in a puddle.
        splash += 0.5 * ringing(random, 0.06, [(random.uniform(1100.0, 3200.0), 0.009, 0)], start=0.006)
    return splash


@loop("rain/ground_light")
@stereo
def rain_ground_light(random):
    hiss = noise(random, 12.0, [(1100, 0.8, -8), (3200, 0.8, 0), (7500, 0.7, -3)])
    return drops(random, 12.0, 90.0, lambda: drop_on_ground(random)) + 0.45 * hiss


@loop("rain/ground_heavy")
@stereo
def rain_ground_heavy(random):
    hiss = noise(random, 12.0, [(260, 0.8, -9), (800, 0.8, -4), (2400, 0.9, 0), (6500, 0.8, -3)])
    splashes = drops(random, 12.0, 700.0, lambda: drop_on_ground(random))
    return hiss * slow_variation(random, 12.0, 0.12, 1.5) + 0.7 * splashes


@loop("rain/cab_roof")
@stereo
def rain_cab_roof(random):
    sheet = [(170, 0.030, 0), (310, 0.022, -2), (560, 0.013, -4), (980, 0.007, -9), (1900, 0.004, -17)]
    murmur = noise(random, 12.0, [(150, 0.6, -2), (420, 0.7, 0), (1100, 0.7, -9)])
    patter = drops(random, 12.0, 160.0, lambda: struck_plate(random, sheet))
    return patter + 0.5 * murmur * slow_variation(random, 12.0, 0.15, 1.5)


GLASS_MODES = [(420, 0.009, -4), (950, 0.006, -2), (1900, 0.004, 0), (3600, 0.0025, -5), (6200, 0.0015, -12)]


@loop("rain/windscreen_drops")
@stereo
def rain_windscreen_drops(random):
    return drops(random, 12.0, 85.0, lambda: struck_plate(random, GLASS_MODES))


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


@loop("rain/wiper_squeak")
def rain_wiper_squeak(random):
    # The rubber sticks and slips: a whistle that shudders and never holds.
    whistle = lines(random, 11.0, [(735, 0), (1470, -4), (2205, -7), (2940, -13), (3675, -17)], vibrato=2.5)
    second = lines(random, 11.0, [(1120, -5), (2240, -8), (3360, -15)], vibrato=2.0)
    shudder = 0.65 + 0.35 * np.sin(2.0 * np.pi * 31.0 * time_axis(11.0) + 1.5 * tone(11.0, 1.7))
    grain = noise(random, 11.0, [(780, 0.12, 0), (2300, 0.3, -7)])
    voices = whistle * slow_variation(random, 11.0, 0.6, 4.0) + second * slow_variation(random, 11.0, 0.7, 3.0)
    return voices * shudder + 0.3 * grain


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
        shutil.copy(settings, OUTPUT_DIRECTORY / settings.parent.name / "sounds.ron")


if __name__ == "__main__":
    main()
