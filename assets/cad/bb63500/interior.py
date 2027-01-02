"""The cab as it shows through its windows from outside: the coarse level of the cab model, in three finishes.

Their names must not start with `interior_`: the engine lights those at night, like the saloon of a passenger train.
"""

from ..shared.facets import FacetMesh

FINISHES = {
    "cabin_lining": ("cab_cream", "cab_ceiling", "cabinet_cream", "pipe_cream", "mesh_cream", "valve_yellow", "cab_paper", "button_white", "light_diffuser"),
    "cabin_desk": ("desk_ochre", "extinguisher_paint", "lantern_brown"),
}
# The outside has these already.
LEFT_OUT = ("dial_glass",)


def interior(level):
    from ..shared.steel_shapes import APPEARANCES
    from ..z27500 import cab_shapes  # noqa: F401, adds the finishes of a cab
    from .cab_desk import desk
    from .cab_materials import MATERIALS
    from .cab_room import CABINET_DEPTH, CABINET_HALF, CABINET_TOP, ceiling, floor, room, stool, walls
    from .cab_frame import DESK_BACK, DESK_FACE, DESK_HALF, DIALS_TOP, FLOOR, REAR_WALL, STOOLS, TABLE_EDGE

    APPEARANCES.update({name: values for name, values in MATERIALS.items() if name not in APPEARANCES})
    finish_of = {source: name for name, sources in FINISHES.items() for source in sources}
    if level == 0:
        whole = desk(1).add(room(1))
    else:
        # From afar: the linings, and the bulk of the desk, of the cupboard and of both seats.
        whole = FacetMesh()
        walls(whole, 1)
        ceiling(whole, 1)
        floor(whole, 1)
        whole.prism("desk_ochre", "x", [(DESK_BACK, FLOOR), (DESK_FACE, FLOOR), TABLE_EDGE, (3115, 2652), DIALS_TOP, (DESK_BACK, 2930)], (-DESK_HALF, DESK_HALF))
        whole.box("cabinet_cream", (-CABINET_HALF, CABINET_HALF), (REAR_WALL - CABINET_DEPTH, REAR_WALL), (FLOOR, CABINET_TOP))
        for x, y in STOOLS if level == 1 else ():
            stool(whole, x, y, 1)
    mesh = FacetMesh()
    for material, polygons in whole.polygons.items():
        if material not in LEFT_OUT:
            mesh.polygons.setdefault(finish_of.get(material, "cabin_dark"), []).extend(polygons)
    return mesh
