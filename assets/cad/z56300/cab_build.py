"""Builds the cab in one go: printed faces, cab.ron, geometry, final model.

python assets/cad/z56300/cab_build.py [DIRECTORY]

Writes in `build/look/vehicles/z56300/` when no directory is given. cab_painting.py comes next: its textures follow the
unwrapping of the model.
"""

import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROJECT = HERE.parents[2]
sys.path[:0] = [str(PROJECT / "assets/cad/freight_wagons"), str(PROJECT)]

from assets.cad.z27500.cab_materials import EMISSIVE  # noqa: E402
from build import blender, run  # noqa: E402
from cab_materials import BEVEL, BEVELS, PAINTED  # noqa: E402
from cab_parts import PARTS  # noqa: E402

MAX_TRIANGLES = 130_000


def main():
    output = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/z56300"
    output.mkdir(parents=True, exist_ok=True)
    nodes = [part.node for part in PARTS]
    run(sys.executable, HERE / "cab_prints.py", output / "cab_prints.png")
    print(run(sys.executable, HERE / "cab_parts.py", output / "cab.ron"))
    run(shutil.which("cad") or Path.home() / ".local/bin/cad.exe", "run", HERE / "cab.py")
    report = blender(
        PROJECT / "assets/blender/optimize.py",
        "--input", PROJECT / "build/cad/z56300_cab.glb", "--output", output / "cab.glb", "--max-triangles", MAX_TRIANGLES,
        "--texture", "cab_prints=cab_prints.png", "--unwrap", HERE / "cab_prints.py", "--emissive", *(f"{name}={light}" if light else name for name, light in EMISSIVE.items()),
        "--detail-levels", 1, "--keep-detail", *nodes,
        "--bevel", BEVEL, "--bevel-width", *(f"{name}={width}" for name, width in BEVELS.items()),
        "--paint", *(f"{name}={pixels}" for name, pixels in PAINTED.items()),
        "--expect", "cab", *nodes,
    )  # fmt: skip
    print(*(line for line in report.splitlines() if "cab " in line or "total" in line), sep="\n")


if __name__ == "__main__":
    main()
