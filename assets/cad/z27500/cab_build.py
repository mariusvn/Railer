"""Builds the cab in one go: image, cab.ron, geometry, final model and rows of the surfaces.

python assets/cad/z27500/cab_build.py [DIRECTORY [EARLIER_CAB.glb]]

Writes in `build/look/vehicles/z27500/` when no directory is given. Needs Pillow, Blender and the `cad` command.
With the cab.glb of the painted textures in use, the new one keeps their unwrapping: no need to paint again as long as
the faces of the painted finishes did not change.

The rows for content/surfaces.ron go to `build/look/surfaces_cabin.ron`.
"""

import shutil
import subprocess
import sys
from pathlib import Path

from cab_materials import BEVEL, BEVELS, EMISSIVE, PAINTED, surface_rows
from cab_parts import PARTS
from cab_unwrap import keep_unwrapping

PROJECT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
BLENDER = Path("C:/Program Files/Blender Foundation/Blender 5.3/blender.exe")
MAX_TRIANGLES = 400_000


def run(*command):
    subprocess.run([str(part) for part in command], cwd=PROJECT, check=True)


def main():
    output = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/z27500"
    output.mkdir(parents=True, exist_ok=True)
    (PROJECT / "build/cad").mkdir(parents=True, exist_ok=True)
    nodes = [part.node for part in PARTS]
    run(sys.executable, HERE / "cab_dials.py", output / "cab_dials.png")
    run(sys.executable, HERE / "cab_parts.py", output / "cab.ron")
    run(shutil.which("cad.cmd") or "cad", "run", HERE / "cab.py")
    run(
        BLENDER, "--background", "--factory-startup", "--python", PROJECT / "assets/blender/optimize.py", "--",
        "--input", PROJECT / "build/cad/z27500_cab.glb", "--output", output / "cab.glb", "--max-triangles", MAX_TRIANGLES,
        "--texture", "cab_dials=cab_dials.png", "--unwrap", HERE / "cab_dials.py", "--emissive", *(f"{name}={light}" if light else name for name, light in EMISSIVE.items()),
        "--detail-levels", 1, "--keep-detail", *nodes,
        "--bevel", BEVEL, "--bevel-width", *(f"{name}={width}" for name, width in BEVELS.items()),
        "--paint", *(f"{name}={pixels}" for name, pixels in PAINTED.items()),
        "--expect", "cab", *nodes,
    )  # fmt: skip
    if len(sys.argv) > 2:
        keep_unwrapping(output / "cab.glb", Path(sys.argv[2]), PAINTED)
    rows = PROJECT / "build/look/surfaces_cabin.ron"
    rows.parent.mkdir(parents=True, exist_ok=True)
    rows.write_text(surface_rows(), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
