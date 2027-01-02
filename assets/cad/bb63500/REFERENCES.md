# SNCF BB 63500: references

General dimensions come from the [data sheet](../../../docs/vehicles/bb63500.md). No photo or drawing is stored in the project, and none was turned into a texture.

## Photos and drawings

All were looked at.

| Link | What it shows | Licence |
|---|---|---|
| [DocRail, BB 63500](https://docrail.fr/les-bb-63500/) | Drawing of the Y 169 bogie with its dimensions, equipment under the large hood, lifting diagram (end view), original desk with its 18 controls named | none, for looking only |
| [DocRail, BB 63500 UM](https://docrail.fr/les-bb-63501-a-64080-um/) | Cab of both posts, modern desk, bogie, axle boxes, end beam and hoses, side of BB 64007 from close by | none |
| [DocRail, BB 63001 to 63250](https://docrail.fr/les-bb-63001-a-63250-petits-numeros/) | Elevations and plans to scale of the sister series, roofs from above, desk, brake valve, seats, brake equipment | none |
| BB 63977: [1](https://commons.wikimedia.org/wiki/File:SNCF_63977_p1.JPG), [2](https://commons.wikimedia.org/wiki/File:SNCF_63977_p_p2.JPG), [3](https://commons.wikimedia.org/wiki/File:SNCF_63977_p3.JPG) | The one of the model: right side, large hood, livery | CC0 |
| BB 463868: [left](https://commons.wikimedia.org/wiki/File:SNCF_Fret_463868_p3.JPG), [left](https://commons.wikimedia.org/wiki/File:SNCF_Fret_463868_p4.JPG), [front](https://commons.wikimedia.org/wiki/File:SNCF_Fret_463868_p7.JPG) | Left side: filters, brake panel | CC0 |
| [BB 63856](https://commons.wikimedia.org/wiki/File:BB_63856_Longueau_(f%C3%AAte_du_rail_2019).jpg) | Small hood, cab, visor, bands of the livery | CC BY-SA 4.0 |
| [BB 63812](https://commons.wikimedia.org/wiki/File:BB_63812_at_Saint_jean_du_gard.jpg) | Front and left side | CC BY-SA 4.0 |
| [BB 64056](https://commons.wikimedia.org/wiki/File:Voie_Centrale_Gare_Suresnes_Mont-Val%C3%A9rien.JPG) | Red lights, in the place of the headlights | CC BY-SA 3.0 |

## Dimensions

**Method.** The elevation of the BB 63000 was laid under a grid of metres, set by the length over buffers. The height, the buffers, the wheels and the pivots then fall on the known figures within 1 cm. The panels of the large hood are those of the BB 63500: measured on BB 64007 and BB 463868 from the width of a panel, 586 mm.

| Value | mm | Status |
|---|---|---|
| Walkway above the rails | 1,620 | measured on the drawing |
| Large hood: from, to, top, width | 6,125 ahead of the middle, 2,730 behind it, 3,295, 1,730 | measured, width on the end view |
| Small hood: end, top at its end | 6,360 behind the middle, 3,135 | measured |
| Cab: length, eaves, width at the eaves | 2,000, 3,725, 2,506 | measured |
| Windows of the cab | see `cab_shell.py` | measured on BB 463868 and BB 63856 |
| Frame: sill, beam, flange | 1,430 to 1,620, web 160 mm behind it, 1,105 | measured on BB 64007 |
| Fuel tank, main reservoirs | 1,600 long, 730 in diameter | measured on BB 63977 and BB 64007 |
| Bogie Y 169 | journals 2,005 apart, springs at 547 and 742 from the pivot, side beam 3,300 long | read on the drawing |
| Desk | 1,060 wide, 925 high | estimated from the photos and from the windows |
| Seats, heaters, brake valve, recorder | see `cab_frame.py` and `cab_room.py` | placed on the photos, sizes estimated |
| Rear wall of the cab: cupboard, wheel of the parking brake, extinguishers | see `cab_room.py` | **estimated**: no photo found. The text says that the wheel works the right side of the rear bogie, and that there are two extinguishers |

## Departures from the real one

- The red lights are a ring around the headlights. The real lamps turn red behind a filter, and the engine wants a finish of its own for each light.
- The red emergency button of the desk is added for the game. So is the grip on the cord of the horn.
- No lever of its own for the direct brake: on the real one, the traction lever works it beyond its zero.
- "NIMES" is painted as the home depot. BB 63977 belonged to another one.

## For the engine

Waiting for the code: a second driving post and a diesel traction. In the axes of the engine, metres: x to the left, y up, z to the front.

- Second post: eye at (-0.935, 3.03, -3.72), looking at -z, edge of the desk at (-0.935, 2.84, -4.665).
- Its glass: windscreen with its corner at (1.34, 2.84, -4.754), across (-2.68, 0, 0), up (0, 0.8, 0), and the side windows of the first post. Wiper `wiper_rear_right`: pivot (-1.085, 3.5, -4.742), blade from (-1.111, 3.35, -4.742) to (-1.093, 2.98, -4.742).
- Exhaust: (0.757, 4.01, -2.628), the larger duct, and (-0.77, 3.96, -2.628).
- Needles without a value yet, around the normal of the dials: `needle_engine_speed`, 0 to 2,000 rpm over 0 to -270 degrees, and `needle_charge`, the current that charges the battery, 0 to 10 A over 0 to -260 degrees. `needle_traction` is the one of the traction current: 0 to 1,500 A over 0 to -64 degrees.
- Both reverser levers are on one shaft, marked by the ends of the locomotive: forwards is the large hood ([DocRail](https://docrail.fr/les-bb-63001-a-63250-petits-numeros/)). At the second post, the direction the driver faces is therefore reverse on the lever.

## Moving parts

Written by `cab_parts.py`, in the axes of the engine: x to the left, y up, z to the front.

| Node | Stands for | Movement | Values | Notes |
|---|---|---|---|---|
| `lever_brake` | BrakeLever | Rotation(axis: (0, 1, 0), start_degrees: 62, end_degrees: -48) |  | handle of the H7A valve; angles estimated |
| `button_emergency_brake` | EmergencyBrake | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.008) |  | not on the photos: a red button added for the game |
| `button_horn` | Horn | Translation(axis: (0, -1, 0), start_metres: 0, end_metres: 0.045) |  | pulled by a cord under the ceiling, as on the photos; the grip is estimated |
| `switch_wipers` | Wipers | Rotation(axis: (0, 0, -1), start_degrees: 0, end_degrees: 200) |  | yellow hand wheel over the left pane, read on the photo |
| `needle_main_reservoir` | MainReservoirPressure | Rotation(axis: (0, 0.4101, -0.912), start_degrees: 0, end_degrees: -270) | 0 to 10 | red needle of the large gauge |
| `needle_brake_pipe` | BrakePipePressure | Rotation(axis: (0, 0.4101, -0.912), start_degrees: 0, end_degrees: -270) | 0 to 10 | white needle of the large gauge |
| `needle_equalising_reservoir` | EqualisingReservoirPressure | Rotation(axis: (0, 0.4101, -0.912), start_degrees: 0, end_degrees: -270) | 0 to 10 | small gauge on the left: what it shows is estimated |
| `needle_brake_cylinder` | BrakeCylinderPressure | Rotation(axis: (0, 0.4101, -0.912), start_degrees: 0, end_degrees: -270) | 0 to 6 | small gauge on the right of the large one |
| `needle_engine_speed` | Value("engine_speed_rpm") | Rotation(axis: (0, 0.4101, -0.912), start_degrees: 0, end_degrees: -270) | 0 to 2000 | speed of the diesel engine |
| `needle_charge` | Value("battery_charge_amperes") | Rotation(axis: (0, 0.4101, -0.912), start_degrees: 0, end_degrees: -260) | 0 to 10 | charge of the battery |
| `needle_traction` | Value("traction_current_amperes") | Rotation(axis: (0, 0.4101, -0.912), start_degrees: 0, end_degrees: -64) | 0 to 1500 | ammeter of the traction motors |
| `needle_speed` | Speed | Rotation(axis: (0, 0, -1), start_degrees: 0, end_degrees: -256) | 0 to 150 | speed recorder on the front wall |
| `lamp_wheel_slide` | WheelSlideLamp | None |  | slipping wheels, left post |
| `lamp_wheel_slide_right` | WheelSlideLamp | None |  | slipping wheels, right post |
| `lamp_signal` | ClosedSignalLamp | None |  | signal repetition: its place is estimated |
| `lamp_emergency_brake` | EmergencyBrakeLamp | None |  | its place is estimated |
| `lamp_diesel_fault` | - | None |  | fault of the diesel engine, right post; its place is estimated |
| `switch_fan` | Unused(title: "Cab fan") | Rotation(axis: (0, 0.4101, -0.912), start_degrees: 0, end_degrees: -90) |  | fan of the cab; its label is estimated |
| `switch_lighting` | Unused(title: "Lighting") | Rotation(axis: (0, 0.4101, -0.912), start_degrees: 0, end_degrees: 90) |  | lighting; its label is estimated |
| `button_desk_lamp` | Unused(title: "Desk lamp") | Translation(axis: (0, -0.4101, 0.912), start_metres: 0, end_metres: 0.004) |  | beside the lamp of the desk, in the upper left corner |
| `switch_recorder` | Unused(title: "Lid of the speed recorder") | Rotation(axis: (0, 0, -1), start_degrees: 0, end_degrees: -90) |  | lock of the lid of the speed recorder |
| `needle_clock_hours` | ClockHours | Rotation(axis: (0, 0, -1), start_degrees: 0, end_degrees: -360) | 0 to 12 | clock in the speed recorder |
| `needle_clock_minutes` | ClockMinutes | Rotation(axis: (0, 0, -1), start_degrees: 0, end_degrees: -360) | 0 to 60 | clock in the speed recorder; it has no hand for the seconds |
| `button_radio_1` | Unused(title: "Radio") | Translation(axis: (0, 0, 1), start_metres: 0, end_metres: 0.003) |  | front of the radio; what it does is estimated |
| `button_radio_2` | Unused(title: "Radio") | Translation(axis: (0, 0, 1), start_metres: 0, end_metres: 0.003) |  | front of the radio; what it does is estimated |
| `button_radio_3` | Unused(title: "Radio") | Translation(axis: (0, 0, 1), start_metres: 0, end_metres: 0.003) |  | front of the radio; what it does is estimated |
| `knob_radio_1` | Unused(title: "Radio", places: 6) | Rotation(axis: (0, 0, -1), start_degrees: 0, end_degrees: -270) |  | front of the radio; what it does is estimated |
| `knob_radio_2` | Unused(title: "Radio", places: 6) | Rotation(axis: (0, 0, -1), start_degrees: 0, end_degrees: -270) |  | front of the radio; what it does is estimated |
| `knob_radio_3` | Unused(title: "Radio", places: 6) | Rotation(axis: (0, 0, -1), start_degrees: 0, end_degrees: -270) |  | front of the radio; what it does is estimated |
| `lever_power_left` | PowerLever | Rotation(axis: (1, 0, 0), start_degrees: 38, end_degrees: -88) |  | outer lever of the first post: braking forwards, traction backwards; angles estimated |
| `lever_reverser_left` | Reverser | Rotation(axis: (1, 0, 0), start_degrees: -24, end_degrees: 24) |  | inner lever of the first post |
| `button_acknowledge_left` | Acknowledge | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.005) |  | vigilance button, in its guard |
| `switch_headlights_left` | Headlights | Rotation(axis: (-1, 0, 0), start_degrees: 50, end_degrees: 0) |  | first of the row |
| `button_fuel_pump_left` | Control("fuel_pump") | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.004) |  | fuel pump |
| `button_start_left` | Control("engine_start") | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.004) |  | starts the diesel engine |
| `button_stop_left` | Control("engine_stop") | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.004) |  | stops the diesel engine |
| `button_shunt_left` | Unused(title: "Field weakening") | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.004) |  | weakening of the field |
| `lamp_shunt_left` | Value("field_weakened") | None |  | field weakened; its place is estimated |
| `switch_tail_lights_left` | Unused(title: "Tail lights") | Rotation(axis: (-1, 0, 0), start_degrees: 50, end_degrees: 0) |  | second of the row; its label is estimated |
| `switch_desk_light_left` | Unused(title: "Desk light") | Rotation(axis: (-1, 0, 0), start_degrees: 50, end_degrees: 0) |  | third of the row; its label is estimated |
| `switch_general_left` | Unused(title: "General switch") | Rotation(axis: (1, 0, 0), start_degrees: 0, end_degrees: 90) |  | general switch, turned with a key on its square end |
| `switch_cab_light_left` | CabLight | Rotation(axis: (-1, 0, 0), start_degrees: 50, end_degrees: 0) |  | last of the row |
| `lever_power_right` | PowerLever | Rotation(axis: (1, 0, 0), start_degrees: 38, end_degrees: -88) |  | outer lever of the second post: braking forwards, traction backwards; angles estimated |
| `lever_reverser_right` | Reverser | Rotation(axis: (1, 0, 0), start_degrees: -24, end_degrees: 24) |  | inner lever of the second post |
| `button_acknowledge_right` | Acknowledge | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.005) |  | vigilance button, in its guard |
| `switch_headlights_right` | Headlights | Rotation(axis: (-1, 0, 0), start_degrees: 50, end_degrees: 0) |  | first of the row |
| `button_fuel_pump_right` | Control("fuel_pump") | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.004) |  | fuel pump |
| `button_start_right` | Control("engine_start") | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.004) |  | starts the diesel engine |
| `button_stop_right` | Control("engine_stop") | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.004) |  | stops the diesel engine |
| `button_shunt_right` | Unused(title: "Field weakening") | Translation(axis: (0, -0.9891, 0.1472), start_metres: 0, end_metres: 0.004) |  | weakening of the field |
| `lamp_shunt_right` | Value("field_weakened") | None |  | field weakened; its place is estimated |
| `switch_tail_lights_right` | Unused(title: "Tail lights") | Rotation(axis: (-1, 0, 0), start_degrees: 50, end_degrees: 0) |  | second of the row; its label is estimated |
| `switch_desk_light_right` | Unused(title: "Desk light") | Rotation(axis: (-1, 0, 0), start_degrees: 50, end_degrees: 0) |  | third of the row; its label is estimated |
| `switch_general_right` | Unused(title: "General switch") | Rotation(axis: (1, 0, 0), start_degrees: 0, end_degrees: -90) |  | general switch, turned with a key on its square end |
| `switch_cab_light_right` | CabLight | Rotation(axis: (-1, 0, 0), start_degrees: 50, end_degrees: 0) |  | last of the row |
