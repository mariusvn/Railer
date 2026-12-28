# Survey: Baillargues - Lunel - Nîmes

Desk survey made on 28 December 2026 from open data and photos. Nobody went on site. It continues `baillargues-vic-mireval.md` towards Nîmes.

**Conventions**

- **[C]** confirmed, source given. **[E]** estimated, method given. **[?]** unknown.
- *Left / right*: seen by a driver running **towards Nîmes**. **V2 is on the left, V1 on the right.** This is the mirror of the other two surveys.
- *Nîmes end / Montpellier end*: the Nîmes end has the lower KP.
- *Track heading*: heading of the track **towards Sète**, clockwise from north, as in the other surveys.
- *KP*: kilometre point of line 810000, from the SNCF line shape calibrated on the SNCF station KPs. Error about 15 m.
- *NGF*: height above sea level.
- *Rail level*: ground or deck between the rails on the LiDAR, about 0.1 to 0.2 m below the rail head.
- "Route plane" uses the projection of `route.ron` (centre 43.46 N, 3.75 E).
- Methods: **BDT** IGN BD TOPO, **ORT** IGN orthophoto straightened along the track, **LID** IGN LiDAR HD, **OSM** OpenStreetMap.

## Read this first

1. **Nîmes station and the line through the city are on a viaduct**, about 1.56 km of masonry arches, low: rails 5.5 to 7.8 m above the ground.
2. **The front of Nîmes station faces left** (Avenue Feuchères). Its "train shed" is seven concrete barrel shells, not an iron hall. Five tracks, two islands.
3. **Saint-Brès-Mudaison and Aigues-Vives closed in December 2011.** Nothing is left of Bernis.
4. **The high-speed line crosses over this line twice**, KP 60.41 and 49.97.
5. **Four other long viaducts**: Gallargues-La Cubelle 266 m, Rhôny 128 m, Vidourle 108 m, Saint-Brès 100 m.
6. Five level crossings, no tunnel. The A9 runs alongside on the left from KP 40 to 35.

## Modelling priorities

P1 is the first 15 % of the objects. The scale is the one of `sete-narbonne.md`. The last column of both object tables (station objects in section 2, section 3) gives it.

| Priority | What | How | Count |
|---|---|---|---|
| **P1** | Identifies the line: Nîmes station and its viaduct, main station buildings, big viaducts, the high-speed line crossings | Own model from photos, fine detail | 17 |
| **P2** | Other stations, strong landmarks, what is seen from a platform | Own model from photos, medium detail | 23 |
| **P3** | Close to the track or on the skyline and noticed: level crossings, canals, water towers, churches | Shared kit set to the real size, colours from photos | 19 |
| **P4** | Ordinary: road and rail bridges, remains of closed halts | Shared kit set to the real size | 39 |
| **P5** | Barely seen: small culverts and streams, distant or side objects | Generic piece | 18 |

116 objects in all. The ranking is a judgement from the survey, not a measure.

## 1. The section

| Item | Value | Status |
|---|---|---|
| Line | 810000, Tarascon - Sète-Ville, two tracks | [C] SNCF |
| Stations, from Baillargues | Baillargues KP 64.254, Valergues-Lansargues 59.416, Lunel-Viel 56.558, Lunel 53.478, Gallargues 48.098, Vergèze-Codognan 43.423, Uchaud 38.872, Milhaud 34.353, Saint-Césaire 30.919, Nîmes 27.150 | [C] SNCF station list |
| Closed or freight only | Saint-Brès-Mudaison 62.369 (closed 2011), Aigues-Vives 45.936 (closed 2011), Saint-Césaire yard 31.130 | [C] SNCF station list |
| Length | Baillargues to Nîmes **37.10 km** | [C] KP difference |
| Electrification, signalling | 1500 V DC, automatic colour-light block, KVB, GSM-R | [C] SNCF, as for the rest of the line |
| Speed | 160 km/h; 60 through Nîmes station and its throat, about KP 26.4 to 27.6 | [C] SNCF for the maximum, [C] OSM for the 60 |
| Tunnels | None | [C] SNCF 2018 list has none here |
| Level crossings | PN 26 (56.525), PN 25 (55.607), PN 23 (54.210), PN 19 (45.977), PN 18 (44.183) | [C] SNCF |

### Gradients

[E] From the LiDAR ground on the axis of the line every 20 m, 220 m running median, straight lines within about 0.6 m. `+` climbs **towards Nîmes**. SNCF gives V2 values from KP 46.35 to 52.76 only (0.3 to 2.9 ‰, 4.0 from 51.47 to 51.63, all climbing towards Nîmes): use them there, the LiDAR agrees within the method.

| KP (as driven) | Ground, NGF | ‰ |
|---|---|---|
| 64.3 - 62.3 | 25.3 to 21.7 | -1.7 |
| 62.3 - 62.0 | 21.7 to 21.2 | about 0, the ground drops to 16.6 under the line (water or road), ignored |
| 62.0 - 59.3 | 21.2 to 19.1 | -0.8 |
| 59.3 - 56.8 | 19.1 to 15.3 | -1.5 |
| 56.8 - 53.9 | 15.3 to 10.7 | -1.6 |
| 53.9 - 52.6 | 10.7 to 12.4 | +1.3 |
| 52.6 - 51.8 | 12.4 | 0 |
| 51.8 - 50.0 | 12.4 to 17.6 | +2.9 |
| 50.0 - 47.3 | 17.6 to 20.4 | +1.0, the Vidourle viaduct rail at about 18.5 |
| 47.3 - 45.5 | 20.4 to 20.1 | about 0 (19.2 to 20.4) |
| 45.5 - 40.1 | 20.1 to 26.0 | +1.1 |
| 40.1 - 39.2 | 26.0 to 26.7 | about 0, dip to 25.1 at 39.6 |
| 39.2 - 35.7 | 26.7 to 29.7 | +0.9 |
| 35.7 - 31.4 | 29.7 to 37.2 | +1.7 |
| 31.4 - 28.7 | 37.2 to 43.3 | **+2.3** |
| 28.7 - 27.8 | 43.3 to 45.2 | +2.2 |
| 27.8 - 27.15 | deck 45.5 to 46.8 | [E] LiDAR **surface** model: the ground model falls to the street, about 39 NGF. Check |

### Curves

[C] SNCF curve file of September 2018, track V1. Circular radii only. Directions are those seen **towards Nîmes**.

| KP (from - to, as driven) | Direction | Radius |
|---|---|---|
| 64.300 - 58.476 | | straight |
| 58.476 - 57.856 | right | 1851 m |
| 57.856 - 56.493 | | straight |
| 56.493 - 55.103 | right | 2778, 12500, 2381, 1923 m |
| 55.103 - 55.003 | | straight |
| 55.003 - 54.683 | right | 1515 m |
| 54.673 - 51.393 | left | 2083, 1471, 2778, 1282, 2272, 1470, 1851 m |
| 51.393 - 50.316 | | straight |
| 50.316 - 49.376 | right | 1851 m |
| 49.376 - 48.682 | | straight |
| 48.682 - 47.872 | right | 2778 m |
| 47.872 - 46.223 | | straight |
| 46.223 - 45.993 | left | 10000 m |
| 45.993 - 45.793 | | straight |
| 45.793 - 45.473 | left | 6250, 7143, 12500 m |
| 45.473 - 43.797 | | straight |
| 43.797 - 42.807 | right | 1316 m |
| 42.807 - 42.110 | | straight |
| 42.110 - 41.150 | left | 1389 m |
| 41.150 - 40.383 | | straight |
| 40.383 - 39.758 | left | 1388, 1162 m |
| 39.758 - 39.003 | right | 1388 m |
| 39.003 - 38.913 | | straight |
| 38.913 - 37.749 | left | 1315 m |
| 37.749 - 36.963 | right | 1087, 1388 m |
| 36.963 - 36.033 | | straight |
| 36.033 - 35.793 | right | 3333 m |
| 35.793 - 34.191 | | straight |
| 34.191 - 33.211 | left | 2777 m |
| 33.211 - 32.152 | | straight |
| 32.152 - 30.742 | right | 2941, 2632, 3125 m |
| 30.742 - 29.915 | | straight |
| 29.915 - 29.125 | right | 1785, 1470 m |
| 29.125 - 28.225 | left | 1785 m |
| 28.225 - 27.605 | | straight |
| 27.605 - 27.455 | left | 1515 m |
| 27.455 - 27.366 | | straight |
| 27.366 - 27.255 | left | 1136 m |
| 27.255 - 27.150 | | straight |

### Switches and other tracks

[C] SNCF track shapes, KPs of both ends.

| Where | Tracks and switches (KP) |
|---|---|
| Valergues to Lunel-Viel | J0557 to J0559 (55.758 - 56.038), 1BIS (54.185 - 55.237), J0541, J0538 (53.856 - 54.184) |
| Lunel | A (53.017 - 53.833), 2BIS (53.008 - 54.102), J0526, J0527 (52.656 - 52.881) |
| Open line | J0426 (42.679 - 42.762), J0408 (40.858 - 40.934) |
| Saint-Césaire | 2BIS (31.563 - 32.631), J0316 (31.665 - 31.820), J0305, J0306 (30.520 - 30.728) |
| Nîmes | J0274, J0274A, J0275 (27.402 - 27.667); C, E, 1F (26.849 - 27.481); J0263, J0264, J0268 (26.351 - 26.928) |

### Signals

[C] SNCF copy of September 2018: 270 records between KP 26.0 and 64.3, of which 52 carrés, 14 A, 19 S, 18 fixed TIV, 10 Z. Signals changed since 2018 (works for the high-speed bypass, opened in December 2017, should be in) are not known.

## 2. Stations

| Station | KP | State | Building | Shelters | Link between platforms |
|---|---|---|---|---|---|
| Saint-Brès-Mudaison | 62.369 | closed 2011 | wing only | 1 old | none |
| Valergues-Lansargues | 59.416 | halt | [?] | [?] | metal footbridge |
| Lunel-Viel | 56.558 | halt | yes | [?] | level crossing |
| Lunel | 53.478 | staffed | 2009 | 2 canopies | subway |
| Gallargues | 48.098 | halt | former, town hall room | 2 | foot crossing |
| Aigues-Vives | 45.936 | closed 2011 | gone | [?] | none found |
| Vergèze-Codognan | 43.423 | staffed | yes | 2 | subway, lifts [?] |
| Uchaud | 38.872 | halt | no | 2 | road bridge |
| Bernis | [?] | nothing left | - | - | - |
| Milhaud | 34.353 | halt | yes | 2 | [?] |
| Saint-Césaire | 30.919 | halt, junction | yes | small | foot crossing |
| Nîmes-Centre | 27.150 | main station | yes | canopies, shed | passages under the tracks |

KP of the stations [C, SNCF station list]. Nîmes-Pont-du-Gard is on another line.

### 2.1 Saint-Brès-Mudaison, KP 62.369 (closed)

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks; low remains of two platforms | [E, LID] |
| Platform length | about 110 m, KP 62.32 to 62.43 | [E, LID] |
| Platform width | about 2 to 3 m | [E, LID] |
| Platform height | 0.45 to 0.55 m above rail ground, overgrown. Rail 22.0 NGF | [E, LID] |
| Link | none | [E, ORT] |

- Left: the remaining wing of the building (main block demolished), small, tiled roof. Right: the old platform shelter, red tiles [C, Wikipedia 2016; BDT; ORT].
- Surroundings: left, the N113 right beside the track, rising to cross it at KP 62.10 to 62.23 (the line is on bridges there), a works yard, a row of big plane trees; right, open fields and a thin line of bushes.
- Old postcard: two-storey white building with a two-pitch roof, gable to the track. Demolished part, for a period scene only.

### 2.2 Valergues-Lansargues, KP 59.416

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 side platforms | [C] OSM, ORT |
| Platform length | about **130 m**, KP 59.373 to 59.504, both sides. Not in the SNCF list | [C, OSM; checked on LID] |
| Platform width | about 3 m | [E, ORT, LID] |
| Platform height | about 0.5 m above rail ground. Rail 18.7 NGF | [E, LID] |
| Link | metal footbridge with stair towers, KP 59.43 | [C] SNCF, OSM. Height [?]: the LiDAR does not show it |

- Shelters: OSM has none; [?].
- A house in a walled yard stands left at KP 59.36, 19 x 6 m [C, BDT]. Whether it was the station building is [?].
- Surroundings: left, road with a junction, gravel yard, houses, a line of trees from KP 59.47; right, a tall reed hedge and trees, car park at KP 59.38, houses of the village behind, a dense clump of big trees at KP 59.35.

### 2.3 Lunel-Viel, KP 56.558

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 side platforms | [C] SNCF, photos |
| Platform length | SNCF: 150 m V1 (56.531 to 56.681), 155 m V2 (56.528 to 56.683). OSM: about 125 m (56.539 to 56.665) | conflict. Use SNCF |
| Platform width | 3 to 4 m | [E, LID] |
| Platform height | **low to medium**, 0.4 m left, 0.5 m right above rail ground. Rail 15.1 NGF | [E, LID] |
| Link | level crossing PN 26 at the Nîmes end, KP 56.53 | [C] SNCF, OSM |

- **Building**, right side, KP 56.566: about 10 x 10 m, two storeys, ridge 10 m above rail [C, BDT]. Grey-ochre render, stone corners and surrounds, **two bays**, first-floor windows with pale blue shutters, round-headed ground openings (one an open waiting room, one blind), tiled hipped roof with a moulded cornice, blue "LUNEL VIEL" plate [C, photo 2013].
- Platforms: pale gravelly surface with a yellow line, little furniture, riveted lattice catenary masts, rubble stone wall behind the left platform [C, photo 2013].
- Surroundings: houses very close on both sides, big plane trees on the right, road bridge Rue de la Mutualité at KP 56.767.

### 2.4 Lunel, KP 53.478

| Item | Value | Status |
|---|---|---|
| Tracks | V1, V2, track 2bis on the left, track A on the right by the building, yard tracks on the left | [C] OSM, Wikipedia |
| Platforms | **2 islands**: platform 1 between V1 and A, platform 2 between V2 and 2bis. A third one along the building is unused | [C] Wikipedia, OSM |
| Platform length | SNCF: **400 m**, KP 53.277 to 53.677. OSM: 333 m (53.361 to 53.694). LiDAR raised part: 53.345 to 53.615 | conflict |
| Platform width | platform 1 about 6 m, platform 2 about 5 m | [E, LID] |
| Platform height | 0.65 to 0.8 m above rail ground. Rail 10.9 NGF, platforms 11.6 | [E, LID] |
| Link | foot subway, KP 53.471, painted walls, lit ramps | [C] SNCF, OSM, photo 2024 |

- **Building**, right side: opened 6 October 2009 [C, Wikipedia], 86 x 15 m, one storey, roof 7.5 m above rail [C, BDT].
- **Canopies**: one per island, KP 53.467 to 53.500, 32.5 m long, roof 4.1 m above rail [E, OSM, LID]. Older flat concrete model: cream beam with **"LUNEL" in raised letters** on the end, slim square columns with dark rings, clock, subway stairs under it [C, photo 2009].
- Furniture: round-headed double lamps on tall posts, stop boards "8 V", benches, dark asphalt with yellow line [C, photos 2013].
- Surroundings: right, forecourt, bus station with a long wavy kerb (KP 53.58 to 53.70), town houses; left, yard with disused sidings, a long shed with scalloped roof (photo 2009, today [?]), large car park, trees. Road under the line at KP 53.55 (Avenue Louis Abric).

### 2.5 Gallargues, KP 48.098

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 side platforms | [C] SNCF, ORT |
| Platform length | **120 m**, KP 48.001 to 48.121 (SNCF, V2); OSM 48.012 to 48.133 | [C] |
| Platform width | left about 3.5 m, right about 4 m | [E, LID] |
| Platform height | left 0.55 m, right 0.35 m above rail ground. Rail 19.6 NGF | [E, LID]. Cant [?] |
| Link | planked foot crossing at KP 48.117 | [C] OSM, photo |

- **Former building**, left, KP 48.116: long wing **perpendicular to the track**, gable about 4 m from the platform, two storeys, pale stone and render, rusticated corners, cornice, red brick chimneys, tiled roof; now a municipal hall (works 2019-2024) [C, Wikipedia, BDT, photo 2013]. Green mesh fence in front.
- Shelters: small white rounded concrete boxes with a dark base, one per platform, KP 48.094 [C, photo 2013]. Blue name boards on two blue posts.
- Surroundings: left, big plane trees and pines, village houses, road; right, waste ground and trees, works with **four silos** at KP 48.15. Rail bridge over a road at KP 48.202. The line from Sommières used to join here (removed).

### 2.6 Aigues-Vives, KP 45.936 (closed)

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 disused side platforms | [C] Wikipedia, LID |
| Platform length | about 165 m, KP 45.815 to 45.98 | [E, LID] |
| Platform width | 3 to 4 m | [E, LID] |
| Platform height | 0.5 m above rail ground. Rail 20.0 NGF | [E, LID] |
| Link | level crossing PN 19 at the Montpellier end, KP 45.985 | [C] OSM |

- The old two-storey building is gone [C, Wikipedia]. In 2013 there was one small shelter per platform (left: flat canopy on a box; right: white concrete box) and grey lamp posts; today [?], not seen on the orthophoto.
- Surroundings: left, a large factory with white sheds and tanks from KP 45.79 to 45.99, a water basin beyond the crossing; right, a house by the crossing, fields and vines. A disused industrial spur left of the line (KP 45.53 to 45.99).

### 2.7 Vergèze-Codognan, KP 43.423

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 side platforms, on a gentle curve | [C] SNCF, ORT |
| Platform length | **228 m**, KP 43.340 to 43.568 (SNCF, V2); OSM 43.329 to 43.555 | [C] |
| Platform width | left about 3.5 m, right about 3 m | [E, LID] |
| Platform height | 0.8 m left, 0.4 m right above rail ground. Rail 22.3 NGF | [E, LID]. Cant [?] |
| Link | foot subway, KP 43.401; stairs at the road bridge; lifts of the 2024 interchange | [C] SNCF, OSM, Wikipedia. Lift positions [?] |

- **Building**, left, KP 43.433, rebuilt about 1871, renovated mid-2000s [C, Wikipedia]: 20 x 8 m, two storeys, **bright ochre render**, white rusticated corners and window surrounds, red tiled hipped roof with brick chimneys, **glazed marquise on brackets** along the ground floor on the track side [C, photos 2013, BDT].
- A long narrow shelter (20 x 1.7 m) on the left platform and a small glass one (5.5 x 1.8 m) on the right [C, OSM].
- Furniture: galvanised railings, grey lamp posts with one flat head, sign boards on steel posts, white edge and yellow line.
- **Road bridge** (Avenue de Camargue, with a footway deck) at the Montpellier end, KP 43.558.
- Surroundings: village houses on both sides, street along each platform, tall cypresses; 2024 car park (329 places) left beyond the bridge [C, Wikipedia].

### 2.8 Uchaud, KP 38.872

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 side platforms, no building | [C] SNCF, ORT, photo |
| Platform length | SNCF: 116 m V1 (38.825 to 38.941), 86 m V2 (38.825 to 38.911). OSM about 80 m | conflict |
| Platform width | about 3 m on the photo | [E, photo, ORT] |
| Platform height | 0.5 to 0.6 m above rail ground. Rail 26.8 NGF | [E, LID] |
| Link | road bridge D107 with a footway at the Nîmes end, KP 38.826 | [C] SNCF footbridge, OSM |

- Two small shelters, KP 38.879, with **blue frames** carrying the name board; lamp posts with flat heads; gravelly surface with a yellow line; welded mesh fence (photo 2013).
- Surroundings: right, gravel car park the whole length, then houses; left, waste ground, a retaining wall and road climbing to the bridge, new houses from KP 38.93. Shallow cutting at the bridge.

### 2.9 Bernis

Nothing to model (see above). Opening and closing dates [?]. Motorway A9 runs about 40 m left of the line from KP 36.3 to 37.0, road D14 bridge at KP 36.528.

### 2.10 Milhaud, KP 34.353

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 side platforms | [C] SNCF, photos |
| Platform length | **126 m**, KP 34.284 to 34.410 | [C] SNCF |
| Platform width | left about 4 m, right about 3 m | [E, LID] |
| Platform height | 0.5 m above rail ground. Rail 31.7 NGF | [E, LID] |
| Link | not found; the road bridge at KP 34.25 is nearest | [?] |

- **Building**, right, KP 34.366: two storeys, **pink-salmon render** with cream corners, tiled roof, ridge 9.3 m above rail; a lower cream annex with a thick flat concrete canopy on the platform. Disused look, openings boarded [C, photos 2013, BDT].
- Shelters small; blue name frames; curved lamp posts; lattice catenary masts.
- Surroundings: left, street along the platform with a fence, new houses; right, large trees and pines behind the building, lane. Road bridge at the Nîmes end.

### 2.11 Saint-Césaire, KP 30.919

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | V1, V2, branch to Le Grau-du-Roi (leaves on the right), sidings on both sides at the Montpellier end; 3 platforms, one on the branch | [C] Wikipedia, OSM |
| Platform length | V1 **160 m** (30.876 to 31.036), V2 **140 m** (30.833 to 30.973): staggered. Branch platform about KP 31.01 to 31.29 | [C] SNCF, OSM |
| Platform width | left about 4 m, right about 2 m | [E, LID] |
| Platform height | 0.4 to 0.5 m above rail ground. Rail 38.4 NGF | [E, LID] |
| Link | planked foot crossing with yellow hatching, KP 30.926 | [C] OSM, ORT |

- **Building**, left: about 46 x 11 m in all, a tiled block (KP 30.920 to 30.938) with a small annex, and a long flat-roofed wing towards the Montpellier end; roof 6.8 m above rail [C, BDT; E, ORT]. Facade colours [?]: no photo found.
- Surroundings: left, small car park, big trees, houses and a road; right, road with a bend, large sheds (KP 30.96 to 31.02), houses. The yard fans out from KP 30.95. Rail bridge over a road at KP 30.905.

### 2.12 Nîmes-Centre, KP 27.150

| Item | Value | Status |
|---|---|---|
| Position | 43.832529 N, 4.366218 E | [C] SNCF |
| Date | station of 1840-1844 on the viaduct of the Montpellier line; pediments and concrete canopy 1947 | [C] Wikipedia. Architect [?] |
| Traffic | 4 355 591 passengers in 2024 | [C] SNCF via Wikipedia |
| Levels | street 39.0, rails 46.0, platforms 46.8 NGF | [E, LID] |

**Tracks and platforms**, from left to right, offsets from the axis of track A at KP 27.16 [C, OSM; E, LID]

| Track | Offset | Platform | Platform KP and length |
|---|---|---|---|
| A (V2) | 0 | island A/B, about 6 m wide, edges about +1.7 and +7.8 m | 26.932 to 27.385, **453 m** [C, SNCF] |
| B | +9.5 m | the same island | |
| C (V1 at the ends) | +13.3 m | island C/E, about 17 m wide under the shed, pointed ends | 26.968 to 27.385, **417 m** on C; to 27.352, 384 m on E [C, SNCF] |
| E | +33.5 m | the same island | |
| 1F | +43.8 m | none; on the outer viaduct deck | |

- **Platform height**: 0.8 m above rail ground, so 0.55 m above rail [E, LID].
- **Throats**: the five tracks merge into two between KP 27.02 and 26.93 (Nîmes end) and 27.30 and 27.45 (Montpellier end). The right-hand deck with 1F and E curves away from the others: the station is lens-shaped in plan, about 50 m wide at the middle.

**Station building and front**, left side

- Footprint about **105 x 38 m** for the built volume under and beside the tracks, KP 27.10 to 27.207 [C, BDT].
- Front, about 100 m long [C, Wikipedia], towards Avenue Feuchères: **two storeys of 19 round arches** [C]. Ground floor: open arcade on square piers with a vaulted gallery behind, iron lanterns. First floor: tall round-headed windows with dark glazing between flat pilasters; the central bay is blind with a **round clock**. Frieze with "GARE DE NIMES" in thin metal letters, moulded cornice. Above: stone balustrade and **six triangular pediments**, each with a half-round blind opening. Cream limestone [C, photos 2021].
- Heights above the street: balustrade about 17.8 m, pediment tops **19.4 m** [E, LID]. The front is therefore about 10 to 11 m above the rails and closes the shed on the left: from the cab it is the tall wall with pilasters beside track A [C, photos].
- **Inside** (only if ever walked): groin-vaulted pale stone galleries along the front, barrel-vaulted rubble-stone passages under the tracks, patchwork stone floor [C, photos 2015-2021].

**Train shed**, KP 27.103 to 27.210

- **Seven** identical thin concrete barrel shells, each about 15 m along the track, arched **across** the tracks, with thin raised ribs and narrow glazed or shadowed joints between them [E, ORT, LID, photos].
- Span about 26 m, from the front wall to island C/E: covers tracks A, B, C. Crown **57.0 NGF (11 m above rail)**, springing about 53.4 (7.4 m) [E, LID].
- Outside red-brown; inside bare grey concrete. Columns on the right side, masonry wall with pilasters on the left [C, photos 2018].

**Canopies and buildings on the platforms**

- Flat thick concrete canopies on square concrete columns on island A/B, at both ends of the shed (about KP 27.02 to 27.10 and 27.21 to 27.29), 4 to 5 m above rail [E, LID, photo 2018].
- On island C/E: two long buildings with **orange tiled hipped roofs** (48 x 16 m at the Nîmes end, 63 x 12 m at the Montpellier end) [C, BDT; ORT]; along the shed, low flat roofs and a white stretched-membrane canopy; a small two-storey cream cabin with square windows above them [C, photos].
- **Furniture**: stairs down inside the platforms with galvanised railings, slatted steel benches, hanging platform numbers and position letters (X seen), departure screens, red drink machines, glazed lift or waiting boxes, white tactile strip, brown-grey asphalt [C, photos 2014-2018].
- **Catenary**: tall dark steel lattice portals across all tracks, with signals hung on them at the Montpellier end; simple headspans and brackets elsewhere [C, photos].
- **Parapets**: rendered or stone wall about 1 m high along both outer edges of the deck [C, photos].

**The viaduct beside and around the station**

- The line is elevated from about KP 27.86 to beyond the Nîmes end (OSM bridge ways run on to KP 26.29) [C, OSM]; deck about **7 m above the street** through the station.
- **Right face**: brown-grey rubble masonry, a long row of round arches, most closed by grey louvred grilles under half-round tops; tall catenary masts fixed to the face [C, photos 2014-2021].
- **Left face**: arches at street level beyond the front, towards the Montpellier end, several closed by grilles [C, photo 2008].
- Streets pass under it at both ends (Nîmes end about KP 26.93 to 27.02, Montpellier end about KP 27.33). Span count and width of each arch [?].

**Surroundings**

- Left: boulevard Sergent-Triaire along the viaduct; in front of the facade, Avenue Feuchères with **two double rows of large plane trees**, water basins in the paving; three to five-storey town houses, one tower about 28 m at KP 27.06.
- Right: paved square with the **glass entrance box** (about 30 x 9 m, 6.7 m high), bus station with red articulated buses, road dipping into an underpass, then large blocks; a triangular tiled building against the viaduct at KP 27.30.

### Station objects

`near`: seen from a platform. `crossed`: the train passes under or over it. `line`: beside the line, simple. `far`: silhouette. "Route plane" uses `kp.plane()` (centre 43.46 N, 3.75 E). Position is the centre of the object (BD TOPO footprint where an id is given).

| Id | KP | Side | Object | Size | Level (NGF) | Detail near/crossed/line/far | L93 | Route plane | Track heading | Status | Priority |
|---|---|---|---|---|---|---|---|---|---|---|---|
| S01 | 62.377 | R 9 m | Saint-Brès-Mudaison, old platform shelter | about 8 x 4 m, roof 26.7 NGF | 22.0 rail | near | 782906, 6285169 | 22389.5, 22336.6 | 242.6° | C BDT, Wikipedia `BATIMENT0000000208580445` | P4 |
| S02 | 62.369 | L 10 m | Saint-Brès-Mudaison, remaining wing of the old station building | about 6 x 7 m, roof 27.3 NGF, 5.3 m above rail | 22.0 rail | near | 782904, 6285190 | 22387.7, 22357.6 | 242.6° | C BDT, Wikipedia `BATIMENT0000000241376116` | P4 |
| S04 | 59.360 | L 11 m | Valergues, house in a walled yard (former station building [?]) | 19 x 6 m, roof 25.5 NGF | 18.0 ground | near | 785574, 6286579 | 25070.4, 23720.4 | 242.6° | C BDT `BATIMENT0000000208821569` | P4 |
| S06 | 56.566 | R 12 m | Lunel-Viel, station building | about 10 x 10 m, two storeys, roof 25.2 NGF (10 m above rail) | 15.1 rail | near | 788198, 6287499 | 27702.5, 24614.7 | 255.7° | C BDT, photos `BATIMENT0000000208824722` | P2 |
| S08 | 53.531 | L 32 m | Lunel, house or former annex left of the yard | 14 x 23 m, roof 19.7 NGF | 9.8 ground | line | 791172, 6287404 | 30674.7, 24490.8 | 256.5° | C BDT `BATIMENT0000000207269743` | P5 |
| S09 | 53.490 | R 21 m | Lunel, station building (opened 2009) | 86 x 15 m, one storey, roof 18.4 NGF (7.5 m above rail) | 10.9 rail | near | 791225, 6287362 | 30727.3, 24448.3 | 256.5° | C BDT, OSM `BATIMENT0000000207269742` | P1 |
| S10 | 53.483 | R 6 m | Lunel, canopy of platform 1 | 32.5 x 6 m, roof 4.1 m above rail | 11.6 platform | near | 791228, 6287378 | 30730.4, 24464.2 | 256.5° | C OSM, LID | P1 |
| S11 | 53.483 | L 6 m | Lunel, canopy of platform 2 | 32.5 x 4 m, roof 4.1 m above rail | 11.5 platform | near | 791225, 6287390 | 30727.7, 24476.1 | 256.5° | C OSM, LID | P1 |
| S12 | 53.471 | both | Lunel, pedestrian subway, stairs and ramps | about 3 m wide, from the building to the left car park | below rail | near | 791238, 6287387 | 30740.7, 24473.2 | 257.4° | C SNCF, OSM, photo | P2 |
| S14 | 48.150 | R 47 m | Gallargues, four steel silos of a cooperative / works | roofs about 8 to 10 m above ground | 17.5 ground | line | 794393, 6291415 | 33934.0, 28469.2 | 231.0° | C BDT `...0225514962` | P5 |
| S15 | 48.117 | both | Gallargues, planked foot crossing | white railings | 19.6 rail | near | 794389, 6291472 | 33930.9, 28526.4 | 231.0° | C OSM, photos | P2 |
| S16 | 48.116 | L 18 m | Gallargues, former station building (town hall room), gable to the track | about 14 x 21 m, two storeys, roof 30 to 31 NGF (11 m above rail) | 19.6 rail | near | 794380, 6291487 | 33921.6, 28541.4 | 231.0° | C BDT, Wikipedia, photo `BATIMENT0000000225514994` | P2 |
| S17 | 48.094 | L 9 m | Gallargues, small concrete shelter, left | about 2.5 x 2.6 m; height [?] | 20.1 platform | near | 794402, 6291494 | 33944.1, 28548.0 | 234.5° | C OSM, photo | P2 |
| S18 | 48.094 | R 8 m | Gallargues, small concrete shelter, right | 4.4 x 2.1 m, about 2.3 m above rail | 19.9 platform | near | 794412, 6291480 | 33953.9, 28533.9 | 234.5° | C OSM, LID | P2 |
| S20 | 45.963 | R 16 m | Aigues-Vives, house right of the crossing | 23 x 7 m, roof 26.4 NGF | 19.5 ground | near | 796176, 6292670 | 35728.7, 29706.6 | 235.2° | C BDT `BATIMENT0000000225591284` | P5 |
| S21 | 45.930 | both | Aigues-Vives, two disused platforms | about 165 m, 3 to 4 m wide, 0.5 m above rail ballast | 20.5 platform | near | 796195, 6292703 | 35747.6, 29739.1 | 235.2° | E LID | P4 |
| S22 | 43.600 | L 90 m | Vergèze, multimodal car park (2024) with lifts | 329 places; extent about 55 x 60 m | about 22 ground | line | 798016, 6294167 | 37582.9, 31184.8 | 235.9° | C Wikipedia, OSM | P5 |
| S24 | 43.435 | L 6 m | Vergèze, long platform shelter, left | about 20 x 1.7 m, roof 4.5 m above rail | 23.1 platform | near | 798207, 6294182 | 37773.5, 31198.0 | 243.8° | C OSM, LID | P2 |
| S25 | 43.433 | L 11 m | Vergèze-Codognan, station building with glazed marquise | 20 x 8 m, two storeys, roof 32.2 NGF (10 m above rail) | 22.3 rail | near | 798206, 6294187 | 37773.0, 31203.4 | 243.8° | C BDT, photos `BATIMENT0000000314511157` | P1 |
| S26 | 43.432 | R 8 m | Vergèze, glass shelter, right | 5.5 x 1.8 m, 2.5 m above rail | 22.7 platform | near | 798215, 6294171 | 37782.2, 31186.9 | 243.8° | C OSM, LID, Wikipedia | P2 |
| S27 | 38.879 | R 7 m | Uchaud, shelter, right | 4.7 x 2 m, 2.6 m above rail | 27.3 platform | near | 802074, 6296252 | 41660.2, 33230.3 | 236.2° | C OSM, LID, photo | P2 |
| S28 | 38.878 | L 8 m | Uchaud, shelter, left | 5.1 x 2.6 m; height [?] | 27.3 platform | near | 802066, 6296265 | 41652.9, 33243.3 | 236.2° | C OSM, photo | P2 |
| S30 | 34.366 | R 9 m | Milhaud, station building with one-storey annex and concrete canopy | 20 x 9 m, two storeys, roof 41.0 NGF (9.3 m above rail) | 31.7 rail | near | 804916, 6299697 | 44535.6, 36646.5 | 225.6° | C BDT, photos `BATIMENT0000000225602571` | P2 |
| S31 | 34.363 | L 9 m | Milhaud, shelter and blue sign frame, left | 4 x 1.6 m, about 2.5 m above rail | 32.2 platform | near | 804906, 6299712 | 44525.4, 36661.1 | 225.6° | C OSM, LID, photo | P2 |
| S32 | 34.347 | R 7 m | Milhaud, shelter, right | 4 x 1.4 m; height [?] | 32.2 platform | near | 804928, 6299712 | 44547.5, 36661.2 | 225.6° | C OSM | P2 |
| S34 | 30.936 | L 12 m | Saint-Césaire, station building (tiled part and flat-roofed wing) | 46 x 11 m, roof 45.2 NGF (6.8 m above rail) | 38.4 rail | near | 806832, 6302514 | 46478.9, 39444.2 | 232.0° | C BDT, ORT `BATIMENT0000000314726388` | P2 |
| S35 | 30.926 | both | Saint-Césaire, planked foot crossing with yellow hatching | two ramps | 38.4 rail | near | 806847, 6302511 | 46494.1, 39440.9 | 232.0° | C OSM, ORT | P2 |
| S37 | 27.375 | R 8 m | Nîmes, tall signal and catenary portal, Montpellier end | spans all tracks, about 30 m | 46.0 rail | near | 809754, 6304500 | 49419.8, 41401.3 | 219.4° | E ORT, photo | P2 |
| S38 | 27.260 | R 5 m | Nîmes, flat canopy of platform A/B, Montpellier end | KP about 27.21 to 27.29, about 5 m wide, roof about 49 NGF | 46.8 platform | near | 809824, 6304591 | 49491.1, 41491.5 | 219.4° | E LID, ORT, photo | P1 |
| S39 | 27.240 | R 25 m | Nîmes, platform C/E building, Montpellier end | 63 x 12 m, roof 54.0 NGF | 46.8 platform | near | 809853, 6304594 | 49519.9, 41494.1 | 219.4° | C BDT, ORT `BATIMENT0000000314426229` | P1 |
| S40 | 27.156 | R 8 m | **Nîmes, train shed**: seven concrete barrel shells | KP 27.103 to 27.210, about 107 x 26 m; crown 57.0, springing about 53.4 NGF | 46.0 rail | near | 809893, 6304669 | 49560.5, 41569.1 | 219.4° | E LID, ORT, photos | P1 |
| S41 | 27.153 | R 14 m | **Nîmes, station building**: front of 19 arches, clock, six pediments | 105 x 38 m (with passenger building under the tracks); balustrade 56.8, pediment tops 58.4 NGF, 19.4 m above street | 39.0 street | near | 809899, 6304668 | 49566.6, 41567.6 | 219.4° | C BDT, LID, photos `BATIMENT0000000314426227` | P1 |
| S42 | 27.148 | R 52 m | Nîmes, glass entrance box, right side forecourt | about 30 x 9 m, about 6.7 m high | 39.0 street | line | 809932, 6304648 | 49599.4, 41546.9 | 219.4° | E ORT, LID, photos | P3 |
| S43 | 27.120 | R 28 m | Nîmes, white membrane canopy beside the shed (platform C/E) | about 43 x 9 m; height [?] | 46.8 platform | near | 809931, 6304684 | 49599.0, 41583.8 | 219.4° | E ORT, photo | P3 |
| S44 | 27.110 | R 44 m | Nîmes, arcaded viaduct face, right side (arches closed by grey louvres) | the whole length, deck 7 m above street | 39.0 street | line | 809950, 6304682 | 49617.7, 41581.2 | 219.4° | E ORT, photos | P1 |
| S45 | 27.062 | R 24 m | Nîmes, platform C/E building, Nîmes end (orange hip roof) | 48 x 16 m, roof 53.9 NGF (8 m above rail) | 46.8 platform | near | 809965, 6304732 | 49633.3, 41631.0 | 219.4° | C BDT, ORT `BATIMENT0000000314426225` | P1 |
| S46 | 27.035 | R 5 m | Nîmes, flat canopy of platform A/B, Nîmes end | KP about 27.02 to 27.10, about 5 m wide, roof about 51 NGF | 46.8 platform | near | 809967, 6304765 | 49635.8, 41663.9 | 219.4° | E LID, ORT, photo | P1 |
| S47 | 26.950 | R 6 m | Nîmes, catenary portals and throat at the Nîmes end | spans 4 to 5 tracks | 46.0 rail | near | 810022, 6304830 | 49691.4, 41728.2 | 219.4° | E ORT, photo | P2 |

Left out here because section 3 has them: S03 = O12, S05 = O18, S07 = O19, S13 = O41, S19 = O47, S23 = O52, S29 = O57, S33 = O60, S36 = O66.

## 3. Objects, in order

`near`: seen from a platform of a station where the train stops, detailed. `crossed`: the train passes under or over it. Right shape and size, but at 100 km/h or more no fine detail is needed. `line`: beside the open line, simple. `far`: silhouette.

Position: on the axis between the two tracks for bridges (the SNCF line shape shifted 4 m to the left, going to Nîmes), else the object at its offset. *Left / right* as seen driving **towards Nîmes**. "Route plane" uses the projection of `route.ron` (centre 43.46 N, 3.75 E). "Track heading" is the heading of the track **towards Sète**, clockwise from north, as in the other surveys. Rail levels are the deck or ground between the rails on the LiDAR, about 0.1 to 0.2 m below the rail head. Heights of bridges above rail are to the top of the deck or parapet seen from above, not the clearance. 

| Id | KP | Side | Object | Size | Level (NGF) | Detail | L93 | Route plane | Track heading | Status | Priority |
|---|---|---|---|---|---|---|---|---|---|---|---|
| O01 | 63.632 | both | Rail bridge, RD 26 Route de Mauguio (embankment both sides) | 14 m | rail 24.3 | crossed | 781789, 6284596 | 21267.4, 21774.2 | 242.4° | C SNCF 2018, ORT | P4 |
| O02 | 63.362 | both | Rail bridge, Chemin du Mas de Cannes | 16 m [C], about 5 m clear on LID | rail 23.9 | line | 782028, 6284721 | 21507.7, 21897.2 | 242.5° | C SNCF 2018 | P4 |
| O03 | 63.111 | both | Rail bridge, farm road | 12 m | rail 23.4 | line | 782251, 6284837 | 21731.4, 22010.9 | 242.4° | C SNCF 2018 | P5 |
| O04 | 62.212 | both | Rail bridge, RD 106 / M 106, Saint-Brès | 16 m; the embankment is open over about 50 m on LID | rail 21.9 | near | 783048, 6285253 | 22532.4, 22419.3 | 245.3° | C SNCF 2018, OSM | P4 |
| O05 | 62.147 | both | **Saint-Brès viaduct over the Bérange** | 100 m [C], open 119 m on LID; rail about 5 m above the ground | rail 21.9 | near | 783107, 6285280 | 22591.7, 22445.9 | 245.3° | C SNCF 2018, LID. No photo opened: type of the arches or deck [?] | P1 |
| O06 | 62.050 | L 11 m | Road N 113 alongside, on its own bridges, level with the line | KP 62.0 to 62.2, two lanes, about 7 to 8 m wide, avenue of plane trees towards Nîmes | about rail level | near | 783187, 6285335 | 22672.1, 22500.0 | 241.0° | E ORT, OSM | P3 |
| O07 | 62.040 | L 107 m | Saint-Brès church | tower height [?] | ground | far | 783148, 6285423 | 22634.0, 22588.6 | 241.0° | C OSM `w151510509` | P3 |
| O08 | 61.996 | both | Rail bridge, Rue de la Clauzade | 11 m | rail 21.9 | near | 783240, 6285352 | 22725.0, 22516.1 | 241.0° | C SNCF 2018 | P4 |
| O09 | 60.413 | both | **High-speed line (CNM) over the line**, large skew concrete structure | 77.5 m along the track, top 8.0 m above rail, about 22° between the two lines; two high-speed tracks on a slab with wide triangular wings | rail 19.8 | crossed | 784645, 6286081 | 24137.0, 23231.5 | 242.5° | C OSM; E LID, ORT | P1 |
| O10 | 60.000 | both | Rail bridges: farm road KP 59.997, Viredonne stream KP 59.944 | 14 m and 11 m | rail 19.7 | line | 785012, 6286272 | 24505.1, 23418.6 | 242.6° | C SNCF 2018 | P5 |
| O11 | 59.700 | L 280 m | High-speed line beside, on the left, towards Lunel | KP 59.4 to 60.4 on the left (100 to 650 m), KP 60.4 to 61.7 on the right (about 300 m) | [?] | far | 785145, 6286657 | 24642.2, 23802.0 | 242.5° | C OSM | P4 |
| O12 | 59.432 | both | Valergues, covered footbridge over the line with stairs (station) | about 3 m along the track [E, ORT]; height [?], not in the LiDAR survey | rail 18.7 | near | 785516, 6286534 | 25011.5, 23675.8 | 242.5° | C SNCF, OSM, ORT | P2 |
| O13 | 58.900 | both | Road N 113 bridge (Vallergues), skew | 24.5 m along the track, top 6.2 m above rail, about 37° | rail 18.2 | crossed | 785988, 6286779 | 25486.1, 23916.1 | 242.6° | C SNCF; E LID, ORT | P4 |
| O14 | 57.885 | both | **Rail bridge over the BRL canal (Canal Philippe-Lamour)**, skew | 32 m [C]; open water about 20 m wide seen on both sides, about 43° | rail 18.0 | crossed | 786915, 6287185 | 26417.3, 24313.5 | 255.7° | C SNCF 2018, ORT | P3 |
| O15 | 57.846 | L 75 m | **Water tower**, Lunel-Viel side | 44.2 m high | ground | line | 786934, 6287267 | 26436.3, 24395.4 | 255.7° | C BDT `RESERVOI0000000208823461` | P3 |
| O16 | 57.552 | L 57 m | Canal siphon under the Dardaillon, beside the line; rail bridge over the Dardaillon Ouest KP 57.546 | bridge 15 m | rail 17.5 | line | 787223, 6287323 | 26726.3, 24448.0 | 255.7° | C SNCF 2018, OSM, ORT | P5 |
| O17 | 57.056 | both | Road bridge RD 54, Avenue de Saint-Geniès, continues over the canal on the left | 10 m along the track, top 6.3 m above rail | rail 15.9 | crossed | 787719, 6287391 | 27222.4, 24511.0 | 255.7° | C SNCF; E LID | P4 |
| O18 | 56.767 | both | Road bridge, Rue de la Mutualité | 7.5 m along the track, top 6.1 m above rail | rail 15.2 | near | 787999, 6287462 | 27503.1, 24579.6 | 255.7° | C SNCF; E LID | P4 |
| O19 | 56.525 | both | Level crossing PN 26, RD 110, Lunel-Viel | full barriers [C, OSM]; road width [?] | rail 15.1 | near | 788233, 6287522 | 27738.2, 24637.2 | 255.7° | C SNCF, OSM | P3 |
| O20 | 56.382 | R 833 m | Water tower, Lunel-Viel | 25.8 m high | ground | far | 788553, 6286740 | 28050.1, 23852.0 | 258.4° | C BDT | P5 |
| O21 | 56.044 | both | Rail bridge, Dardaillon (east) | 12 m | rail 14.5 | line | 788706, 6287611 | 28211.9, 24722.0 | 261.5° | C SNCF 2018 | P5 |
| O22 | 55.607 | both | Level crossing PN 25, local road | barriers [C, OSM]; type [?] | rail 13.5 | near | 789144, 6287626 | 28649.0, 24732.3 | 270.6° | C SNCF, OSM | P3 |
| O23 | 54.264 | L 57 m | **Water tower**, Lunel, wide flat top with radial ribs | 36.7 m high | ground | line | 790459, 6287403 | 29962.4, 24496.2 | 277.6° | C BDT `RESERVOI0000000207263888`, ORT | P3 |
| O24 | 54.210 | both | Level crossing PN 23, CD 171, Lunel yard throat, several tracks | double half barriers [C, OSM] | rail 10.9 | near | 790506, 6287340 | 30008.4, 24432.9 | 274.1° | C SNCF, OSM, ORT | P3 |
| O25 | 53.554 | both | Rail bridge, Avenue Louis-Abric | 9 m | rail 10.8 | near | 791157, 6287367 | 30659.8, 24454.3 | 256.5° | C SNCF 2018, OSM | P4 |
| O26 | 53.478 | both | Lunel station subways and rail bridges KP 53.362, 53.371 (Pierre Plantade) | 6 m and foot tunnels; long walled fill "sous VA" KP 53.29 (180 m) | rail 11.0 | near | 791231, 6287385 | 30733.9, 24471.3 | 257.4° | C SNCF 2018, OSM | P4 |
| O27 | 53.179 | both | Rail bridge, Avenue du Général-Sarrail | 9 m | rail 11.3 | near | 791516, 6287473 | 31019.7, 24556.5 | 249.0° | C SNCF 2018 | P4 |
| O28 | 53.004 | both | Rail bridge, Chemin des Canniers; culvert of Les Meunières KP 53.054 | 12 m | rail 11.4 | line | 791675, 6287545 | 31179.2, 24627.1 | 240.4° | C SNCF 2018, OSM | P5 |
| O29 | 52.755 | both | Rail bridge, Chemin des Coutelas; culverts of the Laune KP 52.41 | 6 m | rail 12.1 | line | 791888, 6287674 | 31393.3, 24754.0 | 237.2° | C SNCF 2018, OSM | P5 |
| O30 | 52.332 | R 55 m | **Water tower**, Lunel east, mushroom shape | 28.3 m high | ground | line | 792249, 6287910 | 31756.2, 24986.4 | 224.3° | C BDT `RESERVOI0000000207274284`, ORT | P3 |
| O31 | 52.319 | both | Rail bridge, Chemin de Provence | 12 m | rail 12.6 | line | 792218, 6287957 | 31725.8, 25033.9 | 224.3° | C SNCF 2018 | P4 |
| O32 | 51.706 | both | **Rail bridge over RD 34, route de Sommières**, skew, four-lane corridor | 34 m [C]; rail about 6 m above the road | rail 13.9 | crossed | 792561, 6288461 | 32073.9, 25533.9 | 204.6° | C SNCF 2018, LID, ORT | P2 |
| O33 | 51.459 | both | Small rail bridges: Nouguiés KP 51.680, Mas de Viala KP 51.459, Boeufs KP 51.310, KP 50.988, Plans KP 50.802 (line on a 3.5 to 5 m embankment) | 9 to 12 m each | rail 14 to 16 | line | 792652, 6288690 | 32167.2, 25762.4 | 199.5° | C SNCF 2018 | P5 |
| O34 | 50.637 | both | BRL canal passes under the line, with a sluice structure on the right | 12 m bridge [C]; open water on both sides, about 46° | rail 16.2 | line | 792920, 6289469 | 32442.7, 26537.7 | 199.3° | C SNCF 2018, OSM, ORT | P3 |
| O35 | 50.021 | both | Farm road bridge | 7.5 m along the track, top 8.0 m above rail | rail 17.5 | crossed | 793137, 6290046 | 32664.8, 27112.9 | 206.3° | C SNCF; E LID | P4 |
| O36 | 49.972 | both | **High-speed line (CNM) over the line**, long skew viaduct deck | 15.5 m along the track, top 8.0 m above rail, about 65°; deck continues over the cutting and the canal | rail 17.5 | crossed | 793159, 6290090 | 32686.9, 27156.7 | 206.3° | C OSM; E LID, ORT | P1 |
| O37 | 49.585 | both | Rail bridge, Chemin des Papillons | 12 m | rail 18.2 | line | 793369, 6290416 | 32900.1, 27480.5 | 219.2° | C SNCF 2018 | P4 |
| O38 | 49.234 | both | **Vidourle rail viaduct**, weir and fish pass under it | 108 m [C], about 130 m open on LID; rail about 11 m above the river bed, 6 m above the banks | rail 18.5 | crossed | 793601, 6290680 | 33135.1, 27741.8 | 222.4° | C SNCF 2018, OSM, LID, ORT. No photo opened: type of spans [?] | P1 |
| O39 | 49.155 | both | Rail bridge, Chemin du Moulin Vendrant, on the Vidourle embankment | 15 m | rail 18.7 | line | 793655, 6290738 | 33189.0, 27799.7 | 222.9° | C SNCF 2018 | P5 |
| O40 | 48.604 | both | **Gallargues - La Cubelle viaduct** across the valley | 266 m [C], 226 m open on LID; rail 7 to 9 m above the ground, narrow deck with parapets | rail 19.1 | crossed | 794030, 6291142 | 33568.5, 28200.0 | 222.9° | C SNCF 2018, LID, ORT. No photo opened: number and shape of the spans [?] | P1 |
| O41 | 48.192 | both | Rail bridge, RD 12 rue Folco-de-Baroncelli, Gallargues | 12 m | rail 19.7 | near | 794331, 6291424 | 33872.2, 28479.4 | 231.0° | C SNCF 2018 | P4 |
| O42 | 47.758 | both | Road bridge, Avenue des Marchandises | 9 m along the track, top 6.2 m above rail | rail 19.6 | near | 794684, 6291677 | 34227.2, 28728.7 | 236.4° | C SNCF; E LID | P4 |
| O43 | 47.561 | L 561 m | Gallargues village on its hill: tower (15 m), church, Protestant temple | hill side of the village | ground | far | 794530, 6292249 | 34078.9, 29301.6 | 236.4° | C OSM | P3 |
| O44 | 47.473 | both | Road bridge D 378, route d'Aimargues | 8.5 m along the track, top 6.4 m above rail | rail 19.6 | crossed | 794921, 6291835 | 34465.8, 28883.9 | 236.4° | C SNCF; E LID | P4 |
| O45 | 47.075 | both | A9 motorway slip road bridge (Gallargues interchange) | 21.5 m along the track, top 6.7 m above rail, about 70° | rail 19.7 | crossed | 795251, 6292056 | 34798.1, 29101.9 | 236.1° | C SNCF, OSM; E LID, ORT | P4 |
| O46 | 46.080 | both | Rail bridges and culverts: Razil KP 46.080, Vigne-Crouzes KP 45.532, La Fontaine KP 47.181 | 4 to 8 m | rail 20 | line | 796072, 6292616 | 35624.5, 29653.6 | 235.6° | C SNCF 2018 | P5 |
| O47 | 45.977 | both | Level crossing PN 19, CD 142, Aigues-Vives; factory on the left | half barriers [C, OSM] | rail 19.9 | near | 796158, 6292673 | 35710.5, 29710.2 | 236.1° | C SNCF, OSM, ORT | P3 |
| O48 | 44.825 | both | Road bridge D 842 | 5 m along the track, top 6.2 m above rail | rail 21.0 | crossed | 797084, 6293358 | 36643.4, 30385.9 | 232.9° | C SNCF; E LID | P4 |
| O49 | 44.419 | L 917 m | Water tower | 28.5 m high (OSM: 48 m, conflict) | ground | far | 796843, 6294326 | 36411.6, 31355.9 | 232.9° | C BDT | P5 |
| O50 | 44.183 | both | Level crossing PN 18, CD 1, Vergèze | half barriers [C, OSM] | rail 21.6 | near | 797597, 6293745 | 37160.0, 30767.7 | 234.0° | C SNCF, OSM, ORT | P3 |
| O51 | 43.890 | both | **Rhôny viaduct** | 128 m [C], about 65 m open on LID; rail about 6 m above the river bed | rail 22.0 | crossed | 797832, 6293921 | 37396.5, 30940.7 | 233.1° | C SNCF 2018, ORT. No photo opened: type [?] | P2 |
| O52 | 43.558 | both | Road bridge D 104 Avenue de Camargue, with a footbridge beside it | 14 m along the track (both), top 6.3 m above rail, about 70° | rail 22.2 | near | 798103, 6294114 | 37669.0, 31131.0 | 237.8° | C SNCF; E LID, ORT | P4 |
| O53 | 43.401 | both | Vergèze station subways KP 43.417, 43.131 | foot tunnels | rail 22.2 | near | 798241, 6294189 | 37808.0, 31204.7 | 244.2° | C SNCF, OSM | P4 |
| O54 | 42.844 | both | Road bridge D 139 chemin de Nîmes, with a footway each side | 10 m along the track, top 6.2 m above rail | rail 22.9 | near | 798776, 6294337 | 38344.1, 31347.9 | 260.1° | C SNCF; E LID | P4 |
| O55 | 41.660 | R 1499 m | **Perrier plant** (Nestlé Waters), Les Bouillens; branch track from Vergèze | industrial site; building heights [?] | ground | far | 800402, 6293088 | 39958.2, 30083.3 | 253.1° | C OSM `w42015938`. See rights | P3 |
| O56 | 40.840 | both | Small rail bridges under the line, KP 41.396, 40.834, 40.608, 40.266, 39.400, 39.120 (streets and paths, line on a 4 to 5 m embankment) | 8 to 10 m each | rail 25 to 27 | line | 800629, 6294954 | 40203.4, 31946.6 | 233.4° | C SNCF 2018 | P5 |
| O57 | 38.826 | both | Road bridge RD 107 rue du Château, Uchaud, with a footbridge (SNCF KP 38.830) | 11.5 m along the track, top 6.3 m above rail | rail 26.8 | near | 802114, 6296288 | 41700.5, 33265.5 | 236.2° | C SNCF; E LID | P4 |
| O58 | 37.834 | both | Rail bridges, Chemin de Cante Cigale KP 37.834 and Barbières KP 37.408 | 10 m each, about 5 m above the ground | rail 28.1 and 28.6 | line | 802701, 6297063 | 42295.1, 34034.5 | 197.0° | C SNCF 2018 | P4 |
| O59 | 36.528 | both | Road bridge RD 14 route de Langlade (Bernis), also over the A9 on the left | 9.5 m along the track, top 6.1 m above rail | rail 29.3 | crossed | 803415, 6298138 | 43019.6, 35102.8 | 221.8° | C SNCF; E LID, ORT | P4 |
| O60 | 34.248 | both | Road bridge at Milhaud station (rue des Amandiers - rue de la Gare) | 7.5 m along the track, top 6.1 m above rail | rail 31.8 | near | 804993, 6299787 | 44613.0, 36735.6 | 225.6° | C SNCF; E LID, ORT | P4 |
| O61 | 33.851 | both | Road bridge, rue des Amandiers - rue du Temple, in the Milhaud cutting | 9 m along the track, top 6.2 m above rail | rail 32.8 | near | 805259, 6300079 | 44882.6, 37025.4 | 220.7° | C SNCF; E LID | P4 |
| O62 | 33.465 | both | Rail bridge, Rue des Trois-Ponts | 12 m | rail 33.6 | line | 805478, 6300396 | 45104.6, 37339.7 | 213.5° | C SNCF 2018 | P4 |
| O63 | 32.510 | both | **Motorway A9 (La Languedocienne) over the line**, two decks side by side, very skew | 46 m along the track, top 7.0 m above rail, about 45° | rail 35.9 | crossed | 805923, 6301239 | 45557.4, 38178.0 | 207.4° | C SNCF, OSM; E LID, ORT | P2 |
| O64 | 31.557 | R 154 m | Water tower, Saint-Césaire | 32.1 m high | ground | line | 806529, 6301962 | 46170.7, 38894.8 | 218.8° | C BDT `RESERVOI0000000314728180` | P3 |
| O65 | 31.198 | both | Rail bridges: Cadereau de Saint-Césaire KP 31.198, Valat de Pondre KP 32.469 | 7 and 10 m | rail 35.7 to 38.0 | line | 806644, 6302325 | 46289.4, 39257.3 | 224.2° | C SNCF 2018 | P5 |
| O66 | 30.896 | both | Rail bridge, RD 40 chemin du Mas de Cheylon, Saint-Césaire, footbridge beside it on the left | 9 m | rail 38.5 | near | 806870, 6302531 | 46517.0, 39460.3 | 232.0° | C SNCF 2018, OSM, ORT | P4 |
| O67 | 30.492 | both | Rail bridge, Cadereau de Valdegour | 15 m | rail 39.8 | line | 807188, 6302779 | 46837.7, 39706.0 | 232.0° | C SNCF 2018 | P5 |
| O68 | 29.950 | both | **Road bridge N 106, Boulevard Pasteur-Marc-Boegner**, wide, footways | 18.5 m along the track, top 7.5 m above rail | rail 40.5 | crossed | 807617, 6303111 | 47269.7, 40033.2 | 231.9° | C SNCF; E LID, ORT | P2 |
| O69 | 29.030 | both | Road bridge, Chemin Puech de la Grue, in a cutting on the left | 9 m along the track, top 6.6 m above rail | rail 42.0 | crossed | 808428, 6303534 | 48085.1, 40448.4 | 250.9° | C SNCF; E LID, ORT | P4 |
| O70 | 28.642 | both | Rail bridges, rue de l'Ancienne-Gare / Avenue Juin, Chemin de la Ranquette KP 28.529 | 19 m and 7 m; rail about 6 m above the streets | rail 43.5 | crossed | 808779, 6303696 | 48437.2, 40607.2 | 239.3° | C SNCF 2018 | P4 |
| O71 | 28.460 | both | Rail bridges over Avenue Jean-Jaurès, two spans 36 m apart, broad pale abutments | 20 m each | rail 44.0 | crossed | 808931, 6303796 | 48590.0, 40705.2 | 233.7° | C SNCF 2018, ORT | P4 |
| O72 | 28.129 | both | Rail bridge, Rue André-Simon; covered Cadereau d'Alès KP 28.322 | 38 m [C] | rail 44.5 | crossed | 809189, 6304003 | 48849.9, 40909.6 | 230.2° | C SNCF 2018 | P4 |
| O73 | 27.838 | both | Rail bridge, Avenue Pierre-Gamel; end of the arches | 10 m [C]; LID open about 50 m | rail 45.2 | near | 809412, 6304190 | 49074.6, 41094.3 | 229.2° | C SNCF 2018, LID | P4 |
| O74 | 27.288 | L 592 m | Nîmes, Roman arena (and the city roofs) | height [?] | ground | far | 809340, 6304939 | 49010.8, 41843.9 | 219.4° | C OSM `w157160090` | P2 |
| O75 | 27.070 | both | **Nîmes viaduct**: masonry semicircular arches carrying the whole station and the line through the city, boulevards beside and under it | arches KP 26.29 to 27.86, about 1.56 km (SNCF: 1519 m, arches PC 1-172 and BV 1-15; Structurae: 1569 m); rail 5.5 to 7.8 m above the ground; arch pitch about 8 m [E, length / 187]; parapet, brown lattice and black portals above | rail 48.5 (KP 26.3) to 45.2 (KP 27.85); ground 39 at the station | near | 809943, 6304739 | 49611.7, 41638.3 | 219.4° | C SNCF 2018, OSM; E LID; photo | P1 |
| O76 | 27.027 | L 404 m | Nîmes, church Sainte-Perpétue | 71 m high | ground | far | 809654, 6305023 | 49324.9, 41925.5 | 219.4° | C OSM `w39707180` | P3 |
| O77 | 26.648 | L 672 m | Nîmes, church Saint-Baudile, twin spires | 70 m high | ground | far | 809696, 6305480 | 49371.6, 42381.4 | 219.9° | C OSM `w40019899`, photo | P3 |
| O78 | 26.303 | both | Beyond the station: openings over RD 999 route de Beaucaire (27 m) and, KP 26.505, rue Paul-Painlevé (28 m); then walled fill with rue d'Avignon 26.000, rue Diderot 26.143, Cadereau d'Uzès 26.188 | 7 to 28 m | rail 48.5 to 49.4 | line | 810410, 6305343 | 50083.9, 42237.2 | 206.2° | C SNCF 2018, LID | P4 |

Earthworks listed by SNCF [C], depth from LiDAR [E]: Milhaud cutting KP 33.55-34.27 (left side up to 8-13 m at KP 33.75, right low); Bernis cutting and wall 35.85-36.00 (1-2 m); Uchaud 38.08-38.23 and 39.80-39.98; Vestric rock walls 41.50-41.80 (2-4 m); Mus cutting 44.20-45.29 (3-5 m); Gallargues embankment 47.07-47.45; Vidourle embankment 49.30-49.40; Lunel cutting 49.70-50.30 (7-9 m on both sides at KP 50.0).

Radio and mobile masts stand right beside the line (BD TOPO): KP 55.133 (25 m, 23 m left), 50.356 (30 m), 43.794 (25 m), 36.169 (35 m, 130 m left), 35.774 (35 m, 16 m left), and others further off.

## 4. Reference photos

All links are for looking only. Every photo listed was opened.

| Photo | Shows | Date | Licence |
|---|---|---|---|
| [Gare Nîmes - Nîmes (FR30) - 2021-07-11 - 3](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_3.jpg), [(2)](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_2.jpg), [(3)](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_1.jpg) | **Nîmes front** complete, straight on: arcades, clock, pediments | 11 July 2021 | CC BY-SA 4.0 |
| [Gare Nîmes - Nîmes (FR30) - 2021-07-11 - 4](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_4.jpg) | Nîmes front close-up: clock, lettering, arches, lanterns | 11 July 2021 | CC BY-SA 4.0 |
| [Gare de Nîmes IMG 20140701 164034](https://commons.wikimedia.org/wiki/File:Gare_de_N%C3%AEmes_IMG_20140701_164034.jpg), [(2)](https://commons.wikimedia.org/wiki/File:Gare_de_N%C3%AEmes_(47413464422).jpg), [(3)](https://commons.wikimedia.org/wiki/File:Fa%C3%A7ade_de_la_Gare_de_N%C3%AEmes.jpg) | Front from Avenue Feuchères with basins and plane trees | 2014, 2019, 2017 | CC BY-SA 3.0, CC BY 2.0, CC BY-SA 4.0 |
| [Façade de la gare de Nîmes](https://commons.wikimedia.org/wiki/File:Fa%C3%A7ade_de_la_gare_de_N%C3%AEmes.JPG) | **Left viaduct face**, front in perspective, shed end above, TGV on the deck | 1 Mar. 2008 | CC BY-SA 2.5 |
| [Nîmes zuidingang](https://commons.wikimedia.org/wiki/File:N%C3%AEmes_zuidingang.jpg), [(2)](https://commons.wikimedia.org/wiki/File:N%C3%AEmes_spoorviaduct.jpg) | **Right side from above**: shed shells, membrane canopy, platform buildings, viaduct arches, glass entrance | 5 Feb. 2014 | CC BY-SA 3.0 |
| [Gare Nîmes - Nîmes (FR30) - 2021-07-11 - 9](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_9.jpg), [(2)](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_10.jpg) | Glass entrance and masts, straight on | 11 July 2021 | CC BY-SA 4.0 |
| [Gare de Nîmes depuis la voie A en soirée (été 2018)](https://commons.wikimedia.org/wiki/File:Gare_de_N%C3%AEmes_depuis_la_voie_A_en_soir%C3%A9e_(%C3%A9t%C3%A9_2018).JPG) | **Track A at the shed end**: shell profile, concrete canopy, parapet, benches. The key platform photo | 7 July 2018 | CC BY-SA 4.0 |
| [Gare de Nîmes couverte depuis la voie A en soirée (été 2018)](https://commons.wikimedia.org/wiki/File:Gare_de_N%C3%AEmes_couverte_depuis_la_voie_A_en_soir%C3%A9e_(%C3%A9t%C3%A9_2018).JPG) | Under the shed along track A: shells, rooflights, wall, edges | 7 July 2018 | CC BY-SA 4.0 |
| [Gare de Nîmes - voie A vers Montpellier](https://commons.wikimedia.org/wiki/File:Gare_de_N%C3%AEmes_-_voie_A_vers_Montpellier.jpg) | Platform end towards Montpellier: asphalt, parapet, portals, sign | 11 Aug. 2014 | CC BY-SA 4.0 |
| [Entrée Gare de Nîmes en soirée (été 2018)](https://commons.wikimedia.org/wiki/File:Entr%C3%A9e_Gare_de_N%C3%AEmes_en_soir%C3%A9e_(%C3%A9t%C3%A9_2018).JPG) | Station throat and signal portal from a cab, platforms and cabin | 7 July 2018 | CC BY-SA 4.0 |
| [Gare Nîmes - Nîmes (FR30) - 2021-07-11 - 5](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_5.jpg), [(2)](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_8.jpg), [(3)](https://commons.wikimedia.org/wiki/File:Gare_N%C3%AEmes_-_N%C3%AEmes_(FR30)_-_2021-07-11_-_11.jpg) | Passages and galleries under the tracks | 11 July 2021 | CC BY-SA 4.0 |
| [Bâtiment voyageurs de Lunel-Viel par Cramos](https://commons.wikimedia.org/wiki/File:B%C3%A2timent_voyageurs_de_Lunel-Viel_par_Cramos.JPG) | Lunel-Viel building, straight on | 29 July 2013 | CC BY-SA 3.0 |
| [Lunel-Viel vers Nîmes par Cramos](https://commons.wikimedia.org/wiki/File:Lunel-Viel_vers_N%C3%AEmes_par_Cramos.JPG), [(2)](https://commons.wikimedia.org/wiki/File:Z27649_%C3%A0_Lunel-Viel_par_Cramos.JPG) | Lunel-Viel platforms, wall, masts; building from the line | 29 July 2013 | CC BY-SA 3.0 |
| [091107 Lunel IMG 8929](https://commons.wikimedia.org/wiki/File:091107_Lunel_IMG_8929.JPG) | Lunel canopy with raised name, platforms | 7 Nov. 2009 | CC BY-SA 3.0 |
| [091107 Lunel IMG 8942](https://commons.wikimedia.org/wiki/File:091107_Lunel_IMG_8942.jpg) | Lunel, disused shed in the yard | 7 Nov. 2009 | CC BY-SA 4.0 |
| [TGVDuplex à Lunel par Cramos](https://commons.wikimedia.org/wiki/File:TGVDuplex_%C3%A0_Lunel_par_Cramos.jpg), [(2)](https://commons.wikimedia.org/wiki/File:BGC_%C3%A0_Lunel_par_Cramos.JPG) | Lunel platforms, lamps, stop boards, masts | 29 July 2013 | CC BY-SA 3.0 |
| [Passage souterrain en gare de Lunel](https://commons.wikimedia.org/wiki/File:Passage_souterrain_en_gare_de_Lunel.jpg) | Lunel subway | 26 Aug. 2024 | CC BY-SA 4.0 |
| [Bâtiment voyageurs de Gallargues par Cramos](https://commons.wikimedia.org/wiki/File:B%C3%A2timent_voyageurs_de_Gallargues_par_Cramos.JPG) | Gallargues building and foot crossing | 29 July 2013 | CC BY-SA 3.0 |
| [Gare de Gallargues par Cramos](https://commons.wikimedia.org/wiki/File:Gare_de_Gallargues_par_Cramos.JPG), [(2)](https://commons.wikimedia.org/wiki/File:BB26115_%2B_Corail_TER_%C3%A0_Gallargues_par_Cramos.JPG) | Gallargues shelter, name boards, platforms | 29 July 2013 | CC BY-SA 3.0 |
| [Gare d'Aigues-Vives par Cramos](https://commons.wikimedia.org/wiki/File:Gare_d%27Aigues-Vives_par_Cramos.JPG), [(2)](https://commons.wikimedia.org/wiki/File:TGVDuplex_%C3%A0_Aigues-Vives_par_Cramos.JPG) | Aigues-Vives disused platforms and shelters | 29 July 2013 | CC BY-SA 3.0 |
| [Gare-Aigues-Vives-1900](https://commons.wikimedia.org/wiki/File:Gare-Aigues-Vives-1900.jpg), [(2)](https://commons.wikimedia.org/wiki/File:Gare-Aigues-Vives-Int%C3%A9rieur-1900.jpg) | Aigues-Vives old building and platforms, **period only** | about 1900 | Public domain |
| [Bâtiment voyageurs de Vergèze - Codognan par Cramos](https://commons.wikimedia.org/wiki/File:B%C3%A2timent_voyageurs_de_Verg%C3%A8ze_-_Codognan_par_Cramos.JPG), [(2)](https://commons.wikimedia.org/wiki/File:ZGC_en_UM2_%C3%A0_Verg%C3%A8ze_-_Codognan_par_Cramos.JPG) | **Vergèze building**, marquise, lamps, road bridge | 29 July 2013 | CC BY-SA 3.0 |
| [Gare d'Uchaud par Cramos](https://commons.wikimedia.org/wiki/File:Gare_d%27Uchaud_par_Cramos.JPG) | Uchaud platforms and shelters from the bridge | 29 July 2013 | CC BY-SA 3.0 |
| [Bâtiment voyageurs de Milhaud par Cramos](https://commons.wikimedia.org/wiki/File:B%C3%A2timent_voyageurs_de_Milhaud_par_Cramos.JPG), [(2)](https://commons.wikimedia.org/wiki/File:ZGC_%C3%A0_Milhaud_(2)_par_Cramos.JPG) | Milhaud building, annex, signs, masts | 30 July 2013 | CC BY-SA 3.0 |
| [GareSaintBrès1900](https://commons.wikimedia.org/wiki/File:GareSaintBr%C3%A8s1900.jpg) | Saint-Brès building before demolition, **period only** | about 1900 | Public domain |
| [Nîmes spoorviaduct](https://commons.wikimedia.org/wiki/File:N%C3%AEmes_spoorviaduct.jpg) | The viaduct "east of the station": semicircular masonry arches of different colours of stone, parapet, black portals and lattice masts, roofs, twin spires. **The key photo** | 5 Feb. 2014 | CC BY-SA 3.0 |
| [ZGC en UM2 à Vergèze - Codognan](https://commons.wikimedia.org/wiki/File:ZGC_en_UM2_%C3%A0_Verg%C3%A8ze_-_Codognan_par_Cramos.JPG) | Brown lattice catenary masts and portals, lamps, cypresses, a bridge far off | 29 July 2013 | CC BY-SA 3.0 |
| [Gare de Gallargues](https://commons.wikimedia.org/wiki/File:Gare_de_Gallargues_par_Cramos.JPG) | Plane trees and umbrella pines along the line, village behind | 29 July 2013 | CC BY-SA 3.0 |

**Missing**: Saint-Césaire (building, platforms: no Commons file), Valergues (footbridge, platforms), Saint-Brès today, Uchaud and Milhaud after 2013, Vergèze after the 2024 works, Lunel building front, Nîmes viaduct close-ups and island C/E buildings from the platforms, the shed from above at oblique angle.

Bridges and landscape: every other bridge and viaduct (Saint-Brès, Vidourle, Gallargues, Rhôny), the high-speed bridges, level crossings, water towers. A Wikimedia search by position near Gallargues, the Vidourle, the Rhôny and the canal returned no file.

## 5. Landscape

| KP | Side | What the driver sees | Priority |
|---|---|---|---|
| 63.9 - 62.4 | both | flat fields, orchards and vines, line on a 3 to 4 m embankment; netted orchard on the right at KP 64 | generated |
| 62.4 - 61.7 | L | Saint-Brès: N 113 alongside with a row of plane trees, old village | must |
| 61.7 - 59.4 | both | open fields, new housing, the high-speed line and its big skew bridge at KP 60.4 | must, the structure |
| 59.4 - 58.0 | both | Valergues, then pine and oak woods, vines, N 113 crossing | generated, vegetation |
| 58.0 - 56.0 | **L** | the BRL canal (turquoise water, concrete banks) runs beside and under the line; Lunel-Viel village on the right | must, water |
| 56.0 - 52.0 | both | Lunel: houses, activity zones (right), yard at KP 54-55 with freight wagons, three water towers | generated, towers checked |
| 52.0 - 50.0 | both | vineyards and fields, line on an embankment then in the Lunel cutting; canal and high-speed line | must, terrain |
| 49.6 - 48.3 | both | Vidourle: embankment, river with tall trees, long viaduct; canal on the right at KP 49 | must, water and terrain |
| 48.3 - 47.0 | both | Gallargues: village on a hill to the left, warehouses on the right, A9 interchange | must |
| 47.0 - 43.6 | both | vine plain, factory at KP 46, Rhôny and its trees, Mus cutting | generated |
| 43.6 - 42.7 | both | Vergèze-Codognan, close houses on both sides | near the station |
| 42.7 - 40.0 | both | olive groves, vines, garrigue; Perrier plant far right | generated, vegetation |
| 40.0 - 35.0 | **L** | the A9 runs alongside, 140 to 650 m, on the left; garrigue hills behind; Uchaud, Bernis and activity zones on the right | must, motorway |
| 35.0 - 33.3 | both | Milhaud: village on both sides, cutting | near the station |
| 33.3 - 31.0 | both | A9 crossing, market and logistics halls with solar roofs (right), freight sidings of Saint-Césaire | must, simplified |
| 31.0 - 28.0 | both | Saint-Césaire then west Nîmes: houses, blocks of flats, supermarket sheds, the line rising onto its fill | generated, dense |
| 28.0 - 26.3 | both | **on the viaduct above the city**: red tile roofs at eye level minus one storey, boulevards with trees along the arches, spires of Nîmes, low garrigue hills to the north (left) | must |

No wind turbine within 3 km [C, OSM]. No tunnel in the section [C, SNCF 2018].

## 6. Photos to take on site

From public places only, never from the tracks.

1. Nîmes: both faces of the viaduct along their whole length, arch by arch, with one known length in the picture.
2. Nîmes: the shed from below (ribs, joints, columns) and both its ends, from platforms A/B and C/E.
3. Nîmes: island C/E, the orange-roofed buildings, membrane canopy, cream cabin, stairs, furniture.
4. Nîmes: the front straight on and from 45°, pediments and capitals; the glass entrance from the side.
5. Nîmes: both throats and the signal portals, from the platform ends.
6. Saint-Césaire: building from both sides, the three platforms, the crossing.
7. Gallargues, Aigues-Vives, Saint-Brès: what is left today, shelters and buildings.
8. Vergèze, Uchaud, Milhaud: platforms and shelters in their present state.
9. Nîmes viaduct: both sides of several arches, one straight elevation with a person for scale, the parapet, a count of arches between two streets.
10. Saint-Brès, Vidourle, Gallargues-La Cubelle and Rhôny viaducts from below, side view.
11. Both high-speed line bridges (KP 60.4 and 49.97) from the paths beside the line.
12. A9 bridge near Saint-Césaire, N 106 bridge, bridges over Avenue Jean-Jaurès.
13. The five level crossings, both sides, with the barrier type.
14. Water towers at KP 57.85, 54.26, 52.33, 31.56.
15. Valergues: footbridge and shelters.
16. From the train, both windows, a video from Baillargues to Nîmes, and past the station to KP 26.3.

## 7. Rights

Not legal advice.

| Object | Risk | Proposal |
|---|---|---|
| Nîmes front (1840s, pediments 1947) and viaduct | Low for the 1840s work; 1947 architect [?] | Model them, without the SNCF logo |
| Nîmes concrete shells, 1947 | [?]: author not identified, may still be protected | Model the plain shells; look up the author |
| Nîmes glass entrance box, redeveloped forecourt and Avenue Feuchères basins | Unknown: recent works, designers [?] | Plain glass box, plain paving and basins |
| Lunel building (2009), Vergèze interchange (2024), Gallargues hall refit (2019-2024) | Unknown: recent works, architects [?] | Plain volumes |
| Lunel subway murals | **High**: recent artwork, author [?] | Do not reproduce (not visible from the cab) |
| Posters, shop signs, adverts, bus liveries | Third-party works and marks | Invent or leave blank |
| Logos: SNCF, liO, Tango, shops | Trade marks | Never reproduce |
| Nîmes viaduct (1840s), older bridges, level crossings, water towers | Low | Model them |
| High-speed line structures (2014-2017) | Unknown, architect not checked | Plain shapes, no architectural detail |
| Perrier plant, supermarkets and halls | Trade marks | Plain volumes, no name, logo or bottle shape |

## 8. Gaps and conflicts in the data

- **Platform lengths**: SNCF list against OSM and LiDAR at Lunel-Viel, Lunel, Uchaud; Valergues is missing from the SNCF list.
- **Platform heights** differ by side at Gallargues and Vergèze (cant or a real difference [?]).
- **Valergues footbridge**: in SNCF and OSM and seen on the orthophoto, absent from the LiDAR surface.
- **Bernis**: no trace; dates and exact former position [?].
- **Aigues-Vives shelters**, **Lunel's old left-hand shed**: photos of 2013 and 2009, present state [?].
- **Nîmes**: track count of Wikipedia (5, 4 with platforms) agrees with OSM; platform letters come from SNCF and OSM. Which tracks are V1 and V2 inside the station is taken from OSM (track 2 = A; V1 joins C at the ends).
- **Nîmes shell count and width**: from the orthophoto and LiDAR, no drawing found.
- **Nîmes arches under the deck**: not counted; BD TOPO gives no viaduct geometry used here.
- KP from `kp.py`, about 15 m accuracy; building positions come from BD TOPO and are better than that.
- **Nîmes viaduct length**: SNCF 1519 m, Structurae 1569 m (read through a search summary; the page refused automated reading), OSM bridge ways 1564 m. Number of arches: 172 + 15 from the SNCF label, not counted on a photo. Structurae says about 10 m high; LiDAR gives 5.5 to 7.8 m from ground to rail.
- **Viaducts and bridges**: shape, material and number of spans [?] for Saint-Brès, Vidourle, Gallargues-La Cubelle, Rhôny and all small rail bridges. The LiDAR ground model removes the decks, the orthophoto only shows them from above.
- **Clear heights** under rail bridges are not measured; "above the ground" is read beside the structure.
- **Valergues footbridge**: on the orthophoto, OSM and SNCF, but not in the LiDAR surface.
- **Water tower KP 44.4**: BD TOPO 28.5 m, OSM 48 m.
- **SNCF coordinates** of bridges and crossings agree with their KPs within 10 m in this section (unlike Montpellier).
- **SNCF bridge list of 2018** has nothing for the high-speed structures (they belong to line 834000).
- **Level crossings**: barrier types from OSM, not checked on photos; road widths and markings [?].
- **Churches and hills** further than about 500 m: only the main ones are listed; visibility from the cab is not checked.
- **Gradients**: SNCF has them from KP 46.35 to 52.76 only (and in the Nîmes tracks); the rest is from the LiDAR. The level of the rails from KP 27.15 to 27.8 is from the surface model.

## 9. Sources

- SNCF open data, `ressources.data.sncf.com`: stations, platforms, road bridges, footbridges, underpasses, level crossings, earthworks, track shapes, speed, gradients. ODbL or Licence Ouverte, to check per dataset.
- SNCF 2018 copies on `signal.eu.org`: rail bridges, tunnels, curves, signals. ODbL.
- IGN, `data.geopf.fr`: BD TOPO, BD ORTHO, LiDAR HD ground and surface. Licence Ouverte 2.0.
- OpenStreetMap through Overpass, 28 December 2026. ODbL.
- French Wikipedia articles of the stations (Nîmes, Saint-Césaire, Milhaud, Uchaud, Vergèze-Codognan, Aigues-Vives, Gallargues, Lunel, Lunel-Viel, Valergues-Lansargues, Saint-Brès-Mudaison). CC BY-SA.
- Wikimedia Commons categories of the same stations.
- Wikimedia Commons (photos above); Structurae, [Nîmes viaduct](https://structurae.net/en/structures/nimes-viaduct), through a search summary only.
