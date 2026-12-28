"""Decks, railings and supports that follow a road, for the bridges over and under the line.

Frame of every bridge: `x` along the track towards Sète, `b` across it, positive to the right (town side), `h` above
the top of the rail. The origin is on track V1.
"""

import math
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import APPEARANCES, ARRISES, box, loft, round_bar, swept  # noqa: E402

APPEARANCES.update({
    "bridge_concrete": ("#A59F92", 0.0, 0.93),
    "bridge_concrete_dark": ("#7E786C", 0.0, 0.95),
    "bridge_road": ("#55544F", 0.0, 0.95),
    "bridge_road_marking": ("#D9D7CC", 0.0, 0.8),
    "bridge_paved_slope": ("#8A8375", 0.0, 0.95),
    "bridge_railing_brown": ("#4A3B31", 0.0, 0.7),
    "bridge_railing_beige": ("#B3A78F", 0.0, 0.65),
    "bridge_railing_blue": ("#1F4E8C", 0.0, 0.55),
    "bridge_rust": ("#8A4B28", 0.1, 0.85),
    "bridge_boardwalk": ("#857C70", 0.0, 0.9),
    "furniture_grey": ("#8F9698", 0.3, 0.5),
    "furniture_dark": ("#3A3D3F", 0.1, 0.5),
})  # fmt: skip
ARRISES.update({"bridge_concrete": 0.02})
CONCRETE, DARK, ROAD, MARKING = "bridge_concrete", "bridge_concrete_dark", "bridge_road", "bridge_road_marking"


class Way:
    """Middle of a deck seen from above: (x, b, height of the road) points. Offsets are positive on the side of +x
    for a way that goes towards -b."""

    def __init__(self, points, crossfall=0.0, level=0):
        self.points, self.crossfall = [tuple(map(float, point)) for point in points], crossfall
        if level == 2:
            self.points = without_small_bends(self.points)
        self.stations = [0.0]
        for first, second in zip(self.points, self.points[1:]):
            self.stations.append(self.stations[-1] + math.dist(first[:2], second[:2]))
        self.length = self.stations[-1]

    def normal(self, index):
        """Mitred at the bends."""
        before, after = max(index - 1, 0), min(index + 1, len(self.points) - 1)
        legs = [(first, second) for first, second in ((before, index), (index, after)) if first != second]
        units = [((self.points[b][0] - self.points[a][0]) / math.dist(self.points[a][:2], self.points[b][:2]),
                  (self.points[b][1] - self.points[a][1]) / math.dist(self.points[a][:2], self.points[b][:2])) for a, b in legs]  # fmt: skip
        first, last = units[0], units[-1]
        share = 1 / (1 + first[0] * last[0] + first[1] * last[1])
        return -(first[1] + last[1]) * share, (first[0] + last[0]) * share

    def place(self, station, offset=0.0, rise=0.0):
        station = min(max(station, 0.0), self.length)
        index = next(i for i in range(len(self.points) - 1) if station <= self.stations[i + 1] + 1e-9)
        share = (station - self.stations[index]) / (self.stations[index + 1] - self.stations[index])
        ends = [(self.points[i][0] + self.normal(i)[0] * offset, self.points[i][1] + self.normal(i)[1] * offset, self.points[i][2]) for i in (index, index + 1)]
        x, b, height = (first + (second - first) * share for first, second in zip(*ends))
        return x, b, height + rise + self.crossfall * offset

    def station_at(self, b, offset=0.0):
        """Where the line at this offset crosses a parallel of the track."""
        low, high = 0.0, self.length
        rising = self.place(high, offset)[1] > self.place(low, offset)[1]
        for _ in range(40):
            middle = (low + high) / 2
            if (self.place(middle, offset)[1] < b) == rising:
                low = middle
            else:
                high = middle
        return low

    def bends(self, start, end):
        return [start, *(station for station in self.stations if start + 0.05 < station < end - 0.05), end]


def without_small_bends(points, tolerance=0.4):
    """Seen from far away."""
    first, last = points[0], points[-1]
    length = math.dist(first[:2], last[:2])
    away = [abs((last[0] - first[0]) * (point[1] - first[1]) - (last[1] - first[1]) * (point[0] - first[0])) / length for point in points]
    farthest = max(range(len(points)), key=away.__getitem__)
    if away[farthest] < tolerance:
        return [first, last]
    return without_small_bends(points[: farthest + 1], tolerance)[:-1] + without_small_bends(points[farthest:], tolerance)


def ribbon(way, section, start, end):
    """Solid of a constant section: (offset, rise above the road) points."""
    return loft([[way.place(station, *point) for point in section] for station in way.bends(start, end)])


def strip(way, offsets, rises, start, end):
    (left, right), (low, high) = offsets, rises
    return ribbon(way, [(left, low), (right, low), (right, high), (left, high)], start, end)


def spread(start, end, spacing):
    count = max(1, round((end - start) / spacing))
    return [start + (end - start) * index / count for index in range(count + 1)]


def flat_post(way, station, offset, foot, top, along, across):
    """Upright bar with its sides along the way."""
    x0, b0, low = way.place(station, offset, foot)
    ahead = way.place(min(station + 0.1, way.length), offset)
    behind = way.place(max(station - 0.1, 0), offset)
    run = math.dist(ahead[:2], behind[:2])
    forward = ((ahead[0] - behind[0]) / run * along / 2, (ahead[1] - behind[1]) / run * along / 2)
    side = (-forward[1] / along * across, forward[0] / along * across)
    outline = [(x0 + s * forward[0] + t * side[0], b0 + s * forward[1] + t * side[1], low) for s, t in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    return swept(outline, (0, 0, top - foot))


def bar_railing(structure, way, material, offset, start, end, foot, height, post_spacing=2.0, bar_spacing=0.3):
    """Upright bars between two rails."""
    level = structure.level
    structure.add(material, strip(way, (offset - 0.035, offset + 0.035), (foot + height - 0.05, foot + height), start, end), plain=True)
    if level == 2:
        return
    structure.add(material, strip(way, (offset - 0.02, offset + 0.02), (foot + 0.1, foot + 0.14), start, end), plain=True)
    for station in spread(start, end, post_spacing if level == 0 else 2 * post_spacing):
        structure.add(material, flat_post(way, station, offset, foot, foot + height - 0.05, 0.06, 0.05), plain=True)
    if level == 0:
        for station in spread(start, end, bar_spacing)[1:-1]:
            structure.add(material, flat_post(way, station, offset, foot + 0.14, foot + height - 0.05, 0.02, 0.02), plain=True)


def rail_barrier(structure, way, material, offset, start, end, foot, rises, post_spacing=2.5, half_width=0.05, half_height=0.06):
    """Horizontal rails on strong posts."""
    for rise in rises if structure.level < 2 else rises[-1:]:
        structure.add(material, strip(way, (offset - half_width, offset + half_width), (foot + rise - half_height, foot + rise + half_height), start, end), plain=True)
    if structure.level < 2:
        for station in spread(start, end, post_spacing * (1 + structure.level)):
            structure.add(material, flat_post(way, station, offset, foot, foot + rises[-1], 0.12, 0.09), plain=True)


def screen(structure, way, material, offset, start, end, foot, height, lean=0.0, post_spacing=2.5):
    """Mesh panels that keep people and objects away from the wires."""
    for low, high in ((foot, foot + 0.06), (foot + height - 0.06, foot + height)):
        shift = lean * (high - foot) / height
        structure.add(material, strip(way, (offset + shift - 0.03, offset + shift + 0.03), (low, high), start, end), plain=True)
    panel = [(offset - 0.008, foot), (offset + 0.008, foot), (offset + lean + 0.008, foot + height), (offset + lean - 0.008, foot + height)]
    structure.add("steel_mesh", ribbon(way, panel, start, end), plain=True)
    if structure.level < 2:
        for station in spread(start, end, post_spacing):
            foot_place, top = way.place(station, offset, foot), way.place(station, offset + lean, foot + height)
            structure.add(material, round_bar(foot_place, top, 0.05, 4), plain=True)


def crossing_range(way, edges, b):
    """How far a support parallel to the track reaches under the deck."""
    reaches = [way.place(way.station_at(b, edge), edge) for edge in edges]
    return min(reaches)[0], max(reaches)[0], min(place[2] for place in reaches)


def column_pier(structure, way, edges, b, soffit, foot, cap=(1.0, 0.9), column_spacing=3.4, radius=0.4):
    """Cap beam on round columns."""
    low, high, road = crossing_range(way, edges, b)
    top, (width, depth) = road - soffit, cap
    structure.add(CONCRETE, box((low + 0.3, high - 0.3), (b - width / 2, b + width / 2), (top - depth, top)))
    if structure.level == 2:
        structure.add(DARK, box((low + 1.2, high - 1.2), (b - radius, b + radius), (foot, top - depth)))
        return
    for x in spread(low + 1.4, high - 1.4, column_spacing):
        structure.add(CONCRETE, round_bar((x, b, foot), (x, b, top - depth), radius, (12, 6)[structure.level]))


def wall_pier(structure, way, edges, b, soffit, foot, thickness, taper=0.0):
    """Full wall, narrower at its foot by `taper` on each side."""
    low, high, road = crossing_range(way, edges, b)
    low, high, top = low + 0.5, high - 0.5, road - soffit
    outline = [(low + taper, b - thickness / 2, foot), (high - taper, b - thickness / 2, foot), (high, b - thickness / 2, top), (low, b - thickness / 2, top)]
    structure.add(CONCRETE, swept(outline, (0, thickness, 0)))


def paved_slope(structure, x_range, foot, top):
    """Paving on the bank under a deck, from (b, height) to (b, height)."""
    (b0, h0), (b1, h1) = foot, top
    outline = [(x_range[0], b0, h0), (x_range[0], b1, h1), (x_range[0], b1, h1 - 0.5), (x_range[0], b0, h0 - 0.5)]
    structure.add("bridge_paved_slope", swept(outline, (x_range[1] - x_range[0], 0, 0)))
