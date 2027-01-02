# Packaging

Models, textures, sounds and terrain are in `content-packs/`, outside git. `tools/content_packs.py` turns them into archives, for backups and to move them to another computer, and `content/packs.json`, kept in git, says which archives this version of the game expects. The tool only needs Python 3.10 or later, and never uses the network.

| Command | Effect |
|---|---|
| `python tools/content_packs.py pack` | Writes the archives to `build/packs/` and updates `content/packs.json` |
| `python tools/content_packs.py check` | Lists what is missing or different in `content-packs/` |
| `python tools/content_packs.py install FOLDER` | Installs the archives of the manifest from a folder |
| `python tools/content_packs.py game` | Assembles a runnable game in `build/railer/` |
| `python tools/build_installer.py` | Makes the installer of `build/railer/` and the archives it downloads, in `build/release/` |
| `python tools/test_content_packs.py` | Self-check, in temporary folders |

A command that fails, or a `check` that finds a difference, ends with exit code 1.

## Archives

- One per pack: `cars`, `materials`, `people`, `plants`, `sounds`, `structures`, `vehicles`, and one per folder of `content-packs/routes/`. The `cache`, `editor` and `replaced` folders are never archived.
- The same content always gives the same SHA-256: names are sorted, dates are fixed, and nothing is compressed, since the result of zlib depends on its version. Compression would save about a fifth.
- The version of a pack goes up by one when its content changes. The manifest gives the file name, version, size, SHA-256, changes since the previous version, and the hash of each file.
- An archive of 2 GiB or more is refused, and the manifest is left as it was. **On 2027-01-02, `vehicles` holds 3.5 GB since the new trains: it has to be split before the next release.** The next ones are the route `avignon_narbonne`, 1.6 GB, and `structures`, 1.4 GB.

Do not run `pack` while the editor or a script is writing in `content-packs/`: the archive would hold unfinished files.

## Passengers and cars

Their models come from other projects, so they are made from the originals instead of being kept: about five minutes, with Blender 5.3 and the network. Without them, the platforms and the roads stay empty, and one line of the log says so. A second run keeps the textures that exist: delete the `person.painted` files to make them again.

```
uv run --with numpy --with pillow assets/people/build_people.py
uv run --with numpy --with pillow assets/cars/build_cars.py
```

## Releases

Players only get a **Windows installer**, on GitHub Releases, made by hand: there is no continuous integration until it is needed. They download one small file. It holds the program and `content/`, and downloads the content packs from the same release while it installs, since a file on GitHub must stay under 2 GiB.

It needs [Inno Setup](https://jrsoftware.org/isinfo.php) 6.7 or later: `winget install JRSoftware.InnoSetup --scope user`.

1. Set the version in `Cargo.toml` and in `examples/example_train/Cargo.toml`, date the changelog, and run `python tools/third_party_licenses.py`.
2. Run `pack`, fix each `MISSING before publishing` line, and commit `content/packs.json`.
3. Build the game with `cargo build --release -p railer`, then run `game`. `build/railer/` then holds what the player gets, licences and credits included. The lists of what is left out and of what goes in each archive are in `tools/content_packs.py` and `tools/build_installer.py`.
4. Run `python tools/build_installer.py --address http://127.0.0.1:8123`, serve `build/release/` there with `python -m http.server 8123 --bind 127.0.0.1`, then install, start the game and uninstall.
5. Run `python tools/build_installer.py --keep-archives`, which makes the installer again with the address of the release.
6. Tag `v<version>`, make a draft release with every file of `build/release/`, and publish it. The installer only works from then on: try it once more.

The game is installed in `%LOCALAPPDATA%\Programs\Railer` unless the player chooses another folder, since the editor writes routes there. Saves, settings and `railer.log` are in `%APPDATA%\Railer`, and stay when the game is uninstalled. The installer is not signed, so Windows warns that the publisher is unknown.

## Installing the packs from archives

Put the archives in one folder, then run `install` on it. The hash is verified before anything is extracted, then the files go to a temporary folder that takes the place of the pack.

A pack that differs from the manifest is not touched, whether it was edited here or is simply an older version: the tool cannot tell them apart. `--replace` installs the new one and moves the old one to `content-packs/replaced/`.

## Game folder

`game` needs `target/release/railer.exe`, which it does not build, and all the packs of the manifest. It copies `content/`, the packs, `LICENSE.md`, the asset licences and an `ATTRIBUTIONS.md` made from `assets/*/LICENSE` and from the sources in each `route.ron`. The licences of the Rust libraries are copied from `THIRD_PARTY_LICENSES.md` at the root, if it exists.

Start `railer.exe` from its own folder, because it reads `content/` and `content-packs/` from the working directory. An existing `build/railer/` is never overwritten: the editor may have saved routes in it.
