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
    "interior_window_frame": ("#C9D0CB", 0.0, 0.5),
    # Painted units of the saloons and of their platforms, see inside.py.
    "corail_leathercloth": ("#A62812", 0.0, 0.4),
    "corail_seam": ("#6E2014", 0.0, 0.6),
    "corail_shell_white": ("#D6D2C5", 0.0, 0.34),
    "corail_table_panel": ("#C6C2B5", 0.0, 0.42),
    "corail_shell_dark": ("#3B3A3E", 0.0, 0.4),
    "corail_shell_dark_panel": ("#333236", 0.0, 0.5),
    "corail_latch": ("#8C8A84", 0.0, 0.45),
    "corail_pocket": ("#4B4842", 0.0, 0.8),
    "corail_cord": ("#C9C6BC", 0.0, 0.8),
    "corail_slip": ("#E4E2DA", 0.0, 0.35),
    "corail_velour_dark": ("#2F2F36", 0.0, 0.95),
    "corail_velour_light": ("#A4A4A2", 0.0, 0.95),
    "corail_headcloth": ("#D2481B", 0.0, 0.95),
    "corail_curtain": ("#CC6A22", 0.0, 0.95),
    "corail_curtain_hem": ("#B85C1C", 0.0, 0.95),
    "corail_carpet": ("#96391F", 0.0, 0.98),
    "corail_rubber": ("#2C2A28", 0.0, 0.72),
    "corail_table": ("#6B6863", 0.3, 0.38),
    "corail_alu": ("#B2B3B1", 0.7, 0.38),
    "corail_slot": ("#1B1A19", 0.0, 0.85),
    "corail_wall_white": ("#D5D0C2", 0.0, 0.42),
    "corail_wall_dark": ("#57514B", 0.0, 0.5),
    "corail_window": ("#CFCAB9", 0.0, 0.45),
    "corail_heater": ("#6A655E", 0.0, 0.5),
    "corail_ceiling": ("#D0CABC", 0.0, 0.7),
    "corail_fascia": ("#BDB8AD", 0.0, 0.38),
    "corail_mirror": ("#1E1B18", 0.0, 0.07),
    "corail_smoked": ("#14120F", 0.0, 0.07),
    "corail_header": ("#A5A199", 0.0, 0.45),
    "corail_platform_wall": ("#CBC8BE", 0.0, 0.4),
    "corail_shelf": ("#77736C", 0.0, 0.5),
    "corail_step_edge": ("#8A8883", 0.6, 0.45),
    "corail_notice": ("#DAD7CC", 0.0, 0.3),
    "corail_wheel_yellow": ("#D8B222", 0.0, 0.4),
}
OPACITIES["coach_glass"] = 0.4
