# Packaging

Models, textures, sounds and terrain are in `content-packs/`, outside git. `tools/content_packs.py` turns them into archives, for backups and to move them to another computer, and `content/packs.json`, kept in git, says which archives this version of the game expects. The tool only needs Python 3.10 or later, and never uses the network.

| Command | Effect |
|---|---|
| `python tools/content_packs.py pack` | Writes the archives to `build/packs/` and updates `content/packs.json` |
| `python tools/content_packs.py check` | Lists what is missing or different in `content-packs/` |
| `python tools/content_packs.py install FOLDER` | Installs the archives of the manifest from a folder |
| `python tools/content_packs.py game` | Assembles a runnable game in `build/railer/` |
| `python tools/test_content_packs.py` | Self-check, in temporary folders |

A command that fails, or a `check` that finds a difference, ends with exit code 1.

## Archives

- One per pack: `materials`, `plants`, `sounds`, `structures`, `vehicles`, and one per folder of `content-packs/routes/`. The `cache`, `editor` and `replaced` folders are never archived.
- The same content always gives the same SHA-256: names are sorted, dates are fixed, and nothing is compressed, since the result of zlib depends on its version. Compression would save about a fifth.
- The version of a pack goes up by one when its content changes. The manifest gives the file name, version, size, SHA-256, changes since the previous version, and the hash of each file.
- An archive of 2 GiB or more is refused, and the manifest is left as it was. **`avignon_narbonne` is over that size**, so it cannot be packed yet: to be decided before a release.

Do not run `pack` while the editor or a script is writing in `content-packs/`: the archive would hold unfinished files.

## Releases

Players only get **Windows installers**, on GitHub Releases. They are made by hand: there is no continuous integration until it is needed. The archives are not published on their own.

1. Run `pack`, fix each `MISSING before publishing` line, and commit `content/packs.json`.
2. Build the game with `cargo build --release -p railer`, then run `game`. `build/railer/` then holds everything the player needs, licences and credits included.
3. Make the installer from that folder. **Its script is not written yet.** The game reads its content from its own folder and the editor writes routes there, so it has to be installed where the player can write.
4. Try the installer on a clean account, then upload it to a GitHub release, by hand.

## Installing the packs from archives

Put the archives in one folder, then run `install` on it. The hash is verified before anything is extracted, then the files go to a temporary folder that takes the place of the pack.

A pack that differs from the manifest is not touched, whether it was edited here or is simply an older version: the tool cannot tell them apart. `--replace` installs the new one and moves the old one to `content-packs/replaced/`.

## Game folder

`game` needs `target/release/railer.exe`, which it does not build, and all the packs of the manifest. It copies `content/`, the packs, `LICENSE.md`, the asset licences and an `ATTRIBUTIONS.md` made from `assets/*/LICENSE` and from the sources in each `route.ron`. The licences of the Rust libraries are copied from `THIRD_PARTY_LICENSES.md` at the root, if it exists.

Start `railer.exe` from its own folder, because it reads `content/` and `content-packs/` from the working directory. An existing `build/railer/` is never overwritten: the editor may have saved routes in it.
