"""Finishes of the cab, added to those of the cab of the Z 27500. Plain Python: also read by cab_build.py."""

# name: (sRGB colour, metallic, roughness)
MATERIALS = {
    # The name is that of the image beside the model.
    "cab_prints": ("#FFFFFF", 0.0, 0.4),
    "lining_grey": ("#9DA1A7", 0.0, 0.55),
    "lining_light": ("#B9BBBC", 0.0, 0.6),
    "ceiling_mesh": ("#A7AAAA", 0.0, 0.7),
    "desk_slate": ("#2D3238", 0.0, 0.5),
    "desk_lip": ("#292A32", 0.0, 0.5),
    "panel_charcoal": ("#24272C", 0.0, 0.52),
    "cabinet_slate": ("#2E3238", 0.0, 0.55),
    "side_navy": ("#1F2461", 0.0, 0.45),
    "floor_rubber": ("#3A3C3F", 0.0, 0.8),
    "door_grey": ("#A3A7AA", 0.0, 0.5),
    "window_rubber": ("#161616", 0.0, 0.6),
    "deep_shadow": ("#0D0C0B", 0.0, 0.95),
    "red_cap": ("#C2161C", 0.0, 0.28),
    "lens_white": ("#8C8A80", 0.0, 0.2),
    "lens_yellow": ("#8A7A18", 0.0, 0.22),
    "lens_red_cap": ("#6A1512", 0.0, 0.22),
    "lens_amber_cap": ("#C07A1E", 0.0, 0.25),
    "blue_cap": ("#123F9C", 0.0, 0.25),
    "hand_radio": ("#131416", 0.0, 0.5),
    "corridor_wall": ("#8E8C86", 0.0, 0.7),
    "corridor_light": ("#F2EFE4", 0.0, 0.5),
}  # fmt: skip

# Finishes with a painted texture of their own, and its side in pixels. See cab_painting.py.
PAINTED = {"lining_grey": 2048, "lining_light": 1024, "ceiling_mesh": 2048, "desk_slate": 2048, "desk_lip": 1024, "panel_charcoal": 2048, "cabinet_slate": 2048, "floor_rubber": 1024, "door_grey": 1024}

# Width of the cut edges, in millimetres.
BEVEL = 0.5
BEVELS = {
    "cabinet_slate": 1.6, "desk_slate": 0.8, "lining_grey": 1.2, "door_grey": 1.0, "window_rubber": 1.0, "side_navy": 1.0,
    "joint_shadow": 0, "deep_shadow": 0, "dial_glass": 0, "screen_off": 0, "needle_white": 0, "needle_yellow": 0, "sticker_red": 0, "seat_cloth": 0, "seat_side_leather": 0, "armrest_dark": 0, "armrest_light": 0,
    "ceiling_mesh": 0, "floor_rubber": 0, "desk_lip": 0, "corridor_wall": 0, "corridor_light": 0, "cab_paper": 0, "lamp_red": 0, "lamp_amber": 0, "lamp_scarlet": 0, "lamp_white": 0, "lamp_kvb_clear": 0, "lamp_kvb_signal": 0, "lamp_kvb_amber": 0, "lamp_kvb_red": 0, "lamp_kvb_white_cap": 0, "lamp_kvb_red_cap": 0,
}  # fmt: skip
