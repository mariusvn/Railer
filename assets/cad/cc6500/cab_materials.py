"""Finishes of the cab, added to those of the cab of the Z 27500. Plain Python: also read by cab_build.py."""

# name: (sRGB colour, metallic, roughness)
MATERIALS = {
    # Both names are those of the images beside the model.
    "cab_prints": ("#FFFFFF", 0.0, 0.42),
    "cab_labels": ("#FFFFFF", 0.0, 0.4),
    "desk_black": ("#1C1D1E", 0.0, 0.44),
    "panel_black": ("#18191A", 0.0, 0.52),
    "lining_olive": ("#AFA76C", 0.0, 0.52),
    "lining_holes": ("#ABA36B", 0.0, 0.6),
    "ceiling_olive": ("#BDB78A", 0.0, 0.66),
    "cupboard_olive": ("#AAA26A", 0.0, 0.5),
    "floor_brown": ("#4A3530", 0.0, 0.6),
    "floor_studs": ("#8E8758", 0.1, 0.6),
    "seat_cloth_brown": ("#43302F", 0.0, 0.95),
    "seat_vinyl": ("#2A201F", 0.0, 0.5),
    "pipe_olive": ("#B0A870", 0.0, 0.5),
    "window_rubber": ("#161616", 0.0, 0.6),
    "deep_shadow": ("#0D0C0B", 0.0, 0.95),
    # Trims are satin: a mirror would show the broken reflections of the engine.
    "polished_steel": ("#A9ABA9", 0.85, 0.44),
    "chrome": ("#B0B2B1", 0.85, 0.4),
    "brass": ("#A48A4E", 0.8, 0.46),
    "radio_face": ("#B9BBB8", 0.6, 0.45),
    "mesh_olive": ("#8F8857", 0.1, 0.6),
    "room_dark": ("#3A382C", 0.0, 0.8),
    "room_floor": ("#3B3C3A", 0.3, 0.7),
    "blind_dark": ("#201C1E", 0.0, 0.8),
    "tee_grey": ("#9EA2A3", 0.15, 0.4),
    "sign_red": ("#1F0A08", 0.0, 0.3),
    "sign_amber": ("#1F1507", 0.0, 0.3),
    "sign_violet": ("#170D1F", 0.0, 0.3),
    # Signs that the game does not drive: never lit.
    "sign_dark": ("#332B22", 0.0, 0.35),
    "lamp_overcharge_cap": ("#DE8A1C", 0.0, 0.3),
    "index_green": ("#5CB84A", 0.0, 0.5),
    "ashtray_steel": ("#9C9E9B", 0.8, 0.5),
}  # fmt: skip

EMISSIVE = {
    "sign_red": "#FF2A14", "sign_amber": "#FFC42E", "sign_violet": "#C06CFF", "lamp_overcharge_cap": "#FFA41E",
    "lamp_kvb_clear": "#F7F8F2", "lamp_kvb_signal": "#FFB62E", "lamp_kvb_amber": "#FFB62E", "lamp_kvb_red": "#FF3A24",
    "lamp_kvb_white_cap": "#FFFFF4", "lamp_kvb_red_cap": "#FF4A20",
}  # fmt: skip

# Finishes with a painted texture of their own, and its side in pixels. See cab_painting.py.
PAINTED = {
    "desk_black": 4096, "panel_black": 2048, "lining_olive": 4096, "lining_holes": 2048, "ceiling_olive": 2048, "cupboard_olive": 2048, "floor_brown": 2048,
    "floor_studs": 1024, "seat_cloth_brown": 1024, "seat_vinyl": 1024, "pipe_olive": 1024,
}  # fmt: skip

# Width of the cut edges, in millimetres.
BEVEL = 0.6
BEVELS = {
    "desk_black": 1.4, "lining_olive": 1.2, "cupboard_olive": 1.5, "panel_black": 0.5, "polished_steel": 0.5, "window_rubber": 1.2, "radio_face": 0.4,
    "ceiling_olive": 0, "lining_holes": 0, "floor_brown": 0, "floor_studs": 0, "seat_cloth_brown": 0, "seat_vinyl": 0, "mesh_olive": 0, "room_dark": 0, "room_floor": 0, "tee_grey": 0, "blind_dark": 0,
    "screw_steel": 0.25, "brass": 0.3, "chrome": 0.4, "switch_plastic": 0.7, "joint_shadow": 0, "needle_white": 0, "sticker_red": 0, "bar_red": 0, "screen_off": 0, "deep_shadow": 0,
    "dial_glass": 0, "sign_red": 0, "sign_dark": 0, "sign_amber": 0, "sign_violet": 0, "lamp_overcharge_cap": 0.4, "index_green": 0, "lamp_kvb_clear": 0, "lamp_kvb_signal": 0, "lamp_kvb_amber": 0, "lamp_kvb_red": 0,
    "lamp_kvb_white_cap": 0, "lamp_kvb_red_cap": 0, "kvb_cap": 0.5,
}  # fmt: skip
