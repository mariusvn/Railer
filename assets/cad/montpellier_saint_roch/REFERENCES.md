# Montpellier Saint-Roch: references

Eight models describe the station as it was around 2024. No photo is stored in the project. Object numbers are those of `docs/survey/baillargues-vic-mireval.md`.

| Model | What it is | Survey |
|---|---|---|
| `montpellier_station` | 19th century front, glazed storey above it, arcades of platform A, low offices towards the Pont de Lattes | O44 |
| `montpellier_slab` | Deck over the tracks with its ceiling, pillars, openings and portals | O42 |
| `montpellier_concourse` | Glazed vault and rows of shops on the deck | O43 |
| `montpellier_platform_equipment` | Stairs, lifts, old iron canopy, signs, lamps lit by day | O42 |
| `montpellier_street_bridge` | Pont de Sète and its stairs to the platforms | O47 |
| `montpellier_walkway` | Raised walkway beside platform A | O45 |
| `montpellier_car_park` | Saint-Roch car park | O46 |
| `montpellier_covered_section` | Covered section, both portals | O39 |

The perforated girders over the south end of the platforms (O48) are left to the catenary of the engine.

## Placing the models

**All share one origin and one heading.** Give them the same position, height and heading.

- **Origin**: Lambert-93 **771100.0, 6278800.0**, WGS84 43.6046862 N, 3.8803770 E, plane of the route **10526.23, 16083.35**.
- **+X** runs along the platforms towards Sète: grid heading 224.8°.
- **+Z** points to the town: grid heading 314.8°, heading in the plane of the route **315.35°**.
- **Y = 0 is the top of the rail, 26.35 m NGF** [estimated: 0.55 m under the platforms, which the LiDAR gives at 26.9]. Put the models at the rail level of the laid track.

BD TOPO buildings to remove: `BATIMENT0000000335254664`, `BATIMENT0000000335254661`, `BATIMENT0000000335254662`, `BATIMENT0000000335254663`, `BATIMENT0000000211117486`, `BATIMENT0000000211117496`, `BATIMENT0000000211117497`, `BATIMENT0000000211117498`, `BATIMENT0000002000330683`, and `BATIMENT0000002000330694` for the car park.

### Platforms

The engine makes them. Edges measured on the LiDAR, in Z, where the sky is open. The pillars, stairs and lifts must stand on them.

| Platform | North of the slab (X -105) | Through the openings | South of the bridge (X 165) |
|---|---|---|---|
| A | -20.9 | -20.6 | -19.6 |
| First island, B and C | -28.2 to -35.2 | -27.9 to about -35.3 | -27.1 to -34.0 |
| Second island, D and E | -42.5 to -46.8 | about -42.3 to -47.8 | -41.3 to -46.8 |

Middle of the pillars: Z -17.6 (A, only for X above 28), -32.7 and -45.0. Under the slab the wires hang close to the ceiling, on short supports: no catenary mast from X -90 to 160.

### Covered section

- Between X -457 and X -217, KP 76.50 to 76.77, the ground is at the level of the rails and the box stands **above** the streets: lay a normal track there, not a tunnel, or the natural ground would cover the rails.
- The ground is above the box from KP 76.376 to 76.50, and from KP 76.77 to 76.817: tunnel there.

## Photos

**Photos provided by the user, not published**, nine pictures. They are the main reference for the slab, its ceiling, pillars, stairs, signs and light, for the north gable and for the arcade in the open air.

Others, on Wikimedia Commons, CC BY-SA unless noted, opened once. Our tools no longer request that site.

| File | What it shows |
|---|---|
| Montpellier (34) Gare de Montpellier-Saint-Roch 336 to 339, 2024 | Front, clock, wings, vault behind |
| Gare Saint Roch - Montpellier (FR34) - 2021-07-12 - 1 to 5 | Front straight on: count of the columns and arches, main scale. Wing in perspective, glazed storey |
| Gare de Montpellier-Saint-Roch (juin 2019) | Portico from the side: columns, shop windows |
| Montpellier - Gare de Montpellier-Saint-Roch (29761383112), (29875013145), (29792133211), (29875019875), CC BY 2.0 | North pit and slab edge, walkway, gables of the vault |
| Gare de Montpellier-St-Roch depuis la voie B (2018) | Cab view under the slab, towards Sète |
| Montpellier trein 2015 01 to 05 | Iron canopy, beams of the ceiling, stairs of the bridge, south portal |
| TGV Réseau Carmillon InOui 550 24-09-2020 (2) | North portal, screens over the wires |
| 091107 Montpellier IMG 9152 | South portal and both stairs, 2009 |
| Flickr - IngolfBLN - Montpellier - Gare de Saint-Roch 10 to 17, 2012 | Under the slab before the works: arcade, pitch of the beams |
| S01 566, AVE in Montpellier-Saint-Roch 2019 | Mouths of the covered section, portals |
| Montpellier - Parking Saint-Roch (29247787924) | Car park: storeys, open end |

## Dimensions

| Dimension | Value | Status |
|---|---|---|
| Outlines and heights of all roofs, decks and openings | see the scripts | measured, IGN LiDAR HD, about 0.3 m |
| Vault | 195 m long, 13 m wide at the roofs, ridge 19.5 m above rail | measured. Width at the floor from photos |
| Portico | **8 columns**, 3.26 m apart, 9 arches behind | counted on three photos. The survey says ten |
| Wings | 9 bays each, 3.26 m | counted in part, length measured |
| Mouldings, joinery, carved attic, clock | see the script | estimated from photos |
| Clearance under the slab | 5.75 m over the tracks | raised: the contact wire of the game is at 5.5 m. The real wires are lower |
| Ceiling | round ribs that touch, every 0.52 m; deep beams every 1.5 m over tracks C to F north of X 0 | types from photos, pitch and limit between them estimated |
| Pillars | every 6 m or so, 1.24 x 1.2 m, nearer to track C on the first island | place across the platform from a photo, spacing estimated |
| Stairs | casings of 12 m with a landing, through the openings | type from photos. One seen at X -42 to -54, the five others placed by likeness |
| Lifts, cabinets, clocks, brackets, position letters | see the script | types from photos, places estimated. The order of the letters is right, their exact X is not known |
| Iron canopy | X -34 to -18, second island | from one photo, place estimated |
| Blind arcade in the open air | X -139 to -90, one arch every 2 m | from one small photo, about 20 % |
| Arcade towards the street, X 18 to 124 | pillars every 4.2 m, grilles, one stair | type from a photo, spacing estimated |
| Inside of the covered section | plain box, 12.8 m wide | outside measured, inside assumed |

## Rights and simplifications

- The 2014 vault, its shops and the car park are recent works. Only the outline, places and heights are kept: even cushions, plain gables without lettering, plain panels on the car park. Do not bring them closer to the photos.
- No brand or shop sign. "GARE DE MONTPELLIER SAINT-ROCH" on the old building is kept, without the logo.
- Hanging panels have no text, except the position letters. The clocks show dashes: a fixed hour would be wrong.
- The carved attic is simplified.

## Rebuilding

From the project root. The names after `--expect` are those of the nodes, printed at the end of each build.

```powershell
$blender = "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe"
& $blender --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/montpellier_saint_roch/montpellier_slab.py --model montpellier_slab --output build/montpellier_slab/model.glb --max-triangles 90000 --expect slab_north_square
```

| Model | Script | `--max-triangles` | Painted materials |
|---|---|---|---|
| `montpellier_station` | `montpellier_station.py` | 72000 | `montpellier_stone_painted`, 4096: `white_limestone carved_white_limestone render_pale_cream` |
| `montpellier_slab` | `montpellier_slab.py` | 90000 | `station_concrete_painted tile=8`, `soffit_concrete_painted tile=9` |
| `montpellier_concourse` | `montpellier_concourse.py` | 60000 | none |
| `montpellier_platform_equipment` | `montpellier_platform_equipment.py` | 90000 | none |
| `montpellier_street_bridge` | `montpellier_street_bridge.py` | 40000 | `station_concrete_painted tile=8` |
| `montpellier_walkway`, `montpellier_car_park`, `montpellier_covered_section` | `montpellier_surroundings.py` | 9000, 16000, 16000 | covered section: the same two as the slab |

Then the textures, see the top of each script in `assets/cad/structure_paint`:

- unique: `unwrap_structure.py MODEL.glb NAME PIXELS FOLDER MATERIAL...`, then `paint_structure.py NAME PIXELS FOLDER OUTPUT GROUND` with 0.45 for the ground;
- repeating: `paint_tile.py NAME 1024 FOLDER OUTPUT`, then `unwrap_structure.py MODEL.glb NAME tile=METRES FOLDER MATERIAL`.
