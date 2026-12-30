"""Finishes of the BB 26000, added to those of the Z 27500. Colours were compared on daylight photos."""

from ..shared.steel_shapes import APPEARANCES, OPACITIES
from ..z27500 import train_materials  # noqa: F401, adds the common finishes

# name: (sRGB colour, metallic, roughness)
PAINTS = {
    "paint_orange": ("#D9601F", 0.0, 0.42),
    "paint_light_grey": ("#A2A49D", 0.0, 0.45),
    "paint_dark_grey": ("#4B565E", 0.0, 0.45),
    "paint_roof_grey": ("#565C5F", 0.0, 0.62),
    "paint_cream": ("#A89C80", 0.0, 0.7),
}
APPEARANCES |= PAINTS | {
    # Duller than the one of the Z 27500: years of dust.
    "roof_metal": ("#77776F", 0.3, 0.68),
    "louvre_paint": ("#4A443D", 0.0, 0.62),
    "louvre_shadow": ("#171513", 0.0, 0.9),
    "radiator_slat": ("#26282B", 0.2, 0.55),
    "locomotive_glass": ("#1C262B", 0.0, 0.04),
    "locomotive_lining": ("#3E4347", 0.0, 0.85),
    "number_dark": ("#33393D", 0.0, 0.5),
    "tail_lens": ("#8E1712", 0.0, 0.12),
    "buffer_red": ("#7B2F2A", 0.0, 0.6),
    "buffer_head": ("#4A302B", 0.1, 0.62),
    "buffer_grease": ("#1C1B1A", 0.0, 0.42),
    "plow_steel": ("#443E36", 0.1, 0.85),
    "step_steel": ("#6F7476", 0.3, 0.6),
    "cock_yellow": ("#D9B21A", 0.0, 0.5),
    "coupling_green": ("#5E9A3A", 0.0, 0.5),
    "skirt_blue_grey": ("#5A6873", 0.0, 0.5),
    "bogie_plate": ("#574C3C", 0.0, 0.88),
    "porcelain": ("#5A4438", 0.0, 0.3),
    "white_insulator": ("#C9C8C0", 0.0, 0.25),
    "roof_floor": ("#6B6152", 0.0, 0.85),
    "horn_aluminium": ("#C2C4C2", 0.9, 0.35),
    "collector_copper": ("#6E4A44", 0.3, 0.6),
    "roof_works": ("#6B675F", 0.2, 0.7),
    "underframe_works": ("#46443F", 0.0, 0.85),
}
OPACITIES |= {"locomotive_glass": 0.42}
