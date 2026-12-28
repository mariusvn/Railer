"""Vias, Coursan, Nissan-lez-Ensérune and Marseillan-Plage. Sources and confidence: REFERENCES.md.

`x` 0 and `b` 0 in the middle of the main block, under its ridge. Tracks towards positive `b`.
"""

from midi_shapes import (
    House, Wall, chimney, downpipe, gable_roof, gutter, sign_board,
)
from structure_document import publish
from structure_shapes import Structure, beam, box, prism, round_bar

GROUND = -0.6


def eave_brackets(structure, places, b, side, eave, reach):
    """Curved timber brackets under a wide eave."""
    if structure.level:
        return
    for x in places:
        outline = [(b, eave - 0.95), (b + side * 0.12, eave - 0.9), (b + side * 0.2, eave - 0.6), (b + side * 0.38, eave - 0.3), (b + side * reach, eave - 0.16),
                   (b + side * reach, eave - 0.03), (b, eave - 0.03)]  # fmt: skip
        structure.add("timber", prism("x", outline, (x - 0.06, x + 0.06)), plain=True)


def vias_station(level):
    """Closed building: rendered panels between bands of dark basalt, wide eaves on brackets, two low wings."""
    structure = Structure("vias_station", level)
    half, depth, eave, ridge = 7.45, 4.75, 7.35, 9.3
    slope = (ridge - eave) / (depth + 0.7)
    top = eave + 0.7 * slope - 0.14
    house = House(structure, "render_vias", (-half, half), (-depth, depth), top, ridge - 0.17, GROUND, "basalt")
    gable_roof(structure, (-half - 0.55, half + 0.55), (-depth - 0.7, depth + 0.7), (eave, eave), ridge, 0)
    bays = (-4.75, 0.0, 4.75)
    for side in (-1, 1):
        wall = house.front if side > 0 else house.back
        for x in bays:
            if level < 2:
                # The band goes up through both storeys, with long and short blocks.
                wall.band("basalt", (x - 1.0, x + 1.0), (0.45, 3.35), 0.04)
                wall.band("basalt", (x - 0.85, x + 0.85), (3.35, top - 0.12), 0.04)
                wall.chained("basalt", x, 0.98, (0.45, top - 0.2), 0.42, 0.05, 0.14)
            wall.square_opening(x, 0.62, 0.06, 3.0, "joinery_white", 0.2, 0.07, 0, 0.06)
            wall.square_opening(x, 0.52, 4.45, 6.1, "joinery_white", 0.18, 0.07, 0.12, 0.05)
            wall.railing(x, 0.52, 4.45)
        for end in (-1, 1):
            corner = end * (half - 0.36)
            wall.slab("basalt", (corner - 0.4, corner + 0.4), (0.45, top - 0.12), 0.05)
            wall.chained("basalt", corner - end * 0.05, 0.35, (0.45, top - 0.2), 0.42, 0.055, 0.2)
        wall.band("basalt", (-half - 0.05, half + 0.05), (GROUND, 0.45), 0.08)
        wall.slab("timber", (-half - 0.5, half + 0.5), (top - 0.14, top + 0.02), 0.06)
        eave_brackets(structure, [end * place for place in (1.35, 3.4, 6.1, half - 0.1) for end in (-1, 1)], side * depth, side, eave, 0.66)
        gutter(structure, (-half - 0.55, half + 0.55), side * (depth + 0.7), eave + 0.0, side)
        downpipe(structure, half - 0.02, side * depth, eave, side)
        if side > 0:
            wall.text("VIAS", -2.35, 4.35, 0.42)
            sign_board(wall, "VIAS", -2.35, 2.7, 1.5)
    # Low wings, a little set back.
    for end in (-1, 1):
        near, far, deep = half, half + 4.6, 4.05
        wing_eave, wing_ridge = 4.45, 6.15
        across = sorted((end * near, end * far))
        wing_top = wing_eave + 0.35 * (wing_ridge - wing_eave) / (deep + 0.35) - 0.14
        wing = House(structure, "render_vias", across, (-deep, deep), wing_top, wing_ridge - 0.17, GROUND, "basalt")
        gable_roof(structure, sorted((end * near, end * (far + 0.3))), (-deep - 0.35, deep + 0.35), (wing_eave, wing_eave), wing_ridge, 0)
        for side in (-1, 1):
            wall = wing.front if side > 0 else wing.back
            wall.square_opening(end * (near + 2.15), 0.62, 0.06, 2.95, "joinery_white", 0.32, 0.07, 0, 0.05)
            wall.band("basalt", across, (GROUND, 0.45), 0.08)
            wall.slab("basalt", across, (wing_top - 0.3, wing_top), 0.05)
            wall.slab("basalt", sorted((end * (far - 0.42), end * far)), (0.45, wing_top - 0.3), 0.05)
            wall.chained("basalt", end * (far - 0.42), 0.36, (0.45, wing_top - 0.3), 0.42, 0.055, 0.16)
        gable = wing.right if end > 0 else wing.left
        gable.slab("basalt", (-deep, deep), (GROUND, 0.45), 0.08)
        for side in (-1, 1):
            gable.slab("basalt", sorted((side * (deep - 0.45), side * (deep + 0.05))), (0.45, wing_top - 0.05), 0.05)
        wing.build()
        chimney(structure, end * (near + 2.5), -0.1, wing_ridge - 0.5, wing_ridge + 1.0, (0.3, 0.3), "basalt", 0)
    for end in (-1, 1):
        gable = house.right if end > 0 else house.left
        for side in (-1, 1):
            gable.slab("basalt", sorted((side * (depth - 0.75), side * (depth + 0.05))), (0.45, top - 0.05), 0.05)
    house.build()
    for x in (-5.4, 1.3, 5.6):
        chimney(structure, x, 0, ridge - 0.5, ridge + 0.75, (0.42, 0.3), "basalt", 1)
    if level == 0:
        # Fence of the platform and the cooling unit of the wing.
        for start, end in (((-6.4, 5.9), (-2.8, 5.9)),):
            for height in (0.5, 1.0):
                structure.add("galvanised_steel", round_bar((*start, height), (*end, height), 0.025, 6))
            for x in (-6.4, -4.6, -2.8):
                structure.add("galvanised_steel", round_bar((x, 5.9, 0), (x, 5.9, 1.0), 0.025, 6))
        structure.add("painted_steel_white", box((8.0, 8.85), (4.1, 4.42), (2.0, 2.65)))
    return structure


def coursan_station(level):
    """Two-tone building: yellow foot, pale top, olive frames, one low wing towards Narbonne's opposite end."""
    structure = Structure("coursan_station", level)
    half, depth, eave, ridge, split = 7.15, 5.05, 7.5, 9.3, 3.15
    slope = (ridge - eave) / (depth + 0.45)
    top = eave + 0.45 * slope - 0.14
    wing_far, wing_deep, wing_eave, wing_ridge = half + 3.35, 4.25, 4.35, 5.7
    wing_top = wing_eave + 0.4 * (wing_ridge - wing_eave) / (wing_deep + 0.4) - 0.14
    house = House(structure, "render_coursan", (-half, half), (-depth, depth), top, ridge - 0.17, GROUND, "frame_olive")
    wing = House(structure, "render_coursan", (-wing_far, -half), (-wing_deep, wing_deep), wing_top, wing_ridge - 0.17, GROUND, "frame_olive")
    gable_roof(structure, (-half - 0.35, half + 0.35), (-depth - 0.45, depth + 0.45), (eave, eave), ridge, 0)
    gable_roof(structure, (-wing_far - 0.3, -half), (-wing_deep - 0.4, wing_deep + 0.4), (wing_eave, wing_eave), wing_ridge, 0)
    for side in (-1, 1):
        wall = house.front if side > 0 else house.back
        wall.band("render_coursan_low", (-half - 0.02, half + 0.02), (GROUND, split), 0.02)
        wall.band("frame_olive", (-half - 0.04, half + 0.04), (GROUND, 0.3), 0.045)
        for x in (-4.55, 0.0, 4.55):
            wall.square_opening(x, 0.68, 0.05, 3.0, "joinery_pale_blue", 0.26, 0.07, 0, 0.08, 0.1)
            wall.square_opening(x, 0.55, 4.55, 6.35, "glass" if x == -4.55 and side > 0 else "joinery_white", 0.24, 0.07, 0.14, 0.08, 0.1)
        wall.cornice("render_coursan", (-half - 0.1, half + 0.1), top - 0.42, 0.28, 0.42)
        if level == 0:
            # Flat bands that draw panels on the upper storey.
            for low, high in ((split + 0.12, split + 0.24), (top - 0.66, top - 0.54)):
                wall.slab("render_coursan", (-half, half), (low, high), 0.025, plain=True)
            for x in (-6.75, -2.3, 2.3, 6.75):
                wall.slab("render_coursan", (x - 0.06, x + 0.06), (split + 0.24, top - 0.66), 0.025, plain=True)
        gutter(structure, (-half - 0.35, half + 0.35), side * (depth + 0.45), eave, side)
        downpipe(structure, -half + 0.25, side * depth, eave, side)
        low_wall = wing.front if side > 0 else wing.back
        low_wall.band("render_coursan_low", (-wing_far - 0.02, -half), (GROUND, split), 0.02)
        low_wall.square_opening(-half - 1.75, 0.85, 0.05, 2.95, "joinery_pale_blue", 0.26, 0.07, 0, 0.08, 0.1)
        if side > 0:
            sign_board(wall, "COURSAN", 0, 3.62, 1.7)
            sign_board(wall, "COURSAN", 2.3, 2.95, 1.0, 0.28)
            wall.clock(-1.75, 3.05, 0.34)
            wall.slab("sign_face_dark", (-6.35, -5.65), (0.95, 1.95), 0.07)
            for x, height in ((-2.3, 1.0), (1.9, 1.2)):
                wall.slab("painted_steel_white", (x - 0.28, x + 0.28), (height, height + 0.75), 0.03)
    end_wall = house.right
    end_wall.band("render_coursan_low", (-depth - 0.02, depth + 0.02), (GROUND, split), 0.02)
    end_wall.square_opening(0, 0.5, 4.55, 6.1, "joinery_white", 0.24, 0.07, 0.14, 0.08, 0.1)
    wing.left.band("render_coursan_low", (-wing_deep - 0.02, wing_deep + 0.02), (GROUND, split), 0.02)
    house.build()
    wing.build()
    for x in (-5.6, 0.5, 6.2):
        chimney(structure, x, 0, ridge - 0.5, ridge + 0.7, (0.45, 0.28), "render_coursan", 1)
    return structure


def nissan_station(level):
    """Closed building of grey ashlar, brick-red frames, green bargeboards. The name is on the gable."""
    structure = Structure("nissan_station", level)
    half, depth, eave, ridge = 7.1, 4.75, 7.35, 9.3
    slope = (ridge - eave) / (depth + 0.55)
    top = eave + 0.55 * slope - 0.14
    far, deep, wing_eave, wing_ridge = half + 4.85, 4.3, 4.55, 6.0
    wing_top = wing_eave + 0.4 * (wing_ridge - wing_eave) / (deep + 0.4) - 0.14
    house = House(structure, "ashlar_grey", (-half, half), (-depth, depth), top, ridge - 0.17, GROUND, "frame_brick_red")
    annex = House(structure, "ashlar_grey", (-far, -half), (-deep, deep), wing_top, wing_ridge - 0.17, GROUND, "frame_brick_red")
    gable_roof(structure, (-half - 0.5, half + 0.55), (-depth - 0.55, depth + 0.55), (eave, eave), ridge, 0)
    gable_roof(structure, (-far - 0.4, -half), (-deep - 0.4, deep + 0.4), (wing_eave, wing_eave), wing_ridge, 0)
    for side in (-1, 1):
        wall = house.front if side > 0 else house.back
        wall.band("ashlar_grey", (-half - 0.06, half + 0.06), (GROUND, 0.55), 0.07)
        wall.slab("ashlar_grey", (-half - 0.04, half + 0.04), (4.05, 4.25), 0.06)
        for x in (-4.4, 0.0, 4.4):
            wall.square_opening(x, 0.65, 0.06, 2.95, "glass" if x else "joinery_grey", 0.24, 0.05, 0, 0.12)
            wall.square_opening(x, 0.5, 4.75, 6.4, "joinery_white", 0.2, 0.05, 0.12, 0.08)
        for end in (-1, 1):
            corner = end * (half - 0.3)
            wall.slab("ashlar_grey", (corner - 0.34, corner + 0.34), (0.55, top - 0.1), 0.05)
        wing = annex.front if side > 0 else annex.back
        wing.square_opening(-half - 2.4, 0.75, 0.06, 2.8, "joinery_pale_blue", 0.22, 0.05, 0, 0.08)
        gutter(structure, (-half - 0.5, half + 0.55), side * (depth + 0.55), eave, side)
        downpipe(structure, half - 0.9, side * depth, eave, side)
        if side > 0:
            sign_board(wall, "NISSAN", 0, 3.5, 1.3, 0.34)
            sign_board(wall, "NISSAN", -2.2, 2.7, 1.1, 0.3)
            wall.slab("sign_face_dark", (1.85, 2.6), (0.95, 1.95), 0.07)
        # Bargeboards of both gables.
        for x, near in ((-half - 0.5, 0.07), (half + 0.48, 0.07)):
            outline = [(0, ridge - 0.02), (side * (depth + 0.55), eave - 0.02), (side * (depth + 0.55), eave - 0.34), (0, ridge - 0.36)]
            structure.add("bargeboard_green", prism("x", outline, (x, x + near)), plain=True)
        if level == 0:
            for lift in (0.18, 0.5, 0.82):
                b = side * depth * lift
                height = ridge - 0.17 - abs(b) * slope
                structure.add("bargeboard_green", box((half, half + 0.5), (b - 0.06, b + 0.06), (height - 0.18, height - 0.02)))
    gable = house.right
    gable.band("ashlar_grey", (-depth - 0.06, depth + 0.06), (GROUND, 0.55), 0.07)
    gable.slab("ashlar_grey", (-depth - 0.04, depth + 0.04), (4.05, 4.25), 0.06)
    gable.square_opening(0, 0.62, 0.06, 2.75, "joinery_grey", 0.24, 0.05, 0, 0.12)
    gable.square_opening(0, 0.6, 4.75, 6.4, "joinery_white", 0.22, 0.05, 0.12, 0.08)
    gable.text("NISSAN", 0, 7.15, 0.42, "frame_brick_red", 0.01, 0.07)
    house.build()
    annex.build()
    if level < 2:
        structure.add("painted_steel_dark", prism("b", [(half, 3.2), (half + 1.0, 2.85), (half + 1.0, 2.9), (half, 3.25)], (-1.05, 1.05)), plain=True)
    chimney(structure, -3.9, 0, ridge - 0.5, ridge + 0.75, (0.5, 0.3), "brick", 1)
    chimney(structure, 2.35, 0, ridge - 0.5, ridge + 1.1, (0.75, 0.35), "brick", 2)
    if level < 2:
        # Concrete picket fence between the gable and the end of the plot.
        for x in range(8, 17, 2):
            structure.add("concrete", box((x - 0.06, x + 0.06), (depth - 0.06, depth + 0.06), (GROUND, 1.25)))
        for height in (0.35, 0.95):
            structure.add("concrete", box((half, 16), (depth - 0.03, depth + 0.03), (height - 0.04, height + 0.04)), plain=True)
        for index in range(60 if level == 0 else 0):
            x = half + 0.15 + index * 0.147
            structure.add("concrete", box((x - 0.035, x + 0.035), (depth + 0.03, depth + 0.065), (0.12, 1.15)), plain=True)
    return structure


def marseillan_plage_station(level):
    """Low white house beside the platform, its flat annex, and the hut that carries the name of the stop."""
    structure = Structure("marseillan_plage_station", level)
    half, depth, eave, ridge, foot = 11.35, 2.85, 3.75, 4.95, -2.0
    slope = (ridge - eave) / (depth + 0.3)
    top = eave + 0.3 * slope - 0.14
    house = House(structure, "render_marseillan", (-half, half), (-depth, depth), top, ridge - 0.17, foot, "render_marseillan")
    gable_roof(structure, (-half - 0.2, half + 0.2), (-depth - 0.3, depth + 0.3), (eave, eave), ridge, 0)
    # Flat annex at the end towards Sète.
    structure.add("render_marseillan", box((-half - 3.4, -half), (-1.0, 3.1), (foot, 3.55)))
    structure.add("concrete", box((-half - 3.55, -half), (-1.15, 3.25), (3.55, 3.7)))
    front, rear = house.front, house.back
    for x in (-7.6, -2.6, 2.4):
        front.square_opening(x, 0.5, 1.05, 2.45, "joinery_pale_blue", 0.12, 0.03, 0.05, 0.0)
    front.slab("sign_face_dark", (7.4, 8.15), (0.85, 2.0), 0.07)
    front.slab("painted_steel_white", (8.6, 9.5), (1.75, 2.0), 0.03)
    for x in (-8.4, -4.2, 4.2, 8.4):
        rear.square_opening(x, 0.5, 0.7, 2.2, "glass", 0.12, 0.03, 0.05, 0.0)
    rear.square_opening(0, 0.5, -0.85, 1.35, "joinery_pale_blue", 0.12, 0.03, 0, 0.0)
    if level < 2:
        front.slab("render_marseillan", (-half, half), (top - 0.2, top), 0.1)
        front.band("concrete", (-half - 0.02, half + 0.02), (foot, 0.25), 0.02)
    house.build()
    gutter(structure, (-half - 0.2, half + 0.2), depth + 0.3, eave, 1)
    downpipe(structure, half - 0.3, depth, eave, 1)
    chimney(structure, -8.2, -0.4, ridge - 0.5, ridge + 0.75, (0.35, 0.28), "render_marseillan", 1)
    chimney(structure, -3.6, -0.6, ridge - 0.6, ridge + 0.6, (0.3, 0.28), "render_marseillan", 1)
    # Hut of the platform.
    hut, deep, height = (19.4, 23.6), (-0.6, 2.6), 2.75
    cabin = House(structure, "render_marseillan", hut, deep, height, None, foot, "concrete", "joinery_grey")
    structure.add("concrete", box((hut[0] - 0.25, hut[1] + 0.25), (deep[0] - 0.2, deep[1] + 0.35), (height, height + 0.16)))
    cabin.front.square_opening(22.0, 0.45, 0.05, 1.95, "joinery_grey", 0.0)
    cabin.build()
    if level < 2:
        structure.add("sign_face_dark", box((20.45, 22.95), (deep[1] + 0.1, deep[1] + 0.16), (height + 0.18, height + 0.62)))
        for x in (20.9, 22.5):
            structure.add("galvanised_steel", beam((x, deep[1] + 0.05, height + 0.1), (x, deep[1] + 0.05, height + 0.6), 0.05, 0.05))
    if level == 0:
        sign = Wall(structure, "b", deep[1] + 0.16, 1)
        sign.text("MARSEILLAN-PLAGE", 21.7, height + 0.31, 0.16, "sign_letters", 0.0, 0.055)
    return structure


MODELS = {
    "vias_station": vias_station,
    "coursan_station": coursan_station,
    "nissan_station": nissan_station,
    "marseillan_plage_station": marseillan_plage_station,
}

if __name__ == "__main__":
    publish(MODELS)
