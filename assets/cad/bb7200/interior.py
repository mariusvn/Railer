"""The cab as it shows through its windows from outside: the coarse level of the cab model, in a few finishes.

Their names must not start with `interior_`: the engine lights those at night, like the saloon of a passenger train.
"""

from ..shared.facets import FacetMesh

LINING = ("lining_cream", "lining_cream_plain", "bulkhead_cream", "ceiling_cream", "box_grey", "light_diffuser", "switch_plastic", "button_white")
COLOURED = {"blind_blue": "cabin_blind", "extinguisher_paint": "sign_red"}
# The outside has these already, or nobody sees them from there.
LEFT_OUT = ("dial_glass", "concrete_grey", "eave_white")


def interior(level):
    from ..shared.steel_shapes import APPEARANCES
    from ..z27500 import cab_shapes  # noqa: F401, adds the finishes of a cab
    from .cab_desk import below, console, panels, shelf, table
    from .cab_materials import MATERIALS
    from .cab_room import blind, ceiling, corner_post, floor, rear_wall, right_front, seats, side_wall, windscreen_wall

    if level:
        mesh = FacetMesh()
        mesh.box("cabin_dark", (-1380, 1380), (-7500, -6040), (1600, 3230))
        return mesh
    APPEARANCES.update({name: values for name, values in MATERIALS.items() if name not in APPEARANCES})
    whole, half = FacetMesh(), FacetMesh()
    for build in (side_wall, corner_post, windscreen_wall):
        build(half, 1)
    whole.add(half).add(half.mirrored())
    for build in (ceiling, floor, right_front, rear_wall, panels, shelf, table, console, seats, below):
        build(whole, 1)
    for sign in (-1, 1):
        blind(whole, sign, 1)
    mesh = FacetMesh()
    for material, polygons in whole.polygons.items():
        if material not in LEFT_OUT:
            mesh.polygons.setdefault("cabin_lining" if material in LINING else COLOURED.get(material, "cabin_dark"), []).extend(polygons)
    return mesh
