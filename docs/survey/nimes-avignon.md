# Survey: Nîmes - Tarascon - Avignon-Centre

Desk survey made on 28 December 2026 from open data and photo listings. Nobody went on site. It continues `baillargues-nimes.md` towards Avignon.
Collected by automated research agents and only spot-checked: **check each item against photos and the orthophoto before modelling**.

**Conventions**

- **[C]** confirmed, source given. **[E]** estimated, method given. **[?]** unknown.
- *Left / right*: seen by a driver running **towards Avignon**.
- *km*: from Nîmes station, 0 to 48.4. *KP*: SNCF kilometre point; it **decreases** towards Avignon on both lines and restarts at Tarascon.
- *Track heading*: heading of the track **towards Sète**, clockwise from north, as in the other surveys.
- *NGF*: height above sea level. "Route plane" uses the projection of `route.ron` (centre 43.46 N, 3.75 E).
- KP accurate to about 15 m on 810000; on 830000 near Avignon it can be 70 to 105 m off the SNCF platform KPs.

## Read this first

1. **The route is the one through Tarascon**, 48.4 km: line 810000 from Nîmes to Tarascon (27.15 km), then 830000 to Avignon-Centre (21.25 km). The line through Remoulins is not covered.
2. **Four big structures**: the Rhône rail bridge (490 m, km 26.7), the arch viaduct near Beaucaire (423 m, km 23.3), the Durance viaduct (500 m, km 44.8) and the 300 m tunnel at km 21.9.
3. **Only two stations in between serve passengers today besides Tarascon**: Nîmes-Pont-du-Gard (2019) and Beaucaire. The others are closed or abandoned.
4. **The LGV passes over the line** beside Nîmes-Pont-du-Gard (km 12.9) and **under it** in a covered trench before the Durance (km 45.2).
5. **The Avignon city walls** run along the left on the last kilometre.
6. **Gradients and signs of the slopes are almost absent from SNCF data.** The profile in section 1 is an estimate.

## Modelling priorities

| Priority | What | Count |
|---|---|---|
| **P1** | Identifies the line: big viaducts and water crossings, tunnel, high-speed crossings, walls | 7 |
| **P2** | Strong landmarks and what is seen from a platform | 11 |
| **P3** | Close to the track or on the skyline and noticed | 35 |
| **P4** | Ordinary bridges and buildings: shared kit | 50 |
| **P5** | Barely seen: generic piece | 39 |

142 objects in section 3; the station objects are in section 2. The ranking is a judgement from the survey.

## 1. The section

| Item | Value | Status |
|---|---|---|
| Lines | 810000 Tarascon - Nîmes-Centre, KP 0 to 27.150 (ligne de Tarascon à Sète-Ville). 830000 Tarascon - Avignon-Centre, KP 762.594 to 741.345 (ligne de Paris-Lyon à Marseille-Saint-Charles) | [C] SNCF line codes and KPs. [E] KP 762.594 |
| Length | Nîmes to Tarascon **27.150 km**; Tarascon to Avignon-Centre **21.249 km**; total **48.399 km** | [C] KP difference; [E] on 830000 |
| Stations, from Nîmes (km, KP) | Nîmes-Centre 0.000 (27.150); Nîmes (IE) 4.450 (22.700); Manduel-Redessan 10.336 (16.814); Manduel-Redessan-Marchandises 11.239 (15.911); Nîmes-Pont-du-Gard 12.859 (14.291); Jonquières-St-Vincent 15.845 (11.305); Beaucaire-Marchandises 24.226 (2.924); Beaucaire 26.311 (0.839); Tarascon 27.150 (0.000); Graveson-Maillane 36.059 (753.685); Barbentane-Rognonas 42.305 (747.439); Avignon-Centre 48.399 (741.345) | [C] SNCF station list; km [C] from KP, 830000 part [E] |
| Passenger / freight flags | Passenger: Nîmes-Centre, Manduel-Redessan, Nîmes-Pont-du-Gard, Beaucaire, Tarascon, Avignon-Centre. Freight: Nîmes-Centre, Beaucaire-Marchandises, Tarascon, Avignon-Centre, Barbentane-Rognonas (freight only). Neither flag: Nîmes (IE), Manduel-Redessan-Marchandises, Jonquières-St-Vincent, Graveson-Maillane | [C] SNCF flags (voyageurs, fret). What "neither" means in service: [?] |
| Closed or disused | Closed to passengers: Manduel-Redessan, Jonquières-Saint-Vincent (2011), Barbentane-Rognonas (1968); Graveson-Maillane is a former station. See section 2 | [C] Wikipedia, Commons; SNCF flags disagree for some |
| Electrification | 1500 V DC on both lines, the whole length | [C] SNCF lignes électrifiées |
| Signalling | Automatic colour-light block (block automatique lumineux) on both lines. KVB on both lines (SNCF list covers the whole line). GSM-R on both lines | [C] SNCF cantonnement, KVB, GSM-R lists |
| Two-way running | Double track on both lines (double voie) | [C] SNCF régime d'exploitation |
| Speed, max per part (posted) | 810000: km 0.00–0.30 **60**; 0.30–4.97 **120**; 4.97–26.86 **160**; 26.86–27.15 **90**. 830000: km 27.01–35.49 **200**; 35.49–47.89 **160**; 47.89–48.40 **90** | [C] OSM maxspeed (mostly tagged on the rail ways). See the speed note below |
| Speed, SNCF nominal | 810000 **160** on the whole line KP 0–106. 830000: **200** for KP 757.8–762.6 (km 27.15–31.93); **160** for KP 737.9–757.8 (km 31.93–48.4) | [C] SNCF vitesse maximale nominale. Conflicts with OSM at km 31.9 to 35.5 (see note) |
| Tunnels | **One**: 810000 km 21.925 (KP 5.225), 300 m, SNCF 2018 list. OSM tunnel tag agrees at km 21.63–21.93. None on 830000 | [C] SNCF 2018 tunnels list; [C] OSM |
| Level crossings (SNCF list) | 810000: **PN 8** km 7.590 (KP 19.560, Marguerittes); **PN 4** km 10.354 (KP 16.796, Manduel, "diffr" OUI); **PN 1** km 15.960 (KP 11.190, Manduel). 830000: **none** in the SNCF list between Tarascon and Avignon | [C] SNCF passages à niveau. OSM shows more crossing nodes (yards), see section 3 |
| Public crossings of tracks | Nîmes (IE) km 4.672 (KP 22.478); Avignon-Centre km 48.136 (KP 741.608) | [C] SNCF traversées par le public |
| Long structures | Rhône crossing at Tarascon, 490 m, km 26.673 (KP 0.477). Durance crossing, 500 m, km 44.814 (KP 744.930). Rail viaduct (arches), 423 m, km 23.343 (KP 3.807) | [C] SNCF 2018 rail bridges list (length is the length of the obstacle) |

**Speed note.** The posted limits from OSM and the SNCF nominal limits disagree on the 830000 side at km 31.9 to 35.5 (OSM 200 km/h, SNCF 160 km/h from KP 757.8). Neither is checked against timetables. Use the OSM values for the posted speed on the ground until the disagreement is settled.

### Gradients

#### SNCF values

[C] SNCF caractéristique des voies et déclivité. The file gives **magnitudes only** (no sign), so the direction of each grade is [?] here. Coverage is poor: the file has only a few records in this section, and none on 830000 between Tarascon and Avignon (V1 and V2 both absent in KP 741–763).

| km (from Nîmes) | KP | Track | Type | ‰ (SNCF) | Status |
|---|---|---|---|---|---|
| 0.164 – 0.208 | 26.942 – 26.986 | 1F | PENTE | 3.0 | [C] |
| 0.164 – 0.256 | 26.894 – 26.986 | E | PENTE | 3.0 | [C] |
| 2.578 – 2.706 | 24.444 – 24.572 | V1 | ALIGNEMENT | 0 (straight) | [C] |
| 2.706 – 3.006 | 24.144 – 24.444 | V1 | RAMPE | 5.0 | [C] |
| 3.397 – 3.585 | 23.565 – 23.753 | 8 | ALIGNEMENT | 0 (straight) | [C] |
| 3.612 – 3.670 | 23.480 – 23.538 | 3RC | ALIGNEMENT | 0 (straight) | [C] |
| 3.705 – 3.870 | 23.280 – 23.445 | 5RC | RAMPE | 3.0 | [C] |
| 3.870 – 4.475 | 22.675 – 23.280 | 5RC | RAMPE | 0.5 | [C] |
| 4.475 – 4.572 | 22.578 – 22.675 | 5RC | RAMPE | 3.5 | [C] |
| 0.0 – 0.16, 0.26 – 2.58, 3.0 – 3.4, 4.57 – 27.15 | | V1, V2 | | | [?] no SNCF record in these stretches on the main tracks |
| 27.15 – 48.40 (830000 part) | | V1, V2 | | | [?] no SNCF record |

The sign is [?] for every value. The Baillargues–Nîmes survey covers only the line west of Nîmes station (KP above 27.15), so it gives nothing for km 0 to 27.15 here.

#### Gradients from the ground model

[E] IGN RGE ALTI ground on the line axis every 50 m, median over 500 m, bridges and tunnel skipped, mean slope per 1.5 km. `+` climbs **towards Avignon**. Cuttings and embankments distort it: expect errors of 2 ‰ or more. Use the SNCF values where they exist, and check against the LiDAR before building.

| km | Ground, NGF | ‰ | Note |
|---|---|---|---|
| 0.0 - 1.5 | 43.7 to 51.0 | +4.9 | structure inside, less reliable |
| 1.5 - 3.0 | 51.0 to 50.0 | -0.7 | |
| 3.0 - 4.5 | 50.0 to 47.5 | -1.7 | |
| 4.5 - 6.0 | 47.5 to 44.1 | -2.2 | |
| 6.0 - 7.5 | 44.1 to 46.0 | +1.3 | |
| 7.5 - 9.0 | 46.0 to 51.5 | +3.7 | |
| 9.0 - 10.5 | 51.5 to 55.5 | +2.7 | |
| 10.5 - 12.0 | 55.5 to 60.0 | +3.0 | |
| 12.0 - 13.5 | 60.0 to 60.2 | +0.1 | |
| 13.5 - 15.0 | 60.2 to 60.3 | +0.1 | |
| 15.0 - 16.5 | 60.3 to 60.0 | -0.2 | |
| 16.5 - 18.0 | 60.0 to 55.2 | -3.2 | |
| 18.0 - 19.5 | 55.2 to 44.6 | -7.0 | |
| 19.5 - 21.0 | 44.6 to 33.0 | -7.7 | structure inside, less reliable |
| 21.0 - 22.5 | 33.0 to 22.1 | -7.3 | structure inside, less reliable |
| 22.5 - 24.0 | 22.1 to 12.8 | -6.2 | structure inside, less reliable |
| 24.0 - 25.5 | 12.8 to 13.1 | +0.3 | |
| 25.5 - 27.0 | 13.1 to 14.5 | +0.9 | structure inside, less reliable |
| 27.0 - 28.5 | 14.5 to 11.7 | -1.9 | structure inside, less reliable |
| 28.5 - 30.0 | 11.7 to 11.8 | +0.1 | |
| 30.0 - 31.5 | 11.8 to 13.2 | +1.0 | |
| 31.5 - 33.0 | 13.2 to 15.1 | +1.2 | |
| 33.0 - 34.5 | 15.1 to 17.8 | +1.8 | |
| 34.5 - 36.0 | 17.8 to 19.5 | +1.2 | |
| 36.0 - 37.5 | 19.5 to 19.6 | +0.1 | |
| 37.5 - 39.0 | 19.6 to 19.8 | +0.1 | |
| 39.0 - 40.5 | 19.8 to 20.2 | +0.2 | |
| 40.5 - 42.0 | 20.2 to 20.9 | +0.5 | |
| 42.0 - 43.5 | 20.9 to 23.2 | +1.6 | |
| 43.5 - 45.0 | 23.2 to 25.8 | +1.7 | structure inside, less reliable |
| 45.0 - 46.5 | 25.8 to 22.1 | -2.5 | structure inside, less reliable |
| 46.5 - 48.0 | 22.1 to 22.8 | +0.4 | |
| 48.0 - 48.4 | 22.8 to 22.9 | +0.4 | |

### Curves

[C] SNCF courbe des voies, copy of 2018 (file of 122.7 MB, filtered to codes 810000 and 830000: 9,191 records). Circular radii in metres from the `rayon` field. Transition curves are not in the file [?]. Table is track **V1**, sampled every 5 m, neighbouring arcs closer than 0.1 km merged. Directions are seen **towards Avignon**.

| km (from Nîmes) | Arcs, in order: direction and radius |
|---|---|
| 0.00 - 0.54 | straight |
| 0.55 - 2.20 | left 1020 m · left 943 m · right 980 m · right 1282 m · right 609 m · right 943 m · right 1000 m · right 704 m · right 10000 m · right 6250 m · right 5556 m · right 6250 m |
| 2.23 - 2.99 | right 5000 m · right 10000 m · right 1852 m · right 3333 m · right 3125 m (?) |
| 3.08 - 3.54 | right 1515 m · right 1111 m · right 1163 m |
| 3.54 - 3.81 | straight |
| 3.81 - 3.99 | right 3846 m |
| 4.08 - 4.38 | right 980 m |
| 4.43 - 4.71 | left 1429 m · left 1064 m (?) |
| 4.75 - 5.03 | right 1136 m · right 3333 m |
| 5.04 - 11.81 | straight |
| 11.81 - 13.84 | right 3571 m |
| 13.85 - 16.55 | straight |
| 16.56 - 18.45 | left 926 m |
| 18.45 - 18.64 | straight |
| 18.64 - 19.36 | right 909 m |
| 19.37 - 19.55 | straight |
| 19.56 - 20.02 | right 1852 m |
| 20.02 - 20.13 | straight |
| 20.14 - 21.36 | left 1852 m |
| 21.37 - 21.84 | straight |
| 21.84 - 23.82 | right 1786 m · right 2083 m · right 1471 m · right 2174 m · right 1852 m |
| 23.91 - 24.55 | right 16667 m · right 1667 m · right 1351 m · right 1389 m |
| 24.55 - 24.75 | straight |
| 24.75 - 25.59 | left 1923 m · left 2083 m · left 1851 m |
| 25.64 - 27.20 | right 7143 m |
| 27.20 - 27.72 | straight |
| 27.73 - 27.93 | right 5556 m |
| 27.93 - 28.04 | straight |
| 28.05 - 28.20 | left 3571 m (?) |
| 28.22 - 30.17 | right 1613 m |
| 30.18 - 31.93 | straight |
| 31.94 - 32.47 | left 943 m |
| 32.48 - 32.64 | straight |
| 32.65 - 33.09 | right 1000 m |
| 33.10 - 35.62 | straight |
| 35.63 - 36.74 | left 1389 m |
| 36.74 - 37.70 | straight |
| 37.70 - 38.30 | right 1786 m |
| 38.31 - 38.95 | straight |
| 38.95 - 39.99 | left 1515 m |
| 40.09 - 40.77 | right 1923 m |
| 40.77 - 45.42 | straight |
| 45.42 - 45.88 | left 926 m |
| 45.88 - 46.97 | straight |
| 46.98 - 48.26 | right 467 m · left 1136 m (?) |
| 48.27 - 48.40 | straight |

Notes:

- The SNCF side for a curve is given in the direction of increasing KP. Both lines run towards Avignon with decreasing KP, so the side is flipped. Check: the SNCF side agrees with the track geometry (chord turn, from the SNCF line shape) for 125 of 151 records. The 26 others are marked **(?)** in the table: most are short arcs at the two ends (km 0 to 0.3 and 27.0 to 28.0) and on the Avignon approach (km 46 to 48.4), plus a few at km 0.9 to 1.5 and 22.4 to 24.6. The SNCF value is kept.
- V2 differs from V1 in 22 spans, the main ones at km 19.56–20.02, 24.73–28.21 (Tarascon approach), 44.98–46.46 and 46.72–48.49 (Avignon approach). Otherwise V2 has the same arcs and radii [C].
- The line is straight from km 5.04 to 11.81 and from 13.85 to 16.55 (V1) [C].

### Switches and other tracks

**a) Named switches (SNCF classification, KP of the switch) [C]**

| km (from Nîmes) | KP | Name |
|---|---|---|
| 0.222 – 0.301 | 26.849 – 26.928 | J0268 |
| 0.623 – 0.702 | 26.448 – 26.527 | J0264 |
| 1.480 – 1.536 | 25.614 – 25.670 | J0256 |
| 2.078 – 2.159 | 24.991 – 25.072 | J0249 |
| 2.370 – 2.446 | 24.704 – 24.780 | J0247 |
| 2.452 – 2.512 | 24.638 – 24.698 | J0246 |
| 3.585 – 3.612 | 23.538 – 23.565 | J0235 |
| 4.666 – 4.751 | 22.399 – 22.484 | J0223 |
| 4.854 – 4.936 | 22.214 – 22.296 | J0222 |
| 4.936 – 5.011 | 22.139 – 22.214 | J0221 |
| 5.166 – 5.248 | 21.902 – 21.984 | J0219 |
| 11.054 – 11.243 | 15.907 – 16.096 | J0159 |
| 11.306 – 11.496 | 15.654 – 15.844 | J0156 |
| 13.457 – 13.649 | 13.501 – 13.693 | J0135 |
| 24.163 – 24.225 | 2.925 – 2.987 | J0029 |
| 45.223 – 45.281 | 744.463 – 744.521 | J7444 |
| 47.959 – 47.989 | 741.755 – 741.785 | J7416A |
| 48.091 – 48.118 | 741.626 – 741.653 | J7416B |

Named station tracks from the same file: 810000 1F, E, C (Nîmes throat, km −0.33 to 0.30), A (2.20–3.31), 2BIS (2.41–3.22), 8 (3.40–3.59), 3RC (3.61–4.75), 5RC (3.71–4.57), V1S and V2S (Tarascon, 26.89–27.15). 830000 1BIS, 2TER, A, B, C, CCIRC, 2BIS (Avignon, 45.2–48.8).

**b) Yards, branches and junctions (OSM names and km, 60 m corridor) [C]**

| km (from Nîmes) | Place | OSM | Speed (OSM) |
|---|---|---|---|
| 0.00 – 0.30 | Nîmes throat, several tracks | 60 km/h ways, 119 switch nodes in km 0–5 | 60 |
| 1.08 – 1.57 | Raccordement de Courbessac (810315) | OSM name only | 80 |
| 2.15 – 2.36 | Branch Ligne de Saint-Germain-des-Fossés à Nîmes-Courbessac (790000) | joins at Courbessac | 120 |
| 2.40 – 4.75 | Nîmes-Courbessac yard | yard ways | – |
| 4.98 – 5.23 | Ligne de la rive droite du Rhône (800000) and Ligne de Givors-Canal à Grézan (800000) | close to the line, junction [?] | 140 |
| 10.10 – 11.88 | Raccordement de Saint-Gervasy (800390) | OSM name only, runs alongside the line | 120 |
| 11.42 – 12.46 | Ligne des Angles à Lattes (LGV, 834311 and 834310) | high-speed link | 160 |
| 12.83 – 12.87 | Contournement de Nîmes et Montpellier (LGV, 834000), two bridges | high-speed bypass | 220 |
| 13.09 – 13.37 | Raccordement de Jonquières (810310) | | 100 |
| 24.85 – 25.13 | Embranchement Tembec, siding | | – |
| 25.91 – 27.12 | Raccordement sud de Tarascon (830356) | Tarascon throat | 70 |
| 27.10 – 28.43 | Raccordement nord de Tarascon (830351) | Tarascon throat, 830000 side | 90 |
| 45.34 – 46.04 | Virgule d'Avignon (830359) | OSM name only | 60 |
| 45.15 – 47.97 | Avignon yard, Triage de Courtine (45.87–47.15) and Champfleury (47.20–48.00) | yard ways | – |
| 47.25 – 48.75 | Raccordement de Villeneuve-lès-Avignon (824306) and Ligne de Villeneuve-lès-Avignon à Avignon (824000, 47.78–47.89) | | 60 |
| 23.8 – 37.5 | Ten disused track ways | disused | – |

- The high-speed links run alongside the Nîmes–Tarascon line between **km 10.1 and 12.9** (they diverge there in the OSM geometry), around Manduel and Nîmes-Pont-du-Gard. The exact switch positions are [?]: OSM geometry only, the high-speed bypass is 220 km/h. The SNCF 2018 bridge list has an LGV bridge at km 12.358 (KP 14.792, "V1 RN RAC LGV n° 834311", 20 m) [C].
- OSM "switch" nodes in the corridor, by km band (line, from km): 810000 0–5: 119; 5–10: 17; 10–15: 14; 20–25: 4; 25–30 (Tarascon): 13. 830000 25–30: 7; 30–35: 4; 45–50 (Avignon): 76. Total 255, not checked against the SNCF track diagram [E].
- OSM tags a tunnel at km 12.32–12.38 (on the LGV bridge junction). The SNCF 2018 list has no tunnel there, so this is [?].

### Signals

[C] SNCF signalisation permanente, 2018 copy (74.6 MB, filtered to codes 810000 and 830000 and to the section KP). Signals changed since then (works, new signals) are not known [?]. The list is too long to print (489 records), so only counts are given.

| Line | Records | Tracks (most) | Facing (`sens` field) | Most frequent types (codes as in the file) |
|---|---|---|---|---|
| 810000 Tarascon - Nîmes | **273** | V2 103, V1 91, RCIRC 13, 4CIRC 11 | Décroissant 147, Croissant 126 | CARRE 39, CV 31, TIV D FIXE 29, Z 24, ARRET VOY 23, CHEVRON 23, S 12, G 11 |
| 830000 Tarascon - Avignon-Centre | **216** | V2 63, V1 62, CCIRC 29, A 16 | Décroissant 105, Croissant 111 | CARRE 39, CHEVRON 26, ARRET VOY 26, S 24, Z 17, TIV D FIXE 16, G 14, CV 12 |

- Both lines: CARRE (carré) signals are the most common type in the file, 39 each.
- The `sens` field is the KP direction of the signal as given by SNCF. Décroissant is decreasing KP, the direction towards Avignon on both lines [E].
- About twenty other codes per line, 1 to 12 records each, are in the file and not reproduced here [C].

## 2. Stations

| Station | KP (SNCF) | km (computed) | State | Building | Shelters | Link between platforms |
|---|---|---|---|---|---|---|
| Manduel-Redessan | 16.814 (810000) | 10.34 | closed to passengers [C Wikipedia]; SNCF list still flags passengers "O" [conflict] | [?] | [?] | none found; level crossing PN 4 at KP 16.796 |
| Nîmes-Pont-du-Gard | 14.291 on 810000 (station on the bypass, PK 27.166 of the Nîmes-Montpellier bypass) | 12.86 | open since 15 Dec 2019 [C Wikipedia] | new passenger building, open every day, shop [C] | glazed waiting boxes on the platforms [C photos 2023] | steel footbridge over the platforms, glazed stair blocks [C photos]; lifts [?] |
| Jonquières-Saint-Vincent (ex Bellegarde) | 11.305 | 15.85 | closed to passengers end 2011; unmanned stop before [C Wikipedia] | 1870 building; not confirmed today [?] | none in OSM ("shelter: no") | none found; level crossing PN 1 at KP 11.189 |
| Beaucaire | 0.839 | 26.31 | open unmanned halt (PANG), TER Occitanie [C Wikipedia] | town-side building demolished, only its stone basement left; other building disused [C Wikipedia] | concrete shelter on the basement, 2013 photo [C] | none found [?] |
| Tarascon | 0.000 (810000); junction 762.872 on 830000 (Wikipedia; computed 762.594) | 27.15 | open; TER Occitanie and TER PACA; junction of the Sète line with the Paris-Marseille line [C Wikipedia] | passenger building with a curved bay, 2 storeys [C photos]; bus station opposite [C] | platform shelters [C photo 2013; OSM] | stairs only, no lift or ramp [C Wikipedia]; no footbridge or subway in the SNCF lists [C] |
| Graveson-Maillane | 753.685 (830000) | 36.06 | former station, abandoned building [C Commons 2018]; SNCF flags "N" for passengers and freight | former two-storey building, abandoned, beside the track [C photo 2018] | [?] | none found; no platform in OSM |
| Barbentane-Rognonas | 747.439 (830000) | 42.31 | closed to passengers 1968, to freight 1991 [C Wikipedia]; SNCF flags freight "O" [conflict] | former PLM building, abandoned [C Commons 2018] | [?] | none found; no platform in OSM |
| Avignon-Centre | 741.345 (830000) | 48.40 | open, major station: TER and TGV inOui [C Wikipedia] | passenger building of 1860 by the PLM, architect Louis-Jules Bouchot [C Wikipedia] | canopies on the platforms (OSM "shelter: yes") [C OSM] | public crossing of the tracks at KP 741.608 [C SNCF]; type [?] |

Other items in the section, not passenger stations:

| Item | KP (SNCF) | km (computed) | State | Note |
|---|---|---|---|---|
| Grezan | [?] | [?] | closed [C Wikipedia] | between Manduel-Redessan and Nîmes; not in the SNCF station list, not in OSM; position [?] |
| Manduel-Redessan-Marchandises | 15.911 | 11.24 | freight yard, flags N/N [C SNCF] | no passenger service |
| Beaucaire-Marchandises | 2.924 | 24.23 | freight only (flag "O") [C SNCF, Wikipedia] | near the former Beaucaire embarcadère [C Wikipedia] |
| Nîmes (IE) | 22.700 | 4.45 | electrical installation, not a station [C SNCF] | not modelled |
| Avignon TGV | not on 830000 | - | LGV station, about 6 km south of Avignon-Centre [C Wikipedia] | not in this section [?] |

KP and km: the SNCF KP of each station is [C]. The computed km is [E]: it is computed from the station point. The computed value differs from SNCF platform KPs by about 10 to 50 m on 810000 (Tarascon 48 m) and by 70 to 105 m on 830000 near Avignon-Centre. Both values are given where they matter.

### 2.1 Manduel-Redessan, KP 16.814 (closed)

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | two platforms left in place, two tracks [C OSM] | [C] OSM |
| Platform length | 2 x 124 m, OSM ways 314100780 and 314100781, at KP about 16.8 | [C] OSM; not in the SNCF platform list |
| Platform width, height | [?] | |
| Link | none found [?] | |

- Closed [C Wikipedia, Nîmes-Pont-du-Gard article]. Opening and closing dates [?]. The SNCF station list still flags passengers "O" [conflict].
- Buildings: BD TOPO shows only small houses on the right, within 60 m of the axis; no station building identified [?].
- Level crossing PN 4 (CD 403) at KP 16.796, barrier type [?], diffr "OUI" [C SNCF].
- Surroundings: a college with a Tango bus stop beside the site [C OSM]; not checked on photos [?]. Photos: none on Commons (category empty).

### 2.2 Nîmes-Pont-du-Gard, KP 14.291 (open since 2019)

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 4 tracks on the bypass; a lower TER platform and an upper TGV platform [C Wikipedia, photo captions 2023]. The two central through tracks have no platform [C photo 2025] | [C] |
| Platform length | SNCF: 232 m, quais 1 and 2, KP 14.176 to 14.408 [C SNCF]. OSM: lower platforms 455 to 462 m (ways 739646602, 739646603, 759144029, 759144030); bridge-level platforms 237 to 244 m (layer 3) [C OSM] | conflict: use OSM for the layout, SNCF for the record |
| Platform height | [?] | |
| Link | steel footbridge over the platforms, glazed stair blocks, TER and TGV platforms reached from it [C photos 2023] | [C] photos; lifts [?] |

- The station was built on the Nîmes-Montpellier bypass (commissioned 2017) at the crossing with the classic line, which passes below at its KP 14.291 [C Wikipedia]. Design by AREP; opened 15 December 2019 [C Wikipedia].
- Conflict: the SNCF platform records lie 0.2 to 3.5 m from the 810000 axis (KP 14.18 to 14.41). The station is on the bypass. The geometry of the record needs a check on the orthophoto [?].
- Building: passenger building open every day with a Relay shop; ticket machines, no counter [C Wikipedia]. Footprint, height and position not identified in BD TOPO [?].
- Shelters: glazed waiting boxes on the platforms, one on the TER platform with a stair block beside it [C photo 2023].
- Surroundings: photovoltaic car park roof, bike park, Tango line 33 express bus to Nîmes; former Mas Larrier farm building nearby, being converted [C Wikipedia]. Grassy slope and fence beyond the tracks [C photo 2023].

### 2.3 Jonquières-Saint-Vincent, KP 11.305 (closed to passengers, ex Bellegarde)

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 side platforms [C SNCF, OSM] | [C] |
| Platform length | V1 121 m (KP 11.234 to 11.355); V2 120 m (11.234 to 11.354) [C SNCF]. OSM 125 and 123 m | [C] |
| Platform width, height | [?] | |
| Link | none found [?] | |

- Named Bellegarde at opening in 1839; renamed Jonquières-Saint-Vincent in 1904. A new passenger building was built in 1870 [C Wikipedia]. Closed to passengers at the end of 2011 [C Wikipedia].
- Building candidate: BD TOPO BATIMENT0000000314848663, 8.2 m high, 2 floors, 87 m2, offset 6.8 m right, ground 59 NGF, roof 68.9 NGF [E]. Identity as the 1870 building [?].
- Shelters: OSM says "shelter: no" on both platforms [C OSM]. Photos from 2013 show platforms and lamps [C photo].
- Level crossing PN 1 (CD 163) at KP 11.190, about 115 m from the station [C SNCF].
- Surroundings: not checked on photos [?]; the 2013 Commons picture shows platforms and lamps only.

### 2.4 Beaucaire, KP 0.839

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 tracks, 2 platforms, halt [C Wikipedia] | [C] |
| Platform length | V1 149 m (KP 0.770 to 0.919); V2 154 m (0.770 to 0.924) [C SNCF]. OSM 154 and 148 m | [C] |
| Platform height | [?] | |
| Link | none found [?] | |

- Halt, unmanned, free entry; TER Occitanie between Avignon-Centre and Perpignan [C Wikipedia]. A Beaucaire-Marchandises freight station is at KP 2.924 [C SNCF].
- Building: the town-side building was demolished and only its stone basement remains, with a small concrete shelter on top. The other building is disused [C Wikipedia]. BD TOPO shows two candidates close to the track: BATIMENT0000000314584676 (219 m2, 10.4 m high, offset 11.4 m right) and BATIMENT0000000314584683 (222 m2, 7.4 m high, offset 17.6 m left) [E]. Which one is which is [?].
- Shelter: concrete shelter on the basement, platform towards Montpellier [C photo 2013].
- Surroundings: a car park [C Wikipedia]; the station stands on a high embankment with stone basement walls [C Wikipedia].

### 2.5 Tarascon, KP 0.000 (junction)

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | 2 main platforms plus a platform on the south branch; several tracks at the station [C Wikipedia, OSM] | [C] |
| Platform length | SNCF (810000): A/B (V1) 453 m (KP 0.000 to 0.453); V2 459 m (0.000 to 0.459). Short records of 120 and 129 m for the same platforms [C SNCF, conflict]. OSM: 638 to 710 m for platforms 1 to 4 (level 2) [C OSM, conflict] | conflict; use the longest SNCF record for the building length check |
| Platform height | [?] | |
| Link | stairs only, no lift, no ramp [C Wikipedia]. No footbridge or subway in the SNCF lists [C] | [?] |

- Junction of the Tarascon - Sète line (PK 0) with the Paris-Marseille line via the north connection (PK 762.872 on 830000, Wikipedia; computed 762.594 at the station point). The 278 m difference is not explained [conflict]. The computed km 27.15 is kept.
- Passenger building with a curved bay carrying the word "TARASCON", two storeys under a tiled roof, a platform shelter with glass panel [C photos 2015, 2021]. BD TOPO candidate BATIMENT0000000040354839: 625 m2, 13.5 m high, offset 17.4 m right, ground 15 NGF, roof 29.3 NGF [E]. Identity [?].
- Shelters: glass platform shelter on platform 1 towards Avignon [C photo 2013]; a second shelter in OSM (way 312069435) [C OSM].
- Surroundings: bus station opposite the building, with liO lines 150 and 151 and Zou lines 54 and 56 [C Wikipedia]; car park; an embankment with a high retaining wall on the town side [C Wikipedia]; the Rhône viaduct beyond [C Wikipedia].

### 2.6 Graveson-Maillane, KP 753.685 (former station)

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | Two tracks of the PLM line Avignon-Arles [C photo 2018]. No platform in OSM and none in the SNCF list [C] | [?] |
| Platform length | [?] | |
| Platform height | [?] | |
| Link | none found | [?] |

- Former station [C Commons caption, 2018]. Closed date [?]. The SNCF list flags "N" for passengers and freight [C].
- Building: former two-storey building with a pitched roof, now abandoned with graffiti, seen from the track [C photo 2018, checked]. BD TOPO candidate BATIMENT0000000258140226: 145 m2, 7.8 m high, offset 11.9 m right, ground 19.3 NGF, roof 28.0 NGF, 1 floor in BD TOPO versus 2 floors in the photo [conflict].
- Surroundings: village houses, a road bridge RD 81 at KP 754.230 [C SNCF].

### 2.7 Barbentane-Rognonas, KP 747.439 (closed)

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | two tracks, no platform found [C OSM, SNCF] | [?] |
| Platform length | [?] | |
| Link | none found | [?] |

- Closed to passengers 1968 and to freight 1991 [C Wikipedia]. SNCF list flags freight "O" [conflict].
- Former PLM passenger building, abandoned [C photos 2018]. BD TOPO candidate BATIMENT0000000259315985: 215 m2, 8.1 m high, 2 floors, offset 13.1 m left, ground 20 NGF, roof 31.7 NGF [E].
- The Barbentane-Orgon departmental line (RDT) starts here, with its own station building, now private [C Commons 2018]. Not in this line.
- Road bridge CD 34 at KP 747.310 [C SNCF].

### 2.8 Avignon-Centre, KP 741.345 (terminus of this section)

| Item | Value | Status |
|---|---|---|
| Tracks, platforms | several tracks, terminus stations, Quais 1 to 4 [C SNCF] | [C] |
| Platform length | Quai 1 500 m (KP 741.121 to 741.621), Quai 2 500 m (741.106 to 741.606), Quai 3 500 m (741.109 to 741.609), Quai 4 V1 500 m (741.109 to 741.609). Stubs 3D and 4E 170 m (741.393 to 741.563) [C SNCF]. OSM: 1345, 950 and 927 m (platform ways 200130505, 200130506, 219369249), 453 m (550874774) [C OSM, conflict] | conflict; the SNCF list is used |
| Platform height | [?] | |
| Link | public crossing at KP 741.608 [C SNCF, traversées dataset]. Type (subway or footbridge) [?] | [?] |

- Passenger building by Louis-Jules Bouchot, built 1860 for the PLM [C Wikipedia]. Front: "GARE D'AVIGNON CENTRE" lettering on the balustrade, pediment with clock, SNCF logo, glazed ground-floor bays, forecourt with trees [C photo 2008, checked]. Footprint and roof level not identified in BD TOPO [?]. BD TOPO candidates near the platform ends: BATIMENT0000000297733116 (3546 m2, 13.3 m high, offset 2.7 m right, ground 22.8 NGF, roof 38.7 NGF) and BATIMENT0000000297736290 (5335 m2, 18 m high, offset 43.7 m left, km 48.73) [E]. Neither is confirmed.
- Shelters and canopies on the platforms [C OSM, photos 2015].
- Surroundings: outside the historic walls, close to the centre [C Wikipedia]; a tram line and a bus station appear in Commons file titles [C].
- Conflict: the computed km differs from SNCF KPs by about 70 to 105 m on 830000 at Avignon (computed KP 741.02 to 741.32 for SNCF 741.11 to 741.39). The computed km is kept; it should be re-anchored on the SNCF platform ends before modelling.

### 2.9 Other: freight stations and Grezan

- Beaucaire-Marchandises (KP 2.924) and Manduel-Redessan-Marchandises (KP 15.911): freight only, no platform in the SNCF list [C SNCF]. Not modelled unless freight is wanted.
- Grezan: closed halt between Manduel-Redessan and Nîmes [C Wikipedia]. Not in the SNCF station list, not in OSM. Position and dates [?].

### Station objects

`near`: seen from a platform. `crossed`: the train passes under or over it. `line`: beside the line, simple. `axis`: at the station point or on the track axis. Position is the centre of the object (BD TOPO footprint where a candidate is given, station point otherwise). KP is the SNCF value for platform and crossing records, and the computed value at the object's position otherwise. "Track heading" is the computed heading of the line at that point, in the direction of increasing KP; it gives a direction only. "Route plane" is the computed route_plane (centre 43.46 N, 3.75 E).

| Id | KP | Side | Object | Size | Level (NGF) | Detail near/crossed/line/far | L93 | Route plane | Track heading | Status | Priority |
|---|---|---|---|---|---|---|---|---|---|---|---|
| S01 | 16.814 | axis | Manduel-Redessan, two closed platforms | 2 x 124 m | about 53 ground [E] | near | 819008, 6304151 | 58669, 40961 | 292.5° | C OSM; closed [C Wikipedia] | P3 |
| S02 | 16.796 | axis | Level crossing PN 4, Manduel | barriers | [?] | near (crossing) | 819025, 6304145 | 58686, 40954 | 292.5° | C SNCF | P2 |
| S03 | 14.291 | axis | Nîmes-Pont-du-Gard, platforms and steel footbridge | platforms 232 to 462 m; footbridge deck [?] | [?] | near | 821310, 6303133 | 60961, 39920 | 307.1° | C photos 2023, SNCF, OSM (conflict) | P1 |
| S04 | 11.318 | R 7 m | Jonquières, station building candidate | 87 m2, 8.2 m high, 2 floors | ground 59, roof 68.9 | near | 823346, 6300966 | 62975, 37733 | 319.4° | E BDT BATIMENT0000000314848663; identity [?] | P3 |
| S05 | 11.305 | axis | Jonquières, old platforms | 121 m and 120 m | about 59 ground [E] | near | 823360, 6300960 | 62989, 37727 | 319.4° | C SNCF, OSM | P3 |
| S06 | 11.189 | axis | Level crossing PN 1, Jonquières | barriers | [?] | near (crossing) | 823437, 6300874 | 63065, 37640 | 319.4° | C SNCF | P2 |
| S07 | 0.856 | R 11 m | Beaucaire, building candidate (track side) | 219 m2, 10.4 m high | ground 11.8, roof 23.8 | near | 832560, 6301723 | 72195, 38398 | 279.2° | E BDT BATIMENT0000000314584676; identity [?] | P3 |
| S08 | 0.839 | axis | Beaucaire, concrete shelter on the basement | about 4 x 3 m | [?] | near | 832578, 6301732 | 72214, 38407 | 279.0° | C Wikipedia, photo 2013; size [E] | P3 |
| S09 | 0.046 | R 17 m | Tarascon, passenger building candidate | 625 m2, 13.5 m high | ground 15, roof 29.3 | near | 833378, 6301623 | 73012, 38290 | 256.1° | E BDT BATIMENT0000000040354839; identity [?] | P1 |
| S10 | 0.000 to 0.459 | axis | Tarascon, platforms A/B and 2 | 453 m and 459 m | [?] | near | 833371, 6301644 | 73005, 38311 | 256.1° | C SNCF; short records conflict | P1 |
| S11 | 754.230 | axis | Road bridge RD 81, Graveson | road over the line | [?] | crossed | 840052, 6306414 | 79733, 43013 | 243.7° | C SNCF | P3 |
| S12 | 753.589 | R 12 m | Graveson-Maillane, former station building candidate | 145 m2, 7.8 m high | ground 19.3, roof 28.0 | near | 840626, 6306766 | 80311, 43359 | 228.6° | E BDT BATIMENT0000000258140226; photo 2018 | P3 |
| S13 | 747.310 | axis | Road bridge CD 34, Barbentane | road over the line | [?] | crossed | 843236, 6312467 | 82978, 49034 | 202.6° | C SNCF | P3 |
| S14 | 747.412 | L 13 m | Barbentane-Rognonas, former PLM building candidate | 215 m2, 8.1 m high, 2 floors | ground 20, roof 31.7 | near | 843188, 6312379 | 82929, 48946 | 202.6° | E BDT BATIMENT0000000259315985; photo 2018 | P3 |
| S15 | 741.345 | axis (front) | Avignon-Centre, station building front (1860) | front about 40 m [?] | [?] | near | 844827, 6317508 | 84620, 54059 | 269.1° | C Wikipedia, PD photo 2008 | P1 |
| S16 | 741.106 to 741.621 | axis | Avignon-Centre, platforms 1 to 4 | 500 m; stubs 170 m | [?] | near | 844850, 6317490 | 84642, 54041 | 269.1° | C SNCF; OSM conflict | P1 |
| S17 | 741.608 | axis | Avignon-Centre, public crossing of the tracks | [?] (subway or footbridge) | [?] | near | 844694, 6317503 | 84487, 54055 | 269.1° | C SNCF (type [?]); computed KP 741.48 | P1 |
| S18 | 741.25 | R 3 m | Avignon-Centre, large building candidate at the platform ends | 3546 m2, 13.3 m high | ground 22.8, roof 38.7 | near | 844917, 6317509 | 84710, 54059 | 269.1° | E BDT BATIMENT0000000297733116; identity [?] | P2 |

Not in the table, for later: freight stations (2.9) and Grezan, whose position is [?].

## 3. Objects, in order

Levels are the **ground** (IGN RGE ALTI), not the rail or the deck. Bridge types, decks and clearances are mostly unknown.

| Id | KP | Side | Object | Size | Level (NGF) | Detail | L93 | Route plane | Track heading | Status | Priority |
|---|---|---|---|---|---|---|---|---|---|---|---|
| A01 | 25.981 | both | **Rail bridges 10 m and 11 m (two tracks), over Route d'Avignon; pair with 25+999** | 10 and 11 m | ground 44, deck [?] | crossed | 810521, 6305646 | 50198.1, 42539.1 | 207.9° | C SNCF 2018, OSM | P4 |
| A02 | 25.899 | L | **Heritage locomotives and wagons** displayed beside the line on the left: 141R1298, CC6575, E4162, BB9411, CC7121, crane, wagons (OSM tourism=attraction) | [?] | ground 51 | near | 810474, 6305755 | 50152.2, 42649.1 | 207.9° | C OSM; names as in OSM | P2 |
| A03 | 25.842 | L | Water tower beside the Nîmes railway-heritage yard, left (OSM) | [?] height | ground 51 | near | 810521, 6305805 | 50199.3, 42698.4 | 214.6° | C OSM | P3 |
| A04 | 25.300 | both | Rail bridge over an obstacle [?] | 7 m | ground 52, deck [?] | line | 810980, 6306128 | 50661.5, 43016.5 | 249.8° | C SNCF 2018 | P5 |
| A05 | 24.766 | both | Rail bridge over Chemin des Justices Vieilles | 6 m | ground 51, deck [?] | near | 811483, 6306303 | 51166.7, 43187.2 | 257.2° | C SNCF 2018, OSM | P4 |
| A06 | 24.464 | both | Rail bridge over an unnamed road | 7 m | ground 51, deck [?] | near | 811776, 6306375 | 51460.4, 43256.1 | 257.2° | C SNCF 2018, OSM | P4 |
| A07 | 23.9 to 25.9 | mixed | Churches and temples, KP 23.8 to 25.9 (group): Notre-Dame-du-Suffrage 25.00 R, Saint-Vincent-de-Paul 25.34 L, Sainte-Claire 25.49 R, Sainte-Jeanne-d-Arc 25.64 R, Saint-Luc 25.94 L, Temple 25.95 R, Notre-Dame-du-Salut 23.86 L, mosque 23.91 L | towers [?] | ground 61 | far | 810628, 6306678 | 50315.8, 43570.4 | 242.1° | C OSM | P3 |
| A08 | 23.776 | both | **Pont de la Justice**: road bridge over the line (OSM), and rail bridge 4 m at the same place [?: which deck carries which] | road bridge 13 m; rail bridge 4 m | ground 49 | crossed | 812452, 6306462 | 52137.3, 43336.6 | 272.0° | C OSM; SNCF 2018; conflict noted | P4 |
| A09 | 23.479 | both | Rail bridge, small | 5 m | ground 48, deck [?] | line | 812750, 6306398 | 52434.5, 43268.8 | 279.9° | C SNCF 2018 | P5 |
| A10 | 23.338 | both | Rail bridge, small | 3 m | ground 48, deck [?] | line | 812888, 6306376 | 52572.5, 43245.9 | 279.9° | C SNCF 2018 | P5 |
| A11 | 22.771 | both | Airport of Nîmes-Courbessac: runways, taxiways and hangars beside the line on the left | runways 1.0 to 1.2 km off the line (L) | ground 53 | far | 813760, 6307117 | 53451.0, 43978.2 | 291.5° | C OSM | P3 |
| A12 | 22.700 | L | Electric installation 'Nîmes (IE)' beside the line (SNCF code IE; purpose [?]) | [?] | ground 48 | near | 813500, 6306222 | 53182.3, 43086.0 | 291.5° | C SNCF station list (IE); building [?] | P5 |
| A13 | 22.324 | both | Rail bridge, small, near the A9 | 3 m | ground 46, deck [?] | line | 813859, 6306126 | 53541.0, 42986.0 | 283.8° | C SNCF 2018; E OSM | P5 |
| A14 | 22.252 | both | **A9 motorway (La Languedocienne) over the line**, skew, two carriageway decks (OSM) | about 35 m [E] by OSM; deck width [?] | ground 45 | crossed | 813922, 6306074 | 53602.5, 42933.8 | 288.4° | C OSM; E | P2 |
| A15 | 22.235 | both | Road bridge, Chemin du Mas du Sorbier over the line | about 10 m [E] | ground 45 | crossed | 813937, 6306067 | 53617.9, 42926.2 | 288.4° | C OSM; E | P4 |
| A16 | 21.777 | R | Zone industrielle de Grézan: warehouses and sheds on the right | about 700 m off the line | ground 39 | far | 814126, 6305290 | 53798.7, 42147.6 | 292.1° | C OSM | P4 |
| A17 | 21.552 | both | Rail bridges, small: 21.552 (5 m), 21.273 (12 m), 21.015 (4 m) group | 4 to 12 m each | ground 41, deck [?] | line | 814584, 6305860 | 54262.3, 42713.7 | 292.4° | C SNCF 2018 | P5 |
| A18 | 20.814 | both | Road bridge over the line, unnamed secondary road | about 4 m clear [?] | ground 44 | crossed | 815273, 6305586 | 54948.9, 42432.6 | 292.4° | C OSM; E | P5 |
| A19 | 20.719 | both | **Le Vistre**: river under the line in a culvert (OSM 291 m), rail bridge 26 m over it | 26 m | ground 39, deck [?] | crossed | 815360, 6305558 | 55035.6, 42403.7 | 292.1° | C SNCF 2018, OSM | P3 |
| A20 | 20.411 | R | Water tower, Grézan side (OSM tower, BD TOPO 36.8 m) | 36.8 m high | ground 40 | far | 815256, 6304428 | 54920.7, 41274.5 | 292.1° | C BDT `RESERVOI` (h 36.8), OSM | P4 |
| A21 | 20.281 | both | Rail bridges, small: 20.750 (12 m), 20.281 (9 m), 19.943 (7 m) group | 7 to 12 m each | ground 41, deck [?] | line | 815769, 6305401 | 55442.9, 42242.3 | 292.1° | C SNCF 2018 | P5 |
| A22 | 19.560 | both | **Level crossing PN 8**, CD 135-0, Marguerittes | SNCF class 19; barriers [?] | ground 47 | near | 816442, 6305141 | 56112.9, 41975.9 | 292.5° | C SNCF (PN list), OSM | P3 |
| A23 | 17.639 | both | Road bridge over the line, unnamed primary road (OSM bridge, two spans) | about 20 m along the track [E] | ground 53 | crossed | 818238, 6304448 | 57901.9, 41265.3 | 291.7° | C OSM; E | P4 |
| A24 | 17.294 | both | Rail bridge 18 m over a residential road (Le Buffalon valley) | 18 m | ground 51, deck [?] | near | 818560, 6304326 | 58222.9, 41140.4 | 292.5° | C SNCF 2018, OSM | P4 |
| A25 | 17.268 | both | **Le Buffalon** stream under the line in a culvert (OSM culvert segments 86 to 109 m) | culvert | ground 54 | line | 818624, 6304417 | 58288.3, 41230.9 | 292.5° | C OSM; E | P5 |
| A26 | 16.814 | both | **Manduel-Redessan station**: platforms and shelters (building detail [?]) | [?] | ground 55 | near | 819008, 6304151 | 58668.9, 40961.0 | 292.5° | C SNCF station list; detail [?] | P3 |
| A27 | 16.796 | both | **Level crossing PN 4**, CD 403-0, Manduel-Redessan | SNCF class 17; barriers [?] | ground 55 | near | 819025, 6304145 | 58685.7, 40954.3 | 292.5° | C SNCF (PN list), OSM | P3 |
| A28 | 16.441 | both | Rail bridge, small | 6 m | ground 56, deck [?] | line | 819356, 6304018 | 59016.3, 40824.2 | 292.0° | C SNCF 2018 | P5 |
| A29 | 15.911 | both | Manduel-Redessan freight yard (Marchandises): sidings beside the line | [?] | ground 58 | near | 819852, 6303829 | 59509.9, 40630.1 | 292.0° | C SNCF station list; detail [?] | P4 |
| A30 | 15.586 | both | Road bridge over the line, Route de Bellegarde (OSM secondary) | about 10 m [E] | ground 59 | crossed | 820154, 6303708 | 59810.4, 40506.6 | 294.3° | C OSM; E | P4 |
| A31 | 15.343 | L | **Saint-Gervasy freight branch**: tunnel and bridges on OSM (diverging from the line between KP 15.3 and 17.4), not in the SNCF lists | tunnel 2 to 4 ways; bridges 17.25 and 17.38 | ground 53 | near | 820383, 6303626 | 60038.8, 40422.0 | 292.1° | E OSM only | P4 |
| A32 | 14.792 | both | Rail bridge 20 m; OSM tags the same place as tunnel (conflict) | 20 m | ground 60, deck [?] | crossed | 820884, 6303396 | 60537.7, 40187.2 | 298.6° | C SNCF 2018; conflict OSM | P4 |
| A33 | 14.659 | both | Road bridge over the line, service road (OSM) | about 4 m [E] | ground 60 | crossed | 821001, 6303332 | 60653.8, 40122.0 | 302.4° | E OSM | P5 |
| A34 | 14.369 | L | Solar canopy (ombrière) over the car park of Nîmes-Pont du Gard station (OSM 'power=plant') | about 180 m long [E] | ground 64 | far | 821350, 6303324 | 61002.3, 40110.7 | 306.2° | C OSM; height [?] | P3 |
| A35 | 14.344 | R | **Nîmes-Pont du Gard station** building and platforms (OSM train station; platform canopies [?]) | station building 27 m off the line | ground 61 | near | 821251, 6303141 | 60901.8, 39928.7 | 306.2° | C OSM; SNCF station list | P2 |
| A36 | 14.310 | both | **LGV Nîmes - Montpellier (Contournement) over the line**: the LGV is on a bridge (OSM bridge=yes) and passes over the line [E]; disused LGV stub (Ligne des Angles - Lattes) beside it | deck width [?] | ground 60 | crossed | 821294, 6303143 | 60945.2, 39930.2 | 307.1° | C OSM; E | P1 |
| A37 | 14.084 | L | Water tower, Nîmes-Pont du Gard side (OSM 46 m; BD TOPO reads 0 m: conflict) | 46 m high (OSM) | ground 63 | far | 821825, 6303438 | 61478.4, 40219.5 | 310.1° | C OSM (height 46); BDT conflict | P3 |
| A38 | 14.081 | both | Rail bridge 15 m over the Canal des Costières (OSM canal, culvert) | 15 m | ground 60, deck [?] | crossed | 821478, 6303008 | 61127.9, 39793.3 | 310.1° | C SNCF 2018, OSM | P3 |
| A39 | 13.228 | both | Rail bridge, small | 8 m | ground 57, deck [?] | line | 822086, 6302413 | 61729.4, 39192.8 | 319.9° | C SNCF 2018 | P5 |
| A40 | 12.468 | both | Rail bridge, small, with 11.866 group | 12 m and 8 m | ground 57, deck [?] | line | 822591, 6301841 | 62228.8, 38615.0 | 319.9° | C SNCF 2018 | P5 |
| A41 | 11.541 | R | Water tower, Jonquières-Saint-Vincent side | about 25 m high [?] | ground 59 | far | 823013, 6300972 | 62641.8, 37742.4 | 320.1° | C OSM (tower, no height) | P4 |
| A42 | 11.305 | both | **Jonquières-Saint-Vincent station**: platform and building (not in the OSM filter; detail [?]) | [?] | ground 60 | near | 823360, 6300960 | 62988.7, 37727.3 | 319.4° | C SNCF station list; detail [?] | P3 |
| A43 | 11.190 | both | **Level crossing PN 1**, CD 163-0, Manduel side | SNCF class 18; barriers [?] | ground 60 | near | 823437, 6300874 | 63064.8, 37640.3 | 319.4° | C SNCF (PN list), OSM | P3 |
| A44 | 9.985 | both | Road bridge over the line, unnamed residential road (OSM) | about 2 m clear [E] | ground 60 | crossed | 824315, 6300076 | 63935.1, 36833.5 | 291.6° | E OSM | P4 |
| A45 | 9.372 | both | Rail bridge, small | 8 m | ground 56, deck [?] | line | 824921, 6300057 | 64540.2, 36808.9 | 255.2° | C SNCF 2018 | P5 |
| A46 | 8.230 | both | Rail bridge 68 m over a field or ditch [?] | 68 m | ground 39, deck [?] | crossed | 825776, 6300785 | 65402.3, 37528.2 | 236.0° | C SNCF 2018; obstacle [?] | P4 |
| A47 | 7.088 | both | **Rail bridge 130 m over a dip in the ground** (IGN ground about 28 m NGF at KP 7.0, 38 to 41 m either side) | 130 m | ground 28, deck [?] | crossed | 826841, 6301160 | 66471.7, 37892.2 | 261.2° | C SNCF 2018; E profile | P2 |
| A48 | 6.570 | both | Rail bridge, small | 13 m | ground 34, deck [?] | line | 827343, 6301280 | 66974.4, 38007.3 | 253.1° | C SNCF 2018 | P5 |
| A49 | 5.615 | both | Road bridge over the line, unnamed unclassified road (OSM) | about 4 m clear [E] | ground 30 | crossed | 828126, 6301807 | 67762.5, 38525.9 | 229.5° | E OSM | P5 |
| A50 | 5.223 | both | **Tunnel, 300 m, under a low rise of the ground** (IGN altitude about 26 m NGF at KP 5.25 and 31 m at KP 5.5 to 6.0); 2018 name 'Beaucaire' | 300 m | ground 32 | crossed | 828420, 6302064 | 68059.3, 38780.1 | 229.4° | C SNCF 2018 (tunnel); E profile | P1 |
| A51 | 4.895 | both | Rail bridge 72 m over an unidentified obstacle [?] | 72 m | ground 18, deck [?] | crossed | 828687, 6302256 | 68327.8, 38969.7 | 239.4° | C SNCF 2018; obstacle [?] | P4 |
| A52 | 4.859 | L | **Carrière de Beaucaire** (cement quarry), large white face on the left | about 700 m off the line | ground 56 | far | 828390, 6302873 | 68037.3, 39590.0 | 242.7° | C OSM (landuse quarry) | P3 |
| A53 | 4.676 | both | Rail bridge, small | 6 m | ground 19, deck [?] | line | 828880, 6302357 | 68522.5, 39069.0 | 244.7° | C SNCF 2018 | P5 |
| A54 | 4.417 | both | Rail bridge, small | 12 m | ground 17, deck [?] | line | 829124, 6302444 | 68766.7, 39153.1 | 254.3° | C SNCF 2018 | P5 |
| A55 | 4.403 | R | Cement works chimneys, 15 and 23 m high, right of the line (BD TOPO) | chimneys 15.4 and 23.5 m | ground 6 | near | 829240, 6302103 | 68879.8, 38810.8 | 254.3° | C BDT (height) | P4 |
| A56 | 4.231 | both | Road bridge over the line, unnamed unclassified road (OSM) | about 4 m clear [E] | ground 22 | crossed | 829302, 6302493 | 68945.0, 39200.4 | 258.5° | E OSM | P5 |
| A57 | 4.176 | R | Mobile phone mast beside the line, right | 25.8 m high | ground 19 | near | 829361, 6302467 | 69003.6, 39174.0 | 263.3° | C BDT (`Antenne-relais`) | P3 |
| A58 | 3.807 | both | **Viaduct, 423 m, over a dip in the ground** (IGN ground about 7 m NGF at KP 3.75 and 22 m at KP 4.0; rail height [?]) | 423 m | ground 7, deck [?] | crossed | 829725, 6302524 | 69368.2, 39227.2 | 271.5° | C SNCF 2018; E profile | P1 |
| A59 | 3.336 | L | Hill 'Puech Cabrier' beside the line, left | peak, height [?] | ground 21 | far | 830229, 6302622 | 69873.2, 39320.0 | 284.8° | C OSM (natural=peak) | P3 |
| A60 | 2.924 | both | **Beaucaire-Marchandises freight yard**: sidings, several level crossings (OSM, not in SNCF PN list) | [?] | ground 12 | near | 830583, 6302339 | 70224.8, 39034.1 | 291.8° | C SNCF station list; E OSM | P3 |
| A61 | 2.893 | both | Rail bridge 30 m over Route de Saint-Gilles and the yard [E] | 30 m | ground 5, deck [?] | crossed | 830612, 6302329 | 70253.6, 39022.9 | 291.8° | C SNCF 2018, OSM | P4 |
| A62 | 2.873 | R | **Cement works (Calcia, OSM 'Ciments Calcia')**: two chimneys of about 80 m, tanks, sheds, right of the line | chimneys 79.9 and 80 m high | ground 8 | far | 830491, 6301922 | 70128.4, 38617.1 | 290.5° | C BDT (height); name OSM only | P2 |
| A63 | 2.588 | both | Rail bridge, small (Beaucaire-Marchandises yard) | 12 m | ground 11, deck [?] | line | 830888, 6302196 | 70528.4, 38887.2 | 301.2° | C SNCF 2018 | P5 |
| A64 | 2.524 | both | Rail bridge 34 m over an unnamed river or ditch in a culvert | 34 m | ground 4, deck [?] | crossed | 830945, 6302163 | 70584.3, 38854.3 | 301.2° | C SNCF 2018; OSM river | P4 |
| A65 | 1.800 | both | **Canal de Ceinture** (Beaucaire) under the line, rail bridge 16 m | 16 m | ground 12, deck [?] | crossed | 831625, 6301876 | 71261.5, 38560.2 | 284.0° | C SNCF 2018, OSM | P4 |
| A66 | 1.494 | L | **Beaucaire tank farm**: storage tanks 6 to 14 m (BD TOPO) and about 40 OSM tanks | tanks 6 to 14 m | ground 6 | near | 831947, 6302002 | 71585.2, 38682.6 | 279.2° | C BDT, OSM | P3 |
| A67 | 1.297 | both | Rail bridge, small | 24 m | ground 15, deck [?] | line | 832119, 6301797 | 71755.2, 38476.1 | 279.2° | C SNCF 2018 | P5 |
| A68 | 1.248 | L | Notre-Dame-des-Pommiers (church), and Saint-Paul (church, 434 m), Protestant temple (804 m): group | tower about 30 m [E from BDT] | ground 11 | far | 832254, 6302390 | 71895.7, 39068.2 | 279.2° | C OSM, BDT (clocher 30.6 m) | P3 |
| A69 | 1.195 | L | **Château de Beaucaire**: keep (OSM 'Le Donjon') 30 m high, round tower (OSM) | keep 30 m high | ground 43 | far | 832332, 6302564 | 71975.9, 39241.3 | 279.2° | C OSM (height 30 m) | P2 |
| A70 | 0.9 to 21.6 | mixed | Radio and mobile masts beside the line (group): 21.632 R (20 m), 19.543 R (29.3 m), 17.332 R (22.8 m), 14.011 L (20 m), 11.328 R (15.3 m), 10.041 R (24 m), 6.341 R (25 m), 5.167 L (10 m), 4.176 R (25.8 m), 0.879 R (20 m) | 10 to 30 m each | ground 46 | near | 816457, 6305124 | 56128.0, 41959.3 | 292.5° | C BDT (`Antenne-relais`) | P3 |
| A71 | 0.896 | both | **Canal du Rhône à Sète** under the line, rail bridge 40 m; the canal runs right of the line from KP 0.83 | 40 m | ground 17, deck [?] | crossed | 832521, 6301740 | 72156.6, 38415.5 | 279.2° | C SNCF 2018, OSM | P3 |
| A72 | 0.860 | R | **Beaucaire station**: platform and building on the right (OSM 'train station' building; the canopy [?]) | [?] | ground 14 | near | 832556, 6301724 | 72191.0, 38399.1 | 279.2° | C OSM; detail [?] | P2 |
| A73 | 0.520 | L | Historic bridge 'Pont ancien' (OSM), beside the Rhône crossing on the left | 363 m off the line | ground 6 | far | 832956, 6302047 | 72594.0, 38718.0 | 280.2° | C OSM name; identity [?] | P3 |
| A74 | 0.505 | both | Unnamed viaduct on the Tarascon approach (OSM 'bridge=viaduct', no railway tag): road or footpath, identity [?] | about 150 m [E] | ground 10 | crossed | 832913, 6301686 | 72548.0, 38357.4 | 280.2° | E OSM | P4 |
| A75 | 0.477 | both | **Rhône crossing**: rail bridge 490 m over the Rhône and the Canal de Beaucaire, KP 0.21 to 0.70 | 490 m | ground 3, deck [?] | crossed | 832941, 6301681 | 72576.1, 38352.3 | 280.2° | C SNCF 2018, OSM; E | P1 |
| A76 | 0.320 | L | **Château du Roi René** (Tarascon), the castle on the left before the station | about 590 m off the line | ground 3 | far | 833179, 6302244 | 72819.6, 38912.7 | 279.0° | C OSM | P2 |
| A77 | 0.264 | L | **Collégiale Sainte-Marthe** (Tarascon), church and tower | about 490 m off the line | ground 10 | far | 833252, 6302132 | 72890.9, 38800.1 | 282.5° | C OSM; BDT (bell tower) | P2 |
| A78 | 0.212 | both | Rail bridges, small, Tarascon throat: 0.212 (6 m), 0.744 (6 m), 0.761 (8 m), 0.774 (9 m), 0.838 (10 m) | 6 to 10 m each | ground 17, deck [?] | line | 833207, 6301641 | 72840.9, 38309.5 | 278.7° | C SNCF 2018 | P5 |
| A79 | 0.198 | R | Tarascon industrial zone: abattoir and sheds right of the line | sheds 10 to 30 m | ground 11 | near | 833173, 6301282 | 72803.6, 37951.3 | 278.7° | C OSM | P4 |
| A80 | 0.019 | R | Water tower, Tarascon (BD TOPO 'Château d'eau') | 6 m high | ground 13 | near | 833424, 6301555 | 73057.4, 38220.8 | 257.1° | C BDT (h 6), OSM | P4 |
| A81 | 0.007 | both | Rail bridge 3 m, Tarascon station throat (station excluded) | 3 m | ground 17, deck [?] | line | 833412, 6301650 | 73046.4, 38316.4 | 257.1° | C SNCF 2018 | P5 |
| A82 | 0.0 | mixed | Tarascon group: Palais de Justice, Chapelle de la Persévérance, Couvent des Cordeliers, church (all 350 to 770 m off) | towers [?] | ground 9 | far | 833431, 6302047 | 73068.9, 38713.2 | 257.1° | C OSM | P4 |
| B01 | 762.383 | both | Rail bridge, Tarascon station throat, 12 m; crossed object not identified [?] | 12 m | ground 7.2 | line | 833999, 6301724 | 73633.8, 38384.4 | 197.1° | C SNCF 2018, OSM | P4 |
| B02 | 762.118 | L 460 m | Église Saint-Jacques, Tarascon, left, 460 m; chapel Notre-Dame-de-Bonnaventure left, 304 m | [?] | ground 9.0 | far | 833624, 6302086 | 73262.8, 38750.4 | 197.5° | C OSM (church) | P4 |
| B03 | 761.995 | both | Rail bridge, Tarascon north connection (line 830351 'Raccordement Nord de Tarascon'), 8 m | 8 m | ground 10.5 | line | 834096, 6302056 | 73733.9, 38715.5 | 197.5° | C SNCF 2018, OSM (ref 830351) | P4 |
| B04 | 761.841 | both | Rail bridge, Tarascon north, 8 m; twin 7 m structure 4.5 m to the right in SNCF 2018 | 8 m and 7 m | ground 11.0 | line | 834134, 6302188 | 73773.8, 38846.9 | 197.5° | C SNCF 2018 | P5 |
| B05 | 761.773 | L 406 m | Tarascon ramparts: Porte de la Condamine (left, 406 m) and Porte Saint-Jean (left, 305 m) at the Tarascon end | gates [?] | ground 8.5 | far | 833772, 6302400 | 73413.5, 39062.6 | 197.5° | C OSM (historic=city_gate) | P4 |
| B06 | 761.038 | both | Rail bridge, Tarascon north, 20 m; crossed object not identified [?] | 20 m | ground 12.0 | line | 834359, 6302888 | 74005.6, 39544.6 | 206.3° | C SNCF 2018, OSM | P4 |
| B07 | 759.251 | L 557 m | Ground-level water reservoirs, left, 530 to 560 m (BD TOPO, 2.3 m and 5 m high). OSM tags a water tower of 20 m at the same place: conflict, BD TOPO used | 5 m high (BD TOPO) | ground 51.0 | far | 835529, 6304566 | 75192.3, 41211.1 | 248.2° | C BDT (RESERVOIR), OSM conflict | P5 |
| B08 | 759.145 | both | Three small rail bridges (KP 759.415, 759.223, 759.145), 4 to 6 m | 4 to 6 m each | ground 12.3 | line | 835773, 6304064 | 75430.7, 40706.4 | 248.2° | C SNCF 2018 | P5 |
| B09 | 758.997 | R 73 m | Route d'Avignon, D 970 road bridge, 73 m right of the axis (OSM); not on the SNCF list; whether it crosses the line [?] | 2 lanes, [?] | ground 8.1 | line | 836008, 6304084 | 75666.8, 40724.1 | 248.2° | C OSM tags; E position; crossing [?] | P4 |
| B10 | 758.704 | L 40 m | Substation 'Les Olivettes' (OSM power=substation), left, 40 m from the axis | [?] | ground 14.7 | near | 836231, 6304303 | 75891.1, 40940.9 | 247.8° | C OSM; SNCF traction substation list not checked | P4 |
| B11 | 758.554 | both | Road bridge, Chemin de la sous-station (SNCF label), over the line | [?] | ground 13.0 | crossed | 836316, 6304296 | 75976.8, 40933.0 | 247.8° | C SNCF open data; E LID/ORT not checked | P5 |
| B12 | 758.077 | both | Two small rail bridges (KP 758.218, 758.077), 6 m each | 6 m each | ground 13.3 | line | 836754, 6304486 | 76416.4, 41118.8 | 247.5° | C SNCF 2018 | P5 |
| B13 | 757.040 | both | Four small rail bridges (KP 757.507, 757.324, 757.040, 756.807), 4 to 5 m | 4 to 5 m each | ground 14.0 | line | 837621, 6305029 | 77288.2, 41653.0 | 223.7° | C SNCF 2018 | P5 |
| B14 | 756.917 | R 12 m | Canal des Alpines, in a culvert under the line (OSM tunnel tags), 12 m to the right | culvert length [?] | ground 10.7 | crossed | 837751, 6305156 | 77419.7, 41778.8 | 226.4° | C OSM tags; E | P4 |
| B15 | 756.893 | R 13 m | Canal des Alpines Septentrionales, Tarascon branch, beside the line on the right, 12.7 m from the axis | canal width [?] | ground 10.7 | line | 837768, 6305172 | 77436.8, 41794.5 | 226.4° | C OSM (position and name); extent along the line [?] | P3 |
| B16 | 756.885 | L 993 m | Tarlivay, hill on the left, 1 km from the axis | [?] | ground 54.1 | far | 837072, 6305900 | 76748.0, 42528.7 | 230.7° | C OSM (natural=peak); height [?] | P5 |
| B17 | 756.308 | R 137 m | Route d'Avignon, D 970 road bridge, 137 m right of the axis (OSM); whether it crosses the line [?] | 2 lanes, [?] | ground 12.1 | line | 838321, 6305355 | 77992.1, 41971.8 | 243.0° | C OSM tags; E | P5 |
| B18 | 755.110 | L 2544 m | Montagnette massif (main ridge), left, 2.5 km from the axis | 168 m (OSM ele) | ground 165.9 | far | 838127, 6308280 | 77826.9, 44897.8 | 243.6° | C OSM (natural=peak 'Montagnette' ele 168) | P4 |
| B19 | 754.696 | R 120 m | Two industrial chimneys, right, 105 to 120 m from the axis | height [?] | ground 13.6 | near | 839730, 6306110 | 79408.2, 42712.9 | 243.7° | C OSM tags (man_made=chimney); height [?] | P4 |
| B20 | 754.644 | L 1083 m | Montagne de Frigolet, hill on the left, 1.1 km from the axis | 115 m (OSM ele) | ground 114.5 | far | 839217, 6307200 | 78906.3, 43807.7 | 243.7° | C OSM (natural=peak, ele=115) | P4 |
| B21 | 754.524 | R 125 m | Conserves de France (OSM industrial, agrifood), right, 125 m from the axis: large factory roofs beside the line | [?] | ground 13.7 | near | 839883, 6306185 | 79562.0, 42785.4 | 243.7° | C OSM (landuse=industrial, name); building heights [?] | P4 |
| B22 | 754.344 | both | Three small rail bridges (KP 755.789, 755.344, 754.344), 5 to 6 m | 5 to 6 m each | ground 19.4 | line | 839950, 6306361 | 79631.2, 42961.1 | 243.7° | C SNCF 2018 | P5 |
| B23 | 754.230 | both | Road bridge RD 81, Route de Frigolet, over the line | two lanes [E OSM] | ground 19.9 | crossed | 840052, 6306414 | 79732.9, 43012.8 | 243.7° | C SNCF open data, OSM (D 81 bridge) | P3 |
| B24 | 753.238 | both | Two small rail bridges (KP 753.624, 753.238), 5 and 8 m | 5 to 8 m | ground 19.2 | line | 840864, 6307068 | 80551.6, 43658.8 | 213.2° | C SNCF 2018 | P5 |
| B25 | 751.772 | L 583 m | Pic Majeur, hill of the Montagnette, left, 580 m from the axis | [?] | ground 127.1 | far | 840926, 6308618 | 80629.8, 45207.8 | 204.2° | C OSM (natural=peak); height [?] | P4 |
| B26 | 751.268 | L 1188 m | Vigie Montagnette, observation tower on the Montagnette hills, left, 1.2 km away | [?] | ground 163.9 | far | 840815, 6309546 | 80527.3, 46137.5 | 220.0° | C OSM (tower:type=observation); height [?] | P3 |
| B27 | 750.922 | L 700 m | Mont des Cigales, hill of the Montagnette, left, 700 m from the axis | [?] | ground 104.6 | far | 841418, 6309519 | 81130.2, 46104.4 | 219.5° | C OSM (natural=peak); height [?] | P4 |
| B28 | 750.140 | R 52 m | Traverse de la Roulade, road bridge 52 m right of the axis (OSM); second bridge, Chemin du Mas Vieux, 129 m left at KP 749.80 | [?] | ground 16.5 | line | 842437, 6309739 | 82151.3, 46314.2 | 195.7° | C OSM tags; crossing [?] | P5 |
| B29 | 749.520 | both | Three small rail bridges (KP 751.909, 750.502, 749.520), 4 to 5 m | 4 to 5 m each | ground 20.2 | line | 842493, 6310429 | 82214.7, 47003.3 | 188.8° | C SNCF 2018 | P5 |
| B30 | 747.310 | both | Road bridge CD 34, Route de la Gare (OSM D 34), over the line | two lanes [E OSM] | ground 21.0 | crossed | 843236, 6312467 | 82978.3, 49033.7 | 202.6° | C SNCF open data, OSM | P3 |
| B31 | 745.880 | both | Rail bridge, 12 m; crossed object not identified [?] (OSM man_made=bridge at the same place) | 12 m | ground 24.0 | line | 843756, 6313774 | 83511.2, 50335.1 | 202.9° | C SNCF 2018, OSM | P4 |
| B32 | 745.200 | L 69 m | Canal des Alpines Septentrionales, Barbentane branch, beside the line on the left, 69 m from the axis | canal width [?] | ground 19.4 | line | 843937, 6314421 | 83698.3, 50980.7 | 202.7° | C OSM | P4 |
| B33 | 745.187 | both | Two small rail bridges (KP 745.187, 744.674), 5 m each | 5 m each | ground 25.9 | line | 844006, 6314408 | 83767.2, 50966.6 | 202.7° | C SNCF 2018 | P5 |
| B34 | 744.930 | both | **Durance viaduct**: rail structure 500 m long over the Durance floodplain; the Durance channel is crossed at about KP 744.8 (OSM river, 15 m from the axis) | 500 m [C]; OSM bridge way about 540 m, KP 745.13 to 744.59 | ground 19.6 | crossed | 844100, 6314642 | 83864.2, 51200.0 | 203.2° | C SNCF 2018 (500 m from pk 744+930, which end is the start [?]), OSM. Deck and pier type [?]; Durance width [?] | P1 |
| B35 | 744.554 | L 57 m | **Avignon covered trench**: LGV Méditerranée (line 752000) passes under the 830000 here; the 830000 is on a bridge over it | trench 1875 m [C SNCF 2018]; LGV trench about 57 m left of the axis [E] | ground 18.2 | crossed | 844179, 6315006 | 83946.9, 51563.3 | 201.3° | C SNCF 2018 (tunnel list, length), OSM (layers -1 and 1) | P1 |
| B36 | 744.341 | L 9 m | Tunnel of the link line 830359 ('Virgule d'Avignon'), 8.6 m left of the 830000 axis; runs in a tunnel beside the axis (layer -1) | length [?] | ground 21.9 | crossed | 844292, 6315187 | 84061.5, 51743.0 | 194.8° | C OSM tags (tunnel, layer -1); not in SNCF 2018 tunnel list | P3 |
| B37 | 744.303 | R 42 m | Chemin du Viaduc, road bridge 42 m to the right (near the Canal Puy culvert) | [?] | ground 18.8 | line | 844350, 6315212 | 84120.1, 51767.3 | 194.8° | C OSM (bridge tag); E position; crossing [?] | P5 |
| B38 | 744.299 | R 18 m | Canal Puy, in a culvert under the line (OSM tunnel tags); the road bridge Chemin du Viaduc is 42 m to the right at the same place | culvert length [?] | ground 17.3 | crossed | 844328, 6315221 | 84097.4, 51776.8 | 194.8° | C OSM tags (tunnel, layer -1); E position | P4 |
| B39 | 743.835 | both | Pont de Gigognan, road bridge CC 32 and CV 26 over the line, at the Avignon ring road; OSM shows the Rocade Charles-de-Gaulle bridge about 70 m further on, probably the same structure [E] | [?] | ground 24.0 | crossed | 844292, 6315677 | 84066.6, 52233.2 | 168.0° | C SNCF open data (label); E OSM | P2 |
| B40 | 743.350 | L 150 m | OSM 'level_crossing' node 150 m to the left, not on the line, not in the SNCF list [?] | [?] | ground 18.0 | far | 844038, 6316108 | 83817.0, 52666.3 | 168.3° | C OSM tag; [?] check | P5 |
| B41 | 742.839 | L 215 m | La Poste Avignon PPDC mail centre (OSM industrial building), left, 215 m from the axis | [?] | ground 17.4 | near | 843862, 6316583 | 83645.2, 53143.1 | 168.2° | C OSM (building=industrial, name); height [?] | P4 |
| B42 | 742.798 | R 336 m | Église Saint-Joseph-Travailleur, right, 336 m from the axis | [?] | ground 17.6 | near | 844389, 6316746 | 84174.5, 53301.0 | 168.2° | C OSM (church) | P3 |
| B43 | 742.662 | both | Three rail bridges 19, 33 and 19 m long, KP 742.653 to 742.683, on the axis | 19 to 33 m | ground 21.8 | line | 844031, 6316801 | 83817.2, 53359.5 | 168.2° | C SNCF 2018 | P3 |
| B44 | 742.469 | both | Junction of line 824306 (Raccordement de Villeneuve-lès-Avignon) with the 830000 at KP 742.47 | junction | ground 21.9 | line | 844001, 6316989 | 83788.3, 53547.3 | 181.1° | C OSM (ref 824306); E position | P3 |
| B45 | 742.400 | R 21 m | OSM 'level_crossing' node 21 m to the right, not in the SNCF list; probably a yard access crossing [?] to check on the orthophoto | [?] | ground 21.6 | near | 844030, 6317051 | 83817.8, 53609.6 | 192.6° | C OSM tag; not on SNCF list | P4 |
| B46 | 742.380 | both | Footbridge 'Passerelle Prefex' over the Avignon-Centre approach (SNCF label 'accès lavage piétons': pedestrian access to a washing facility [?]) | [?] | ground 22.6 | crossed | 844013, 6317075 | 83801.4, 53633.9 | 192.6° | C SNCF open data (label); E OSM footway | P4 |
| B47 | 742.288 | L 36 m | 39 'railway=crossing' nodes within 120 m of the axis, KP 752.2 to 741.8, most of them at KP 742.3 to 741.8 in the Avignon yard (pedestrian or service track crossings); not in SNCF list | points | ground 22.0 | near | 844004, 6317175 | 83793.3, 53734.2 | 203.6° | C OSM (count of nodes); E position | P4 |
| B48 | 742.255 | both | Rail bridge, 10 m, Avignon approach, just beside the junction with line 824306 | 10 m | ground 24.3 | line | 844050, 6317192 | 83839.5, 53750.4 | 203.6° | C SNCF 2018 | P4 |
| B49 | 742.103 | R 60 m | Industrial reservoir, right, 60 m from the axis; second one on the left at 674 m (16 m high) | 9.7 m (BD TOPO) | ground 18.4 | near | 844179, 6317279 | 83969.5, 53835.6 | 219.7° | C BDT (RESERVOIR) | P4 |
| B50 | 742.073 | L 106 m | Water tower (château d'eau), left, 106 m from the axis, Avignon approach | 24.6 m high; roof 46.4 to 47.1 NGF; ground 21.8 to 22.8 NGF [C BDT]; OSM says 27.8 m | ground 22.1 | near | 844080, 6317413 | 83872.0, 53971.2 | 227.5° | C BDT (RESERVOIR, ID reservoir.2502), OSM conflict | P3 |
| B51 | 741.881 | both | Rail bridge, 26 m, and two bridges of 6 m at KP 741.872 and 741.864 | 26 m and 6 m | ground 22.6 | line | 844307, 6317445 | 84099.2, 54000.6 | 245.9° | C SNCF 2018 | P3 |
| B52 | 741.672 | L 229 m | Porte Saint-Roch, tower of the walls, left, 229 m from the axis | 8 m (OSM) | ground 18.6 | near | 844460, 6317717 | 84254.9, 54271.4 | 259.7° | C OSM (historic=tower/gate) | P3 |
| B53 | 741.608 | both | Public track crossing at the Avignon-Centre throat (SNCF list), walkway over the tracks | [?] | ground 22.9 | near | 844694, 6317503 | 84487.0, 54055.0 | 269.1° | C SNCF open data (list) | P3 |
| B54 | 741.598 | L 170 m | **Avignon city walls**: left, 100 to 270 m from the axis, from KP 741.7 to beyond 741.0; towers every 100 to 150 m | walls 5 m high [C OSM]; towers 8 to 10 m [C OSM] | ground 18.4 | near | 844571, 6317668 | 84365.5, 54221.4 | 269.1° | C OSM (barrier=city_wall, building=tower, historic=tower); E position | P1 |
| B55 | 741.570 | both | Small rail bridge, 6 m | 6 m | ground 22.7 | line | 844606, 6317500 | 84398.5, 54052.5 | 269.1° | C SNCF 2018 | P5 |
| B56 | 741.387 | both | Rail bridge, 15 m, and rail bridge 12 m at KP 741.320, Avignon-Centre throat | 15 m and 12 m | ground 23.0 | line | 844786, 6317507 | 84578.4, 54057.7 | 269.1° | C SNCF 2018 | P4 |
| B57 | 741.209 | both | Rail bridge, 18 m, and rail bridge 13 m at KP 741.038, Avignon-Centre throat | 18 m and 13 m | ground 23.2 | line | 844960, 6317514 | 84753.3, 54062.8 | 269.1° | C SNCF 2018 | P4 |
| B58 | 741.046 | R 652 m | Église Saint-Ruf, right, 650 m from the axis | [?] | ground 18.8 | far | 845150, 6316869 | 84936.0, 53416.2 | 269.1° | C OSM (church) | P3 |
| B59 | 741.039 | L 999 m | Palais des Papes, left, about 1 km from the axis | [?] | ground 34.2 | far | 845092, 6318518 | 84894.8, 55066.0 | 269.1° | C OSM (relation 1253164); height [?] | P2 |
| B60 | 741.021 | L 1092 m | Cathédrale Notre-Dame-des-Doms, left, about 1.1 km from the axis | [?] | ground 45.9 | far | 845106, 6318612 | 84909.7, 55159.5 | 269.1° | C OSM (building=cathedral) | P3 |

## 4. Reference photos

Only real Wikimedia Commons files. Found with the Commons API (category members and file search, then `imageinfo` for date, licence and caption). "Checked (thumbnail)" means the picture itself was downloaded at 960 px and looked at; the other rows were checked through the API only (caption, date, licence, size).

| Photo | Shows | Date | Licence | Checked |
|---|---|---|---|---|
| [Platforme TER - Gare de Nîmes-Pont-du-Gard (Redessan, FR30) - 30-11-2023 1.jpg](https://commons.wikimedia.org/wiki/File:Platforme_TER_-_Gare_de_N%C3%AEmes-Pont-du-Gard_(Redessan,_FR30)_-_30-11-2023_1.jpg) (Nîmes-Pont-du-Gard) | Lower TER platform under the steel footbridge, glazed stair block, lamps, tactile strip, sign "Nîmes-Pont-du-Gard" | 2023-11-30 | CC BY-SA 4.0; Manchesterunited1234 | checked (thumbnail) |
| [Platforme TGV - Gare de Nîmes-Pont-du-Gard (Redessan, FR30) - 30-11-2023 1.jpg](https://commons.wikimedia.org/wiki/File:Platforme_TGV_-_Gare_de_N%C3%AEmes-Pont-du-Gard_(Redessan,_FR30)_-_30-11-2023_1.jpg) (Nîmes-Pont-du-Gard) | Upper platform: TGV and Ouigo train at the platform (caption) | 2023-11-30 | CC BY-SA 4.0; Manchesterunited1234 | API metadata |
| [Escaliers - Gare de Nîmes-Pont-du-Gard (Redessan, FR30) - 30-11-2023.jpg](https://commons.wikimedia.org/wiki/File:Escaliers_-_Gare_de_N%C3%AEmes-Pont-du-Gard_(Redessan,_FR30)_-_30-11-2023.jpg) (Nîmes-Pont-du-Gard) | Access stairs towards the TGV platform (caption) | 2023-11-30 | CC BY-SA 4.0; Manchesterunited1234 | API metadata |
| [Infogare - Gare de Nîmes-Pont-du-Gard (Redessan, FR30) - 30-11-2023 4.jpg](https://commons.wikimedia.org/wiki/File:Infogare_-_Gare_de_N%C3%AEmes-Pont-du-Gard_(Redessan,_FR30)_-_30-11-2023_4.jpg) (Nîmes-Pont-du-Gard) | Departure information board (caption) | 2023-11-30 | CC BY-SA 4.0; Manchesterunited1234 | API metadata |
| [Nîmes-Pont-du-Gard 2020 01.jpg](https://commons.wikimedia.org/wiki/File:N%C3%AEmes-Pont-du-Gard_2020_01.jpg) (Nîmes-Pont-du-Gard) | A TER at the new station, 2020 (caption) | 2020-01-24 | CC BY-SA 4.0; Smiley.toerist | API metadata |
| [Chantier de la gare Nîmes - Manduel - Redessan en septembre 2018.jpg](https://commons.wikimedia.org/wiki/File:Chantier_de_la_gare_N%C3%AEmes_-_Manduel_-_Redessan_en_septembre_2018.jpg) (Nîmes-Pont-du-Gard) | Building site, September 2018, seen from a train on the Tarascon line (caption); CC0 | 2018-09-21 | CC0; Ar2988 | API metadata |
| [L05 928 Bf Nîmes Pont du Gard, oben.jpg](https://commons.wikimedia.org/wiki/File:L05_928_Bf_N%C3%AEmes_Pont_du_Gard,_oben.jpg) (Nîmes-Pont-du-Gard) | German caption: the two through tracks without platforms on the high-speed line towards Avignon and Valence; 2025 | 2025-05-21 | CC BY-SA 4.0; Falk2 | API metadata |
| [Vue de la gare de Jonquières-St-Vincent par Cramos.jpg](https://commons.wikimedia.org/wiki/File:Vue_de_la_gare_de_Jonqui%C3%A8res-St-Vincent_par_Cramos.jpg) (Jonquières-Saint-Vincent) | Track view towards Nîmes, 2013 (caption); platforms of the closed halt | 2013-07-31 | CC BY-SA 3.0; Cramos | API metadata |
| [BB7202 + TER à Jonquières-St-Vincent par Cramos.JPG](https://commons.wikimedia.org/wiki/File:BB7202_%2B_TER_%C3%A0_Jonqui%C3%A8res-St-Vincent_par_Cramos.JPG) (Jonquières-Saint-Vincent) | TER BB 7202 with Corail coaches passing the station, 2013 (caption) | 2013-07-31 | CC BY-SA 3.0; Cramos | API metadata |
| [Gare de Beaucaire 01.jpg](https://commons.wikimedia.org/wiki/File:Gare_de_Beaucaire_01.jpg) (Beaucaire) | Station (caption only; image not viewed) | 2015 | CC BY-SA 4.0; Olivier | API metadata |
| [Gare de Beaucaire 04.jpg](https://commons.wikimedia.org/wiki/File:Gare_de_Beaucaire_04.jpg) (Beaucaire) | Station (caption only; image not viewed) | 2015 | CC BY-SA 4.0; Olivier | API metadata |
| [Abri de Beaucaire par Cramos.JPG](https://commons.wikimedia.org/wiki/File:Abri_de_Beaucaire_par_Cramos.JPG) (Beaucaire) | Platform shelter towards Montpellier, 2013 (caption) | Taken on 3 | CC BY-SA 3.0; Cramos | API metadata |
| [Gare de Beaucaire vers Tarascon par Cramos.JPG](https://commons.wikimedia.org/wiki/File:Gare_de_Beaucaire_vers_Tarascon_par_Cramos.JPG) (Beaucaire) | Track view towards Tarascon, 2013 (caption) | 2013-07-31 | CC BY-SA 3.0; Cramos | API metadata |
| [Gare de Tarascon 05.jpg](https://commons.wikimedia.org/wiki/File:Gare_de_Tarascon_05.jpg) (Tarascon) | Station building with the curved bay and "TARASCON" letters, tiled roof, platform shelter with glass panel, lamps, platform towards Avignon | 2021 | CC BY-SA 4.0; Olivier | checked (thumbnail) |
| [Gare de Tarascon 01.jpg](https://commons.wikimedia.org/wiki/File:Gare_de_Tarascon_01.jpg) (Tarascon) | Entrance from Place du Colonel Berrurier, 2015 (caption) | 2015 | CC BY-SA 3.0; Olivier | API metadata |
| [Gare de Tarascon 10.jpg](https://commons.wikimedia.org/wiki/File:Gare_de_Tarascon_10.jpg) (Tarascon) | Station, 2021 (caption only; image not viewed) | 2021 | CC BY-SA 4.0; Olivier | API metadata |
| [Bâtiment voyageurs et poste de la gare de Tarascon par Cramos.JPG](https://commons.wikimedia.org/wiki/File:B%C3%A2timent_voyageurs_et_poste_de_la_gare_de_Tarascon_par_Cramos.JPG) (Tarascon) | Passenger building and post office, 2013 (caption) | 2013-07-31 | CC BY-SA 3.0; Cramos | API metadata |
| [Quai de la gare de Tarascon en direction de Nîmes par Cramos.JPG](https://commons.wikimedia.org/wiki/File:Quai_de_la_gare_de_Tarascon_en_direction_de_N%C3%AEmes_par_Cramos.JPG) (Tarascon) | Platform towards Nîmes, 2013 (caption) | 2013-07-31 | CC BY-SA 3.0; Cramos | API metadata |
| [Gare de Tarascon en soirée vers Nîmes (été 2018).JPG](https://commons.wikimedia.org/wiki/File:Gare_de_Tarascon_en_soir%C3%A9e_vers_N%C3%AEmes_(%C3%A9t%C3%A9_2018).JPG) (Tarascon) | Evening view towards Nîmes, 2018 (caption) | 2018-07-07 | CC BY-SA 4.0; Florian Pépellin | API metadata |
| [Abri dir Avignon à Tarascon par Cramos.JPG](https://commons.wikimedia.org/wiki/File:Abri_dir_Avignon_%C3%A0_Tarascon_par_Cramos.JPG) (Tarascon) | Platform shelter towards Avignon, 2013 (caption) | 2013-07-31 | CC BY-SA 3.0; Cramos | API metadata |
| [Graveson-gare voies.jpg](https://commons.wikimedia.org/wiki/File:Graveson-gare_voies.jpg) (Graveson-Maillane) | Former station: two-storey building with pitched roof, abandoned, graffiti, beside the PLM track Avignon-Arles | 2018-06-04 | CC BY-SA 4.0; Fr.Latreille | checked (thumbnail) |
| [Graveson-gare cour.jpg](https://commons.wikimedia.org/wiki/File:Graveson-gare_cour.jpg) (Graveson-Maillane) | Former station, yard side (caption) | 2018-06-04 | CC BY-SA 4.0; Fr.Latreille | API metadata |
| [Auguste Chabaud Gare de Graveson 1909.jpg](https://commons.wikimedia.org/wiki/File:Auguste_Chabaud_Gare_de_Graveson_1909.jpg) (Graveson-Maillane) | Period view of the station, 1909 (caption; not viewed) | 1909 | Public domain; Auguste Chabaud | API metadata |
| [Barbentane-Rognonas gare PLM.jpg](https://commons.wikimedia.org/wiki/File:Barbentane-Rognonas_gare_PLM.jpg) (Barbentane-Rognonas) | Former PLM station, towards the south, 2018 (caption) | 2018-06-04 | CC BY-SA 4.0; Fr.Latreille | API metadata |
| [Barbentane-Rognonas BV PLM.jpg](https://commons.wikimedia.org/wiki/File:Barbentane-Rognonas_BV_PLM.jpg) (Barbentane-Rognonas) | Former PLM passenger building, abandoned, 2018 (caption) | 2018-06-04 | CC BY-SA 4.0; Fr.Latreille | API metadata |
| [Barbentane-Rognonas les voies.jpg](https://commons.wikimedia.org/wiki/File:Barbentane-Rognonas_les_voies.jpg) (Barbentane-Rognonas) | Old tracks of the Barbentane-Orgon line (not our line; caption) | 2018-06-04 | CC BY-SA 4.0; Fr.Latreille | API metadata |
| [Barbentane-Rognonas les deux gares.jpg](https://commons.wikimedia.org/wiki/File:Barbentane-Rognonas_les_deux_gares.jpg) (Barbentane-Rognonas) | Two stations: RDT building in front, PLM station behind, Avignon-Arles line between (caption) | 2018-06-04 | CC BY-SA 4.0; Fr.Latreille | API metadata |
| [Barbentane-Rognonas gare RDT.jpg](https://commons.wikimedia.org/wiki/File:Barbentane-Rognonas_gare_RDT.jpg) (Barbentane-Rognonas) | Former RDT station, head of the Barbentane-Orgon line (not our line; caption) | 2018-06-04 | CC BY-SA 4.0; Fr.Latreille | API metadata |
| [Gare d'Avignon-Centre.JPG](https://commons.wikimedia.org/wiki/File:Gare_d%27Avignon-Centre.JPG) (Avignon-Centre) | Front: "GARE D'AVIGNON CENTRE" lettering, pediment with clock, SNCF logo, balustrade, glazed ground-floor bays, forecourt with trees; 2008 | 2008-04-15 | Public domain; Florian Pépellin (Floflo) | checked (thumbnail) |
| [Vue de face zoomée de l'entrée du bâtiment voyageurs de la gare d'Avignon-Centre.jpg](https://commons.wikimedia.org/wiki/File:Vue_de_face_zoom%C3%A9e_de_l%27entr%C3%A9e_du_b%C3%A2timent_voyageurs_de_la_gare_d%27Avignon-Centre.jpg) (Avignon-Centre) | Close view of the entrance, 2024 (caption) | 2024-08-16 | CC BY-SA 4.0; Remontees | API metadata |
| [Gare d'Avignon-Centre, façade, Avignon, 2026.jpg](https://commons.wikimedia.org/wiki/File:Gare_d%27Avignon-Centre,_fa%C3%A7ade,_Avignon,_2026.jpg) (Avignon-Centre) | Front, 2026 (caption) | 2026-04-06 | CC BY-SA 4.0; Antimuonium | API metadata |
| [Avignon-Centre train station.jpg](https://commons.wikimedia.org/wiki/File:Avignon-Centre_train_station.jpg) (Avignon-Centre) | Station, 2026 (caption) | 2026-07-22 | CC BY-SA 4.0; Rémih | API metadata |
| [The facade of Gare de Avignon-Centre, 11.08.14.jpg](https://commons.wikimedia.org/wiki/File:The_facade_of_Gare_de_Avignon-Centre,_11.08.14.jpg) (Avignon-Centre) | Front, 2014 (caption) | 2014-08-12 | CC BY-SA 3.0; Liberaler Humanist | API metadata |
| [Gare d'Avignon 1.JPG](https://commons.wikimedia.org/wiki/File:Gare_d%27Avignon_1.JPG) (Avignon-Centre) | Title only, 2015; image not viewed | 2015-05-14 | CC BY-SA 4.0; Marianne Casamance | API metadata |
| [Gare d'Avignon - fontaine quai.JPG](https://commons.wikimedia.org/wiki/File:Gare_d%27Avignon_-_fontaine_quai.JPG) (Avignon-Centre) | Platform with a fountain, 2015 (caption) | 2015-05-14 | CC BY-SA 4.0; Marianne Casamance | API metadata |

Missing:
- Manduel-Redessan: no Commons file for the closed station; no photo of the two platforms [?].
- Jonquières-Saint-Vincent: no photo of the building today; the 2013 pictures are the only ones.
- Beaucaire: no picture of the disused building or of the basement today.
- Graveson-Maillane and Barbentane-Rognonas: no picture of the platforms, the footbridge or the shelters; only the former buildings.
- Tarascon: no picture of the south-branch platforms; the way between platforms is [?].
- Nîmes-Pont-du-Gard: no picture of the footbridge deck from below; no picture of the central tracks without platform from the platform (only the 2025 German photo).
- Avignon-Centre: no close-up of the platform canopies, nor of the public crossing at KP 741.608.
- Grezan: no picture, position unknown.

## 5. Landscape

| KP | Side | What the driver sees | Priority |
|---|---|---|---|
| 26.0 - 25.0 | both | Nîmes west, inside the city: houses and walls at eye level, churches on both sides (A07), the heritage locomotives on the left at KP 25.9 (A02), ground 44 to 52 m NGF | must (locomotives, churches), generated (houses) |
| 25.0 - 22.5 | both | Nîmes outskirts: houses, cemetery, churches; the A9 passes over at KP 22.25 (A14); the Nîmes-Courbessac airport on the left from KP 22.8 | must, motorway, airport simplified |
| 22.5 - 20.5 | both | Airport hangars on the left (KP 23.2); Grézan industrial sheds on the right (KP 21.8); the ground dips to 41 m NGF at KP 20.5 | generated, simplified |
| 20.5 - 16.5 | both | Farmland, orchards and vineyards (OSM areas within 1 km of the line, KP 18 to 20: 53 farmland, 24 orchard, 26 vineyard), Le Vistre culvert at KP 20.7, water tower right at 20.4, level crossings PN 8 (19.6) and PN 4 (16.8) | generated, vegetation |
| 16.5 - 14.0 | both | Manduel-Redessan: houses next to the line; LGV bridge at KP 14.3 (A36); Nîmes-Pont-du-Gard station and its solar canopy on the left; 46 m water tower on the left at KP 14.1 | must (LGV, station), water tower |
| 14.0 - 10.0 | both | Plateau at 58 to 60 m NGF: orchards, vineyards and grass (OSM areas within 1 km: KP 10 to 14, 17 orchard, 11 vineyard, 2 grassland; KP 14 to 16, 44 grass); Jonquières-Saint-Vincent station; water tower right at KP 11.5 | generated, water tower |
| 10.0 - 6.5 | both | Ground falls from 60 m to 38 m NGF, then a dip at KP 7.0 (28 m) under the 130 m bridge (A47); orchards on both sides, a few woods | must (bridge), generated |
| 6.5 - 5.5 | both | Low rise of the ground, 31 m NGF at KP 5.5; orchards and woods (OSM) | generated |
| 5.5 - 4.5 | both | The 300 m tunnel (KP 5.22 to 5.52) under the rise (A50); quarry on the left at KP 4.86 with a large face (A52), 700 m off; cement chimneys of 15 to 25 m on the right at 4.40 and 5.34 | must (tunnel), generated |
| 4.5 - 2.5 | both | 423 m viaduct over a dip at KP 3.8 (A58, ground 7 m NGF); cement works on the right with two 80 m chimneys at KP 2.87 to 2.91 (A62); Beaucaire-Marchandises freight yard at KP 2.9 (A60) | must (viaduct, chimneys), simplified (yard) |
| 2.5 - 0.9 | both | Flat plain at 6 to 18 m NGF; Beaucaire yard and 40-tank farm on the left (KP 1.5); Canal de Ceinture bridge (A65); Beaucaire castle keep and round tower 800 m off on the left (A69); church towers (A68) | must (castle), generated |
| 0.9 - 0.2 | both | Canal du Rhône à Sète on the right, passing under the line at KP 0.90 (A71); Beaucaire station on the right at KP 0.86 (A72); the Rhône crossing: 490 m rail bridge over the river and the Canal de Beaucaire (A75) | must (Rhône), water |
| 0.2 - 0.0 | both | Tarascon approach: King René's castle on the left (A76) and the Collégiale Sainte-Marthe (A77); abattoir and sheds on the right (A79); station excluded | must (castle), generated |
| 762.6 - 759.5 | both | Tarascon: town houses and the ramparts on the left (Porte Saint-Jean, Porte de la Condamine, churches); car parks, school and sports grounds, swimming pools on the right | must, town |
| 759.5 - 756.8 | both | Flat farmland and scrub: farmland, orchards and vineyards on the right, garrigue scrub both sides; traction substation on the left at KP 758.7; D 970 bridges | generated, vegetation |
| 756.8 - 754.0 | both | Canal des Alpines beside the line on the right (culvert at KP 756.9); Montagne de Frigolet on the left (1.1 km) and Tarlivay (1 km); meadows and orchards; two chimneys on the right at KP 754.7 | must, water |
| 754.0 - 751.5 | both | Montagnette foothills: orchards both sides; houses with swimming pools and a pitch on the right; RD 81 bridge at KP 754.2 | must, terrain |
| 751.5 - 749.5 | L | Montagnette hills on the left: Pic Majeur, Vigie Montagnette, Mont des Cigales at 0.6 to 1.2 km; cliffs and bare rock beside the line at KP 750.7 to 749.7; pylons 45 to 60 m on the left at KP 750.6; industrial and retail units on the right from KP 749.7 | must, terrain |
| 749.5 - 746.5 | both | Industrial zone and warehouses on the right (KP 748.7 to 747.7), greenhouses and basins; the Barbentane canal branch on the left at KP 745.2; CD 34 bridge at KP 747.3 | generated, simplified |
| 746.5 - 744.5 | both | Durance: the rail viaduct over the floodplain, river trees, Durance channel at KP 744.8; LGV covered trench under the line at KP 744.55; Canal Puy culvert; pylons 50 to 70 m on both sides | must, the structure and water |
| 744.5 - 742.7 | both | Approach to Avignon: car parks and industrial sheds on the right; housing on both sides; Gigognan road bridge at KP 743.8; Courtine industrial estate on the left at KP 742.9 | must, dense |
| 742.7 - 741.7 | both | Yard and station approach: three track bridges on the axis, pedestrian crossings of the tracks, car parks on the right; water tower on the left at KP 742.1 | generated, dense |
| 741.7 - 741.0 | both | Avignon walls on the left, 100 to 170 m from the axis, towers every 100 to 150 m, 5 m high; Palace of the Popes and cathedral about 1 km away on the left; Saint-Ruf church on the right | must, the walls |

## 6. Photos to take on site

From public places only, never from the tracks.

1. Nîmes-Pont-du-Gard: the footbridge from both ends, both stair blocks, the TER and TGV platforms with one known length in the picture; the glazed waiting boxes; the car park roof.
2. Manduel-Redessan: the two closed platforms from the road crossing PN 4, both ends, with the barrier type of the crossing.
3. Jonquières-Saint-Vincent: the old building from the road, both platforms, the PN 1 crossing with barrier type.
4. Beaucaire: the basement with the concrete shelter, the remaining building from the street, the two platforms.
5. Tarascon: the passenger building from the square, both platforms from the road bridge or the entrance, the glass shelter, the stairs; the bus station.
6. Graveson-Maillane: the former building from the road, whether any platform remains, the road bridge RD 81.
7. Barbentane-Rognonas: the former PLM building from the road, the track end, the road bridge CD 34.
8. Avignon-Centre: the front straight on and from 45 degrees, the clock pediment, the forecourt; the platform canopies and the crossing at KP 741.608 from the public crossing; one arch or column with a person for scale.
9. Pont-du-Gard (Montpellier side): the bypass deck and the classic line below from the road, to check the platform geometry.
10. Grezan: position and what is left, if it exists.
11. The Rhône, Durance and Beaucaire viaducts from below or from the banks, side views; both tunnel mouths.
12. The LGV crossings at Nîmes-Pont-du-Gard and before the Durance; the three level crossings (PN 1, 4, 8).

## 7. Rights

Not legal advice.

| Object | Risk | Proposal |
|---|---|---|
| Avignon-Centre front (1860, Louis-Jules Bouchot) | Low for the design; architect [C Wikipedia], death date and rights [?]; the 2008 photo is public domain [C Commons] | Model it from photos; no logo, plain lettering |
| Tarascon passenger building (date [?]) | [?] | Plain volume |
| Beaucaire, Jonquières and Graveson buildings (19th century) | Low for the design, [?] for any later works | Plain volumes |
| Nîmes-Pont-du-Gard station (2019, AREP design) | Unknown: recent design, architect rights [?] | Plain volumes, no architectural detail, no logo |
| Canopies and footbridge at Nîmes-Pont-du-Gard and Avignon-Centre (recent works) | Unknown: designers [?] | Plain shapes |
| SNCF logo at Avignon-Centre | Trade mark | Do not reproduce |
| Lettering "GARE D'AVIGNON CENTRE", "TARASCON" | Plain text on a building, low | Model as plain relief or leave blank |
| Posters, timetables, shop signs, bus liveries (Tango, liO, Zou) | Third-party works and marks | Invent or leave blank |
| Photos of Commons with CC BY-SA licences | Licence: attribution and share-alike if reused as textures | Use as reference only; no texture from them unless the licence is checked for the final use |

## 8. Gaps and conflicts in the data

- No LiDAR or orthophoto was used: no rail levels, deck heights, platform heights or widths.
- Gradients: SNCF covers only a few hundred metres; the rest is estimated from the ground.
- Curves: the SNCF side disagrees with the track geometry on 26 of 151 records (marked (?)).
- Speed: OSM posts 200 km/h between km 31.9 and 35.5 where SNCF gives 160.
- Platform lengths: SNCF and OSM disagree at Nîmes-Pont-du-Gard (232 / 455 m), Tarascon (453 / 638 m) and Avignon (500 / 1345 m).
- Station buildings from BD TOPO are candidates, not confirmed by a photo.
- Water towers and some bridges: OSM, BD TOPO and SNCF disagree; see the rows concerned.
- Only a few photos were opened; no landmark or bridge photo was searched.

## 9. Sources

- **SNCF open data** (ressources.data.sncf.com, Explore API v2.1), filtered on `code_ligne` 810000 and 830000. Dataset ids: `caracteristique-des-voies-et-declivite` (60 and 180 records), `vitesse-maximale-nominale-sur-ligne`, `liste-des-passages-a-niveau`, `liste-des-passages-souterrains` (no record in range), `liste-des-traversees-de-voie-par-le-public`, `classification-darmement-des-voies`, `particularite-dexploitation-des-voies`, `liste-des-lignes-electrifiees`, `regime-dexploitation-des-lignes`, `mode-de-cantonnement-des-lignes`, `lignes-equipees-de-kvb`, `lignes-equipees-de-liaison-radio-sol-train`, `liste-des-gares` (station list, from the scratchpad copies `gares_810000.json` and `gares_830000.json`).
- **SNCF 2018 copies** (signal.eu.org/~pb/odbl-sncf/, index: signal.eu.org/blog/republication-de-fichiers-opendata-sncf-disparus/): `courbe-des-voies.json` (curves, 122.7 MB, one download, filtered to 9,191 records), `signalisation-permanente.json` (signals, 74.6 MB), `liste-des-tunnels.json` (1 record in range), `liste-des-ponts-rail.json` (bridges, 88 records in range, checked by hand for lengths).
- **OpenStreetMap** via Overpass (overpass-api.de), one query over lat 43.75–43.98, lon 4.30–4.90: rail, abandoned, disused, siding, yard, spur, branch and crossing tags. 3,769 elements; 614 ways and 370 nodes kept within 60 m (ways) or 40 m (nodes) of the two lines, between KP −0.2 and 27.35 (810000) and 740.9 and 762.8 (830000). Speeds, names and tunnel/bridge tags are OSM tags as they stand.
- **Earlier survey** `docs/survey/baillargues-nimes.md` (LiDAR direction of the gradients near Nîmes, cited for the sign only, [E]).
- SNCF open data, `ressources.data.sncf.com`, for lines 810000 and 830000: `liste-des-gares` (station list), `liste-des-quais` (platform list), `liste-des-passerelles`, `liste-des-passages-souterrains`, `liste-des-traversees-de-voie-par-le-public`, `liste-des-passages-a-niveau`, `liste-des-ponts-route`. ODbL or Licence Ouverte, to check per dataset.
- IGN BD TOPO, WFS `data.geopf.fr`, `BDTOPO_V3:batiment`, requested per station box on 28 December 2026. Licence Ouverte 2.0.
- OpenStreetMap through Overpass (`overpass-api.de`), rail features in the section and station names around Manduel, Grezan and Jonquières, 28 December 2026. ODbL.
- French Wikipedia, articles: Gare de Tarascon, Gare de Beaucaire, Gare de Jonquières-Saint-Vincent, Gare de Nîmes-Pont-du-Gard, Gare de Barbentane - Rognonas, Gare d'Avignon-Centre (introduction and rail sections read, the article rail sections were read through the API); Graveson (no station text). CC BY-SA.
- Wikimedia Commons, API: category members for Gare de Tarascon, Gare de Beaucaire, Gare de Jonquières-Saint-Vincent, Gare de Nîmes-Pont-du-Gard, Gare d'Avignon-Centre, Gare de Barbentane-Rognonas; full text search for Gare de Graveson and Gare de Barbentane; `imageinfo` for the files in the table. Photos checked by thumbnail: Gare d'Avignon-Centre.JPG, Graveson-gare voies.jpg, Gare de Tarascon 05.jpg, Platforme TER - Gare de Nîmes-Pont-du-Gard (Redessan, FR30) - 30-11-2023 1.jpg.
- Not used: Structurae, signal.eu.org copies (no rail-bridge or platform data needed here), the Wikipedia articles for Manduel-Redessan and Graveson-Maillane (missing in French Wikipedia; the Wikipedia API returned rate-limit errors on some calls, so a few titles were retried later).
- Object tables: SNCF open data and 2018 copies, OpenStreetMap, IGN BD TOPO and altimetry API (RGE ALTI).
- KP, km, side, L93 and route plane: a script projecting on the SNCF line shapes, calibrated on the SNCF station KPs.
