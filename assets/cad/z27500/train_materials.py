"""Finishes of the exterior, added to those shared by the vehicles.

The relief of each name is in content/surfaces.ron.
"""

from ..shared.steel_shapes import APPEARANCES

# name: (sRGB colour, metallic, roughness)
APPEARANCES |= {
    # Body
    "window_frame": ("#33373A", 0.3, 0.42),
    "window_gasket": ("#101112", 0.0, 0.75),
    "body_seam": ("#1A1B1C", 0.0, 0.9),
    "door_seal": ("#17181A", 0.0, 0.8),
    "gutter_aluminium": ("#8F9496", 0.85, 0.42),
    "tread_aluminium": ("#8A8D8F", 0.85, 0.5),
    "display_glass": ("#07090A", 0.0, 0.08),
    "display_pixels": ("#E8902A", 0.0, 0.5),
    "marking_white": ("#D9DBD8", 0.0, 0.55),
    "marking_dark": ("#2A2D2F", 0.0, 0.55),
    "marking_yellow": ("#E3B21C", 0.0, 0.5),
    "label_red": ("#A8231C", 0.0, 0.5),
    "button_green": ("#2C8A4A", 0.0, 0.35),
    "reflector_red": ("#8E1412", 0.0, 0.25),
    "grille_paint": ("#5A5F62", 0.15, 0.55),
    # Nose
    "lamp_bowl": ("#C9CCCC", 0.0, 0.4),
    "lamp_reflector": ("#E2E5E6", 1.0, 0.12),
    "lamp_glass": ("#C9D2D6", 0.0, 0.06),
    "wiper_arm": ("#1B1C1D", 0.2, 0.5),
    # Bogies and underframe
    "bogie_frame": ("#665847", 0.0, 0.82),
    "bogie_dust": ("#6C5C48", 0.0, 0.86),
    "underframe_grey": ("#585954", 0.0, 0.76),
    "dirty_steel": ("#4A433B", 0.45, 0.72),
    "wheel_steel": ("#5C524A", 0.6, 0.6),
    "wheel_tread": ("#B9B6B0", 1.0, 0.24),
    "disc_steel": ("#86827D", 1.0, 0.34),
    "damper_paint": ("#68635A", 0.0, 0.78),
    "spring_steel": ("#26272A", 0.3, 0.45),
    "galvanised": ("#8F938F", 0.8, 0.5),
    "brass": ("#A98544", 0.9, 0.38),
    "copper_braid": ("#80603F", 1.0, 0.45),
    "steel_braid": ("#8D8F8E", 1.0, 0.45),
    "earth_cable": ("#2E2B27", 0.0, 0.8),
    "conduit": ("#1C1C1B", 0.0, 0.7),
    # Roof
    "roof_deck": ("#4B4A48", 0.2, 0.8),
    "roof_metal": ("#7E8282", 0.55, 0.52),
    "roof_steel": ("#5C5550", 0.4, 0.6),
    "roof_grille": ("#2C2E2F", 0.4, 0.6),
    "resistor_strip": ("#6B5F55", 1.0, 0.42),
    "motor_cast": ("#7C8286", 0.5, 0.5),
    "copper_bar": ("#8A5A3C", 1.0, 0.36),
    "insulator_brown": ("#4E2416", 0.0, 0.12),
    "pantograph_paint": ("#55595B", 0.25, 0.5),
    # Painted for the part, see painted_parts.py: average look, their textures replace it.
    "bogie_painted": ("#665847", 0.0, 0.82),
    "coupler_painted": ("#4A4A48", 0.4, 0.55),
    "roof_painted": ("#6E6E6A", 0.4, 0.6),
    "wheelset_painted": ("#6A6058", 0.6, 0.5),
    "interior_seat_painted": ("#8A88A0", 0.0, 0.7),
    "interior_shell_painted": ("#D2CDC0", 0.0, 0.42),
    # Gangway
    "bellows_fabric": ("#17171A", 0.0, 0.88),
    "bellows_frame": ("#A5A8A8", 0.9, 0.35),
}
