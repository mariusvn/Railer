# Survey: Baillargues - Montpellier Saint-Roch - Vic-Mireval

Desk survey made on 28 December 2026 from open data and photos. Nobody went on site. It continues `vic-mireval-sete.md` towards Nîmes.

**Conventions**

- **[C]** confirmed, source given. **[E]** estimated, method given. **[?]** unknown.
- *Left / right*: seen by a driver running **towards Sète**. Track V1 is on the left, V2 on the right.
- *KP*: kilometre point of line 810000. Computed from the length of the SNCF shape of V2. Error: about 15 m, checked on 25 road bridges and level crossings.
- *NGF*: height above sea level.
- Methods, as in the other survey: **BDT** IGN BD TOPO, **ORT** IGN orthophoto straightened along the track, **LID** IGN LiDAR HD at 0.5 m, **OSM** OpenStreetMap.

## Read this first

1. **The coordinates of the SNCF point datasets are wrong between KP 74 and 80, by up to 314 m along the track.** Stations, road bridges, rail bridges and signals are all affected. Their KPs are right. Example: the Vieussens bridge is KP 77.579 in the list, OSM and the orthophoto show it at KP 77.574, but the listed coordinates are 270 m away. Always place by KP.
2. **Montpellier Saint-Roch has six platform tracks, A to F.** The south half of the station is in the open air, the north half is under a slab, and the line arrives through a 455 m covered section.
3. **There is no high-speed junction near Baillargues.** The Saint-Brès link was never built [C, Wikipedia]. The bypass joins this line between KP 81.8 and 83.3, near Lattes and Villeneuve, with a flyover. That is inside our section.
4. **Saint-Aunès, Villeneuve and Vic-Mireval have no staffed building.** Saint-Aunès has lost its building, Villeneuve still has a closed one.
5. **Les Mazes-le-Crès (KP 70.4) closed in December 2011** [C]. The platforms have gone, the building remains.
6. Two motorways cross at KP 67.75, two more at KP 80.8 and 81.0.

## 1. The section

| Item | Value | Status |
|---|---|---|
| Line | 810000, Tarascon - Sète-Ville, two tracks | [C] SNCF |
| Stations | Baillargues KP 64.254, Saint-Aunès 68.385, Montpellier Saint-Roch 76.959, Villeneuve-lès-Maguelone 84.310, Vic-Mireval 90.634 | [C] SNCF station list |
| Length | Baillargues to Vic-Mireval **26.38 km**, to Sète 40.28 km | [C] KP difference |
| Closed stations on the way | Les Mazes-le-Crès 70.413, Montpellier-les-Prés-d'Arènes 78.576 (yard only) | [C] SNCF |
| Electrification, signalling | 1500 V DC, automatic colour-light block, KVB, GSM-R | [C] SNCF |
| Two-way running | IPCS outside Montpellier. Signalled both ways ("banal") on all tracks of the station: V2 KP 76.690 to 77.795, V1 76.735 to 77.842 | [C] SNCF |
| Speed | 160 km/h, 90 from KP 75.68 to 77.57 on V1 and V2, 60 on platform tracks A, C, E, F | [C] SNCF for the maximum, OSM for the rest |
| Tunnel | One: Montels, KP 71.901, 65 m | [C] SNCF 2018 |
| Level crossings | PN 37 (67.387), PN 39 (72.948), PN 45 (86.080), PN 47 (86.930) | [C] SNCF, OSM |

### Gradients

[E] From the LiDAR ground on the axis of V2, bridges and covers left out, straight lines within 0.45 m. The SNCF dataset has **nothing** here between KP 54.5 and 87.6 for the main tracks, only "level" for track 4 from KP 77.509 to 77.574 [C]. From KP 87.6 to 90.5 the SNCF values are used [C]. `+` climbs towards Sète.

| KP | Ground, NGF | ‰ | KP | Ground, NGF | ‰ |
|---|---|---|---|---|---|
| 63.6 - 64.3 | 24.2 to 24.8 | +0.7 | 76.0 - 76.8 | 27.4 to 25.9 | -1.9 |
| 64.3 - 67.6 | 24.8 to 30.2 | +1.7 | 76.8 - 77.5 | about 26.0 | 0 |
| 67.6 - 68.7 | 30.2 to 30.9 | +0.6 | 77.5 - 80.5 | 26.2 to 15.9 | **-3.5** |
| 68.7 - 70.1 | 30.9 to 34.2 | +2.2 | 80.5 - 81.0 | 15.9 to 14.7 | -2.0 |
| 70.1 - 71.1 | 34.2 to 34.6 | +0.5 | 81.0 - 81.8 | 14.7 to 11.8 | -3.8 |
| 71.1 - 71.9 | 34.6 to 32.4 | -2.6 | 81.8 - 83.0 | 11.8 to 7.7 | -3.4 |
| 71.9 - 72.3 | 32.4 to 32.3 | -0.2 | 83.0 - 84.0 | 7.7 | 0 |
| 72.3 - 75.0 | 32.3 to 26.7 | -2.0 | 84.0 - 85.1 | 7.7 to 4.6 | -2.6 |
| 75.0 - 75.6 | 26.7 to 26.4 | -0.4 | 85.1 - 86.5 | 4.6 to 3.0 | -1.1 |
| 75.6 - 76.0 | 26.4 to 27.4 | +2.1 | 86.5 - 89.7 | 3.0 to 2.6 | -0.1 |

The ground cannot be read under the covered section (KP 76.38 to 76.83), under the street at KP 77.13 and in the flyover (KP 81.82 to 81.94): the level is interpolated there.

### Curves, track V1

[C] SNCF curve file of September 2018. V2 is the same within a few metres, except in the station. The file gives circular radii only, transitions are part of the straights or arcs.

| KP | Direction | Radius | KP | Direction | Radius |
|---|---|---|---|---|---|
| 62.7 - 65.901 | | straight | 77.293 - 77.372 | left | 893 m |
| 65.901 - 66.779 | left | 1428, then 1315 m | 77.372 - 77.604 | left | 406, 476, 510 m |
| 66.779 - 68.872 | right | 1282, then 1428 m | 77.604 - 78.556 | | straight |
| 69.487 - 70.783 | left | 1388 m | 78.556 - 79.996 | right | 2500, 2941, 2777 m |
| 73.893 - 74.783 | left | 1388 m | 79.996 - 83.355 | | straight |
| **75.603 - 76.153** | left | **480 m** | 83.355 - 83.595 | right | 1612 m |
| **76.335 - 76.700** | right | **476 m** | 83.605 - 84.117 | left | 1388, straight, 1428 m |
| 76.700 - 76.965 | right | 1136, then **391 m** | 84.117 - 84.345 | right | 1851 m |
| 76.965 - 77.105 | | straight | 85.136 - 86.256 | right | 2777 m |
| **77.105 - 77.293** | left | **490 m** | 86.256 - 90.486 | | straight |

### Switches

[C] SNCF track shapes, with the KPs of both ends.

| Name | KP | Joins |
|---|---|---|
| J0654, J0656 | 65.407 - 65.490, 65.631 - 65.713 | V1 and V2, between Baillargues and Saint-Aunès |
| J0701 | 70.185 - 70.263 | V1 and V2, Les Mazes |
| J0764, J0765 | 76.483 - 76.562, 76.586 - 76.665 | V1 and V2, under the covered section |
| A, C, EE, FF | from 76.690, 76.735, 76.781, 76.861 | platform tracks, north end |
| J0772, J0774, J0777, J0778, J0779 | 77.278 to 77.976 | V1, V2, C, 4, south of the station |
| 4, 1BIS | 77.509 to 79.167, 78.000 to 78.951 | sidings towards the yard |
| J0791 | 79.180 - 79.262 | V1 and V2, south of the yard |
| J0825, J0830 | 82.592 - 82.802, 83.068 - 83.277 | V1 and V2 at the high-speed junction, 130 km/h |

### Signals

[C] SNCF copy of September 2018: 300 records between KP 60 and 91.6, of which 26 block signals, 46 carrés and 13 violet signals. Their KPs are right, their coordinates are not near Montpellier (see above). Signals changed since 2018 are not known.

## 2. Stations

### 2.1 Baillargues, KP 64.254

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 facing side platforms | [C] SNCF, ORT, photos |
| Platform length | about **225 m**: left KP 64.053 to 64.278, right KP 64.063 to 64.289 | [C, OSM; checked on ORT]. The SNCF list still has the old 150 and 130 m |
| Platform width | about 3 to 4 m, wider at the shelters | [E, ORT] |
| Platform height | 0.6 m above the ground between the rails, so probably 0.55 m above rail. NGF 25.3 | [E, LID] |
| Link between platforms | foot subway at KP 64.10, ramps and stairs on both sides | [E, ORT] |

- Works: new platforms in 2013, level crossing replaced by a road under the tracks in 2018 [C, Wikipedia].
- **One shelter per platform**, both about 13 m long, roof 4.3 m above the platform, flat metal roof with a slight slope, glass and perforated metal walls, station name on the front [C, photo 2017; BDT].
- Platform: grey concrete wall, dark asphalt, white tactile strip, yellow line. Grey fence on the back, white-grey lamp posts with two flat heads, station sign on a post.
- **Surroundings**: left, a bus station with a long pale kerb, a car park and a garden with a white curved theatre-like square at KP 64.25; right, a car park with trees and solar roofs, warehouses, a long hedge of reeds. Large plane trees over the left platform, KP 64.17 to 64.27. Old brown lattice catenary masts.

### 2.2 Saint-Aunès, KP 68.385

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 side platforms, no building | [C] photos, Wikipedia |
| Platform length | about **128 m**, KP 68.346 to 68.474, both sides. Useful length 126 m (V1) and 124 m (V2) | [C] OSM, Wikipedia |
| Platform width | about 2.5 to 3 m | [E, photos, LID] |
| Platform height | **low**: 0.35 to 0.45 m above the ground between the rails. NGF 31.1 | [E, LID] |
| Link between platforms | none, by the road bridge at the Nîmes end | [E, ORT] |

- **Shelters**: small, grey, perforated metal, about 4 x 2 m, 2.3 m high [E, photo 2013]. BD TOPO has a building of 8.2 x 3.5 m on the right at KP 68.395: check.
- Right side at the Nîmes end: cream retaining wall with sloping buttresses and stone steps up to the road, KP 68.35 to 68.37. Then white rendered walls and a tiled house. Tall pines and holm oaks behind.
- Left side: vineyard, hedge, a house at KP 68.355.
- Old lamp posts with round heads, blue signs, green bins, brown lattice masts. The line is a slight curve, the road bridge D24E2 and its footbridge close the view towards Nîmes.

### 2.3 Montpellier Saint-Roch, KP 76.959

**Tracks and platforms**, from right (town side) to left. Offsets from the axis of V2 at KP 77.20.

| Sign | SNCF track | Offset | Platform | Platform KP and length | Status |
|---|---|---|---|---|---|
| A | A | -4.8 m | side platform, right, along the building | 76.777 to 77.293, **516 m** | [C] SNCF. The first 50 m are under the Pont de Lattes |
| B | V2 | 0 | first island, right face | 76.813 to 77.272, **459 m** | [C] SNCF, OSM |
| C | C | +9.5 m | first island, left face | the same | [C] SNCF, OSM |
| D | V1 | +13.4 m | second island, right face | 76.862 to 77.333, **about 470 m** | [C] start SNCF; end [E, OSM and ORT]. SNCF still lists 386 m, to 77.248 |
| E | EE | +21.0 m | second island, left face | the same | [C] SNCF, OSM |
| F | FF | +25.7 m | side platform, left | 76.912 to 77.423, **about 510 m** | [C] OSM, ORT. Not in the SNCF list |

- A and V2 have no platform between them, C and V1 neither, EE and FF neither.
- Platform height: 0.7 to 0.8 m above the ground between the rails, so probably 0.55 m above rail. NGF 26.7 to 27.0 [E, LID].
- Island widths: first 6 to 7 m, second 5 to 6 m, both narrowing to 1.5 m at the south end [E, OSM, LID].
- Track centres: 1.7 m from the platform edges of the LiDAR, also seen through the openings of the slab for A, V2 and EE. C, V1 and FF are not seen under it: placed from the width of the island and the spacing measured outside. Spacing between A and V2 3.3 m at the north end of the slab and 4.1 m at its south end, between C and V1 3.5 m, between EE and FF 3.7 m [E, LID]. Close, as in the photos.
- **Position letters** go up towards Sète: R and S at the north end, T to W under the slab, X, Y and Z in the open to the south [C, photos provided by the user, not published].
- **Wires under the slab hang from the ceiling**, no masts [C, same photos].
- **Slab**: KP 76.899 to 77.148. Floor at 33.0 NGF, about 6.8 m above the rails. On it, blocks with brown roofs at 37.3 NGF, separated by open wells above the tracks. Underneath: dark, ribbed rough concrete ceiling, flat beams, rows of square columns on the islands painted grey, white and yellow, pipes along the beams, stairs and lifts down from the slab through the wells, white sides to the wells [C, same photos].
- **North pit**: open air between the Pont de Lattes (KP 76.832) and the slab (KP 76.899). High walls, black lattice portals, catenary equipment. A raised walkway follows track A. From the slab to the dark mouths of the covered section: 67 m. The platforms end in between. Retaining wall with stone arcades on one side [C, same photos].
- **Building**, right side: 1844 front, enlarged in 1868-1871 and 1905, central part listed as a historic monument since 1984 [C, Wikipedia]. Pale limestone, portico of ten smooth columns in the centre, semicircular bays behind, entablature with triglyphs, stone garlands, **clock in a carved frame** on the axis. Low wings with pilasters and rectangular bays. Behind and above, a set-back strip of grey glazing, then the vault.
- **Vault**, 2013-2014: pointed arch section 14 m wide, 195 m long, over the walk on the slab. White steel arches in a lattice, pale translucent cushions, reflections of metal. Glazed gables. Inside, white tree-like struts.
- **Platforms in the open air** (KP 77.148 to 77.42): grey asphalt, white strip, worn concrete edges, small glass shelters, lamp posts, signal and catenary portals in grey riveted or box steel with round holes. Stopping boards "TGV 2 / 12 V".
- **Surroundings**: right, the Saint-Roch car park (brown-red, 163 m long, round tower at its south end), then the new white blocks of the Nouveau Saint-Roch quarter along the line to the Vieussens bridge, up to 30 m high. Left, terraced houses of four or five floors with tiled roofs, rue du Pont-de-Lattes side, then blocks of flats. Tram in front of the building and over the covered section.

**Prés-d'Arènes yard**: tracks 4 (KP 77.509 to 79.167) and 1BIS (78.000 to 78.951), then about a dozen sidings on the right between KP 78.25 and 79.15, with buffer stops at KP 79.26 to 79.30. The old freight tracks on the left are disused [C, SNCF and OSM].

### 2.4 Villeneuve-lès-Maguelone, KP 84.310

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 side platforms | [C] SNCF, photos |
| Platform length | SNCF: **198 m**, KP 84.263 to 84.461. ORT and OSM: about **164 m**, KP 84.312 to 84.476 | conflict. Use 84.312 to 84.476, rebuilt before 2017 |
| Platform width | 3 to 5 m, narrower towards Sète | [E, OSM, ORT] |
| Platform height | 0.65 to 0.7 m above the ground between the rails, so probably 0.55 m above rail. NGF 7.2 falling to 7.0 | [E, LID] |
| Link between platforms | foot crossing at the Montpellier end, KP 84.310 | [C] SNCF, photos |

- **Building**, left side, KP 84.306 to 84.318: beige render, white stone surrounds, white rusticated corners, gable with dentils on the **short** side, two-pitch tile roof, three red-brown brick chimneys, first-floor windows with red bars, blind doors below.
- **Two tiled shelters** of the same model as Vic-Mireval: white square pillars, low walls, bench and poster frame. The left one stands against the building, on its Montpellier side; the right one is just after the crossing.
- White metal railings, tall grey lamp posts with flat heads, dark asphalt, wide white edge with yellow line. Concrete catenary masts. Road bridge M185 at the Sète end.
- **Surroundings**: row of plane trees left, former annex at KP 84.25, small car park; right, a house and fields.

### 2.5 Vic-Mireval, KP 90.634

See `vic-mireval-sete.md`, section 2.1. Unchanged.

### 2.6 High-speed line junction, KP 81.0 to 83.3

- The bypass (line "des Angles à Lattes") comes from the left on an embankment, one track after the other.
- Its track towards Sète joins V1 at KP 82.206, on the left. The track from Sète leaves V2 at KP 83.006, climbs on the right and passes **over** both tracks on the flyover, KP 81.819 to 81.936 [C, OSM, ORT].
- Crossovers J0825 (82.592 to 82.802) and J0830 (83.068 to 83.277), 130 km/h [C, SNCF, OSM].
- **In**: the two junction switches, the crossovers, and both branches up to KP 81.4, as scenery with their catenary. **Out**: the rest of the bypass and Montpellier Sud-de-France.

## 3. Objects, in order

`near`: seen from a platform, detailed. `crossed`: the train passes under or over it. Right shape and size, but at 100 km/h or more no fine detail is needed. `line`: beside the open line, simple. `far`: silhouette.

Position: on the axis of track V2 for bridges, else the centre of the object. "Route plane" uses the projection of `route.ron` (centre 43.46 N, 3.75 E), kept from the old section. "Track heading" is the heading of the track towards Sète, clockwise from north: a bridge or shelter is turned from it. The rail levels are the ground between the rails on the LiDAR, about 0.1 to 0.2 m below the rail head. The laid track gives the final value.

| Id | KP | Side | Object | Size | Level (NGF) | Detail | L93 | Route plane | Track heading | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| O01 | 64.086 | R 9 m | Baillargues, shelter of the right platform | 13.4 x 3.5 m, roof 4.3 m above the platform (25.3) | 25.3 platform | near | 781373, 6284393 | 20849.8, 21575.9 | 243.2° | C BDT, LID. BD TOPO `BATIMENT0000002000320072` |
| O02 | 64.167 | L 9 m | Baillargues, shelter of the left platform | 13.1 x 4.8 m, roof 4.3 m above the platform | 25.3 platform | near | 781310, 6284340 | 20785.7, 21523.3 | 243.3° | C BDT, LID. `BATIMENT0000000044548276` |
| O03 | 64.085 | R 13 m | Baillargues, ramp and stairs down to the right car park | ramp about 38 m long, 3 m down | 25.3 to 22.1 | near | 781372, 6284397 | 20848.9, 21580.0 | 243.2° | E ORT, LID |
| O04 | 64.104 | both | Baillargues, rail bridge over the foot subway and the Mourade stream | 15 m [C]; walls and parapets | rail 24.7 | near | 781361, 6284377 | 20837.8, 21559.9 | 243.0° | C SNCF 2018, ORT |
| O05 | 64.327 | both | Baillargues, new rail bridge over the road (replaces PN 33) | about 22 m along the track, skew, with two footbridges beside it | rail 25.0 | near | 781163, 6284274 | 20638.9, 21459.0 | 242.9° | E OSM, ORT |
| O06 | 65.144 | both | Rail bridge, Cadoule stream | 15 m, two tracks | rail 26.3 | line | 780438, 6283898 | 19910.2, 21089.6 | 242.9° | C SNCF 2018 |
| O07 | 65.320 | both | Rail bridge, Cadoule ravine | 18 m | rail 26.6 | line | 780282, 6283816 | 19753.5, 21009.5 | 243.0° | C SNCF 2018 |
| O08 | 66.026 | both | Road D112 over the line | 11.5 m along the track, top 7.6 m above rail | rail 27.9 | line | 779656, 6283491 | 19124.0, 20690.1 | 240.7° | E LID |
| O09 | 66.710 | both | Rail bridge, Balaurie | 14 m | rail 28.5 | line | 779151, 6283038 | 18615.1, 20242.5 | 214.3° | C SNCF 2018 |
| O10 | 67.390 | both | Level crossing PN 37, Saint-Aunès | automatic half barriers, lights, bell; road about 6 m wide | rail 29.6 | near | 778688, 6282546 | 18147.9, 19755.6 | 236.4° | C SNCF, OSM |
| O11 | 67.748 | both | Motorways A9 and A709 over the line: two twin decks side by side | 81 m along the track in one block, top 6.8 to 7.6 m above rail, skew about 50° | rail 30.4 | crossed | 778370, 6282384 | 17828.1, 19596.6 | 249.7° | E LID, ORT |
| O12 | 68.241 | both | Saint-Aunès, road D24E2 and metal footbridge over the line | 7 m along the track, top 7.0 m above rail | rail 30.3 | crossed | 777888, 6282293 | 17344.9, 19509.8 | 267.9° | E LID |
| O13 | 68.395 | R 9 m | Saint-Aunès, shelter of the right platform | 8.2 x 3.5 m [C, BDT]: check, the 2013 photos show a small grey metal shelter about 4 x 2 m | 31.1 platform | near | 777734, 6282307 | 17191.9, 19525.4 | 274.9° | C BDT, photos. `BATIMENT0000000208570083` |
| O14 | 68.360 | R 10 m | Saint-Aunès, retaining wall with sloping buttresses, steps | about 20 m long, 2 to 3 m high | 31.1 platform | near | 777769, 6282305 | 17226.9, 19523.1 | 274.9° | E photos, ORT |
| O15 | 69.073 | both | Salaison rail bridge | 30 m [C] | rail 32.0 | line | 777082, 6282476 | 16541.3, 19701.0 | 290.3° | C SNCF 2018 |
| O16 | 69.840 | both | Rail bridge, Chemin de la Vieille-Poste | 12 m | rail 33.4 | line | 776352, 6282709 | 15814.0, 19940.6 | 278.4° | C SNCF 2018 |
| O17 | 70.411 | R 10 m | Les Mazes-le-Crès, former station building (closed 2011) | 31.0 x 8.6 m, two storeys, ridge 6.5 m above ground | 34.3 ground | near | 775783, 6282697 | 15244.7, 19933.9 | 257.5° | C BDT, LID. `BATIMENT0000000207688620`. Platforms removed |
| O18 | 71.013 | both | Road bridge, Chemin du Pont de Sérane | 5.5 m along the track, top 6.4 m above rail | rail 34.4 | crossed | 775227, 6282465 | 14686.7, 19707.2 | 245.0° | E LID |
| O19 | 71.056 | both | Road M65E1 and cycle deck over the line | 34.5 m along the track, top 7.7 m above rail | rail 34.3 | crossed | 775188, 6282446 | 14647.9, 19688.7 | 244.5° | E LID |
| O20 | 71.030 | L 473 m | Water tower, Le Crès | 50.6 m high [C] | ground | far | 775419, 6282032 | 14875.1, 19273.2 | 244.5° | C BDT. `RESERVOI0000000044483346` |
| O21 | 71.816 | both | Sablassou footbridge, tram interchange beside it on the right | 5 m along the track, top 7.4 m above rail, concrete | rail 32.7 | crossed | 774498, 6282127 | 13954.8, 19377.1 | 246.3° | E LID, OSM |
| O22 | 71.935 | both | Montels covered cut ("tunnel des Montels"), under a roundabout and the tram | 65 m [C]; two portals, cover 7.1 m above rail | rail 32.3 | crossed | 774390, 6282078 | 13846.2, 19328.4 | 245.4° | C SNCF 2018, LID |
| O23 | 72.945 | both | Level crossing PN 39, RN 113, Castelnau-le-Lez | automatic half barriers, lights, bell; wide road | rail 31.0 | near | 773473, 6281654 | 12925.5, 18913.5 | 245.9° | C SNCF, OSM |
| O24 | 73.424 | both | Rail bridge, cycle path | 12 m [C] | rail 30.0 | line | 773038, 6281453 | 12488.8, 18716.8 | 245.5° | C SNCF 2018 |
| O25 | 73.870 | both | Rail bridge over Avenue Georges Frêche (RD 21) | 55 m overall [C], strong skew, deck about 40 m on LID | rail 29.0 | crossed | 772632, 6281267 | 12081.8, 18534.4 | 245.9° | C SNCF 2018, LID |
| O26 | 73.910 | both | Rail bridge, Promenade de la Pompignane | 7 m | rail 28.9 | line | 772596, 6281250 | 12045.4, 18517.7 | 245.0° | C SNCF 2018 |
| O27 | 74.038 | both | **Lez viaduct** | 68 m [C], about 80 m between the ends of the parapets on LID; river 40 m wide, rail about 13 m above the water [?] | rail 28.7 | crossed | 772481, 6281194 | 11929.6, 18463.3 | 242.8° | C SNCF 2018. No photo opened: type of the deck [?] |
| O28 | 74.343 | both | Rail bridge, Avenue de Saint-Maur | 11 m, 17.5 m along the track | rail 28.0 | crossed | 772226, 6281027 | 11673.2, 18299.2 | 231.8° | C SNCF 2018 |
| O29 | 75.137 | both | Rail bridge, link Delmas - Ricard | 11 m | rail 26.6 | line | 771715, 6280423 | 11156.8, 17699.5 | 217.5° | C SNCF 2018 |
| O30 | 75.735 | both | Rail bridge, link Saint-Maur - Nîmes | 9 m | rail 27.0 | line | 771359, 6279943 | 10795.6, 17223.1 | 213.0° | C SNCF 2018 |
| O31 | 75.780 | both | **Rail bridge over Rue Vallois and the tram** | 36 m [C] | rail 27.0 | crossed | 771337, 6279903 | 10774.2, 17183.6 | 205.4° | C SNCF 2018, ORT |
| O32 | 75.853 | both | Rail bridge "des Boucheries", Avenue Jean-Mermoz | 18 m | rail 27.3 | crossed | 771310, 6279835 | 10745.9, 17116.4 | 197.5° | C SNCF 2018 |
| O33 | 75.918 | R 61 m | **Le Corum**, congress centre: long red granite block | 165 x 45 m, main roof 20 to 25 m above the street, top 55.4 NGF | 28.6 ground | line | 771235, 6279783 | 10670.3, 17065.2 | 191.1° | C BDT, LID. `BATIMENT0000000231251558`, tower `BATIMENT0000000211119516`. See rights |
| O34 | 75.700 | R 9 m | Road on its own viaduct along the line, right side | from KP 75.7 to 76.03, about 6 m wide, level with the rails or just above | 27 | near | 771370, 6279977 | 10807.6, 17257.8 | 217.0° | E ORT. Allée Beaux-Arts [?] |
| O35 | 75.986 | both | Citadelle footbridge over the line | 2.5 m along the track, top 12.0 m above rail | rail 27.3 | crossed | 771288, 6279705 | 10722.9, 16985.9 | 180.2° | E LID |
| O36 | 76.144 | both | Auguste-Comte footbridge ("Joffre" at SNCF) | 7.5 m along the track, top 10.5 m above rail | rail 27.1 | crossed | 771303, 6279548 | 10736.1, 16828.7 | 171.9° | E LID |
| O37 | 76.100 | both | Cutting between masonry walls, Citadelle to Antigone | KP 76.03 to 76.37, walls up to 7 m | rail 27.1 | crossed | 771297, 6279591 | 10730.4, 16872.3 | 173.0° | C BDT (retaining walls), ORT |
| O38 | 76.301 | both | Boulevard d'Antigone over the line | 15.5 m along the track, top 7.9 m above rail | rail 26.7 | crossed | 771327, 6279392 | 10759.0, 16673.3 | 171.5° | E LID |
| O39 | 76.604 | both | **Covered section: Triangle, tram line, Pont de Lattes** | KP 76.376 to 76.832, 455 m. Two black openings at the Montpellier end (photo) | rail about 26.5 [?] | crossed | 771332, 6279092 | 10760.5, 16373.3 | 195.7° | E ORT, photos. Ends to check in the game |
| O40 | 76.394 | R 52 m | Triangle tower, white high-rise on the slab | 25 m wide, 66 m high | 33.3 ground | line | 771290, 6279293 | 10721.1, 16574.0 | 171.9° | C BDT. `BATIMENT0000002000330736` |
| O41 | 76.527 | L 121 m | Polygone tower / shopping centre | 51.2 m high tower on a block of 111 x 180 m | 24.4 ground | line | 771466, 6279157 | 10895.2, 16436.3 | 185.9° | C BDT. `BATIMENT0000000207347134`, `BATIMENT0000000207347135` |
| O42 | 76.930 | both | **Montpellier, station slab** | KP 76.899 to 77.148, 249 m, 37 m wide over the platforms; underside about 6.0 m above rail [?], floor 33.0 NGF, plinth roofs 37.3 | rail 26.3 | near | 771159, 6278822 | 10585.6, 16104.9 | 224.1° | C BDT, LID |
| O43 | 77.015 | L 12 m | **Montpellier, glazed vault on the slab** | KP 76.917 to 77.112, 195 m x 14 m, top 45.9 NGF, 12.9 m above the slab floor. Pointed glazed gable at each end | 33.0 slab | near | 771108, 6278752 | 10534.2, 16035.5 | 227.4° | E ORT, LID, photos. See rights |
| O44 | 76.939 | R 22 m | **Montpellier, main building**: neoclassical front with ten columns and clock pediment | 141 x 14 m, cornice 34 to 35 NGF, about 8 m above the forecourt; clock 37.2 at least | 26.9 forecourt | near | 771137, 6278831 | 10563.6, 16113.8 | 224.1° | C BDT, LID, photos. `BATIMENT0000000335254664` |
| O45 | 76.866 | R 8 m | Montpellier, raised walkway beside track A | KP 76.835 to 76.899, 3 m wide, steel with grey mesh and wooden boards, on slim posts | 33.0 deck | near | 771198, 6278874 | 10624.6, 16156.5 | 225.3° | E ORT, photos |
| O46 | 77.257 | R 30 m | Montpellier, Saint-Roch car park: long curved block and round ramp tower | 163 x 30 m, about 27 m above ground, brown-red panels | 27.0 ground | near | 770913, 6278597 | 10337.5, 15882.6 | 211.6° | C BDT, ORT. `BATIMENT0000002000330694` |
| O47 | 77.137 | both | Montpellier, Rue du Grand-Saint-Jean (Pont de Sète) | KP 77.127 to 77.148, 21 m along the track, joined to the slab, street 33.0 | rail 26.0 | near | 771012, 6278676 | 10437.3, 15960.6 | 225.4° | E LID, ORT |
| O48 | 77.310 | both | Signal and catenary portals over the south end of the platforms | full width of the station, about 40 m, KP 77.294, 77.320 [ORT] | rail 26.3 | near | 770914, 6278535 | 10337.5, 15820.4 | 207.4° | E ORT, photo |
| O49 | 77.574 | both | Boulevard Vieussens bridge (Pont Leyris) | 13.5 m along the track, top 6.4 m above rail, red footways | rail 26.1 | crossed | 770849, 6278281 | 10270.3, 15567.4 | 182.1° | E LID, ORT |
| O50 | 77.910 | both | Pont Jean-Rodolphe-Perronet, Avenue Albert-Dubout | 18 m along the track, top 9.1 m above rail | rail 25.0 | crossed | 770849, 6277945 | 10267.5, 15231.5 | 180.4° | E LID |
| O51 | 78.007 | both | Rue des Payroliers and Avenue de la Liberté, tram between them | KP 77.983 to 78.030, 46.5 m in two decks, top 7.3 m above rail | rail 24.5 | crossed | 770849, 6277848 | 10266.5, 15134.5 | 180.6° | E LID, ORT |
| O52 | 78.700 | R 45 m | Prés-d'Arènes yard, about 12 sidings, light masts, sheds | KP 78.25 to 79.15, up to 80 m to the right | rail 21 to 23 | line | 770803, 6277157 | 10213.5, 14443.6 | 182.5° | C OSM, SNCF |
| O53 | 79.162 | both | Rue de Montels-Saint-Pierre bridge | 4 m along the track, top 7.1 m above rail | rail 20.3 | crossed | 770799, 6276696 | 10205.4, 13983.1 | 189.8° | E LID |
| O54 | 79.321 | both | Rail bridge, KP 79.32 | 10 m | rail 20 | line | 770766, 6276541 | 10170.5, 13828.1 | 193.7° | E OSM |
| O55 | 79.900 | both | Rail bridge, Avenue de Maurin | 17 m | rail 18.2 | crossed | 770579, 6275993 | 9979.0, 13282.8 | 205.7° | C SNCF 2018 |
| O56 | 80.108 | both | Avenue d'El Alamein (M65), twin decks | 29 m along the track, top 7.3 m above rail | rail 17.5 | crossed | 770491, 6275805 | 9888.3, 13095.6 | 206.3° | E LID |
| O57 | 80.329 | both | Rue F.-J.-Gossec (M132) | 12.5 m, top 7.7 m above rail | rail 16.6 | crossed | 770397, 6275605 | 9793.0, 12896.3 | 206.7° | E LID |
| O58 | 80.486 | both | Rue du Pont-de-Guerre | 6.5 m, top 7.0 m above rail | rail 15.8 | crossed | 770330, 6275463 | 9724.9, 12754.8 | 205.8° | E LID |
| O59 | 80.823 | both | Motorway A709, twin decks | 38 m, top 7.0 m above rail | rail 15.2 | crossed | 770187, 6275158 | 9578.3, 12451.5 | 205.3° | E LID |
| O60 | 81.007 | both | Motorway A9, twin decks | 36.5 m, top 11.1 m above rail | rail 14.7 | crossed | 770110, 6274991 | 9500.4, 12284.8 | 205.5° | E LID |
| O61 | 81.449 | both | Chemin de la Castelle | 8 m, top 6.9 m above rail | rail 12.8 | crossed | 769922, 6274591 | 9308.1, 11886.9 | 205.5° | E LID |
| O62 | 81.878 | both | **High-speed line flyover**: concrete box over both tracks | KP 81.819 to 81.936, 117.5 m, top 7.2 m above rail, 20 m wide, line on its roof at a narrow angle | rail 11.6 | crossed | 769740, 6274202 | 9122.6, 11500.1 | 205.4° | E LID, ORT |
| O63 | 81.807 | both | Rail bridge, Rieu Coulon | 12 m | rail 11.9 | line | 769770, 6274266 | 9153.4, 11564.1 | 205.2° | C SNCF 2018 |
| O64 | 82.239 | both | Chemin de la Jasse de Maurin | 4 m, top 6.3 m above rail | rail 10.4 | crossed | 769588, 6273875 | 8967.3, 11174.3 | 205.9° | E LID |
| O65 | 82.755 | both | Route de Saint-Jean-de-Védas (M116E1) | 12.5 m, top 8.1 m above rail | rail 8.7 | crossed | 769369, 6273407 | 8743.8, 10709.3 | 205.6° | E LID |
| O66 | 83.840 | both | **Mosson viaduct** | 57 m [C], 62.5 m on LID | rail 7.6 | crossed | 768895, 6272431 | 8260.7, 9738.4 | 205.4° | C SNCF 2018 |
| O67 | 84.312 | L 10 m | **Villeneuve, station building** (closed, blind doors) | 12.4 x 8.5 m, two storeys, three bays, eaves 8.2 m, ridge 15.8 NGF (8.9 m above ground) | 6.9 ground | near | 768718, 6271993 | 8079.9, 9302.2 | 205.7° | C BDT, LID, photos. `BATIMENT0000000208650186` |
| O68 | 84.249 | L 11 m | Villeneuve, former annex along the track | 23.1 x 6.3 m, ridge about 7 m above ground | 6.6 ground | near | 768745, 6272051 | 8107.7, 9359.1 | 203.7° | C BDT, LID. `BATIMENT0000000208650487` |
| O69 | 84.300 | L 8 m | Villeneuve, shelter of the left platform, against the building | about 6 x 4 m, tiled roof | 7.0 platform | near | 768721, 6272005 | 8083.4, 9313.8 | 205.7° | E photos, ORT |
| O70 | 84.318 | R 8 m | Villeneuve, shelter of the right platform | about 6 x 4 m, same model | 7.2 platform | near | 768699, 6271996 | 8061.1, 9304.5 | 205.7° | E photos, ORT |
| O71 | 84.310 | both | Villeneuve, foot crossing between the platforms | rubber panels, white railings, no barrier | rail 6.6 | near | 768709, 6272000 | 8071.4, 9308.5 | 205.7° | C SNCF, photos |
| O72 | 84.534 | both | Road M185 and cycle decks over the line | 21.5 m, top 7.3 m above rail | rail 6.0 | crossed | 768614, 6271797 | 7974.1, 9106.8 | 205.3° | E LID |
| O73 | 84.604 | L 556 m | Water tower, Villeneuve | 37 m high [C] | ground | far | 769091, 6271503 | 8447.9, 8808.9 | 205.0° | C BDT. `RESERVOI0000000208656775` |
| O74 | 86.084 | both | Level crossing PN 45 | half barriers, lights, bell | rail 3.5 | near | 767846, 6270459 | 7193.3, 7776.5 | 223.7° | C SNCF, OSM |
| O75 | 86.265 | both | Rail bridge, Bouffie stream | 5 m | rail 3.3 | line | 767721, 6270327 | 7067.6, 7646.3 | 225.2° | C SNCF 2018 |
| O76 | 86.934 | both | Level crossing PN 47 | half barriers, lights, bell | rail 2.9 | near | 767256, 6269846 | 6598.6, 7169.4 | 225.2° | C SNCF, OSM |
| O77 | 87.167 | both | Rail bridge, Madeleine stream | 6 m | rail 2.9 | line | 767095, 6269678 | 6435.2, 7003.3 | 225.0° | C SNCF 2018 |
| O78 | 89.480 | both | Road D116E3 over the line | 8.5 m, top 6.6 m above rail | rail 2.5 | crossed | 765486, 6268016 | 4811.0, 5357.2 | 224.9° | E LID |
| O79 | 89.914 | R 466 m | Mireval, Sainte-Eulalie church | bell tower about 29 m | ground | far | 764848, 6268027 | 4174.3, 5374.1 | 224.5° | E LID (survey of the old section) |

## 4. Reference photos

All links are for looking only. "Good" means the photo was opened and shows the right object. "Listed" means it is in the category and was not opened: Wikimedia stops automated downloads after a dozen pictures, so open the others in a browser.

| Photo | Shows | Date | Licence |
|---|---|---|---|
| [Gare de Baillargues juillet 2017](https://commons.wikimedia.org/wiki/File:Gare_de_Baillargues_juillet_2017.jpg) | Left platform with its shelter, lamps, signs, seen from the right platform. Good | 22 July 2017 | CC BY-SA 4.0 |
| [Gare de Baillargues par Cramos](https://commons.wikimedia.org/wiki/File:Gare_de_Baillargues_par_Cramos.JPG) | The station **before** the works, masts and plane trees. Good for the masts only | 29 July 2013 | CC BY-SA 3.0 |
| [Gare de St-Aunès](https://commons.wikimedia.org/wiki/File:Gare_de_St-Aunèes_par_Cramos.JPG) | Right platform, shelter, wall with buttresses. Good | 29 July 2013 | CC BY-SA 3.0 |
| [ZGC en gare de St-Aunès](https://commons.wikimedia.org/wiki/File:ZGC_en_gare_de_St-Aunès_par_Cramos.JPG) | Both platforms towards the road bridge. Good | 29 July 2013 | CC BY-SA 3.0 |
| [Gare de Montpellier 336](https://commons.wikimedia.org/wiki/File:Montpellier_(34)_Gare_de_Montpellier-Saint-Roch_336.jpg), 337, 338, 339 | Front: portico and clock, straight on, wings, vault behind. Good | 14 Apr. 2024 | CC BY-SA 4.0 |
| [Gare Saint Roch 2021 5](https://commons.wikimedia.org/wiki/File:Gare_Saint_Roch_-_Montpellier_(FR34)_-_2021-07-12_-_5.jpg) | South wing in perspective, glazed strip. Good | 12 July 2021 | CC BY-SA 4.0 |
| [Raised walkway](https://commons.wikimedia.org/wiki/File:Montpellier_-_Gare_de_Montpellier-Saint-Roch_(29875013145).jpg) | Walkway beside track A, mesh, posts, boards. Good | 26 March, year in the file | CC BY 2.0 |
| [North pit](https://commons.wikimedia.org/wiki/File:Montpellier_-_Gare_de_Montpellier-Saint-Roch_(29761383112).jpg) | Tracks, portals, walkway, slab edge and vault gable from the Pont de Lattes. Good, **the key photo of the slab** | 26 March | CC BY 2.0 |
| [Vault gable](https://commons.wikimedia.org/wiki/File:Montpellier_-_Gare_de_Montpellier-Saint-Roch_(29875019875).jpg) | North gable and lattice inside. Good | 26 March | CC BY 2.0 |
| [Gare st martin](https://commons.wikimedia.org/wiki/File:Montpellier_gare_st_martin.jpg), [gare ecusson polygone](https://commons.wikimedia.org/wiki/File:Montpellier_gare_ecusson_polygone.jpg) | Panoramas from above: vault, slab roofs, car park, quarter, Triangle tower. Good | 19 May 2022 | CC BY-SA 4.0 |
| [S01 570](https://commons.wikimedia.org/wiki/File:S01_570_Bf_Montpellier_Saint-Roch,_Richtung_Südwest.jpg) | South end of a platform, signal gantry, switches, towards Sète. Good, before the works | 14 Oct. 2010 | CC BY-SA 4.0 |
| [S01 566](https://commons.wikimedia.org/wiki/File:S01_566_Bf_Montpellier_Saint-Roch.jpg) | North end: two black mouths of the covered section, portals, signal C 308. Good, before the works | 14 June 2010 | CC BY-SA 4.0 |
| [Villeneuve, building](https://commons.wikimedia.org/wiki/File:BV_Villeneuve-lès-Maguelone_par_Cramos.JPG), [(2)](https://commons.wikimedia.org/wiki/File:BV_Villeneuve-lès-Maguelone_(2)_par_Cramos.JPG) | Building, both shelters, crossing. Good | 15 Aug. 2017 | CC BY-SA 4.0 |
| [Villeneuve été 2018](https://commons.wikimedia.org/wiki/File:Gare_de_Villeneuve-lès-Maguelone_(été_2018).JPG) | Cab view towards Sète: platforms, lamps, road bridge. Good | 7 July 2018 | CC BY-SA 4.0 |
| [Villeneuve gare](https://commons.wikimedia.org/wiki/File:Villeneuve_les_Maguelone_gare.jpg) | Left shelter from the front, building. Good | 4 Dec. 2011 | CC BY-SA 4.0 |
| [BB 7260](https://commons.wikimedia.org/wiki/File:BB7260_et_Corails_à_Villeneuve-lès-Maguelone_par_Cramos.JPG) | Platform edges and walls. Good | 15 Aug. 2017 | CC BY-SA 4.0 |
| [Category Gare de Montpellier-Saint-Roch](https://commons.wikimedia.org/wiki/Category:Gare_de_Montpellier-Saint-Roch) | about 70 files, and sub-categories: inside, trains, car park Saint-Roch, streets. Listed | 2007 to 2024 | mostly CC BY-SA |

| Nine photos provided by the user, not published | Montpellier: south end from the slab, platforms and tracks under the slab towards both ends, north pit, vault, slab roofs, car park. Good, **the best ones for the station today**. For looking only | recent | not published |

**Missing**: Lez and Mosson viaducts, flyover, Montels cut, motorway bridges, both ends of the covered section today, platform F, all level crossings, Baillargues right shelter and subway.

## 5. Landscape

| KP | Side | What the driver sees | Priority |
|---|---|---|---|
| 63 - 67 | both | plain, vineyards, sheds, golf of Massane and activity zones on the left and right | generated |
| 67.4 - 68.5 | both | vines, two motorways above, Saint-Aunès among pines | must, vegetation |
| 69.5 - 73 | both | deep cutting on both sides of the Montels cut, KP 70.4 to 72.9, sheds of Le Crès and Castelnau above it | must, terrain |
| 71.0 | L | water tower, 50.6 m, at 473 m | nice |
| 73.9 - 74.1 | both | Avenue Georges-Frêche, then the Lez between large trees | must |
| 74.3 - 75.9 | both | Montpellier: blocks of flats, walls, embankment with bridges over the streets | generated, near ones checked |
| 75.9 | R | the Corum | must, simplified |
| 76.0 - 76.4 | both | trench between the Citadelle (left) and the Esplanade trees (right) | must |
| 76.4 - 77.6 | both | covered section, station | must |
| 77.6 - 79.3 | both | cutting of Saint-Martin, then the wide yard of the Prés-d'Arènes with light masts | must |
| 79.3 - 81.1 | both | sheds of Tournezy and Garosud, water of the wet plain, motorways above | generated |
| 81.4 - 83.3 | both | high-speed line on its embankments, flyover | must |
| 83.1 - 84.2 | both | embankment and viaduct over the Mosson, wide view | must, terrain |
| 84.6 - 90 | L | Villeneuve, then marshes and the Étang de l'Arnel, far away the sea | must, water |
| 85 - 90 | **R** | the Gardiole ridge begins, garrigue and vines | must, terrain |

## 6. Photos to take on site

From public places only, never from the tracks.

1. Montpellier: under the slab from platform D-E towards F. The rest of the underside is covered by the photos provided by the user.
2. Montpellier: the mouths of the covered section from the north end of platform A.
3. Montpellier: platform F, whole length, and its back wall.
4. Montpellier: the south end from the Vieussens bridge, both directions.
5. Montpellier: the vault from inside and its two gables; the brown roofs and the wells from the slab.
6. From the Citadelle and Auguste-Comte footbridges: the trench and its walls, both directions.
7. Pont Juvénal side: where the covered section begins, near the Triangle.
8. The Lez viaduct from both banks, and the Avenue Georges-Frêche bridge.
9. The Mosson viaduct from the path along the river.
10. The flyover from Chemin de la Castelle and Chemin de la Jasse-de-Maurin.
11. The Montels cut: both portals from the bridges beside them.
12. Baillargues: right shelter, ramps, subway, the 2018 road bridge.
13. Saint-Aunès: both platforms today, shelters, wall and steps.
14. Villeneuve: building from the car park side, both shelters, the crossing.
15. The four level crossings, from the road, both sides.
16. From the train, both windows, a video between KP 75.5 and 79.5.

## 7. Rights

Not legal advice.

| Object | Risk | Proposal |
|---|---|---|
| Montpellier vault and slab rooms, 2013-2014 | **High**. J.-M. Duthilleul and É. Tricaud, AREP, according to Architizer | Same position and size, plain pointed glazed vault with a simple regular lattice |
| Montpellier front, 1844 | Low | Model it, without the SNCF logo |
| Le Corum | **High**. Claude Vasconi, died in 2009 | Plain volume with the right height and colour |
| Saint-Roch car park, Triangle tower, recent blocks along the line | High or unknown | Plain volumes |
| Bridges, Baillargues and Villeneuve shelters | Low | Model them |
| Logos: SNCF, liO, TaM, shops | Trade marks | Never reproduce |

## 8. Gaps and conflicts in the data

- **SNCF point coordinates** between KP 74 and 80: up to 314 m off along the track, right KPs.
- **SNCF platform list**: out of date for Baillargues and for platform D-E at Montpellier, no platform F, no Saint-Aunès; 198 m at Villeneuve against 164 m on the orthophoto.
- **SNCF gradients**: none in this section.
- **SNCF rail bridge list, 2018**: does not have the bridge that replaced PN 33 at Baillargues.
- **LiDAR ground** goes over the covers (Triangle, Montels, streets) and shows the platforms, not the tracks, under the slab. The profile is interpolated there.
- **Shelters at Saint-Aunès**: 2013 photos and BD TOPO disagree.
- **Signals**: the list of 2018 has none on the high-speed branch that joins V1 (KP 82.206). The one of the route is estimated, and has no name.
- **Covered section, KP 76.376 to 76.817**: the ground is above the box only at both ends (to KP 76.47, and from 76.775). Between them the streets are at the level of the rails.
- Reports on the Baillargues works, and two articles on the vault, refused automated reading. Their dimensions are not used.

## 9. Sources

- SNCF open data, `ressources.data.sncf.com`: stations, platforms, road bridges, footbridges, underpasses, public crossings, level crossings, earthworks, track shapes, sidings, two-way running, electrification, block, speed. ODbL or Licence Ouverte, to check per dataset.
- SNCF 2018 copies on `signal.eu.org`: rail bridges, tunnels, curves, signals. ODbL.
- IGN, `data.geopf.fr`: BD TOPO, BD ORTHO, LiDAR HD ground and surface. Licence Ouverte 2.0.
- OpenStreetMap through Overpass, 28 December 2026. ODbL.
- Wikipedia, French articles on the five stations (CC BY-SA), and [Architizer](https://architizer.com/projects/montpellier-saint-roch-multimodal-transport-hub), read through a search summary only.
