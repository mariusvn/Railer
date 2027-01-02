"""Finishes of the cab, added to those of the cab of the Z 27500. Plain Python: also read by cab_build.py."""

# name: (sRGB colour, metallic, roughness)
MATERIALS = {
    # The name is that of the image beside the model.
    "cab_prints": ("#FFFFFF", 0.0, 0.42),
    "cab_cream": ("#BDB59C", 0.0, 0.5),
    "cab_ceiling": ("#A9A590", 0.0, 0.7),
    "desk_ochre": ("#A4692A", 0.0, 0.42),
    "lino_dark": ("#2E2D2C", 0.0, 0.55),
    "stool_vinyl": ("#1D1B1C", 0.0, 0.5),
    "cabinet_cream": ("#B3AB92", 0.0, 0.5),
    "desk_plate": ("#1F1F20", 0.0, 0.5),
    "polished_steel": ("#B4B6B4", 0.9, 0.3),
    "desk_trim": ("#A6A8A5", 0.85, 0.46),
    "valve_yellow": ("#C9B264", 0.0, 0.5),
    "pipe_cream": ("#B9B197", 0.0, 0.5),
    "window_rubber": ("#161616", 0.0, 0.6),
    "armrest_blue": ("#232B3B", 0.0, 0.6),
    "mesh_cream": ("#A79F88", 0.1, 0.6),
    "lantern_brown": ("#3F2A22", 0.0, 0.45),
    "glass_lens_off": ("#3A3A34", 0.0, 0.2),
    "lens_red": ("#2A0806", 0.0, 0.25),
    "lens_amber": ("#3A2206", 0.0, 0.25),
    "lens_white": ("#55544E", 0.0, 0.25),
    "lens_clear": ("#55544E", 0.0, 0.25),
    "amber_glass": ("#8A5A14", 0.0, 0.2),
    "braided_cord": ("#1A1A1B", 0.0, 0.9),
    "needle_black": ("#121212", 0.0, 0.5),
    "shunter_brown": ("#33272A", 0.0, 0.45),
    "shunter_roof": ("#3B2F30", 0.0, 0.62),
    "soot": ("#1E1B1A", 0.0, 0.9),
    "deep_shadow": ("#0D0C0B", 0.0, 0.95),
}  # fmt: skip

EMISSIVE = {"lens_clear": "#FFF1CC", "lens_red": "#FF2A14", "lens_amber": "#FFAA28"}

# Finishes with a painted texture of their own, and its side in pixels. See cab_painting.py.
PAINTED = {"cab_cream": 4096, "cab_ceiling": 2048, "desk_ochre": 2048, "lino_dark": 2048, "cabinet_cream": 2048, "stool_vinyl": 1024, "valve_yellow": 1024}

# Width of the cut edges, in millimetres.
BEVEL = 0.6
BEVELS = {
    "desk_ochre": 1.2, "cabinet_cream": 1.6, "cab_cream": 1.0, "lantern_brown": 2.0, "polished_steel": 0.5, "desk_trim": 0.4, "desk_plate": 0.4, "window_rubber": 1.2, "stool_vinyl": 0,
    "joint_shadow": 0, "amber_glass": 0, "needle_white": 0, "needle_black": 0, "sticker_red": 0, "dial_glass": 0, "lens_red": 0, "lens_amber": 0, "lens_white": 0, "lens_clear": 0, "glass_lens_off": 0, "cab_paper": 0,
    "deep_shadow": 0, "soot": 0, "braided_cord": 0, "cab_ceiling": 0, "lino_dark": 0, "shunter_brown": 0, "shunter_roof": 0, "mesh_cream": 0,
}  # fmt: skip
