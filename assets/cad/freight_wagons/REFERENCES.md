# Freight wagons: references

Photos and drawings are for looking only: none is stored in the project. "Measured" means read on a photo through a camera fitted on known points (axles, buffers, rails), within about 5 cm.

## What the game needs from each wagon

- A flat and free place of 1.60 x 0.35 m on both long sides, for the number that the game hangs there (`number_place` in `vehicle.ron`).
- The load in nodes of its own, so that the same wagon runs empty or loaded (`loads` in `vehicle.ron`). A tank shows its load by its plates only.

| Wagon | Number: from the axis, above the rail, from the middle | Empty | Loads |
|---|---|---|---|
| Zacns | 1.44, 1.92, 6.43 m, on the data panel | 24,380 kg | fuel 65,000 kg |
| Zags | 1.44, 1.84, 6.12 m, on the data panel | 34,000 kg | gas 46,000 kg: 110 m³ at 42 kg per 100 l |
| Faccns | 1.58, 2.98, 2.6 m, on the upright band of the hopper | 20,500 kg | ballast 69,500 kg |
| Tagnpps | 1.57, 2.35, 4.7 m, on the side | 19,700 kg | wheat 70,000 kg |
| Sgnss | 1.21, 0.75, 1.5 m, on the side beam | 19,000 kg | containers 55,000 kg, refrigerated ones with fruit 45,000 kg |
| Shimmns | 1.35, 0.88, -0.65 m, on the side beam | 23,000 kg | three coils of 17,500 kg |
| Snps | 1.36, 0.93, 2.25 m, on the side beam | 24,990 kg | 33 logs, 45,000 kg |
| Eaos | 1.53, 1.90, 4.6 m, between two ribs | 22,000 kg | scrap 58,000 kg, coal 55,000 kg |
| Samms | 1.57, 0.87, 2.6 m, on the side beam | 31,000 kg | one Leclerc 56,000 kg, or two VAB 27,600 kg |

Empty masses come from the data sheets, but the one of the Eaos. Loads are estimated from the volume, under the largest load of each sheet.

## Running gear, shared by all

Welded Y25 bogie, wheelsets, buffers and coupling: links and dimensions in [the Eaos wagon](../eaos_wagon/REFERENCES.md), plus:

| Link | What it shows |
|---|---|
| [Welded Y25 bogie](https://commons.wikimedia.org/wiki/File:Bogie_Y25_m%C3%A9canosoud%C3%A9.jpg) | Side: flanges, opening and its ribs, axle boxes, springs, Lenoir links |
| [Y25 Lsso(f)-D](https://commons.wikimedia.org/wiki/File:Y25_Lsso(f)-D_(1).jpg) | End: transom, pivot, wheel profile |
| [Zans 7843 053-9](https://commons.wikimedia.org/wiki/File:Diesel_car_Zans_7843_053-9_by_GATX_in_Aachen_West.jpg) | Bogie, rope hook, step and buffer under a tank wagon |

## Zacns, mineral oil, 95 m³

Model: the 95 m³ wagon of the On Rail data sheet. Zans 7843 053-9 is of the same size: 17.0 m and 95,112 l are painted on it.

| Link | What it shows |
|---|---|
| [On Rail, Zacns 95 m³](https://on-rail.com/fileadmin/on-rail/datasheets/Zacns%2095m3.pdf) | Main source: data table and a large three-quarter photo. All measures come from this photo |
| [Zans 7843 053-9](https://commons.wikimedia.org/wiki/File:Diesel_car_Zans_7843_053-9_by_GATX_in_Aachen_West.jpg) | Data panel, danger plates, dirt and rain streaks, end platform |
| [Zans 88 m³ by Tatravagónka](https://commons.wikimedia.org/wiki/File:Tatravagonka_Zans_88_m%C2%B3_(15504774961).jpg) | End: ladder, railings, steps, warning signs, walkway |
| [Zans 785 7 214-5](https://commons.wikimedia.org/wiki/File:Zans785.JPG) | Whole side, saddles, petrol plate 33/1203 |
| [37 84 7843 748-6](https://commons.wikimedia.org/wiki/File:37_84_7843_748-6,_1,_Bitterfeld,_Bitterfeld-Wolfen,_Landkreis_Anhalt-Bitterfeld.jpg) | Whole side from the other end, walkway and manhole |

| Dimension | Value | Status |
|---|---|---|
| Length over buffers, bogie pivots | 17,000 and 11,460 mm | confirmed, data sheet |
| Volume, tank code, manhole | 95 m³, L4BH, four toggles | confirmed, data sheet |
| Outlets | DN 125 / DN 100 | confirmed, data sheet |
| Tare, load limits A B C D | 24,380 kg; 39.6 47.6 57.6 65.6 t | confirmed, painted on 7843 053-9 |
| Tank diameter | 2,900 mm | measured; gives 95 m³ with the length below |
| Cylinder length, axis, top | 14,060, 2,720 and 4,170 mm | measured |
| Six outer rings | every 2,000 mm | measured at 3.50, 5.51, 7.59, 9.57, 11.52 and 13.44 m from the buffers |
| Data panel | 2,000 x 900 mm, from 1,200 mm above the rail | measured |
| Side sill, saddles, platform, railings, steps, air reservoir | see `tank_wagon.py` | measured |
| Ends of the tank, 400 mm deep | | estimated, with the volume |
| Underside, valve, distributor, pipes | | estimated, no good photo from below |

Simplified: the band and the outlets are in the middle of the wagon, 350 mm from their place on the photo, so that both halves share one texture. The owner and the number are invented.

## Zags, liquefied gas, 110 m³

| Link | What it shows |
|---|---|
| [DB Cargo, 110 m³](https://gueterwagenkatalog.dbcargo.com/catalogue/by-wagon-category/Tank-wagons-for-liquefied-petroleum-gas-110-m%C2%B3-9121226) | Side drawing, five dimensions, large photo: orange belt, sun shield, railings, saddles |

Confirmed: 17,900 mm over buffers, 12,000 between pivots, 16,300 over the ends of the tank, 34,000 kg. Measured on the drawing: diameter 3,030 mm, axis 2,700, shield, panel, reservoir. Simplified: the same end platform as the Zacns.

## Faccns, ballast, 48 m³

| Link | What it shows |
|---|---|
| [Đuro Đaković, Faccn(pp)s 48 m³ short](https://duro-dakovic.com/wp-content/uploads/2024/01/TDS_Faccnpps-48m3-SHORT.pdf) | Side and end drawings with dimensions, masses, load limits |
| [Fa ccns, Falkenberg](https://commons.wikimedia.org/wiki/File:I20_026_Falkenberg,_Fa_ccns.jpg) | Nearly the same wagon: curved legs, jacks, shaft, ribs of the end |
| [Faccns 6985 038-1](https://commons.wikimedia.org/wiki/File:Faccns_31_81_6985_038-1_Viehofen.jpg) | Side, rain streaks |

Confirmed: 11,580 and 6,780 mm, height 4,098, width 3,125, opening 10,230 x 1,600, chutes at 1,300 mm from the middle, 680 above the rail. Measured on the drawing: slopes, legs, walls. Estimated: inside.

## Tagnpps, cereals, 95 m³

| Link | What it shows |
|---|---|
| [Đuro Đaković, Tagnpps 95 m³](https://duro-dakovic.com/wp-content/uploads/2024/01/LETAK-Tagnpps_95m_DD_A4_compress.pdf) | Side and end drawings with dimensions, data table |
| [Tagnpps 0762 138-3 of Ermewa](https://commons.wikimedia.org/wiki/File:J41_236_Bf_Zeitz_Gbf,_Anschriftenfeld_Tagnpps.jpg) | French wagon: colour, curved side, bilingual texts, brake wheel, funnels |
| [Tagnpps, InnoTrans 2024](https://commons.wikimedia.org/wiki/File:L04_845_Innotrans_2024,_Getreidewagen_Tagnpps.jpg) | End: arm of the roof, sloped floor, wings |

Confirmed: 14,800 and 10,000 mm, height 4,290, width 3,098, opening 12,730 x 800, slopes of 34 and 40 degrees. The roof is always open in the game, so that the wheat shows: a real one is closed before running.

## Sgnss, containers, 60 feet

| Link | What it shows |
|---|---|
| [Đuro Đaković, Sgnss 60'](https://duro-dakovic.com/wp-content/uploads/2024/01/TDS_Sgnss-60.pdf) | Side and end drawings with dimensions, masses, load limits |
| [Sgnss of Takargo](https://commons.wikimedia.org/wiki/File:Flickr_-_nmorao_-_TK_Sgnss,_Set%C3%BAbal_%E2%80%A2_Mar,_2008.09.25.jpg) | Side beam, ribs, folding pins |
| [Refrigerated container KLIU 500103](https://commons.wikimedia.org/wiki/File:Container_%E3%80%90_22R1_%E3%80%91_KLIU_500103(9)---No,1_%E3%80%90_Pictures_taken_in_Japan_%E3%80%91.jpg) | Smooth sides, cooling unit at the end |

Confirmed: 19,600 and 14,060 mm, floor 1,155, width 2,970. Containers: ISO sizes, 12,192 or 6,058 x 2,438 x 2,591 mm. Corrugation and cooling unit: estimated from photos.

## Shimmns, steel coils

| Link | What it shows |
|---|---|
| [Đuro Đaković, Shimmns-TTU](https://duro-dakovic.com/wp-content/uploads/2024/01/TDS-Shimmns-Lightweight_1.pdf) | Side and end drawings, cradles, tarpaulin pushed to one end |
| [Rail Cargo Group, Shimmns 4668](https://railcargo.com/bs/dam/jcr:11c11547-8073-4813-b251-8b4e94467343/shimmns-fs.pdf) | Open wagon: cradles, arms, end wall, masses |
| [Shimmns-ttu 722](https://commons.wikimedia.org/wiki/File:Flachwagen-Shimmns-ttu722.jpg) | Colour and folds of the tarpaulin |

Confirmed: 12,040 and 7,000 mm, height 4,275, width 3,139, five cradles. Coils of 1,600 x 1,300 mm: estimated. The tarpaulin is always open in the game, so that the coils show: a real one is closed before running.

## Snps, logs

| Link | What it shows |
|---|---|
| [DB Cargo, Snps 719.0](https://gueterwagenkatalog.dbcargo.com/catalogue/by-wagon-category/s-bogie-flat-wagons-with-indirect-fastening-equipment/Snps-719-0-9121094) | Side and end drawings with dimensions, photo of a loaded wagon |

Confirmed: 20,840 and 15,800 mm, eight pairs of stakes and their places, 2,000 mm high, 2,723 apart, floor 1,280. Logs of 630 x 5,700 mm: estimated from the photo.

## Samms, heavy flat wagon, and its vehicles

| Link | What it shows |
|---|---|
| [DB Cargo, Samms 710](https://gueterwagenkatalog.dbcargo.com/catalogue/by-wagon-category/s-bogie-flat-wagons-with-6-wheelsets/Samms-710-9121082) | Side, end and top drawings with dimensions, photo |
| [Leclerc on a trailer](https://commons.wikimedia.org/wiki/File:AMX_Leclerc_on_semi-trailer-1.jpg) | Side without its front skirts: wheels, track, turret |
| [Leclerc 6054 0126](https://commons.wikimedia.org/wiki/File:Leclerc-IMG_1744-b.jpg), [6054 0078](https://commons.wikimedia.org/wiki/File:Leclerc-openphotonet_PICT6015.JPG), [Strasbourg](https://commons.wikimedia.org/wiki/File:Char_Leclerc_Riv%C3%A9toile_Strasbourg_2010_-_3.JPG) | Front, turret, sights, skirts, camouflage |
| [Leclerc, data](https://en.wikipedia.org/wiki/Leclerc_tank) | 6.88 m without its gun, 9.87 with it, 3.60 wide, 2.53 high |
| [VAB, side drawing](https://commons.wikimedia.org/wiki/File:Vab-12.7-UN.svg), [front](https://commons.wikimedia.org/wiki/File:54RA-IMG_9124.jpg), [side](https://commons.wikimedia.org/wiki/File:2011_09_18_Fort_Mont_Valerien_8e_RT_021.jpg) | Shape, wheels, hatches, camouflage |

Confirmed: 16,400 and 8,400 mm, three axles 1,700 apart, floor 1,300. **This wagon is German: the type that the French army uses was not found.** Estimated: the bogie, hidden by the side beam on every photo, and the lashing. VAB: 5.98 x 2.49 x 2.06 m, usual figures without a source checked; its shape was measured on the drawing. A Leclerc is wider than the loading gauge with its skirts: a real one needs a special permit.
