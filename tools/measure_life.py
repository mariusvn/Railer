"""What the passengers and the cars cost on the graphics card, where the game stands now.

    python tools/measure_life.py

The game must run with its control API: `cargo run --release -p railer -- --control`. Go where there are many
people, such as a busy platform seen from the cab, keep the window in sight, then start this. It pauses the
game, compares the image with nobody and with everybody, and puts all back.
"""

import argparse
import json
import statistics
import time
import urllib.request


def call(port, path, body=None):
    data = None if body is None else json.dumps(body).encode()
    with urllib.request.urlopen(urllib.request.Request(f"http://localhost:{port}{path}", data=data), timeout=120) as reply:
        return json.loads(reply.read())


def measure(port, density, samples):
    """Median milliseconds of each pass, then of the whole frame."""
    call(port, "/people/density", {"density": density})
    call(port, "/cars/density", {"density": density})
    time.sleep(1.5)
    times = {}
    for _ in range(samples):
        state = call(port, "/state")
        for one in state["rendering"]["passes"]:
            times.setdefault(one["name"], []).append(one["gpu_time_ms"] or 0.0)
        times.setdefault("whole frame, processor included", []).append(state["frame_time_ms"])
        time.sleep(0.05)
    return {name: statistics.median(values) for name, values in times.items()}


def main():
    parser = argparse.ArgumentParser(description="What the passengers and the cars cost on the graphics card.")
    parser.add_argument("--port", type=int, default=4777)
    parser.add_argument("--samples", type=int, default=60)
    arguments = parser.parse_args()
    port = arguments.port
    densities = {path: call(port, path)["density"] for path in ("/people", "/cars")}
    was_paused = call(port, "/state")["simulation"]["paused"]
    call(port, "/time", {"paused": True})
    try:
        empty = measure(port, 0, arguments.samples)
        full = measure(port, 1, arguments.samples)
        people, cars = call(port, "/people"), call(port, "/cars")
    finally:
        for path, density in densities.items():
            call(port, f"{path}/density", {"density": density})
        call(port, "/time", {"paused": was_paused})
    waiting = sum(one["waiting"] + one["queueing"] + one["leaving"] for one in people["platforms"])
    seated = sum(one["seated"] + one["boarding"] + one["alighting"] for one in people["trains"])
    print(f"{waiting} persons on the platforms, {seated} in the trains, {cars['count']} cars and {cars['parked']} parked")
    print(f"{'milliseconds':34}{'nobody':>9}{'everybody':>11}{'cost':>8}")
    for name in full:
        print(f"{name:34}{empty.get(name, 0.0):9.2f}{full[name]:11.2f}{full[name] - empty.get(name, 0.0):+8.2f}")
    passes = [name for name in full if not name.startswith("whole")]
    cost = sum(full[name] - empty.get(name, 0.0) for name in passes)
    print(f"all the passes of the graphics card: {cost:+.2f} ms, for a target of 0.50")


if __name__ == "__main__":
    main()
