"""Finishes of the cab, added to those of the cab of the Z 27500. Plain Python: also read by cab_build.py."""

# name: (sRGB colour, metallic, roughness)
MATERIALS = {
    # The name is that of the image beside the model.
    "cab_prints": ("#FFFFFF", 0.0, 0.42),
    "desk_blue_grey": ("#7C8A95", 0.0, 0.5),
    "fascia_dark": ("#3B3937", 0.0, 0.66),
    "fascia_plate": ("#1E1F20", 0.0, 0.55),
    "dash_grey": ("#5C6368", 0.0, 0.72),
    "dash_edge": ("#242526", 0.0, 0.42),
    "rubber_bumper": ("#1B1B1C", 0.0, 0.72),
    "switch_plate": ("#6E6E6A", 0.0, 0.6),
    "lining_white": ("#CFD2D0", 0.0, 0.62),
    "lining_white_plain": ("#CFD2D0", 0.0, 0.58),
    "lining_yellow": ("#C99A3A", 0.0, 0.6),
    "lining_yellow_plain": ("#D09C34", 0.0, 0.5),
    "post_grey": ("#8E9BA4", 0.0, 0.5),
    "post_grey_plain": ("#8E9BA4", 0.0, 0.5),
    "louvre_shadow": ("#171513", 0.0, 0.9),
    "window_frame_grey": ("#B4BABC", 0.2, 0.46),
    "bulkhead_cream": ("#C8C2AC", 0.0, 0.56),
    "ceiling_white": ("#D3D5D2", 0.0, 0.7),
    "floor_chequer": ("#7D7A74", 0.7, 0.5),
    "kick_steel": ("#7E7468", 0.8, 0.5),
    "pedal_black": ("#26282A", 0.2, 0.5),
    # Squares of the indicator box, nearly black when they are off, and lamps that the engine does not light.
    "square_red": ("#290E0B", 0.0, 0.3),
    "square_amber": ("#291B0B", 0.0, 0.3),
    # Legend of a lit square: dark, so that it reads on the bright lamp and on the dull one.
    "square_ink": ("#0E0B0A", 0.0, 0.8),
    "lens_amber": ("#5C3A0C", 0.0, 0.25),
    "lens_white": ("#8A8984", 0.0, 0.25),
    "lamp_overcharge_lens": ("#5C3A0C", 0.0, 0.25),
    "lamp_neutral_lens": ("#8A8984", 0.0, 0.25),
    "houndstooth_cloth": ("#6B5D57", 0.0, 0.95),
    "brown_leather": ("#6E4A3A", 0.0, 0.5),
}  # fmt: skip

EMISSIVE = {
    "lamp_overcharge_lens": "#FFA41E", "lamp_neutral_lens": "#FFF1CC",
    "square_red": "#FF2A14", "square_amber": "#FFAA28",
    "lamp_kvb_clear": "#F7F8F2", "lamp_kvb_signal": "#FFB62E", "lamp_kvb_amber": "#FFB62E", "lamp_kvb_red": "#FF3A24",
    "lamp_kvb_white_cap": "#FFFFF4", "lamp_kvb_red_cap": "#FF4A20",
}  # fmt: skip

# Finishes with a painted texture of their own, and its side in pixels. See cab_painting.py.
PAINTED = {
    "desk_blue_grey": 4096, "fascia_dark": 2048, "dash_grey": 2048, "dash_edge": 1024, "lining_white": 4096, "lining_yellow": 2048,
    "lining_yellow_plain": 2048, "post_grey": 2048, "bulkhead_cream": 2048, "ceiling_white": 1024, "floor_chequer": 2048, "pedal_black": 1024,
    "houndstooth_cloth": 1024, "brown_leather": 1024,
}  # fmt: skip

# Width of the cut edges, in millimetres.
BEVEL = 0.6
BEVELS = {
    "desk_blue_grey": 1.5, "dash_edge": 1.2, "lining_yellow_plain": 1.6, "lining_white_plain": 1.6, "window_frame_grey": 1.4, "pedal_black": 1.2, "bulkhead_cream": 1.4,
    "fascia_dark": 0.5, "screw_steel": 0.25, "brass": 0.3, "chrome": 0.4, "switch_plastic": 0.7, "joint_shadow": 0, "needle_white": 0, "sticker_red": 0, "bar_red": 0, "screen_off": 0,
    "dial_glass": 0, "square_red": 0, "square_amber": 0, "square_ink": 0, "lens_amber": 0, "lens_white": 0, "lamp_overcharge_lens": 0, "lamp_neutral_lens": 0, "lamp_kvb_clear": 0, "lamp_kvb_signal": 0, "lamp_kvb_amber": 0, "lamp_kvb_red": 0,
    "lamp_kvb_white_cap": 0, "lamp_kvb_red_cap": 0, "kvb_cap": 0.2, "blind_cloth": 0, "rubber_seal": 0, "light_diffuser": 0,
}  # fmt: skip
