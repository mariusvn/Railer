"""Equipment behind the roof fairings. Only the general shapes are known from photos."""

from ..shared.facets import FacetMesh
from .car_body import flat
from .train_dimensions import *

EQUIPMENT, DARK = "roof_equipment", "roof_dark"


def deck(mesh, start, end):
    flat(mesh, DARK, 1180, start, end, ROOF_DECK)


def hood(mesh, start, end, top, half=1010, chamfer=230, material=EQUIPMENT):
    """Housing with sloped sides, as wide as the space between the fairings."""
    outline = [(-half, ROOF_DECK), (half, ROOF_DECK), (half, top - 170), (half - chamfer, top), (chamfer - half, top), (-half, top - 170)]
    mesh.prism(material, "y", outline, (start, end))


def fan(mesh, s, top, radius=430):
    mesh.turned(EQUIPMENT, "z", (0, s, 0), [(top, radius), (top + 55, radius), (top + 55, radius - 25), (top, radius - 25)], 20)
    mesh.turned(DARK, "z", (0, s, 0), [(top, 0), (top, radius - 25), (top + 18, radius - 25), (top + 18, 0)], 20)
    for x_range, y_range in (((25 - radius, radius - 25), (s - 12, s + 12)), ((-12, 12), (s + 25 - radius, s + radius - 25))):
        mesh.box(EQUIPMENT, x_range, y_range, (top + 18, top + 45), without=("bottom",))


def grids(mesh, start, end, top, half=1010, count=4):
    """Dark openings on the sloped sides of a hood."""
    pitch = (end - start) / count
    for index in range(count):
        first, last = start + index * pitch + 60, start + (index + 1) * pitch - 60
        for side in (-1, 1):
            points = [(side * (half - 25), first, top - 147), (side * (half - 25), last, top - 147), (side * (half - 200), last, top - 18), (side * (half - 200), first, top - 18)]
            points = [(x + side * 4, y, z + 4) for x, y, z in points]
            mesh.polygon(DARK, points if side > 0 else points[::-1])


def brake_resistor(mesh, start, end):
    """Open box of braking resistors, the tallest equipment of a motor car."""
    mesh.prism(EQUIPMENT, "x", [(start, 3560), (end, 3560), (end - 130, TOP_HEIGHT), (start + 130, TOP_HEIGHT)], (-880, 880))
    length = end - start
    for index in range(3):
        first, last = start + 190 + index * (length - 330) / 3, start + 140 + (index + 1) * (length - 330) / 3
        for side in (-1, 1):
            points = [(side * 884, first, 3640), (side * 884, last, 3640), (side * 884, last, 3960), (side * 884, first, 3960)]
            mesh.polygon(DARK, points if side > 0 else points[::-1])
    for x in (-880, 880):
        mesh.box(DARK, (x - 60, x + 60), (start + 40, end - 40), (ROOF_DECK, 3560), without=("bottom",))


def reservoir(mesh, start, end, x, radius):
    mesh.turned(EQUIPMENT, "y", (x, 0, ROOF_DECK + radius + 40), [(start, 0), (start + 60, radius), (end - 60, radius), (end, 0)], 14)
    for y in (start + 200, end - 260):
        mesh.box(DARK, (x - radius, x + radius), (y, y + 60), (ROOF_DECK, ROOF_DECK + radius), without=("bottom",))


def compressor_group(mesh, start):
    for x, y, size, height in ((-650, 100, 330, 330), (-250, 60, 260, 420), (650, 120, 360, 350), (250, 480, 420, 260), (-620, 640, 380, 240)):
        mesh.box(EQUIPMENT, (x - size / 2, x + size / 2), (start + y, start + y + size), (ROOF_DECK, ROOF_DECK + height), without=("bottom",))
    for x in (-80, 130):
        mesh.turned(EQUIPMENT, "z", (x, start + 200, 0), [(ROOF_DECK, 0), (ROOF_DECK, 95), (ROOF_DECK + 430, 95), (ROOF_DECK + 470, 0)], 10)
    for x in (-900, -860, 880, 920):
        mesh.bar(DARK, [(x, start - 200, 3440), (x, start + 1100, 3440)], 45, 5)


def motor_car_roof(level):
    mesh = FacetMesh()
    end = MOTOR_CAR_LENGTH - HALF_GANGWAY
    deck(mesh, CAB_SEAM, end)
    if level == 2:
        hood(mesh, 4700, 7950, TOP_HEIGHT, 880, 120)
        hood(mesh, 11500, 19900, 3985)
        return mesh
    brake_resistor(mesh, 4650, 6200)
    brake_resistor(mesh, 6350, 7900)
    for start, stop in ((11500, 15700), (16000, 19900)):
        hood(mesh, start, stop, 3960)
    if level == 0:
        reservoir(mesh, 8200, 10000, -520, 230)
        reservoir(mesh, 8200, 10000, 320, 200)
        compressor_group(mesh, 10150)
        for start, stop in ((11500, 15700), (16000, 19900)):
            grids(mesh, start, stop, 3960)
        fan(mesh, 12500, 3960)
        fan(mesh, 14300, 3960)
        fan(mesh, 17900, 3960)
        for x in (-250, 0, 250):
            mesh.bar("rubber", [(x, 19900, 3520), (x, 20400, 3600), (x, 20980, 3610)], 60, 6)
    return mesh


def trailer_roof(level, pantograph):
    mesh = FacetMesh()
    half = TRAILER_LENGTH / 2 - HALF_GANGWAY
    deck(mesh, -half, half)
    hoods = [(-6700, -2700), (-2100, 1500)] + ([] if pantograph else [(2200, 6600)])
    for index, (start, stop) in enumerate(hoods):
        top = (3960, 3860, 3930)[index]
        hood(mesh, start, stop, top)
        if level == 0:
            grids(mesh, start, stop, top)
            fan(mesh, (start + stop) / 2 - 700, top)
            fan(mesh, (start + stop) / 2 + 700, top)
    if level == 0:
        for direction in (-1, 1):
            for x in (-250, 0, 250):
                mesh.bar("rubber", [(x, direction * 6950, 3480), (x, direction * 7150, 3600), (x, direction * 7680, 3610)], 60, 6)
        if pantograph:
            mesh.box(EQUIPMENT, (-900, -250), (2300, 3300), (ROOF_DECK, 3780), without=("bottom",))
            mesh.box(EQUIPMENT, (200, 850), (2200, 3000), (ROOF_DECK, 3700), without=("bottom",))
            mesh.bar("bare_steel", [(0, 3300, 3800), (0, 4300, 3800), (0, 6300, 3560)], 40, 6)
            insulator(mesh, 0, 3300, 3780)
    return mesh


def insulator(mesh, x, y, top, bottom=ROOF_DECK):
    profile, z = [(bottom, 0), (bottom, 45)], bottom
    count = 4
    step = (top - bottom) / count
    for _ in range(count):
        profile += [(z + step * 0.4, 75), (z + step, 45)]
        z += step
    mesh.turned("insulator", "z", (x, y, 0), profile + [(top, 0)], 8)
