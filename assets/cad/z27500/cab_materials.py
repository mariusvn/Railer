"""Finishes of the cab. Plain Python: also read by cab_build.py, which writes the rows of content/surfaces.ron.

Colours were compared, on flash photos, with the white label plates and the paper beside them.
"""

# name: (sRGB colour, metallic, roughness)
MATERIALS = {
    # The name is that of the image beside the model.
    "cab_dials": ("#FFFFFF", 0.0, 0.42),
    # Large surfaces.
    "panel_laminate": ("#393B3E", 0.0, 0.6),
    "desk_skin": ("#73828D", 0.0, 0.72),
    "dash_skin": ("#7E8C96", 0.0, 0.8),
    "joint_shadow": ("#0B0B0C", 0.0, 0.95),
    "cab_lining_paint": ("#E4E4DE", 0.0, 0.42),
    "cab_ceiling_paint": ("#D7D7D2", 0.0, 0.75),
    "cupboard_paint": ("#D8D3C1", 0.0, 0.4),
    "cab_door_paint": ("#C9CCC9", 0.0, 0.36),
    "window_frame_paint": ("#232C62", 0.0, 0.32),
    "cab_floor_vinyl": ("#585B5D", 0.0, 0.78),
    "cab_floor_plate": ("#A5A39B", 0.9, 0.42),
    "extinguisher_paint": ("#A8160F", 0.0, 0.2),
    "ladder_paint": ("#9C1A18", 0.0, 0.38),
    # Plastic and rubber.
    "satin_plastic": ("#17181A", 0.0, 0.42),
    "instrument_black": ("#1C1D1F", 0.0, 0.52),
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
    "brushed_steel": ("#B9B7B1", 1.0, 0.3),
    "pedal_steel": ("#A19F98", 1.0, 0.4),
    "screw_steel": ("#C9C6BC", 1.0, 0.26),
    "chrome": ("#D9D8D4", 1.0, 0.13),
    "satin_aluminium": ("#B5B6B5", 1.0, 0.35),
    "brass": ("#C09A45", 1.0, 0.32),
    "black_steel": ("#1F2123", 0.3, 0.5),
    "pipe_steel": ("#8F9192", 1.0, 0.4),
    "perforated_steel": ("#A9A79C", 0.0, 0.45),
    # Cloth.
    "blind_cloth": ("#9EA3A3", 0.0, 0.92),
    "seat_cloth": ("#262B33", 0.0, 0.95),
    "seat_side_leather": ("#17181B", 0.0, 0.55),
    "armrest_dark": ("#14182A", 0.0, 0.95),
    "armrest_light": ("#C7CACC", 0.0, 0.95),
    # Buttons, needles.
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
    "screen_off": ("#0D1113", 0.0, 0.12),
    "dial_glass": ("#0C0F10", 0.0, 0.06),
    "clear_cover": ("#C9CCC4", 0.0, 0.18),
    "light_diffuser": ("#F1F1EA", 0.0, 0.55),
    # Lamps: dark here, the engine lights them. The first four are emissive in the model.
    "lamp_red": ("#8C1610", 0.0, 0.3),
    "lamp_amber": ("#5C3A0C", 0.0, 0.3),
    "lamp_scarlet": ("#5E120C", 0.0, 0.3),
    "lamp_white": ("#4A4A46", 0.0, 0.3),
    "lamp_unused": ("#3A3331", 0.0, 0.3),
}  # fmt: skip

OPACITIES = {"dial_glass": 0.02, "clear_cover": 0.16}
EMISSIVE = ("lamp_red", "lamp_amber", "lamp_scarlet", "lamp_white")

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
    "lamp_red": 0, "lamp_amber": 0, "lamp_scarlet": 0, "lamp_white": 0, "lamp_unused": 0, "cab_paper": 0, "perforated_steel": 0,
}  # fmt: skip

# name: (layer of the engine, metres of one repetition, relief, colour). See content/surfaces.ron. The colour of the
# painted finishes mostly comes from their own texture.
SURFACES = {
    # Large surfaces.
    "desk_skin": ("textured_paint", 0.15, 1.5, 0.3),
    "dash_skin": ("textured_paint", 0.17, 1.5, 0.3),
    "panel_laminate": ("textured_paint", 0.15, 1.3, 0.25),
    "cab_lining_paint": ("smooth_plastic", 0.4, 1.8, 0.4),
    "cab_ceiling_paint": ("textured_paint", 0.5, 1.0, 0.25),
    "cupboard_paint": ("painted_metal", 0.5, 1.5, 0.3),
    "cab_door_paint": ("painted_metal", 0.5, 1.4, 0.3),
    "window_frame_paint": ("painted_metal", 0.4, 1.6, 0.4),
    "cab_floor_vinyl": ("floor_vinyl", 0.3, 1.8, 0.7),
    "cab_floor_plate": ("floor_plate", 0.24, 1.5, 0.7),
    "extinguisher_paint": ("painted_metal", 0.5, 1.0, 0.8),
    "ladder_paint": ("painted_metal", 0.4, 1.8, 1.0),
    # Plastic and rubber.
    "satin_plastic": ("smooth_plastic", 0.2, 1.8, 1.0),
    "instrument_black": ("painted_metal", 0.3, 1.8, 1.0),
    "moulded_plastic": ("grained_plastic", 0.14, 1.8, 0.5),
    "gloss_plastic": ("smooth_plastic", 0.25, 0.8, 0.8),
    "switch_plastic": ("smooth_plastic", 0.15, 1.6, 1.0),
    "keyboard_shell": ("smooth_plastic", 0.2, 1.8, 1.0),
    "label_plate": ("smooth_plastic", 0.2, 1.0, 0.8),
    "cab_paper": ("composite_panel", 0.3, 1.0, 0.8),
    "rubber_seal": ("rubber", 0.2, 1.8, 1.0),
    "bellows_rubber": ("rubber", 0.18, 2.0, 1.0),
    "slot_brush": ("bristles", 0.05, 1.0, 1.0),
    "cable_sheath": ("rubber", 0.2, 1.2, 1.0),
    # Metal.
    "brushed_steel": ("brushed_metal", 0.15, 1.6, 1.0),
    "pedal_steel": ("worn_steel", 0.2, 1.2, 0.6),
    "satin_aluminium": ("anodised_aluminium", 0.15, 1.0, 1.0),
    "chrome": ("smooth_plastic", 0.25, 0.5, 0.4),
    "screw_steel": ("brushed_metal", 0.08, 1.2, 1.0),
    "brass": ("brushed_metal", 0.1, 1.2, 1.0),
    "black_steel": ("painted_metal", 0.35, 1.8, 1.0),
    "pipe_steel": ("galvanised_steel", 0.25, 1.2, 1.0),
    "perforated_steel": ("painted_metal", 0.3, 1.4, 1.0),
    # Cloth.
    "blind_cloth": ("coated_fabric", 0.075, 0.9, 0.6),
    "seat_cloth": ("seat_fabric", 0.14, 1.8, 0.7),
    "seat_side_leather": ("leather", 0.2, 0.9, 0.6),
    "armrest_dark": ("seat_fabric", 0.12, 2.0, 0.7),
    "armrest_light": ("seat_fabric", 0.12, 2.0, 0.7),
    # Buttons, light.
    "button_white": ("smooth_plastic", 0.2, 1.2, 0.8),
    "button_red": ("smooth_plastic", 0.2, 1.2, 0.8),
    "button_green": ("smooth_plastic", 0.2, 1.2, 0.8),
    "button_blue": ("smooth_plastic", 0.2, 1.2, 0.8),
    "button_yellow": ("smooth_plastic", 0.2, 1.2, 0.8),
    "light_diffuser": ("smooth_plastic", 0.25, 1.5, 0.6),
    # Glass, with its finger marks.
    "dial_glass": ("smudged_glass", 0.3, 0.3, 1.0),
    "clear_cover": ("smudged_glass", 0.3, 0.3, 1.0),
    "screen_off": ("smudged_glass", 0.3, 0.3, 1.0),
}
# Without a surface: the prints, the lamps, thin drawn marks and shadows.
PLAIN = {
    "cab_dials", "lamp_red", "lamp_amber", "lamp_scarlet", "lamp_white", "lamp_unused",
    "needle_white", "needle_yellow", "bar_green", "bar_red", "joint_shadow",
}  # fmt: skip
assert set(MATERIALS) == set(SURFACES) | PLAIN


def surface_rows():
    lines = ["// Rows of the cab of the Z 27500. Written by assets/cad/z27500/cab_build.py."]
    for name, (surface, size, relief, color) in SURFACES.items():
        lines.append(f'"{name}": (surface: "{surface}", size_metres: {size:g}, relief: {float(relief)}, color: {float(color)}),')
    return "\n".join([*lines, ""])
