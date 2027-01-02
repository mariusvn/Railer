"""Makes the installer of build/railer/ and the archives it downloads, in build/release/. See docs/PACKAGING.md.

Usage: python tools/build_installer.py [--address ADDRESS]
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from content_packs import MAXIMUM_ARCHIVE_SIZE, PROJECT, hash_file

GAME = PROJECT / "build/railer"
OUTPUT = PROJECT / "build/release"
RELEASES = "https://github.com/mariusvn/Railer/releases/download"
ROUTE = "content-packs/routes/avignon_narbonne"
# Each one below 2 GiB, the limit of GitHub. What is in none of them goes inside the installer.
ARCHIVES = {
    "line": [ROUTE],
    "structures": ["content-packs/structures"],
    "trains": [f"content-packs/{name}" for name in ("cars", "materials", "people", "plants", "sounds", "vehicles")],
}
# That of Windows writes .7z files. Another one may come first in PATH.
TAR = Path(os.environ["SystemRoot"]) / "System32/tar.exe"
INNO_SETUP = Path(os.environ["LOCALAPPDATA"]) / "Programs/Inno Setup 6/ISCC.exe"


def archive_path(name, version):
    return OUTPUT / f"railer-{version}-{name}.7z"


def write_archive(name, folders, version):
    subprocess.run([TAR, "-c", "--format", "7zip", "--options", "7zip:compression=lzma2,7zip:compression-level=5",
                    "-f", archive_path(name, version), "-C", GAME, *folders], check=True)


def describe_archive(name, folders, version):
    path = archive_path(name, version)
    size = path.stat().st_size
    if size >= MAXIMUM_ARCHIVE_SIZE:
        raise SystemExit(f"{path.name}: {size:,} bytes, and GitHub needs less than 2 GiB")
    files = [file for folder in folders for file in (GAME / folder).rglob("*") if file.is_file()]
    extracted_size = sum(file.stat().st_size for file in files)
    print(f"{path.name}: {size:,} bytes, {extracted_size:,} once installed", flush=True)
    return {"hash": hash_file(path), "extracted_size": extracted_size}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--address", help="where the installer finds the archives, to test it before the release")
    parser.add_argument("--keep-archives", action="store_true", help="only make the installer again")
    arguments = parser.parse_args()
    version = re.search(r'^version = "(.+)"', (PROJECT / "Cargo.toml").read_text(encoding="utf-8"), re.MULTILINE)[1]
    archived = {Path(folder) for folders in ARCHIVES.values() for folder in folders}
    packs = GAME / "content-packs"
    found = {path.relative_to(GAME) for path in [*packs.iterdir(), *(packs / "routes").iterdir()]} - {
        Path("content-packs/routes")}
    if found != archived:
        raise SystemExit(f"the archives do not match build/railer/: {sorted(map(str, found ^ archived))}")

    if not arguments.keep_archives:
        shutil.rmtree(OUTPUT, ignore_errors=True)
        OUTPUT.mkdir(parents=True)
        with ThreadPoolExecutor() as threads:
            list(threads.map(lambda item: write_archive(*item, version), ARCHIVES.items()))
    archives = {name: describe_archive(name, folders, version) for name, folders in ARCHIVES.items()}

    defines = {"Version": version, "Address": arguments.address or f"{RELEASES}/v{version}"}
    defines["ExtractedSize"] = sum(archive["extracted_size"] for archive in archives.values())
    for name, archive in archives.items():
        defines[f"{name}Hash"] = archive["hash"]
    subprocess.run([INNO_SETUP, "/Qp", *(f"/D{name}={value}" for name, value in defines.items()),
                    PROJECT / "tools/installer/railer.iss"], check=True)


if __name__ == "__main__":
    sys.exit(main())
