# SNCF Z 56300 (Régio 2N): references

General dimensions come from the [data sheet](../../../docs/vehicles/z56300.md). No photo or drawing is stored in the project, and none was turned into a texture.

## Drawings

| Link | What it shows |
|---|---|
| [Leaflet of the maker](http://www.horizonemployeur.fr/wordpress/wp-content/uploads/2018/06/bombardier-transportation-Regio-2N-datasheet-fr.pdf), page 3 | **Main reference.** Vector drawings: elevation of each length with the length of every car, lengthwise section, plans of both floors, two cross-sections with their dimensions |

## Photos

All were looked at. The nose, the cab, the bogies and the doors are the same on every Régio 2N, so sets of other regions are used for close views.

| Link | What it shows | Licence |
|---|---|---|
| [Railcolor News, 442Cm](https://railcolornews.com/2019/06/06/fr-red-gio-2n-the-new-lio-livery-for-occitanie/) | **The set of the model**, three views: the whole left side from the rear end, the rear nose, the front car with a raised pantograph | none, for looking only |
| [Objectif Gard](https://www.objectifgard.com/actualites/transport-la-region-devoile-le-premier-ter-regio-2n-aux-couleurs-de-lio-30714.php) | Right side of cars 6 and 5, raised pantograph of car 5 | none |
| [441Cm](https://commons.wikimedia.org/wiki/File:Regio_2N,_liO.jpg) | Rear car and nose from close by: door of the cab, hatches, coupler, bogie | CC BY-SA 4.0 |
| [Two sets in Toulouse](https://commons.wikimedia.org/wiki/File:UM2_de_Z_56300_(Regio2N)_en_livr%C3%A9e_TER_Occitanie_(LiO)_%C3%A0_quai_en_gare_de_Toulouse-Matabiau_%C3%A0_la_voie_5.jpg) | Right side of car 1, headlight | CC BY-SA 4.0 |
| [404Cm near Le Teich](https://commons.wikimedia.org/wiki/File:R%C3%A9gio2N_pr%C3%A8s_du_Teich_par_Cramos.jpg) | Front and left side of a whole set in the sun | CC BY-SA 4.0 |
| [431Cm](https://commons.wikimedia.org/wiki/File:Regio_2N_%C3%A0_Muret.jpg), [426Cm](https://commons.wikimedia.org/wiki/File:Regio_2N_en_gare_de_Muret.jpg) in Muret | Nose, lamps lit, left side of car 1 | CC BY-SA 4.0 |
| [Lille, 2014](https://commons.wikimedia.org/wiki/File:Lille_-_Pr%C3%A9sentation_du_Regio_2N_de_Bombardier_le_22_septembre_2014_en_gare_de_Lille-Flandres_(006).JPG) | **The cab**: 6 from the seat, 7 and 8 both sides, 9 and 10 the right side of the desk and the lever. Also 5 nose, 20 and 68 inside, 40 open doors, 85 lamp, 100 roof from above | CC BY-SA 3.0 |
| Insides of Z 55500: [lower floor](https://commons.wikimedia.org/wiki/File:Salle_basse_Z_55000_TER_PACA.jpg) and the upper floor and gangway of the same series | Seats, ceilings, bellows | CC BY-SA 4.0 |
| [Jouy](https://commons.wikimedia.org/wiki/File:R%C3%A9gio_2N_009L_-_Gare_de_Jouy_-_2015-08-09_-_IMG_-_0226.jpg), [Cherisy](https://commons.wikimedia.org/wiki/File:Regio_2N_(Z_57000),_rame_085R,_Cherisy.jpg), [Innotrans](https://commons.wikimedia.org/wiki/File:Bombardier_OMNEO_Z_55517_Innotrans_2014_2.JPG) | Car with two floors, roof, nose | CC BY-SA 3.0, 4.0, 4.0 |

## Method

The position of the camera was solved for three photos (441Cm, and both views of 442Cm from the rear), from the joints, the windows and the doors, whose places along the train are on the elevation. On the left side of car 6 the solution holds within one pixel for the best photo. Heights, doors, windows, hatches, bands of the livery and the outline of the nose were then read on the photos in millimetres, and the model was rendered from the same three cameras beside them.

The elevation and the lengthwise section of the leaflet disagree on heights, by up to 35 cm for the windows over the bogies: the photos decided, and agree with the section within 5 cm.

| Value | mm | Status |
|---|---|---|
| Cross-section of the body | see `SECTION` in `dimensions.py` | read on the vector drawing |
| Windows: lower floor, upper floor, over the bogies | 1,080 to 1,925, 3,010 to 3,770, 1,790 to 2,620 | measured on photos |
| Pitch of the windows | 1,744 | drawing and photos agree |
| Door leaves | 610 to 2,960 high, 905 wide each | measured |
| Nose: middle line, seams, lamps, windscreen | see `dimensions.py` and `nose.py` | line read on the section, outlines measured on a photo, about 10 cm |
| Windows of the right side of car 1 | see `cars.py` | read on the section and on one photo |
| Right side of cars 2 to 5 | the left one turned by half a turn | from the plans of the leaflet, seen on one photo for car 5 |
| Cab: desk, panels, monitors, cabinets | see `cab_frame.py` | measured on the photo from the seat, whose scale comes from an A4 sheet; about 5 cm |
| Cab: wall behind the seat, its door, the passage behind it, heaters, pedals | see `cab_room.py` | **estimated**: no photo found |
| Roof equipment | see `roof.py` | places read on the photos, shapes simplified |
| Bogies | see `running_gear.py` | general shape from the drawing and the photos, parts estimated |

## Departures from the real one

- No logo. The large letters of the livery are replaced by a ring and a red disc of our own. The red under the headlights is that of 442Cm: other sets have it in blue.
- Headlights and tail lights share one lamp, as on the real train: a red disc with a ring of small lenses around it.
- The coupler is drawn in by 24 cm, as it looks on a train that runs alone. Two sets coupled together would show a gap.
- Both pantographs are modelled, on cars 3 and 5, and only that of car 3 goes up.
- The signs engraved beside the controls are replaced by short French words, for the few that can be read. The others have none.
- The speed is a needle on the screen, with the line of the speed control below the dial: the real screen draws both.
- The saloons follow the photos of other regions, since none was found of an Occitanie set: see "Saloons". The driver's seat is that of the Z 27500.
- The wiper keeps clear of the most curved part of the glass, so it stands up to 5 cm off the glass at its sides.
- Wear: a recent train that goes through the washer. Little on the sides, dirt on the roof, in the joints, on the skirts and on the bogies. The set of the reference photos was new, so how dirty it is was chosen, not read.
- The emergency button, the yellow button, the knob of the brake and the joystick of the horn stand 3 to 5 cm from where they were measured, so that they clear the edge of the desk and each other.
- The tray in front of the driver is empty, as the user wants it. On the photo it holds a sheet.

## Livery

Silver grey sides, darker foot, red band that steps down under the upper windows and covers the sides of the nose, dark grey mask around the windscreen, navy doors on both end cars, red doors on cars 3 and 5.

## Saloons

Places from the plans and the section of the leaflet ("Régional", 2+2), moved onto the windows and the joints of our model. No photo of the inside of a Z 56300 was found: colours and shapes are those of the nearest sisters, above all the Z 56500 of Pays de la Loire (plum cloth with pale branches, red leather head rests).

| Source | What it shows | Licence |
|---|---|---|
| Z 56500, set 511L: [upper room](https://commons.wikimedia.org/wiki/File:Int%C3%A9rieur_Classe_1_R%C3%A9gio2N_Pays_de_la_Loire_Z_56500_(octobre_2022).JPG), [towards the doors](https://commons.wikimedia.org/wiki/File:Int%C3%A9rieur_Classe_1_R%C3%A9gio2N_Pays_de_la_Loire_Z_56500_(2022)_1.JPG), [gangway and stairs](https://commons.wikimedia.org/wiki/File:Int%C3%A9rieur_Classe_1_R%C3%A9gio2N_Pays_de_la_Loire_Z_56500_(2022)_2.JPG) | **Main reference**: colours, seats, casing of the racks, ceiling, rails | CC BY-SA 4.0 |
| Z 55500: lower floor, upper floor, gangway (links above), [near the doors](https://commons.wikimedia.org/wiki/File:Int%C3%A9rieur_d%27une_voiture_%C3%A0_proximit%C3%A9_d%27une_zone_avec_des_portes_d%27un_Z_55500_TER_Centre-Val-de-Loire.jpg) | Backs of the seats, luggage shelves, bellows, screens | CC BY-SA 4.0 |
| Z 57000: [stairs of the doors](https://commons.wikimedia.org/wiki/File:Strapontin_et_escalier_de_Regio_2N_francilien.jpg), [the same](https://commons.wikimedia.org/wiki/File:Int%C3%A9rieur_Rame_Regio_2N_Gare_Paris_Montparnasse_-_Paris_XV_(FR75)_-_2023-02-18_-_1.jpg), [top of the stairs](https://commons.wikimedia.org/wiki/File:Z_57000_IdF,_%C3%A9tage,_disposition_des_si%C3%A8ges_%C3%A0_l%27extr%C3%A9mit%C3%A9_du_compartiment_et_position_de_l%27escalier_2.jpg) | Steps, handrails, folding seats | CC BY-SA 4.0 |
| Z 56600: [vestibule](https://commons.wikimedia.org/wiki/File:Z_56600_Normandie_vestibule.jpg) | Folding seats against the screens | CC BY-SA 4.0 |

Confirmed by the plans: two seats on each side of a 60 cm aisle, stairs on opposite sides at both ends of a car, those of car 6 at the joint (right) and at the doors (left), toilets on the left of car 1, folding seats.

**Estimated**: every height of the racks and ceilings, the straight stairs (the real ones turn at the top), the room behind the cab, the tables between the rows face to face, the texts of the screens. **Left out**: the toilets of cars 3 and 5, since the outside has a window on both sides there; the benches of three seats at the end of the upper rooms. The lower window beside the stairs of car 6 is blind.

## Moving parts of the outside

In the axes of the engine: x to the left, y up, z to the front.

| Node | Movement |
|---|---|
| `door_<car>[_<door>]_<side>_<front or rear>` | 75 mm outwards, then 880 mm along the car, away from the other leaf. On cars 3 and 5 the two leaves between the doors then stand 50 mm apart, as on photo 40 of Lille |
| `pantograph_3_lower_arm`, `_upper_arm`, `_head` | around x: see `raised_angles` in `running_gear.py`. Strips at 4.195 m when lowered |
| `wiper_1`, `wiper_6` | 72 degrees around the axis that stands on the glass |

## For the engine

- The third car raises its pantograph whatever the direction of travel.

## Moving parts of the cab

Written by `cab_parts.py`, in the same axes. Every control that the photos show is a node of its own. `Unused` moves and clicks without any effect. Those with `-` under "Stands for" have no value in the game, and are not in `cab.ron`.

The photos are of a set for another region, that runs under 25 kV as well: the handle with the sign of the circuit breaker and the one of the pantograph are supposed to be the same here. There is no clock on the desk, only the time in the corner of a screen, and no KVB data panel.

| Node | Stands for | Movement | Values | Notes |
|---|---|---|---|---|
| `lever_power` | PowerLever | Rotation(axis: (1, 0, 0), start_degrees: -26, end_degrees: 26) |  | round knob in its slot, T and F on its plate: traction forwards, electric brake backwards; the angles are estimated |
| `lever_brake` | BrakeLever | Rotation(axis: (0, 1, 0), start_degrees: 50, end_degrees: -50) |  | large knob on the right of the lever; that it is the one of the air brake, and its angles, are estimated |
| `lever_reverser` | Reverser | Rotation(axis: (0, 1, 0), start_degrees: 40, end_degrees: -40) |  | first of both black knobs on the right of the tray; which one is estimated |
| `button_horn` | Horn | Rotation(axis: (1, 0, 0), start_degrees: -14, end_degrees: 14) |  | joystick with the two horn signs: low towards the driver, high forwards |
| `button_emergency_brake` | EmergencyBrake | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.01) |  | red button on the left of the desk |
| `button_acknowledge` | Acknowledge | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.005) |  | yellow button on the right, with the sign of a signal |
| `button_acknowledge_left` | Acknowledge | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.005) |  | the same on the left, with the same sign |
| `button_doors_left` | LeftDoors | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | lit yellow button of the left column; that it opens the doors is estimated |
| `button_doors_right` | RightDoors | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | lit button between both arrows, on the right of the desk; that it opens the doors is estimated |
| `switch_pantograph` | Pantograph | Rotation(axis: (0, 1, 0), start_degrees: 40, end_degrees: -40) |  | turning handle with the signs of a pantograph, raised, lowered and emergency |
| `switch_line_breaker` | LineBreaker | Rotation(axis: (0, 1, 0), start_degrees: 40, end_degrees: -40) |  | turning handle with the sign of a circuit breaker |
| `switch_headlights` | Headlights | Rotation(axis: (-1, 0, 0), start_degrees: 10, end_degrees: -10) |  | flap in its square plate, with the sign of a lamp |
| `switch_cab_light` | CabLight | Rotation(axis: (0.8282, -0.225, -0.5133), start_degrees: 40, end_degrees: -40) |  | on the cabinet, with the sign of a ceiling lamp |
| `switch_wipers` | Wipers | Rotation(axis: (0.798, 0.3746, -0.4721), start_degrees: 60, end_degrees: -60) |  | 0, intermittent, slow and fast, with the sign of the wiper |
| `needle_speed` | Speed | Rotation(axis: (0, 0.3746, -0.9272), start_degrees: 0, end_degrees: -280) | 0 to 200 | drawn by the screen on the real train; a needle here |
| `needle_set_speed` | SetSpeed | Rotation(axis: (0, 0.3746, -0.9272), start_degrees: 0, end_degrees: -280) | 0 to 200 | mark on the edge of the dial |
| `needle_brake_cylinder` | BrakeCylinderPressure | Rotation(axis: (0.798, 0.3746, -0.4721), start_degrees: 0, end_degrees: -270) | 0 to 6 | upper gauge |
| `needle_brake_pipe` | BrakePipePressure | Rotation(axis: (0.798, 0.3746, -0.4721), start_degrees: 0, end_degrees: -270) | 0 to 12 | lower gauge, white needle |
| `needle_main_reservoir` | MainReservoirPressure | Rotation(axis: (0.798, 0.3746, -0.4721), start_degrees: 0, end_degrees: -270) | 0 to 12 | lower gauge, red needle |
| `lamp_line_breaker` | LineBreakerLamp | None |  | its square is estimated |
| `lamp_emergency_brake` | EmergencyBrakeLamp | None |  | red square FU, read on the photo |
| `lamp_wheel_slide` | WheelSlideLamp | None |  | its square is estimated |
| `lamp_doors` | DoorsLamp | None |  | its square is estimated |
| `lamp_signal` | ClosedSignalLamp | None |  | its square is estimated |
| `screen_information` | InformationScreen | None |  | 211 x 158 mm |
| `screen_kvb` | KvbScreen | None |  | 112 x 25 mm, under the dial: on the real train both share one screen |
| `lamp_kvb_speed` | KvbSpeedLamp | None |  | right of the line of the speed control |
| `lamp_kvb_brake` | KvbBrakeLamp | None |  | right of the line of the speed control |
| `lamp_kvb_ground` | KvbGroundLamp | None |  | right of the line of the speed control |
| `lamp_kvb_train` | KvbTrainLamp | None |  | right of the line of the speed control |
| `button_kvb_pass` | PassClosedSignal | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.0025) |  | a key of the screen on the real train |
| `lamp_kvb_pass` | KvbPassLamp | None |  | face of this button; it moves with it |
| `screen_dmi` | - | None |  | 204 x 150 mm: the dial, with the line of the speed control below |
| `screen_train` | - | None |  | 211 x 158 mm: state of the train |
| `screen_radio` | - | None |  | 80 x 84 mm |
| `screen_monitor_high` | - | None |  | 300 x 225 mm: cameras, upper monitor |
| `screen_monitor_low` | - | None |  | 260 x 195 mm: cameras of the doors, lower monitor |
| `button_set_speed_up` | SetSpeedUp | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | top key of the set speed; its sign cannot be read |
| `button_set_speed_left` | Unused(title: "Set speed") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | second row; its sign cannot be read |
| `button_set_speed_right` | Unused(title: "Set speed") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | second row; its sign cannot be read |
| `button_set_speed` | Unused(title: "Set speed") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | lit orange key: set speed on |
| `button_set_speed_down` | SetSpeedDown | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | its sign cannot be read |
| `button_set_speed_off` | Unused(title: "Set speed") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | its sign cannot be read |
| `button_sanding` | Control("sanding") | Rotation(axis: (-1, 0, 0), start_degrees: 16, end_degrees: -16) |  | small lever with the sign of a wheel on sand |
| `button_doors_row_1` | Unused(title: "Doors") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | row of five under the left screen, each with a sign of a door: black |
| `button_doors_row_2` | Unused(title: "Doors") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | row of five under the left screen, each with a sign of a door: white, lit |
| `button_doors_row_3` | Unused(title: "Doors") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | row of five under the left screen, each with a sign of a door: red |
| `button_doors_row_4` | Unused(title: "Doors") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | row of five under the left screen, each with a sign of a door: white |
| `button_doors_row_5` | Unused(title: "Doors") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | row of five under the left screen, each with a sign of a door: black |
| `switch_right_of_tray` | Unused() | Rotation(axis: (0, 1, 0), start_degrees: 40, end_degrees: -40) |  | second knob on the right of the tray; its sign cannot be read |
| `button_pantograph_lower` | Unused(title: "Pantograph") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | blue button with the sign of a pantograph |
| `button_arrow_left` | Unused() | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | arrow to the left, beside the button of the doors |
| `button_arrow_right` | Unused() | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | arrow to the right, beside the button of the doors |
| `button_lip_1` | Unused() | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | near the edge, on the left; its sign cannot be read |
| `button_headlight_flash` | Unused(title: "Flash the headlights") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | near the edge, with the signs of two headlights |
| `button_side_white` | Unused() | Translation(axis: (-0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | lit white button without a sign |
| `switch_zlicdu` | Unused(places: 4) | Rotation(axis: (0.798, 0.3746, -0.4721), start_degrees: 50, end_degrees: -95) |  | I, II, III, IV, marked Z(LI)CDU |
| `button_side_blue` | Unused() | Translation(axis: (-0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | lit blue button; its sign cannot be read |
| `switch_test` | Unused(title: "Test") | Rotation(axis: (0.798, 0.3746, -0.4721), start_degrees: 40, end_degrees: -40) |  | marked TEST, with a sign that cannot be read |
| `button_side_train` | Unused() | Translation(axis: (-0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | white button with the sign of a train |
| `switch_desk_light` | Unused(title: "Light of the instruments") | Rotation(axis: (0.798, 0.3746, -0.4721), start_degrees: 40, end_degrees: -40) |  | signs of a lamp and of a gauge: light of the instruments |
| `switch_window_heating` | Unused(title: "Heated windscreen", places: 3) | Rotation(axis: (0.798, 0.3746, -0.4721), start_degrees: 40, end_degrees: -50) |  | 0, min, I, with the sign of heating wires |
| `handset_radio` | Unused(title: "Radio handset") | Translation(axis: (-0.798, 0.3746, -0.4721), start_metres: 0, end_metres: 0.08) |  | telephone of the radio, lifted from its cradle; the travel is estimated |
| `button_radio_1` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S1 of the radio |
| `button_radio_2` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S2 of the radio |
| `button_radio_3` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S3 of the radio |
| `button_radio_4` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S4 of the radio |
| `button_radio_5` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S5 of the radio |
| `button_radio_6` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S6 of the radio |
| `button_radio_7` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S7 of the radio |
| `button_radio_8` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S8 of the radio |
| `button_radio_9` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S9 of the radio |
| `button_radio_10` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S10 of the radio |
| `button_radio_11` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S11 of the radio |
| `button_radio_12` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S12 of the radio |
| `button_radio_13` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S13 of the radio |
| `button_radio_14` | Unused(title: "Radio") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.001) |  | key S14 of the radio |
| `button_radio_alarm` | Unused(title: "Radio alarm") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | amber button over the radio |
| `button_side_left_white` | Unused() | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | lit white button, top of the first column |
| `button_side_left_red_lit` | Unused(title: "Doors") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | lit red button with an arrow and the sign of a door |
| `button_side_left_black` | Unused() | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | black button, between both columns |
| `button_side_left_yellow` | Unused() | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | top of the second column |
| `button_side_left_red` | Unused(title: "Doors") | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | red button under the sign of a door |
| `button_side_left_yellow_low` | Unused() | Translation(axis: (0.798, -0.3746, 0.4721), start_metres: 0, end_metres: 0.004) |  | bottom of the second column; its sign cannot be read |
| `button_screen_left_black` | Unused() | Translation(axis: (0.4264, -0.3746, 0.8233), start_metres: 0, end_metres: 0.004) |  | beside the left screen; its sign cannot be read |
| `button_screen_left_white` | Unused() | Translation(axis: (0.4264, -0.3746, 0.8233), start_metres: 0, end_metres: 0.004) |  | beside the left screen; its sign cannot be read |
| `button_screen_right_red` | Unused() | Translation(axis: (-0.4264, -0.3746, 0.8233), start_metres: 0, end_metres: 0.004) |  | beside the right screen; its sign cannot be read |
| `switch_dmi_brightness` | Unused(title: "Middle screen", places: 6) | Rotation(axis: (0, 0.3746, -0.9272), start_degrees: 130, end_degrees: -130) |  | knob on its scale, on the right of the middle screen; its use is estimated |
| `button_dmi_top_1` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 1 of the top row of the middle screen |
| `button_dmi_top_2` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 2 of the top row of the middle screen |
| `button_dmi_top_3` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 3 of the top row of the middle screen |
| `button_dmi_top_4` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 4 of the top row of the middle screen |
| `button_dmi_top_5` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 5 of the top row of the middle screen |
| `button_dmi_top_6` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 6 of the top row of the middle screen |
| `button_dmi_top_7` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 7 of the top row of the middle screen |
| `button_dmi_top_8` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 8 of the top row of the middle screen |
| `button_dmi_top_9` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 9 of the top row of the middle screen |
| `button_dmi_top_10` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 10 of the top row of the middle screen |
| `button_dmi_bottom_1` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 1 of the bottom row of the middle screen |
| `button_dmi_bottom_2` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 2 of the bottom row of the middle screen |
| `button_dmi_bottom_3` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 3 of the bottom row of the middle screen |
| `button_dmi_bottom_4` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 4 of the bottom row of the middle screen |
| `button_dmi_bottom_5` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 5 of the bottom row of the middle screen |
| `button_dmi_bottom_6` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 6 of the bottom row of the middle screen |
| `button_dmi_bottom_7` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 7 of the bottom row of the middle screen |
| `button_dmi_bottom_8` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 8 of the bottom row of the middle screen |
| `button_dmi_bottom_9` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 9 of the bottom row of the middle screen |
| `button_dmi_bottom_10` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 10 of the bottom row of the middle screen |
| `button_dmi_left_1` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 1 of the left column of the middle screen |
| `button_dmi_left_2` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 2 of the left column of the middle screen |
| `button_dmi_left_3` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 3 of the left column of the middle screen |
| `button_dmi_left_4` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 4 of the left column of the middle screen |
| `button_dmi_left_5` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 5 of the left column of the middle screen |
| `button_dmi_left_6` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 6 of the left column of the middle screen |
| `button_dmi_right_1` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 1 of the right column of the middle screen |
| `button_dmi_right_2` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 2 of the right column of the middle screen |
| `button_dmi_right_3` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 3 of the right column of the middle screen |
| `button_dmi_right_4` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 4 of the right column of the middle screen |
| `button_dmi_right_5` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 5 of the right column of the middle screen |
| `button_dmi_right_6` | Unused(title: "Middle screen") | Translation(axis: (0, -0.3746, 0.9272), start_metres: 0, end_metres: 0.001) |  | key 6 of the right column of the middle screen |
| `button_monitor_high_1` | Unused(title: "Upper monitor") | Translation(axis: (0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.001) |  | key 1 of the high monitor: F, return, more, less, light |
| `button_monitor_high_2` | Unused(title: "Upper monitor") | Translation(axis: (0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.001) |  | key 2 of the high monitor: F, return, more, less, light |
| `button_monitor_high_3` | Unused(title: "Upper monitor") | Translation(axis: (0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.001) |  | key 3 of the high monitor: F, return, more, less, light |
| `button_monitor_high_4` | Unused(title: "Upper monitor") | Translation(axis: (0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.001) |  | key 4 of the high monitor: F, return, more, less, light |
| `button_monitor_high_5` | Unused(title: "Upper monitor") | Translation(axis: (0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.001) |  | key 5 of the high monitor: F, return, more, less, light |
| `button_monitor_low_1` | Unused(title: "Lower monitor") | Translation(axis: (0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.001) |  | key 1 of the low monitor: F, return, more, less, light |
| `button_monitor_low_2` | Unused(title: "Lower monitor") | Translation(axis: (0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.001) |  | key 2 of the low monitor: F, return, more, less, light |
| `button_monitor_low_3` | Unused(title: "Lower monitor") | Translation(axis: (0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.001) |  | key 3 of the low monitor: F, return, more, less, light |
| `button_monitor_low_4` | Unused(title: "Lower monitor") | Translation(axis: (0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.001) |  | key 4 of the low monitor: F, return, more, less, light |
| `button_monitor_low_5` | Unused(title: "Lower monitor") | Translation(axis: (0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.001) |  | key 5 of the low monitor: F, return, more, less, light |
| `switch_corner_left_1` | Unused() | Rotation(axis: (-0.5199, 0.5736, -0.633), start_degrees: 40, end_degrees: -40) |  | knob 1 of the plate on the left; its sign cannot be read |
| `switch_corner_left_2` | Unused() | Rotation(axis: (-0.5199, 0.5736, -0.633), start_degrees: 40, end_degrees: -40) |  | knob 2 of the plate on the left; its sign cannot be read |
| `switch_corner_left_3` | Unused() | Rotation(axis: (-0.5199, 0.5736, -0.633), start_degrees: 40, end_degrees: -40) |  | knob 3 of the plate on the left; its sign cannot be read |
| `switch_corner_right_1` | Unused() | Rotation(axis: (0.5199, 0.5736, -0.633), start_degrees: 40, end_degrees: -40) |  | knob 1 of the plate on the right; its sign cannot be read |
| `switch_corner_right_2` | Unused() | Rotation(axis: (0.5199, 0.5736, -0.633), start_degrees: 40, end_degrees: -40) |  | knob 2 of the plate on the right; its sign cannot be read |
| `switch_corner_right_3` | Unused() | Rotation(axis: (0.5199, 0.5736, -0.633), start_degrees: 40, end_degrees: -40) |  | knob 3 of the plate on the right; its sign cannot be read |
| `button_overhead_red` | Unused(title: "Pantograph") | Translation(axis: (-0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.004) |  | large red button under the sign of a crossed pantograph |
| `switch_sos_radio` | Unused(title: "SOS radio") | Rotation(axis: (0.8282, -0.225, -0.5133), start_degrees: 40, end_degrees: -40) |  | on a white square, marked SOS RADIO; read with difficulty |
| `switch_overhead_2` | Unused() | Rotation(axis: (0.8282, -0.225, -0.5133), start_degrees: 40, end_degrees: -40) |  | on a white square; its sign cannot be read |
| `switch_overhead_3` | Unused() | Rotation(axis: (0.8282, -0.225, -0.5133), start_degrees: 40, end_degrees: -40) |  | in the middle of the upper plate; its sign cannot be read |
| `switch_overhead_4` | Unused() | Rotation(axis: (0.8282, -0.225, -0.5133), start_degrees: 40, end_degrees: -40) |  | top left of the lower plate; its sign cannot be read |
| `button_overhead_microphone` | Unused(title: "Microphone") | Translation(axis: (-0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.004) |  | red button under the sign of a microphone |
| `button_overhead_test` | LampTest | Translation(axis: (-0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.004) |  | white button marked TEST CAB SIGN |
| `button_overhead_yellow` | Unused() | Translation(axis: (-0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.004) |  | its sign cannot be read |
| `button_overhead_red_2` | Unused() | Translation(axis: (-0.8282, 0.225, 0.5133), start_metres: 0, end_metres: 0.004) |  | its sign cannot be read |
| `switch_overhead_volume` | Unused() | Rotation(axis: (0.8282, -0.225, -0.5133), start_degrees: 40, end_degrees: -40) |  | knob under an arc, with the sign of a gauge; its use is estimated |
| `switch_overhead_light` | Unused(title: "Overhead light") | Rotation(axis: (0.8282, -0.225, -0.5133), start_degrees: 40, end_degrees: -40) |  | knob under an arc, with the sign of a lamp |
| `pedal_vigilance` | Control("vigilance") | Rotation(axis: (1, 0, 0), start_degrees: 0, end_degrees: 8) |  | left pedal seen from the seat; its use and its angle are estimated |
| `pedal_horn` | Unused(title: "Horn pedal") | Rotation(axis: (1, 0, 0), start_degrees: 0, end_degrees: 8) |  | the maker names a pedal of the horn; its place and its angle are estimated |
