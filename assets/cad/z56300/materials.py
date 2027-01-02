"""Finishes of the Z 56300, added to those of the other trains. Colours were compared on daylight photos."""

from ..bb26000 import locomotive_materials  # noqa: F401
from ..freight_wagons import wagon_materials  # noqa: F401, both add their finishes
from ..shared.steel_shapes import APPEARANCES, OPACITIES
from ..z27500 import saloon_materials  # noqa: F401, those of the saloon

# name: (sRGB colour, metallic, roughness)
APPEARANCES |= {
    "body_silver": ("#8C8E8F", 0.3, 0.34),
    "skirt_silver": ("#67655F", 0.2, 0.45),
    "line_red": ("#CB1226", 0.0, 0.32),
    "door_red": ("#D01014", 0.0, 0.34),
    "line_navy": ("#161D4B", 0.0, 0.34),
    "window_panel": ("#55534D", 0.1, 0.45),
    "window_surround": ("#B9BBBA", 0.5, 0.35),
    "nose_mask": ("#474541", 0.2, 0.42),
    "nose_frit": ("#101214", 0.0, 0.12),
    "roof_silver": ("#7D7D79", 0.25, 0.5),
    "roof_rib": ("#7B7B78", 0.3, 0.5),
    "roof_shadow": ("#2A2A29", 0.1, 0.85),
    "roof_cover": ("#9A9B98", 0.3, 0.45),
    "roof_box": ("#6C6B67", 0.3, 0.6),
    "boot_brown": ("#4B453E", 0.0, 0.7),
    "joint_dark": ("#1B1C1D", 0.0, 0.8),
    "hollow_dark": ("#121313", 0.0, 0.95),
    "door_handrail": ("#C2C4C3", 0.9, 0.28),
    "door_edge": ("#C9CAC7", 0.1, 0.4),
    "kick_plate": ("#66625C", 0.5, 0.5),
    "gear_grey": ("#4D4842", 0.1, 0.72),
    "gear_dust": ("#5A5146", 0.0, 0.85),
    "gear_damper": ("#7C817F", 0.1, 0.5),
    "gear_spring": ("#2B2A29", 0.3, 0.6),
    "gear_hose": ("#1B1A19", 0.0, 0.8),
    "window_rubber": ("#161616", 0.0, 0.6),
    "warning_yellow": ("#E0B41C", 0.0, 0.5),
    "lamp_housing": ("#A9AFB1", 0.3, 0.3),
    "headlight": ("#E9EDEC", 0.0, 0.08),
    "tail_light": ("#6E1510", 0.0, 0.12),
    "lamp_cover_glass": ("#DCE6EA", 0.0, 0.03),
    "lamp_lens": ("#C8D0D2", 0.2, 0.1),
    "number_white": ("#E4E5E2", 0.0, 0.5),
    "interior_seat": ("#4A2530", 0.0, 0.92),
    "interior_seat_headrest": ("#A3182B", 0.0, 0.7),
    "interior_seat_shell": ("#D6D5D0", 0.0, 0.45),
    "interior_floor": ("#5E6063", 0.0, 0.8),
    "interior_rail": ("#A9A56E", 0.1, 0.4),
    # The cab seen through the windows from outside: not lit like the saloon.
    "cabin_lining": ("#7E8184", 0.0, 0.7),
    "cabin_desk": ("#3A4049", 0.0, 0.6),
    "cabin_dark": ("#1B1E23", 0.0, 0.75),
}
OPACITIES |= {"lamp_cover_glass": 0.18}
