"""Pont de Sète: street over the south-west end of the station, with the stairs down to the platforms.
Sources: REFERENCES.md."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from montpellier_site import ISLANDS, PLATFORM  # noqa: E402
from structure_shapes import Structure, beam, between, box, loft, prism, round_bar  # noqa: E402

# Across the bridge: b, height of the street, and the two edges in x.
STATIONS = [(-58, 6.3, 139, 157.0), (-45, 6.4, 139, 157.8), (-28, 6.4, 139, 159.5), (-8, 6.2, 139, 160.5), (6, 5.65, 139.5, 161), (27, 5.05, 140.3, 161)]
CARRIAGEWAY = (141.6, 153.6)
THICKNESS = 0.5
# Flights back under the bridge: middle in b, outer end, and height there. The way out runs beside each of them.
STAIRS = ((ISLANDS[0], 164.6, 5.9), (ISLANDS[1], 162.9, 5.9), (-16.1, 167.8, 5.1))
FLIGHT_WIDTH = 1.5
FRAME = "painted_iron_ochre"


def strip(stations, rise, depth):
    return loft([[(x0, b, top + rise - depth), (x1, b, top + rise - depth), (x1, b, top + rise), (x0, b, top + rise)] for b, top, x0, x1 in stations])


def deck(structure, level):
    structure.add("station_concrete", strip(STATIONS, -0.1, THICKNESS))
    structure.add("asphalt", strip([(b, top, *CARRIAGEWAY) for b, top, _, _ in STATIONS], 0, 0.1))
    structure.add("deck_paving", strip([(b, top, x0, CARRIAGEWAY[0]) for b, top, x0, _ in STATIONS], 0.12, 0.3), strip([(b, top, CARRIAGEWAY[1], x1) for b, top, _, x1 in STATIONS], 0.12, 0.3))
    if level == 0:
        for x in (147.55, 147.75):
            structure.add("sign_letters", strip([(b, top, x - 0.05, x + 0.05) for b, top, _, _ in STATIONS], 0.006, 0.02))
    if level < 2:
        # Low enough to be seen, and still above the contact wire of the game, 5.5 m over the rail.
        for index in range(18 if level == 0 else 9):
            x = 139.7 + index * (1.05 if level == 0 else 2.1)
            structure.add("station_concrete", box((x - 0.2, x + 0.2), (-45, -8), (5.62, 5.75)), plain=True)
    railing(structure, [(x1 - 0.15, b, top) for b, top, _, x1 in STATIONS], level)
    railing(structure, [(x0 + 0.15, b, top) for b, top, x0, _ in STATIONS[3:]], level)
    for row in (*ISLANDS, -17.6):
        structure.add("station_concrete", box((139, 158.6), (row - 0.42, row + 0.42), (4.75, 5.72)))
        for x in (142, 149, 156.5):
            structure.add("station_concrete", box((x - 0.6, x + 0.6), (row - 0.5, row + 0.5), (PLATFORM - 0.6, 4.75)))
    structure.add("station_concrete", box((139, 157), (-58.4, -57.9), (-0.4, 5.75)), box((139.5, 160.8), (-8.6, -8), (-0.4, 5.5)), box((140.5, 161), (26.4, 27), (-0.4, 4.5)))


def railing(structure, points, level):
    """Galvanised guard rail along (x, b, street height) points."""
    lift = lambda point, height: (point[0], point[1], point[2] + 0.12 + height)
    for start, end in zip(points, points[1:]):
        structure.add("galvanised_steel", beam(lift(start, 1.1), lift(end, 1.1), 0.06, 0.05))
        if level == 2:
            continue
        structure.add("galvanised_steel", beam(lift(start, 0.12), lift(end, 0.12), 0.04, 0.04))
        if level:
            structure.add("steel_mesh", beam(lift(start, 0.6), lift(end, 0.6), 0.01, 0.9))
            continue
        length = max(abs(end[0] - start[0]), abs(end[1] - start[1]))
        posts, bars = max(1, round(length / 1.8)), max(1, round(length / 0.18))
        for index in range(posts + 1):
            foot = between(start, end, index / posts)
            structure.add("galvanised_steel", round_bar(lift(foot, -0.02), lift(foot, 1.1), 0.03, 6))
        for index in range(bars):
            foot = between(start, end, (index + 0.5) / bars)
            structure.add("galvanised_steel", round_bar(lift(foot, 0.12), lift(foot, 1.1), 0.009, 3), plain=True)


def stairs(name, row, outer, top, level):
    structure = Structure(name, level)
    run = 1.75 * (top - PLATFORM)
    foot = outer - 1.4 - run
    edge = 157.6 if row == ISLANDS[1] else 159.2 if row == ISLANDS[0] else 160.3
    flight = (row - FLIGHT_WIDTH, row - 0.05)
    way = (row + 0.05, row + FLIGHT_WIDTH)
    street = 6.35
    # Way out, sloping when the outer landing is lower.
    structure.add("station_concrete", prism("b", [(edge, street + 0.05), (outer - 1.4, top), (outer - 1.4, top - 0.25), (edge, street - 0.25)], way))
    structure.add("station_concrete", box((outer - 1.4, outer), (flight[0], way[1]), (top - 0.25, top)))
    if level < 2:
        steps = round((top - PLATFORM) / 0.17) if level == 0 else 8
        going, rise = run / steps, (top - PLATFORM) / steps
        outline = [(outer - 1.4, top - 0.35)]
        for index in range(steps):
            x, height = outer - 1.4 - index * going, top - index * rise
            outline += [(x, height), (x, height - rise)] if index else [(x, height - rise)]
        outline += [(foot, PLATFORM), (foot + 0.7, PLATFORM)]
        kept = [point for index, point in enumerate(outline) if index == 0 or point != outline[index - 1]]
        structure.add("station_concrete", prism("b", kept, flight), plain=True)
    else:
        structure.add("station_concrete", prism("b", [(outer - 1.4, top), (foot, PLATFORM), (foot + 0.7, PLATFORM), (outer - 1.4, top - 0.4)], flight))
    # Solid side of the flight and pillar under the landing.
    for b in (flight[0] - 0.08, row):
        structure.add("station_concrete", prism("b", [(outer - 1.4, top + 0.2), (foot, PLATFORM + 0.2), (foot, PLATFORM), (foot + 0.5, PLATFORM), (outer - 1.4, top - 0.5)], (b - 0.05, b + 0.05)))
    structure.add("station_concrete", box((outer - 1.1, outer - 0.6), (row - 0.35, row + 0.35), (PLATFORM - 0.6, top - 0.25)))
    if level == 2:
        return structure
    guard = lambda x, b, height: (x, b, height - 0.12)
    railing(structure, [guard(outer - 0.05, flight[0], top), guard(outer - 0.05, way[1], top)], level)
    railing(structure, [guard(outer - 0.05, way[1] - 0.04, top), guard(outer - 1.4, way[1] - 0.04, top), guard(edge, way[1] - 0.04, street + 0.05)], level)
    railing(structure, [guard(outer - 1.4, flight[0] - 0.08, top), guard(foot, flight[0] - 0.08, PLATFORM)], level)
    # Tubular frame that carries the direction signs.
    for x in (edge + 0.3, outer - 0.15):
        for b in (flight[0] + 0.06, way[1] - 0.1):
            if x > edge + 1 or b > row:
                structure.add(FRAME, box((x - 0.06, x + 0.06), (b - 0.06, b + 0.06), (top - 0.2, top + 2.6)))
    structure.add(FRAME, box((edge + 0.3, outer - 0.09), (way[1] - 0.16, way[1] - 0.04), (top + 2.5, top + 2.62)), box((outer - 0.21, outer - 0.09), (flight[0], way[1] - 0.04), (top + 2.5, top + 2.62)))
    structure.add("sign_face_dark", box((outer - 0.14, outer - 0.08), (row - 0.9, row + 0.9), (top + 2.1, top + 2.5)))
    return structure


def bridge(level):
    structure = Structure("street_bridge", level)
    deck(structure, level)
    return structure.assembly(*(stairs(f"bridge_stairs_{index + 1}", *place, level) for index, place in enumerate(STAIRS)))


MODELS = {"montpellier_street_bridge": bridge}
