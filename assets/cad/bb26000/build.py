"""Builds the outside of the BB 26000: raw models, optimisation, assembly.

python assets/cad/bb26000/build.py [DIRECTORY]

Without a directory, writes in `build/look/vehicles/bb26000/`. painting.py then makes the painted textures: run it
again whenever a painted shape changes, since they follow the unwrapping.
"""

import shutil
import subprocess
import sys
from pathlib import Path

PROJECT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
BLENDER = Path("C:/Program Files/Blender Foundation/Blender 5.3/blender.exe")
WORK = PROJECT / "build/bb26000"
MAX_TRIANGLES = 90_000
ARMS = ("lower_arm", "upper_arm", "head")
NODES = (
    "body", "body_details", "cab_front", "roof", "wiper_front_left", "wiper_front_right", "bogie_1", "wheelset_1",
    *(f"{name}_{part}" for name in ("pantograph", "front_pantograph") for part in ARMS),
)  # fmt: skip


def run(*command):
    subprocess.run([str(part) for part in command], cwd=PROJECT, check=True)


def blender(script, *arguments):
    run(BLENDER, "--background", "--factory-startup", "--python", script, "--", *arguments)


def main():
    output = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PROJECT / "build/look/vehicles/bb26000"
    output.mkdir(parents=True, exist_ok=True)
    WORK.mkdir(parents=True, exist_ok=True)
    cad = shutil.which("cad.cmd") or shutil.which("cad") or Path.home() / ".local/bin/cad.cmd"
    run(cad, "run", HERE / "bb26000.py")
    run(cad, "run", HERE / "bb26000.py", "--sculpted")
    optimized = WORK / "optimized.glb"
    blender(PROJECT / "assets/blender/optimize.py", "--input", PROJECT / "build/cad/bb26000.glb", "--output", optimized, "--max-triangles", MAX_TRIANGLES, "--expect", *NODES)
    blender(HERE / "assemble.py", optimized, output / "model.glb", WORK / "finishes.glb")


if __name__ == "__main__":
    main()
