"""Finishes of the passenger saloon. The engine lights the names that start with `interior_` at night."""

from ..shared.steel_shapes import APPEARANCES, OPACITIES

APPEARANCES.update(
    {
        # name: (sRGB colour, metallic, roughness)
        "interior_wall": ("#DBD8CF", 0.0, 0.32),
        "interior_wall_panel": ("#BFBFBA", 0.0, 0.62),
        "interior_joint": ("#4C4B48", 0.0, 0.9),
        "interior_window_frame": ("#B4B3AE", 0.1, 0.45),
        "interior_ceiling": ("#DCCFB8", 0.0, 0.85),
        "interior_ceiling_gloss": ("#DDD2B8", 0.0, 0.16),
        "interior_maroon": ("#6E2F27", 0.0, 0.2),
        "interior_floor": ("#8F8A80", 0.0, 0.55),
        "interior_floor_mat": ("#35312F", 0.0, 0.96),
        "interior_carpet": ("#3B414A", 0.0, 0.98),
        "interior_floor_plate": ("#8E8D89", 1.0, 0.45),
        "interior_seat": ("#5E5C90", 0.0, 0.95),
        "interior_seat_headrest": ("#20245A", 0.0, 0.38),
        "interior_seat_first": ("#B99A62", 0.0, 0.95),
        "interior_seat_first_headrest": ("#AB8B54", 0.0, 0.95),
        "interior_seat_shell": ("#DAD8D0", 0.0, 0.27),
        "interior_seat_panel": ("#8F8E9E", 0.0, 0.7),
        "interior_table": ("#A6A3AA", 0.0, 0.36),
        "interior_table_edge": ("#3D3E44", 0.0, 0.75),
        "interior_aluminium": ("#A9ABAC", 0.9, 0.36),
        "interior_stainless": ("#A8A49C", 1.0, 0.2),
        "interior_rack": ("#B5B8B8", 0.55, 0.42),
        "interior_spot": ("#A3A6A8", 0.65, 0.3),
        "interior_rubber": ("#161718", 0.0, 0.88),
        "interior_heater": ("#C8C7C1", 0.0, 0.52),
        "interior_grille": ("#B4B4AE", 0.6, 0.5),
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
        "saloon_glass": ("#B9C8C4", 0.0, 0.05),
        "saloon_light": ("#FFF0D8", 0.0, 0.3),
    }
)
OPACITIES["saloon_glass"] = 0.14
