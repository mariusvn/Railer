# Signals: the targets

French lineside light signals: the target ("cible") with its lamps, hoods, back and feet. What carries them, the plates and the signs are described by the files of the other scripts of this folder.

No photo is stored in the project, and no drawing was copied.

## Axes and origin

Metres, in the glTF axes: **+Y** up, **+Z** towards the driver who obeys the signal, **+X** to their right.

The origin of a target is **under its feet, in the middle of its left column**. It goes on the `head` attachment of what carries it, without rotation. The black plate starts 0.10 m above the origin and its front is at Z = 0.20 (0.12 on the low signal). The middle of each glass is 12 mm in front.

`models.json` gives the exact values to the game: which target for which signal, the middle and the radius of each glass, the box, the nodes and the triangles of the three levels of detail. `build_heads.py` writes it from the scripts and the finished files.

## Which target for which signal

| Kind in `track.ron` | `shows_reduced_speed` | Target | Lamps from top to bottom |
|---|---|---|---|
| `Block` (sémaphore) | none | `head_a`, 3 lamps | `green`, `red_1`, `yellow_1` |
| `Block` | 30 or 60 | `head_h`, 9 lamps | as below; `red_2` and `white` are never lit |
| `ProtectedStop` (carré) | none | `head_c`, 5 lamps | `red_2`, `white`, `green`, `red_1`, `yellow_1` |
| `ProtectedStop` | 30 or 60 | `head_h`, 9 lamps | left column: `slow_1`, `red_2`, `white`, `green`, `red_1`, `yellow_1`; right column: `reminder_1`, `slow_2`, `reminder_2` |
| `Shunting` (carré violet) on a mast | - | `head_violet`, 3 places | `white`, closed place, `violet` |
| `Shunting` near the ground | - | `head_dwarf` | from left to right: `white`, `violet` |
| not used yet | - | `head_f`, 7 lamps | left column: `slow_1` and the five of `head_c`; right column: `slow_2`. For a signal that announces a reduced speed and never reminds it |

- 30 and 60 use the same lamps: steady for 30, flashing for 60.
- `red_1` alone is the sémaphore. The carré is `red_1` and `red_2`.
- `eyelet` is a small lamp on a square plate of its own, at the lower left of `head_c`, `head_f` and `head_h`. On some photos it stands on the right.
- On the real line a place without use is closed by a black plate. `head_h` on a `Block` signal keeps its `red_2` and `white` glasses instead of these plates.

Every lamp is a node and a material `lamp_<name>`, a dark glass: the game draws the light in front of it.

## Sources

Dimensions and positions:

| Link | What it gives |
|---|---|
| [La signalisation ferroviaire, R. Rétiveau, 1987](https://lafibre.info/images/doc/198710_la_signalisation_ferroviaire_roger_retiveau.pdf), figures 1.4 and 1.5 | Dimensioned shapes of the targets, colour of each place, height of the lamps above the rails |
| Same book, figures 1.3 and 1.155 | Two photos of low violet signals, with their plates |
| [Signal head shapes, OpenStreetMap wiki](https://wiki.openstreetmap.org/wiki/FR:Key:railway:signal:main:shape), after the SNCF document IN 0544 | Outer size of the targets A, C, F and H |
| [S1A, Signalisation au sol, IN 1482, 2005](https://www.jonroma.net/media/rail/opdocs/world/france/S%201%20A%20I-%20Signalisation%20au%20sol.pdf), articles 220 to 222, 302 and 303 | Meaning of the lamps, eyelet, steady 30 and flashing 60, low signals |

Photos, all on Wikimedia Commons:

| Link | What it shows |
|---|---|
| [Sémaphore, plate Nf](https://commons.wikimedia.org/wiki/File:Signalisation_SNCF_par_Cramos_sémaphore_BAL_sur_Nf.jpg) | Target C under a gantry, straight on: main source for the hoods, the white line, the screws and the eyelet |
| [Luminous carré violet](https://commons.wikimedia.org/wiki/File:Luminous_carré_violet.jpg) | Target C from the front left, its feet, its folded sides, the eyelet close up |
| [Signal sncf carre](https://commons.wikimedia.org/wiki/File:Signal_sncf_carre.jpg), [avertissement](https://commons.wikimedia.org/wiki/File:Signal_sncf_avertissement.jpg) | Target H, two aspects |
| [Montpellier Saint-Roch 566](https://commons.wikimedia.org/wiki/File:S01_566_Bf_Montpellier_Saint-Roch.jpg), [570](https://commons.wikimedia.org/wiki/File:S01_570_Bf_Montpellier_Saint-Roch,_Richtung_Südwest.jpg) | Targets C and H on this very line |
| [Crocodile Chagny](https://commons.wikimedia.org/wiki/File:Crocodile_Chagny_(71).JPG) | Back of a target: open, deeper at its foot, lamp cases |
| [Gare de Genlis Carré](https://commons.wikimedia.org/wiki/File:Gare_de_Genlis_Carré.jpg) | Side: slanted back, length of the hoods |
| [Chambéry - Aix-les-Bains](https://commons.wikimedia.org/wiki/File:Signaux_en_IPCS_entre_Chambéry_et_Aix-les-Bains_(septembre_2026).JPG) | Two targets A on their masts |
| [Cosne-sur-Loire](https://commons.wikimedia.org/wiki/File:Voie_libre,_canton,_gare_de_Cosne-sur-Loire_(1).jpg) | Eyelet on the lower left, green lit in the third place |

| Dimension | Value | Status |
|---|---|---|
| Targets A, C, F, H | 0.60 x 1.06, 0.60 x 1.50, 1.20 x 1.72, 1.20 x 2.02 m | confirmed |
| Between two lamps of a column | 0.22 m; 0.30 m on the right column of H | confirmed |
| Lowest lamp above the bottom edge | 0.32 m | confirmed |
| Between the two columns | 0.60 m | confirmed |
| Order of the colours | table above | confirmed by the drawing and by the photos of C and H |
| `yellow_1` above the rails | 3.585 m for A, 3.67 m for the others; 5.445 and 5.53 m on high masts | confirmed |
| Visible glass | radius 0.08 m | estimated on photos, 0.085 m on the drawing |
| White line | 30 mm wide, 30 mm from the edge | estimated, photos and drawing |
| Hoods | 0.22 m long above the glass | estimated, side photo |
| Depth of the sides | 0.11 m at the top, 0.34 m at the foot | estimated, rear and side photos |
| Eyelet | plate 0.30 m, 0.48 m left of the column, 0.20 m above the feet | measured on the 0.60 m target of the photos |
| Low signal | 0.76 x 0.37 m, lamps 0.26 m apart | estimated from its photos and its plates |

Not found: the back of the low signal, and a dimensioned drawing of it. Its case is plain. The lamp cases and their cables follow one rear photo, taken from the side.

## Finish

The black sheets, the white line and the hoods of the full detail share one painted texture per target, `<name>_painted.painted` beside the models, 1024 x 1024, 2.8 MB: faded paint, runs of dirty water under the hoods, dust above them, dirt in the corners, worn edges. The two reduced levels keep plain materials of the same average colour. Rows in `content/surfaces.ron` add the grain of the paint.

## Rebuilding

From the project root, about 4 minutes. Needs Blender 5.3, TextureCraft, NumPy, Pillow and the NVIDIA Texture Tools (`nvcompress` in the PATH). Everything that uses the GPU runs with Vulkan.

```powershell
python assets/cad/signals/build_heads.py
```

It writes `build/signals/structures/signals/`, and the entries of the targets in `models.json`. With names of targets it only does these; with `--plain` it leaves the paint. The working files, among them a `.tcraft` project per target that TextureCraft opens, stay in `build/signals/painting/`.

| Script | What it does |
|---|---|
| `signal_shapes.py` | Materials and shapes shared by all the signals |
| `signal_heads.py` | Shape of the targets at three levels of detail |
| `signal_unwrap.py` | Texture coordinates of the painted sheets, in Blender |
| `signal_paint.py` | Masks from the shape, layers and export in TextureCraft |
| `build_heads.py` | Runs everything and fills `models.json` |
