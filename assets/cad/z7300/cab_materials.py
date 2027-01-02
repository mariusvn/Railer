"""Finishes of the cab, added to those of the cab of the Z 27500. Plain Python: also read by cab_build.py."""

# name: (sRGB colour, metallic, roughness)
MATERIALS = {
    # The name is that of the image beside the model.
    "cab_prints": ("#FFFFFF", 0.0, 0.42),
    "desk_black": ("#2B2C2E", 0.0, 0.5),
    "panel_black": ("#2F3032", 0.0, 0.6),
    "hood_grey": ("#5B6062", 0.0, 0.6),
    "cab_blue": ("#5F7C96", 0.0, 0.5),
    "cab_cream": ("#CFC9B4", 0.0, 0.52),
    "cab_ceiling": ("#D5D3C8", 0.0, 0.7),
    "cab_grey": ("#8B8C8A", 0.0, 0.55),
    "floor_plate": ("#7F7E7A", 0.75, 0.46),
    "pedal_black": ("#232426", 0.1, 0.6),
    "seat_blue": ("#2E3550", 0.0, 0.95),
    "seat_leather": ("#1B1D24", 0.0, 0.5),
    "button_orange": ("#E8601E", 0.0, 0.35),
    # Satin trims: a mirror would show broken reflections from close by.
    "chrome": ("#C4C4C1", 1.0, 0.34),
    "plate_yellow": ("#C9A62E", 0.0, 0.45),
    "radio_white": ("#D6D8D4", 0.0, 0.4),
    "deep_shadow": ("#0D0C0B", 0.0, 0.95),
    "window_black": ("#151617", 0.0, 0.65),
    "saloon_dark": ("#77736A", 0.0, 0.8),
    "nose_red": ("#C4161F", 0.0, 0.34),
    "nose_field": ("#4A4B4C", 0.05, 0.46),
    # Nearly black when they are off.
    "square_red": ("#26100E", 0.0, 0.3),
    "square_amber": ("#26200E", 0.0, 0.3),
    "square_ink": ("#464E4F", 0.0, 0.6),
    "square_dark": ("#202320", 0.0, 0.3),
    "lens_amber": ("#5C3A0C", 0.0, 0.25),
    "lens_white": ("#8A8984", 0.0, 0.25),
    "lamp_neutral_lens": ("#123F9C", 0.0, 0.25),
    "lens_green": ("#4C8A7A", 0.0, 0.25),
}  # fmt: skip

EMISSIVE = {
    "lamp_neutral_lens": "#4A8CFF",
    "square_red": "#FF2A14", "square_amber": "#FFAA28",
    "lamp_kvb_clear": "#F7F8F2", "lamp_kvb_signal": "#FFB62E", "lamp_kvb_amber": "#FFB62E", "lamp_kvb_red": "#FF3A24", "lamp_kvb_white_cap": "#FFFFF4", "lamp_kvb_red_cap": "#FF4A20",
}  # fmt: skip

# Finishes with a painted texture of their own, and its side in pixels. See cab_painting.py.
PAINTED = {
    "desk_black": 2048, "panel_black": 2048, "hood_grey": 1024, "cab_blue": 2048, "cab_cream": 2048, "cab_ceiling": 2048, "cab_grey": 2048, "floor_plate": 2048, "pedal_black": 1024,
    "seat_blue": 1024, "seat_leather": 1024,
}  # fmt: skip

# Width of the cut edges, in millimetres.
BEVEL = 0.6
BEVELS = {
    "desk_black": 1.4, "panel_black": 0.6, "hood_grey": 1.2, "cab_blue": 1.5, "cab_cream": 1.4, "cab_grey": 1.4, "pedal_black": 1.0, "cab_ceiling": 0, "floor_plate": 0, "seat_blue": 0, "seat_leather": 0,
    "screw_steel": 0.25, "chrome": 0.4, "switch_plastic": 0.5, "joint_shadow": 0, "needle_white": 0, "sticker_red": 0, "screen_off": 0, "dial_glass": 0, "square_red": 0, "square_amber": 0, "square_ink": 0,
    "lens_amber": 0, "lens_white": 0, "lamp_neutral_lens": 0, "lens_green": 0, "lamp_kvb_clear": 0, "lamp_kvb_signal": 0, "lamp_kvb_amber": 0, "lamp_kvb_red": 0, "lamp_kvb_white_cap": 0, "lamp_kvb_red_cap": 0,
    "kvb_cap": 0.2, "cab_paper": 0, "blind_cloth": 0, "rubber_seal": 0, "light_diffuser": 0, "deep_shadow": 0, "window_black": 0.8, "plate_yellow": 0.2, "button_orange": 0.3, "saloon_dark": 0,
    "nose_red": 0, "nose_field": 0, "bellows_rubber": 0, "label_plate": 0.2,
}  # fmt: skip
