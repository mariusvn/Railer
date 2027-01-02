"""Finishes of the BB 63500, added to those of the trains. Colours were compared on daylight photos."""

from ..bb26000 import locomotive_materials  # noqa: F401
from ..freight_wagons import wagon_materials  # noqa: F401, both add their finishes
from ..shared.steel_shapes import APPEARANCES, OPACITIES

# name: (sRGB colour, metallic, roughness)
APPEARANCES |= {
    "shunter_orange": ("#E07B46", 0.0, 0.42),
    "shunter_brown": ("#33272A", 0.0, 0.45),
    "shunter_white": ("#CDCFC6", 0.0, 0.45),
    "shunter_grey": ("#A3A59B", 0.0, 0.5),
    "shunter_roof": ("#3B2F30", 0.0, 0.62),
    "shunter_frame": ("#565854", 0.0, 0.6),
    "shunter_bogie": ("#4A443C", 0.0, 0.75),
    "shunter_box": ("#59544B", 0.0, 0.66),
    "shunter_number": ("#55606A", 0.0, 0.5),
    "buffer_dark": ("#34383A", 0.2, 0.55),
    "filter_mesh": ("#3A2A1A", 0.2, 0.85),
    "filter_wire": ("#7A5B38", 0.3, 0.7),
    "deep_shadow": ("#0D0C0B", 0.0, 0.95),
    "soot": ("#1E1B1A", 0.0, 0.9),
    "tread_plate": ("#4A4744", 0.2, 0.75),
    "tank_dirty": ("#5F5D56", 0.0, 0.6),
    "window_rubber": ("#161616", 0.0, 0.6),
    "shunter_glass": ("#1C262B", 0.0, 0.04),
    "headlight": ("#E9EDEC", 0.0, 0.08),
    "tail_light": ("#6E1510", 0.0, 0.12),
    "lamp_rim": ("#7A7D7A", 0.4, 0.45),
    "cabin_lining": ("#8B8A7E", 0.0, 0.7),
    "cabin_desk": ("#8A5A22", 0.0, 0.5),
    "cabin_dark": ("#25262A", 0.0, 0.75),
    "interior_dark": ("#25262A", 0.0, 0.75),
    "sign_white": ("#D8D8D2", 0.0, 0.5),
    "sign_red": ("#A3241E", 0.0, 0.5),
    "horn_black": ("#1D1E20", 0.1, 0.5),
}
OPACITIES |= {"shunter_glass": 0.42}
