"""Lining, ceiling, racks, windows, partitions, stairs and vestibules of the saloon."""

import math
import random

from ..shared.facets import FacetMesh
from .saloon_seats import place_folding_seat
from .saloon_shapes import *
from .train_dimensions import *
from .walls import edges, wall

STAINLESS, ALUMINIUM = "interior_stainless", "interior_aluminium"
AISLE_FLOOR = JACOBS_CUTOUT_TOP + 20  # The real floor stays low between the wheels.
PODIUM = 850
DOOR_HEADER = 2690
PASSAGE_HALF = 400
PASSAGE_TOP = 2700
LAMP_SIDES = 18
SLOT = 340  # Half of the ceiling between the two air rails.

# Half profiles of the ceilings, from the wall to the rails: (x, z).
LOW_CEILING = [(lining(0, 2700)[0], 2700), (1255, 2815), (1185, 2925), (1070, 3020), (910, 3085), (720, 3118), (500, 3130)]
HIGH_CEILING = [(lining(0, 3140)[0], 3140), (1185, 3205), (1120, 3260), (1010, 3300), (840, 3325), (500, 3338)]
VESTIBULE_CEILING = [(lining(0, 3125)[0], 3125), (1140, 3150), (900, 3165), (500, 3172), (0, 3176)]
LOW_RACK, HIGH_RACK = 2480, 2995


def backing(level, mesh, first, last, floor, windows, door=None):
    """Continuous inner wall behind all the panels, with exact openings."""
    openings = [*windows, *([(door[0], door[1], floor - 1, door[3])] if door else [])]
    heights = sorted({*section_levels(floor, 3385), *(z for *_, low, high in openings for z in (low, high) if z > floor)})
    if level:
        heights = [z for z in heights if z in (floor, 3385) or z > 2900 or any(z in opening[2:] for opening in openings)]
    sheet = FacetMesh()

    def material_of(s, z):
        return None if any(a < s < b and low < z < high for a, b, low, high in openings) else "interior_wall"

    wall(sheet, lining, heights, edges(openings), lambda z, below: (first, last), material_of)
    mesh.add(sheet.reversed())


def window_trim(mesh, window, blind_share=0.0):
    first, last, low, high = window
    band(mesh, "interior_window_frame", first - 52, first, low - 50, high + 50, 16, 0)
    band(mesh, "interior_window_frame", last, last + 52, low - 50, high + 50, 16, 0)
    band(mesh, "interior_window_frame", first, last, high, high + 50, 16, 0)
    band(mesh, "interior_window_frame", first - 60, last + 60, low - 50, low, 44, 0)
    for edge in ((first - 14, first, low, high), (last, last + 14, low, high), (first - 14, last + 14, high, high + 14)):
        band(mesh, "interior_rubber", *edge, 18)
    # Roller blind and its bar.
    band(mesh, "interior_window_frame", first + 4, last - 4, high - 42, high + 6, 30, -4)
    # Sides of the opening, in front of the outer gasket.
    for s, inwards in ((first, 1), (last, -1)):
        for bottom, above in zip(section_levels(low, high), section_levels(low, high)[1:]):
            side = [lining(s + 3 * inwards, bottom, -66), lining(s + 3 * inwards, above, -66), lining(s + 3 * inwards, above, 14), lining(s + 3 * inwards, bottom, 14)]
            mesh.polygon("interior_window_frame", side[::-1] if inwards > 0 else side)
    mesh.polygon("interior_window_frame", [lining(first, low + 3, 40), lining(last, low + 3, 40), lining(last, low + 3, -66), lining(first, low + 3, -66)][::-1])
    if blind_share:
        bottom = high - (high - low) * blind_share
        for bottom_edge, top_edge in zip(section_levels(bottom, high - 20), section_levels(bottom, high - 20)[1:]):
            points = [lining(first + 8, bottom_edge, -6), lining(first + 8, top_edge, -6), lining(last - 8, top_edge, -6), lining(last - 8, bottom_edge, -6)]
            both_sides(mesh, "interior_blind", points)
        band(mesh, "interior_window_frame", first + 8, last - 8, bottom - 26, bottom, 6, -12)


def hooks(mesh, s, z):
    """Pair of coat hooks on a pillar."""
    for offset in (-70, 70):
        x = lining(s, z)[0]
        mesh.turned("interior_spot", "x", (x, s + offset, z), [(0, 0), (-28, 0), (-34, 9), (-34, 20), (-24, 26), (0, 26)][::-1], 10)


def hammer_box(mesh, s, z):
    """Emergency hammer behind its cover."""
    band(mesh, "interior_window_frame", s - 60, s + 60, z - 130, z + 130, 34, 0)
    band(mesh, "interior_sign_black", s - 46, s + 46, z - 20, z + 116, 36)
    band(mesh, "interior_sign_red", s - 8, s + 8, z - 5, z + 80, 38)
    band(mesh, "interior_sign_red", s - 30, s + 30, z + 80, z + 96, 38)
    band(mesh, "interior_sign", s - 40, s + 40, z - 116, z - 40, 36)


def heater(mesh, first, last, floor):
    """Convector along the wall, with a grille on its slope."""
    x = lining(0, floor + 150)[0]
    profile = [(lining(0, floor + 262)[0], floor + 262), (x - 42, floor + 250), (x - 98, floor + 95), (x - 98, floor + 45), (x - 70, floor + 38), (x - 70, floor)]
    along(mesh, "interior_heater", profile[::-1], first, last)
    for s, is_first in ((first, True), (last, False)):
        side = [(px, s, z) for px, z in profile] + [lining(s, floor)]
        mesh.polygon("interior_heater", side if is_first else side[::-1])

    def slope(share, lift):
        return x - 42 - 56 * share - lift * 0.94, floor + 250 - 155 * share + lift * 0.34

    slot = [slope(0.62, 1.5), slope(0.14, 1.5)]
    along(mesh, "interior_dark_slot", slot, first + 60, last - 60)
    count = int((last - first - 120) / 34)
    fin = [slope(0.62, 3), slope(0.14, 3)]
    for index in range(count + 1):
        s = first + 60 + index * 34
        along(mesh, "interior_heater", fin, s, s + 15)
    along(mesh, "interior_heater", [slope(0.42, 4), slope(0.36, 4)], first + 60, last - 60)


def lower_wall(mesh, first, last, floor, sill):
    """Panels under the windows, with two joints."""
    band(mesh, "interior_wall_panel", first, last, floor, sill, 5)
    for z in (floor + 330, sill - 110):
        band(mesh, "interior_joint", first, last, z, z + 5, 7)


def lamp_ring(x, s, z, degrees, height):
    """Ring of the pod of a reading lamp at a latitude, 0 at its waist."""
    turn = math.radians(degrees)
    return [
        (x + 124 * math.cos(turn) * math.cos(a), s + 130 * math.cos(turn) * math.sin(a), z + height * math.sin(turn))
        for a in (2 * math.pi * k / LAMP_SIDES for k in range(LAMP_SIDES))
    ]


def spot(mesh, x, s, z):
    """Reading lamp: a deep bowl and a flatter lid of silver plastic, with a dark slit between them."""
    bowl = [lamp_ring(x, s, z, degrees, 104) for degrees in (0, -20, -40, -58, -75)]
    lid = [lamp_ring(x, s, z + 6, degrees, 40) for degrees in (0, 26, 56)]
    loft(mesh, "interior_spot", bowl, closed=True)
    loft(mesh, "interior_spot", lid, closed=True)
    mesh.polygon("interior_spot", lid[-1])
    waist = [(x + (px - x) * 0.965, s + (py - s) * 0.965) for px, py, _ in bowl[0]]
    loft(mesh, "interior_dark_slot", [[(*point, z - 4) for point in waist], [(*point, z + 10) for point in waist]], closed=True)
    mesh.polygon("saloon_light", bowl[-1][::-1])


def cove_spot(mesh, s, z):
    """Lamp like half an egg on the edge of the ceiling, with its light downwards."""
    x = lining(0, z)[0] - 24
    rings = []
    # The pod leans with the ceiling, which hides its back.
    for height, half, lean in ((0, 62, 0), (45, 60, 26), (95, 49, 58), (135, 32, 86), (160, 12, 104)):
        turns = (2 * math.pi * k / 14 for k in range(14))
        rings.append([(min(x - lean + half * math.cos(a), lining(0, z + height)[0]), s + half * math.sin(a), z + height) for a in turns])
    loft(mesh, "interior_spot", rings, closed=True)
    mesh.polygon("interior_spot", rings[0][::-1])
    mesh.polygon("saloon_light", [(px, py, z - 2) for px, py in disc((x - 6, s), 34, 12)][::-1])


def rack(mesh, level, first, last, shelf, is_high=False):
    """Luggage rack: glass shelf, front tube, dark red panel behind it and lamps below."""
    wall_x = lining(0, shelf)[0]
    front = wall_x - 330
    low, high = (shelf + 60, 3140) if is_high else (2396, 2700)
    if level:
        band(mesh, "interior_maroon", first, last, low, high, 6)
        mesh.box("interior_rack", (front, wall_x), (first, last), (shelf, shelf + 25))
        return
    band(mesh, "interior_maroon", first, last, low, high, 10, 0)
    if not is_high:
        band(mesh, "interior_joint", first, last, 2560, 2566, 12)
    shelf_line = [(wall_x - 20, shelf + 6), (front + 24, shelf + 14)]
    along(mesh, "saloon_glass", shelf_line, first, last)
    along(mesh, "saloon_glass", [(x, z + 6) for x, z in shelf_line[::-1]], first, last)
    tube(mesh, "interior_rack", [(front, first, shelf + 14), (front, last, shelf + 14)], 56, 20)
    along(mesh, "interior_rack", [(front + 70, shelf + 4), (front, shelf - 4)], first, last)
    # Half round rail that carries the lamps.
    turns = [math.radians(degrees) for degrees in range(0, 181, 20)]
    along(mesh, "interior_maroon", [(wall_x - 92 + 62 * math.cos(turn), shelf - 46 - 34 * math.sin(turn)) for turn in turns], first, last)
    count = max(2, round((last - first) / 1050) + 1)
    for index in range(count):
        s = first + 16 + index * (last - first - 32) / (count - 1)
        bracket = [(front - 18, shelf + 34), (front - 26, shelf + 10), (front, shelf - 18), (wall_x - 60, shelf - 46), (wall_x, shelf - 90 if not is_high else shelf - 46), (lining(0, shelf + 90)[0], shelf + 90), (wall_x - 40, shelf + 34)]
        mesh.prism("interior_rack", "y", bracket, (s - 7, s + 7))
    lamps = round((last - first) / 690)
    for index in range(lamps):
        s = first + (index + 0.5) * (last - first) / lamps
        spot(mesh, wall_x - 178, s, shelf - 62)


def bicycle_hooks(mesh, first, last):
    """Grey hooks on the dark red panel, over the folding seats."""
    band(mesh, "interior_maroon", first, last, 2396, 2700, 10, 0)
    count = 4
    for index in range(count):
        s = first + (index + 0.5) * (last - first) / count
        x = lining(0, 2560)[0] - 8
        plate = [(x, 2680), (x - 60, 2640), (x - 190, 2655), (x - 235, 2700), (x - 220, 2628), (x - 130, 2560), (x - 60, 2480), (x, 2440)]
        mesh.prism("interior_spot", "y", plate, (s - 14, s + 14))
        mesh.box("interior_spot", (x - 14, x + 4), (s - 55, s + 55), (2430, 2690), without=("left",))
        cove_spot(mesh, s, 2735)


def ceiling(mesh, level, first, last, profile):
    """Left half: curved panel, then the air rail with its two slots."""
    if level:
        along(mesh, "interior_ceiling", [profile[0], profile[len(profile) // 2], (0, profile[-1][1])], first, last)
        return
    material = "interior_ceiling_gloss" if profile is VESTIBULE_CEILING else "interior_ceiling"
    along(mesh, material, profile, first, last)
    if profile is not VESTIBULE_CEILING:
        z = profile[-1][1]
        strips = [(500, 470, ALUMINIUM), (470, 445, "interior_dark_slot"), (445, 420, ALUMINIUM), (420, 395, "interior_dark_slot"), (395, SLOT, ALUMINIUM)]
        for outer, inner, strip in strips:
            is_slot = strip == "interior_dark_slot"
            along(mesh, strip, [(outer, z - (0 if is_slot else 8)), (inner, z - (0 if is_slot else 8))], first, last)
            if is_slot:
                along(mesh, ALUMINIUM, [(outer, z - 8), (outer, z)], first, last)
                along(mesh, ALUMINIUM, [(inner, z), (inner, z - 8)], first, last)
        along(mesh, ALUMINIUM, [(500, z), (500, z - 8)], first, last)
        along(mesh, ALUMINIUM, [(SLOT, z - 8), (SLOT, z + 6)], first, last)
        along(mesh, material, [(SLOT, z + 6), (180, z + 12), (0, z + 14)], first, last)
    # Joints between the panels.
    count = max(1, round((last - first) / 1750))
    for index in range(1, count):
        s = first + index * (last - first) / count
        along(mesh, "interior_joint", [(x - 1, z - 2) for x, z in profile], s, s + 5)


def downlights(mesh, level, first, last, z, pitch=880):
    count = max(1, round((last - first) / pitch))
    for index in range(count):
        s = first + (index + 0.5) * (last - first) / count
        if level:
            mesh.polygon("saloon_light", [(x, y, z - 1) for x, y in disc((0, s), 45, 4)][::-1])
            continue
        ring = [(z, 78), (z - 7, 74), (z - 9, 50), (z + 2, 40), (z + 2, 0), (z + 3, 0), (z + 3, 78)]
        mesh.turned(ALUMINIUM, "z", (0, s, 0), ring, 12)
        mesh.polygon("saloon_light", [(x, y, z - 1) for x, y in disc((0, s), 38, 12)][::-1])


def ceiling_end(mesh, s, profile, faces_front):
    """Closes the space between a ceiling and the roof, left half."""
    outer = [(lining(0, z)[0], z) for z in section_levels(profile[0][1], 3385)]
    inner = list(profile) + ([(0, profile[-1][1])] if profile[-1][0] else [])
    outline = outer + [(0, 3385)] + inner[:0:-1]
    upright(mesh, "interior_wall", s, outline if faces_front else outline[::-1])


def curved_screen(mesh, s, floor, inner=PASSAGE_HALF, top=LOW_RACK - 60):
    """Glass screen held by a tube that rises from the floor and curves to the rack."""
    wall_x = lining(0, top)[0]
    line = bent([(inner, floor), (inner, top), (wall_x - 40, top + 12)], 480)
    tube(mesh, STAINLESS, [(x, s, z) for x, z in line], 38)
    mesh.turned(STAINLESS, "z", (inner, s, 0), [(floor, 42), (floor + 14, 40), (floor + 20, 20), (floor + 20, 0), (floor, 0)], 12)
    glass = [(x + 24, z - 30) for x, z in line if z > floor + 360]
    outline = [(wall_x - 44, floor + 360), *glass[::-1], (inner + 24, floor + 360)]
    both_sides(mesh, "saloon_glass", [(x, s, z) for x, z in outline])
    for x, z in ((inner + 34, floor + 520), (inner + 34, floor + 1150), (wall_x - 330, top - 40)):
        ear = disc((x, z), 28, 10)
        mesh.prism(STAINLESS, "y", ear, (s - 8, s + 8))


def pole(mesh, x, s, floor, ceiling_z):
    tube(mesh, STAINLESS, [(x, s, floor), (x, s, ceiling_z)], 36)
    for low, high in ((floor, floor + 12), (ceiling_z - 12, ceiling_z)):
        mesh.turned(STAINLESS, "z", (x, s, 0), [(low, 0), (low, 44), (high, 44), (high, 0)], 12)


def luggage_rack(mesh, level, first, last, floor):
    """Two grids of steel tubes between glass sides, over the podium."""
    wall_x = lining(0, floor + 300)[0] - 20
    inner = PASSAGE_HALF + 30
    if level:
        mesh.box("interior_stainless", (inner, wall_x), (first, last), (floor + 640, floor + 670))
        return
    for z in (floor + 640,):
        border = bent([(wall_x, first + 20, z), (inner, first + 20, z), (inner, last - 20, z), (wall_x, last - 20, z)], 110)
        tube(mesh, STAINLESS, border, 34)
        for index in range(6):
            x = inner + 90 + index * (wall_x - inner - 130) / 5
            tube(mesh, STAINLESS, [(x, first + 20, z + 6), (x, last - 20, z + 6)], 18, 12)
        guard = bent([(wall_x - 30, first + 60, z), (wall_x - 30, first + 60, z + 190), (wall_x - 30, last - 60, z + 190), (wall_x - 30, last - 60, z)], 80)
        tube(mesh, STAINLESS, guard, 20, 12)
    for s in (first, last):
        outline = [(lining(0, floor)[0], floor + 30), (wall_x, floor + 760), (inner + 330, floor + 760), (inner + 120, floor + 690), (inner + 60, floor + 560), (inner + 60, floor + 30)]
        both_sides(mesh, "saloon_glass", [(x, s, z) for x, z in outline])
        mesh.box(ALUMINIUM, (inner + 40, lining(0, floor)[0]), (s - 14, s + 14), (floor, floor + 32), without=("bottom",))
    for s in (first + 200, first + 420):
        mesh.box(ALUMINIUM, (inner + 100, wall_x - 60), (s, s + 34), (floor, floor + 7), without=("bottom",))


def litter_cabinet(mesh, level, x, s, floor):
    """White cabinet with a round steel lid, facing the rear."""
    mesh.box("interior_seat_shell", (x - 190, x + 190), (s - 250, s), (floor, floor + 720), without=("bottom", "top"))
    top = [(s - 250, floor + 720), (s, floor + 720), (s - 60, floor + 880), (s - 250, floor + 900)]
    mesh.prism("interior_seat_shell", "x", top, (x - 190, x + 190))
    if level:
        return
    for radius_x, radius_z, lift, material in ((128, 66, 2, STAINLESS), (98, 46, 4, "interior_dark_slot")):
        points = []
        for px, pz in disc((0, 0), 1, 16):
            share = 0.5 + pz * radius_z / 170
            points.append((x + px * radius_x, s - 60 * share + lift, floor + 720 + 160 * share + lift * 0.35))
        mesh.polygon(material, points[::-1])
    mesh.box("interior_wall_panel", (x - 150, x + 150), (s, s + 6), (floor + 170, floor + 650), without=("front",))
    mesh.box("interior_wall_panel", (x - 150, x + 150), (s, s + 6), (floor + 40, floor + 150), without=("front",))
    mesh.box("interior_dark_slot", (x - 108, x - 90), (s + 6, s + 8), (floor + 400, floor + 418), without=("front",))


def door_surround(mesh, level, door, floor):
    """Columns, header with its lamp and line map, grab handles and emergency handle of a door."""
    first, last, _, top = door
    wall_x = lining(0, DOOR_HEADER)[0]
    face = [(955, DOOR_HEADER + 10), (900, DOOR_HEADER + 70), (925, 3150)]
    outer = [(lining(0, z)[0], z) for z in section_levels(DOOR_HEADER, 3150)]
    outline = [*outer, *face[::-1], (1010, DOOR_HEADER)]
    mesh.prism("interior_wall", "y", outline, (first - 190, last + 190))
    # Sill and riser between the floor and the edge of the car.
    sill = lining(0, floor)[0]
    mesh.box("interior_floor_plate", (sill - 95, lining(0, 552)[0]), (first, last), (552, floor + 3), without=("bottom", "right"))
    if level:
        return
    for s0, s1, edge in ((first - 185, first, first - 60), (last, last + 185, last + 60)):
        band(mesh, "interior_wall", s0, s1, floor, DOOR_HEADER, 70, 0)
        band(mesh, "interior_joint", s0, s1, floor + 60, floor + 66, 72)
        band(mesh, "interior_rubber", *((s1 - 14, s1) if edge < first else (s0, s0 + 14)), floor, DOOR_HEADER, 72)
        # Vertical grab handle.
        low, high = floor + 800, floor + 1650
        points = [lining(edge, low, 70), lining(edge, low + 40, 130), lining(edge, high - 40, 130), lining(edge, high, 70)]
        tube(mesh, STAINLESS, bent(points, 60), 34)
        # Emergency handle, instructions and door button.
        middle = (s0 + s1) / 2 + (-30 if edge < first else 30)
        band(mesh, "interior_sign", middle - 45, middle + 45, floor + 1740, floor + 1980, 76, 70)
        band(mesh, "interior_sign_red", middle - 32, middle + 32, floor + 1900, floor + 1960, 78)
        band(mesh, "interior_sign_red", middle - 30, middle + 30, floor + 1800, floor + 1830, 104, 76)
        band(mesh, "interior_joint", middle - 32, middle + 32, floor + 1755, floor + 1785, 78)
        band(mesh, "interior_sign_yellow", middle - 32, middle + 32, floor + 1230, floor + 1330, 73)
        x, _, z = lining(middle, floor + 1100, 70)
        mesh.turned(STAINLESS, "x", (x, middle, z), [(0, 0), (0, 36), (-10, 36), (-14, 30), (-14, 0)], 14)
        mesh.turned("interior_sign_green", "x", (x, middle, z), [(-13, 0), (-13, 22), (-20, 20), (-20, 0)], 12)
    # Header: lamp under it, air slot and line map on its face.
    middle = (first + last) / 2
    z = DOOR_HEADER - 1
    mesh.turned(ALUMINIUM, "z", (1090, middle, 0), [(z + 1, 0), (z + 1, 74), (z - 6, 70), (z - 8, 46), (z, 38), (z, 0)][::-1], 12)
    mesh.polygon("saloon_light", [(x, y, z - 2) for x, y in disc((1090, middle), 36, 12)][::-1])

    def on_face(z, lift):
        return 900 + 25 * (z - DOOR_HEADER - 70) / (3150 - DOOR_HEADER - 70) - lift, z

    def plate(material, s0, s1, low, high, lift):
        along(mesh, material, [on_face(low, lift), on_face(high, lift)], s0, s1)

    plate("interior_sign", first + 130, last - 130, 2800, 2965, 2)
    plate("interior_sign_yellow", first + 190, last - 190, 2872, 2882, 4)
    for index in range(15):
        s = first + 210 + index * (last - first - 420) / 14
        plate("interior_sign_black", s - 7, s + 7, 2869, 2885, 6)
        plate("interior_joint", s - 5, s + 40, 2900 + 8 * (index % 3), 2907 + 8 * (index % 3), 4)
    for low in (3052, 3080):
        plate("interior_dark_slot", first + 60, last - 60, low, low + 16, 2)


def etched_leaves(mesh, s, outline, count, seed, spread):
    """Frosted plants printed on both sides of a glass. They stay inside the box `outline`."""
    x0, x1, z0, z1 = outline
    source = random.Random(seed)
    for _ in range(count):
        height = (z1 - z0) * source.uniform(0.18, 0.5)
        x = source.uniform(x0 + 25, x1 - 25)
        z = z0 + (z1 - z0) * source.random() ** 1.6 * 0.55
        lean = source.uniform(-spread, spread)
        width = source.uniform(14, 34)
        points = [(x, z), (x + lean * 0.35 + width, z + height * 0.45), (x + lean, z + height), (x + lean * 0.35 - width * 0.4, z + height * 0.5)]
        points = [(min(max(px, x0), x1), min(pz, z1)) for px, pz in points]
        both_sides(mesh, "interior_etched_glass", [(px, s, pz) for px, pz in points])


def class_sign(mesh, s, x, z, number):
    """Class number over a no-smoking sign."""
    upright(mesh, "interior_sign_black", s, rectangle(x - 4, x + 114, z - 4, z + 234))
    upright(mesh, "interior_sign", s - 2, rectangle(x, x + 110, z, z + 230))
    digit(mesh, "interior_sign_black", s - 4, x + 30, z + 122, 92, number)
    centre = (x + 55, z + 56)
    outer, inner = disc(centre, 44, 14), disc(centre, 34, 14)
    for index in range(14):
        following = (index + 1) % 14
        upright(mesh, "interior_sign_red", s - 4, [outer[index], outer[following], inner[following], inner[index]])
    upright(mesh, "interior_sign_black", s - 4, rectangle(x + 30, x + 78, z + 51, z + 61))
    upright(mesh, "interior_sign_red", s - 5, [(x + 26, z + 78), (x + 33, z + 85), (x + 85, z + 33), (x + 78, z + 26)][::-1])


def toilet_sign(mesh, s, x, z):
    """Two people and an arrow downwards."""
    upright(mesh, "interior_sign_black", s, rectangle(x - 4, x + 184, z - 4, z + 114))
    upright(mesh, "interior_sign", s - 2, rectangle(x, x + 180, z, z + 110))
    for middle, is_skirt in ((x + 34, True), (x + 80, False)):
        upright(mesh, "interior_sign_black", s - 4, disc((middle, z + 90), 9, 10))
        shoulders, hem = (9, 19) if is_skirt else (15, 11)
        upright(mesh, "interior_sign_black", s - 4, [(middle - hem, z + 34), (middle + hem, z + 34), (middle + shoulders, z + 77), (middle - shoulders, z + 77)])
        for leg in (-6, 6):
            upright(mesh, "interior_sign_black", s - 4, rectangle(middle + leg - 4, middle + leg + 4, z + 12, z + 34))
    upright(mesh, "interior_sign_black", s - 4, rectangle(x + 134, x + 146, z + 40, z + 94))
    upright(mesh, "interior_sign_black", s - 4, [(x + 140, z + 14), (x + 164, z + 44), (x + 116, z + 44)])


def poster(mesh, s, x0, x1, z0, z1, seed):
    """Framed notice: a coloured header and lines of text, without any logo."""
    source = random.Random(seed)
    frame(mesh, "interior_heater", rectangle(x0, x1, z0, z1), rectangle(x0 + 18, x1 - 18, z0 + 18, z1 - 18), (s - 14, s))
    upright(mesh, "interior_sign", s - 3, rectangle(x0 + 18, x1 - 18, z0 + 18, z1 - 18))
    left, right, top = x0 + 40, x1 - 40, z1 - 45
    upright(mesh, source.choice(["interior_sign_blue", "interior_sign_green", "interior_maroon"]), s - 5, rectangle(left, right, top - 60, top))
    line = top - 95
    while line > z0 + 50:
        upright(mesh, "interior_joint", s - 5, rectangle(left, left + (right - left) * source.uniform(0.55, 1), line, line + 6))
        line -= 26


def end_partition(mesh, level, s, is_open, floor=AISLE_FLOOR):
    """Glass partition towards the gangway, with its sliding doors and the information display. Faces the front."""
    half = [(PASSAGE_HALF, floor), (lining(0, floor)[0], floor), *((lining(0, z)[0], z) for z in section_levels(floor, 3385)[1:]), (0, 3385), (0, PASSAGE_TOP), (PASSAGE_HALF, PASSAGE_TOP)]
    window = rounded([(PASSAGE_HALF + 70, PODIUM + 130), (760, PODIUM + 130), (1130, 1500), (1130, 2590), (PASSAGE_HALF + 70, 2590)], 190, 5, closed=True)
    if level:
        for side in (1, -1):
            points = [(side * x, s, z) for x, z in half]
            mesh.polygon("interior_wall", points if side > 0 else points[::-1])
        return
    # The wall is a fan of simple pieces around the window.
    x0, x1, z0, z1 = PASSAGE_HALF, 1200, PODIUM + 60, 2650
    ring_in = window
    border = rectangle(x0, x1, z0, z1)
    pieces = [
        [(x0, floor), (lining(0, floor)[0], floor), *((lining(0, z)[0], z) for z in section_levels(floor, z0)[1:]), (x0, z0)],
        [(x1, z0), *((lining(0, z)[0], z) for z in section_levels(z0, z1)), (x1, z1)],
        [(x0, z1), *((lining(0, z)[0], z) for z in section_levels(z1, 3385)), (0, 3385), (0, PASSAGE_TOP), (x0, PASSAGE_TOP)],
    ]
    count = len(ring_in)
    corners = [min(range(count), key=lambda index: math.dist(ring_in[index], corner)) for corner in border]
    for index in range(4):
        start, end = corners[index], corners[(index + 1) % 4]
        span = [ring_in[(start + step) % count] for step in range((end - start) % count + 1)]
        pieces.append([border[index], border[(index + 1) % 4], *span[::-1]])
    for side in (1, -1):
        for piece in pieces:
            points = [(side * x, s, z) for x, z in piece]
            mesh.polygon("interior_wall", points if side > 0 else points[::-1])
    for side in (1, -1):
        def turned(points):
            points = [(side * x, z) for x, z in points]
            return points if side > 0 else points[::-1]

        centre = tuple(sum(axis) / count for axis in zip(*ring_in))
        grown = [(centre[0] + (x - centre[0]) * 1.045, centre[1] + (z - centre[1]) * 1.03) for x, z in ring_in]
        shrunk = [(centre[0] + (x - centre[0]) * 0.96, centre[1] + (z - centre[1]) * 0.975) for x, z in ring_in]
        frame(mesh, ALUMINIUM, turned(grown), turned(shrunk), (s - 14, s + 30))
        both_sides(mesh, "saloon_glass", [(x, s + 8, z) for x, z in turned(shrunk)])
        box = (PASSAGE_HALF + 90, 860, PODIUM + 170, 2380)
        box = box if side > 0 else (-box[1], -box[0], *box[2:])
        etched_leaves(mesh, s + 6, box, 16, 11 + side, 170)
        # Post, then the glazed leaf of the door, slid behind the window when it is open.
        posts = sorted((side * PASSAGE_HALF, side * (PASSAGE_HALF + 46)))
        mesh.box(ALUMINIUM, posts, (s - 22, s + 60), (floor, PASSAGE_TOP), without=("bottom", "top"))
        offset = side * (PASSAGE_HALF - 40 if is_open else 0)
        leaf = sorted((offset + side * 4, offset + side * PASSAGE_HALF))
        inner = (leaf[0] + 45, leaf[1] - 45, floor + 90, PASSAGE_TOP - 70)
        frame(mesh, ALUMINIUM, rectangle(*leaf, floor + 12, PASSAGE_TOP), rectangle(*inner), (s + 66, s + 96))
        both_sides(mesh, "saloon_glass", [(x, s + 80, z) for x, z in rectangle(*inner)])
        etched_leaves(mesh, s + 78, (inner[0], inner[1], inner[2], inner[2] + 1500), 14, 21 + side, 120)
        edge = offset + side * 2
        mesh.box("interior_rubber", (edge - 8, edge + 8), (s + 62, s + 100), (floor + 12, PASSAGE_TOP), without=("bottom", "top"))
        if side > 0:
            button = (offset + 26, s + 64, floor + 1130)
            mesh.turned("interior_sign_green", "y", button, [(0, 0), (0, 56), (-22, 56), (-30, 46), (-30, 0)][::-1], 16)
    mesh.box(ALUMINIUM, (-PASSAGE_HALF - 46, PASSAGE_HALF + 46), (s - 22, s + 60), (PASSAGE_TOP, PASSAGE_TOP + 50))
    display_header(mesh, s)


def display_header(mesh, s):
    """Lintel with the information display and the signs."""
    low = 2790
    mesh.box("interior_wall", (-620, 620), (s - 60, s), (low, 3110), without=("rear",))
    face = s - 60
    upright(mesh, "interior_display", face - 2, rectangle(-430, 330, low + 90, low + 230))
    dotted_text(mesh, "interior_display_text", face - 4, -404, low + 118, 7.4, "BIENVENUE A BORD")
    class_sign(mesh, face - 2, -570, low + 40, "2")
    toilet_sign(mesh, face - 2, 380, low + 105)
    mesh.turned("interior_display", "y", (0, face, low + 265), [(0, 0), (0, 26), (-8, 24), (-8, 0)][::-1], 12)


# Inside the bellows, which are narrower at the bottom to leave room for the dampers.
TUNNEL = [(790, AISLE_FLOOR), (900, 900), (974, 1080), (1069, 1280), (1154, 1460)] + rounded([(1180, 1640), (1180, 2690), (0, 2690)], 260, 4)


def gangway_lining(mesh, level, first, last):
    """Inside of the folds between two cars, from the partition to just past the pivot."""
    floor_sheet(mesh, "interior_floor_plate", -TUNNEL[0][0], TUNNEL[0][0], first, last, AISLE_FLOOR)
    folds = 1 if level else 5
    length = (last - first - 120) / folds

    def ring(s, grow):
        half = [(x + (grow if x else 0), s, z + (grow if z > 2400 else 0)) for x, z in TUNNEL]
        return half + [(-x, y, z) for x, y, z in half[-2::-1]]

    rings = [ring(first, 0)]
    for index in range(folds):
        start = first + index * length
        rings += [ring(start + length / 2, 0 if level else 42), ring(start + length, 0)]
    sheet = FacetMesh()
    loft(sheet, "interior_gangway", rings)
    loft(sheet, "interior_rubber", [ring(last - 120, 0), ring(last, 0)])
    mesh.add(sheet.reversed())


# Stairs of a motor car, counted from the wall of the vestibule towards the high floor.
STAIR_HALF = 400
TREAD, RISER = 290, (HIGH_FLOOR - LOW_FLOOR) / 4
STAIR_DEPTH = 2 * TREAD - 4
GLASS_PLANE = 260


def stairs(mesh, level, number):
    """Wall of the vestibule and stairs, for a viewer who looks to the rear. `s` grows towards the high floor."""
    top = VESTIBULE_CEILING[0][1] + 60
    bay = [(760, 1430), (640, 2960)]
    glazing = [(650, 1730), (545, 2720)]
    wall_line = [(lining(0, z)[0], z) for z in section_levels(LOW_FLOOR, top)]
    for side in (1, -1):
        half = FacetMesh()
        upright(half, "interior_wall", 0, [(STAIR_HALF, LOW_FLOOR), *[p for p in wall_line if p[1] < 1430], (lining(0, 1430)[0], 1430), bay[0], (STAIR_HALF, 1430)])
        upright(half, "interior_wall", 0, [bay[0], (lining(0, 1430)[0], 1430), *[p for p in wall_line if 1430 < p[1] < 2960], (lining(0, 2960)[0], 2960), bay[1]])
        upright(half, "interior_wall", 0, [(0, 2960), bay[1], (lining(0, 2960)[0], 2960), *[p for p in wall_line if p[1] > 2960], (0, top)])
        # Splayed sill, side and lintel.
        half.patch("interior_wall", [(STAIR_HALF, 0, 1430), (760, 0, 1430), (650, GLASS_PLANE, 1730), (STAIR_HALF, GLASS_PLANE, 1730)])
        half.patch("interior_wall", [(760, 0, 1430), (640, 0, 2960), (545, GLASS_PLANE, 2720), (650, GLASS_PLANE, 1730)])
        lintel = [(640, 0, 2960), (608, 70, 2860), (577, 150, 2770), (545, GLASS_PLANE, 2720)]
        for (x0, y0, z0), (x1, y1, z1) in zip(lintel, lintel[1:]):
            half.patch("interior_wall", [(0, y1, z1), (x1, y1, z1), (x0, y0, z0), (0, y0, z0)])
        # Side of the stairs, up to the parapet in front and the high floor behind.
        cheek = [(0, LOW_FLOOR), (STAIR_DEPTH, LOW_FLOOR), (STAIR_DEPTH, HIGH_FLOOR), (GLASS_PLANE + 22, HIGH_FLOOR), (GLASS_PLANE + 22, 1730), (GLASS_PLANE, 1730), (0, 1430)]
        half.polygon("interior_wall", [(STAIR_HALF, y, z) for y, z in cheek][::-1])
        # Wall of the high saloon around the glass.
        back = GLASS_PLANE + 22
        high_line = [(lining(0, z)[0], z) for z in section_levels(HIGH_FLOOR, 3385)]
        solid = [[(STAIR_HALF, HIGH_FLOOR), (lining(0, HIGH_FLOOR)[0], HIGH_FLOOR), *[p for p in high_line if HIGH_FLOOR < p[1] < 1730], (lining(0, 1730)[0], 1730), (650, 1730), (STAIR_HALF, 1730)]]
        solid.append([(650, 1730), (lining(0, 1730)[0], 1730), *[p for p in high_line if 1730 < p[1] < 2720], (lining(0, 2720)[0], 2720), (545, 2720)])
        solid.append([(0, 2720), (lining(0, 2720)[0], 2720), *[p for p in high_line if p[1] > 2720], (0, 3385)])
        for outline in solid:
            upright(half, "interior_wall", back, outline[::-1])
        if not level:
            both_sides(half, "saloon_glass", [(x, GLASS_PLANE + 8, z) for x, z in ((STAIR_HALF + 6, 1730), (650, 1730), (545, 2720), (STAIR_HALF - 20, 2720))])
            half.polygon("interior_rubber", [(650, GLASS_PLANE - 1, 1730), (545, GLASS_PLANE - 1, 2720), (533, GLASS_PLANE - 1, 2720), (636, GLASS_PLANE - 1, 1730)])
            x = STAIR_HALF + 22
            rail = [(x, GLASS_PLANE - 40, 1700), (x, GLASS_PLANE - 40, 1790), (x - 34, 40, 1690), (x - 34, -110, 1290), (x - 34, -110, 1020), (x - 34, 0, 1000)]
            tube(half, STAINLESS, bent(rail, 130), 36)
            half.box("interior_heater", (560, 1000), (-60, 0), (LOW_FLOOR + 30, LOW_FLOOR + 210), without=("rear",))
            for index in range(5):
                z = LOW_FLOOR + 90 + index * 22
                upright(half, "interior_dark_slot", -61, rectangle(590, 970, z, z + 11))
        mesh.add(half if side > 0 else half.mirrored())
    # Steps. The lowest one is wider than the stairs and curved.
    for index in range(4):
        z = LOW_FLOOR + RISER * (index + 1)
        s = TREAD * (index - 1) - 4
        if index == 0:
            curve = [(-680, 0), *((680 * math.sin(math.radians(a)), -330 * math.cos(math.radians(a))) for a in range(-75, 76, 15)), (680, 0)]
            loft(mesh, "interior_wall", [[(x, y, LOW_FLOOR) for x, y in curve], [(x, y, z - 34) for x, y in curve]])
            loft(mesh, ALUMINIUM, [[(x, y, z - 34) for x, y in curve], [(x, y - 5, z - 32) for x, y in curve], [(x, y - 5, z) for x, y in curve]])
            mesh.polygon(ALUMINIUM, [(x, y - 5, z) for x, y in curve])
            mesh.polygon("interior_floor_mat", [(x * 0.94, y * 0.86, z + 1.5) for x, y in curve])
            continue
        upright(mesh, "interior_wall", s, rectangle(-STAIR_HALF, STAIR_HALF, z - RISER, z - 34))
        mesh.box(ALUMINIUM, (-STAIR_HALF, STAIR_HALF), (s - 5, s + 42), (z - 34, z + 1), without=("rear", "left", "right"))
        if index < 3:
            mesh.polygon("interior_floor_mat", [(-STAIR_HALF, s + 42, z), (STAIR_HALF, s + 42, z), (STAIR_HALF, s + TREAD, z), (-STAIR_HALF, s + TREAD, z)])
    for x in (620, 1040):
        for side in (1, -1):
            seat = FacetMesh()
            place_folding_seat(seat, level, 0, 0, LOW_FLOOR, "rear")
            mesh.add(seat.half_turned().moved(x=side * x))
    if not level:
        for side in (1, -1):
            class_sign(mesh, -2, side * 960 - 55, 1950, number)
            poster(mesh, 0, side * 960 - 130, side * 960 + 130, 1530, 1890, 5 + side)


def cab_partition(mesh, level, s, number):
    """Back of the cab: a frosted door between two frosted panels. Faces the rear, made facing the front."""
    outline = [(lining(0, z)[0], z) for z in section_levels(HIGH_FLOOR, 3385)]
    upright(mesh, "interior_wall", s, [(-x, z) for x, z in outline[::-1]] + outline)
    if level:
        return
    for x0, x1 in ((-1010, -440), (-400, 400), (440, 1010)):
        frame(mesh, ALUMINIUM, rectangle(x0, x1, HIGH_FLOOR + 20, 3060), rectangle(x0 + 42, x1 - 42, HIGH_FLOOR + 80, 3010), (s - 26, s))
        for low, high in ((HIGH_FLOOR + 80, 2180), (2210, 3010)):
            upright(mesh, "interior_etched_glass", s - 8, rectangle(x0 + 42, x1 - 42, low, high))
        mesh.box(ALUMINIUM, (x0 + 42, x1 - 42), (s - 20, s), (2180, 2210), without=("rear",))
    mesh.box("interior_wall", (250, 345), (s - 44, s - 8), (2120, 2270), without=("rear",))
    mesh.box(STAINLESS, (265, 330), (s - 74, s - 44), (2175, 2200), without=())
    upright(mesh, "interior_sign_yellow", s - 10, rectangle(-60, 60, 2560, 2600))
    class_sign(mesh, s - 2, 1040, 2380, number)


def saloon_partition(mesh, level, s, number):
    """Glass partition with a sliding door between two parts of the high saloon. Faces both ways."""
    for turn in (False, True):
        half = FacetMesh()
        outline = [(lining(0, z)[0], z) for z in section_levels(2980, 3385)]
        upright(half, "interior_wall", 0, [(-x, z) for x, z in outline[::-1]] + outline)
        if not level:
            class_sign(half, -4, -560, 3030, number)
        mesh.add(half.half_turned().moved(y=s + 20) if turn else half.moved(y=s - 20))
    mesh.box("interior_wall", (-1245, 1245), (s - 20, s + 20), (2940, 2980))
    if level:
        return
    for side in (1, -1):
        x0 = STAIR_HALF + 10
        wall_line = [(lining(0, z)[0], z) for z in section_levels(HIGH_FLOOR, 2940)]
        edge = [(x - 45, z) for x, z in wall_line]
        half = FacetMesh()
        half.box("interior_heater", (x0, x0 + 55), (-28, 28), (HIGH_FLOOR, 2940), without=("bottom",))
        half.prism("interior_heater", "y", wall_line + edge[::-1], (-28, 28))
        half.box("interior_heater", (x0, edge[0][0]), (-24, 24), (HIGH_FLOOR, HIGH_FLOOR + 70), without=("bottom",))
        both_sides(half, "saloon_glass", [(x, 0, z) for x, z in [(x0 + 55, HIGH_FLOOR), *edge, (x0 + 55, 2940)]])
        etched_leaves(half, -2, (x0 + 55, 1230, HIGH_FLOOR + 90, 2750), 22, 31 + side, 190)
        mesh.add((half if side > 0 else half.mirrored()).moved(y=s))
    # The door is slid open, half behind the left panel.
    leaf = (STAIR_HALF - 90, 2 * STAIR_HALF - 90)
    inner = (leaf[0] + 45, leaf[1] - 45, HIGH_FLOOR + 90, 2870)
    frame(mesh, ALUMINIUM, rectangle(*leaf, HIGH_FLOOR + 10, 2940), rectangle(*inner), (s + 34, s + 62))
    both_sides(mesh, "saloon_glass", [(x, s + 48, z) for x, z in rectangle(*inner)])
    etched_leaves(mesh, s + 46, (inner[0], inner[1], inner[2], 2600), 14, 41, 120)
    mesh.box("interior_rubber", (leaf[0] - 14, leaf[0]), (s + 30, s + 66), (HIGH_FLOOR + 10, 2940), without=("bottom",))
    for direction, y in ((-1, s + 34), (1, s + 62)):
        profile = [(0, 0), (0, 56), (direction * 22, 56), (direction * 30, 46), (direction * 30, 0)]
        mesh.turned("interior_sign_green", "y", (leaf[0] + 40, y, HIGH_FLOOR + 1130), profile, 16)


def toilet_module(mesh, level, first, last):
    """Closed volume of the toilets on the left side, its curved door towards the vestibule in front."""
    inner, floor, top = 250, LOW_FLOOR, 3140
    wall_x = 1360
    outline = rounded([(wall_x, first), (inner, first), (inner, last), (wall_x, last)], 430, 1 if level else 7)
    # Only the corner by the door is curved.
    corner = [point for point in outline if point[1] < first + 440]
    outline = corner + rounded([corner[-1], (inner, last), (wall_x, last)], 60, 2)[1:]

    def ring(z, grow=0):
        points = []
        for x, s in outline:
            limit = lining(0, z)[0]
            points.append((min(x, limit) - (grow if x < wall_x else 0), s - (grow if s < first + 200 else 0) + (grow if s > last - 30 else 0), z))
        return points

    levels = [floor, *(z for z in section_levels(floor, top)[1:-1] if z > 1300), top]
    loft(mesh, "interior_wall", [ring(z) for z in (levels if not level else (floor, 1500, 2450, top))])
    if level:
        return
    loft(mesh, "interior_joint", [ring(2520, 2), ring(2527, 2)])
    loft(mesh, ALUMINIUM, [ring(floor, 3), ring(floor + 90, 3)])
    # Edges of the sliding door, on the curve.
    for index in (1, 7):
        (x, s, _), (nx, ns, _) = ring(floor, 3)[index], ring(floor, 3)[index + 1]
        length = math.dist((x, s), (nx, ns))
        dx, ds = (nx - x) / length * 7, (ns - s) / length * 7
        mesh.polygon("interior_joint", [(x, s, floor + 90), (x, s, 2520), (x + dx, s + ds, 2520), (x + dx, s + ds, floor + 90)])
    mesh.box("interior_heater", (inner - 45, inner - 4), (first + 520, first + 560), (floor + 850, floor + 890))
    tube(mesh, "interior_heater", bent([(inner, first + 540, floor + 850), (inner - 60, first + 540, floor + 850), (inner - 60, first + 540, floor + 1090), (inner, first + 540, floor + 1090)], 45, 12), 30, 12)
    mesh.turned("interior_sign_green", "x", (inner, first + 640, floor + 1130), [(0, 0), (0, 24), (-10, 22), (-10, 0)], 12)


def toilet_signs(mesh, x, s, z):
    """Framed notices on the side of the toilets that faces the aisle: `x` is the plane, on the right side."""
    for offset, seed in ((0, 3), (430, 4)):
        plate = FacetMesh()
        poster(plate, 0, -180, 180, z, z + 520, seed)
        # Turned to face the left side of the car.
        mesh.add(plate.mapped(lambda point: (x - point[1], s + offset + point[0], point[2])))
