"""Cab as it shows from outside, behind the windscreens: desk, seat, walls. The view from the seat has its own model."""

from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500.detail_shapes import spindle
from .car_body import BENDS
from .cab_wall import cab_window
from .dimensions import *
from .nose import pane, sunk
from .saloon import reveal

LINING, DARK, GREY = "cabin_lining", "cabin_dark", "z2_band"
# From the skin of the sides and of the front to the lining.
SIDE, FRONT = 122, 96
ARCH = [(1258, 3230), (1090, 3440), (880, 3520), (-880, 3520), (-1090, 3440), (-1258, 3230)]

# Of the front lining, along the sides.
EDGE = [(half_width(z) - SIDE + 3, z) for z in (1950, 2050, 2600, 3000)]


def first(z):
    """Where the lining starts behind the front."""
    return place(front(z)) + FRONT + sunk(z) * 0.4


def cab_inside(level):
    mesh = FacetMesh()
    back = place(CAB_WALL - 30)
    for way in SIDES:
        face = Face(lambda y, z, depth=0, way=way: (way * (half_width(z) - SIDE - depth), y, z), way > 0)
        face.sheet(mesh, LINING, [(first(1300), 1300), (back, 1300), (back, 3235), *((first(z), z) for z in (3235, 3030, 2330, KNEE))], [cab_window(4)], rows=BENDS)
        reveal(mesh, face, cab_window(4), SIDE - 30, LINING, is_inwards=True)
    # Behind the front, around both panes.
    inner = Face(lambda x, z, depth=0: (x, first(z) + depth, z), True)
    inner.sheet(mesh, LINING, [*((-x, z) for x, z in EDGE[::-1]), *EDGE, *ARCH], [pane(way, 44) for way in SIDES], rows=(KNEE, 2330, 3030))
    for way in SIDES:
        reveal(mesh, inner, pane(way, 44), FRONT - 38, LINING, is_inwards=True)
    mesh.polygon(DARK, [(-1300, first(1300), 1300), (1300, first(1300), 1300), (1300, back, 1300), (-1300, back, 1300)])
    for (x0, z0), (x1, z1) in zip(ARCH, ARCH[1:]):
        facing(mesh, LINING, [(x0, first(z0), z0), (x1, first(z1), z1), (x1, back, z1), (x0, back, z0)], (-(x0 + x1) * 0.2, 0, -400))
    front_face(back).sheet(mesh, LINING, [(-1302, 1300), (1302, 1300), *ARCH])
    # Desk, its hood on the side of the driver, and two seats.
    desk = [(-1290, first(2300)), (1290, first(2300)), (1290, place(1080)), (-1290, place(1080))]
    mesh.prism(DARK, "z", desk, (1950, 2230))
    for x0, x1, top in ((60, 1260, 2470), (-1260, -60, 2420)):
        mesh.prism(DARK, "x", [(place(560), 2230), (place(820), 2230), (place(700), top), (place(540), top)], (x0, x1))
    if level < 2:
        for x in (620, -700):
            mesh.box(GREY, (x - 230, x + 230), (place(1480), place(1900)), (1760, 1880))
            mesh.prism(GREY, "x", [(place(1840), 1880), (place(1960), 1880), (place(2040), 2640), (place(1970), 2640)], (x - 215, x + 215))
            spindle(mesh, DARK, (x, place(1700), 1300), (x, place(1700), 1760), [(0, 150), (20, 70), (460, 60)], 8)
    return mesh
