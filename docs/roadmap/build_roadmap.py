"""Compute the schedule from tasks.json, then refresh gantt.svg and the generated parts of ROADMAP.md.

Another plan can be given instead, such as terrain_tasks.json: it says its title, document, chart and blocks.
"""
import json
import sys
from html import escape
from pathlib import Path

FOLDER = Path(__file__).resolve().parent

data = json.loads((FOLDER / (sys.argv[1] if len(sys.argv) > 1 else "tasks.json")).read_text(encoding="utf-8"))
TITLE = data.get("title", "Railer: work left to v0.1")
DOCUMENT_FILE = FOLDER.parent / data.get("document", "ROADMAP.md")
CHART_FILE = FOLDER / data.get("chart", "gantt.svg")
all_tasks = {task["id"]: task for task in data["tasks"]}
assert len(all_tasks) == len(data["tasks"]), "duplicate task id"
STATUSES = ("done", "to check", "in progress", "to do")
for task in all_tasks.values():
    task.setdefault("status", "to do")
    assert task["status"] in STATUSES, f"{task['id']} has an unknown status {task['status']}"
    unknown = [other for other in task["after"] if other not in all_tasks]
    assert not unknown, f"{task['id']} depends on unknown tasks {unknown}"
    task["minutes"] = task["tokens"] * data["seconds_per_thousand_tokens"] / 60 + task["machine_minutes"]

# Only what is left is scheduled. The gate of its stage counts the time to check a written task.
tasks = {i: task for i, task in all_tasks.items() if task["status"] in ("in progress", "to do")}
assert tasks, "nothing is left to schedule"
for task in tasks.values():
    task["after_left"] = [other for other in task["after"] if other in tasks]


def topological_order():
    order, placed = [], set()
    while len(order) < len(tasks):
        ready = [i for i, t in tasks.items() if i not in placed and all(d in placed for d in t["after_left"])]
        assert ready, "dependency cycle"
        order += ready
        placed.update(ready)
    return order


ORDER = topological_order()


def longest_tail(predecessors):
    """Longest remaining duration from the start of each task to the end of the project."""
    tail = {}
    successors = {i: [j for j in tasks if i in predecessors[j]] for i in tasks}

    def visit(i):
        if i not in tail:
            tail[i] = tasks[i]["minutes"] + max((visit(j) for j in successors[i]), default=0)
        return tail[i]

    for i in tasks:
        visit(i)
    return tail


DEPENDENCIES = {i: list(t["after_left"]) for i, t in tasks.items()}
PRIORITY = longest_tail(DEPENDENCIES)


def schedule(agent_count):
    """List scheduling: the ready task with the longest tail goes first. Gates share one orchestrator.

    Returned links hold the dependencies plus the gate order. Agents are interchangeable, so their
    order is not a real constraint and stays out of the critical path.
    """
    lanes = {"agent": [[0.0, None] for _ in range(agent_count)], "gate": [[0.0, None]]}
    start, finish, linked, now = {}, {}, {i: list(d) for i, d in DEPENDENCIES.items()}, 0.0
    while len(start) < len(tasks):
        ready = [i for i in ORDER if i not in start and all(d in finish and finish[d] <= now + 1e-9 for d in DEPENDENCIES[i])]
        for i in sorted(ready, key=lambda i: -PRIORITY[i]):
            free = [lane for lane in lanes[tasks[i]["kind"]] if lane[0] <= now + 1e-9]
            if not free:
                continue
            lane = max(free, key=lambda lane: lane[0])
            if lane[1] and tasks[i]["kind"] == "gate":
                linked[i].append(lane[1])
            start[i], finish[i] = now, now + tasks[i]["minutes"]
            lane[:] = [finish[i], i]
        upcoming = [f for f in finish.values() if f > now + 1e-9]
        if len(start) < len(tasks):
            now = min(upcoming)
    return start, finish, linked


start, finish, linked = schedule(data["parallel_agents"])
total = max(finish.values())
tail = longest_tail(linked)
slack = {i: max(0.0, total - start[i] - tail[i]) for i in tasks}
CRITICAL_MARGIN_MINUTES = 5
INPUTS_LEFT = sorted((u for u in data["user_inputs"] if u["needed_by"] in tasks), key=lambda u: start[u["needed_by"]])
critical = [i for i in sorted(tasks, key=lambda i: (start[i], finish[i])) if slack[i] < CRITICAL_MARGIN_MINUTES]
serial = sum(t["minutes"] for t in tasks.values())
for i in tasks:
    assert all(finish[d] <= start[i] + 1e-6 for d in linked[i]), i
assert min(start[i] for i in critical) == 0 and max(finish[i] for i in critical) == total


def clock(minutes):
    return f"{int(minutes // 60)}h{int(round(minutes % 60)):02d}" if round(minutes % 60) < 60 else f"{int(minutes // 60) + 1}h00"


def build_svg():
    ink, muted, grid, accent, context, request = "#191919", "#666666", "#e4e4e4", "#257de0", "#b4b4b4", "#f47230"
    width, left, right, row, top = 1000, 352, 980, 20, 92
    rows = []
    for stage in data["stages"]:
        if not any(task["stage"] == stage["id"] for task in tasks.values()):
            continue
        rows.append(("stage", stage))
        rows += [("task", tasks[i]) for i in sorted((i for i in tasks if tasks[i]["stage"] == stage["id"]), key=lambda i: (start[i], finish[i]))]
    rows.append(("stage", {"id": "", "name": "Needed from the user"}))
    rows += [("input", entry) for entry in INPUTS_LEFT]
    height = top + row * len(rows) + 16
    x = lambda minutes: left + (right - left) * minutes / total
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" font-family="Segoe UI, Helvetica, Arial, sans-serif" font-size="12">',
        f"<title>{escape(TITLE)}</title>",
        f"<desc>Gantt chart of {len(tasks)} tasks. Critical chain: {', '.join(critical)}.</desc>",
        f'<rect width="{width}" height="{height}" fill="#ffffff"/>',
        f'<text x="16" y="26" font-size="17" font-weight="600" fill="{ink}">{escape(TITLE)}</text>',
        f'<text x="16" y="45" fill="{muted}">Hours of Claude working time from now, {data["parallel_agents"]} agents in parallel. Waiting for the user is not counted.</text>',
    ]
    legend_x = 16
    for shape, label, advance in (
        (f'<rect x="{{x}}" y="56" width="18" height="10" rx="3" fill="{accent}"/>', "Critical: less than 5 min of margin", 222),
        (f'<rect x="{{x}}" y="56" width="18" height="10" rx="3" fill="{context}"/>', "Can wait", 86),
        (f'<path d="M{{x}} 61h18" stroke="{context}" stroke-width="2"/>', "How long it can wait", 146),
        (f'<path d="M{{m}} 55l6 6l-6 6l-6-6z" fill="{request}"/>', "Needed from the user by then", 0),
    ):
        out.append(shape.replace("{x}", str(legend_x)).replace("{m}", str(legend_x + 9)))
        out.append(f'<text x="{legend_x + 24}" y="65" fill="{ink}">{label}</text>')
        legend_x += 24 + advance
    bottom = height - 12
    for hour in range(int(total // 60) + 1):
        out.append(f'<path d="M{x(hour * 60):.1f} {top - 8}V{bottom}" stroke="{grid}"/>')
        out.append(f'<text x="{x(hour * 60):.1f}" y="{top - 12}" text-anchor="middle" font-size="11" fill="{muted}">{hour}h</text>')
    for index, (kind, item) in enumerate(rows):
        y = top + index * row
        if kind == "stage":
            label = f"{item['id']}. {item['name']}" if item["id"] else item["name"]
            out.append(f'<path d="M16 {y + 1.5}H{right}" stroke="{grid}"/>')
            out.append(f'<text x="16" y="{y + 15}" font-weight="600" fill="{ink}">{escape(label)}</text>')
        elif kind == "input":
            middle = x(start[item["needed_by"]])
            out.append(f'<text x="16" y="{y + 14}" fill="{muted}">{item["id"]}</text><text x="52" y="{y + 14}" fill="{ink}">{escape(item["name"])}</text>')
            out.append(f'<path d="M{middle:.1f} {y + 4}l6 6l-6 6l-6-6z" fill="{request}"><title>{escape(item["name"])}</title></path>')
        else:
            i, gate = item["id"], item["kind"] == "gate"
            begin, length = x(start[i]), max(3, x(finish[i]) - x(start[i]) - 1)
            colour = accent if i in critical else context
            weight = ' font-weight="600"' if gate else ""
            out.append(f'<text x="16" y="{y + 14}" fill="{muted}">{i}</text><text x="52" y="{y + 14}"{weight} fill="{ink}">{escape(item["name"])}</text>')
            if i not in critical:
                out.append(f'<path d="M{begin + length:.1f} {y + 10}H{x(finish[i] + slack[i]):.1f}" stroke="{colour}" stroke-width="2"/>')
            out.append(f'<rect x="{begin:.1f}" y="{y + 4}" width="{length:.1f}" height="12" rx="3" fill="{colour}"><title>{escape(item["name"])}: {clock(start[i])} to {clock(finish[i])}</title></rect>')
    CHART_FILE.write_text("\n".join(out) + "\n</svg>\n", encoding="utf-8", newline="\n")


def table(header, lines):
    return "\n".join(["| " + " | ".join(header) + " |", "|" + "---|" * len(header)] + ["| " + " | ".join(line) + " |" for line in lines])


def generated_blocks():
    comparison = []
    for count in (1, 2, 3, 4, 6, 8):
        duration = max(schedule(count)[1].values())
        comparison.append([str(count), clock(duration), f"{100 * (1 - duration / serial):.0f}%"])
    blocks = {
        "summary": table(["Measure", "Value"], [
            ["Tasks done", f"{sum(t['status'] == 'done' for t in all_tasks.values())} of {len(all_tasks)}, gates included"],
            ["Work left, one task after the other", clock(serial)],
            [f"Work left, with {data['parallel_agents']} agents in parallel", clock(total)],
            ["Lower limit, with unlimited agents", clock(max(PRIORITY.values()))],
        ]),
        "agents": table(["Agents", "Duration", "Saved"], comparison),
        "critical": table(["Task", "What", "Starts", "Lasts"], [[f"**{i}**", tasks[i]["name"], clock(start[i]), clock(tasks[i]["minutes"])] for i in critical]),
        "inputs": table(["Input", "What", "Needed by", "Without it"], [
            [f"**{u['id']}**", u["name"], f"{u['needed_by']}, at {clock(start[u['needed_by']])}" if u["needed_by"] in tasks else f"{u['needed_by']}, passed: still welcome", u["without_it"]]
            for u in sorted(data["user_inputs"], key=lambda u: start.get(u["needed_by"], -1))]),
    }
    progress = []
    for stage in data["stages"]:
        stage_tasks = [t for t in all_tasks.values() if t["stage"] == stage["id"]]
        named = lambda status: ", ".join(t["id"] for t in stage_tasks if t["status"] == status) or "-"
        done_count = sum(t["status"] == "done" for t in stage_tasks)
        progress.append([f"{stage['id']}. {stage['name']}", f"{done_count} of {len(stage_tasks)}", named("to check"), named("in progress"), named("to do")])
    blocks["progress"] = table(["Stage", "Done", "To check", "In progress", "To do"], progress)
    sections = []
    for stage in data["stages"]:
        lines = []
        stage_ids = [i for i in all_tasks if all_tasks[i]["stage"] == stage["id"]]
        for i in sorted(stage_ids, key=lambda i: start.get(i, -1)):
            t = all_tasks[i]
            schedule_cells = ["-", "-", "-"]
            if i in tasks:
                schedule_cells = [clock(start[i]), clock(t["minutes"]), "**critical**" if i in critical else clock(slack[i])]
            status = t["status"] if t["status"] == "done" else f"**{t['status']}**"
            lines.append([f"**{i}**", t["name"], status, t["stream"], ", ".join(t["after"]) or "nothing", *schedule_cells])
        sections.append(f"### Stage {stage['id']}: {stage['name']}\n\n" + table(["Task", "What", "Status", "Stream", "After", "Starts", "Lasts", "Can wait"], lines))
    blocks["tasks"] = "\n\n".join(sections)
    return blocks


build_svg()
if DOCUMENT_FILE.exists():
    text = DOCUMENT_FILE.read_text(encoding="utf-8")
    blocks = generated_blocks()
    for name in data.get("blocks", blocks):
        content = blocks[name]
        opening, closing = f"<!-- generated:{name} -->", f"<!-- end:{name} -->"
        assert text.count(opening) == 1 and text.count(closing) == 1, f"missing block {name}"
        before, rest = text.split(opening)
        text = before + opening + "\n" + content + "\n" + closing + rest.split(closing)[1]
    DOCUMENT_FILE.write_text(text, encoding="utf-8", newline="\n")

print(f"serial {clock(serial)}, planned {clock(total)}, limit {clock(max(PRIORITY.values()))}")
print("critical:", " > ".join(critical))
for count in (1, 2, 3, 4, 5, 6, 8, 12):
    print(count, "agents:", clock(max(schedule(count)[1].values())))
