"""What the models of Montpellier Saint-Roch share: levels, places and materials. Sources: REFERENCES.md.

Site frame, in metres: `x` along the platforms towards Sète, `b` across them towards the town, `h` above the top of
the rail. The models keep this frame and the same origin.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import APPEARANCES, ARRISES  # noqa: E402

APPEARANCES.update({
    "station_concrete": ("#A19C92", 0.0, 0.9),
    "soffit_concrete": ("#958E81", 0.0, 0.95),
    "deck_paving": ("#C2BAAB", 0.0, 0.9),
    "planted_roof": ("#6A5B43", 0.0, 0.98),
    "pillar_yellow": ("#D6A32B", 0.0, 0.7),
    "pillar_green": ("#4C5B56", 0.0, 0.75),
    "pillar_blue_grey": ("#4B535C", 0.0, 0.75),
    "pillar_white": ("#D6D4CC", 0.0, 0.75),
    "smooth_ceiling": ("#B9B6AE", 0.0, 0.85),
    "cabinet_white": ("#D9DAD6", 0.0, 0.5),
    "lift_blue_light": ("#2F49F0", 0.0, 0.3),
    "cladding_dark": ("#5B6166", 0.2, 0.5),
    "clock_digits": ("#FF8A1E", 0.0, 0.4),
    # Translucent cushions of the vault: the build makes this name see-through.
    "rooflight": ("#BFCAD2", 0.0, 0.35),
    "cladding_grey": ("#A7AAAB", 0.35, 0.45),
    "wood_slats": ("#8B6F5D", 0.0, 0.85),
    "vault_white": ("#E3E5E4", 0.0, 0.5),
    "escalator_steps": ("#4A4C4E", 0.5, 0.5),
    "tactile_yellow": ("#D9B63A", 0.0, 0.6),
    "sign_face_dark": ("#22272C", 0.0, 0.4),
    "bare_steel": ("#9A9C9C", 0.8, 0.35),
    "rubber": ("#1E1E1F", 0.0, 0.85),
    "label_red": ("#A83A30", 0.0, 0.6),
    "interior_wall": ("#D8D8D4", 0.0, 0.5),
    "timber": ("#A58C62", 0.0, 0.8),
    "painted_iron_ochre": ("#CDBE94", 0.0, 0.6),
    # The game lights this one by day too.
    "covered_lamp": ("#E9E8DF", 0.0, 0.3),
    "car_park_panel": ("#9C6150", 0.0, 0.8),
    "car_park_panel_pale": ("#B0A8A0", 0.0, 0.8),
    "car_park_panel_dark": ("#8B5647", 0.0, 0.8),
    "asphalt": ("#4B4A48", 0.0, 0.95),
    "flat_roof_dark": ("#55565A", 0.0, 0.9),
    "station_joinery": ("#2E3332", 0.1, 0.5),
    "white_limestone": ("#D6CFBF", 0.0, 0.9),
    "render_pale_cream": ("#D8C6A2", 0.0, 0.92),
    "carved_white_limestone": ("#D6CFBF", 0.0, 0.9),
})  # fmt: skip
ARRISES.update({"station_concrete": 0.02, "white_limestone": 0.014, "carved_white_limestone": 0.012})

PLATFORM = 0.55
# Top of the deck: north-east square, under the concourse, south-west square.
DECK_NORTH, DECK, DECK_SOUTH = 7.15, 6.95, 6.65
SOFFIT = 6.2
ROOF = 10.85
FAR_EDGE, NEAR_EDGE = -60.0, -13.5
CONCOURSE = (-71.0, 124.0)
# Openings over the tracks, through the deck and the roofs beside the vault: x range, b range.
FAR_WELLS = [((-46, -38), (-59, -48)), ((-15, -7), (-59, -48)), ((46, 55), (-57, -48)), ((95, 104), (-57, -48))]
NEAR_WELLS = [((-51, -42), (-28.3, -21)), ((-12, -3), (-28.3, -21)), ((46, 55), (-28.3, -20.7)), ((95, 104), (-28.3, -20.7))]
WELLS = FAR_WELLS + NEAR_WELLS
# Rows of pillars of the two islands. On the first one they stand nearer to track C.
ISLANDS = (-32.7, -45.0)
VAULT_AXIS = -37.9
# Stairs through the openings: top and foot along x, middle in b. The first two flights of each island start from
# the middle of the station and go down away from it.
STAIR_HALF_WIDTH = 1.2
STAIRS = (
    (-42.0, -54.0, -30.8), (-12.0, 0.0, -30.8), (46.0, 58.0, -30.8),
    (-37.0, -49.0, -45.0), (-15.0, -3.0, -45.0), (45.0, 57.0, -45.0),
)  # fmt: skip


def deck_openings():
    """Holes of the deck: the wells, wider where a stair goes up through them, and those of the other stairs."""
    holes = []
    for x_range, (low, high) in WELLS:
        through = [b for top, foot, b in STAIRS if x_range[0] <= top <= x_range[1] and low - 4 < b < low]
        holes.append((x_range, (min([low, *(b - STAIR_HALF_WIDTH - 0.1 for b in through)]), high)))
    for top, foot, b in STAIRS:
        if b == ISLANDS[1]:
            away = 7.0 if foot > top else -7.0
            holes.append((tuple(sorted((top, top + away))), (b - STAIR_HALF_WIDTH - 0.1, b + STAIR_HALF_WIDTH + 0.1)))
    return holes
