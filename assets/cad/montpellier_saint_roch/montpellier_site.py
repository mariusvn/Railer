"""What the models of Montpellier Saint-Roch share: levels, places and materials. Sources: REFERENCES.md.

Site frame, in metres: `x` along the platforms towards Sète, `b` across them towards the town, `h` above the top of
the rail. The five models keep this frame and the same origin.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import APPEARANCES, ARRISES  # noqa: E402

APPEARANCES.update({
    "station_concrete": ("#A19C92", 0.0, 0.9),
    "soffit_concrete": ("#7C776E", 0.0, 0.95),
    "deck_paving": ("#C2BAAB", 0.0, 0.9),
    "brown_gravel": ("#5E4B44", 0.0, 0.95),
    "cladding_grey": ("#A7AAAB", 0.35, 0.45),
    "terracotta_slats": ("#8C5545", 0.0, 0.85),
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
# Middle of the two island platforms.
ISLANDS = (-31.6, -45.0)
VAULT_AXIS = -37.9
