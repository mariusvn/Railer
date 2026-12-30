"""Builds the cab in one go: printed faces, cab.ron, geometry, final model.

python assets/cad/bb26000/cab_build.py [DIRECTORY]

Writes in `build/look/vehicles/bb26000/` when no directory is given. cab_painting.py comes next: its textures follow the
unwrapping of the model.
"""

import shutil
import sys
from pathlib import Path

from build import HERE, PROJECT, blender, run
from cab_materials import BEVEL, BEVELS, EMISSIVE, PAINTED
from cab_parts import PARTS

MAX_TRIANGLES = 130_000


def main():
    output = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/bb26000"
    output.mkdir(parents=True, exist_ok=True)
    nodes = [part.node for part in PARTS]
    run(sys.executable, HERE / "cab_prints.py", output / "cab_prints.png")
    run(sys.executable, HERE / "cab_parts.py", output / "cab.ron")
    run(shutil.which("cad.cmd") or shutil.which("cad") or Path.home() / ".local/bin/cad.cmd", "run", HERE / "cab.py")
    blender(
        PROJECT / "assets/blender/optimize.py",
        "--input", PROJECT / "build/cad/bb26000_cab.glb", "--output", output / "cab.glb", "--max-triangles", MAX_TRIANGLES,
        "--texture", "cab_prints=cab_prints.png", "--unwrap", HERE / "cab_prints.py", "--emissive", *(f"{name}={light}" if light else name for name, light in EMISSIVE.items()),
        "--detail-levels", 1, "--keep-detail", *nodes,
        "--bevel", BEVEL, "--bevel-width", *(f"{name}={width}" for name, width in BEVELS.items()),
        "--paint", *(f"{name}={pixels}" for name, pixels in PAINTED.items()),
        "--expect", "cab", *nodes,
    )  # fmt: skip


if __name__ == "__main__":
    main()
