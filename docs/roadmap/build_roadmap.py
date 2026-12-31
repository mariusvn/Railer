"""Schedules the tasks of career.json, then draws career_gantt.svg and fills the tables of ../ROADMAP.md.

    python docs/roadmap/build_roadmap.py

`after` holds numbers of the same step, or `H2.3` for another one. Steps do not wait for one another: a
task starts as soon as nothing holds it. When two tasks change the same place of `where`, the one of the earlier step
goes first. The orchestrator does the tasks `by` claude, then `finish`, once everything is written. Set `done` on a
task, or on a whole step, when it is: only what is left is scheduled.
"""
import json
import re
from html import escape
from pathlib import Path

FOLDER = Path(__file__).resolve().parent
ROADMAP = FOLDER.parent / "ROADMAP.md"
FINISH = ("", "finish")
data = json.loads((FOLDER / "career.json").read_text(encoding="utf-8"))
steps = [step for step in data["steps"] if not step.get("done")]


def share_a_place(first, second):
    """A folder holds its files."""
    return any(a == b or (a.endswith("/") and b.startswith(a)) or (b.endswith("/") and a.startswith(b))
               for a in first for b in second)


def tasks_left():
    """By (step, number), with `before`: the keys of all that has to be over first."""
    left = {(step["id"], number): dict(task) for step in steps
            for number, task in enumerate(step["tasks"], 1) if not task.get("done")}
    for (step_id, _), task in left.items():
        before = [tuple(after.split(".")) if isinstance(after, str) else (step_id, after) for after in task["after"]]
        before = [(step, int(number)) for step, number in before]
        earlier = [step["id"] for step in steps]
        earlier = earlier[:earlier.index(step_id)]
        before += [key for key, other in left.items() if key[0] in earlier and share_a_place(task["where"], other["where"])]
        task["before"] = [key for key in dict.fromkeys(before) if key in left]
    left[FINISH] = {**data["finish"], "by": "claude", "where": [], "before": list(left)}
    return left


def schedule(agent_count):
    """Rows of (key, task, lane, start, end), in minutes. Lane 0 is the orchestrator."""
    left, ends, rows = tasks_left(), {}, []
    lanes = [0] * (agent_count + 1)

    def tail(key):
        return left[key]["minutes"] + max((tail(other) for other, task in left.items() if key in task["before"]), default=0)

    tails = {key: tail(key) for key in left}
    while len(ends) < len(left):
        choices = []
        for key, task in left.items():
            if key in ends or any(before not in ends for before in task["before"]):
                continue
            ready = max([ends[before] for before in task["before"]]
                        + [end for _, other, _, _, end in rows if share_a_place(task["where"], other["where"])], default=0)
            lane = 0 if task.get("by") == "claude" else min(range(1, len(lanes)), key=lambda n: (max(lanes[n], ready), -lanes[n]))
            choices.append((max(ready, lanes[lane]), -tails[key], key, lane))
        assert choices, "tasks that wait for one another"
        start, _, key, lane = min(choices, key=lambda choice: choice[:2])
        ends[key] = lanes[lane] = start + left[key]["minutes"]
        rows.append((key, left[key], lane, start, ends[key]))
    return rows, max(ends.values())


def duration(minutes):
    return f"{minutes // 60}h{minutes % 60:02d}" if minutes >= 60 else f"{minutes} min"


def code(key):
    return data["finish"]["name"] if key == FINISH else f"{key[0]}.{key[1]}"


def draw(rows, total):
    ink, muted, grid, user_colour = "#191919", "#666666", "#e4e4e4", "#d9480f"
    colours = dict(zip((step["id"] for step in data["steps"]), ("#1f6fc9", "#17805a", "#7a45c2", "#a35c00", "#a3265f")))
    left, right, row, lane_height = 312, 1376, 19, 30
    x = lambda minutes: left + (right - left) * minutes / total
    lanes_top = 104
    names_top = lanes_top + lane_height * (data["agents"] + 3) + 44
    height = names_top + sum(row * (1 + sum(key[0] == step["id"] for key, *_ in rows)) + 8 for step in steps) + row + 16

    def bar(key, start, end, y, thickness, title):
        width = max(3, x(end) - x(start) - 1.5)
        return (f'<rect x="{x(start) + 0.75:.1f}" y="{y}" width="{width:.1f}" height="{thickness}" rx="3" fill="{colours.get(key[0], ink)}">'
                f"<title>{escape(title)}: {duration(end - start)}</title></rect>")

    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1400 {height}" font-family="Segoe UI, Helvetica, Arial, sans-serif" font-size="12">',
        f'<title>{escape(data["title"])}</title><rect width="1400" height="{height}" fill="#ffffff"/>',
        f'<text x="16" y="28" font-size="18" font-weight="600" fill="{ink}">{escape(data["title"])}</text>',
        f'<text x="16" y="47" fill="{muted}">Working time of Claude with {data["agents"]} agents. No stop between the steps: the user drives at the end.</text>',
    ]
    place = 16
    for step in steps:
        label = f'{step["id"]}. {step["name"]}'
        out.append(f'<rect x="{place}" y="60" width="14" height="12" rx="3" fill="{colours[step["id"]]}"/><text x="{place + 20}" y="70" fill="{ink}">{escape(label)}</text>')
        place += 44 + 7 * len(label)
    out.append(f'<rect x="{place}" y="60" width="14" height="12" rx="3" fill="{ink}"/><text x="{place + 20}" y="70" fill="{ink}">One pass at the end</text>')
    for top, bottom in ((lanes_top, names_top - 44), (names_top, height - 8)):
        for minutes in range(0, total + 1, 10):
            out.append(f'<path d="M{x(minutes):.1f} {top}V{bottom}" stroke="{grid}"/>')
            out.append(f'<text x="{x(minutes):.1f}" y="{top - 6}" text-anchor="middle" font-size="11" fill="{muted}">{duration(minutes) if minutes else "0"}</text>')

    out.append(f'<text x="16" y="{lanes_top - 6}" font-weight="600" fill="{ink}">Who works at the same time</text>')
    lane_names = ["Claude: reviews and assembles"] + [f"Agent {number}" for number in range(1, data["agents"] + 1)]
    for lane, name in enumerate(lane_names):
        y = lanes_top + lane * lane_height
        out.append(f'<path d="M16 {y}H{right}" stroke="{grid}"/><text x="16" y="{y + 20}" fill="{ink}">{name}</text>')
        for key, task, own_lane, start, end in rows:
            if own_lane == lane:
                out.append(bar(key, start, end, y + 4, lane_height - 8, f'{code(key)} {task["name"]}'))
                size = 11 if x(end) - x(start) > 38 else 9
                out.append(f'<text x="{(x(start) + x(end)) / 2:.1f}" y="{y + 19}" text-anchor="middle" font-size="{size}" fill="#ffffff">{code(key)}</text>')
    y = lanes_top + len(lane_names) * lane_height
    out.append(f'<path d="M16 {y}H{right}" stroke="{grid}"/><text x="16" y="{y + 20}" fill="{ink}">User: drives at the end</text>')
    out.append(f'<path d="M{x(total):.1f} {y + 8}l7 7l-7 7l-7-7z" fill="{user_colour}"/>')
    y += lane_height
    out.append(f'<path d="M16 {y}H{right}" stroke="{grid}"/><text x="16" y="{y + 20}" fill="{ink}">Beside, on its own</text>')
    out.append(f'<rect x="{left + 1}" y="{y + 4}" width="{right - left - 2}" height="{lane_height - 8}" rx="3" fill="none" stroke="{muted}" stroke-dasharray="5 4"/>')
    out.append(f'<text x="{(left + right) / 2}" y="{y + 19}" text-anchor="middle" fill="{muted}">{escape(data["beside"])}</text>')

    out.append(f'<text x="16" y="{names_top - 6}" font-weight="600" fill="{ink}">Every task</text>')
    y = names_top
    for step in steps:
        out.append(f'<path d="M16 {y}H{right}" stroke="{grid}"/><text x="16" y="{y + 15}" font-weight="600" fill="{colours[step["id"]]}">{step["id"]}. {escape(step["name"])}</text>')
        for key, task, _, start, end in sorted((r for r in rows if r[0][0] == step["id"]), key=lambda r: (r[3], r[4])):
            y += row
            out.append(f'<text x="22" y="{y + 14}" fill="{muted}">{key[1]}</text><text x="42" y="{y + 14}" fill="{ink}">{escape(task["name"])}</text>')
            out.append(bar(key, start, end, y + 4, 12, task["name"]))
        y += row + 8
    key, task, _, start, end = rows[-1]
    out.append(f'<path d="M16 {y}H{right}" stroke="{grid}"/><text x="16" y="{y + 15}" font-weight="600" fill="{ink}">{escape(task["name"])}</text>')
    out.append(bar(key, start, end, y + 4, 12, task["name"]))
    (FOLDER / "career_gantt.svg").write_text("\n".join(out) + "\n</svg>\n", encoding="utf-8", newline="\n")


def fill(name, content, text):
    block = re.compile(f"(<!-- generated:{name} -->\n).*?(<!-- end:{name} -->)", re.S)
    assert len(block.findall(text)) == 1, f"ROADMAP.md: expected one block {name}"
    return block.sub(lambda found: found[1] + content + "\n" + found[2], text)


def main():
    assert steps, "nothing is left"
    rows, total = schedule(data["agents"])
    draw(rows, total)
    text = ROADMAP.read_text(encoding="utf-8")
    lines = ["| Step | Starts at | Written at |", "|---|---|---|"]
    for step in steps:
        own = [row for row in rows if row[0][0] == step["id"]]
        lines.append(f"| {step['id']}. {step['name']} | {duration(min(row[3] for row in own))} | {duration(max(row[4] for row in own))} |")
    lines.append(f"| **{data['finish']['name']}** | {duration(rows[-1][3])} | **{duration(total)}** |")
    text = fill("times", "\n".join(lines), text)
    lines = ["| Agents at once | Lasts |", "|---|---|"]
    lines += [f"| {agent_count} | {duration(schedule(agent_count)[1])} |" for agent_count in range(1, 9)]
    text = fill("agents", "\n".join(lines), text)
    left = tasks_left()
    for step in steps:
        table = ["| Task | What | Where | After | Lasts |", "|---|---|---|---|---|"]
        for number, task in enumerate(step["tasks"], 1):
            before = left.get((step["id"], number), {}).get("before", [])
            after = ", ".join(str(key[1]) if key[0] == step["id"] else code(key) for key in dict.fromkeys(before))
            lasts = "done" if task.get("done") else duration(task["minutes"])
            table.append(f"| {number} | {task['what']} | {', '.join(task['where'])} | {after} | {lasts} |")
        text = fill(step["id"], "\n".join(table), text)
    ROADMAP.write_text(text, encoding="utf-8", newline="\n")
    print(", ".join(line.strip("| ") for line in lines[2:]))


if __name__ == "__main__":
    main()
