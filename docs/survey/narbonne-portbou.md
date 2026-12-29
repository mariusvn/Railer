# Survey: Narbonne - Perpignan - Cerbère - Portbou

Desk survey made on 29 December 2026 from SNCF open data, IGN BD TOPO, OpenStreetMap and web searches. Nobody went on site. It continues `sete-narbonne.md` to the Spanish frontier. It was collected and computed by script: **check each item against photos and the orthophoto before modelling**. No photo was looked at.

**Conventions**

- **[C]** confirmed, source given. **[E]** estimated, method given. **[?]** unknown.
- *Left / right*: seen by a driver running **towards Portbou**. Left is the sea side, right is the mountain side. This is the same direction as `sete-narbonne.md` reads towards Narbonne: the trip goes on.
- *KM*: distance from the Narbonne station node along the OSM track, 0 to 107.35.
- *KP*: kilometre point of line **677000** (Narbonne - Port-Bou). It **rises** towards Portbou. **KP = KM + 403.37**, within 30 m, checked on 11 level crossings and three stations.
- *Track heading*: heading of the track **towards Portbou**, clockwise from north.
- *NGF*: height above sea level. *Rail* levels are the heights of the BD TOPO track lines.
- **BDT**: IGN BD TOPO. **SNCF 2018**: copies of withdrawn SNCF files.

## Read this first

1. **107.4 km**, the longest section so far. The first 1.3 km are on line 640000; the last 1.1 km are in Spain.
2. **Lagoons from KM 10 to 44.** Around KM 12 to 14, 16, 18, 29 to 31 and 40, water is within 30 m **on both sides**: a causeway. This is the signature view of the section, with the Canigou and the Albères ahead on the right [E].
3. **Ten tunnels**, all after KM 90, on the Côte Vermeille: from 26 m to Peyrefitte (1.23 km) and Balitres (1064 m) on the frontier.
4. **Five big bridges**: the Têt at Perpignan (380 m), the Agly (214 m), the Réart (160 m), the Tech (156 m) and the Baillaury viaduct at Banyuls (96 m).
5. **Big yards at Cerbère and Portbou**, where the standard gauge meets the Iberian gauge. Both gauges are in the station.
6. **No French data in Spain**: BD TOPO and SNCF stop at KM 106.22, inside the Balitres tunnel. Portbou comes from OpenStreetMap and web pages only.
7. **Photos are the main gap.** Wikimedia Commons refused most requests (rate limit). Section 4 is very short.
8. **Station buildings, platform widths and heights are not surveyed.**

## Modelling priorities

| Priority | Meaning | Level of detail | Objects |
|---|---|---|---|
| **P1** | Identifies the line: big viaducts, main stations, the frontier tunnel, Salses, Elne cathedral, Fort Saint-Elme | Own model from photos, fine detail | 16 |
| **P2** | Other stations, long tunnels, yards of Cerbère, strong landmarks | Own model from photos, medium detail | 29 |
| **P3** | Close to the track and noticed: level crossings, motorway bridges, long rail bridges | Shared kit set to the real size, colours from photos | 59 |
| **P4** | Ordinary: road bridges, small rail bridges, switches, yards | Shared kit set to the real size | 105 |
| **P5** | Barely seen: culverts under the line | Generic piece | 65 |

**Everything in section 3 is modelled.** The priority gives the order of work and the level of detail, never whether an object exists. 274 objects. The ranking is a judgement from the survey.

## 1. The section

| Item | Value | Status |
|---|---|---|
| Line | 677000, Narbonne - Port-Bou (frontière), after 1.3 km of line 640000 | [C] SNCF |
| Length | Narbonne to Portbou **107.35 km** | [E] OSM track |
| Tracks | Two up to KP 509.150, then single in the SNCF data (frontier tunnel) | [C] SNCF régime d'exploitation |
| Electrification | 1500 V DC to KP 510.536 | [C] SNCF. Spanish side 3000 V DC [?], not checked |
| Signalling | Automatic colour-light block, KVB, GSM-R | [C] SNCF |
| Two-way running | IPCS V1 KP 405.750 to 466.972; V2 405.548 to 424.620, 425.989 to 458.746, 459.715 to 466.891. Signalled both ways in the big stations | [C] SNCF particularité d'exploitation |
| Speed, SNCF nominal | **150** to Perpignan (KP 467.512), **140** to before Collioure (KP 494.535), **100** to the frontier (KP 508.817), **40** beyond | [C] SNCF vitesse maximale nominale |
| Tunnels | 9 and one dead-end bore, see section 3 | [C] SNCF 2018, BDT |
| Level crossings | 21 in the SNCF list, PN 402 to PN 430 | [C] SNCF |
| Rail bridges | 134 records | [C] SNCF 2018 |
| Branches | Carcassonne - Rivesaltes (KM 55.3, right), Perpignan - Villefranche (KM 64.4, right), Elne - Arles-sur-Tech (KM 77.4, right), disused Port-Vendres quay link (KM 94.3) | [C] OSM |

### Gradients

[E] From the heights of the BD TOPO track lines. `+` climbs towards Portbou. BD TOPO heights inside tunnels are probably interpolated: **do not trust them between KM 90 and 106**.

| KM | Rail, NGF | ‰ | Note |
|---|---|---|---|
| 0 - 3 | 11.4 to 9.2 | -0.7 | Narbonne |
| 3 - 7.5 | 9.2 to 1.8 | -1.6 | down to the lagoons |
| 7.5 - 42 | 1.0 to 4.5 | about 0 | lagoon level, small humps over channels |
| 42 - 60.5 | 3.0 to 35.7 | +1.8 | steady climb to the Agly and Roussillon |
| 60.5 - 66 | 35.1 to 37.4 | +0.4 | Perpignan |
| 66 - 67 | 37.4 to 40.2 | +2.8 | |
| 67 - 75 | 40.2 to 10.0 | -3.8 | down to the Tech plain |
| 75 - 79.5 | 10.0 to 20.3 | +2.3 | Elne and the Tech bridge |
| 79.5 - 89.5 | 20.3 to 10.8 | -1.0 | Argelès |
| 89.5 - 95 | 10.8 to 21.6 | +2 | Collioure, Port-Vendres, tunnels |
| 95 - 99 | 21.6 to 11.0 | -2.7 | down to Banyuls |
| 99 - 101 | 11.0 to 34.5 | **+11.8** | climb out of Banyuls |
| 101 - 103.5 | 34.5 to 36.4 | +0.8 | Peyrefitte tunnel |
| 103.5 - 106 | 36.4 to 15.9 | **-8.2** | down to Cerbère |
| 106 - 107.35 | | [?] | frontier and Portbou |

SNCF values exist only here [C] (signed: *rampe* climbs towards Portbou):

| KM | Track | ‰ |
|---|---|---|
| 21.18 - 21.91 | V1 | +2.8, then -3.8, -3.4, -2.3, -1.2, -1.8, -0.2, -0.3 |
| 65.46 - 66.29 | V1 | -5.0 (PENTE, KP 468.825 to 469.659) |
| 78.39 - 93.31 | V2 | mostly level and -1.5 to -5.0; +2.5 at KM 78.4; +5.0 at KM 90.3, then **-16.0** KM 90.59 - 91.16; +4.0 and +5.0 KM 91.85 - 93.31 |
| 105.24 - 105.61 | D (Cerbère) | -11.0, -1.0, level, +7.0 |

Conflict: the -16 ‰ before Collioure does not show in the BD TOPO heights (tunnel interpolation). Use the SNCF value.

### Curves

[C] SNCF courbe des voies, 2018 copy, track V1, radii under 5 km, neighbouring arcs of the same side merged (a range means several radii). The side agrees with the track geometry for 122 of 129 records. Transition curves are not in the file. V2 was not compared. A radius of 260 to 500 m is common after KM 93: the mountain section is very twisty.

| KM | Side | Radius, m | KM | Side | Radius, m | KM | Side | Radius, m |
|---|---|---|---|---|---|---|---|---|
| 1.36-2.07 | left | 476 to 980 | 36.16-36.60 | left | 2631 | 79.52-80.42 | left | 862 to 1000 |
| 2.38-3.55 | left | 980 | 38.59-39.18 | right | 943 | 80.55-80.70 | right | 4545 |
| 3.65-4.18 | right | 943 | 39.39-39.92 | right | 943 | 80.72-80.83 | left | 4167 |
| 5.29-5.48 | right | 2083 | 41.37-41.92 | right | 943 | 86.56-86.87 | left | 980 |
| 6.57-7.30 | right | 943 | 42.00-42.81 | left | 980 | 87.51-87.98 | left | 925 |
| 8.77-9.14 | right | 962 | 42.86-43.78 | right | 943 | 88.90-89.37 | left | 1351 |
| 9.49-9.67 | right | 1852 | 43.88-44.76 | left | 943 | 89.54-90.29 | right | 781 |
| 9.67-10.12 | left | 1667 to 1923 | 45.57-46.10 | left | 943 | 91.13-91.32 | right | 521 |
| 10.12-10.37 | right | 2273 | 46.50-47.05 | left | 877 to 1282 | 91.46-91.64 | left | 962 |
| 10.40-10.68 | left | 1219 | 47.64-49.44 | right | 3571 | 93.25-93.67 | left | 390 to 463 |
| 10.78-11.36 | right | 962 | 49.92-50.25 | right | 1786 | 94.37-94.56 | left | 382 |
| 11.47-11.99 | left | 943 | 51.08-52.83 | right | 3571 | 94.56-95.60 | right | 397 to 1667 |
| 12.97-13.31 | left | 943 | 54.02-55.68 | left | 781 to 1063 | 95.60-95.85 | left | 490 |
| 13.39-14.33 | right | 943 to 1111 | 55.73-55.83 | right | 3125 | 95.85-96.13 | right | 877 |
| 14.43-14.69 | left | 1136 | 55.96-56.11 | right | 2174 | 96.38-96.59 | right | 962 |
| 14.85-15.62 | left | 943 | 56.11-56.28 | left | 2380 | 96.80-97.77 | left | 400 to 725 |
| 16.30-17.09 | left | 943 | 58.75-60.50 | right | 1923 to 3125 | 97.80-98.62 | right | 490 to 521 |
| 17.25-17.95 | right | 961 | 61.39-62.29 | left | 952 | 99.07-99.56 | left | 431 |
| 18.00-18.54 | left | 943 | 63.80-63.92 | left | 575 | 99.69-100.13 | left | 427 |
| 18.63-19.96 | right | 943 | 63.92-64.05 | right | 714 | 100.18-100.78 | right | 434 to 746 |
| 20.99-21.14 | left | 3846 | 64.29-64.40 | right | 543 | 101.09-101.45 | right | 666 to 694 |
| 21.26-21.65 | left | 781 | 64.40-64.62 | left | 793 to 4166 | 102.50-102.76 | left | 455 |
| 22.14-22.48 | left | 892 | 64.66-64.94 | right | 899 to 905 | 102.96-103.55 | right | 391 |
| 24.32-25.57 | right | 2000 | 65.87-66.68 | left | 617 to 657 | 103.55-104.24 | left | 391 |
| 29.27-29.65 | right | 3333 | 68.01-68.75 | right | 980 | 104.29-105.13 | right | 259 to 400 |
| 33.64-34.25 | left | 943 | 76.47-77.42 | right | 980 to 1020 |  |  |  |
| 34.94-35.45 | right | 943 | 78.66-79.14 | left | 877 to 1111 |  |  |  |

### Signals

[C] SNCF signalisation permanente, 2018 copy: **545 records** on 677000 (V1 200, V2 199, station tracks 146). Most frequent types: CARRE 101, TIV D FIXE 76, Z 63, S 51, CHEVRON 41, ARRET VOY 39, TECS 29, CV 27, G 24, R 18. Positions and types are in the source file; they are not copied here. Changes since 2018 are [?].

## 2. Stations

| Station | KM | KP (SNCF) | Lat, lon (OSM) | Passengers 2025 | Platforms (track: length) | Building near the track (BDT) |
|---|---|---|---|---|---|---|
| Narbonne | 0.00 | (640000) | 43.19063, 3.00562 | 3 124 336 | see `sete-narbonne.md` | left, 2478 m², 9.0 m |
| Port-la-Nouvelle | 21.76 | 425.125 | 43.01995, 3.03879 | 139 756 | V1 420 m, V2/A 440 m | left, 324 m², 7.3 m |
| Leucate-La Franqui | 32.00 | 435.360 | 42.93277, 3.01287 | 124 721 | V1 424 m, V2 411 m | right, 76 m², 7.6 m, dated 1858 |
| Salses | 46.60 | 449.966 | 42.83560, 2.91746 | 42 380 | none in the SNCF list | left, 391 m², 7.6 m, dated 1890 |
| *Rivesaltes* | 55.94 | 459.312 | 42.76639, 2.86774 | 142 445 | V1 305 m, V2 352 m | left, 494 m², 9.5 m, dated 1905 |
| Perpignan | 64.14 | 467.512 | 42.69624, 2.87969 | 2 035 700 | 1: 470 m, 2: 470 m, 3: 416 to 423 m, 4: 416 m | left, 1816 m², 7.5 m; new hub on the right, 22 m high (2010-2011) |
| Elne | 77.81 | 481.198 | 42.59712, 2.96344 | 93 567 | V1 429 m, V2 390 m | left, 330 m², 7.0 m, dated 1866 |
| Argelès-sur-Mer | 86.11 | 489.464 | 42.54378, 3.02212 | 203 277 | V1 438 m, V2 438 m | left, 525 m², 3.8 m |
| Collioure | 91.23 | 494.669 | 42.52688, 3.07810 | 214 366 | V1 419 m, V2 410 m | left, 254 m², 8.3 m, dated 1867 |
| Port-Vendres-Ville | 93.81 | 497.260 | 42.51346, 3.10261 | 56 454 | V1 468 m, V2 401 m | left, 532 m², 6.0 m; 238 m² dated 1867 |
| Banyuls-sur-Mer | 98.68 | 502.131 | 42.48302, 3.12488 | 124 712 | V1 412 m, V2 447 m | left, 199 m², 8.5 m |
| Cerbère | 105.38 | 508.685 | 42.44156, 3.16351 | 94 586 | V2 388 m, track D 397 m | right, 1040 m², 9.1 m |
| Portbou (ES) | 107.35 | about 510.7 | 42.42480, 3.15801 | [?] | [?] | OSM way 120131864, 30 m high |

The building column gives the most likely BD TOPO footprint: **none is confirmed by a photo**.

- **Perpignan**: underpass KP 467.497 and public crossings KP 467.252 to 467.780 [C, SNCF]. Dalí called the old station the centre of the world (painting of 1965) [C, web search]. The hub built over and beside it, "El Centre del Món", dates from about 2010 [E, BDT dates]; architect [?].
- **Cerbère**: station and frontier yard on a narrow valley floor above the village; underpass KP 508.762, footbridge KP 508.516 [C, SNCF]. Tunnels run under the station [C, Commons category].
- **Portbou**: current building and great iron and glass canopy of **1929** (OSM says 1930), built by the MZA company. The canopy is credited to the Torras workshops, one town source to the engineer Joan Deulofeu; OSM gives E. Maristany and R. Coderch as engineers [C web search, OSM; conflict]. Four of the main tracks are under the canopy (Spanish Wikipedia, web search summary). Canopy dimensions [?].
- **Argelès, Collioure**: underpasses [C, SNCF]. **Leucate, Rivesaltes, Port-la-Nouvelle**: footbridges [C, SNCF].
- **Banyuls**: the station is just south of the Baillaury viaduct.

## 3. Objects, in order (from Narbonne)

**Make**: *unique* = own model; *kit* = parametric pieces reused; *track* = laid with the track editor; *terrain*, *water* = shaped in the editor.

Notes on the table: rail bridges come from the 2018 list, with the obstacle name as SNCF writes it; its length is that of the structure or of the obstacle. Road bridges come from BD TOPO crossings, height over the rail computed from the Z of both lines. KM for a landmark is the nearest point of the track.

| Id | KM | KP | Side | Object | Size | Level (NGF) | Detail | WGS84 lat, lon | Track heading | Status | Priority | Make |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| N001 | 0.00 | 403.37 | both | YARD/SIDINGS: Narbonne south throat and yard | KM 0.0-2.1, up to 120 m away [C OSM] | rail 11.4 [E] | beside the line | 43.19062, 3.00567 | 221° | C OSM | P3 | track |
| N002 | 0.00 | 403.37 | - | STATION: Narbonne station, shared with `sete-narbonne.md` | see section 2 | rail 11.4 [E] | at line | 43.19061, 3.00566 | 221° | C OSM node, SNCF list | P1 | unique |
| N003 | 0.40 | 403.77 | - | JUNCTION: 10 crossover ways | [?] (OSM geometry only) | rail 11.5 [E] | at the line | 43.18795, 3.00237 | 226° | C OSM service=crossover | P4 | track |
| N004 | 0.57 | 403.94 | L | LANDMARK: **Narbonne cathedral** and the Archbishops' Palace towers | height 53 m [E BDT match] | ground [?] | cathedral, towers above the old town; 320 m from track | 43.18489, 3.00380 | 222° | C OSM, BDT | P2 | unique |
| N005 | 1.07 | 404.44 | - | footpath bridge over the line | 1 deck [C BDT] | rail 11.0 [E] | +6.0 m above rail [E], crossing 88° | 43.18367, 2.99671 | 239° | C BDT | P4 | kit |
| N006 | 1.30 | 404.67 | - | JUNCTION: the line to Port-Bou leaves the Bordeaux - Sète line | switch geometry from OSM [C OSM] | rail 11.2 [E] | beside the line | 43.18283, 2.99408 | 247° | C OSM | P2 | track |
| N007 | 1.47 | 404.84 | - | road bridge over the line | 1 deck, 7 m carriageway [C BDT] | rail 11.2 [E] | +7.3 m above rail [E], crossing 30° | 43.18215, 2.99219 | 236° | C BDT | P4 | kit |
| N008 | 2.16 | 405.534 | - | rail bridge: name [?] | 22 m [C SNCF 2018] | rail 10.9 [E] | line on bridge | 43.17660, 2.98970 | 175° | C SNCF 2018 list | P4 | kit |
| N009 | 2.68 | 406.05 | - | road bridge over the line (AV D'ESPAGNE) | 1 deck, 7 m carriageway [C BDT] | rail 9.4 [E] | +6.3 m above rail [E], crossing 48° | 43.17204, 2.99066 | 162° | C BDT | P4 | kit |
| N010 | 3.10 | 406.466 | - | rail bridge: Ruisseau | 3 m [C SNCF 2018] | rail 9.2 [E] | line on bridge | 43.16885, 2.99330 | 138° | C SNCF 2018 list | P5 | kit |
| N011 | 3.71 | 407.08 | - | motorway bridge over the line (A9) | 3 decks, 13.5+13.5+4 m carriageway [C BDT] | rail 8.7 [E] | +7.3 m above rail [E], crossing 49° | 43.16598, 2.99959 | 115° | C BDT | P3 | kit |
| N012 | 4.96 | 408.330 | - | Level crossing PN 402 | classe 17 [C SNCF] | rail 6.2 [E] | at grade; road: VC; barriers [?] | 43.15838, 3.01084 | 136° | C SNCF | P3 | kit |
| N013 | 6.26 | 409.635 | - | rail bridge: Ruisseau | 6 m [C SNCF 2018] | rail 3.8 [E] | line on bridge | 43.14967, 3.02155 | 139° | C SNCF 2018 list | P5 | kit |
| N014 | 6.39 | 409.764 | - | rail bridge: Chemin de Montfort | 5 m [C SNCF 2018] | rail 3.4 [E] | line on bridge | 43.14879, 3.02259 | 139° | C SNCF 2018 list | P5 | kit |
| N015 | 7.05 | 410.423 | - | rail bridge: Canal | 4 m [C SNCF 2018] | rail 2.4 [E] | line on bridge | 43.14394, 3.02710 | 161° | C SNCF 2018 list | P5 | kit |
| N016 | 7.06 | 410.429 | - | Level crossing PN 403 | classe 17 [C SNCF] | rail 2.4 [E] | at grade; road: Autre; barriers [?] | 43.14389, 3.02712 | 161° | C SNCF | P3 | kit |
| N017 | 8.59 | 411.965 | - | Level crossing PN 404 | classe 17 [C SNCF] | rail 1.9 [E] | at grade; road: VC; barriers [?] | 43.13024, 3.03008 | 172° | C SNCF | P3 | kit |
| N018 | 9.03 | 412.405 | - | rail bridge: Ruisseau | 4 m [C SNCF 2018] | rail 2.4 [E] | line on bridge | 43.12632, 3.03070 | 181° | C SNCF 2018 list | P5 | kit |
| N019 | 9.42 | 412.789 | - | rail bridge: Fosse d'arrosage | 19 m [C SNCF 2018] | rail 1.4 [E] | line on bridge | 43.12287, 3.03046 | 183° | C SNCF 2018 list | P4 | kit |
| N020 | 9.45 | 412.817 | - | rail bridge: Ruisseau | 8 m [C SNCF 2018] | rail 1.4 [E] | line on bridge | 43.12261, 3.03044 | 183° | C SNCF 2018 list | P5 | kit |
| N021 | 9.47 | 412.841 | - | rail bridge: Déversoir | 7 m [C SNCF 2018] | rail 1.4 [E] | line on bridge | 43.12240, 3.03042 | 184° | C SNCF 2018 list | P5 | kit |
| N022 | 9.50 | 412.87 | L | LANDMARK: Canal de la Robine lock of Mandirac | lock | ground [?] | canal along the line; 40 m from track | 43.12208, 3.03093 | 185° | C BDT | P4 | kit |
| N023 | 10.39 | 413.765 | - | rail bridge: Canal d'arrosage | 10 m [C SNCF 2018] | rail 1.0 [E] | line on bridge | 43.11410, 3.02983 | 183° | C SNCF 2018 list | P4 | kit |
| N024 | 10.92 | 414.287 | - | Level crossing PN 405 | classe 17 [C SNCF] | rail 1.3 [E] | at grade; road: Autre; barriers [?] | 43.10941, 3.02991 | 180° | C SNCF | P3 | kit |
| N025 | 12.69 | 416.06 | - | JUNCTION: 2 crossover ways | [?] (OSM geometry only) | rail 1.9 [E] | at the line | 43.09379, 3.02665 | 182° | C OSM service=crossover | P4 | track |
| N026 | 16.13 | 419.502 | - | rail bridge: Canal des Romains | 10 m [C SNCF 2018] | rail 2.1 [E] | line on bridge | 43.06379, 3.02454 | 162° | C SNCF 2018 list | P4 | kit |
| N027 | 18.85 | 422.224 | - | rail bridge: Communication d'étangs | 10 m [C SNCF 2018] | rail 1.9 [E] | line on bridge | 43.04465, 3.04418 | 143° | C SNCF 2018 list | P4 | kit |
| N028 | 20.99 | 424.36 | both | YARD/SIDINGS: Port-la-Nouvelle port and industrial spurs | KM 21.0-22.5, up to 120 m away [C OSM] | rail 3.1 [E] | beside the line | 43.02663, 3.04083 | 202° | C OSM | P3 | track |
| N029 | 21.09 | 424.46 | L | LANDMARK: Port-la-Nouvelle **silo** | 23.6 m high, about 5400 m² [C BDT] | ground [?] | harbour silo, the town skyline; 570 m from track | 43.02399, 3.04694 | 201° | C BDT | P2 | unique, far |
| N030 | 21.20 | 424.57 | - | JUNCTION: 1 crossover way | [?] (OSM geometry only) | rail 3.9 [E] | at the line | 43.02487, 3.03991 | 200° | C OSM service=crossover | P4 | track |
| N031 | 21.24 | 424.605 | - | **Bridge over the Port-la-Nouvelle channel** | 80 m [C SNCF 2018] | rail 3.9 [E] | line on bridge | 43.02457, 3.03976 | 200° | C SNCF 2018 list | P1 | unique |
| N032 | 21.31 | 424.68 | - | road bridge over the line (D6139) | 1 deck, 7 m carriageway [C BDT] | rail 3.9 [E] | +6.8 m above rail [E], crossing 48° | 43.02392, 3.03946 | 199° | C BDT | P4 | kit |
| N033 | 21.41 | 424.783 | - | rail bridge: Canal des Carrières | 40 m [C SNCF 2018] | rail 4.2 [E] | line on bridge | 43.02305, 3.03909 | 195° | C SNCF 2018 list | P3 | kit |
| N034 | 21.46 | 424.828 | - | Level crossing PN 406 | classe 18 [C SNCF] | rail 3.6 [E] | at grade; road: CD703-0; barriers [?] | 43.02265, 3.03898 | 191° | C SNCF | P3 | kit |
| N035 | 21.57 | 424.94 | L | LANDMARK: Port-la-Nouvelle church | 14 m [C BDT] | ground [?] | church; 400 m from track | 43.02144, 3.04368 | 184° | C OSM, BDT | P4 | kit |
| N036 | 21.76 | 425.13 | - | STATION: Port-la-Nouvelle station | see section 2 | rail 2.5 [E] | at line | 43.01994, 3.03875 | 181° | C OSM node, SNCF list | P2 | unique |
| N037 | 21.79 | 425.16 | - | **footbridge**, Port-la-Nouvelle | [?] | rail 2.5 [E] | crosses the line | 43.01965, 3.03874 | 181° | C SNCF footbridge list | P2 | unique |
| N038 | 22.59 | 425.96 | - | road bridge over the line (BD DU GENERAL DE GAULLE) | 1 deck, 7 m carriageway [C BDT] | rail 2.8 [E] | +6.2 m above rail [E], crossing 90° | 43.01251, 3.03932 | 168° | C BDT | P4 | kit |
| N039 | 22.63 | 426.00 | - | JUNCTION: 1 crossover way | [?] (OSM geometry only) | rail 2.8 [E] | at the line | 43.01217, 3.03942 | 168° | C OSM service=crossover | P4 | track |
| N040 | 23.90 | 427.27 | L | LANDMARK: Port-la-Nouvelle lighthouse | 20 m [C OSM] | ground [?] | lighthouse at the harbour mouth; 2550 m from track | 43.01237, 3.06980 | 168° | C OSM | P4 | unique, far |
| N041 | 24.33 | 427.70 | R | LANDMARK: World War II bunkers south of Port-la-Nouvelle | 2 to 7 m [C BDT], 6 footprints | ground [?] | blockhouses; 320 m from track | 42.99661, 3.03984 | 168° | C BDT | P4 | kit |
| N042 | 26.06 | 429.426 | - | Level crossing PN 407 | classe 17 [C SNCF] | rail 2.4 [E] | at grade; road: CR; barriers [?] | 42.98214, 3.04060 | 201° | C SNCF | P3 | kit |
| N043 | 30.00 | 433.37 | R | LANDMARK: wind farms (65 turbines within 6.5 km, KM 21 to 45) | [?] model and height | ground [?] | 2.5 to 6.4 km from track | [?] | 205° | C OSM | P2 | kit, far |
| N044 | 31.12 | 434.485 | - | rail bridge: name [?] | 26 m [C SNCF 2018] | rail 2.6 [E] | line on bridge | 42.93996, 3.01738 | 205° | C SNCF 2018 list | P4 | kit |
| N045 | 31.41 | 434.783 | - | rail bridge: name [?] | 11 m [C SNCF 2018] | rail 2.5 [E] | line on bridge | 42.93753, 3.01585 | 205° | C SNCF 2018 list | P4 | kit |
| N046 | 31.62 | 434.99 | - | JUNCTION: 2 crossover ways | [?] (OSM geometry only) | rail 2.5 [E] | at the line | 42.93584, 3.01478 | 205° | C OSM service=crossover | P4 | track |
| N047 | 32.00 | 435.37 | - | **footbridge**, Leucate-La Franqui station | [?] | rail 3.0 [E] | crosses the line | 42.93275, 3.01283 | 205° | C SNCF footbridge list | P2 | unique |
| N048 | 32.00 | 435.37 | - | STATION: Leucate-La Franqui station | see section 2 | rail 3.0 [E] | at line | 42.93274, 3.01282 | 205° | C OSM node, SNCF list | P2 | unique |
| N049 | 32.04 | 435.41 | - | footpath bridge over the line | 1 deck [C BDT] | rail 3.0 [E] | +5.7 m above rail [E], crossing 89° | 42.93243, 3.01263 | 205° | C BDT | P4 | kit |
| N050 | 32.17 | 435.54 | - | track bridge over the line | 1 deck [C BDT] | rail 7.2 [E] | over the line, height [?], crossing 85° | 42.93134, 3.01194 | 205° | C BDT | P4 | kit |
| N051 | 32.76 | 436.13 | L | LANDMARK: Lapalme / Leucate lighthouse on the cape | 20 m [C OSM] | ground [?] | Leucate cliff and lighthouse, across the lagoon; 4230 m from track | 42.91054, 3.05598 | 205° | C OSM | P4 | unique, far |
| N052 | 33.10 | 436.469 | - | rail bridge: canal de liaison entre étangs | 4 m [C SNCF 2018] | rail 2.0 [E] | line on bridge | 42.92377, 3.00716 | 205° | C SNCF 2018 list | P5 | kit |
| N053 | 34.12 | 437.495 | - | rail bridge: Ravin de Canaveyre | 18 m [C SNCF 2018] | rail 1.6 [E] | line on bridge | 42.91517, 3.00282 | 182° | C SNCF 2018 list | P4 | kit |
| N054 | 34.50 | 437.866 | - | rail bridge: Ravin de Moucheyre | 12 m [C SNCF 2018] | rail 3.4 [E] | line on bridge | 42.91184, 3.00292 | 178° | C SNCF 2018 list | P4 | kit |
| N055 | 35.23 | 438.604 | - | rail bridge: Chemin | 5 m [C SNCF 2018] | rail 4.6 [E] | line on bridge | 42.90520, 3.00291 | 189° | C SNCF 2018 list | P5 | kit |
| N056 | 35.81 | 439.180 | - | rail bridge: Chemin de Pont Arrouch | 9 m [C SNCF 2018] | rail 2.6 [E] | line on bridge | 42.90027, 3.00076 | 199° | C SNCF 2018 list | P5 | kit |
| N057 | 36.81 | 440.180 | - | rail bridge: Communication d'étangs | 4 m [C SNCF 2018] | rail 3.1 [E] | line on bridge | 42.89163, 2.99740 | 192° | C SNCF 2018 list | P5 | kit |
| N058 | 36.94 | 440.31 | R | LANDMARK: Château de Fitou | [?] | ground [?] | castle ruin above Fitou; 1660 m from track | 42.89360, 2.97714 | 192° | C OSM | P3 | unique, far |
| N059 | 38.14 | 441.512 | - | Level crossing PN 409 | classe 17 [C SNCF] | rail 3.3 [E] | at grade; road: VC; barriers [?] | 42.87991, 2.99396 | 192° | C SNCF | P3 | kit |
| N060 | 39.96 | 443.334 | - | rail bridge: Chemin | 4 m [C SNCF 2018] | rail 3.7 [E] | line on bridge | 42.86635, 2.98302 | 239° | C SNCF 2018 list | P5 | kit |
| N061 | 42.17 | 445.536 | - | rail bridge: Resurgence de Salse | 19 m [C SNCF 2018] | rail 3.0 [E] | line on bridge | 42.85802, 2.95889 | 257° | C SNCF 2018 list | P4 | kit |
| N062 | 42.25 | 445.624 | - | rail bridge: Chemin et Canal | 12 m [C SNCF 2018] | rail 4.6 [E] | line on bridge | 42.85782, 2.95785 | 252° | C SNCF 2018 list | P4 | kit |
| N063 | 42.57 | 445.944 | - | Level crossing PN 410 | classe 17 [C SNCF] | rail 5.4 [E] | at grade; road: Autre; barriers [?] | 42.85654, 2.95436 | 236° | C SNCF | P3 | kit |
| N064 | 43.97 | 447.344 | - | rail bridge: D 900 | 24 m [C SNCF 2018] | rail 7.5 [E] | line on bridge | 42.85164, 2.93933 | 266° | C SNCF 2018 list | P4 | kit |
| N065 | 44.46 | 447.826 | - | rail bridge: Ravin | 10 m [C SNCF 2018] | rail 7.5 [E] | line on bridge | 42.85033, 2.93377 | 238° | C SNCF 2018 list | P4 | kit |
| N066 | 44.73 | 448.100 | - | rail bridge: Ravin de la Coume-Franca | 6 m [C SNCF 2018] | rail 8.0 [E] | line on bridge | 42.84878, 2.93116 | 226° | C SNCF 2018 list | P5 | kit |
| N067 | 46.15 | 449.52 | R | LANDMARK: **Forteresse de Salses** | towers 10 to 20 m [C BDT] | ground [?] | late 15th century fortress, low brick and stone mass with round towers; 80 m from track | 42.83960, 2.91880 | 205° | C BDT, OSM | P1 | unique |
| N068 | 46.21 | 449.58 | - | JUNCTION: 2 crossover ways | [?] (OSM geometry only) | rail 9.2 [E] | at the line | 42.83883, 2.91939 | 205° | C OSM service=crossover | P4 | track |
| N069 | 46.36 | 449.730 | - | rail bridge: Chemin du Fort-de-Salses | 6 m [C SNCF 2018] | rail 9.7 [E] | line on bridge | 42.83760, 2.91863 | 204° | C SNCF 2018 list | P5 | kit |
| N070 | 46.60 | 449.97 | - | STATION: Salses station | see section 2 | rail 9.8 [E] | at line | 42.83563, 2.91743 | 204° | C OSM node, SNCF list | P2 | unique |
| N071 | 46.77 | 450.14 | L | LANDMARK: Salses church | 8 m [C BDT] | ground [?] | village church and clock; 170 m from track | 42.83386, 2.91890 | 192° | C BDT | P3 | unique |
| N072 | 46.82 | 450.193 | - | Level crossing PN 411 | classe 17 [C SNCF] | rail 8.9 [E] | at grade; road: CD 5-B; barriers [?] | 42.83371, 2.91668 | 190° | C SNCF | P3 | kit |
| N073 | 47.23 | 450.597 | - | rail bridge: Ravin de Ste-Colombe | 6 m [C SNCF 2018] | rail 10.0 [E] | line on bridge | 42.83008, 2.91640 | 182° | C SNCF 2018 list | P5 | kit |
| N074 | 47.53 | 450.900 | - | rail bridge: Ravin de la Croix-Rouge | 6 m [C SNCF 2018] | rail 11.0 [E] | line on bridge | 42.82736, 2.91624 | 182° | C SNCF 2018 list | P5 | kit |
| N075 | 48.56 | 451.927 | - | rail bridge: Ravin d'Endival | 7 m [C SNCF 2018] | rail 14.0 [E] | line on bridge | 42.81822, 2.91458 | 195° | C SNCF 2018 list | P5 | kit |
| N076 | 49.46 | 452.83 | R | YARD/SIDINGS: siding, north of Rivesaltes | KM 49.5-50.2 [C OSM] | rail 16.3 [E] | beside the line | 42.81065, 2.91061 | 206° | C OSM | P4 | track |
| N077 | 49.54 | 452.909 | - | Level crossing PN 412 | classe 17 [C SNCF] | rail 16.3 [E] | at grade; road: VC; barriers [?] | 42.81002, 2.91015 | 208° | C SNCF | P3 | kit |
| N078 | 50.46 | 453.83 | R | LANDMARK: Camp de Rivesaltes memorial area | [?] | ground [?] | low barracks; 1220 m from track | 42.80898, 2.89215 | 214° | C OSM | P4 | kit, far |
| N079 | 50.58 | 453.949 | - | rail bridge: Fosse | 4 m [C SNCF 2018] | rail 18.2 [E] | line on bridge | 42.80194, 2.90378 | 214° | C SNCF 2018 list | P5 | kit |
| N080 | 50.58 | 453.949 | - | Level crossing PN 413 | classe 18 [C SNCF] | rail 18.2 [E] | at grade; road: VC; barriers [?] | 42.80194, 2.90378 | 214° | C SNCF | P3 | kit |
| N081 | 50.59 | 453.96 | both | YARD/SIDINGS: spurs north of Rivesaltes | KM 50.6-51.5 [C OSM] | rail 18.2 [E] | beside the line | 42.80186, 2.90370 | 215° | C OSM | P4 | track |
| N082 | 51.73 | 455.10 | - | motorway bridge over the line (A9) | 2 decks, 14+14 m carriageway [C BDT] | rail 20.2 [E] | +8.9 m above rail [E], crossing 39° | 42.79362, 2.89542 | 224° | C BDT | P3 | kit |
| N083 | 52.71 | 456.08 | - | road bridge over the line (D12) | 1 deck, 7 m carriageway [C BDT] | rail 22.5 [E] | +8.4 m above rail [E], crossing 86° | 42.78795, 2.88628 | 237° | C BDT | P4 | kit |
| N084 | 53.91 | 457.283 | - | rail bridge: Avenue de la Farigoule | 6 m [C SNCF 2018] | rail 24.2 [E] | line on bridge | 42.78217, 2.87379 | 238° | C SNCF 2018 list | P5 | kit |
| N085 | 54.68 | 458.045 | - | rail bridge: Route de Tuchan+ le Roboul | 23 m [C SNCF 2018] | rail 26.8 [E] | line on bridge | 42.77738, 2.86736 | 204° | C SNCF 2018 list | P4 | kit |
| N086 | 55.00 | 458.365 | - | **Agly viaduct** | 214 m [C SNCF 2018] | rail 27.4 [E] | line on bridge | 42.77462, 2.86631 | 191° | C SNCF 2018 list | P1 | unique |
| N087 | 55.24 | 458.61 | - | JUNCTION: 2 crossover ways | [?] (OSM geometry only) | rail 27.8 [E] | at the line | 42.77245, 2.86579 | 184° | C OSM service=crossover | P4 | track |
| N088 | 55.27 | 458.64 | both | YARD/SIDINGS: Rivesaltes station yard; Carcassonne - Rivesaltes branch on the right at KM 55.3 | KM 55.3-56.2, up to 85 m away [C OSM] | rail 29.4 [E] | beside the line | 42.77218, 2.86577 | 184° | C OSM | P3 | track |
| N089 | 55.55 | 458.924 | - | rail bridge: Rue d'Espira et Ruisseau la Lobère | 23 m [C SNCF 2018] | rail 29.0 [E] | line on bridge | 42.76966, 2.86619 | 164° | C SNCF 2018 list | P4 | kit |
| N090 | 55.94 | 459.31 | - | STATION: Rivesaltes station | see section 2 | rail 27.9 [E] | at line | 42.76637, 2.86773 | 162° | C OSM node, SNCF list | P2 | unique |
| N091 | 55.98 | 459.35 | - | **footbridge**, Rivesaltes station | [?] | rail 27.9 [E] | crosses the line | 42.76606, 2.86787 | 162° | C SNCF footbridge list | P2 | unique |
| N092 | 56.22 | 459.586 | - | rail bridge: Avenue de l'aéroport | 30 m [C SNCF 2018] | rail 27.7 [E] | line on bridge | 42.76400, 2.86875 | 162° | C SNCF 2018 list | P3 | kit |
| N093 | 56.24 | 459.61 | - | JUNCTION: 2 crossover ways | [?] (OSM geometry only) | rail 27.7 [E] | at the line | 42.76380, 2.86885 | 161° | C OSM service=crossover | P4 | track |
| N094 | 56.80 | 460.165 | - | rail bridge: Chemin | 5 m [C SNCF 2018] | rail 27.6 [E] | line on bridge | 42.75907, 2.87102 | 159° | C SNCF 2018 list | P5 | kit |
| N095 | 58.24 | 461.614 | - | Level crossing PN 416 | classe 17 [C SNCF] | rail 31.1 [E] | at grade; road: CR; barriers [?] | 42.74670, 2.87666 | 161° | C SNCF | P3 | kit |
| N096 | 58.67 | 462.042 | - | rail bridge: Rivière de Llabanerg | 20 m [C SNCF 2018] | rail 33.9 [E] | line on bridge | 42.74305, 2.87833 | 161° | C SNCF 2018 list | P4 | kit |
| N097 | 60.42 | 463.79 | - | slip road bridge over the line (D900E7) | 4 decks, 3.5+3.5+3.5+3.5 m carriageway [C BDT] | rail 35.7 [E] | +9.1 m above rail [E], crossing 83° | 42.72776, 2.87824 | 204° | C BDT | P4 | kit |
| N098 | 61.83 | 465.203 | - | rail bridge: Ravin de la couragade | 5 m [C SNCF 2018] | rail 34.8 [E] | line on bridge | 42.71607, 2.87169 | 184° | C SNCF 2018 list | P5 | kit |
| N099 | 61.96 | 465.33 | - | motorway bridge over the line (A9) | 2 decks, 14+14 m carriageway [C BDT] | rail 35.1 [E] | +9.4 m above rail [E], crossing 20° | 42.71492, 2.87169 | 177° | C BDT | P3 | kit |
| N100 | 62.02 | 465.387 | - | rail bridge: Canal d'irrigation Le Pial | 16 m [C SNCF 2018] | rail 35.1 [E] | line on bridge | 42.71442, 2.87176 | 174° | C SNCF 2018 list | P4 | kit |
| N101 | 62.16 | 465.53 | - | motorway bridge over the line (D900) | 3 decks, 10.5+10.5+4 m carriageway [C BDT] | rail 35.3 [E] | +8.2 m above rail [E], crossing 33° | 42.71318, 2.87209 | 164° | C BDT | P3 | kit |
| N102 | 62.31 | 465.675 | - | rail bridge: Chemin | 12 m [C SNCF 2018] | rail 35.9 [E] | line on bridge | 42.71190, 2.87260 | 163° | C SNCF 2018 list | P4 | kit |
| N103 | 62.51 | 465.885 | - | rail bridge: Avenue Brutus D 616 | 25 m [C SNCF 2018] | rail 35.9 [E] | line on bridge | 42.71010, 2.87336 | 162° | C SNCF 2018 list | P4 | kit |
| N104 | 62.64 | 466.011 | - | rail bridge: Chemin exploitation | 6 m [C SNCF 2018] | rail 35.7 [E] | line on bridge | 42.70901, 2.87381 | 163° | C SNCF 2018 list | P5 | kit |
| N105 | 62.75 | 466.120 | - | rail bridge: Chemin de Neguebous | 10 m [C SNCF 2018] | rail 35.9 [E] | line on bridge | 42.70808, 2.87420 | 162° | C SNCF 2018 list | P4 | kit |
| N106 | 62.83 | 466.202 | - | rail bridge: OA Décharge | 56 m [C SNCF 2018] | rail 35.9 [E] | line on bridge | 42.70737, 2.87451 | 162° | C SNCF 2018 list | P3 | kit |
| N107 | 63.28 | 466.654 | - | rail bridge: Avenue St Esteve | 10 m [C SNCF 2018] | rail 36.1 [E] | line on bridge | 42.70349, 2.87615 | 163° | C SNCF 2018 list | P4 | kit |
| N108 | 63.38 | 466.753 | - | rail bridge: OA Décharge | 56 m [C SNCF 2018] | rail 36.5 [E] | line on bridge | 42.70264, 2.87651 | 163° | C SNCF 2018 list | P3 | kit |
| N109 | 63.53 | 466.904 | - | rail bridge: Ancien chemin de Pezilla | 8 m [C SNCF 2018] | rail 36.5 [E] | line on bridge | 42.70134, 2.87707 | 162° | C SNCF 2018 list | P5 | kit |
| N110 | 63.55 | 466.92 | - | JUNCTION: 5 crossover ways | [?] (OSM geometry only) | rail 36.7 [E] | at the line | 42.70121, 2.87713 | 164° | C OSM service=crossover | P4 | track |
| N111 | 63.67 | 467.042 | - | **Viaduct over the Têt and the D900**, Perpignan | 380 m [C SNCF 2018] | rail 36.7 [E] | line on bridge | 42.70016, 2.87757 | 162° | C SNCF 2018 list | P1 | unique |
| N112 | 63.82 | 467.187 | - | rail bridge: Avenue de Prades | 30 m [C SNCF 2018] | rail 36.7 [E] | line on bridge | 42.69891, 2.87809 | 163° | C SNCF 2018 list | P3 | kit |
| N113 | 63.85 | 467.220 | - | rail bridge: Canal des 4 Cazals | 10 m [C SNCF 2018] | rail 36.7 [E] | line on bridge | 42.69863, 2.87822 | 162° | C SNCF 2018 list | P4 | kit |
| N114 | 63.85 | 467.221 | - | rail bridge: Canal des 4 Cazals 1 | 8 m [C SNCF 2018] | rail 36.7 [E] | line on bridge | 42.69862, 2.87822 | 162° | C SNCF 2018 list | P5 | kit |
| N115 | 64.10 | 467.47 | L | LANDMARK: Perpignan cathedral | [?] | ground [?] | cathedral in the old town; 1520 m from track | 42.70059, 2.89711 | 163° | C OSM | P3 | unique, far |
| N116 | 64.13 | 467.50 | - | subway, Perpignan station | [?] | rail 36.2 [E] | UNDER the line; stair heads on the platforms | 42.69631, 2.87944 | 163° | C SNCF underpass list | P3 | kit |
| N117 | 64.14 | 467.51 | - | STATION: Perpignan station | see section 2 | rail 36.2 [E] | at line | 42.69620, 2.87948 | 163° | C OSM node, SNCF list | P1 | unique |
| N118 | 64.39 | 467.76 | - | JUNCTION: 8 crossover ways | [?] (OSM geometry only) | rail 36.0 [E] | at the line | 42.69403, 2.88030 | 170° | C OSM service=crossover | P4 | track |
| N119 | 64.44 | 467.81 | R | JUNCTION: Perpignan - Villefranche-Vernet-les-Bains line | KM 64.4-64.8 [C OSM] | rail 36.0 [E] | beside the line | 42.69359, 2.88041 | 169° | C OSM | P3 | track |
| N120 | 64.44 | 467.813 | - | rail bridge: La Bassa | 45 m [C SNCF 2018] | rail 36.0 [E] | line on bridge | 42.69356, 2.88042 | 169° | C SNCF 2018 list | P3 | kit |
| N121 | 64.66 | 468.027 | - | rail bridge: Cour | 8 m [C SNCF 2018] | rail 36.3 [E] | line on bridge | 42.69171, 2.88112 | 164° | C SNCF 2018 list | P5 | kit |
| N122 | 64.73 | 468.10 | L | LANDMARK: **Palace of the Kings of Majorca** | [?] | ground [?] | citadel and palace; 1220 m from track | 42.69390, 2.89580 | 164° | C OSM | P2 | unique, far |
| N123 | 64.74 | 468.113 | - | rail bridge: Avenue Julien Panchot | 23 m [C SNCF 2018] | rail 36.3 [E] | line on bridge | 42.69096, 2.88141 | 167° | C SNCF 2018 list | P4 | kit |
| N124 | 65.15 | 468.518 | - | rail bridge: Le Ganganeil | 16 m [C SNCF 2018] | rail 35.6 [E] | line on bridge | 42.68735, 2.88202 | 175° | C SNCF 2018 list | P4 | kit |
| N125 | 65.18 | 468.554 | - | Level crossing PN 419 | classe 18 [C SNCF] | rail 35.7 [E] | at grade; road: VC; barriers [?] | 42.68703, 2.88207 | 172° | C SNCF | P3 | kit |
| N126 | 65.20 | 468.57 | L | YARD/SIDINGS: Perpignan yard and freight sidings (spurs) | KM 65.2-66.5, up to 100 m away [C OSM] | rail 35.7 [E] | beside the line | 42.68688, 2.88209 | 174° | C OSM | P3 | track |
| N127 | 66.24 | 469.61 | - | JUNCTION: 2 crossover ways | [?] (OSM geometry only) | rail 38.8 [E] | at the line | 42.67776, 2.88431 | 144° | C OSM service=crossover | P4 | track |
| N128 | 66.55 | 469.92 | - | road bridge over the line (CHE DES ARCADES) | 1 deck, 3 m carriageway [C BDT] | rail 40.0 [E] | +6.1 m above rail [E], crossing 87° | 42.67591, 2.88715 | 117° | C BDT | P4 | kit |
| N129 | 66.72 | 470.09 | - | road bridge over the line (AV D'ESPAGNE) | 1 deck, 5.5 m carriageway [C BDT] | rail 40.0 [E] | +6.3 m above rail [E], crossing 81° | 42.67530, 2.88902 | 112° | C BDT | P4 | kit |
| N130 | 66.90 | 470.270 | - | Level crossing PN 420 | classe 17 [C SNCF] | rail 40.0 [E] | at grade; road: VC; barriers [?] | 42.67469, 2.89106 | 113° | C SNCF | P3 | kit |
| N131 | 67.58 | 470.950 | - | rail bridge: De la Fauceille | 7 m [C SNCF 2018] | rail 39.6 [E] | line on bridge | 42.67234, 2.89876 | 113° | C SNCF 2018 list | P5 | kit |
| N132 | 68.13 | 471.50 | - | road bridge over the line (AV PAUL ALDUY) | 1 deck, 6 m carriageway [C BDT] | rail 35.4 [E] | +9.7 m above rail [E], crossing 66° | 42.67042, 2.90504 | 114° | C BDT | P4 | kit |
| N133 | 69.26 | 472.63 | - | motorway bridge over the line (D914) | 2 decks, 5+5 m carriageway [C BDT] | rail 32.9 [E] | +7.8 m above rail [E], crossing 71° | 42.66285, 2.91393 | 147° | C BDT | P3 | kit |
| N134 | 69.56 | 472.934 | - | Level crossing PN 422 | classe 17 [C SNCF] | rail 31.8 [E] | at grade; road: VC; barriers [?] | 42.66058, 2.91594 | 146° | C SNCF | P3 | kit |
| N135 | 70.28 | 473.647 | - | rail bridge: Agouille de Fontcouverte | 8 m [C SNCF 2018] | rail 27.6 [E] | line on bridge | 42.65523, 2.92076 | 146° | C SNCF 2018 list | P5 | kit |
| N136 | 70.59 | 473.958 | - | **Réart bridge** | 160 m [C SNCF 2018] | rail 27.2 [E] | line on bridge | 42.65289, 2.92286 | 146° | C SNCF 2018 list | P2 | unique |
| N137 | 71.47 | 474.839 | - | rail bridge: D 8 | 18 m [C SNCF 2018] | rail 23.8 [E] | line on bridge | 42.64627, 2.92880 | 147° | C SNCF 2018 list | P4 | kit |
| N138 | 71.87 | 475.235 | - | rail bridge: Chemin de terre | 12 m [C SNCF 2018] | rail 22.0 [E] | line on bridge | 42.64330, 2.93147 | 147° | C SNCF 2018 list | P4 | kit |
| N139 | 72.68 | 476.049 | - | rail bridge: D 39 | 12 m [C SNCF 2018] | rail 19.0 [E] | line on bridge | 42.63719, 2.93696 | 147° | C SNCF 2018 list | P4 | kit |
| N140 | 73.26 | 476.629 | - | rail bridge: Chemin de la Creu de Ferrou | 12 m [C SNCF 2018] | rail 16.6 [E] | line on bridge | 42.63283, 2.94087 | 147° | C SNCF 2018 list | P4 | kit |
| N141 | 73.95 | 477.317 | - | rail bridge: Plaine de de Décharge | 29 m [C SNCF 2018] | rail 12.5 [E] | line on bridge | 42.62766, 2.94551 | 147° | C SNCF 2018 list | P4 | kit |
| N142 | 74.04 | 477.409 | - | rail bridge: D 80 | 12 m [C SNCF 2018] | rail 11.5 [E] | line on bridge | 42.62696, 2.94613 | 146° | C SNCF 2018 list | P4 | kit |
| N143 | 74.30 | 477.67 | L | LANDMARK: Château de Corneilla-del-Vercol | [?] | ground [?] | castle very close to the line; 90 m from track | 42.62548, 2.94877 | 146° | C OSM | P2 | unique |
| N144 | 74.56 | 477.930 | - | rail bridge: Agouille de Mar | 23 m [C SNCF 2018] | rail 10.3 [E] | line on bridge | 42.62306, 2.94965 | 147° | C SNCF 2018 list | P4 | kit |
| N145 | 75.84 | 479.213 | - | Level crossing PN 424 | classe 17 [C SNCF] | rail 14.0 [E] | at grade; road: CD 80-0; barriers [?] | 42.61341, 2.95828 | 147° | C SNCF | P3 | kit |
| N146 | 76.46 | 479.831 | - | rail bridge: Quartier Delhom | 12 m [C SNCF 2018] | rail 17.7 [E] | line on bridge | 42.60877, 2.96245 | 146° | C SNCF 2018 list | P4 | kit |
| N147 | 77.01 | 480.381 | - | rail bridge: Chemin de Villeneuve | 18 m [C SNCF 2018] | rail 17.8 [E] | line on bridge | 42.60419, 2.96482 | 176° | C SNCF 2018 list | P4 | kit |
| N148 | 77.19 | 480.56 | - | JUNCTION: 1 crossover way | [?] (OSM geometry only) | rail 19.1 [E] | at the line | 42.60259, 2.96484 | 186° | C OSM service=crossover | P4 | track |
| N149 | 77.44 | 480.81 | both | YARD/SIDINGS: Elne station yard; Elne - Arles-sur-Tech line on the right | KM 77.4-78.4 [C OSM] | rail 19.6 [E] | beside the line | 42.60037, 2.96432 | 192° | C OSM | P3 | track |
| N150 | 77.44 | 480.81 | L | LANDMARK: **Elne cathedral** | [?] | ground [?] | cathedral with two unequal towers on the hill above the station; 650 m from track | 42.59914, 2.97205 | 192° | C OSM | P1 | unique |
| N151 | 77.59 | 480.957 | - | rail bridge: D 612 Avenue Général de Gaulle | 20 m [C SNCF 2018] | rail 20.3 [E] | line on bridge | 42.59908, 2.96396 | 192° | C SNCF 2018 list | P4 | kit |
| N152 | 77.81 | 481.18 | - | STATION: Elne station | see section 2 | rail 18.4 [E] | at line | 42.59711, 2.96341 | 192° | C OSM node, SNCF list | P2 | unique |
| N153 | 78.10 | 481.470 | - | rail bridge: Canal d'Elne | 12 m [C SNCF 2018] | rail 18.3 [E] | line on bridge | 42.59456, 2.96268 | 192° | C SNCF 2018 list | P4 | kit |
| N154 | 79.39 | 482.761 | - | **Tech viaduct** | 156 m [C SNCF 2018] | rail 20.8 [E] | line on bridge | 42.58309, 2.96153 | 173° | C SNCF 2018 list | P1 | unique |
| N155 | 80.25 | 483.615 | - | rail bridge: D 11 | 18 m [C SNCF 2018] | rail 19.2 [E] | line on bridge | 42.57617, 2.96538 | 130° | C SNCF 2018 list | P4 | kit |
| N156 | 80.57 | 483.937 | - | rail bridge: L'Agouille-Cap-d'Al | 20 m [C SNCF 2018] | rail 18.0 [E] | line on bridge | 42.57437, 2.96847 | 128° | C SNCF 2018 list | P4 | kit |
| N157 | 81.01 | 484.385 | - | rail bridge: Voie Communale | 12 m [C SNCF 2018] | rail 18.2 [E] | line on bridge | 42.57188, 2.97279 | 128° | C SNCF 2018 list | P4 | kit |
| N158 | 81.84 | 485.214 | - | rail bridge: La Riberette + Voie Communale | 38 m [C SNCF 2018] | rail 19.7 [E] | line on bridge | 42.56730, 2.98081 | 128° | C SNCF 2018 list | P3 | kit |
| N159 | 81.88 | 485.250 | - | rail bridge: Chemin de terre | 12 m [C SNCF 2018] | rail 19.7 [E] | line on bridge | 42.56710, 2.98116 | 128° | C SNCF 2018 list | P4 | kit |
| N160 | 82.58 | 485.952 | - | Level crossing PN 425 | classe 17 [C SNCF] | rail 18.1 [E] | at grade; road: VC; barriers [?] | 42.56324, 2.98796 | 128° | C SNCF | P3 | kit |
| N161 | 82.84 | 486.208 | - | rail bridge: Ravin de Taxo | 12 m [C SNCF 2018] | rail 17.6 [E] | line on bridge | 42.56182, 2.99044 | 128° | C SNCF 2018 list | P4 | kit |
| N162 | 82.95 | 486.321 | - | Level crossing PN 426 | classe 17 [C SNCF] | rail 17.4 [E] | at grade; road: VC; barriers [?] | 42.56120, 2.99153 | 128° | C SNCF | P3 | kit |
| N163 | 83.73 | 487.10 | - | road bridge over the line (CHE DE SAINT-ANDRE) | 1 deck, 3 m carriageway [C BDT] | rail 16.6 [E] | +8.5 m above rail [E], crossing 89° | 42.55687, 2.99911 | 128° | C BDT | P4 | kit |
| N164 | 84.15 | 487.524 | - | rail bridge: Ravin+Ruisseau | 7 m [C SNCF 2018] | rail 15.6 [E] | line on bridge | 42.55456, 3.00317 | 128° | C SNCF 2018 list | P5 | kit |
| N165 | 84.45 | 487.82 | - | motorway bridge over the line (D914) | 2 decks, 10+10 m carriageway [C BDT] | rail 15.6 [E] | +12.1 m above rail [E], crossing 53° | 42.55295, 3.00602 | 128° | C BDT | P3 | kit |
| N166 | 84.75 | 488.12 | - | road bridge over the line (D618) | 2 decks, 7 m carriageway [C BDT] | rail 13.0 [E] | +12.9 m above rail [E], crossing 53° | 42.55125, 3.00898 | 128° | C BDT | P4 | kit |
| N167 | 85.67 | 489.041 | - | rail bridge: La Massane + Rue du 11 Novembre | 60 m [C SNCF 2018] | rail 13.7 [E] | line on bridge | 42.54619, 3.01785 | 128° | C SNCF 2018 list | P3 | kit |
| N168 | 85.74 | 489.107 | - | rail bridge: Ravin Den-Barret | 16 m [C SNCF 2018] | rail 13.7 [E] | line on bridge | 42.54582, 3.01849 | 128° | C SNCF 2018 list | P4 | kit |
| N169 | 85.97 | 489.34 | L | LANDMARK: Argelès church tower | 40 m [C BDT] | ground [?] | bell tower; 240 m from track | 42.54624, 3.02249 | 128° | C BDT | P3 | unique |
| N170 | 86.01 | 489.381 | - | rail bridge: Rue du Repos | 14 m [C SNCF 2018] | rail 13.3 [E] | line on bridge | 42.54431, 3.02114 | 128° | C SNCF 2018 list | P4 | kit |
| N171 | 86.11 | 489.48 | - | subway, Argelès-sur-Mer station | [?] | rail 12.9 [E] | UNDER the line; stair heads on the platforms | 42.54377, 3.02209 | 128° | C SNCF underpass list | P3 | kit |
| N172 | 86.11 | 489.48 | - | STATION: Argelès-sur-Mer station | see section 2 | rail 12.9 [E] | at line | 42.54376, 3.02210 | 128° | C OSM node, SNCF list | P2 | unique |
| N173 | 86.29 | 489.662 | - | rail bridge: Agouille d' en Salllères | 12 m [C SNCF 2018] | rail 12.5 [E] | line on bridge | 42.54276, 3.02386 | 128° | C SNCF 2018 list | P4 | kit |
| N174 | 86.48 | 489.847 | - | Level crossing PN 427 | classe 17 [C SNCF] | rail 11.8 [E] | at grade; road: VC; barriers [?] | 42.54174, 3.02565 | 128° | C SNCF | P3 | kit |
| N175 | 86.56 | 489.930 | - | rail bridge: name [?] | 12 m [C SNCF 2018] | rail 11.8 [E] | line on bridge | 42.54128, 3.02646 | 128° | C SNCF 2018 list | P4 | kit |
| N176 | 86.87 | 490.24 | - | road bridge over the line (CHE DE VALBONNE) | 1 deck, 3 m carriageway [C BDT] | rail 12.3 [E] | +10.0 m above rail [E], crossing 90° | 42.53983, 3.02966 | 118° | C BDT | P4 | kit |
| N177 | 87.18 | 490.545 | - | rail bridge: Ruisseau L'Abat | 22 m [C SNCF 2018] | rail 11.4 [E] | line on bridge | 42.53852, 3.03297 | 118° | C SNCF 2018 list | P4 | kit |
| N178 | 87.28 | 490.65 | R | LANDMARK: Château de Valmy | [?] | ground [?] | turreted 19th century villa on the slope; 900 m from track | 42.53093, 3.02891 | 118° | C OSM | P2 | unique |
| N179 | 87.31 | 490.68 | - | road bridge over the line (D2E) | 1 deck, 7 m carriageway [C BDT] | rail 14.4 [E] | +10.6 m above rail [E], crossing 85° | 42.53793, 3.03446 | 118° | C BDT | P4 | kit |
| N180 | 87.78 | 491.15 | R | LANDMARK: Tour de la Massane | [?] | ground [?] | watchtower on the Albères ridge; 4360 m from track | 42.49818, 3.02631 | 105° | C OSM | P3 | unique, far |
| N181 | 87.80 | 491.165 | - | rail bridge: Ravin Del-Priou | 16 m [C SNCF 2018] | rail 13.5 [E] | line on bridge | 42.53617, 3.03984 | 104° | C SNCF 2018 list | P4 | kit |
| N182 | 88.08 | 491.452 | - | Level crossing PN 428 | classe 17 [C SNCF] | rail 13.6 [E] | at grade; road: VC; barriers [?] | 42.53571, 3.04330 | 99° | C SNCF | P3 | kit |
| N183 | 88.34 | 491.706 | - | rail bridge: Correc de Vall Maria | 14 m [C SNCF 2018] | rail 13.6 [E] | line on bridge | 42.53533, 3.04637 | 99° | C SNCF 2018 list | P4 | kit |
| N184 | 88.69 | 492.060 | - | rail bridge: D 114 | 38 m [C SNCF 2018] | rail 13.3 [E] | line on bridge | 42.53481, 3.05064 | 100° | C SNCF 2018 list | P3 | kit |
| N185 | 88.88 | 492.245 | - | rail bridge: Chemin  de terre | 12 m [C SNCF 2018] | rail 10.7 [E] | line on bridge | 42.53454, 3.05288 | 99° | C SNCF 2018 list | P4 | kit |
| N186 | 88.91 | 492.283 | - | rail bridge: Chemin du MAS CLERC | 12 m [C SNCF 2018] | rail 10.7 [E] | line on bridge | 42.53448, 3.05334 | 98° | C SNCF 2018 list | P4 | kit |
| N187 | 90.01 | 493.378 | - | rail bridge: Passage du Racou | 9 m [C SNCF 2018] | rail 10.7 [E] | line on bridge | 42.53382, 3.06654 | 117° | C SNCF 2018 list | P5 | kit |
| N188 | 90.18 | 493.551 | - | rail bridge: Rivière le Ravanel | 40 m [C SNCF 2018] | rail 14.0 [E] | line on bridge | 42.53294, 3.06829 | 128° | C SNCF 2018 list | P3 | kit |
| N189 | 90.24 | 493.614 | - | rail bridge: Le Petit-Ravanel | 4 m [C SNCF 2018] | rail 14.0 [E] | line on bridge | 42.53258, 3.06889 | 130° | C SNCF 2018 list | P5 | kit |
| N190 | 90.50 | 493.872 | - | rail bridge: Ruisseau | 7 m [C SNCF 2018] | rail 15.3 [E] | line on bridge | 42.53110, 3.07133 | 129° | C SNCF 2018 list | P5 | kit |
| N191 | 90.54 | 493.91 | - | **Tunnel La Croix-de-Force** | 560 m, KM 90.54-91.10 [C BDT] | rail 15.3 [E] | two portals | 42.53088, 3.07169 | 129° | C SNCF 2018, BDT, OSM | P2 | kit |
| N192 | 90.87 | 494.24 | L | LANDMARK: Tour de l'Étoile | 9 m [C BDT] | ground [?] | watchtower above the line; 270 m from track | 42.53091, 3.07692 | 129° | C OSM, BDT | P3 | unique |
| N193 | 91.23 | 494.60 | - | STATION: Collioure station | see section 2 | rail 15.5 [E] | at line | 42.52686, 3.07811 | 140° | C OSM node, SNCF list | P1 | unique |
| N194 | 91.28 | 494.651 | - | rail bridge: Ruisseau | 3 m [C SNCF 2018] | rail 15.5 [E] | line on bridge | 42.52651, 3.07852 | 140° | C SNCF 2018 list | P5 | kit |
| N195 | 91.30 | 494.67 | - | subway, Collioure station | [?] | rail 15.5 [E] | UNDER the line; stair heads on the platforms | 42.52639, 3.07866 | 140° | C SNCF underpass list | P3 | kit |
| N196 | 91.36 | 494.73 | L | LANDMARK: Fort Miradou | [?] | ground [?] | fort north of Collioure; 460 m from track | 42.52867, 3.08346 | 139° | C OSM | P3 | kit |
| N197 | 91.60 | 494.968 | - | rail bridge: Torrent le Douy | 20 m [C SNCF 2018] | rail 16.9 [E] | line on bridge | 42.52442, 3.08116 | 133° | C SNCF 2018 list | P4 | kit |
| N198 | 91.69 | 495.057 | - | rail bridge: D 114 Route d' Argelès | 15 m [C SNCF 2018] | rail 17.5 [E] | line on bridge | 42.52388, 3.08196 | 133° | C SNCF 2018 list | P4 | kit |
| N199 | 91.73 | 495.10 | L | LANDMARK: **Château royal de Collioure** | up to 25 m [C BDT] | ground [?] | royal castle at the harbour; 300 m from track | 42.52555, 3.08485 | 133° | C OSM, BDT | P2 | unique |
| N200 | 91.77 | 495.138 | - | rail bridge: Rue de la Galère | 10 m [C SNCF 2018] | rail 18.1 [E] | line on bridge | 42.52338, 3.08268 | 133° | C SNCF 2018 list | P4 | kit |
| N201 | 91.90 | 495.273 | - | rail bridge: Chemin de la Consolation | 8 m [C SNCF 2018] | rail 17.0 [E] | line on bridge | 42.52255, 3.08390 | 133° | C SNCF 2018 list | P5 | kit |
| N202 | 91.97 | 495.338 | - | rail bridge: Ravin de Coma Cheric | 8 m [C SNCF 2018] | rail 17.0 [E] | line on bridge | 42.52216, 3.08448 | 133° | C SNCF 2018 list | P5 | kit |
| N203 | 92.38 | 495.75 | - | **Tunnel Saint-Elme** | 850 m, KM 92.38-93.23 [C BDT] | rail 16.7 [E] | two portals | 42.51964, 3.08818 | 133° | C SNCF 2018, BDT, OSM | P2 | kit |
| N204 | 92.40 | 495.774 | - | rail bridge: Ravin du Baux | 5 m [C SNCF 2018] | rail 16.7 [E] | line on bridge | 42.51949, 3.08840 | 133° | C SNCF 2018 list | P5 | kit |
| N205 | 92.70 | 496.07 | R | LANDMARK: Fort Dugommier | [?] | ground [?] | fort on the slope; 610 m from track | 42.51365, 3.08596 | 133° | C OSM | P4 | kit, far |
| N206 | 92.80 | 496.17 | L | LANDMARK: **Fort Saint-Elme** | 36 m [C BDT], 198 m NGF [C OSM] | ground [?] | star fort on the hill between Collioure and Port-Vendres; 240 m from track | 42.51864, 3.09389 | 133° | C OSM, BDT | P1 | unique |
| N207 | 93.27 | 496.64 | R | LANDMARK: **Tour Madeloc** | [?] | ground [?] | watchtower on the summit above Banyuls; 3160 m from track | 42.49061, 3.07465 | 127° | C OSM | P2 | unique, far |
| N208 | 93.42 | 496.79 | - | JUNCTION: 1 crossover way | [?] (OSM geometry only) | rail 19.6 [E] | at the line | 42.51363, 3.09784 | 105° | C OSM service=crossover | P4 | track |
| N209 | 93.58 | 496.95 | R | YARD/SIDINGS: Port-Vendres sidings; disused Port-Vendres quay link (KM 94.3-94.7) | KM 93.6-94.3 [C OSM] | rail 21.4 [E] | beside the line | 42.51347, 3.09978 | 91° | C OSM | P4 | track |
| N210 | 93.59 | 496.958 | - | rail bridge: Voie Communale du val de Pinta | 9 m [C SNCF 2018] | rail 21.4 [E] | line on bridge | 42.51347, 3.09988 | 91° | C SNCF 2018 list | P5 | kit |
| N211 | 93.71 | 497.079 | - | rail bridge: Ravin | 9 m [C SNCF 2018] | rail 19.2 [E] | line on bridge | 42.51345, 3.10136 | 91° | C SNCF 2018 list | P5 | kit |
| N212 | 93.81 | 497.18 | - | STATION: Port-Vendres (Port-Vendres-Ville) station | see section 2 | rail 19.2 [E] | at line | 42.51343, 3.10260 | 91° | C OSM node, SNCF list | P2 | unique |
| N213 | 94.38 | 497.75 | - | **Tunnel Chemin-de-Banyuls** | 30 m, KM 94.38-94.41 [C BDT] | rail 20.1 [E] | two portals | 42.51342, 3.10958 | 82° | C SNCF 2018, BDT, OSM | P3 | kit |
| N214 | 94.39 | 497.76 | - | road bridge over the line (RTE DE BANYULS) | 1 deck, 5.5 m carriageway [C BDT] | rail 20.1 [E] | +17.6 m above rail [E], crossing 78° | 42.51344, 3.10973 | 82° | C BDT | P4 | kit |
| N215 | 94.57 | 497.94 | - | JUNCTION: 1 crossover way | [?] (OSM geometry only) | rail 21.4 [E] | at the line | 42.51382, 3.11185 | 79° | C OSM service=crossover | P4 | track |
| N216 | 94.74 | 498.105 | - | rail bridge: Ligne N° 678 300 | 8 m [C SNCF 2018] | rail 21.8 [E] | line on bridge | 42.51380, 3.11385 | 103° | C SNCF 2018 list | P5 | kit |
| N217 | 94.87 | 498.24 | - | road bridge over the line (D114) | 1 deck, 7 m carriageway [C BDT] | rail 21.6 [E] | +13.2 m above rail [E], crossing 85° | 42.51333, 3.11541 | 121° | C BDT | P4 | kit |
| N218 | 94.99 | 498.36 | - | **Tunnel Las Portas** | 420 m, KM 94.99-95.41 [C BDT] | rail 21.2 [E] | two portals | 42.51271, 3.11657 | 129° | C SNCF 2018, BDT, OSM | P2 | kit |
| N219 | 95.21 | 498.58 | L | LANDMARK: Cap Béar lighthouse | 27 m [C OSM] | ground [?] | lighthouse on the cape; 1580 m from track | 42.51557, 3.13669 | 157° | C OSM | P3 | unique, far |
| N220 | 95.85 | 499.220 | - | rail bridge: Ruisseau | 4 m [C SNCF 2018] | rail 18.1 [E] | line on bridge | 42.50552, 3.11840 | 176° | C SNCF 2018 list | P5 | kit |
| N221 | 95.88 | 499.253 | - | rail bridge: D 914 | 7 m [C SNCF 2018] | rail 18.1 [E] | line on bridge | 42.50522, 3.11842 | 178° | C SNCF 2018 list | P5 | kit |
| N222 | 96.14 | 499.511 | - | rail bridge: Ruisseau des Paulilles | 6 m [C SNCF 2018] | rail 18.1 [E] | line on bridge | 42.50291, 3.11822 | 185° | C SNCF 2018 list | P5 | kit |
| N223 | 96.23 | 499.60 | - | road bridge over the line (D86A) | 1 deck, 4 m carriageway [C BDT] | rail 18.1 [E] | +9.4 m above rail [E], crossing 67° | 42.50212, 3.11813 | 185° | C BDT | P4 | kit |
| N224 | 96.60 | 499.970 | - | rail bridge: Ravin | 5 m [C SNCF 2018] | rail 16.8 [E] | line on bridge | 42.49882, 3.11745 | 192° | C SNCF 2018 list | P5 | kit |
| N225 | 96.64 | 500.010 | - | rail bridge: Ravin | 5 m [C SNCF 2018] | rail 16.8 [E] | line on bridge | 42.49847, 3.11735 | 192° | C SNCF 2018 list | P5 | kit |
| N226 | 96.81 | 500.181 | - | rail bridge: Rec de Cosprons | 54 m [C SNCF 2018] | rail 17.1 [E] | line on bridge | 42.49697, 3.11691 | 192° | C SNCF 2018 list | P3 | kit |
| N227 | 96.97 | 500.339 | - | rail bridge: Ancien chemin de port Vendres à Banyuls | 5 m [C SNCF 2018] | rail 17.9 [E] | line on bridge | 42.49556, 3.11672 | 176° | C SNCF 2018 list | P5 | kit |
| N228 | 97.17 | 500.54 | - | **Tunnel Perternère** | 400 m, KM 97.17-97.57 [C BDT] | rail 17.1 [E] | two portals | 42.49382, 3.11733 | 154° | C SNCF 2018, BDT, OSM | P2 | kit |
| N229 | 98.00 | 501.369 | - | rail bridge: Ravin | 4 m [C SNCF 2018] | rail 13.4 [E] | line on bridge | 42.48881, 3.12452 | 140° | C SNCF 2018 list | P5 | kit |
| N230 | 98.01 | 501.38 | - | **Tunnel Las Elmes** | 100 m, KM 98.01-98.11 [C BDT] | rail 13.4 [E] | two portals | 42.48874, 3.12461 | 140° | C SNCF 2018, BDT, OSM | P3 | kit |
| N231 | 98.09 | 501.46 | - | road bridge over the line (D914) | [?] | rail 13.6 [E] | at Las Elmes tunnel | 42.48812, 3.12511 | 149° | C SNCF road bridge list, not in BDT | P4 | kit |
| N232 | 98.27 | 501.640 | - | rail bridge: Rec de Les Redolores | 5 m [C SNCF 2018] | rail 12.7 [E] | line on bridge | 42.48659, 3.12578 | 175° | C SNCF 2018 list | P5 | kit |
| N233 | 98.40 | 501.767 | - | rail bridge: Rec de la Coma Pascola | 6 m [C SNCF 2018] | rail 12.3 [E] | line on bridge | 42.48545, 3.12577 | 187° | C SNCF 2018 list | P5 | kit |
| N234 | 98.58 | 501.954 | - | rail bridge: Ravin/Chemin Port Vendres à Banyuls | 5 m [C SNCF 2018] | rail 12.3 [E] | line on bridge | 42.48382, 3.12518 | 198° | C SNCF 2018 list | P5 | kit |
| N235 | 98.66 | 502.03 | L | LANDMARK: Banyuls seafront and bay | [?] | ground [?] | white and ochre houses round the bay; 350 m from track | 42.48220, 3.12900 | 197° | E | P2 | terrain + kit |
| N236 | 98.68 | 502.05 | - | STATION: Banyuls-sur-Mer station | see section 2 | rail 12.3 [E] | at line | 42.48300, 3.12483 | 197° | C OSM node, SNCF list | P2 | unique |
| N237 | 98.79 | 502.16 | L | LANDMARK: Banyuls church | 7 m [C BDT] | ground [?] | church; 270 m from track | 42.48138, 3.12762 | 197° | C OSM, BDT | P4 | kit |
| N238 | 98.95 | 502.320 | - | rail bridge: Ravin des Caules | 5 m [C SNCF 2018] | rail 12.1 [E] | line on bridge | 42.48067, 3.12389 | 196° | C SNCF 2018 list | P5 | kit |
| N239 | 99.19 | 502.557 | - | rail bridge: Ravin de Balboumpo | 5 m [C SNCF 2018] | rail 10.5 [E] | line on bridge | 42.47859, 3.12330 | 180° | C SNCF 2018 list | P5 | kit |
| N240 | 99.36 | 502.732 | - | rail bridge: Rue Jules Ferry | 7 m [C SNCF 2018] | rail 12.9 [E] | line on bridge | 42.47705, 3.12367 | 157° | C SNCF 2018 list | P5 | kit |
| N241 | 99.69 | 503.065 | - | **Baillaury viaduct**, Banyuls (over the Avenue de Gaulle) | 96 m [C SNCF 2018] | rail 15.5 [E] | line on bridge | 42.47477, 3.12624 | 130° | C SNCF 2018 list | P1 | unique |
| N242 | 100.10 | 503.470 | - | rail bridge: Ravin d'en Franc | 5 m [C SNCF 2018] | rail 21.5 [E] | line on bridge | 42.47387, 3.13091 | 88° | C SNCF 2018 list | P5 | kit |
| N243 | 100.56 | 503.928 | - | rail bridge: Ravin d'Alzinassa | 5 m [C SNCF 2018] | rail 29.0 [E] | line on bridge | 42.47281, 3.13624 | 116° | C SNCF 2018 list | P5 | kit |
| N244 | 100.88 | 504.245 | - | rail bridge: Ravin du grand Bau | 6 m [C SNCF 2018] | rail 32.8 [E] | line on bridge | 42.47139, 3.13961 | 121° | C SNCF 2018 list | P5 | kit |
| N245 | 101.01 | 504.38 | - | **Tunnel Peyrefitte** | 1220 m, KM 101.01-102.23 [C BDT] | rail 34.5 [E] | two portals | 42.47076, 3.14102 | 123° | C SNCF 2018, BDT, OSM | P1 | unique |
| N246 | 102.35 | 505.717 | - | rail bridge: Rec de la Torrassa | 4 m [C SNCF 2018] | rail 34.5 [E] | line on bridge | 42.46139, 3.15116 | 145° | C SNCF 2018 list | P5 | kit |
| N247 | 102.64 | 506.006 | - | rail bridge: Ravin de Peyrefite | 4 m [C SNCF 2018] | rail 31.4 [E] | line on bridge | 42.45945, 3.15349 | 126° | C SNCF 2018 list | P5 | kit |
| N248 | 102.87 | 506.240 | - | rail bridge: Rec Del Llouret | 4 m [C SNCF 2018] | rail 31.4 [E] | line on bridge | 42.45833, 3.15592 | 122° | C SNCF 2018 list | P5 | kit |
| N249 | 103.23 | 506.60 | - | road bridge over the line (AV DU PROFESSEUR HENRI MARY) | 1 deck, 6 m carriageway [C BDT] | rail 36.3 [E] | +10.4 m above rail [E], crossing 87° | 42.45608, 3.15902 | 161° | C BDT | P4 | kit |
| N250 | 103.70 | 507.070 | - | rail bridge: Ravin | 4 m [C SNCF 2018] | rail 36.4 [E] | line on bridge | 42.45194, 3.15920 | 169° | C SNCF 2018 list | P5 | kit |
| N251 | 103.86 | 507.227 | - | rail bridge: Ravin de Terimbou | 4 m [C SNCF 2018] | rail 34.3 [E] | line on bridge | 42.45066, 3.15998 | 144° | C SNCF 2018 list | P5 | kit |
| N252 | 104.07 | 507.440 | - | rail bridge: Ravin d'en Azal | 4 m [C SNCF 2018] | rail 31.3 [E] | line on bridge | 42.44946, 3.16198 | 111° | C SNCF 2018 list | P5 | kit |
| N253 | 104.71 | 508.08 | - | **Tunnel Canadeils** | 70 m, KM 104.71-104.78 [C BDT] | rail 21.8 [E] | two portals | 42.44625, 3.16781 | 168° | C SNCF 2018, BDT, OSM | P3 | kit |
| N254 | 104.80 | 508.17 | R | YARD/SIDINGS: **Cerbère yard**, very wide, standard and Iberian gauge | KM 104.8-106.0, up to 120 m away, 40 tracks or so in OSM [C OSM] | rail 21.8 [E] | beside the line | 42.44544, 3.16782 | 185° | C OSM | P2 | track |
| N255 | 104.86 | 508.230 | - | rail bridge: Ravin | 6 m [C SNCF 2018] | rail 21.8 [E] | line on bridge | 42.44491, 3.16774 | 190° | C SNCF 2018 list | P5 | kit |
| N256 | 104.90 | 508.27 | - | road bridge over the line (D914) | 2 decks, 5.5+4 m carriageway [C BDT] | rail 21.8 [E] | +12.9 m above rail [E], crossing 65° | 42.44459, 3.16764 | 195° | C BDT | P4 | kit |
| N257 | 104.94 | 508.31 | L | LANDMARK: **Hôtel Belvédère du Rayon Vert**, Cerbère | 4 levels, reinforced concrete [C tourism listing] | ground [?] | 1928-1932, Léon Baille, ship-shaped, between the line and the D914; position [E]; 20 m from track | 42.44410, 3.16770 | 206° | C web search; position Structurae | P1 | unique |
| N258 | 104.99 | 508.36 | L | LANDMARK: Cap Cerbère solar lighthouse | [?] | ground [?] | lighthouse; 910 m from track | 42.43952, 3.17668 | 212° | C OSM | P5 | generic, far |
| N259 | 105.04 | 508.41 | - | JUNCTION: 3 crossover ways | [?] (OSM geometry only) | rail 21.5 [E] | at the line | 42.44346, 3.16681 | 221° | C OSM service=crossover | P4 | track |
| N260 | 105.09 | 508.46 | - | footpath bridge over the line | 1 deck [C BDT] | rail 20.8 [E] | +6.9 m above rail [E], crossing 87° | 42.44311, 3.16634 | 225° | C BDT | P4 | kit |
| N261 | 105.15 | 508.52 | - | **footbridge**, Cerbère | [?] | rail 20.8 [E] | crosses the line | 42.44279, 3.16588 | 229° | C SNCF footbridge list | P2 | unique |
| N262 | 105.18 | 508.546 | - | Level crossing PN 430 | classe 12 [C SNCF] | rail 20.5 [E] | at grade; road: VC; barriers [?] | 42.44262, 3.16560 | 233° | C SNCF | P3 | kit |
| N263 | 105.25 | 508.623 | - | rail bridge: Passage pour piétons accès centre ville | 5 m [C SNCF 2018] | rail 19.6 [E] | line on bridge | 42.44222, 3.16483 | 236° | C SNCF 2018 list | P5 | kit |
| N264 | 105.31 | 508.68 | L | LANDMARK: Cerbère church | 15 m [C BDT] | ground [?] | church; 200 m from track | 42.44045, 3.16571 | 235° | C OSM, BDT | P4 | kit |
| N265 | 105.33 | 508.700 | - | rail bridge: Avenue Pierre Semard | 8 m [C SNCF 2018] | rail 19.6 [E] | line on bridge | 42.44182, 3.16406 | 234° | C SNCF 2018 list | P5 | kit |
| N266 | 105.38 | 508.75 | - | STATION: Cerbère station | see section 2 | rail 18.8 [E] | at line | 42.44155, 3.16357 | 230° | C OSM node, SNCF list | P1 | unique |
| N267 | 105.39 | 508.76 | - | subway, Cerbère station | [?] | rail 18.8 [E] | UNDER the line; stair heads on the platforms | 42.44148, 3.16346 | 230° | C SNCF underpass list | P3 | kit |
| N268 | 105.54 | 508.908 | - | rail bridge: Le Riberal / Chemin de Mas Mingou | 10 m [C SNCF 2018] | rail 18.5 [E] | line on bridge | 42.44053, 3.16223 | 218° | C SNCF 2018 list | P4 | kit |
| N269 | 105.74 | 509.11 | - | **Tunnel Balitres (crosses the frontier: 476 m in France, 588 m in Spain)** | 1064 m [C SNCF 2018], KM 105.74 to 106.81 [E]; frontier at KM 106.22 [C BDT] | rail 19.2 [E] | two portals | 42.43890, 3.16116 | 198° | C SNCF 2018, BDT, OSM | P1 | unique |
| N270 | 105.76 | 509.127 | - | rail bridge: Rue Jean Barrat | 7 m [C SNCF 2018] | rail 19.2 [E] | line on bridge | 42.43876, 3.16109 | 201° | C SNCF 2018 list | P5 | kit |
| N271 | 105.79 | 509.16 | R | Tunnel Tiroir Borgne (Spanish gauge dead end) | 171 m [C SNCF 2018] | [?] | portal beside Balitres | 42.43848, 3.16095 | 201° | C SNCF 2018 | P4 | kit |
| N272 | 106.47 | 509.84 | both | YARD/SIDINGS: **Portbou yard**, Iberian and standard gauge | KM 106.5 to the end [C OSM] | rail 16.3 [E] | beside the line | 42.43258, 3.15882 | 191° | C OSM | P2 | track |
| N273 | 106.48 | 509.85 | R | LANDMARK: Torre de Querroig | 670 m NGF [C OSM] | ground [?] | frontier watchtower on the ridge; 3160 m from track | 42.43815, 3.12086 | 191° | C OSM | P4 | unique, far |
| N274 | 107.35 | 510.72 | - | STATION: Portbou international station, iron and glass canopy | OSM height 30 m | [?] | at line; end of the run | 42.42469, 3.15781 | 165° | C OSM way 120131864 | P1 | unique |

## 4. Reference photos

Found by web search only; **none was opened**. Licences and dates are those given by the search summaries.

| Photo | Shows | Date | Licence |
|---|---|---|---|
| [Gare de Collioure, category](https://commons.wikimedia.org/wiki/Category:Gare_de_Collioure) | 22 files: platforms both ways; three by Cramos | 2008, 13 Aug. 2017 | CC BY-SA 4.0 (Cramos); one public domain |
| [Gare de Port la Nouvelle](https://commons.wikimedia.org/wiki/File:Gare_de_Port_la_Nouvelle.JPG) | Station façade | 2010 | CC BY-SA 3.0 |
| [Gare de Salses, category](https://commons.wikimedia.org/wiki/Category:Gare_de_Salses) | Station and two trains | 2008 and [?] | [?] |
| [Gare de Cerbère, category](https://commons.wikimedia.org/wiki/Category:Gare_de_Cerb%C3%A8re) | Yard, shunting, subcategories for the Balitres tunnel and a comparison with Portbou | 1989 to 2015 | [?] |
| [Gare de Rivesaltes](https://fr.wikipedia.org/wiki/Gare_de_Rivesaltes), [Leucate-La Franqui](https://fr.wikipedia.org/wiki/Gare_de_Leucate-La_Franqui) | Station building (article photo) | [?] | [?] |
| [Hôtel Belvédère du Rayon Vert](https://fr.wikipedia.org/wiki/H%C3%B4tel_Belv%C3%A9d%C3%A8re_du_Rayon_vert) | Hotel beside the line | [?] | [?] |
| [Estació de Portbou](https://es.wikipedia.org/wiki/Estaci%C3%B3n_de_Portbou) | Station and canopy | [?] | [?] |

**Not searched or not found**: every bridge, Perpignan, Elne, Argelès, Port-Vendres, Banyuls, the lagoon causeway, the tunnel portals.

## 5. Landscape

Sides and distances computed from the OSM coastline (sea) and the BD TOPO water polygons (lagoons), sampled every 1 or 2 km [C sources, E computed].

| KM | Left | Right | Priority |
|---|---|---|---|
| 0 - 9 | Narbonne, then vineyards and the Robine canal | Narbonne, A9, garrigue hills | P3 |
| 10 - 21 | Étang du Charlot and other small lagoons, 12 to 200 m | **Étang de Bages et de Sigean**, 7 to 20 m, islands and the Sainte-Lucie massif [E] | P1, water |
| 21 - 26 | Port-la-Nouvelle: harbour, tanks, silo; salt ponds | town, industry, wind turbines far | P2 |
| 27 - 31 | Étang de la Palme, 17 to 27 m | salt ponds and Étang de la Palme, 9 to 32 m | P1, water |
| 33 - 44 | **Étang de Salses-Leucate**, 11 to 300 m | Corbières foothills; lagoon close at KM 40 | P1, water + terrain |
| 45 - 60 | plain of Roussillon, vineyards, sea 9 to 14 km away | Corbières, Fort de Salses (KM 46) | P2 |
| 60 - 68 | Perpignan | Perpignan, the Canigou far [E] | P2 |
| 68 - 87 | orchards and plain, sea 1 to 9 km away | **Albères** range coming closer, Canigou [E] | P2, terrain |
| 88 - 107 | **Côte Vermeille**: coves and sea 100 to 800 m away, seen between tunnels | terraced vineyards, rock cuttings, Albères crest with Tour Madeloc | P1, terrain + water |

- The wind turbines (65 in OSM, 2.5 to 6.4 km away) are mostly on the right between KM 21 and 45.
- Hundreds of dry-stone huts (*capitelles*) stand 2 to 3 km to the left around KM 11 to 14 [C, OSM]: too far to model one by one.
- Plants: reeds and salt meadows on the causeway, tamarisks, vineyards, agaves and cork oaks on the coast [E, not surveyed].

## 6. Photos to take on site

From public places only, never from the tracks.

1. From the train, both windows: the lagoon causeway KM 10 to 20 and 28 to 44, and every arrival between Argelès and Portbou.
2. Station buildings straight on, platforms, canopies, footbridges, at all 13 stations.
3. Têt, Agly, Tech, Réart and Baillaury bridges from the banks.
4. Fort de Salses from the road, with the line behind.
5. Elne cathedral from the station; Fort Saint-Elme and the royal castle from Collioure station.
6. Cerbère: yard from the bridges above, Belvédère du Rayon Vert from the road and the village.
7. Portbou: canopy from inside and from the hill, both gauges, frontier tunnel mouth from the platform end.
8. Tunnel portals that can be seen from a road or path.

## 7. Rights

Not legal advice. French freedom of panorama is very limited: it does not cover commercial use of recent works.

| Object | Risk | Proposal |
|---|---|---|
| Perpignan station hub "El Centre del Món" (about 2010) | **High or unknown**: recent work, architect not found | Plain volumes at the right height; do not copy the façades |
| Belvédère du Rayon Vert, Léon Baille (1928-1932), listed historic monument | Low to check: Baille's date of death [?] | Model from photos once the date is checked |
| Portbou station and canopy (1929) | Low: historic. Designers' dates [?] | Model freely |
| Salses, Elne, Collioure, Saint-Elme, Madeloc, Narbonne and Perpignan monuments | Low: historic | Model freely |
| Station buildings of 1858 to 1905 | Low | Model after checking the date |
| Road bridges, footbridges, recent station works | Unknown | Plain kit pieces |
| Logos: SNCF, TER, liO, Renfe, Adif, shop signs | Trade marks | Never reproduce. Use generic name boards |

## 8. Gaps and conflicts in the data

- **Photos**: almost none checked, see section 4.
- **Station buildings, platform widths and heights**: not surveyed. No SNCF platform record for Salses.
- **Spain**: no rail levels, bridges or buildings beyond OSM after KM 106.22. The last KP and the voltage are estimates.
- **Frontier**: the SNCF data give line 677000 up to KP 510.536 (KM 107.17), while the Balitres tunnel split (476 m French) and BD TOPO put the frontier at KM 106.22.
- **Gradients**: SNCF values cover very little; BD TOPO heights in tunnels are doubtful. Check against the LiDAR HD, not read here.
- **Rail bridges and tunnels** are from 2018 files. Replacements since then are [?].
- **Signals**: 2018 positions.
- **Level crossings**: barrier type [?] for all.
- **Landmark heights** are missing where OSM and BD TOPO give none. The position of the Belvédère hotel is approximate.
- **LNMP** (new line Montpellier - Perpignan) may change this area after 2034 to 2040 [C, web search]; nothing of it is in this survey.

## 9. Sources

- SNCF open data, `ressources.data.sncf.com`: stations, platforms, level crossings, road bridges, footbridges, underpasses, public crossings, gradients, speed, electrification, block, KVB, GSM-R, two-way running, passengers. Licences to check per dataset.
- SNCF 2018 copies on `signal.eu.org/~pb/odbl-sncf/` (index: signal.eu.org/blog/republication-de-fichiers-opendata-sncf-disparus/): rail bridges, tunnels, curves, signals. ODbL.
- OpenStreetMap through Overpass mirrors and Nominatim, 29 December 2026. ODbL.
- IGN BD TOPO v3 through `data.geopf.fr` (tracks, roads, water, buildings, constructions). Licence Ouverte 2.0.
- Web search summaries: [Belvédère du Rayon Vert](https://en.wikipedia.org/wiki/Hotel_Belv%C3%A9d%C3%A8re_du_Rayon_Vert), [its position, Structurae](https://structurae.net/fr/ouvrages/hotel-belvedere-du-rayon-vert), [tourism listing](https://www.tourisme-pyreneesorientales.com/destination/hotel-belvedere-du-rayon-vert-cerbere-fr-5743167/), [Estació de Portbou](https://ca.wikipedia.org/wiki/Estaci%C3%B3_de_Portbou), [Portbou town council](https://portbou.cat/coneix/llocs-dinteres/estacio-internacional/), [Perpignan station](https://en.wikipedia.org/wiki/Perpignan_station), [LNMP](https://fr.wikipedia.org/wiki/Ligne_nouvelle_Montpellier_-_Perpignan).
