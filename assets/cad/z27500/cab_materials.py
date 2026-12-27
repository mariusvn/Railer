"""Finishes of the cab. Plain Python: also read by cab_build.py, which writes the rows of content/surfaces.ron.

Colours were compared, on flash photos, with the white label plates and the paper beside them.
"""

# name: (sRGB colour, metallic, roughness)
MATERIALS = {
    # The name is that of the image beside the model.
    "cab_dials": ("#FFFFFF", 0.0, 0.42),
    # Large surfaces.
    "panel_laminate": ("#393B3E", 0.0, 0.68),
    "desk_skin": ("#73828D", 0.0, 0.72),
    "dash_skin": ("#7E8C96", 0.0, 0.8),
    "joint_shadow": ("#0B0B0C", 0.0, 0.95),
    "cab_lining_paint": ("#E4E4DE", 0.0, 0.62),
    "cab_ceiling_paint": ("#D7D7D2", 0.0, 0.75),
    "cupboard_paint": ("#D8D3C1", 0.0, 0.62),
    "cab_door_paint": ("#C9CCC9", 0.0, 0.6),
    "window_frame_paint": ("#232C62", 0.0, 0.55),
    "cab_floor_vinyl": ("#585B5D", 0.0, 0.78),
    "cab_floor_plate": ("#A5A39B", 0.9, 0.6),
    "extinguisher_paint": ("#A8160F", 0.0, 0.3),
    "ladder_paint": ("#9C1A18", 0.0, 0.55),
    # Plastic and rubber.
    "satin_plastic": ("#17181A", 0.0, 0.5),
    "instrument_black": ("#1C1D1F", 0.0, 0.6),
    "moulded_plastic": ("#202224", 0.0, 0.62),
    "gloss_plastic": ("#0C0D0E", 0.0, 0.14),
    "switch_plastic": ("#A3A6A3", 0.0, 0.38),
    "keyboard_shell": ("#A9B3BB", 0.0, 0.55),
    "label_plate": ("#D3D3CB", 0.0, 0.42),
    "cab_paper": ("#EFEEE8", 0.0, 0.85),
    "rubber_seal": ("#121313", 0.0, 0.92),
    "bellows_rubber": ("#1B1B1C", 0.0, 0.88),
    "slot_brush": ("#1D1C1B", 0.0, 0.6),
    "cable_sheath": ("#141516", 0.0, 0.6),
    # Metal.
    "brushed_steel": ("#B9B7B1", 1.0, 0.48),
    "pedal_steel": ("#A19F98", 1.0, 0.5),
    "screw_steel": ("#C9C6BC", 1.0, 0.4),
    "chrome": ("#D9D8D4", 1.0, 0.13),
    "satin_aluminium": ("#B5B6B5", 1.0, 0.5),
    "brass": ("#C09A45", 1.0, 0.42),
    "black_steel": ("#1F2123", 0.3, 0.62),
    "pipe_steel": ("#8F9192", 1.0, 0.52),
    "perforated_steel": ("#A9A79C", 0.0, 0.6),
    # Cloth.
    "blind_cloth": ("#9EA3A3", 0.0, 0.92),
    "seat_cloth": ("#262B33", 0.0, 0.95),
    "seat_side_leather": ("#17181B", 0.0, 0.55),
    "armrest_dark": ("#14182A", 0.0, 0.95),
    "armrest_light": ("#C7CACC", 0.0, 0.95),
    # Buttons, needles.
    "sticker_red": ("#DE1F10", 0.0, 0.75),
    "button_white": ("#E2E1D8", 0.0, 0.24),
    "button_red": ("#B4231C", 0.0, 0.22),
    "button_green": ("#0F7F63", 0.0, 0.24),
    "button_blue": ("#1450A8", 0.0, 0.24),
    "button_yellow": ("#E8C01A", 0.0, 0.24),
    "needle_white": ("#F2F3EE", 0.0, 0.5),
    "needle_yellow": ("#EBCB1C", 0.0, 0.5),
    "bar_green": ("#38C48C", 0.0, 0.5),
    "bar_red": ("#D8442C", 0.0, 0.5),
    # Glass and light. "clear_cover" is acrylic.
    "screen_off": ("#0D1113", 0.0, 0.08),
    "dial_glass": ("#0C0F10", 0.0, 0.06),
    "clear_cover": ("#C9CCC4", 0.0, 0.18),
    "light_diffuser": ("#F1F1EA", 0.0, 0.55),
    # Lamps: dark here, the engine lights them. The first four are emissive in the model.
    "lamp_red": ("#8C1610", 0.0, 0.3),
    "lamp_amber": ("#5C3A0C", 0.0, 0.3),
    "lamp_scarlet": ("#5E120C", 0.0, 0.3),
    "lamp_white": ("#4A4A46", 0.0, 0.3),
    "lamp_unused": ("#3A3331", 0.0, 0.3),
    # Those of the KVB panel: clear glass and dark lenses, as on the photo when they are off.
    "kvb_cap": ("#C4C6C0", 0.0, 0.28),
    "lamp_kvb_clear": ("#5F6563", 0.0, 0.2),
    "lamp_kvb_signal": ("#767570", 0.0, 0.18),
    "lamp_kvb_amber": ("#2E2A1B", 0.0, 0.2),
    "lamp_kvb_red": ("#2C1518", 0.0, 0.2),
    "lamp_kvb_white_cap": ("#DEDED6", 0.0, 0.4),
    "lamp_kvb_red_cap": ("#DC4A2E", 0.0, 0.4),
}  # fmt: skip

OPACITIES = {"dial_glass": 0.02, "clear_cover": 0.16}
# Materials that give light: the colour of the light, or None for that of the material.
EMISSIVE = {
    "lamp_red": None, "lamp_amber": None, "lamp_scarlet": None, "lamp_white": None,
    "lamp_kvb_clear": "#F7F8F2", "lamp_kvb_signal": "#FFB62E", "lamp_kvb_amber": "#FFB62E", "lamp_kvb_red": "#FF3A24",
    "lamp_kvb_white_cap": "#FFFFF4", "lamp_kvb_red_cap": "#FF4A20",
}  # fmt: skip

# Finishes with a painted texture of their own, and its side in pixels. See cab_paint.py.
PAINTED = {
    "desk_skin": 4096, "panel_laminate": 4096, "dash_skin": 4096, "cab_lining_paint": 4096, "cupboard_paint": 2048, "cab_floor_vinyl": 2048,
    "seat_side_leather": 2048, "moulded_plastic": 2048, "cab_ceiling_paint": 2048, "cab_door_paint": 2048, "cab_floor_plate": 2048,
    "seat_cloth": 1024, "window_frame_paint": 1024, "pedal_steel": 1024, "armrest_dark": 1024, "armrest_light": 1024,
}  # fmt: skip

# Width of the cut edges, in millimetres.
BEVEL = 0.6
BEVELS = {
    "desk_skin": 1.6, "dash_skin": 1.5, "cab_lining_paint": 1.6, "cab_ceiling_paint": 1.5, "cupboard_paint": 1.5,
    "cab_door_paint": 1.5, "window_frame_paint": 1.8, "panel_laminate": 0.6, "moulded_plastic": 1.2, "keyboard_shell": 1.2,
    "rubber_seal": 0.8, "seat_side_leather": 3, "black_steel": 1, "extinguisher_paint": 1, "ladder_paint": 1.2,
    "screw_steel": 0.25, "brass": 0.3, "label_plate": 0.25, "switch_plastic": 0.7, "clear_cover": 0.8,
    # Flat drawings, thin sheets, shadows and glass.
    "joint_shadow": 0, "needle_white": 0, "needle_yellow": 0, "bar_green": 0, "bar_red": 0, "screen_off": 0, "dial_glass": 0, "slot_brush": 0, "chrome": 0.4,
    "lamp_red": 0, "lamp_amber": 0, "lamp_scarlet": 0, "lamp_white": 0, "lamp_unused": 0, "lamp_kvb_clear": 0, "lamp_kvb_signal": 0, "lamp_kvb_amber": 0, "lamp_kvb_red": 0, "lamp_kvb_white_cap": 0,
    "lamp_kvb_red_cap": 0, "kvb_cap": 0.2, "cab_paper": 0, "sticker_red": 0, "perforated_steel": 0,
}  # fmt: skip

# name: (layer of the engine, metres of one repetition, relief, colour). See content/surfaces.ron. The colour of the
# painted finishes mostly comes from their own texture. Metal and painted sheets are matt and even, without any
# stain. `carved_stone` at a quarter of its size, without its colour, is the only fine grain whose roughness has no clouds:
# those of `textured_paint` and of `grained_plastic` showed as marble in raking light. Weak relief breaks sharp reflections into blobs: 0 on every shiny finish.
SURFACES = {
    # Large surfaces.
    "desk_skin": ("carved_stone", 0.34, 0.8, 0.0),
    "dash_skin": ("carved_stone", 0.34, 0.8, 0.0),
    "panel_laminate": ("carved_stone", 0.32, 0.65, 0.0),
    "cab_lining_paint": ("carved_stone", 0.3, 0.4, 0.0),
    "cab_ceiling_paint": ("carved_stone", 0.4, 0.6, 0.0),
    "cupboard_paint": ("carved_stone", 0.25, 0.35, 0.0),
    "cab_door_paint": ("carved_stone", 0.25, 0.35, 0.0),
    "window_frame_paint": ("carved_stone", 0.25, 0.35, 0.0),
    "cab_floor_vinyl": ("floor_vinyl", 0.3, 1.8, 0.7),
    "cab_floor_plate": ("floor_plate", 0.24, 1.5, 0.3),
    "extinguisher_paint": ("smooth_plastic", 0.25, 0.0, 0.1),
    "ladder_paint": ("carved_stone", 0.25, 0.4, 0.0),
    # Plastic and rubber.
    "satin_plastic": ("carved_stone", 0.2, 0.3, 0.0),
    "instrument_black": ("carved_stone", 0.2, 0.35, 0.0),
    "moulded_plastic": ("carved_stone", 0.28, 0.6, 0.0),
    "gloss_plastic": ("smooth_plastic", 0.25, 0.0, 0.1),
    "switch_plastic": ("smooth_plastic", 0.15, 0.8, 0.3),
    "keyboard_shell": ("smooth_plastic", 0.2, 1.0, 0.3),
    "label_plate": ("smooth_plastic", 0.2, 1.0, 0.8),
    "cab_paper": ("composite_panel", 0.3, 1.0, 0.8),
    "rubber_seal": ("rubber", 0.2, 1.8, 1.0),
    "bellows_rubber": ("rubber", 0.18, 2.0, 1.0),
    "slot_brush": ("bristles", 0.05, 1.0, 1.0),
    "cable_sheath": ("rubber", 0.2, 1.2, 1.0),
    # Metal.
    "brushed_steel": ("brushed_metal", 0.15, 0.4, 0.2),
    "pedal_steel": ("brushed_metal", 0.15, 0.5, 0.2),
    "satin_aluminium": ("brushed_metal", 0.15, 0.3, 0.2),
    "chrome": ("smooth_plastic", 0.25, 0.0, 0.1),
    "screw_steel": ("brushed_metal", 0.08, 0.3, 0.2),
    "brass": ("brushed_metal", 0.1, 0.3, 0.2),
    "black_steel": ("carved_stone", 0.25, 0.4, 0.0),
    "pipe_steel": ("brushed_metal", 0.15, 0.4, 0.2),
    "perforated_steel": ("carved_stone", 0.25, 0.4, 0.0),
    # Cloth.
    "blind_cloth": ("coated_fabric", 0.075, 0.9, 0.6),
    "seat_cloth": ("seat_fabric", 0.14, 1.8, 0.7),
    "seat_side_leather": ("leather", 0.2, 0.9, 0.6),
    "armrest_dark": ("seat_fabric", 0.12, 2.0, 0.7),
    "armrest_light": ("seat_fabric", 0.12, 2.0, 0.7),
    # Buttons, light.
    "button_white": ("smooth_plastic", 0.2, 0.0, 0.1),
    "button_red": ("smooth_plastic", 0.2, 0.0, 0.1),
    "button_green": ("smooth_plastic", 0.2, 0.0, 0.1),
    "button_blue": ("smooth_plastic", 0.2, 0.0, 0.1),
    "button_yellow": ("smooth_plastic", 0.2, 0.0, 0.1),
    "light_diffuser": ("smooth_plastic", 0.25, 1.5, 0.6),
    # Glass, with its finger marks.
    "dial_glass": ("smudged_glass", 0.3, 0.0, 1.0),
    "clear_cover": ("smudged_glass", 0.3, 0.0, 1.0),
}
# Without a surface: the prints, the screens, the lamps, thin drawn marks and shadows.
PLAIN = {
    "cab_dials", "screen_off", "lamp_red", "lamp_amber", "lamp_scarlet", "lamp_white", "lamp_unused", "kvb_cap", "lamp_kvb_clear", "lamp_kvb_signal", "lamp_kvb_amber", "lamp_kvb_red", "lamp_kvb_white_cap", "lamp_kvb_red_cap",
    "needle_white", "needle_yellow", "bar_green", "bar_red", "joint_shadow", "sticker_red",
}  # fmt: skip
assert set(MATERIALS) == set(SURFACES) | PLAIN


def surface_rows():
    lines = ["// Rows of the cab of the Z 27500. Written by assets/cad/z27500/cab_build.py."]
    for name, (surface, size, relief, color) in SURFACES.items():
        lines.append(f'"{name}": (surface: "{surface}", size_metres: {size:g}, relief: {float(relief)}, color: {float(color)}),')
    return "\n".join([*lines, ""])
