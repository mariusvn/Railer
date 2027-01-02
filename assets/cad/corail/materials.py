"""Finishes of the Corail coaches, added to those of the trains. Colours were compared on daylight photos.

The inside uses the names that content/surfaces.ron knows: the engine lights them at night.
"""

from ..freight_wagons import wagon_materials  # noqa: F401, adds its finishes
from ..shared.steel_shapes import APPEARANCES, OPACITIES
from ..z27500 import saloon_materials  # noqa: F401, adds its finishes

# name: (sRGB colour, metallic, roughness)
APPEARANCES |= {
    "coach_dark": ("#47474C", 0.0, 0.45),
    "coach_light": ("#D6D6CF", 0.0, 0.42),
    "coach_blue": ("#172660", 0.0, 0.4),
    "coach_green": ("#57B536", 0.0, 0.42),
    "coach_yellow": ("#E5B32B", 0.0, 0.42),
    # The roof and the underside: names that leave more of the texture to the sides.
    "reefer_roof": ("#454444", 0.0, 0.62),
    "hidden_steel": ("#3A3A3C", 0.0, 0.7),
    "coach_end": ("#3D3D40", 0.0, 0.62),
    "coach_orange": ("#E8672F", 0.0, 0.42),
    "coach_door_white": ("#CDD2D4", 0.0, 0.42),
    "coach_frame": ("#3A3A3C", 0.0, 0.7),
    "coach_step": ("#4B4B4C", 0.2, 0.75),
    "window_alu": ("#A9ACAC", 0.75, 0.4),
    "window_gasket": ("#121214", 0.0, 0.7),
    "roof_joint": ("#2B2A2A", 0.0, 0.8),
    "grille_light": ("#BDBCB2", 0.0, 0.5),
    "bellows_rubber": ("#1E1E21", 0.0, 0.55),
    "coach_bogie": ("#58524A", 0.0, 0.78),
    "coach_cast": ("#655E54", 0.0, 0.74),
    "spring_rubber": ("#2D2B29", 0.0, 0.8),
    "disc_dull": ("#6A4A36", 0.4, 0.6),
    "box_grey": ("#55524C", 0.0, 0.7),
    "buffer_dark": ("#262729", 0.1, 0.6),
    "buffer_grease": ("#1B1917", 0.0, 0.35),
    "handle_steel": ("#B5B8B8", 0.85, 0.35),
    "tail_light": ("#7A1712", 0.0, 0.12),
    "lamp_socket": ("#1A1A1B", 0.0, 0.8),
    # A coach has none: see `lenses` in ends.py.
    "headlight": ("#1A1A1B", 0.0, 0.8),
    "lamp_rim": ("#6E7072", 0.5, 0.45),
    "coach_glass": ("#1B2427", 0.0, 0.04),
    # Inside: the seats of the second class in red leathercloth, those of the first in striped velour.
    "interior_seat_headrest": ("#9E2C1C", 0.0, 0.42),
    "interior_seat": ("#5A5A62", 0.0, 0.95),
    "interior_seat_first_headrest": ("#CC4A22", 0.0, 0.95),
    "interior_seat_shell": ("#CFCBBE", 0.0, 0.45),
    "interior_seat_panel": ("#4A4440", 0.0, 0.6),
    "interior_carpet": ("#8E3A26", 0.0, 0.98),
    "interior_floor_mat": ("#3A332D", 0.0, 0.9),
    "interior_wall": ("#CFC8B6", 0.0, 0.5),
    "interior_ceiling": ("#DAD5C8", 0.0, 0.7),
    "interior_blind": ("#CF7428", 0.0, 0.95),
    "interior_display": ("#17130F", 0.0, 0.12),
    "interior_maroon": ("#B4522A", 0.0, 0.45),
    "interior_window_frame": ("#C9D0CB", 0.0, 0.5),
}
OPACITIES["coach_glass"] = 0.4
