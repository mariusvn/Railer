"""Finishes of the passenger saloon. The engine lights the names that start with `interior_` at night."""

from ..shared.steel_shapes import APPEARANCES, OPACITIES

APPEARANCES.update(
    {
        # name: (sRGB colour, metallic, roughness)
        "interior_wall": ("#D8D3C7", 0.0, 0.45),
        "interior_wall_panel": ("#BAB6AC", 0.0, 0.62),
        "interior_joint": ("#4C4B48", 0.0, 0.9),
        "interior_window_frame": ("#BFBCB3", 0.0, 0.5),
        "interior_ceiling": ("#DFD8C8", 0.0, 0.72),
        "interior_ceiling_gloss": ("#DDD6C6", 0.0, 0.38),
        "interior_maroon": ("#6E2F27", 0.0, 0.4),
        "interior_floor": ("#8F8A80", 0.0, 0.55),
        "interior_floor_mat": ("#35312F", 0.0, 0.96),
        "interior_carpet": ("#3B414A", 0.0, 0.98),
        "interior_floor_plate": ("#8E8D89", 1.0, 0.45),
        "interior_seat": ("#6C6A98", 0.0, 0.95),
        "interior_seat_headrest": ("#20245A", 0.0, 0.38),
        "interior_seat_first": ("#C2A673", 0.0, 0.95),
        "interior_seat_first_headrest": ("#B89B68", 0.0, 0.95),
        "interior_seat_shell": ("#D2CDC0", 0.0, 0.42),
        "interior_seat_panel": ("#8F8E9E", 0.0, 0.7),
        "interior_table": ("#A6A3AA", 0.0, 0.36),
        "interior_table_edge": ("#3D3E44", 0.0, 0.75),
        "interior_aluminium": ("#B4B5B4", 0.8, 0.55),
        "interior_stainless": ("#B7B5AF", 0.95, 0.46),
        "interior_rack": ("#BEC0BF", 0.4, 0.5),
        "interior_spot": ("#C2C4C3", 0.35, 0.46),
        "interior_rubber": ("#161718", 0.0, 0.88),
        "interior_heater": ("#C8C7C1", 0.0, 0.52),
        "interior_grille": ("#B4B4AE", 0.4, 0.55),
        "interior_dark_slot": ("#1C1D1F", 0.0, 0.95),
        "interior_blind": ("#A09F9A", 0.0, 0.95),
        "interior_gangway": ("#3A3B3E", 0.0, 0.8),
        "interior_etched_glass": ("#C3CCC8", 0.0, 0.65),
        "interior_sign": ("#E4E4E0", 0.0, 0.3),
        "interior_sign_black": ("#17181A", 0.0, 0.4),
        "interior_sign_blue": ("#28508F", 0.0, 0.4),
        "interior_sign_green": ("#0E6B45", 0.0, 0.4),
        "interior_sign_red": ("#A81D1C", 0.0, 0.4),
        "interior_sign_yellow": ("#DBA417", 0.0, 0.4),
        "interior_display": ("#0B0B0C", 0.0, 0.12),
        "interior_display_text": ("#FF9A2A", 0.0, 0.5),
        "saloon_glass": ("#94A8A1", 0.0, 0.05),
        "saloon_light": ("#FFF0D8", 0.0, 0.3),
    }
)
OPACITIES["saloon_glass"] = 0.07
