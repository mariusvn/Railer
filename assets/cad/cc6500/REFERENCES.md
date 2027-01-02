# SNCF CC 6500, CC 6530: references

General dimensions come from the [data sheet](../../../docs/vehicles/cc6500.md). No photo or drawing is stored in the project, and none was turned into a texture.

## Photos and drawings

All were looked at.

| Link | What it shows | Licence |
|---|---|---|
| [EPFL, sheet 8.7.65](https://documents.epfl.ch/groups/t/tr/traction/www/documents/Fich0765.pdf) | Type drawing with its dimensions, side and front; curves of effort and of brake | none, for looking only |
| [DocRail, CC 6501 to 6574](https://docrail.fr/les-cc-6501-a-6574-les-plus-belles-de-toutes/) | **Longitudinal section to scale of one end**: nose, cab, desk, bogie, pantograph. Bogies, motor, air intakes, desk from close by, technical text | none |
| [DocRail, CC 6501 to 6538](https://docrail.fr/les-cc6500-identification-des-sous-series-les-cc-6501-a-6538/) | The same batch: true side view of a cab end, front of CC 6503, roofs from above, steps, buffers, desk and wall of the cab of CC 6530 | none |
| [DocRail, CC 6539 to 6559](https://docrail.fr/les-cc6500-identification-des-sous-series-les-cc-6539-a-6559/) | Elevation in colours with the same underframe, roofs from above | none |
| [DocRail, CC 6560 to 6574](https://docrail.fr/les-cc6500-identification-des-sous-series-les-cc-6560-a-6574/) | True side view, pantograph, vent, corridor of the machine room, left of the desk with its pipes and pedal, loudspeakers | none |
| CC 6530 at Paris in 2013: [right](https://commons.wikimedia.org/wiki/File:CC-6530_Paris-Lyon_sept_2013-b.jpg), [left](https://commons.wikimedia.org/wiki/File:CC-6530_Paris-Lyon_sept_2013.jpg) | The locomotive and the livery of the model | CC BY-SA 4.0 |
| CC 6530: [front](https://commons.wikimedia.org/wiki/File:CC_6530_(9772761856).jpg), [side](https://commons.wikimedia.org/wiki/File:CAHORS_(9772541891).jpg), [desk](https://commons.wikimedia.org/wiki/File:CABINE_DE_CONDUITE_(9772328311).jpg) | Front, louvres and number, desk | CC BY 2.0 |
| [CC 6530 in 2004](https://commons.wikimedia.org/wiki/File:CC_6530_sur_le_pont_tournant_de_la_rotonde_de_Chamb%C3%A9ry_(2004).jpg) | Its whole right side from straight on: vent, bare bar, scoops, box between the bogies | CC BY-SA 4.0 |
| [CC 6558, desk in 2024](https://commons.wikimedia.org/wiki/File:Pupitre_de_conduite_CC_6558_APMFS_(avril_2024).JPG) | The whole desk from above with its lamps lit: **names of the tumblers**, scale of the wheel, signs PH1 to PH6, speed recorder and its clock | CC BY-SA 4.0 |
| [CC 6575, cab](https://commons.wikimedia.org/wiki/Category:SNCF_Class_CC_6500,_Int%C3%A9rieur) | The same cab: desk from above and from the right, radio, seat, blinds, doors, corridor | CC BY-SA 3.0 |

## Dimensions

**Method.** The longitudinal section was laid under a grid of millimetres, set by the 3,216 mm between the outer axles and the 1,470 mm of the platform. The buffers then fall on the length over buffers within 10 mm. Then the cameras of four photos were solved from points of the section: the front of CC 6503, a true side view of a cab end, and both sides of CC 6530. The photos gave what the section does not show, widths, livery, grilles. The model was drawn again from the same cameras and laid over the photos: windows, arrow, scoops, lamps and roof fall within 2 to 4 pixels, which is 10 to 30 mm.

| Value | mm | Status |
|---|---|---|
| Profile of the nose, windscreens, visor, cab and desk | see `dimensions.py` and `cab_frame.py` | measured on the section |
| Taper of the cabs | 86 on each side, from the joint of the cab to the headstock | measured on the front photo |
| V of the front | 0.112 for each millimetre of width | measured on the photo of CC 6530, within 3 pixels |
| Roof: edge, slope, last facet | 3,642 high, 0.536, 70 wide | measured on two photos, 40 to 60 mm lower than on the section |
| Livery, louvre, scoops, handrails, steps | see `dimensions.py` | measured on the side view |
| Bogie: beam, springs, axle boxes, brackets | see `bogies.py` | measured on the section, depth estimated from the photos |
| Vent of the roof | 4,480 long, longer towards cab 2 | measured on the photo of 2004, width estimated |
| Pantograph AM 18 B | arms of 1,482 and 2,090, head of 1,960 | read on the section, head confirmed |
| Widths of the desk and its panels | 965 for the four panels | estimated from the size of the gauges |
| Rear wall of the cab: door, cupboard, hand brake, extinguisher | see `cab_room.py` | **estimated**: no photo shows it whole |
| Machine room behind its door | see `cab_room.py` | after the photos of CC 6560 and CC 6575, only what the window shows |

## Departures from the real one

- The round plate of the nose has no monogram, and the sides have no coat of arms. "SNCF" and the number are plain letters.
- "NIMES" is painted as the home depot. CC 6530 belonged to Paris and then to Vénissieux. 116 t instead of 115 on the side.
- Both cabs are the same: the hand brake is only in cab 1 on the real one.
- The meters of the motors follow the effort.
- The lid of the console is shorter, lower and flatter than measured at first: its head stays just below the meters from the seat, as on the photo of CC 6558.
- No booklet, form or sheet lies on the desk: the lid of the console and the rack are empty.

## Controls of the desk

Every control that the photos show is a node of its own. `Unused` moves and clicks without any effect. Those that the game has no value for have `-` under "Stands for" in the table below, and are not in `cab.ron`.

- **Tumblers**: two rows of nine, read on CC 6558. Upper row: DISJONCTEUR, ENCLENCH. D.J., COMPRESSEUR AUTO. and DIRECT, closed place, CHAUFFAGE, VITRE CHAUFFANTE, DEMARRAGE SERIE, closed place. Lower row: sign of a lamp, sign of a lamp with a word that ends in INE (CABINE, estimated), PUPITRE, FANAL GAUCHE, FANAL DROIT, PROJECTEURS (two joined), ANNUL. ALARME VA, ESSAI VA. On is up. The strip of CC 6530 has the same places, its labels cannot be read.
- **Box of lamps**: twelve signs, from the drawing "Lampes de signalisation en cabine" of [DocRail](https://docrail.fr/les-cc-6501-a-6574-les-plus-belles-de-toutes/). It has no lamp for the doors nor for the emergency brake: `lamp_doors` and `lamp_emergency_brake` of the first version are gone. Meaning of the spiral, of CB and of the violet sign: estimated.
- **Scale of the wheel**: PR, +, STOP, -, 0, P, -, STOP, +, FR, one mark every 10 degrees, measured on CC 6558 within 2 degrees.
- **Wipers**: selector EV-LV, buttons EV and LV and flow valve are on the radio box, read on CC 6575 and on DocRail. `switch_wipers` is the flow valve.
- **Estimated**: both push buttons of the front edge (no readable label), the knob in the corner of the desk, the lock at the end of the strip, the order of the places of the brake valve, and the numbers on the disc of the repeater.
- **Still one piece**: the keys of the radio, printed, and its handset.

## Moving parts

Written by `cab_parts.py`, in the axes of the engine: x to the left, y up, z to the front.

| Node | Stands for | Movement | Values | Notes |
|---|---|---|---|---|
| `wheel_power` | PowerLever | Rotation(axis: (0, 0.9744, -0.225), start_degrees: 45, end_degrees: -45) |  | traction wheel: its green index goes to PR on the left for the traction, to FR on the right for the rheostatic brake. One mark every 10 degrees: PR + STOP - 0 P - STOP + FR. Its middle is between 0 and P. The real one springs back to its stops and moves the camshaft notch by notch: here the place of the wheel is the effort |
| `lever_reverser` | Reverser | Rotation(axis: (0, 0.9744, -0.225), start_degrees: -20, end_degrees: 20) |  | small lever on the left of the console, forward, neutral, backward |
| `lever_shunt` | Control("field_weakening") | Rotation(axis: (0, 0.9744, -0.225), start_degrees: 0, end_degrees: 60) |  | weakening of the field, eight notches |
| `lever_brake` | BrakeLever | Rotation(axis: (1, 0, 0), start_degrees: -18, end_degrees: 18) |  | lever of the PBL 2 valve: release forwards, application backwards, as on its plates; angles estimated |
| `lever_direct_brake` | Control("direct_brake") | Rotation(axis: (1, 0, 0), start_degrees: -14, end_degrees: 14) |  | brake of the locomotive alone |
| `button_emergency_brake` | EmergencyBrake | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.012) |  | red mushroom of the emergency application |
| `button_horn` | Horn | Rotation(axis: (1, 0, 0), start_degrees: -12, end_degrees: 12) |  | lever on the right table: low towards the driver, high forwards, directions estimated |
| `button_acknowledge` | Acknowledge | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.005) |  | yellow button BP(AC)SF |
| `switch_pantograph` | Pantograph | Rotation(axis: (0, 1, 0), start_degrees: -70, end_degrees: 0) |  | removable handle Z-PT: 0, front, rear, both. Only the rear one goes up |
| `switch_line_breaker` | LineBreaker | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | DISJONCTEUR |
| `switch_line_breaker_close` | Control("line_breaker_close") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | ENCLENCH. D.J., held until the breaker closes, springs back |
| `switch_compressor_auto` | ControlAt(name: "compressor", place: 1) | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | COMPRESSEUR AUTO. |
| `switch_compressor_direct` | ControlAt(name: "compressor", place: 2) | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | COMPRESSEUR DIRECT |
| `switch_heating` | Unused(title: "Heating") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | CHAUFFAGE |
| `switch_heated_windscreen` | Unused(title: "Heated windscreen") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | VITRE CHAUFFANTE |
| `switch_series_start` | Control("series_start") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | DEMARRAGE SERIE |
| `switch_gauge_light` | Unused(title: "Light of the instruments") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | only the sign of a lamp: lamps of the instruments, estimated |
| `switch_cab_light` | CabLight | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | sign of a lamp, then a word that ends in INE: CABINE, estimated |
| `switch_desk_light` | Unused(title: "Desk light") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | PUPITRE |
| `switch_front_lamp_left` | Unused(title: "Left front lamp") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | FANAL GAUCHE |
| `switch_front_lamp_right` | Unused(title: "Right front lamp") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | FANAL DROIT |
| `switch_headlights` | Headlights | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | PROJECTEURS, two tumblers joined by a bar |
| `button_vigilance_alarm_off` | Unused(title: "Cancel the vigilance alarm") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | ANNUL. ALARME VA, a tumbler |
| `button_vigilance_test` | Control("vigilance_test") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | ESSAI VA, a tumbler |
| `switch_desk_key` | Unused(title: "Desk key") | Rotation(axis: (0, 0.5838, -0.8119), start_degrees: 0, end_degrees: -90) |  | lock at the right end of the strip, no label: key of the desk, estimated |
| `switch_wipers` | Wipers | Rotation(axis: (0.2055, 0.4067, -0.8901), start_degrees: 0, end_degrees: 270) |  | valve marked + and -, its arrow goes to the +: speed of the wipers |
| `switch_wiper_selection` | Unused(title: "Windscreens to wipe", places: 3) | Rotation(axis: (0.2055, 0.4067, -0.8901), start_degrees: 100, end_degrees: -100) |  | SELECTEUR EV-LV: G, left windscreen, on the left, G+D, both, on the right, off in the middle |
| `button_wipers` | Unused(title: "Wipers") | Translation(axis: (-0.2055, -0.4067, 0.8901), start_metres: 0, end_metres: 0.004) |  | EV, wipers |
| `button_washer` | Unused(title: "Windscreen washer") | Translation(axis: (-0.2055, -0.4067, 0.8901), start_metres: 0, end_metres: 0.004) |  | LV, washer |
| `switch_tail_light_left` | Unused(title: "Left tail light") | Rotation(axis: (-0.9744, 0, -0.225), start_degrees: 0, end_degrees: -76) |  | FEU ROUGE G |
| `switch_engine_room_light` | Unused(title: "Machine room light") | Rotation(axis: (-0.9744, 0, -0.225), start_degrees: 0, end_degrees: -76) |  | SALLE DES MACHINES, two tumblers joined by a bar |
| `switch_tail_light_right` | Unused(title: "Right tail light") | Rotation(axis: (-0.9744, 0, -0.225), start_degrees: 0, end_degrees: -76) |  | FEU ROUGE D |
| `switch_radio_mode` | Unused(title: "Radio mode", places: 3) | Rotation(axis: (0.2055, 0.4067, -0.8901), start_degrees: 40, end_degrees: -40) |  | RADIO, marked A, M1, M2 |
| `switch_radio_volume` | Unused(title: "Radio volume", places: 6) | Rotation(axis: (0.2055, 0.4067, -0.8901), start_degrees: 135, end_degrees: -135) |  | VOLUME |
| `button_radio_alarm` | Unused(title: "Radio alarm") | Translation(axis: (-0.2055, -0.4067, 0.8901), start_metres: 0, end_metres: 0.004) |  | red button of the radio. Its keys stay printed |
| `switch_sound_volume` | Unused(title: "Loudness of the signal repetition", places: 6) | Rotation(axis: (0, 0, -1), start_degrees: 75, end_degrees: -75) |  | VRT-SON-RSO, loudness of the repetition of the signals, 1 to 6 |
| `lamp_overcharge` | Value("overcharge_lamp") | None |  | orange lamp marked S |
| `switch_overcharge` | Control("overcharge") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | BP(SUR)FPB, a push button |
| `switch_brake_valve` | Control("brake_valve_neutral") | Rotation(axis: (0, 1, 0), start_degrees: -180, end_degrees: 90) |  | ZFPB: NEUTRE, RETRAIT, ISOLEMENT, SERVICE, one every 90 degrees, with its removable handle. Order of the places estimated |
| `button_quick_fill` | Control("quick_filling") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | BP(GD)FPB, large flow |
| `button_fep_reset` | Unused(title: "Electropneumatic brake") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | BP-FEP |
| `switch_fep_isolation` | Control("electropneumatic_brake") | Rotation(axis: (-1, 0, 0), start_degrees: 0, end_degrees: -76) |  | HVFEP |
| `button_telecom_alert` | Unused(title: "Telecom alert") | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.004) |  | TELECOM. ALERTE |
| `switch_telecom` | Unused() | Rotation(axis: (0, 1, 0), start_degrees: 0, end_degrees: 90) |  | rotary switch with a white bar. Its label could not be read |
| `switch_desk_light_level` | Unused(title: "Strength of the desk light", places: 6) | Rotation(axis: (0, 1, 0), start_degrees: 135, end_degrees: -135) |  | RH(LP), strength of the lamps of the desk |
| `switch_gauge_light_level` | Unused(places: 6) | Rotation(axis: (0, 1, 0), start_degrees: 135, end_degrees: -135) |  | milled knob in the corner, no readable label: lamps of the instruments, estimated |
| `button_apron_left` | Control("sanding") | Translation(axis: (0, 0, 1), start_metres: 0, end_metres: 0.004) |  | push button on the front edge, label not readable: sand or vigilance |
| `button_apron_right` | Control("sanding_cancel") | Translation(axis: (0, 0, 1), start_metres: 0, end_metres: 0.004) |  | the same on the right |
| `switch_heating_level` | Unused(title: "Heater", places: 6) | Rotation(axis: (0, 0, -1), start_degrees: 135, end_degrees: -135) |  | on the heater below the right table |
| `pedal_vigilance` | Control("vigilance") | Rotation(axis: (1, 0, 0), start_degrees: 0, end_degrees: 7) |  | VEILLE AUTO |
| `pedal_floor_button` | Unused() | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.012) |  | red button of the round box on the platform, use unknown |
| `drum_notches` | Value("traction_notch") | Rotation(axis: (0.129, 0.3746, -0.9182), start_degrees: 0, end_degrees: -345.6) | 0 to 48 | repeater of the notches, 1 to 28 in series-parallel, 29 to 48 in parallel. Its numbers are estimated: the photos only show some of them |
| `needle_main_reservoir` | MainReservoirPressure | Rotation(axis: (-0.3171, 0.3746, -0.8713), start_degrees: 0, end_degrees: -270) | 0 to 10 | red needle of the large gauge, as on its plate |
| `needle_equalising_reservoir` | EqualisingReservoirPressure | Rotation(axis: (-0.3171, 0.3746, -0.8713), start_degrees: 0, end_degrees: -270) | 0 to 10 | white needle of the large gauge, as on its plate |
| `needle_brake_pipe` | BrakePipePressure | Rotation(axis: (-0.3171, 0.3746, -0.8713), start_degrees: 0, end_degrees: -270) | 0 to 10 | gauge in the middle |
| `needle_brake_cylinder` | BrakeCylinderPressure | Rotation(axis: (-0.3171, 0.3746, -0.8713), start_degrees: 0, end_degrees: -270) | 0 to 6 | gauge from 0 to 6 bar, first bogie |
| `needle_brake_cylinder_2` | BrakeCylinderPressure | Rotation(axis: (-0.3171, 0.3746, -0.8713), start_degrees: 0, end_degrees: -270) | 0 to 6 | the same, second bogie |
| `needle_speed` | Speed | Rotation(axis: (0.3473, 0.3746, -0.8597), start_degrees: 0, end_degrees: -206) | 0 to 200 | speed recorder |
| `needle_clock_hours` | ClockHours | Rotation(axis: (0.3473, 0.3746, -0.8597), start_degrees: 0, end_degrees: -360) | 0 to 12 | small clock of the recorder. It has no hand for the seconds |
| `needle_clock_minutes` | ClockMinutes | Rotation(axis: (0.3473, 0.3746, -0.8597), start_degrees: 0, end_degrees: -360) | 0 to 60 |  |
| `bar_line_voltage` | LineVoltage | Translation(axis: (0, 0.9272, 0.3746), start_metres: 0, end_metres: 0.094) | 0 to 2000 | UL, volts of the line |
| `bar_motor_1` | Value("traction_current_amperes") | Translation(axis: (0, 0.9272, 0.3746), start_metres: 0, end_metres: 0.094) | 0 to 2000 | current of motor group 1 |
| `bar_motor_2` | Value("second_traction_current_amperes") | Translation(axis: (0, 0.9272, 0.3746), start_metres: 0, end_metres: 0.094) | 0 to 2000 | current of motor group 2 |
| `bar_brake_current` | Value("brake_current_amperes") | Translation(axis: (0, 0.9272, 0.3746), start_metres: 0, end_metres: 0.094) | 0 to 1000 | current of the rheostatic brake, up to 1,000 A |
| `bar_brake_battery` | - | Translation(axis: (0, 0.9272, 0.3746), start_metres: 0, end_metres: 0.094) | 0 to 45 | UBAFR, battery of the rheostatic brake |
| `bar_battery` | Value("battery_volts") | Translation(axis: (-0.9903, 0, -0.1392), start_metres: 0, end_metres: 0.082) | 0 to 125 | V-BA, battery |
| `lamp_line_breaker` | LineBreakerLamp | None |  | sign of an open breaker, red |
| `lamp_rheostat_zero` | Value("resistors_in_circuit") | None |  | sign of a resistor and 0, violet: camshaft at its first notch, estimated |
| `lamp_wheel_slide` | WheelSlideLamp | None |  | spiral with an arrow, red: a wheel that slips, estimated |
| `lamp_cb` | - | None |  | CB, red, meaning not found |
| `lamp_oil_pump_1` | Value("oil_pump_lamp_1") | None |  | PH1, oil pump, red |
| `lamp_oil_pump_2` | Value("oil_pump_lamp_2") | None |  | PH2, oil pump, red |
| `lamp_oil_pump_3` | Value("oil_pump_lamp_3") | None |  | PH3, oil pump, yellow |
| `lamp_oil_pump_4` | Value("oil_pump_lamp_4") | None |  | PH4, oil pump, yellow |
| `lamp_oil_pump_5` | Value("oil_pump_lamp_5") | None |  | PH5, oil pump, yellow |
| `lamp_oil_pump_6` | Value("oil_pump_lamp_6") | None |  | PH6, oil pump, yellow |
| `lamp_fep` | Value("electropneumatic_lamp") | None |  | FEP, electropneumatic brake, yellow |
| `lamp_battery` | - | None |  | sign of a battery, yellow |
| `screen_kvb` | KvbScreen | None |  | both windows of the KVB panel |
| `lamp_signal` | ClosedSignalLamp | None |  | round lamp LS(SF) in its housing |
| `lamp_kvb_speed` | KvbSpeedLamp | None |  | lamp V: too fast |
| `lamp_kvb_brake` | KvbBrakeLamp | None |  | lamp of the brake symbol |
| `lamp_kvb_ground` | KvbGroundLamp | None |  | PANNE SOL |
| `lamp_kvb_train` | KvbTrainLamp | None |  | PANNE ENGIN |
| `button_kvb_validate` | Control("train_data_validate") | Translation(axis: (0.3171, -0.3746, 0.8713), start_metres: 0, end_metres: 0.0025) |  | VAL button of the KVB |
| `button_kvb_mv` | Unused(title: "Speed control, MV") | Translation(axis: (0.3171, -0.3746, 0.8713), start_metres: 0, end_metres: 0.0025) |  | MV button of the KVB |
| `button_kvb_test` | Unused(title: "Speed control, test") | Translation(axis: (0.3171, -0.3746, 0.8713), start_metres: 0, end_metres: 0.0025) |  | TEST button of the KVB |
| `button_kvb_sf` | Unused(title: "Speed control, SF") | Translation(axis: (0.3171, -0.3746, 0.8713), start_metres: 0, end_metres: 0.0025) |  | SF button of the KVB |
| `kvb_wheel_v1` | Control("train_data_speed_1") | Rotation(axis: (-0.9397, 0, 0.342), start_degrees: -36, end_degrees: 288) |  | data of the KVB, one digit every 36 degrees. 1 at rest |
| `kvb_wheel_v2` | Control("train_data_speed_2") | Rotation(axis: (-0.9397, 0, 0.342), start_degrees: 0, end_degrees: 324) |  | data of the KVB, one digit every 36 degrees. 0 at rest |
| `kvb_wheel_l` | Control("train_data_length") | Rotation(axis: (-0.9397, 0, 0.342), start_degrees: 0, end_degrees: 324) |  | data of the KVB, one digit every 36 degrees. 0 at rest |
| `kvb_wheel_d1` | Control("train_data_deceleration_1") | Rotation(axis: (-0.9397, 0, 0.342), start_degrees: 0, end_degrees: 324) |  | data of the KVB, one digit every 36 degrees. 0 at rest |
| `kvb_wheel_d2` | Control("train_data_deceleration_2") | Rotation(axis: (-0.9397, 0, 0.342), start_degrees: -180, end_degrees: 144) |  | data of the KVB, one digit every 36 degrees. 5 at rest |
| `kvb_wheel_d3` | Control("train_data_deceleration_3") | Rotation(axis: (-0.9397, 0, 0.342), start_degrees: -252, end_degrees: 72) |  | data of the KVB, one digit every 36 degrees. 7 at rest |
| `switch_kvb_class` | Control("train_data_class") | Rotation(axis: (-0.3171, 0.3746, -0.8713), start_degrees: 45, end_degrees: -45) |  | VO, ME, MA: three places. ME at rest |
| `button_kvb_pass` | PassClosedSignal | Translation(axis: (0.3171, -0.3746, 0.8713), start_metres: 0, end_metres: 0.0025) |  | chequered button BP(FC) |
| `lamp_kvb_pass` | KvbPassLamp | None |  | face of this button, it moves with it |

## Build

```sh
python assets/cad/cc6500/outside_build.py content-packs/vehicles/cc6500
python assets/cad/cc6500/cab_build.py content-packs/vehicles/cc6500
python assets/cad/cc6500/cab_painting.py content-packs/vehicles/cc6500
```
