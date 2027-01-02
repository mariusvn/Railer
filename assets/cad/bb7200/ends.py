"""In front of and below the nose: buffers, screw coupling, hoses, footplates, obstacle deflector, what carries it. At the front."""

from shapely.geometry import Polygon

from ..bb26000 import end_equipment
from ..bb26000.sheets import polygons_of
from ..bb63500.surfaces import *
from ..shared.facets import FacetMesh
from ..z27500 import detail_shapes
from ..z27500.detail_shapes import across, bolts, chamfered_box, spindle, tube
from .dimensions import *

FACE = -LENGTH / 2
FORWARDS = (0, -1, 0)
STEEL, WORKS, RUBBER = "dirty_steel", "underframe_works", "hose_rubber"


def fitted(build, *arguments):
    """Parts of the BB 26000, whose end beam is a little farther behind its buffers."""
    share = (FACE - BOX_FRONT) / (end_equipment.FACE - end_equipment.BEAM)
    part = FacetMesh()
    build(part, *arguments)
    if detail_shapes.is_lean:
        # Thinner than the dome of the head is round: baked.
        part.polygons.pop("buffer_grease", None)
    return part.mapped(lambda p: (p[0], BOX_FRONT + (p[1] - end_equipment.BEAM) * share, p[2]))


def bolted_plate(mesh, level):
    """Eight-sided plate for an automatic coupler."""
    outline = [(-400, 1232), (-600, 1082), (-600, 830), (-400, 728), (400, 728), (600, 830), (600, 1082), (400, 1232)]
    mesh.prism("slate_grey", "y", outline, (BOX_FRONT - 28, BOX_FRONT + 4))
    if level:
        return
    spots = [(x, z) for x, z in ((-362, 1186), (-180, 1186), (180, 1186), (362, 1186), (-540, 1090), (540, 1090), (-362, 772), (-180, 772), (180, 772), (362, 772))]
    bolts(mesh, STEEL, [(x, BOX_FRONT - 28, z) for x, z in spots], FORWARDS, 48, 26)
    bolts(mesh, "slate_grey", [(x, BOX_FRONT - 28, z) for x in (-440, -250, 250, 440) for z in (880, 1090)], FORWARDS, 22, 9, washer=False)


def brake_hose(mesh, side):
    """Pipe that comes out beside the plate, its cock, the bend over it and the rubber hose."""
    x, inner, y = side * 655, side * 275, BOX_FRONT
    tube(mesh, STEEL, [(x, y + 20, 760), (x, y - 70, 770), (x, y - 92, 850), (x, y - 92, 1080), (x - side * 30, y - 96, 1170), (x - side * 150, y - 100, 1206), (inner + side * 80, y - 110, 1190), (inner + side * 12, y - 140, 1120)], 20, 8, 3)
    spindle(mesh, STEEL, (x, y - 92, 900), (x, y - 92, 1030), [(0, 28), (20, 28), (26, 40), (92, 40), (98, 30), (130, 30)], 8)
    chamfered_box(mesh, STEEL, across(side, 690, 704), (y - 108, y - 78), (950, 1120), 4)
    spindle(mesh, "bare_handrail", (inner + side * 10, y - 136, 1130), (inner, y - 152, 1050), [(0, 27), (28, 27), (32, 33), (58, 33), (62, 28), (82, 28)], 10)
    tube(mesh, RUBBER, [(inner, y - 152, 1060), (inner - side * 6, y - 190, 920), (inner - side * 4, y - 196, 790), (inner + side * 10, y - 158, 690), (inner + side * 50, y - 96, 662)], 26, 9, 5)
    spindle(mesh, STEEL, (inner + side * 44, y - 104, 666), (inner + side * 100, y - 40, 660), [(0, 30), (22, 30), (28, 41), (60, 41), (66, 25)], 10)


def heating_cable(mesh, side):
    """Cable of the train supply, in a large loop, and its plug under the footplate. The left one is the live one."""
    x, y = side * 1215, BOX_FRONT
    is_live = side > 0
    chamfered_box(mesh, "sign_white" if is_live else STEEL, across(side, 1170, 1262), (y - 120, y), (1190, 1388), 8)
    spindle(mesh, "danger_red" if is_live else STEEL, (x, y - 66, 1196), (x, y - 76, 1040), [(0, 40), (40, 46), (70, 46), (74, 34), (156, 28)], 10)
    loop = [(x, y - 74, 1060), (x + side * 14, y - 92, 860), (x + side * 24, y - 110, 560), (x - side * 20, y - 120, 330), (x - side * 150, y - 124, 232), (x - side * 290, y - 118, 330), (x - side * 330, y - 96, 560), (x - side * 330, y - 30, 730)]
    tube(mesh, RUBBER, loop, 25, 9, 5)
    spindle(mesh, STEEL, (x - side * 330, y - 20, 830), (x - side * 330, y - 40, 690), [(0, 120), (60, 120), (70, 70), (120, 60), (140, 34)], 12)


def footplates(mesh, level):
    """Three treads over the beam, on their gussets. Those of the sides turn round the corner."""
    top = 1432
    near = [(640, -8345), (690, -8392), (1400, -8340), (1478, -8290), (1524, -8180), (1524, -7920), (1466, -7900), (1466, BOX_FRONT - 2), (640, BOX_FRONT - 2)]
    plates = [[(side * x, y) for x, y in near] for side in SIDES] + [[(-318, BOX_FRONT - 2), (-318, -8350), (-280, -8394), (280, -8394), (318, -8350), (318, BOX_FRONT - 2)]]
    for outline in plates:
        mesh.prism("tread_light", "z", outline, (top - 30, top - 2))
        if level == 0 and not detail_shapes.is_lean:
            tread = Polygon(outline)
            x0, y0, x1, y1 = tread.bounds
            for k in range(int((y1 - y0) / 24)):
                strip = tread.intersection(rectangle(x0, x1, y0 + 24 * k, y0 + 24 * k + 9))
                for part in polygons_of(strip):
                    top_face(top - 2).plate(mesh, "step_steel", part, 3)
    if level:
        return
    for x in (-1440, -720, -240, 240, 720, 1440):
        mesh.prism("concrete_orange", "x", [(BOX_FRONT, top - 30), (BOX_FRONT - 220, top - 30), (BOX_FRONT, top - 165)], (x - 5, x + 5))


def deflector(mesh, level):
    """Blade hollow towards the front, its lower corners cut, its ends bent a little to the rear."""
    # (distance ahead of the middle, share of the height).
    section = [(8010, 1.0), (7998, 0.8), (8018, 0.55), (8072, 0.32), (8140, 0.14), (8212, 0.0)]
    if level:
        section = [section[k] for k in (0, 2, 5)]
    shares = [-1, -0.94, -0.8, -0.6, -0.3, 0, 0.3, 0.6, 0.8, 0.94, 1] if level == 0 else [-1, -0.62, 0.62, 1]
    low = [(0, 128), (0.63, 132), (1, 330)]
    high = [(0, 450), (0.6, 458), (1, 596)]

    def point(k, share, back=0):
        ahead, part = section[k]
        reach = abs(share)
        bottom, top = interpolate(low, reach), interpolate(high, reach)
        bend = 150 * max(0, reach - 0.6) ** 1.5
        return 1245 * share, -(ahead - bend - 60 * (1 - part) * max(0, reach - 0.63) * 2) + back, bottom + (top - bottom) * part

    for k in range(len(section) - 1):
        for a, b in zip(shares, shares[1:]):
            mesh.patch("scraper_steel", [point(k + 1, a), point(k + 1, b), point(k, b), point(k, a)])
            mesh.patch("scraper_steel", [point(k, a, 14), point(k, b, 14), point(k + 1, b, 14), point(k + 1, a, 14)])
    last = len(section) - 1
    for a, b in zip(shares, shares[1:]):
        mesh.patch("scraper_steel", [point(0, a), point(0, b), point(0, b, 14), point(0, a, 14)])
        mesh.patch("scraper_steel", [point(last, b), point(last, a), point(last, a, 14), point(last, b, 14)])
    for share in (-1, 1):
        edge = [point(k, share) for k in range(last + 1)]
        behind = [point(k, share, 14) for k in range(last + 1)]
        for k in range(last):
            face = [edge[k], edge[k + 1], behind[k + 1], behind[k]]
            mesh.patch("scraper_steel", face if share > 0 else face[::-1])
    for side in SIDES:
        # What carries it: a cast arm under the box, and a brace to the blade.
        mesh.prism(WORKS, "x", [(-7850, BOX_BOTTOM + 4), (-7560, BOX_BOTTOM + 4), (-7600, 300), (-7830, 300)], across(side, 1168, 1196))
        mesh.prism(WORKS, "x", [(-7960, 560), (-7700, 620), (-7700, 420), (-7960, 400)], across(side, 1150, 1167))
        if level == 0:
            mesh.bar(WORKS, [(side * 640, -7985, 360), (side * 660, -7700, 480), (side * 680, -7500, 800)], 60, 6)
            bolts(mesh, STEEL, [point(1, side * s) for s in (0.3, 0.55)] + [point(3, side * s) for s in (0.2, 0.5)], FORWARDS, 34, 10, washer=False)


def below_the_box(mesh, level):
    """Air pipes and valves between the deflector and the bogie."""
    mesh.box(WORKS, (-1120, 1120), (-7560, -7180), (640, 830))
    if level:
        return
    for side in SIDES:
        tube(mesh, "conduit", [(side * 1130, -7560, 700), (side * 1330, -7500, 690), (side * 1345, -7300, 690), (side * 1345, -7180, 740), (side * 1345, -7150, 880)], 24, 8, 4)
        tube(mesh, "conduit", [(side * 1130, -7560, 610), (side * 1290, -7480, 600), (side * 1310, -7250, 600), (side * 1310, -7080, 660), (side * 1310, -7040, 880)], 24, 8, 4)
        # Sand pipe down to the first wheel.
        tube(mesh, RUBBER, [(side * 1150, -7350, 660), (side * 1000, -7300, 500), (side * 860, -7120, 330), (side * 790, -6990, 150)], 26, 8, 3)
    # Valves that hang behind the coupling.
    for x in (-960, 880):
        spindle(mesh, WORKS, (x, -8020, BOX_BOTTOM + 6), (x, -8020, 560), [(0, 96), (40, 96), (50, 70), (140, 74), (150, 40), (230, 30)], 12)


def door_step(mesh, side, level):
    """Guard and step around the outer axle box: two bent plates, a tread below and a bar above."""
    x0, x1 = 1262, 1472
    outline = [(x0, 880), (x0 + 90, 880), (x1, 790), (x1, 420), (x1 - 60, 352), (x0, 352)]
    for y in (-6560, -6010):
        mesh.prism("underframe_grey_dirty", "y", [(side * x, z) for x, z in outline], (y - 5, y + 5))
    mesh.box("underframe_grey_dirty", across(side, x0, x1 - 30), (-6560, -6010), (352, 362))
    if level == 0:
        mesh.box("underframe_grey_dirty", across(side, x0 + 60, x0 + 110), (-6560, -6010), (868, 880))
        mesh.box("underframe_grey_dirty", across(side, x0, x0 + 30), (-6600, -5970), (880, 1060))
        if not detail_shapes.is_lean:
            for k in range(8):
                mesh.box("step_steel", across(side, x0 + 6, x1 - 36), (-6540 + 66 * k, -6532 + 66 * k), (362, 367), without=("bottom",))


def end_gear(level):
    mesh = FacetMesh()
    for side in SIDES:
        mesh.add(fitted(end_equipment.buffer, side, level))
        if level < 2:
            door_step(mesh, side, level)
        if level == 0:
            brake_hose(mesh, side)
            heating_cable(mesh, side)
    mesh.add(fitted(end_equipment.coupling, 2 if level else 0))
    bolted_plate(mesh, level)
    footplates(mesh, level)
    deflector(mesh, level)
    below_the_box(mesh, level)
    return mesh
