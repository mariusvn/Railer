# Survey: Vic-Mireval - Frontignan - Sète

Roadmap task D2. Desk survey made on 27 December 2026 from open data, press releases and photos. Nobody went on site.

**Conventions**

- **[C]** confirmed, source given. **[E]** estimated, method given. **[?]** unknown.
- *Left / right*: seen by a driver running **towards Sète**. Left is the sea side, right is the Gardiole / Thau side.
- *KP*: kilometre point of line 810000, Tarascon - Sète-Ville. KPs marked `~` were computed by projecting coordinates on the OSM track, calibrated at Vic-Mireval. Error: about 10 m, checked on four SNCF points.
- *NGF*: height above sea level.
- Measuring methods:
  - **BDT**: IGN BD TOPO, building footprint (smallest rectangle around it) and height at the eaves. Planimetric accuracy is 2.5 m for some objects.
  - **ORT**: IGN orthophoto, flown in July 2024, straightened along the track. About ±0.5 m.
  - **LID**: IGN LiDAR HD, 0.5 m grid. About ±0.2 m on flat surfaces. Narrow tops (pediments, chimneys) are underestimated.
  - **OSM**: OpenStreetMap geometry, about ±2 m.

## Read this first

1. **Vic-Mireval has no station building any more.** The derelict one is on the 2018 orthophoto and in every photo found, but absent from the 2021 and 2024 orthophotos. Only two small shelters remain.
2. **The canal bridge at Frontignan was replaced in November 2021.** Photos before that date show the old riveted bridge.
3. **Frontignan station will move about 400 m south**, on the former refinery. Announced dates vary: 2028, 2028-2029 and 2030. The current station is still the one in service.
4. **Sète has a new footbridge (2024) drawn by a living practice**, AdN Architectes. It cannot be hidden: it crosses all the tracks next to the train shed. The road bridge Sadi-Carnot (2019, STRATES) is in the same case. See [Rights](#6-rights).
5. **Recommended period: summer 2026.** It is the state with the best photos of Sète.

## 1. The section

| Item | Value | Status |
|---|---|---|
| Line | 810000, Tarascon - Sète-Ville | [C] SNCF |
| Vic-Mireval | KP 90.634 | [C] SNCF station list |
| Frontignan | KP 97.695 | [C] SNCF station list |
| Sète | KP 104.530 | [C] SNCF station list |
| Length | 7.06 km + 6.84 km = **13.90 km** | [C] KP difference |
| Tracks | 2 (V1 left, V2 right). Sète: 4 platform tracks A, V1, V2, D, signed A, B, C, D | [C] SNCF platform list, OSM, photos |
| Track spacing | 3.6 m in open line, about 5.3 m through Frontignan, 8 to 10 m between V1 and V2 at Sète | [E] OSM |
| Electrification | 1500 V DC overhead | [C] SNCF |
| Signalling | Automatic colour-light block | [C] SNCF |
| Two-way running | Reversible (IPCS): V1 to KP 97.944, V2 to KP 98.039. Signalled both ways from there to KP 105.436 (V1) and 105.518 (V2), and on A and D | [C] SNCF |
| Speed | 160 km/h to KP ~103.6, then 90 on main tracks. 60 on tracks A and D and over the Foch bridge | [C] OSM. SNCF confirms 160 as line maximum and 60 on the bridge |
| Tunnels | None | [C] SNCF 2018 list, OSM |
| Level crossings | **One**: PN 64, KP 94.465, road D114E5 ("CD 114-5" at SNCF), automatic half barriers, lights, bell | [C] SNCF, OSM |
| Foot crossing | Vic-Mireval, KP 90.635, public, no barrier | [C] SNCF, OSM |

### Gradients, track V2

[C] SNCF. The dataset has nothing for V1 in this section: use the V2 values for both tracks. `+` climbs towards Sète.

| KP | ‰ | KP | ‰ |
|---|---|---|---|
| 90.000 - 90.491 | +2.0 | 96.228 - 96.808 | +1.8 |
| 90.531 - 90.620 | -4.0 | 96.808 - 97.450 | +3.1 |
| 90.620 - 90.800 | 0 | 97.450 - 97.748 | **+6.1** |
| 90.800 - 91.781 | -0.2 | 97.748 - 97.800 | 0 (canal bridge) |
| 91.781 - 92.000 | +0.5 | 97.800 - 98.050 | **-6.1** |
| 92.000 - 92.780 | -0.5 | 98.050 - 104.022 | not in the data |
| 92.780 - 96.228 | 0 | 104.022 - 104.165 (A and D) | +3.0, then level through the station |

The hump over the canal at Frontignan is the only relief a player will notice. Rail level: 2.6 m NGF at Vic-Mireval, 1.8 near KP 95.7, 6.1 on the canal bridge, 3.5 at Sète [E, LID].

### Curves

[E] Radius computed on OSM geometry over 400 m, ±15 %. Use the SNCF curve file (2018 copy, 122 MB, not downloaded here) for the real values.

| KP | Direction | Radius | Note |
|---|---|---|---|
| ~90.9 - 91.2 | left | ~2800 m | after Vic-Mireval |
| 91.8 - 96.5 | | straight | about 4.7 km, heading 208° |
| ~96.5 - 97.6 | left | ~2400 m | into Frontignan |
| ~98.5 - 100.6 | **right** | **~1600 m** | around the oil depot, the longest curve |
| ~101.2 - 101.6 | right | ~2500 m | La Peyrade |
| 101.6 - 104.4 | | straight | heading 254°, Mont Saint-Clair ahead on the left |
| ~104.4 - 104.8 | right | ~1900 m | Sète platforms |
| ~105.0 - 105.4 | right | ~500 m | after the Foch bridge, outside the section |

### Bridges, in order

| KP | Object | Dimensions |
|---|---|---|
| ~90.52 | Small rail bridge over a ditch or track | about 10 m [E, OSM] |
| 91.362 | Road D114 **over**, plus two cycle footbridges | deck about 11.5 m wide, top 7.2 m above rail [E, LID] |
| ~91.74, ~91.79 | Two rail bridges over La Robine and its flood channel | 10 m and 14 m [E, OSM] |
| 92.031 | Road D114E3 **over** | about 13.5 m wide along the track, top 7.4 m above rail [E, LID] |
| ~93.09, ~96.16 | Small rail bridges | 6 to 7 m [E, BDT] |
| 95.671 | Road D612 **over** | about 14.5 m wide along the track, top 7.9 m above rail [E, LID] |
| ~97.64 | Rail bridge over a street, north of Frontignan station | about 5 to 7 m [E, OSM and BDT] |
| **97.770** | **Canal du Rhône à Sète and two quays** | see section 3 |
| ~97.87 | Rail bridge over a road | about 10 m [E, OSM] |
| 100.127 | Rail bridge over an old path | 8 m [C, SNCF 2018] |
| 102.144 | Road D600 **over**, twin decks | about 11 m each, top 7.0 m above rail [E, LID] |
| 102.284 | Canal de la Peyrade | 19 m [C, SNCF 2018] |
| 104.822 | Road D2 viaduct **over** | about 15 m wide along the track, top 6.8 m above rail [E, LID] |
| **104.878** | **Pont Maréchal Foch**, bascule bridge, Canal de Sète (Bordigue) | see section 3 |

The Foch bridge is 350 m **after** the Sète stop. It is outside the section but fully visible from the platforms, so it must be modelled.

## 2. Stations

### 2.1 Vic-Mireval, KP 90.634

| Item | Value | Status |
|---|---|---|
| Position | 43.500777 N, 3.799520 E / L93 764687, 6267182 | [C] SNCF |
| Traffic | 76 584 passengers in 2025, unstaffed halt | [C] SNCF |
| Station building | **Demolished between June 2018 and August 2021** | [E] by comparing IGN orthophotos |
| Tracks, platforms | 2 tracks, 2 facing side platforms | [C] photos, ORT |
| Platform length | about **163 m**, KP ~90.638 to ~90.801, both sides | [E, ORT]. Missing from the SNCF platform list |
| Platform width | left about 2.5 to 3 m, right about 4 m | [E, ORT and LID] |
| Platform height | 0.6 to 0.7 m above track level, so probably the usual 0.55 m above rail | [E, LID] |
| Footbridge, underpass | None. Level foot crossing at the Montpellier end | [C] SNCF, photos |

**Shelters** (one per platform, KP ~90.645 to ~90.651, facing each other)

- Footprint about 5.8 x 4.3 m [E, ORT and LID]. BDT gives 8.7 x 4.1 and 7.5 x 5.2 m and probably includes the paving. Ridge 3.7 m above the platform [E, LID].
- Two-pitch roof in half-round clay tiles, ridge parallel to the track. Off-white render, square corner pillars with marked horizontal joints. Wide opening on the track side with a low wall, small side openings. Row of single seats, poster frame, name sign on the lintel.

**Platforms and furniture**, from 2017-2018 photos: dark asphalt, wide white edge with tactile strip and yellow line, yellow hatching near the crossing, grey lamp posts with flat heads, white welded-mesh fences, galvanised railings, ticket machine, small equipment cabin on the right before the crossing.

**Old building** (optional, only for a pre-2020 scene). Right side, KP ~90.676 to ~90.687, centre L93 764646, 6267155. About 11 x 6 m [E, 2018 orthophoto]. Two storeys, three bays, ochre render, white stone surrounds, two-pitch tile roof, brick chimney. Height [?]. A postcard shows it with a track-side canopy.

**Surroundings**: plane trees and oleanders behind the left platform, road D612 about 20 m to the left and parallel, small car parks on both sides, plastic greenhouses 60 m to the right (4.3 m high, BDT), fields, the Gardiole ridge behind on the right. The halt is between the two villages, not in either.

### 2.2 Frontignan, KP 97.695

| Item | Value | Status |
|---|---|---|
| Position | 43.444883 N, 3.758960 E / L93 761465, 6260938 | [C] SNCF |
| Building centre | L93 761445, 6260943, right side | [C] BDT |
| Traffic | 536 745 passengers in 2025, staffed ticket office | [C] SNCF, OSM |
| Tracks, platforms | 2 tracks, 2 side platforms | [C] SNCF |
| Platform length | V1: **413 m**, KP 97.337 to 97.750. V2: **419 m**, KP 97.337 to 97.756 | [C] SNCF |
| Platform width | left about 3.5 m, right about 3 m, narrowing to 2 to 3 m in front of the building | [E, ORT and LID] |
| Platform height | **low**, about 0.35 m above track level | [E, LID] |
| Link between platforms | Underpass, no lift, not step-free | [C] Wikipedia. Stair positions [?] |

**The building stands on two levels.** This is the key to the model.

- **Street level** is about 1.5 m NGF, platforms are at 6.3 m: 4.8 m of difference [E, LID].
- **Lower volume, street side**: front about 23 m long, parapet 5.3 m above the street [E, LID]. Its flat roof is at 5.9 m NGF, almost platform level.
- **Upper volume, platform side**: about 25 x 10 m, KP ~97.693 to ~97.718. Ridge 5.1 m above the platform [E, ORT and LID]. One storey.
- Whole footprint: 27.5 x 20.4 m, 452 m² [C, BDT]. BDT height 6.8 m, storeys not given.

*Street front* (2008 and 2024 photos): cream render, row of large semicircular bays with dark glazed doors, plain parapet, **rounded flat concrete canopy** at the left corner. To its left, a stone retaining wall with blind arches filled with rubble masonry. Above it, a **stone clock turret** with a curved pediment and pilasters, and the station name carved at its base.

*Platform side*: cream render, two-pitch roof in mechanical tiles, gable with the name in a dark frame, dark arched door. **Canopy on wrought-iron brackets**, painted cream-ochre, about 20 m long [E, ORT]. Its edge is about 2.7 m above the platform [E, LID].

*Other objects*: tiled shelter on the left platform, 10.9 x 3.2 m, KP ~97.705 [C, BDT]. A second small building on the right with barred windows, further north. Garden between the two with pollarded plane trees and a hedge. Concrete and steel catenary masts, old lamp posts with round heads.

**Date and architect**: [?]. The street front looks like the 1930s [E, style only]. The town was bombed on 25 June 1944 [C, memorial plaque in OSM].

**Surroundings**: forecourt car park with palms, terraced houses of two and three storeys on the right, warehouses and a long residential-looking building on the left before the station, canal and quays immediately after.

**Planned change**: the new station would be on the right, about 400 m further south, KP ~98.1 [C for the 400 m, public tender]. The fate of the current building is [?].

### 2.3 Sète, KP 104.530

| Item | Value | Status |
|---|---|---|
| Position | 43.412799 N, 3.696609 E / L93 of building centre 756445, 6257307 | [C] SNCF, BDT |
| Traffic | 1 647 112 passengers in 2025 | [C] SNCF |
| Platforms | 3: side platform (A), island (V1 / V2), island (D) | [C] SNCF, photos |
| Platform length | **496 m** each, KP 104.187 to 104.683 | [C] SNCF |
| Platform width | side about 6 to 8 m, first island about 6 m, second island about 8.5 m | [E, LID] |
| Platform height | about 0.6 m above track level, so probably 0.55 m above rail | [E, LID] |
| Opened | 22 April 1857 as the Midi company station | [C] Wikipedia |

**Station building**, left side, KP ~104.495 to ~104.59

- Footprint **98.5 x 13.7 m** plus a central projection about 22 m wide and 5 m deep [C, BDT; E, ORT].
- Heights above the forecourt (4.0 m NGF) [E, LID]: cornice 7.1 m, roof ridge 9.0 m, side pediments 8.1 m, central pediment **at least 11.1 m**. Flagpole [?].
- One tall storey. Pale limestone, dressed stone around the bays. Long row of semicircular bays with grey-green joinery, five in the centre. Pilasters, moulded cornice. **Central clock pediment** with scrolls, and a low segmental pediment at each end of the centre and wings. "GARE DE SETE" in thin metal letters. Low hipped roof in red-brown tiles.
- Track-side wall: ochre render, stone arches, same bays.
- **Date**: the arcades, the clock pediment and the side pediments are already on a postcard from before 1914 [C]. It shows a long glazed canopy on the forecourt, now removed. Construction date of this front and architect: [?].

**Train shed**, over tracks A, V1, V2 and D

- **98.7 x 31.5 m** [C, BDT]. Two equal gabled spans, ridges about 16.3 m apart, 11.2 m above rail. Valley and outer eaves about 8 m above rail [E, LID].
- Two rooflights about 79 x 5.5 m [E, ORT].
- Riveted lattice trusses, open lattice gable beams, slim cast-looking columns on the first island, all painted **green**. Red-brown verge boards, dark grey roof. The north side is a masonry **arcade wall** with open bays.

**Footbridge**, KP ~104.597, just after the shed

- **71 x 4 m**, bow-string, one span [C, town and contractor]. About 108 m with its stairs [E, BDT]. Installed from November 2023, opened in 2024 [C].
- Off-white steel twin arches joined by cross tubes, thin hangers, dark mesh screens over the tracks. Dark grey steel stairs, glazed lift towers with dark frames. Four lifts [C, press]; Structurae lists three.
- Height over the rails: [?].

**Underpass**: still in use in 2026 [C, photos]. White bevelled tiles with a blue-green line, green metal railings around the stairs, KP 104.530 [C, SNCF].

**Forecourt and surroundings**: pale mineral square with trees (2019), tall lattice light masts, benches; bus stops to the east; two-storey tiled building at KP ~104.48; three-storey grey stone building and large railway sheds to the west (81.8 x 34.3 m and 53.1 x 23.7 m, BDT); canal and moored boats in front, with the road bridge Pont de la Gare. Right side: sidings, traction substation, 170-space car park opened in January 2026, then the Étang de Thau.

## 3. Landmarks, in order

Distances are from the track to the nearest edge, or to the centre for buildings (OSM, BDT).

| KP | Side | Object | Distance | Size | Priority |
|---|---|---|---|---|---|
| 89.9 | R | Mireval, Sainte-Eulalie church and village | 490 m | bell tower about 29 m [E, LID] | nice |
| 88 - 97 | **R** | **Massif de la Gardiole**: Pioch de Camille 224 m, Pioch Noir 216 m, Pioch Madame 151 m | 1.4 to 3.1 km | summits [C] OSM, checked with LID | **must**, terrain |
| 90 - 91 | L | La Palus marsh, Étang de Vic behind | 165 m, 600 m | lagoon about 4.9 km long | **must** |
| 91.6 | L | Vic-la-Gardiole village, fortified Sainte-Léocadie church | 480 m | church 35 x 12 m, 15.7 m high [C, BDT] | **must**, simple |
| 92 - 97 | L | Marsh, then Étang d'Ingril | nearest 80 m (KP 95.4), Ingril 360 m (KP 97.6) | about 4.2 km long | **must** |
| 94.5 | both | PN 64 level crossing | 0 | | **must** |
| 95.2 - 96 | R | Barnier industrial estate | 30 to 200 m | sheds | nice, generated |
| 97.5 | R | Frontignan, Saint-Paul church tower | 360 m | crenellated stone tower, about 32 m [E, LID] | **must** |
| **97.77** | both | **Canal bridge**: two separate white steel decks, steel railings, stone abutments, short concrete end spans over the quays | 0 | **46 m** long [C, railway inventory]; decks from November 2021 [C]; track about 5.7 m above the quays [E, LID] | **must** |
| 97.80 | R | Lift bridge of road D129: grey steel deck, four towers clad in grey metal | 35 m | deck about 21 m [E, BDT]; tower height [?] | **must** |
| 97.98 | R | Quai Voltaire footbridge, 2025 | 270 m | 40 m long, 5 m high [C, press] | nice |
| 97.9 - 98.3 | L | Sports grounds with floodlights, bullring | 40 to 350 m | masts about 29 m (one value, BDT) | nice |
| 97.9 - 98.6 | R | Former Mobil refinery: 11 ha cleared, one derelict office building kept | 20 to 300 m | handed to the town on 27 May 2026 [C, press] | **must**, empty ground |
| **98.7 - 99.9** | **R** | **GDH oil depot**: about 25 white cylindrical tanks | nearest 59 m | near ones 28 to 31 m across, 11 to 20 m high; far ones 43 to 84 m across, up to 21 m high [C, BDT] | **must**, one parametric model |
| 98.5 - 100 | L | Wide channel to the fishing port, beach houses behind | about 240 m | | **must**, water |
| 100.1 - 100.5 | L | Fishing port, cold store | 180 m | 131 x 73 m, 12.5 m high [C, BDT] | nice |
| 100.5 - 101.8 | **L** | **The sea, right beside the line** | **47 m** at KP 100.87 | | **must** |
| 100.6 - 101.6 | R | La Peyrade lagoon | 85 m | | **must**, water |
| 101.4 - 102.6 | both | La Peyrade yard, sidings and road D600 bridges | 0 | | **must** |
| 102.3 | both | Canal de la Peyrade, crossed then followed on the left | 0, then 190 m | 19 m bridge [C, SNCF] | **must** |
| 102.6 | R | SETOM waste-to-energy plant | 114 m | main block 47 x 17 m, 36.9 m high [C, BDT]; chimney height [?] | **must** |
| 102.5 | L | Saipol silos, commercial port, cranes | 900 m to 1.2 km | silos up to 49.9 m high [C, BDT] | **must**, skyline |
| 103.0 - 104.2 | R | Eaux Blanches industrial estate, 63 kV line | 200 m and more | | nice, generated |
| 104 | L | Bassin du Midi marina | 160 m | | nice |
| 104.3 - 105 | R | Étang de Thau and La Pointe Courte fishing quarter | about 200 m | small huts and houses | **must** |
| 104.6 | L | Saint-Pierre church | 610 m | tower about 28 m [E, LID] | nice |
| 104.55 | L | Pont de la Gare, road swing bridge | 113 m | about 66 m [E, OSM] | nice |
| **104.82** | both | Road D2 viaduct, curved concrete | 0 | top 6.8 m above rail [E, LID] | **must** |
| **104.88** | both | **Pont Maréchal Foch** | 0 | see below | **must** |
| 104.85 | L | Pont Sadi-Carnot, white road bascule bridge, 2019 | 40 m | 48 x 11 m [C, Setec]; the builder gives 56 x 13 m | **must**, simplified, see rights |
| **105.2** | **L** | **Mont Saint-Clair**: wooded hill covered with houses, cross and chapel at the top | 1.1 km | 176 m [C, OSM, checked with LID]; summit L93 755468, 6256140 | **must**, terrain, visible from KP ~98 |

### Pont Maréchal Foch

[C] SNCF Réseau presentation of 1 July 2020:

- Scherzer rolling bascule bridge, in service since **1932**, the only one of its kind on the national network.
- Length **58.80 m**, width about **15 m**, overall height **17.4 m**, mass 1800 t including a 900 t counterweight.
- Riveted steel deck between two Warren side trusses, double track, 60 km/h.
- SNCF plans to replace it around 2030-2035.

Overall length with approaches: 84 m [C, railway inventory]. The moving leaf rolls back towards Béziers: counterweight and curved rolling tracks are on the **far** (west) bank, the lattice tower holding the catenary is on the **Sète** bank. Painted very light grey.

One inventory says trains cross with pantographs lowered. No SNCF source confirms it: check before scripting anything.

## 4. Reference photos

All links are for looking only. "Good" means the photo was opened and shows the right object.

### Vic-Mireval

| Photo | Shows | Date | Licence |
|---|---|---|---|
| [Gare de Vic-Mireval (été 2018)](https://commons.wikimedia.org/wiki/File:Gare_de_Vic-Mireval_(été_2018).JPG) | Cab view towards Sète: both shelters, both platforms, crossing. Good | 7 July 2018 | CC BY-SA 4.0 |
| [Vic - Mireval vers Montpellier](https://commons.wikimedia.org/wiki/File:Vic_-_Mireval_vers_Montpellier_par_Cramos.JPG) | Platforms towards Montpellier, old building (now gone). Good | 15 Aug. 2017 | CC BY-SA 4.0 |
| [Mireval gare 1](https://commons.wikimedia.org/wiki/File:Mireval_gare_1.jpg) | Shelter, front. Good. Platform since rebuilt | 4 Dec. 2011 | CC BY-SA 4.0 |
| [Mireval gare 2](https://commons.wikimedia.org/wiki/File:Mireval_gare_2.jpg) | Old building, track side | 4 Dec. 2011 | CC BY-SA 4.0 |
| [Postcard](https://commons.wikimedia.org/wiki/File:Vic-la-Gardiole_la_gare_-_Archives_départementales_de_l’Hérault_-_FRAD034-2FICP-01906-00001.jpg) | Old building with canopy | about 1900 | Public domain |

**Missing**: anything after 2018, shelter sides and rear, car park side, ground where the building stood.

### Frontignan

| Photo | Shows | Date | Licence |
|---|---|---|---|
| [Frontignan gare](https://commons.wikimedia.org/wiki/File:Frontignan_gare.JPG) | Street front with canopy and clock, partly hidden by cars and palms. Good | 14 July 2008 | CC BY-SA 4.0 |
| [Gare 257](https://commons.wikimedia.org/wiki/File:Frontignan_(34)_Gare_257.jpg) | Clock turret and retaining wall, close-up. Good | 13 Apr. 2024 | CC BY-SA 4.0 |
| [Gare 258](https://commons.wikimedia.org/wiki/File:Frontignan_(34)_Gare_258.jpg) | Platform side from the opposite platform, garden, second building. Good | 13 Apr. 2024 | CC BY-SA 4.0 |
| [Gare de Frontignan, Z 27765](https://commons.wikimedia.org/wiki/File:GARE_DE_FRONTIGNAN_(16898094030).jpg) | North gable and platform canopy. Good | 6 Apr. 2015 | CC BY 2.0 |
| [Z 27891](https://commons.wikimedia.org/wiki/File:Z_27891_(16463189424).jpg) | Platform, canopy from below, tiled shelter opposite | 6 Apr. 2015 | CC BY 2.0 |
| [Gare de Frontignan (été 2018)](https://commons.wikimedia.org/wiki/File:Gare_de_Frontignan_(été_2018).JPG) | Cab view of the far ends of the platforms, catenary | 7 July 2018 | CC BY-SA 4.0 |
| [Frontignan 2026](https://commons.wikimedia.org/wiki/File:Frontignan_2026.jpg) | Name sign | 6 Aug. 2026 | CC BY-SA 4.0 |

**Missing**: whole street front without obstacles, rounded canopy, south gable, underpass and stairs, left platform shelter from the front, roofs.

### Sète

| Photo | Shows | Date | Licence |
|---|---|---|---|
| [Gare 301](https://commons.wikimedia.org/wiki/File:Sète_(34)_Gare_301.jpg), [302](https://commons.wikimedia.org/wiki/File:Sète_(34)_Gare_302.jpg) | Street front, centre and pediment. Good | 13 Apr. 2024 | CC BY-SA 4.0 |
| [TER TGV 2026 43](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_43.jpg) | Whole street front, square, masts. Good | 12 July 2026 | CC BY-SA 4.0 |
| [Station 2025 4](https://commons.wikimedia.org/wiki/File:Sète_station_2025_4.jpg) | Five central bays, straight on. Good | 8 June 2025 | CC BY-SA 4.0 |
| [TER TGV 2026 24](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_24.jpg) | East gables of the shed on axis. Good | 12 July 2026 | CC BY-SA 4.0 |
| [TER TGV 2026 21](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_21.jpg), [23](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_23.jpg) | West side: footbridge in front of the shed. Good | 12 July 2026 | CC BY-SA 4.0 |
| [Station 2025 6](https://commons.wikimedia.org/wiki/File:Sète_station_2025_6.jpg), [Sete Gare SNCF 03](https://commons.wikimedia.org/wiki/File:Sete_Gare_SNCF_03.JPG) | Inside the shed: trusses, columns, arcades. Good | 2025, 2012 | CC BY-SA 4.0, CC0 |
| [Marquises depuis la voie C](https://commons.wikimedia.org/wiki/File:Gare_de_Sète_sous_les_marquises_depuis_la_voie_C_(2018).JPG) | Inside the shed, along the track | 7 July 2018 | CC BY-SA 4.0 |
| [TER TGV 2026 36](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_36.jpg), [41](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_41.jpg), [35](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_35.jpg) | Footbridge deck, arches, lift tower. Good | 12 July 2026 | CC BY-SA 4.0 |
| [TER TGV 2026 37](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_37.jpg), [42](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_42.jpg) | North and south stairs | 12 July 2026 | CC BY-SA 4.0 |
| [TER TGV 2026 13](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_13.jpg), [18](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_18.jpg) | Underpass and its stairs | 12 July 2026 | CC BY-SA 4.0 |
| [Postcard, Pont de la Gare](https://commons.wikimedia.org/wiki/File:INCONNU_7_-_CETTE_-_Le_Pont_de_la_Gare.JPG) | Building before 1914, proof of its age | before 1914 | Public domain |

The [Commons category](https://commons.wikimedia.org/wiki/Category:Gare_de_Sète) holds 130 files, including 65 from July 2026. Only a part was opened.

**Missing**: side view of the whole footbridge, end walls of the building, outside of the north arcade wall, roofs.

### Bridges and landscape

| Photo | Shows | Date | Licence |
|---|---|---|---|
| [Foch 01](https://commons.wikimedia.org/wiki/File:Pont_Maréchal_Foch,_Sète,_Hérault_01.jpg), [02](https://commons.wikimedia.org/wiki/File:Pont_Maréchal_Foch,_Sète,_Hérault_02.jpg), [04](https://commons.wikimedia.org/wiki/File:Pont_Maréchal_Foch,_Sète,_Hérault_04.jpg), [05](https://commons.wikimedia.org/wiki/File:Pont_Maréchal_Foch,_Sète,_Hérault_05.jpg) | From the Sète bank: closed, opening (02), tower. Good | 11 Aug. 2013 | CC BY-SA 3.0 |
| [Foch, Pointe-Courte](https://commons.wikimedia.org/wiki/File:Pont_Maréchal_FOCH,_Sète.jpg) | North side with counterweight. Good | 3 May 2025 | CC BY 4.0 |
| [Inventory, PDF](http://www.inventaires-ferroviaires.fr/mx34/34301.07A.pdf) | Mechanism close-ups, history, both sides. Text read, pictures not reviewed | undated | All rights reserved |
| [Sadi-Carnot west](https://commons.wikimedia.org/wiki/File:Pont_Sadi_Carnot_(Ouest).jpg), [east](https://commons.wikimedia.org/wiki/File:Pont_Sadi_Carnot_(Est).jpg) | New road bridge. Good | 6 March 2024 | CC BY-SA 4.0 |
| [Frontignan canal bridge, inventory page](http://www.massifcentralferroviaire.com/fiches/fichepra.php?VARpontsrailsID=1208) | Old bridge in 2016, **new one in 2023**. Good | 2016, 2023 | All rights reserved |
| [Railway bridge, Frontignan 01](https://commons.wikimedia.org/wiki/File:Railway_bridge,_Frontignan_01.jpg) | Underside of the **old** bridge: do not model it | 2 Jan. 2015 | CC BY-SA 4.0 |
| [D129 bridge](https://commons.wikimedia.org/wiki/File:D129_bridge,_Frontignan,_Hérault_01.jpg), [Pont mobile](https://commons.wikimedia.org/wiki/File:Frontignan_pont_mobile.JPG) | Lift bridge. Good | 2015, 2008 | CC BY-SA 4.0 |
| [Église Saint-Paul](https://commons.wikimedia.org/wiki/File:Frontignan_-_Eglise_01.jpg) | Tower. Good | 30 Nov. 2019 | CC BY-SA 4.0 |
| [Gardiole depuis le clocher](https://commons.wikimedia.org/wiki/File:Frontignan_Gardiole_vue_depuis_clocher.JPG) | Hills from Frontignan | 28 July 2010 | CC BY-SA 4.0 |
| [Voie ferrée depuis la Gardiole](https://commons.wikimedia.org/wiki/File:Vic-la-Gardiole_voie_ferrée.JPG) | Line, marsh, Vic and sea from above. Good | 13 May 2012 | CC BY-SA 4.0 |
| [Sète vers l'est](https://commons.wikimedia.org/wiki/File:Sete_StClair_vers_Est_24082007.JPG), [canal de la Peyrade](https://commons.wikimedia.org/wiki/File:Canal_de_la_Peyrade,_Sète,_Hérault_01.jpg) | Industrial area, canal and tanks from Mont Saint-Clair | 24 Aug. 2007, 13 Sept. 2013 | CC BY-SA 3.0 |
| [Étang de Vic 01](https://commons.wikimedia.org/wiki/File:Étang_de_Vic,_Vic-la-Gardiole_01.jpg) | Lagoon with the outline of Mont Saint-Clair | 11 Nov. 2013 | CC BY-SA 3.0 |

**Missing**: oil depot, SETOM plant and La Peyrade yard at ground level; PN 64; D114, D114E3 and D612 bridges over the line; canal de la Peyrade rail bridge; Mont Saint-Clair seen from the line.

## 5. Photos to take on site

From public places only, never from the tracks. Hold a 1 m reference near the object when possible.

1. Frontignan: whole street front, straight on, early on a Sunday to avoid cars.
2. Frontignan: rounded canopy and clock turret, three-quarter view and close-up.
3. Frontignan: platform side, from the opposite platform, straight on, in three overlapping shots.
4. Frontignan: both underpass entrances, stairs and corridor.
5. Vic-Mireval: general view from each platform end, to confirm the 2026 state.
6. Vic-Mireval: one shelter, four sides, with a tape measure in the picture.
7. Sète: footbridge from the side, from the end of the D platform and from the north car park.
8. Sète: street front in five overlapping straight shots, end to end.
9. Sète: both end walls of the building, and the north arcade wall from the car park.
10. Sète: one truss, one column and one bay of the shed, close up.
11. Foch bridge: counterweight, curved track and rack from the west bank, both sides.
12. Foch bridge: a train crossing, to see whether pantographs stay up.
13. Frontignan canal bridge: both faces from the quays, and the underside.
14. Frontignan: D129 lift bridge, whole and one tower.
15. From the train, right window: oil depot, SETOM plant. A short video is enough.
16. From the train, left window: sea at La Peyrade, then Mont Saint-Clair approaching.
17. PN 64: from the road, both sides, barriers and signs.
18. The three road bridges over the line between Vic-Mireval and Frontignan.
19. Platform furniture in the three stations: lamp, bench, sign, bin, ticket machine.
20. Surfaces, flat and evenly lit: Sète limestone, ochre render, underpass tiles, Vic shelter tiles.

## 6. Rights

Not legal advice. French protection normally lasts 70 years after the author's death.

| Object | Risk | Proposal |
|---|---|---|
| Sète building and shed | Low. Front older than 1914, author unknown | Model it, without the SNCF logo |
| **Sète footbridge, 2024** | **High**. AdN Architectes, practice in activity | Ask permission, or model a plain arch footbridge with the same position and size |
| **Pont Sadi-Carnot, 2019** | **High**. STRATES, architect | Same: ask, or simplify |
| Quai Voltaire footbridge, 2025 | Medium, designer unknown | Simple shape, it is far away |
| Pont Maréchal Foch, 1932 | Low to medium. Engineering work, designer not identified | Model it; check the designer before publication |
| Frontignan station | Unknown date and author, probably 1930s | Find the author; departmental archives |
| Future Frontignan station | High. Landscape designer Atelier Alfred Peter on the interchange contract | Do not model it |
| Vic-Mireval shelters | Low | Model them |
| Logos: SNCF, liO, GDH, Saipol, port and shops | Trade marks | Never reproduce |

## 7. Gaps and conflicts in the data

- **LiDAR HD surface model**: the Foch bridge deck, the Sète footbridge and at least ten tanks of the oil depot are missing from it. Either they are filtered out as unclassified, or the flight was earlier. Use BD TOPO and drawings for them.
- **BD TOPO** nominally gives heights at the eaves, not at the ridge. It has no storeys for the three stations.
- **SNCF platform list** has no entry for Vic-Mireval. **SNCF 2018 rail bridge list** has no entry for the Frontignan canal bridge.
- **Sète platform tracks**: SNCF and OSM give 4, Wikipedia gives 5.
- **OSM track axes** are up to about 2 m off at Sète. Recalibrate on the orthophoto before placing platforms.

## 8. Sources

- SNCF open data, `ressources.data.sncf.com`: stations, platforms, level crossings, road bridges, underpasses, public crossings, gradients, electrification, block system, speed, two-way running, passenger counts. ODbL or Licence Ouverte, to check per dataset.
- [SNCF 2018 copies](https://signal.eu.org/blog/republication-de-fichiers-opendata-sncf-disparus/): rail bridges and tunnels.
- IGN, `data.geopf.fr`: BD TOPO, BD ORTHO 2018, 2021 and 2024, ORTHO-ASP 2025, LiDAR HD. Licence Ouverte 2.0.
- OpenStreetMap through Overpass, 27 December 2026. ODbL.
- Foch bridge: [SNCF Réseau presentation, 2020](https://www.hisse-et-oh.com/store/medias/sailing/5f2/070/c6c/original/5f2070c6c1c64576594b8040.pdf), [inventory](http://www.inventaires-ferroviaires.fr/mx34/34301.07A.pdf).
- Sadi-Carnot bridge: [Setec](https://ism.setec.fr/projets/pont-sadi-carnot-de-sete-34/).
- Sète works: [town](https://www.sete.fr/article/gare-de-sete-les-fondations-de-la-nouvelle-passerelle-sont-posees/), [NGE, names the architect](https://www.nge.fr/debut-des-travaux-de-mise-en-accessibilite-de-la-gare-de-sete-et-creation-dune-passerelle/), [north car park, 2026](https://www.agglopole.fr/wp-content/uploads/2026/01/Iauguration-Parking-Nord-Pole-dechanges-multimodal-de-la-Gare-de-Sete.pdf), [Wikipedia](https://fr.wikipedia.org/wiki/Gare_de_Sète).
- Frontignan bridge: [dates and history](https://echo-des-tribunes.com/herault-tribune/articles/frontignan-travaux-pour-le-remplacement-du-pont-ferroviaire), [length](http://www.massifcentralferroviaire.com/fiches/fichepra.php?VARpontsrailsID=1208).
- Frontignan new station: [tender, 2024](https://www.boamp.fr/telechargements/FILES/PDF/2024/11/24-125829.pdf), [award, 2025](https://www.boamp.fr/telechargements/FILES/PDF/2025/09/25-103373.pdf), [town, 2030 target](https://www.frontignan.fr/frontignan-la-peyrade-sur-les-rails/), [refinery site, May 2026](https://echo-des-tribunes.com/herault-tribune/articles/apres-40-ans-de-friche-petroliere-lancien-site-exxonmobil-depollue).
- Quai Voltaire footbridge: [press, 2025](https://echo-des-tribunes.com/herault-tribune/articles/frontignan-inaugure-en-fete-la-nouvelle-passerelle-et-le-quai-voltaire-reamenage).
