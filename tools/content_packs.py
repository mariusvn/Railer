"""Archives, checks and installs content-packs/, and assembles a game folder. See docs/PACKAGING.md."""

import argparse
import hashlib
import json
import os
import re
import shutil
import stat
import sys
import time
import zipfile
from pathlib import Path

PROJECT = Path(__file__).resolve().parents[1]
MANIFEST = "content/packs.json"
MAXIMUM_ARCHIVE_SIZE = 2 * 1024**3
ASSET_FOLDER_OF_PACK = {
    "cars": "cars",
    "materials": "materials",
    "plants": "plants",
    "people": "people",
    "sounds": "sounds",
    "structures": "cad",
    "vehicles": "cad",
}
FOLDERS_NEVER_PACKED = {"cache", "editor", "replaced", "routes"}
THIRD_PARTY_LICENCES = "THIRD_PARTY_LICENSES.md"
# Made for tests, or parts of the whole line: players do not get them.
LEFT_OUT_OF_THE_GAME = {
    "consists/articulated_test.ron", "consists/freight_40_wagons.ron",
    "routes/baillargues_sete", "routes/test_route", "routes/test_yard", "routes/vic_mireval_sete",
    "vehicles/articulated_test",
}
SOURCE_FIELDS = {"name", "address", "licence", "attribution"}


class PackError(Exception):
    pass


def read_manifest(project):
    path = project / MANIFEST
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else {}


def hash_stream(stream):
    digest = hashlib.sha256()
    while block := stream.read(1 << 20):
        digest.update(block)
    return digest.hexdigest()


def hash_file(path):
    with path.open("rb") as stream:
        return hash_stream(stream)


def list_files(folder):
    """Relative names with forward slashes, in the same order on every system."""
    return sorted(path.relative_to(folder).as_posix() for path in folder.rglob("*") if path.is_file())


def hash_files(folder):
    return {name: hash_file(folder / name) for name in list_files(folder)}


def local_packs(project):
    packs = project / "content-packs"
    names = list(ASSET_FOLDER_OF_PACK)
    if (packs / "routes").is_dir():
        names += [f"routes/{path.name}" for path in (packs / "routes").iterdir() if not path.name.startswith(".")]
    return sorted(name for name in names if list_files(packs / name))


def write_archive(folder, archive_path):
    hashes = {}
    # Not compressed: the output of zlib depends on its version, and the hash must not.
    with zipfile.ZipFile(archive_path, "w", zipfile.ZIP_STORED) as archive:
        for name in list_files(folder):
            content = (folder / name).read_bytes()
            member = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            member.create_system = 3
            member.external_attr = (stat.S_IFREG | 0o644) << 16
            archive.writestr(member, content)
            hashes[name] = hashlib.sha256(content).hexdigest()
    return hashes


def describe_changes(old_files, new_files):
    return (
        [f"added {name}" for name in new_files if name not in old_files]
        + [f"changed {name}" for name in new_files if old_files.get(name, new_files[name]) != new_files[name]]
        + [f"removed {name}" for name in old_files if name not in new_files]
    )


def pack(project):
    manifest = read_manifest(project)
    output = project / "build/packs"
    output.mkdir(parents=True, exist_ok=True)
    names = local_packs(project)
    for name in names:
        partial_path = output / "archive.partial"
        files = write_archive(project / "content-packs" / name, partial_path)
        size = partial_path.stat().st_size
        if size >= MAXIMUM_ARCHIVE_SIZE:
            partial_path.unlink()
            raise PackError(f"{name}: the archive is {size:,} bytes, and GitHub Releases needs less than 2 GiB. "
                            "Split this pack. The manifest was not changed.")
        archive_hash = hash_file(partial_path)
        entry = manifest.get(name)
        is_unchanged = entry is not None and entry["sha256"] == archive_hash
        if not is_unchanged:
            version = entry["version"] + 1 if entry else 1
            # shortcut: one manifest line per file, move the lists into the archives once it weighs several MB.
            entry = manifest[name] = {
                "file": f"railer-{name.replace('/', '-')}-v{version}.zip",
                "version": version,
                "size": size,
                "sha256": archive_hash,
                "changes": describe_changes(entry["files"], files) if entry else ["first version"],
                "files": files,
            }
        os.replace(partial_path, output / entry["file"])
        print(f"{name}: {'unchanged' if is_unchanged else 'new version'}, {entry['file']}, {size:,} bytes")
    for name in sorted(manifest.keys() - set(names)):
        print(f"{name}: not on this PC, its manifest entry is kept")
    for path in sorted((project / "content-packs").iterdir()):
        if path.name not in ASSET_FOLDER_OF_PACK.keys() | FOLDERS_NEVER_PACKED:
            print(f"warning: content-packs/{path.name} is not a known pack, it was not archived")
    manifest_text = json.dumps(manifest, indent=1, ensure_ascii=False, sort_keys=True) + "\n"
    partial_manifest = output / "packs.json.partial"
    partial_manifest.write_text(manifest_text, encoding="utf-8", newline="\n")
    os.replace(partial_manifest, project / MANIFEST)
    report_missing(write_attributions(project, output / "ATTRIBUTIONS.md"))


def find_differences(project):
    manifest = read_manifest(project)
    names = local_packs(project)
    differences = [f"{name}: missing" for name in sorted(manifest.keys() - set(names))]
    for name in names:
        if name not in manifest:
            differences.append(f"{name}: not in {MANIFEST}")
            continue
        changes = describe_changes(manifest[name]["files"], hash_files(project / "content-packs" / name))
        differences += [f"{name}: {change}" for change in changes[:10]]
        if len(changes) > 10:
            differences.append(f"{name}: and {len(changes) - 10} more")
    return differences


def check(project):
    if not read_manifest(project):
        raise PackError(f"{MANIFEST} is missing or empty")
    differences = find_differences(project)
    print("\n".join(differences) or f"content-packs/ matches {MANIFEST}")
    return not differences


def ensure_safe_member(member):
    name = member.orig_filename
    is_unsafe = (
        any(character in name for character in "\\:\0")
        # Windows drops dots and spaces at the end of a name, so ".. " is also a parent folder.
        or any(not part or part[-1] in ". " for part in name.split("/"))
        or stat.S_IFMT(member.external_attr >> 16) not in (0, stat.S_IFREG)
    )
    if is_unsafe:
        raise PackError(f"refused, unsafe path or link in the archive: {name!r}")


def install_pack(project, name, entry, archive_folder, may_replace):
    packs = project / "content-packs"
    target = packs / name
    local_files = hash_files(target)
    if local_files == entry["files"]:
        return "already installed"
    if local_files and not may_replace:
        raise PackError("the installed files are not those of the manifest, nothing was changed. "
                        "Use --replace to install anyway and keep the old files aside")
    archive_path = archive_folder / entry["file"]
    if not archive_path.is_file():
        raise PackError(f"{entry['file']} is not in {archive_folder}")
    temporary_folder = target.with_name(f".installing-{target.name}")
    shutil.rmtree(temporary_folder, ignore_errors=True)
    try:
        with archive_path.open("rb") as stream:
            if hash_stream(stream) != entry["sha256"]:
                raise PackError(f"refused, the SHA-256 of {entry['file']} is not the one in {MANIFEST}")
            stream.seek(0)
            with zipfile.ZipFile(stream) as archive:
                for member in archive.infolist():
                    ensure_safe_member(member)
                temporary_folder.mkdir(parents=True)
                archive.extractall(temporary_folder)
        if not target.exists():
            temporary_folder.rename(target)
            return "installed"
        old_folder = packs / "replaced" / f"{name}-{time.strftime('%Y%m%d-%H%M%S')}"
        old_folder.parent.mkdir(parents=True, exist_ok=True)
        target.rename(old_folder)
        try:
            temporary_folder.rename(target)
        except OSError:
            old_folder.rename(target)
            raise
        return f"installed, old files kept in {old_folder.relative_to(project).as_posix()}"
    finally:
        shutil.rmtree(temporary_folder, ignore_errors=True)


def install(project, archive_folder, may_replace=False):
    manifest = read_manifest(project)
    if not manifest:
        raise PackError(f"{MANIFEST} is missing or empty")
    is_complete = True
    for name, entry in manifest.items():
        try:
            print(f"{name}: {install_pack(project, name, entry, archive_folder, may_replace)}")
        except (PackError, OSError, zipfile.BadZipFile) as error:
            print(f"{name}: {error}")
            is_complete = False
    return is_complete


def read_route_sources(route_path):
    _, _, sources_text = route_path.read_text(encoding="utf-8").partition("sources:")
    fields = re.findall(r'(\w+):\s*"((?:[^"\\]|\\.)*)"', sources_text)
    fields = [(field, re.sub(r"\\(.)", r"\1", value)) for field, value in fields]
    sources = [dict(fields[start:start + 4]) for start in range(0, len(fields), 4)]
    if any(source.keys() != SOURCE_FIELDS for source in sources):
        raise PackError(f"cannot read the sources of {route_path}")
    return sources


def write_attributions(project, destination, left_out=frozenset()):
    """Returns what is missing. It is also written in the file, so that nobody publishes it unnoticed."""
    lines = ["# Attributions", "", "## Models, textures and sounds", ""]
    missing = []
    packs = [name for name in local_packs(project) if name not in left_out]
    for name in packs:
        if name not in ASSET_FOLDER_OF_PACK:
            continue
        licence_path = project / "assets" / ASSET_FOLDER_OF_PACK[name] / "LICENSE"
        if licence_path.exists():
            lines.append(f"- {name}: {licence_path.read_text(encoding='utf-8').splitlines()[0]}")
        else:
            missing.append(f"licence of {name}: no {licence_path.relative_to(project).as_posix()}")
        recordings_path = licence_path.with_name("RECORDINGS.md")
        if recordings_path.exists():
            # Table rows: number and address, title, author, licence, use.
            rows = re.findall(r"^\| \[\w+\]\((\S+)\) \| (.+?) \| (.+?) \| (.+?) \|", recordings_path.read_text(encoding="utf-8"), re.M)
            lines += [f"  - {title}, by {author}, modified. {licence}. <{address}>" for address, title, author, licence in rows]
    routes = {path.parent.name for path in (project / "content/routes").glob("*/route.ron")
              if f"routes/{path.parent.name}" not in left_out}
    routes_with_pack = {name.removeprefix("routes/") for name in packs if name.startswith("routes/")}
    for route in sorted(routes | routes_with_pack):
        sources = read_route_sources(project / "content/routes" / route / "route.ron") if route in routes else []
        if sources:
            lines += ["", f"## Data of the route {route}", ""]
            lines += [f"- {source['name']}: {source['attribution']}. {source['licence']}. <{source['address']}>"
                      for source in sources]
        elif route in routes_with_pack:
            missing.append(f"data sources of the route {route}: none in content/routes/{route}/route.ron")
    if not (project / THIRD_PARTY_LICENCES).exists():
        missing.append(f"licences of the Rust libraries and embedded fonts, for the game: no {THIRD_PARTY_LICENCES}")
    if missing:
        lines += ["", "## MISSING, to complete before publishing", ""] + [f"- {item}" for item in missing]
    destination.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    return missing


def report_missing(missing):
    for item in missing:
        print(f"MISSING before publishing: {item}")


def assemble_game(project):
    executable = project / "target/release/railer.exe"
    destination = project / "build/railer"
    if not executable.is_file():
        raise PackError("target/release/railer.exe is missing: build the game in release mode first")
    if destination.exists():
        raise PackError("build/railer already exists, and the editor may have saved routes in it: "
                        "rename or delete it first")
    packs = local_packs(project)
    absent_packs = sorted(read_manifest(project).keys() - set(packs))
    if absent_packs or not packs:
        raise PackError(f"packs not installed: {', '.join(absent_packs) or 'all'}")
    for difference in find_differences(project):
        print(f"warning, not the published content: {difference}")

    partial_folder = project / "build/railer.partial"
    shutil.rmtree(partial_folder, ignore_errors=True)
    shutil.copytree(
        project / "content", partial_folder / "content",
        ignore=lambda folder, names: {
            name for name in names
            if (Path(folder) / name).relative_to(project / "content").as_posix() in LEFT_OUT_OF_THE_GAME})
    for name in packs:
        if name in LEFT_OUT_OF_THE_GAME:
            continue
        shutil.copytree(project / "content-packs" / name, partial_folder / "content-packs" / name)
    shutil.copy2(executable, partial_folder)
    shutil.copy2(project / "LICENSE.md", partial_folder)
    (partial_folder / "licences").mkdir()
    for asset_folder in sorted(set(ASSET_FOLDER_OF_PACK.values())):
        licence_path = project / "assets" / asset_folder / "LICENSE"
        if licence_path.exists():
            shutil.copy2(licence_path, partial_folder / "licences" / f"{asset_folder}.txt")
    missing = write_attributions(project, partial_folder / "ATTRIBUTIONS.md", LEFT_OUT_OF_THE_GAME)
    if (project / THIRD_PARTY_LICENCES).exists():
        shutil.copy2(project / THIRD_PARTY_LICENCES, partial_folder)
    partial_folder.rename(destination)
    print("assembled in build/railer")
    report_missing(missing)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("pack", help="write the archives to build/packs/ and update the manifest")
    commands.add_parser("check", help="compare content-packs/ with the manifest")
    install_parser = commands.add_parser("install", help="install the archives of the manifest")
    install_parser.add_argument("folder", type=Path, help="folder that holds the archives")
    install_parser.add_argument("--replace", action="store_true",
                                help="also replace packs that differ, and keep the old files aside")
    commands.add_parser("game", help="assemble a runnable folder in build/railer/")
    arguments = parser.parse_args()
    try:
        if arguments.command == "pack":
            pack(PROJECT)
        elif arguments.command == "check":
            return 0 if check(PROJECT) else 1
        elif arguments.command == "install":
            return 0 if install(PROJECT, arguments.folder, arguments.replace) else 1
        else:
            assemble_game(PROJECT)
    except (PackError, OSError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
