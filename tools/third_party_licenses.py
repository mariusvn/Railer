"""Writes THIRD_PARTY_LICENSES.md: the Rust libraries inside the game, with their licence texts.

Usage: python tools/third_party_licenses.py
"""
import hashlib
import json
import subprocess
from collections import defaultdict
from pathlib import Path

PROJECT = Path(__file__).resolve().parent.parent
TEXT_NAMES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE", "OFL", "UFL")


def linked_packages():
    """Everything the game links on Windows. Build tools and test libraries are left out."""
    tree = subprocess.run(
        ["cargo", "tree", "-p", "railer", "-e", "normal", "--prefix", "none", "--locked",
         "--target", "x86_64-pc-windows-msvc", "-f", "{p}"],
        cwd=PROJECT, capture_output=True, text=True, check=True, encoding="utf-8",
    ).stdout
    linked = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    metadata = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked"],
        cwd=PROJECT, capture_output=True, text=True, check=True, encoding="utf-8",
    ).stdout)
    members = set(metadata["workspace_members"])
    packages = [p for p in metadata["packages"]
                if p["id"] not in members and (p["name"], "v" + p["version"]) in linked]
    return sorted(packages, key=lambda package: (package["name"], package["version"]))


def licence_texts(package):
    folder = Path(package["manifest_path"]).parent
    files = [f for f in folder.rglob("*") if f.is_file() and f.name.upper().startswith(TEXT_NAMES)
             and f.suffix.lower() in ("", ".txt", ".md", ".apache", ".mit")
             and len(f.relative_to(folder).parts) <= 3]
    return [f.read_text(encoding="utf-8", errors="replace").strip() for f in sorted(files)]


def main():
    packages = linked_packages()
    assert packages, "no library found"
    users, texts, without_text = defaultdict(list), {}, []
    lines = ["# Third-party licences", "",
             "Written by `python tools/third_party_licenses.py`. Do not edit by hand.", "",
             "| Library | Version | Licence | Source |", "|---|---|---|---|"]
    for package in packages:
        licence = package["license"] or "see its text below"
        lines.append(f"| {package['name']} | {package['version']} | {licence} | {package['repository'] or ''} |")
        found = licence_texts(package)
        if not found:
            without_text.append(package["name"])
        for text in found:
            key = hashlib.sha256(" ".join(text.split()).encode()).hexdigest()
            texts[key] = text
            users[key].append(package["name"])
    if without_text:
        lines += ["", "Their packages hold no licence text: " + ", ".join(without_text) + "."]
    for key, text in texts.items():
        lines += ["", "## " + ", ".join(sorted(set(users[key]))), "", "````text", text, "````"]
    (PROJECT / "THIRD_PARTY_LICENSES.md").write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    copyleft = [p["name"] for p in packages if "GPL" in (p["license"] or "") and " OR " not in p["license"]]
    print(len(packages), "libraries,", len(texts), "texts, without text:", without_text, "GPL only:", copyleft)


if __name__ == "__main__":
    main()
