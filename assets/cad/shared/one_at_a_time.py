"""Limits what the programs that build vehicles do at the same time, whatever their number.

from one_at_a_time import graphics_card, much_memory, some_memory
with graphics_card(): ...
"""

import msvcrt
import time
from contextlib import contextmanager
from pathlib import Path

BUILD = Path(__file__).resolve().parents[3] / "build"


def taken_place(file, places):
    """Number of the byte of the lock file that this program now holds, or None when all are held."""
    for place in reversed(range(places)):
        try:
            file.seek(place)
            msvcrt.locking(file.fileno(), msvcrt.LK_NBLCK, 1)
            return place
        except OSError:
            continue
    return None


@contextmanager
def held(name, places):
    BUILD.mkdir(exist_ok=True)
    with (BUILD / f"{name}.lock").open("a+b") as file:
        while (place := taken_place(file, places)) is None:
            time.sleep(1)
        try:
            yield
        finally:
            file.seek(place)
            msvcrt.locking(file.fileno(), msvcrt.LK_UNLCK, 1)


def graphics_card():
    """For one run of TextureCraft, never for what comes before or after: nobody waits for the card while another one computes.
    Each takes 1 to 2 GB of graphics memory: six leave room for a game on a card of 24 GB."""
    return held("graphics_card", 6)


def much_memory():
    """For the bake of a unit at twice the size of its texture: about 9 GB."""
    return held("much_memory", 1)


def some_memory():
    """For the masks of a unit at full size: about 3 GB."""
    return held("some_memory", 2)
