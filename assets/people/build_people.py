"""Makes the passengers of the game from Microsoft Rocketbox, in `content-packs/people/`.

    uv run --with numpy --with pillow assets/people/build_people.py

Downloads the avatars and the animations one file at a time, since the whole repository is above 20 GB, and
keeps them in `build/people/`: a second run only makes what is missing. Blender 5.3 reads the FBX files: it
is looked for in the PATH, in the BLENDER variable, then where Windows installs it. `--only NAME` makes some
persons again, `--preview FOLDER` also writes their textures as images.

Each person gets a folder with `model.glb`, a skinned mesh with its reduced levels, and `person.painted`, a
single texture for the body, the head and the hair. `animations.glb` holds the animations, `people.ron` the
list of all that.
"""

import argparse
import json
import os
import shutil
import struct
import subprocess
import sys
import time
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

ASSETS = Path(__file__).resolve().parents[1]
ROOT = ASSETS.parent
sys.path[:0] = [str(ASSETS / "materials"), str(ASSETS / "people")]

import bc7
import pack_painted
from skinned_glb import write_animations, write_person

# The files never change under this commit.
SOURCE = "https://raw.githubusercontent.com/microsoft/Microsoft-Rocketbox/0943055db6ec570bcef9f2c8b41c9e5467c808f9/"
DOWNLOADS = ROOT / "build" / "people"
OUTPUT = ROOT / "content-packs" / "people"

ADULTS, CHILDREN, WORKERS = "Adults", "Children", "Professions"
# Folder and name in Rocketbox, kept as they are, then the animations and whether it is a child.
PEOPLE = [
    (ADULTS, "Female_Adult_01", "Female", False),
    (ADULTS, "Female_Adult_02", "Female", False),
    (ADULTS, "Female_Adult_05", "Female", False),
    (ADULTS, "Female_Adult_06", "Female", False),
    (ADULTS, "Female_Adult_07", "Female", False),
    (ADULTS, "Female_Adult_09", "Female", False),
    (ADULTS, "Female_Adult_14", "Female", False),
    (ADULTS, "Female_Adult_15", "Female", False),
    (WORKERS, "Business_Female_01", "Female", False),
    (WORKERS, "Business_Female_03", "Female", False),
    (ADULTS, "Male_Adult_02", "Male", False),
    (ADULTS, "Male_Adult_03", "Male", False),
    (ADULTS, "Male_Adult_04", "Male", False),
    (ADULTS, "Male_Adult_07", "Male", False),
    (ADULTS, "Male_Adult_08", "Male", False),
    (ADULTS, "Male_Adult_12", "Male", False),
    (ADULTS, "Male_Adult_14", "Male", False),
    (ADULTS, "Male_Adult_17", "Male", False),
    (WORKERS, "Business_Male_02", "Male", False),
    (WORKERS, "Business_Male_06", "Male", False),
    (CHILDREN, "Female_Child_01", "Female", True),
    (CHILDREN, "Male_Child_01", "Male", True),
]

# What the game calls each one, then its name in Rocketbox without `f_` or `m_`.
ANIMATIONS = {
    "walk": "walk_neutral",
    "stand_1": "idle_neutral_01",
    "stand_2": "idle_neutral_02",
    "stand_3": "idle_neutral_05",
    "wait_1": "idle_waiting_01",
    "look_around_1": "idle_look_around_01",
    "look_around_2": "idle_look_around_02",
    "phone": "cell_phone_textmessage",
    "sit_1": "sit_chair_idle_neutral_01",
    "sit_2": "sit_chair_idle_neutral_02",
    "sit_3": "sit_chair_idle_relaxed_01",
    "sit_look_around": "sit_chair_idle_look_around",
    "sit_wait": "sit_chair_idle_waiting_01",
}
ANIMATION_FOLDERS = ("all_animations_max_motextr_static", "all_animations_max_motextr_xy")
# 15 steps per second are enough: the game blends from one to the next.
FRAME_STEP = 2
LONGEST_ANIMATION_SECONDS = 20.0

# The FBX files only hold the full detail, in spite of what Rocketbox announces.
TRIANGLES = [20_000, 3_500, 1_300, 450]

ATLAS_SIZE = 1024
# Left, top, width and height of each part of the texture. The clothes get most of it.
ATLAS = {"body": (0, 0, 1024, 640), "head": (0, 640, 640, 384), "opacity": (640, 640, 384, 384)}
# Texels between two parts, so that the smaller levels do not mix them.
ATLAS_MARGIN = 4


def download(path):
    target = DOWNLOADS / path
    if target.is_file():
        return target
    target.parent.mkdir(parents=True, exist_ok=True)
    part = target.with_name(target.name + ".part")
    for attempt in range(4):
        try:
            with urllib.request.urlopen(SOURCE + urllib.parse.quote(path), timeout=60) as reply, part.open("wb") as file:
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
    installed = Path(os.environ.get("ProgramFiles", "")) / "Blender Foundation"
    candidates = [os.environ.get("BLENDER"), shutil.which("blender")]
    candidates += sorted((str(path) for path in installed.glob("Blender */blender.exe")), reverse=True)
    for candidate in candidates:
        if candidate and Path(candidate).is_file():
            return candidate
    raise SystemExit("Blender was not found: install it or set the BLENDER variable to its program")


def run_blender(jobs):
    jobs = [job for job in jobs if not Path(job["output"]).is_file()]
    if not jobs:
        return
    list_file = DOWNLOADS / "jobs.json"
    list_file.write_text(json.dumps(jobs), encoding="utf-8")
    script = ASSETS / "people" / "extract_fbx.py"
    command = [find_blender(), "--background", "--factory-startup", "--python-exit-code", "1"]
    subprocess.run([*command, "--python", str(script), "--", str(list_file)], check=True, stdout=subprocess.DEVNULL)


def avatar_folder(group, name):
    return f"Assets/Avatars/{group}/{name}"


def material_kind(material):
    """Names differ from one avatar to the next, but not their last word."""
    words = material.lower().split(".")[0]
    return next((kind for kind in ATLAS if kind in words), "body")


def read_texture(folder, prefix, name, mode, default):
    """Some avatars have no opacity map, and a few have no head of their own."""
    path = download(f"{folder}/Textures/{prefix}_{name}.tga")
    if path is None:
        return Image.new(mode, (ATLAS_SIZE, ATLAS_SIZE), default)
    with Image.open(path) as image:
        return image.convert(mode)


def build_texture(folder, prefix, output, preview):
    color = np.zeros((ATLAS_SIZE, ATLAS_SIZE, 3), np.uint8)
    normal = np.full_like(color, 128)
    normal[..., 2] = 255
    # Opacity, roughness and metallic.
    surface = np.zeros_like(color)
    surface[..., 0] = 255
    for kind, (left, top, width, height) in ATLAS.items():
        place = np.s_[top : top + height, left : left + width]

        def part(name, mode, default):
            image = read_texture(folder, prefix, name, mode, default)
            return np.asarray(image.resize((width, height), Image.Resampling.LANCZOS))

        base = part(f"{kind}_color", "RGBA", (128, 128, 128, 255))
        color[place] = base[..., :3]
        if kind == "opacity":
            surface[place + (0,)] = base[..., 3]
            surface[place + (1,)] = 150
            # What is cut out would darken the edges of the hair in the smaller levels.
            is_kept = base[..., 3] > 96
            if is_kept.any():
                color[place][~is_kept] = np.median(base[is_kept][:, :3], axis=0).astype(np.uint8)
        else:
            normal[place] = part(f"{kind}_normal", "RGB", (128, 128, 255))
            shine = part(f"{kind}_specular", "L", 20).astype(np.float32) / 255.0
            largest_roughness = 0.9 if kind == "body" else 0.68
            surface[place + (1,)] = np.round(np.clip(largest_roughness - 0.5 * shine, 0.3, 1.0) * 255.0)

    color_levels, surface_levels = pack_painted.levels_of(color, normal, surface)
    keep_coverage(color_levels)
    header = struct.pack("<4s3I", b"RLMP", pack_painted.VERSION, ATLAS_SIZE, ATLAS_SIZE)
    blocks = [bc7.compress(level) for level in (*color_levels, *surface_levels)]
    output.write_bytes(header + b"".join(blocks))
    if preview:
        pack_painted.write_preview(output, preview / output.parent.name)


def keep_coverage(levels):
    """The smaller levels average the opacity, and hair would vanish from afar."""
    left, top, width, height = (side / ATLAS_SIZE for side in ATLAS["opacity"])
    wanted = None
    for level in levels:
        size = level.shape[0]
        place = np.s_[round(top * size) : round((top + height) * size), round(left * size) : round((left + width) * size)]
        opacity = level[place + (3,)].astype(np.float32)
        if opacity.size == 0:
            return
        if wanted is None:
            wanted = np.mean(opacity > 127)
            continue
        threshold = max(np.quantile(opacity, 1.0 - wanted), 16.0) if wanted > 0.0 else 128.0
        level[place + (3,)] = np.clip(opacity * (128.0 / threshold), 0, 255).astype(np.uint8)


def to_atlas(coordinates, materials, kinds):
    """From the axes of Blender, with v upwards, to the shared texture."""
    u, v = coordinates[:, 0], 1.0 - coordinates[:, 1]
    result = np.empty_like(coordinates)
    for index, kind in enumerate(kinds):
        left, top, width, height = ATLAS[kind]
        chosen = materials == index
        for axis, (values, start, size) in enumerate(((u, left, width), (v, top, height))):
            share = np.clip(values[chosen], 0.0, 1.0)
            result[chosen, axis] = (start + ATLAS_MARGIN + share * (size - 2 * ATLAS_MARGIN)) / ATLAS_SIZE
    return result


def main():
    parser = argparse.ArgumentParser(description="Makes the passengers of the game from Microsoft Rocketbox.")
    parser.add_argument("--only", nargs="*", help="names of Rocketbox, such as Female_Adult_01")
    parser.add_argument("--preview", type=Path, help="folder for images of the textures")
    arguments = parser.parse_args()
    known_names = {name for _, name, _, _ in PEOPLE}
    for name in arguments.only or []:
        if name not in known_names:
            parser.error(f"--only: {name} is not in the list, which holds {', '.join(sorted(known_names))}")
    people = [person for person in PEOPLE if not arguments.only or person[1] in arguments.only]

    print("downloading", flush=True)
    jobs, avatars, animations = [], [], {}
    with ThreadPoolExecutor(8) as pool:
        sources = pool.map(lambda person: download(f"{avatar_folder(*person[:2])}/Export/{person[1]}.fbx"), people)
        for (group, name, kind, is_child), source in zip(people, sources):
            if source is None:
                raise SystemExit(f"Rocketbox has no avatar {name}")
            extracted = DOWNLOADS / "extracted" / f"{name}.npz"
            avatars.append((group, name, kind, is_child, extracted))
            jobs.append({"kind": "avatar", "source": str(source), "output": str(extracted), "triangles": TRIANGLES})

        def find_animation(file_name):
            return next(filter(None, (download(f"Assets/Animations/{folder}/{file_name}") for folder in ANIMATION_FOLDERS)), None)

        wanted = [(f"{prefix}_{ours}", f"{prefix}_{theirs}.max.fbx") for prefix in "fm" for ours, theirs in ANIMATIONS.items()]
        for (ours, file_name), source in zip(wanted, pool.map(find_animation, [file for _, file in wanted])):
            if source is None:
                raise SystemExit(f"Rocketbox has no animation {file_name}")
            animations[ours] = DOWNLOADS / "extracted" / f"{ours}.npz"
            jobs.append({"kind": "animation", "source": str(source), "output": str(animations[ours]), "frame_step": FRAME_STEP})

    print("reading the FBX files with Blender", flush=True)
    (DOWNLOADS / "extracted").mkdir(parents=True, exist_ok=True)
    run_blender(jobs)

    OUTPUT.mkdir(parents=True, exist_ok=True)
    write_animations(OUTPUT / "animations.glb", animations, LONGEST_ANIMATION_SECONDS)
    for group, name, kind, _, extracted in avatars:
        folder = OUTPUT / name.lower()
        folder.mkdir(exist_ok=True)
        with np.load(extracted) as file:
            avatar = dict(file)
        materials = [str(material) for material in avatar["materials"]]
        kinds = [material_kind(material) for material in materials]
        hand_pose = animations[f"{kind[0].lower()}_stand_1"]
        sizes = write_person(folder / "model.glb", avatar, hand_pose, lambda uv, parts: to_atlas(uv, parts, kinds), len(TRIANGLES))
        prefix = materials[0].split("_")[0]
        # The slowest part by far.
        texture = folder / "person.painted"
        if arguments.only or arguments.preview or not texture.is_file():
            build_texture(avatar_folder(group, name), prefix, texture, arguments.preview)
        print(f"{name.lower()}: {' / '.join(map(str, sizes))} triangles", flush=True)

    entries = [
        f'        (name: "{name.lower()}", animations: {kind}, is_child: {str(is_child).lower()}),'
        for _, name, kind, is_child in PEOPLE
        if (OUTPUT / name.lower() / "model.glb").is_file()
    ]
    text = "// Made by assets/people/build_people.py.\n(\n    version: 1,\n    people: [\n" + "\n".join(entries) + "\n    ],\n)\n"
    (OUTPUT / "people.ron").write_text(text, encoding="utf-8", newline="\n")
    print(f"{len(entries)} persons in {OUTPUT}")


if __name__ == "__main__":
    main()
