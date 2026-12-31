"""Schedules the tasks of career.json, then draws career_gantt.svg and fills the tables of ../ROADMAP.md.

    python docs/roadmap/build_roadmap.py

Tasks are numbered inside their step, and `after` holds these numbers. A step starts once the one before is
checked. Set `done` on a task, or on a whole step, when it is: only what is left is scheduled.
"""
import json
import re
from html import escape
from pathlib import Path

FOLDER = Path(__file__).resolve().parent
ROADMAP = FOLDER.parent / "ROADMAP.md"
data = json.loads((FOLDER / "career.json").read_text(encoding="utf-8"))


def schedule():
    """Per step left: its tasks as (number, task, start, end), then the start and end of its check, in minutes."""
    now, steps = 0, []
    for step in data["steps"]:
        if step["done"]:
            continue
        ends = {n: now for n, task in enumerate(step["tasks"], 1) if task.get("done")}
        waiting = {n: task for n, task in enumerate(step["tasks"], 1) if n not in ends}
        agents, rows = [now] * data["agents"], []

        def tail(number):
            """Longest chain of tasks from the start of this one."""
            followers = [other for other, task in waiting.items() if number in task["after"]]
            return step["tasks"][number - 1]["minutes"] + max(map(tail, followers), default=0)

        order = sorted(waiting, key=lambda number: -tail(number))
        while order:
            ready = [n for n in order if all(before in ends for before in step["tasks"][n - 1]["after"])]
            assert ready, f"{step['id']}: tasks that wait for one another"

            def earliest(number):
                return max([min(agents)] + [ends[before] for before in step["tasks"][number - 1]["after"]])

            number = min(ready, key=earliest)
            start = earliest(number)
            ends[number] = start + step["tasks"][number - 1]["minutes"]
            agents[agents.index(min(agents))] = ends[number]
            rows.append((number, step["tasks"][number - 1], start, ends[number]))
            order.remove(number)
        check = max(ends.values(), default=now)
        now = check + step["check_minutes"]
        steps.append((step, sorted(rows, key=lambda row: (row[2], row[0])), check, now))
    return steps, now


def duration(minutes):
    return f"{minutes // 60}h{minutes % 60:02d}" if minutes >= 60 else f"{minutes} min"


def draw(steps, total):
    ink, muted, grid = "#191919", "#666666", "#e4e4e4"
    task_colour, check_colour, user_colour = "#257de0", "#191919", "#f47230"
    left, right, row, top = 336, 976, 20, 88
    height = top + row * sum(len(rows) + 2 for _, rows, _, _ in steps) + 12
    x = lambda minutes: left + (right - left) * minutes / total
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 {height}" font-family="Segoe UI, Helvetica, Arial, sans-serif" font-size="12">',
        f'<title>{escape(data["title"])}</title><rect width="1000" height="{height}" fill="#ffffff"/>',
        f'<text x="16" y="26" font-size="17" font-weight="600" fill="{ink}">{escape(data["title"])}</text>',
        f'<text x="16" y="44" fill="{muted}">Working time of Claude, up to {data["agents"]} agents at once. The drive of the user is not counted.</text>',
        f'<rect x="{left}" y="56" width="18" height="10" rx="3" fill="{task_colour}"/><text x="{left + 24}" y="65" fill="{ink}">Task</text>',
        f'<rect x="{left + 80}" y="56" width="18" height="10" rx="3" fill="{check_colour}"/><text x="{left + 104}" y="65" fill="{ink}">Check of the step</text>',
        f'<path d="M{left + 229} 55l6 6l-6 6l-6-6z" fill="{user_colour}"/><text x="{left + 242}" y="65" fill="{ink}">Drive of the user, and tweaks</text>',
    ]
    for minutes in range(0, total + 1, 30):
        out.append(f'<path d="M{x(minutes):.1f} {top - 4}V{height - 12}" stroke="{grid}"/>')
        out.append(f'<text x="{x(minutes):.1f}" y="{top - 8}" text-anchor="middle" font-size="11" fill="{muted}">{duration(minutes) if minutes else "0"}</text>')
    y = top
    for step, rows, check, end in steps:
        out.append(f'<path d="M16 {y + 1.5}H{right}" stroke="{grid}"/>')
        out.append(f'<text x="16" y="{y + 15}" font-weight="600" fill="{ink}">{step["id"]}. {escape(step["name"])}</text>')
        bars = [(str(number), task["name"], start, stop, task_colour) for number, task, start, stop in rows]
        for number, name, start, stop, colour in bars + [("", step["check"], check, end, check_colour)]:
            y += row
            length = max(3, x(stop) - x(start) - 1)
            out.append(f'<text x="22" y="{y + 14}" fill="{muted}">{number}</text><text x="40" y="{y + 14}" fill="{ink}">{escape(name)}</text>')
            out.append(f'<rect x="{x(start):.1f}" y="{y + 4}" width="{length:.1f}" height="12" rx="3" fill="{colour}"><title>{escape(name)}: {duration(stop - start)}</title></rect>')
        y += row
    out.append(f'<path d="M{x(total):.1f} {y - row + 4}l6 6l-6 6l-6-6z" fill="{user_colour}"/>')
    (FOLDER / "career_gantt.svg").write_text("\n".join(out) + "\n</svg>\n", encoding="utf-8", newline="\n")


def fill(name, content, text):
    block = re.compile(f"(<!-- generated:{name} -->\n).*?(<!-- end:{name} -->)", re.S)
    assert len(block.findall(text)) == 1, f"ROADMAP.md: expected one block {name}"
    return block.sub(lambda found: found[1] + content + "\n" + found[2], text)


steps, total = schedule()
assert steps, "nothing is left"
draw(steps, total)
text = ROADMAP.read_text(encoding="utf-8")
lines, begin = ["| Step | Lasts | Over at |", "|---|---|---|"], 0
for step, _, _, end in steps:
    lines.append(f"| {step['id']}. {step['name']} | {duration(end - begin)} | {duration(end)} |")
    begin = end
text = fill("times", "\n".join(lines), text)
for step, *_ in steps:
    table = ["| Task | What | Where | After | Lasts |", "|---|---|---|---|---|"]
    for number, task in enumerate(step["tasks"], 1):
        after = ", ".join(map(str, task["after"]))
        lasts = "done" if task.get("done") else duration(task["minutes"])
        table.append(f"| {number} | {task['what']} | {task['where']} | {after} | {lasts} |")
    table.append(f"| Check | {step['check']} | | all | {duration(step['check_minutes'])} |")
    text = fill(step["id"], "\n".join(table), text)
ROADMAP.write_text(text, encoding="utf-8", newline="\n")
print(", ".join(f"{step['id']} over at {duration(end)}" for step, _, _, end in steps))
