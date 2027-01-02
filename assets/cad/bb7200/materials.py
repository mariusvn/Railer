"""Finishes of the BB 7200, added to those of the BB 26000 and of the wagons. Colours were compared on daylight photos."""

from ..bb26000 import locomotive_materials  # noqa: F401
from ..freight_wagons import wagon_materials  # noqa: F401, both add their finishes
from ..shared.steel_shapes import APPEARANCES, OPACITIES

# name: (sRGB colour, metallic, roughness)
APPEARANCES |= {
    "concrete_grey": ("#ADADA3", 0.0, 0.45),
    "concrete_orange": ("#D05A24", 0.0, 0.42),
    "slate_grey": ("#55606B", 0.0, 0.45),
    "eave_white": ("#CBCCC5", 0.0, 0.45),
    "roof_slate": ("#6E7A84", 0.0, 0.55),
    "roof_deck": ("#57534C", 0.0, 0.85),
    "filter_frame": ("#8F8B7E", 0.5, 0.55),
    "filter_blade": ("#413930", 0.35, 0.6),
    "scraper_steel": ("#3D3833", 0.1, 0.8),
    "deep_shadow": ("#0D0C0B", 0.0, 0.95),
    "window_rubber": ("#161718", 0.0, 0.6),
    "lamp_ring": ("#B9BCBA", 0.7, 0.35),
    "headlight": ("#E9EDEC", 0.0, 0.08),
    "tail_light": ("#6E1510", 0.0, 0.12),
    "mesh_grey": ("#85877F", 0.1, 0.7),
    "tread_light": ("#BDBEB6", 0.1, 0.65),
    "bare_handrail": ("#C6C9C7", 0.85, 0.32),
    "ink": ("#3A4148", 0.0, 0.5),
    "sign_red": ("#A3241E", 0.0, 0.5),
    "sign_white": ("#D8D8D2", 0.0, 0.5),
    "tank_dark": ("#6A6961", 0.1, 0.6),
    "underframe_grey_dirty": ("#4A463F", 0.0, 0.85),
    "pantograph_black": ("#26272A", 0.2, 0.6),
    "hood_grey": ("#8B8C85", 0.0, 0.7),
    "hood_slat": ("#5E4F40", 0.2, 0.8),
    "insulator_glaze": ("#4F3B30", 0.0, 0.28),
    "insulator_pale": ("#BFC2BB", 0.0, 0.3),
    "copper_bar": ("#5B4A3D", 0.4, 0.55),
    "cabin_lining": ("#B7B1A2", 0.0, 0.7),
    "cabin_blind": ("#7C90A6", 0.0, 0.85),
    "cabin_dark": ("#25262A", 0.0, 0.75),
    "horn_black": ("#1D1E20", 0.1, 0.5),
}  # fmt: skip
OPACITIES |= {"locomotive_glass": 0.42}
