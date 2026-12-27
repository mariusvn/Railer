"""Builds the plants in content-packs/plants.

blender --background --factory-startup --python assets/plants/build_plants.py -- [--species NAME ...] [--preview FOLDER]

Without `--species`, everything is built. The result is always the same.
"""

import argparse
import json
import sys
import traceback
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

from glb_writer import write_glb
from impostors import render_impostors
from leaf_textures import build_texture, cell_corners
from preview import render_preview
from species import SPECIES

OUTPUT = Path(__file__).resolve().parents[2] / "content-packs" / "plants"
LEAVES = "leaves.png"


def parse_arguments():
    parser = argparse.ArgumentParser(prog="build_plants.py")
    parser.add_argument("--species", nargs="+", choices=[name for name, *_ in SPECIES])
    parser.add_argument("--preview", type=Path, help="also renders each species there, in the sun")
    arguments = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    return parser.parse_args(arguments)


def build(index, name, build_variant, variant_count, impostor_side, texture):
    directory = OUTPUT / name
    corners = cell_corners(*texture["cells"])
    build_texture(directory / LEAVES, texture, np.random.default_rng([index, 0]))
    meshes, variants = {}, []
    for variant in range(variant_count):
        detailed, light = build_variant(variant, corners, np.random.default_rng([index, variant + 1]))
        meshes |= {f"variant_{variant + 1}_LOD0": detailed, f"variant_{variant + 1}_LOD1": light}
        size = render_impostors(directory, variant + 1, detailed, directory / LEAVES, impostor_side)
        variants.append(size)
        print(f"{name} {variant + 1}: {len(detailed.triangles)} and {len(light.triangles)} triangles, {size}", flush=True)
    write_glb(directory / "model.glb", meshes, LEAVES)
    (directory / "impostors.json").write_text(json.dumps({"variants": variants}, indent=2) + "\n")
    return meshes


def main():
    arguments = parse_arguments()
    for index, species in enumerate(SPECIES):
        if arguments.species and species[0] not in arguments.species:
            continue
        meshes = build(index, *species)
        if arguments.preview:
            texture_path = OUTPUT / species[0] / LEAVES
            render_preview(arguments.preview / f"{species[0]}.png", meshes, texture_path, False)
            render_preview(arguments.preview / f"{species[0]}_normals.png", meshes, texture_path, True)


try:
    main()
except Exception:
    # Blender would report a success.
    traceback.print_exc()
    sys.exit(1)
