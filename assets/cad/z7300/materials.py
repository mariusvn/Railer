"""Finishes of the Z 7300, added to those of the trains. Colours were compared on daylight photos."""

from ..bb63500 import materials  # noqa: F401, with those of the wagons
from ..shared.steel_shapes import APPEARANCES, OPACITIES
from ..z27500 import saloon_materials  # noqa: F401

# name: (sRGB colour, metallic, roughness)
APPEARANCES |= {
    "z2_red": ("#C4161F", 0.0, 0.34),
    "z2_red_mark": ("#8E1320", 0.0, 0.36),
    "z2_orange": ("#E8782C", 0.0, 0.36),
    "z2_yellow": ("#E7A81E", 0.0, 0.4),
    "z2_grey": ("#7E7F7B", 0.1, 0.42),
    "z2_grey_mark": ("#6B6C68", 0.1, 0.44),
    "z2_band": ("#3A3D3C", 0.1, 0.42),
    "z2_sill": ("#5A5D5C", 0.1, 0.5),
    "z2_surround": ("#4A4B4C", 0.05, 0.46),
    "z2_roof": ("#6B6259", 0.1, 0.72),
    "z2_roof_grey": ("#55585A", 0.1, 0.62),
    "z2_wall_grey": ("#66625A", 0.1, 0.62),
    "z2_machine": ("#8C8A80", 0.2, 0.55),
    "z2_resistor": ("#B3A68A", 0.1, 0.62),
    "z2_guard": ("#62554B", 0.3, 0.6),
    "z2_frame": ("#B9BBB8", 0.85, 0.38),
    "z2_rubber": ("#1A1B1C", 0.0, 0.62),
    "z2_steel": ("#A8AAA8", 0.85, 0.35),
    "z2_seam": ("#232323", 0.0, 0.8),
    "z2_shadow": ("#0D0C0B", 0.0, 0.95),
    "z2_white": ("#E4E4DF", 0.0, 0.45),
    "z2_mark": ("#D9DAD6", 0.0, 0.5),
    "z2_bogie": ("#6A5A4B", 0.0, 0.8),
    "z2_gear": ("#4B463F", 0.1, 0.72),
    "z2_coupler": ("#3B3A37", 0.2, 0.6),
    "z2_bellows": ("#2C2C2B", 0.0, 0.85),
    "z2_opal": ("#DAD9CF", 0.0, 0.3),
    "z2_glass": ("#1E2A2C", 0.0, 0.04),
    "z2_door_inside": ("#7A2C22", 0.0, 0.45),
}
# The curtains are red: the surface of this finish is a fabric.
APPEARANCES["interior_blind"] = ("#9C1B22", 0.0, 0.95)
OPACITIES |= {"z2_glass": 0.3}
# Inside, compared with the photos of the Z 9512 at Modane. Baked in the units of saloon_layout.py.
APPEARANCES |= {
    "z2i_wall": ("#D9D6CC", 0.0, 0.42),
    "z2i_carpet": ("#85827D", 0.0, 0.95),
    "z2i_heater": ("#C2B9A7", 0.0, 0.5),
    "z2i_header": ("#BDB6A6", 0.0, 0.5),
    "z2i_ceiling": ("#CBC3B2", 0.0, 0.75),
    "z2i_joint": ("#8F9294", 0.4, 0.45),
    "z2i_slats": ("#D2D1CA", 0.1, 0.5),
    "z2i_aluminium": ("#B5B9BD", 0.5, 0.42),
    "z2i_steel": ("#B7B5AF", 0.9, 0.36),
    "z2i_shell": ("#DAD6CA", 0.0, 0.34),
    "z2i_flap": ("#8F3A26", 0.0, 0.46),
    "z2i_navy": ("#262468", 0.0, 0.36),
    "z2i_violet": ("#6966A4", 0.0, 0.95),
    "z2i_yellow": ("#D2B078", 0.0, 0.95),
    "z2i_napkin": ("#E4E4E2", 0.0, 0.95),
    "z2i_curtain": ("#9C161C", 0.0, 0.92),
    "z2i_table": ("#B4B7BC", 0.0, 0.34),
    "z2i_studs": ("#A79E8E", 0.0, 0.5),
    "z2i_lino": ("#7D7A77", 0.0, 0.55),
    "z2i_tread": ("#8B8B88", 0.7, 0.45),
    "z2i_rubber": ("#1B1B1C", 0.0, 0.75),
    "z2i_dark": ("#26262A", 0.0, 0.85),
    "z2i_seam": ("#6E6A62", 0.0, 0.85),
    "z2i_plate": ("#AFB1B1", 0.5, 0.48),
    "z2i_door": ("#8D949B", 0.0, 0.45),
    "z2i_poster": ("#C9C5B4", 0.0, 0.4),
    "z2i_map": ("#9FB07A", 0.0, 0.5),
    "z2i_blue": ("#232C57", 0.0, 0.4),
    "z2i_red": ("#B3221F", 0.0, 0.4),
    "z2i_warning": ("#DBA417", 0.0, 0.4),
    "z2i_green": ("#1D6B47", 0.0, 0.4),
}
