"""Downloads models made by others, and reads their FBX files with Blender, for the scripts of `people` and
`cars`."""

import json
import os
import shutil
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path


class Source:
    """A folder of files on the web that never change, and its copy on this computer."""

    def __init__(self, address, folder):
        self.address, self.folder = address, folder

    def download(self, path):
        """Returns the local file, or nothing when the source does not have it."""
        target = self.folder / path
        if target.is_file():
            return target
        target.parent.mkdir(parents=True, exist_ok=True)
        part = target.with_name(target.name + ".part")
        for attempt in range(4):
            try:
                with urllib.request.urlopen(self.address + urllib.parse.quote(path), timeout=60) as reply, part.open("wb") as file:
                    shutil.copyfileobj(reply, file)
                part.replace(target)
                return target
            except urllib.error.HTTPError as error:
                if error.code == 404:
                    return None
                failure = error
            except OSError as error:
                failure = error
            time.sleep(2**attempt)
        raise SystemExit(f"cannot download {path}: {failure}")


def find_blender():
    """In the BLENDER variable, in the PATH, then where Windows installs it."""
    installed = Path(os.environ.get("ProgramFiles", "")) / "Blender Foundation"
    candidates = [os.environ.get("BLENDER"), shutil.which("blender")]
    candidates += sorted((str(path) for path in installed.glob("Blender */blender.exe")), reverse=True)
    for candidate in candidates:
        if candidate and Path(candidate).is_file():
            return candidate
    raise SystemExit("Blender was not found: install it or set the BLENDER variable to its program")


def run_blender(script, jobs, folder):
    """Gives to a script the jobs whose `output` is not there yet, through a file in `folder`."""
    jobs = [job for job in jobs if not Path(job["output"]).is_file()]
    if not jobs:
        return
    list_file = folder / "jobs.json"
    list_file.write_text(json.dumps(jobs), encoding="utf-8")
    command = [find_blender(), "--background", "--factory-startup", "--python-exit-code", "1"]
    subprocess.run([*command, "--python", str(script), "--", str(list_file)], check=True, stdout=subprocess.DEVNULL)
