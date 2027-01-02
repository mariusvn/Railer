"""Cuts the test route `test_yard` out of `avignon_narbonne`: the depot of Nîmes with its many switches,
the station, and enough main line for trains to pass. Run it again when the depot changes.

    python tools/cut_test_yard.py
"""
import re
from pathlib import Path

ROUTES = Path(__file__).resolve().parent.parent / "content" / "routes"
SOURCE = ROUTES / "avignon_narbonne"
TARGET = ROUTES / "test_yard"
FIRST_SEGMENT = 489  # in the depot
# Where the main lines are cut, past Saint-Césaire and east of the depot.
LEFT_OUT = {215, 249, 268, 229, 236, 277}
SECTIONS = ["segments", "nodes", "speed_limits", "platforms", "structures", "signals", "signs"]
TRACK_SOURCES = ["SNCF Réseau", "OpenStreetMap, tracks", "LiDAR HD MNT"]
# So that trains have somewhere to come from: not real.
EAST_HALT = [(227, 2050, 2250), (238, 550, 750)]


def read_sections(text):
    """The entries of each list, as they are written in the file."""
    sections = {name: [] for name in re.findall(r"^    (\w+): \[\],$", text, re.M)}
    for name, body in re.findall(r"^    (\w+): \[\n(.*?)^    \],$", text, re.S | re.M):
        sections[name] = re.findall(r"^        \(\n.*?^        \),\n", body, re.S | re.M)
    assert sorted(sections) == sorted(SECTIONS), list(sections)
    return sections


def own_id(entry):
    return int(re.search(r"\bid: (\d+)", entry)[1])


def segment_of(entry):
    return int(re.search(r"\bsegment: (\d+)", entry)[1])


def read_source():
    """Joins the squares of the source, as the game does. A node may be in several of them."""
    whole = {name: [] for name in SECTIONS}
    for path in sorted(SOURCE.glob("squares/*/track.ron")):
        for name, entries in read_sections(path.read_text(encoding="utf-8")).items():
            whole[name] += entries
    whole["nodes"] = list(dict.fromkeys(whole["nodes"]))
    for name, entries in whole.items():
        entries.sort(key=segment_of if name in ("speed_limits", "structures") else own_id)
    return whole


def ends_of(node):
    return [(end, int(number)) for end, number in re.findall(r"(Start|End)\((\d+)\)", node)]


def cut_nodes(nodes, kept):
    """A switch that lost a branch is a joint, and a lonely end stops the track."""
    next_id = max(int(re.search(r"id: (\d+)", node)[1]) for node in nodes) + 1
    result = []
    for node in nodes:
        ends = [end for end in ends_of(node) if end[1] in kept]
        if not ends:
            continue
        if len(ends) == len(ends_of(node)):
            result.append(node)
            continue
        has_stem = "Switch" in node and ends_of(node)[0] in ends
        names = [f"{end}({number})" for end, number in ends]
        number = int(re.search(r"id: (\d+)", node)[1])
        kinds = [f"Joint({', '.join(names)})"] if has_stem and len(names) == 2 else [f"TrackEnd({name})" for name in names]
        for kind in kinds:
            result.append(f"        (\n            id: {number},\n            kind: {kind},\n        ),\n")
            number, next_id = next_id, next_id + 1
    return result


def write_route_file():
    text = (SOURCE / "route.ron").read_text(encoding="utf-8")
    credits = re.findall(r"^        \(\n.*?^        \),\n", text, re.S | re.M)
    credits = [credit for credit in credits if any(name in credit for name in TRACK_SOURCES)]
    text = text[: text.index("    sources: [")] + "    sources: [\n" + "".join(credits) + "    ],\n)\n"
    text = re.sub(r'name: "[^"]*"', 'name: "Test yard"', text, count=1)
    text = re.sub(r"^    square_side: .*\n", "", text, flags=re.M)
    (TARGET / "route.ron").write_text(text, encoding="utf-8", newline="\n")


def main():
    sections = read_source()
    kept, waiting = set(), [FIRST_SEGMENT]
    while waiting:
        segment = waiting.pop()
        if segment in kept or segment in LEFT_OUT:
            continue
        kept.add(segment)
        for node in sections["nodes"]:
            numbers = {number for _, number in ends_of(node)}
            if segment in numbers:
                waiting += numbers

    segments = [entry for entry in sections["segments"] if own_id(entry) in kept]
    first = next(entry for entry in segments if own_id(entry) == FIRST_SEGMENT)
    # The ground of a route without terrain is flat, at 0.
    base = float(re.search(r"\bheight: ([-\d.e]+)", first)[1])
    segments = [
        re.sub(r"\bheight: ([-\d.e]+)", lambda found: f"height: {float(found[1]) - base:.9f}", entry, count=1)
        for entry in segments
    ]
    result = {"segments": segments, "nodes": cut_nodes(sections["nodes"], kept), "structures": []}
    for name in ("speed_limits", "platforms", "signals", "signs"):
        result[name] = [entry for entry in sections[name] if segment_of(entry) in kept]
    platform_id = max(map(own_id, sections["platforms"])) + 1
    for index, (segment, start, end) in enumerate(EAST_HALT):
        result["platforms"].append(
            f'        (\n            id: {platform_id + index},\n            station: "East halt",\n'
            f'            track: "{index + 1}",\n            segment: {segment},\n            start_distance: {start},\n'
            f"            end_distance: {end},\n            side: Right,\n            height: 0.55,\n        ),\n"
        )

    TARGET.mkdir(exist_ok=True)
    text = "// Made by tools/cut_test_yard.py: change the script or the source route, not this file.\n(\n    version: 1,\n"
    for name in SECTIONS:
        text += f"    {name}: [\n{''.join(result[name])}    ],\n"
    (TARGET / "track.ron").write_text(text + ")\n", encoding="utf-8", newline="\n")
    write_route_file()
    switch_count = sum("Switch" in node for node in result["nodes"])
    end_count = sum("TrackEnd" in node for node in result["nodes"])
    print(f"{len(segments)} segments, {switch_count} switches, {end_count} track ends, "
          f"{len(result['signals'])} signals, {len(result['platforms'])} platforms")


if __name__ == "__main__":
    main()
