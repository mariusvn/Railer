"""Finishes of the cab, added to those of the cab of the Z 27500. Plain Python: also read by cab_build.py."""

# name: (sRGB colour, metallic, roughness)
MATERIALS = {
    # The name is that of the image beside the model.
    "cab_prints": ("#FFFFFF", 0.0, 0.42),
    "desk_brown": ("#221B17", 0.0, 0.42),
    "fascia_black": ("#1C1D20", 0.0, 0.58),
    "dash_black": ("#151618", 0.0, 0.86),
    "switch_steel": ("#4A4744", 0.5, 0.55),
    # Satin: a mirror shows broken reflections.
    "chrome": ("#B4B2AC", 0.9, 0.36),
    "module_black": ("#17181A", 0.0, 0.5),
    "lining_cream": ("#CBC3B4", 0.0, 0.6),
    "lining_cream_plain": ("#CBC3B4", 0.0, 0.55),
    "bulkhead_cream": ("#C6BEAE", 0.0, 0.56),
    "ceiling_cream": ("#CFC8BA", 0.0, 0.68),
    "floor_chequer": ("#7D7A74", 0.7, 0.5),
    "window_rubber": ("#161718", 0.0, 0.6),
    "louvre_shadow": ("#171513", 0.0, 0.9),
    "blind_blue": ("#7C90A6", 0.0, 0.85),
    "pedal_black": ("#26282A", 0.2, 0.5),
    "post_grey_plain": ("#8E9BA4", 0.0, 0.5),
    "box_grey": ("#AEB4B4", 0.0, 0.5),
    "handset_blue": ("#2E3640", 0.0, 0.5),
    "gate_brown": ("#4B3026", 0.0, 0.6),
    "signal_red": ("#1F0A08", 0.0, 0.3),
    "signal_amber": ("#1F1507", 0.0, 0.3),
    # Lamps of the signal box without a part in the game: give them one of both finishes above with it.
    "square_ink": ("#463628", 0.0, 0.6),
    "signal_unlit": ("#1C1A18", 0.0, 0.3),
    "lens_amber": ("#9A5A18", 0.0, 0.25),
    "lamp_overcharge_lens": ("#9A5A18", 0.0, 0.25),
    "lens_white": ("#8A8984", 0.0, 0.25),
    "cap_red": ("#B3231B", 0.0, 0.4),
    "cap_yellow": ("#DDB91E", 0.0, 0.42),
    "houndstooth_cloth": ("#A5836F", 0.0, 0.95),
    "brown_leather": ("#4A332A", 0.0, 0.5),
    # What shows of the outside through the windscreen.
    "concrete_grey": ("#ADADA3", 0.0, 0.5),
    "eave_white": ("#CBCCC5", 0.0, 0.5),
    "black_steel": ("#1C1D1F", 0.3, 0.5),
}  # fmt: skip

EMISSIVE = {
    "lamp_overcharge_lens": "#FFA41E",
    "signal_red": "#FF2A14", "signal_amber": "#FFAA28",
    "lamp_kvb_clear": "#F7F8F2", "lamp_kvb_signal": "#FFB62E", "lamp_kvb_amber": "#FFB62E", "lamp_kvb_red": "#FF3A24",
    "lamp_kvb_white_cap": "#FFFFF4", "lamp_kvb_red_cap": "#FF4A20",
}  # fmt: skip

# Finishes with a painted texture of their own, and its side in pixels. See cab_painting.py.
PAINTED = {
    "desk_brown": 2048, "fascia_black": 2048, "dash_black": 1024, "switch_steel": 1024, "lining_cream": 4096, "lining_cream_plain": 2048,
    "bulkhead_cream": 2048, "ceiling_cream": 1024, "floor_chequer": 2048, "pedal_black": 1024, "houndstooth_cloth": 1024, "brown_leather": 1024,
}  # fmt: skip

# Width of the cut edges, in millimetres.
BEVEL = 0.6
BEVELS = {
    "desk_brown": 1.8, "fascia_black": 0.8, "dash_black": 1.4, "lining_cream_plain": 1.6, "bulkhead_cream": 1.4, "pedal_black": 1.2, "box_grey": 1.2, "handset_blue": 1.2,
    "switch_steel": 0.4, "screw_steel": 0.25, "brass": 0.3, "chrome": 0.4, "switch_plastic": 0.5, "joint_shadow": 0, "needle_white": 0, "sticker_red": 0, "bar_red": 0, "screen_off": 0,
    "dial_glass": 0, "signal_red": 0, "signal_amber": 0, "signal_unlit": 0, "square_ink": 0, "lens_amber": 0, "lamp_overcharge_lens": 0, "lens_white": 0, "lamp_kvb_clear": 0, "lamp_kvb_signal": 0, "lamp_kvb_amber": 0, "lamp_kvb_red": 0,
    "lamp_kvb_white_cap": 0, "lamp_kvb_red_cap": 0, "kvb_cap": 0.2, "cab_paper": 0, "blind_blue": 0, "window_rubber": 0, "light_diffuser": 0, "concrete_grey": 0, "eave_white": 0, "louvre_shadow": 0,
}  # fmt: skip
