"""Bent round bars for structure_document.py: the kernel refuses the slightly twisted faces that a bend gives to `pipe`."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sete_station"))
from structure_shapes import Solid, pipe as smooth_pipe  # noqa: E402


def pipe(points, radius, sides=8):
    solid = smooth_pipe(points, radius, sides)
    triangles = [[[loop[0], loop[index], loop[index + 1]]] for (loop,) in solid.faces for index in range(1, len(loop) - 1)]
    return Solid(triangles, solid.crease)
