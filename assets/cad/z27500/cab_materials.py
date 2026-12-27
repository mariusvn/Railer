"""Finishes of the cab. Plain Python: also read by cab_build.py, which writes the rows of content/surfaces.ron.

Colours were compared, on flash photos, with the white label plates and the paper beside them.
"""

# name: (sRGB colour, metallic, roughness)
MATERIALS = {
    # The name is that of the image beside the model.
    "cab_dials": ("#FFFFFF", 0.0, 0.42),
    # Large surfaces.
    "panel_laminate": ("#454443", 0.0, 0.62),
    "desk_skin": ("#73828D", 0.0, 0.5),
    "dash_skin": ("#7E8C96", 0.0, 0.6),
    "joint_shadow": ("#0B0B0C", 0.0, 0.95),
    "cab_lining_paint": ("#E4E4DE", 0.0, 0.5),
    "cab_ceiling_paint": ("#D7D7D2", 0.0, 0.7),
    "cupboard_paint": ("#D8D3C1", 0.0, 0.45),
    "cab_door_paint": ("#C9CCC9", 0.0, 0.42),
    "window_frame_paint": ("#232C62", 0.0, 0.38),
    "cab_floor_vinyl": ("#585B5D", 0.0, 0.8),
    "cab_floor_plate": ("#A5A39B", 0.75, 0.5),
    "extinguisher_paint": ("#A8160F", 0.0, 0.3),
    "ladder_paint": ("#9C1A18", 0.0, 0.42),
    # Plastic and rubber.
    "satin_plastic": ("#17181A", 0.0, 0.45),
    "moulded_plastic": ("#202224", 0.0, 0.58),
    "gloss_plastic": ("#0C0D0E", 0.0, 0.12),
    "switch_plastic": ("#A3A6A3", 0.0, 0.45),
    "keyboard_shell": ("#A9B3BB", 0.0, 0.5),
    "label_plate": ("#D3D3CB", 0.0, 0.42),
    "cab_paper": ("#EFEEE8", 0.0, 0.85),
    "rubber_seal": ("#121313", 0.0, 0.85),
    "bellows_rubber": ("#1B1B1C", 0.0, 0.75),
    "cable_sheath": ("#141516", 0.0, 0.55),
    # Metal.
    "brushed_steel": ("#B9B7B1", 1.0, 0.34),
    "screw_steel": ("#C9C6BC", 1.0, 0.3),
    "brass": ("#C09A45", 1.0, 0.32),
    "black_steel": ("#1F2123", 0.3, 0.5),
    "pipe_steel": ("#8F9192", 0.9, 0.45),
    "perforated_steel": ("#A9A79C", 0.4, 0.5),
    # Cloth.
    "blind_cloth": ("#9EA3A3", 0.0, 0.92),
    "seat_cloth": ("#262B33", 0.0, 0.95),
    "seat_side_leather": ("#17181B", 0.0, 0.5),
    "armrest_dark": ("#14182A", 0.0, 0.95),
    "armrest_light": ("#C7CACC", 0.0, 0.95),
    # Buttons, needles.
    "button_white": ("#E2E1D8", 0.0, 0.3),
    "button_red": ("#B4231C", 0.0, 0.3),
    "button_green": ("#0F7F63", 0.0, 0.3),
    "button_blue": ("#1450A8", 0.0, 0.3),
    "button_yellow": ("#E8C01A", 0.0, 0.3),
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

OPACITIES = {"dial_glass": 0.05, "clear_cover": 0.16}
EMISSIVE = ("lamp_red", "lamp_amber", "lamp_scarlet", "lamp_white")

# Width of the cut edges, in millimetres.
BEVEL = 0.6
BEVELS = {
    "desk_skin": 1.6, "dash_skin": 1.5, "cab_lining_paint": 1.6, "cab_ceiling_paint": 1.5, "cupboard_paint": 1.5,
    "cab_door_paint": 1.5, "window_frame_paint": 1.8, "panel_laminate": 0.6, "moulded_plastic": 1.2, "keyboard_shell": 1.2,
    "rubber_seal": 0.8, "seat_side_leather": 3, "black_steel": 1, "extinguisher_paint": 1, "ladder_paint": 1.2,
    "screw_steel": 0.25, "brass": 0.3, "label_plate": 0.25, "switch_plastic": 0.7, "clear_cover": 0.8,
    # Flat drawings, thin sheets, shadows and glass.
    "joint_shadow": 0, "needle_white": 0, "needle_yellow": 0, "bar_green": 0, "bar_red": 0, "screen_off": 0, "dial_glass": 0,
    "lamp_red": 0, "lamp_amber": 0, "lamp_scarlet": 0, "lamp_white": 0, "lamp_unused": 0, "cab_paper": 0, "perforated_steel": 0,
}  # fmt: skip

# name: (layer of the engine, metres of one repetition, relief, colour). See content/surfaces.ron.
SURFACES = {
    "cab_dials": ("smooth_plastic", 0.1, 0.25, 0.0),
    "panel_laminate": ("grained_plastic", 0.07, 0.7, 0.6),
    "desk_skin": ("grained_plastic", 0.1, 1.0, 0.6),
    "dash_skin": ("grained_plastic", 0.12, 1.0, 0.6),
    "cab_lining_paint": ("composite_panel", 0.5, 0.8, 0.5),
    "cab_ceiling_paint": ("composite_panel", 0.4, 1.0, 0.5),
    "cupboard_paint": ("painted_metal", 0.35, 0.7, 0.5),
    "cab_door_paint": ("painted_metal", 0.4, 0.6, 0.5),
    "window_frame_paint": ("painted_metal", 0.25, 0.8, 0.5),
    "cab_floor_vinyl": ("floor_vinyl", 0.3, 1.0, 0.9),
    "cab_floor_plate": ("floor_plate", 0.25, 1.2, 0.8),
    "extinguisher_paint": ("painted_metal", 0.3, 0.5, 0.5),
    "ladder_paint": ("painted_metal", 0.2, 0.9, 0.8),
    "satin_plastic": ("smooth_plastic", 0.08, 0.8, 0.5),
    "moulded_plastic": ("grained_plastic", 0.05, 0.8, 0.6),
    "gloss_plastic": ("smooth_plastic", 0.1, 0.3, 0.2),
    "switch_plastic": ("smooth_plastic", 0.06, 0.7, 0.5),
    "keyboard_shell": ("smooth_plastic", 0.1, 0.8, 0.5),
    "label_plate": ("smooth_plastic", 0.06, 0.4, 0.3),
    "rubber_seal": ("rubber", 0.1, 0.8, 0.8),
    "bellows_rubber": ("rubber", 0.08, 1.0, 1.0),
    "cable_sheath": ("rubber", 0.06, 0.4, 0.6),
    "brushed_steel": ("brushed_metal", 0.1, 0.8, 0.7),
    "screw_steel": ("brushed_metal", 0.04, 0.5, 0.5),
    "brass": ("brushed_metal", 0.05, 0.6, 0.6),
    "black_steel": ("painted_metal", 0.2, 0.8, 0.7),
    "pipe_steel": ("brushed_metal", 0.12, 0.8, 0.7),
    "perforated_steel": ("perforated_sheet", 0.1, 1.0, 0.6),
    "blind_cloth": ("seat_fabric", 0.08, 0.5, 0.4),
    "seat_cloth": ("seat_fabric", 0.12, 1.0, 1.0),
    "seat_side_leather": ("leather", 0.2, 1.0, 0.8),
    "armrest_dark": ("seat_fabric", 0.08, 1.0, 0.9),
    "armrest_light": ("seat_fabric", 0.08, 1.0, 0.7),
    "button_white": ("smooth_plastic", 0.06, 0.4, 0.3),
    "button_red": ("smooth_plastic", 0.06, 0.4, 0.3),
    "button_green": ("smooth_plastic", 0.06, 0.4, 0.3),
    "button_blue": ("smooth_plastic", 0.06, 0.4, 0.3),
    "button_yellow": ("smooth_plastic", 0.06, 0.4, 0.3),
    "light_diffuser": ("smooth_plastic", 0.1, 0.5, 0.2),
}


def surface_rows():
    lines = ["// Rows of the cab of the Z 27500. Written by assets/cad/z27500/cab_build.py."]
    for name, (surface, size, relief, color) in SURFACES.items():
        lines.append(f'"{name}": (surface: "{surface}", size_metres: {size:g}, relief: {float(relief)}, color: {float(color)}),')
    return "\n".join([*lines, ""])
