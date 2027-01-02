"""Finishes of the CC 6500, added to those of the trains. Colours were compared with photos of CC 6530 in 2013."""

from ..bb63500 import materials as shunter  # noqa: F401, adds its finishes, and those of the BB 26000 and of the wagons
from ..shared.steel_shapes import APPEARANCES, OPACITIES

# name: (sRGB colour, metallic, roughness)
APPEARANCES |= {
    "tee_grey": ("#9EA2A3", 0.15, 0.4),
    "tee_red": ("#7C1828", 0.0, 0.36),
    "tee_orange": ("#DF5A1E", 0.0, 0.4),
    "tee_slate": ("#46535A", 0.0, 0.42),
    "tee_roof": ("#8C908F", 0.05, 0.6),
    "roof_slate": ("#58646A", 0.0, 0.6),
    "gear_slate": ("#525F64", 0.0, 0.58),
    "gear_slate_dark": ("#424C50", 0.0, 0.62),
    "buffer_slate": ("#3C484C", 0.1, 0.55),
    "marking_black": ("#1A1B1E", 0.0, 0.5),
    "marking_yellow": ("#D9B423", 0.0, 0.55),
    "plate_rim": ("#D5D6D2", 0.1, 0.4),
    "rail_steel": ("#B4B7B6", 0.75, 0.32),
    "cock_red": ("#B3201E", 0.0, 0.45),
    "express_glass": ("#1C262B", 0.0, 0.04),
    "roof_mesh": ("#4A5051", 0.2, 0.75),
    "insulator_brown": ("#5A3A30", 0.0, 0.3),
    "earth_braid": ("#74685A", 0.3, 0.7),
    "resistor_dark": ("#22211F", 0.2, 0.8),
}
OPACITIES |= {"express_glass": 0.42}
