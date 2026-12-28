"""Builds the structures of a script as text-to-cad models, and gives their faces to Blender.

`publish(MODELS)`, at the end of a script run by `cad run`, makes one document for each model and level of detail,
checks that every solid is closed and full, and writes the faces of the kernel solids in `build/cad/<model>.faces.json`.
Faces keep their outline and their holes: a GLB from the kernel only has loose triangles, which Blender can neither
smooth nor weigh. `MODELS` is what optimize_building.py reads back, with `--script` on this file.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import APPEARANCES, Solid, Structure, area_vector  # noqa: E402

LEVELS = 3
FOLDER = Path(__file__).resolve().parents[3] / "build" / "cad"
FLATNESS = 1e-4


def flat_faces(faces):
    """The same faces, those whose corners are out of one plane cut in triangles."""
    for face in faces:
        outline, normal = face[0], area_vector(face[0])
        size = sum(value * value for value in normal) ** 0.5
        offsets = [abs(sum((a - b) * c for a, b, c in zip(point, outline[0], normal))) for point in outline]
        if len(face) == 1 and size and max(offsets) > FLATNESS * size:
            yield from ([[outline[0], outline[index], outline[index + 1]]] for index in range(1, len(outline) - 1))
        else:
            yield face


def kernel_solid(solid):
    """x, b, h become x, -b, h: the kernel is right-handed, and a loop turns the other way."""
    import build123d as bd
    from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon, BRepBuilderAPI_MakeSolid, BRepBuilderAPI_Sewing
    from OCP.gp import gp_Pnt

    def wire(loop):
        polygon = BRepBuilderAPI_MakePolygon()
        for x, b, h in reversed(loop):
            polygon.Add(gp_Pnt(x, -b, h))
        polygon.Close()
        return polygon.Wire()

    sewing = BRepBuilderAPI_Sewing(1e-5)
    for outline, *holes in flat_faces(solid.faces):
        face = BRepBuilderAPI_MakeFace(wire(outline), True)
        for hole in holes:
            face.Add(wire(hole))
        sewing.Add(face.Face())
    sewing.Perform()
    return bd.Solid(BRepBuilderAPI_MakeSolid(bd.Shape.cast(sewing.SewedShape()).wrapped).Solid())


def faces_of(solid):
    """Outline and holes of each face of a kernel solid, back in x, b, h."""
    from OCP.BRep import BRep_Tool
    from OCP.BRepTools import BRepTools_WireExplorer

    faces = []
    for face in solid.faces():
        loops = []
        for wire in (face.outer_wire(), *face.inner_wires()):
            explorer, loop = BRepTools_WireExplorer(wire.wrapped), []
            while explorer.More():
                point = BRep_Tool.Pnt_s(explorer.CurrentVertex())
                loop.append((round(point.X(), 6), round(-point.Y(), 6), round(point.Z(), 6)))
                explorer.Next()
            loops.append(loop)
        normal = face.normal_at()
        outwards = (normal.X, -normal.Y, normal.Z)
        for index, loop in enumerate(loops):
            along = sum(a * b for a, b in zip(area_vector(loop), outwards)) > 0
            if along != (index == 0):
                loop.reverse()
        faces.append(loops)
    return faces


def build_level(name, make, level):
    import build123d as bd
    from cad import model

    structure = make(level)
    assert not structure.children, f"{name}: moving parts are not handled here"
    groups, records = [], []
    for material, solids in structure.solids.items():
        built = []
        for solid in solids:
            shape = kernel_solid(solid)
            if not shape.is_valid or shape.volume <= 0:
                raise ValueError(f"{name}, level {level}, {material}: open or empty solid near {next(iter(solid.points()))}")
            built.append(shape)
            records.append([material, solid.crease, faces_of(shape)])
        group = bd.Compound(built)
        group.label, group.color = material, APPEARANCES[material][0]
        groups.append(group)
    whole = bd.Compound(children=groups, label=name)
    handle = model(whole, name=name if level == 0 else f"{name}_lod{level}")
    size = whole.bounding_box().size
    print(f"{name} level {level}: {len(records)} solids, {size.X:.2f} x {size.Y:.2f} x {size.Z:.2f} m, id {handle.id}", flush=True)
    return {"origin": structure.origin, "solids": records}


def publish(models):
    """All the models, or those named on the command line."""
    FOLDER.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[1:] or models:
        levels = [build_level(name, models[name], level) for level in range(LEVELS)]
        used = {material for level in levels for material, _, _ in level["solids"]}
        text = json.dumps({"appearances": {material: APPEARANCES[material] for material in sorted(used)}, "levels": levels})
        (FOLDER / f"{name}.faces.json").write_text(text)


class BuiltModels(dict):
    """The models in build/cad, read when they are asked for."""

    def __missing__(self, name):
        document = json.loads((FOLDER / f"{name}.faces.json").read_text())
        APPEARANCES.update({material: tuple(look) for material, look in document["appearances"].items()})

        def make(level):
            source, structure = document["levels"][level], Structure(name, level)
            structure.origin = tuple(source["origin"])
            for material, crease, faces in source["solids"]:
                structure.solids.setdefault(material, []).append(Solid(faces, crease))
            return structure

        return make


MODELS = BuiltModels()
