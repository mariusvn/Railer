# SNCF Z 27500 (electric AGC), 4-car set: references

Exterior of the train. General dimensions come from the [data sheet](../../../docs/vehicles/z27500.md). Everything else is measured on photos. No photo or drawing is stored in the project.

## Drawings

| Link | What it shows |
|---|---|
| [autorails.free.fr, AGC project page](http://autorails.free.fr/Agc3.htm) | Bombardier project images: side and front of the nose, whole side of a 3-car set, lengthwise section with the low and high floors. The production train differs: steeper windscreen, tall narrow cab side window instead of a triangular one |

## Photos

All were looked at. Licences are the ones stated on the pages. The nose, bogies and windows are the same on every Z 27500, so sets of other regions are used too.

| Link | What it shows | Licence |
|---|---|---|
| [La Bohalle (2)](https://commons.wikimedia.org/wiki/File:ZGC_%C3%A0_La_Bohalle_(2)_par_Cramos.jpg) | **Main reference**: three-quarter view of a 4-car set on straight track, right side, pantograph up. Camera position solved from it, then most positions measured | CC BY-SA 3.0 |
| [Mulhouse depot, 06](https://commons.wikimedia.org/wiki/File:Technicentre_TER_Alsace_Mulhouse_Nord_28_mai_2015-06.jpg) | **Main front view**, from rail level: panels, lamps, coupler, hoses, deflector | CC BY-SA 3.0 |
| [Mulhouse depot, 05](https://commons.wikimedia.org/wiki/File:Technicentre_TER_Alsace_Mulhouse_Nord_28_mai_2015-05.jpg) | Nose from below: skirt, coupler recess, deflector | CC BY-SA 3.0 |
| [Mulhouse depot, 04](https://commons.wikimedia.org/wiki/File:Technicentre_TER_Alsace_Mulhouse_Nord_28_mai_2015-04.jpg) | Roof up close: reservoir, compressors, hood with a fan, inner side of the fairings | CC BY-SA 3.0 |
| [Milhaud (3)](https://commons.wikimedia.org/wiki/File:ZGC_%C3%A0_Milhaud_(3)_par_Cramos.JPG) | Languedoc-Roussillon 4-car set, right side: nose, motor bogie, doors, Jacobs bogies | CC BY-SA 3.0 |
| [Near Cerbère](https://commons.wikimedia.org/wiki/File:ZTER_pr%C3%A8s_de_Cerb%C3%A8re_par_Cramos.JPG) | Whole left side of a 4-car set: window order of every car, single pantograph at the rear end of R1, elbow to the front | CC BY-SA 4.0 |
| [Near Collioure](https://commons.wikimedia.org/wiki/File:UM_de_ZGC_pr%C3%A8s_de_Collioure_par_Cramos.JPG) | Left side and roof from above: fairings, hoods | CC BY-SA 4.0 |
| [Vias](https://commons.wikimedia.org/wiki/File:TER_on_the_Bordeaux%E2%80%93S%C3%A8te_railway_in_Vias.jpg) | Front and roof from a bridge: roof cap, top lamp, wiper, lamps lit red | CC BY 4.0 |
| [Portbou](https://commons.wikimedia.org/wiki/File:Z27500-lio-portbou1.jpg) | Trailer side, plug door open: the leaves slide along the outside | CC BY-SA 4.0 |
| [Z 27608, Nîmes](https://commons.wikimedia.org/wiki/File:SNCF_Z27608_N%C3%AEmes_2014-08-11.jpg) | Front three-quarter, left side | CC BY-SA 4.0 |
| [Z 27641](https://commons.wikimedia.org/wiki/File:ZGC_LiO.jpg) | Nose close up, coupler, deflector | CC BY-SA 4.0 |
| [Milhaud (1)](https://commons.wikimedia.org/wiki/File:ZGC_%C3%A0_Milhaud_(1)_par_Cramos.JPG) | Front, long lens | CC BY-SA 3.0 |
| [Z 27763, Cerbère](https://commons.wikimedia.org/wiki/File:J21_139_Bf_Cerb%C3%A8re,_TER-ET.jpg) | Front three-quarter from the other side | CC BY-SA 4.0 |

No good photo was found of the underframe, of the roof straight from above, of the pantograph close up, or of a bogie seen square from the side.

## Dimensions

| Dimension | Value | Status |
|---|---|---|
| Length, car lengths, width, height | 72.800, 21.000 / 15.400, 2.950, 4.020 m | confirmed, data sheet |
| Pivot distances | 16.400 and 15.400 m | confirmed, data sheet. The photo measurement agrees within 0.4 m |
| Motor bogie wheelbase | 2.700 m | data sheet value, **doubtful**: two photos give 2.35 m and the project drawing 2.3 m, as does one Wikipedia page. One constant to change, `MOTOR_BOGIE_WHEELBASE`, together with `vehicle.ron` |
| Jacobs bogie wheelbase, wheel diameter | 2.800 m, 0.840 m | confirmed, data sheet |
| Low floor, underframe | 0.590, 0.240 m | confirmed, data sheet |
| High floor | 1.260 m | estimated, data sheet |
| Nose profile, front panel, lamps, windscreen | see `body_shape.py`, `nose.py` | measured on two photos, about ±30 mm |
| Windows, doors, bands, grille | see `side_layout.py` | measured on photos, about ±100 mm along the car, ±40 mm in height |
| Cross-section | see `body_shape.py` | measured on the project drawing and photos, ±30 mm |
| Roof fairings | bottom 3.540 m, top 3.885 m | estimated: photos suggest up to 0.2 m more, which the 4.020 m limit does not allow |
| Coupler | centre at 1.020 m, face 0.110 m behind the tip of its cone | measured on photos. The 72.800 m are counted between cone tips |
| Bogie frames, dampers, brake parts, underframe | see `bogies.py` | estimated from photos, general shapes only |
| Pantograph arms | 1.600 and 1.950 m | estimated |
| Pantograph position | hinge 0.900 m in front of bogie 3 | estimated from the photo near Cerbère |
| Roof equipment, interior | see `roof.py`, `cars.py` | estimated, general shapes only |

The real floor stays at 0.590 m between the wheels of the Jacobs bogies. Here it rises to 0.720 m above them.

## Moving parts

Axes of the engine: metres, Y up, +Z to the front, +X to the left. Every node has no rotation at rest.

**Doors** `door_<car>_<left|right>_<front|rear>`. Origin: middle of the bottom edge, on the outer skin. Modelled closed.

| Step | Movement |
|---|---|
| 1. Outward | 0.075 m, +X on the left side, -X on the right side |
| 2. Along | 0.700 m, +Z for a front leaf, -Z for a rear leaf |

**Pantograph.** Rotation of each node around X, in degrees, from the modelled position. The head then stays level and moves straight up.

| Wire height | `pantograph_lower_arm` | `pantograph_upper_arm` | `pantograph_head` |
|---|---|---|---|
| lowered (strips at 3.97 m) | 0 | 0 | 0 |
| 5.0 m | -18.21 | +34.31 | -16.09 |
| **5.5 m** | **-27.61** | **+52.17** | **-24.56** |
| 6.0 m | -37.93 | +71.77 | -33.83 |

Above the horizontal, the arms are at 3.0 and 3.1 degrees when lowered, and at 30.6 and 27.7 degrees for 5.5 m. `raised_angles()` in `pantograph.py` gives any other height.

**Wipers** `wiper_m1`, `wiper_m2`. Origin on the pivot, below the middle of the windscreen. Rotate around the normal of the glass there, (0, 0.47, 0.88) for `wiper_m1`, estimated.

## Space for the cab model

`cab.glb` has the origin and axes of `car_m1`: 23.600 m in front of the middle of the train, at rail level. For M2, turn it by half a turn around Y.

| Item | Position in metres |
|---|---|
| Floor | y = 1.260. A dark sheet of this model is at 1.245 |
| Rear partition | front face at z = 9.110, already in this model, plain |
| Coupler recess, to avoid | below y = 1.180 for 11.100 < z < 11.800, then a slope up to y = 1.440 at z = 12.370 |
| Windscreen glass, lower corners | (±0.690, 2.407, 12.094), middle (0, 2.428, 12.129) |
| Windscreen glass, upper corners | (±0.690, 3.436, 11.159), middle (0, 3.469, 11.183) |
| Side window, lower corners | (±1.453, 2.450, 10.250) and (±1.453, 2.450, 9.750) |
| Side window, upper corners | (±1.318, 3.160, 10.250) and (±1.318, 3.160, 9.750) |

Outer skin at several heights. Keep the lining at least 0.05 m inside it: a dark sheet about 0.02 m behind the skin closes the cab when no cab model is loaded.

| y | Half width | z of the front panel edge (x = ±0.800) | z where the side becomes straight |
|---|---|---|---|
| 1.260 | 1.464 | 12.444 | 11.532 |
| 1.860 | 1.475 | 12.330 | 11.400 |
| 2.340 | 1.465 | 12.117 | 11.070 |
| 2.750 | 1.415 | 11.840 | 10.710 |
| 3.160 | 1.318 | 11.467 | 10.347 |
| 3.540 | 1.203 | 10.985 | 9.838 |
| 3.820 | 1.066 | 10.402 | 9.489 |
| 3.935 | 0.800 | 9.650 | 9.250 |

Highest lining: y = 3.850 behind z = 9.600, following the table in front of it.

## Livery

`livery.png` (4096 x 2048) is a neutral scheme of our own: no operator, region or manufacturer uses it. `livery_template.png` shows the outlines. To change the livery, replace `livery.png`; the model only refers to the file by name.

The projection is written in `livery_projection.py`: each side is unrolled along its curve at 108 pixels per metre, in four strips, seen from outside. At the nose a strip goes on around the corner to the middle of the front panel. The two roof caps are below the strips.
