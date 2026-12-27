"""Paints the wear of the cab: `<material>.painted` beside cab.glb, for every finish of cab_materials.PAINTED.

python assets/cad/z27500/cab_paint.py [DIRECTORY]

DIRECTORY holds the cab.glb of cab_build.py (`build/look/vehicles/z27500` when not given). Run it again after every
build of the cab: the textures follow the unwrapping. Needs Blender, TextureCraft, numpy, scipy and Pillow. The
TextureCraft project stays in `build/look/texturecraft/cab.tcraft`, its script in texturecraft/steps.json.
"""

import json
import os
import subprocess
import sys

from cab_build import BLENDER, HERE, PROJECT, run
from cab_materials import MATERIALS, PAINTED
from cab_wear import EVEN, write_masks

TEXTURECRAFT = "C:/Program Files/TextureCraft/texturecraft-cli.exe"
THREADS = 5
WORK = PROJECT / "build/look/texturecraft"
STEPS = HERE / "texturecraft/steps.json"
MESH_MAPS = "normal,worldNormal,ambientOcclusion,curvature,position"
# Shares of the longest side of the cab: contact shadows of about 30 cm, edges of 3 mm.
OCCLUSION_REACH, EDGE_REACH = 0.07, 0.0007

DIRT, DUST, RUBBER = "#4B463E", "#A39C90", "#262422"
# Metal and painted sheets stay clean, as the user asked: contact shadows and lightly worn edges only.
# name: strength from 0 to 1 of (clouds, dirt in the corners, dust on top, hands, shoes, worn edges, scratches)
WEAR = {
    "desk_skin": (0.05, 0.40, 0.00, 0.45, 0.00, 0.45, 0.35),
    "panel_laminate": (0.00, 0.30, 0.00, 0.00, 0.00, 0.25, 0.05),
    "dash_skin": (0.05, 0.40, 0.15, 0.20, 0.00, 0.30, 0.10),
    "cab_lining_paint": (0.05, 0.40, 0.00, 0.25, 0.35, 0.10, 0.05),
    "cab_ceiling_paint": (0.08, 0.40, 0.00, 0.00, 0.00, 0.05, 0.00),
    "cupboard_paint": (0.00, 0.40, 0.00, 0.00, 0.00, 0.25, 0.05),
    "cab_door_paint": (0.00, 0.40, 0.00, 0.00, 0.00, 0.25, 0.05),
    "cab_floor_vinyl": (0.45, 0.60, 0.20, 0.75, 0.8, 0.00, 0.35),
    "cab_floor_plate": (0.00, 0.45, 0.00, 0.00, 0.00, 0.30, 0.15),
    "pedal_steel": (0.00, 0.45, 0.00, 0.00, 0.00, 0.35, 0.15),
    "moulded_plastic": (0.00, 0.25, 0.00, 0.25, 0.00, 0.25, 0.05),
    "window_frame_paint": (0.00, 0.40, 0.00, 0.00, 0.00, 0.25, 0.05),
    "seat_side_leather": (0.30, 0.45, 0.10, 0.80, 0.0, 0.40, 0.25),
    "seat_cloth": (0.30, 0.35, 0.05, 0.45, 0.0, 0.00, 0.00),
    "armrest_dark": (0.25, 0.30, 0.05, 0.65, 0.0, 0.00, 0.00),
    "armrest_light": (0.35, 0.40, 0.00, 0.75, 0.0, 0.00, 0.00),
}  # fmt: skip


def tinted(color, factor):
    """The colour made darker or lighter, in sRGB."""
    return "#" + "".join(f"{min(255, round(int(color[k : k + 2], 16) * factor)):02X}" for k in (1, 3, 5))


def texturecraft(*arguments):
    # Any other backend can block for ever beside Vulkan.
    environment = os.environ | {"WGPU_BACKEND": "vulkan"}
    command = [TEXTURECRAFT, *map(str, arguments), "--threads", str(THREADS)]
    subprocess.run(command, cwd=PROJECT, check=True, env=environment, stdout=subprocess.DEVNULL, timeout=1200)


def texture_sets(mesh):
    """Names in the order of the materials of the file."""
    data = mesh.read_bytes()
    model = json.loads(data[20 : 20 + int.from_bytes(data[12:16], "little")])
    cab = next(node for node in model["nodes"] if node["name"] == "cab")
    return [model["materials"][primitive["material"]]["name"] for primitive in model["meshes"][cab["mesh"]]["primitives"]]


def layer(name, color, roughness, metallic, opacity, *mask):
    if not opacity:
        return []
    return [
        ("layer.add.fill", {"name": name, "color": color, "roughness": round(min(max(roughness, 0.06), 1), 3), "metallic": metallic}),
        ("mask.add.black", {}),
        *mask,
        ("layer.blend", {"channel": "all", "opacity": opacity}),
    ]


def painting(name):
    color, metallic, roughness = MATERIALS[name]
    image = lambda kind: ("mask.add.bitmap", {"image": f"{name}_{kind}.png"})
    generator = lambda kind, **settings: ("effect.add.generator", {"generator": kind, **settings})
    clouds, corners, dust, hands, shoes, edges, scratches = WEAR[name]
    is_pale = int(color[1:3], 16) > 150
    is_even = name in EVEN
    return [
        *(("resource.import", {"path": str((WORK / "masks" / f"{name}_{kind}.png").as_posix())}) for kind in ("clouds", "touched", "kicked", "scratched", "normal")),
        ("layer.add.fill", {"name": "Finish", "color": color, "roughness": roughness, "metallic": metallic}),
        ("layer.fill.set", {"channel": "normal", "image": f"{name}_normal.png", "normalFormat": "openGl"}),
        *layer("Uneven tone", tinted(color, 0.86), roughness + 0.08, metallic, clouds, image("clouds")),
        *layer("Dirt in the corners", DIRT, 0.92, 0, corners, generator("dirt", level=0.42, softness=0.35, noise=0.1 if is_even else 0.45)),
        *layer("Dust", DUST, 0.97, 0, dust, generator("direction", level=0.35, softness=0.3, noise=0.5)),
        # Grease darkens a pale finish and polishes every one.
        *layer("Hands", tinted(color, 0.74 if is_pale else 0.94 if is_even else 0.88), roughness * (0.8 if is_even else 0.55), metallic, hands, image("touched")),
        *layer("Shoes and bags", RUBBER, 0.7, 0, shoes, image("kicked")),
        *layer("Worn edges", tinted(color, 1.0 if is_pale else 1.15 if is_even else 1.3), roughness * 0.65, metallic, edges, generator("edgeWear", level=0.45, softness=0.2, noise=0.15 if is_even else 0.6)),
        *layer("Scratches", tinted(color, 0.8 if is_pale else 1.35), roughness * 0.8, metallic, scratches, image("scratched")),
    ]  # fmt: skip


def write_steps(names, project):
    steps = []
    for index, name in enumerate(names):
        if name in PAINTED:
            steps += [("textureSet.select", {"ts": index}), *painting(name)]
    script = {"open": project, "steps": [{"id": command, "params": settings} for command, settings in steps], "save": project}
    STEPS.parent.mkdir(exist_ok=True)
    STEPS.write_text(json.dumps(script, indent=1).replace(PROJECT.as_posix() + "/", "") + "\n", encoding="utf-8", newline="\n")


def main():
    directory = PROJECT / sys.argv[1] if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/z27500"
    WORK.mkdir(parents=True, exist_ok=True)
    mesh, project, setup = WORK / "cab_paint.glb", "build/look/texturecraft/cab.tcraft", WORK / "setup.json"
    run(BLENDER, "--background", "--factory-startup", "--python", HERE / "cab_paint_mesh.py", "--", directory / "cab.glb", mesh, *PAINTED)
    write_masks(mesh, PAINTED, WORK / "masks")
    (PROJECT / project).unlink(missing_ok=True)
    texturecraft("new", mesh, project, "--resolution", 2048)
    names = texture_sets(mesh)
    sides = [("textureSet.resolution", {"ts": index, "resolution": PAINTED.get(name, 128)}) for index, name in enumerate(names)]
    settings = {"ts": "all", "antialiasing": 4, "ao": {"rays": 128, "maxDistance": OCCLUSION_REACH}, "patch": {"maps": {"curvature": {"parameters": {"mesh": {"sampling_radius": EDGE_REACH}}}}}}
    bakes = [("bake.settings", {"ts": index, "resolution": PAINTED.get(name, 128)}) for index, name in enumerate(names)]
    script = {"open": project, "steps": [{"id": command, "params": values} for command, values in (*sides, ("bake.settings", settings), *bakes)], "save": project}
    setup.write_text(json.dumps(script), encoding="utf-8")
    texturecraft("batch", setup, "--in-place")
    texturecraft("bake", project, "--maps", MESH_MAPS, "--in-place")
    write_steps(names, project)
    texturecraft("batch", STEPS, "--in-place")
    texturecraft("export", project, WORK / "textures", "--preset", "glTF PBR Metal Roughness", "--padding", "infinite")
    for name in PAINTED:
        color, normal, others = (WORK / "textures" / f"mesh_{name}_{kind}.png" for kind in ("BaseColor", "Normal", "OcclusionRoughnessMetallic"))
        run(sys.executable, PROJECT / "assets/materials/pack_painted.py", "--color", color, "--normal", normal, "--orm", others, "--output", directory / f"{name}.painted")


if __name__ == "__main__":
    main()
