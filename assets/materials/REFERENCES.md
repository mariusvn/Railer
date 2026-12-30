# Ground, track and surface materials: references

Every texture and stone here is drawn by `generate.py`, with `surfaces.py` for the trains and the buildings, without any photo or third-party texture. The only exceptions come from CC0 scans: the grounds of fields and woods, made by `library.py` (see [Scanned grounds](#scanned-grounds)), and the walls of the generated structures, made by `masonry.py` (see [Scanned walls](#scanned-walls)). The photos below were opened on 27 December 2026 and are for looking only.

## Track

| Photo | Shows | Used for |
|---|---|---|
| [Gare de Vic-Mireval (été 2018)](https://commons.wikimedia.org/wiki/File:Gare_de_Vic-Mireval_(été_2018).JPG), CC BY-SA 4.0 | Both tracks from a cab, towards Sète | **Sleepers: two concrete blocks**, sloping at their outer end, with ballast between them. Orange-brown rail sides, narrow polished band. Dark grey ballast |
| [Gare de Frontignan (été 2018)](https://commons.wikimedia.org/wiki/File:Gare_de_Frontignan_(été_2018).JPG), CC BY-SA 4.0 | Both tracks from a cab | Same sleepers on the left track. Ballast level with the top of the blocks, the steel bar between them is buried. Mixed light and dark stones |
| [Sète TER TGV 2026 21](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_21.jpg), [24](https://commons.wikimedia.org/wiki/File:Sète_TER_TGV_2026_24.jpg), CC BY-SA 4.0 | Platform tracks at Sète | Beige concrete, brown rails, rust and dirt on the ballast of the station, asphalt |
| [Paris Est, ballast](https://commons.wikimedia.org/wiki/File:Paris_Est,_ballast.jpg), GFDL and CC BY-SA 3.0 | Ballast from above, close. Another line | Shape and size of the stones, rust near the rails |
| [Paris Est, aiguillage 02](https://commons.wikimedia.org/wiki/File:Paris_Est,_aiguillage_02.jpg), GFDL and CC BY-SA 3.0 | Several switches from above. Another line | Frogs, wing rails, flared check rails, long sleepers |
| [Turnout components](https://commons.wikimedia.org/wiki/File:Turnout_components.jpg) | Diagram | Names and places of the parts of a switch |

One type of sleeper is modelled, the two-block one. Long sleepers, under switches, are in one piece.

| Dimension | Value | Status |
|---|---|---|
| Rail 60E1 | 172 mm high, head 72 mm, foot 150 mm | Known |
| Spacing of the sleepers | 0.60 m | Usual value, not measured here |
| Block | 0.84 x 0.29 m, from 0.36 to 1.20 m from the middle of the track | **Estimated** from the photos and the U41 type |
| Stones | 38 to 64 mm | Usual 31.5/50 mm ballast, slightly enlarged: **estimated** |
| Fastenings | Pad, two clips, two bolts | **Estimated**, no close photo found |
| Flangeways of the switches | 45 mm | Usual value |
| Open blade | 120 mm at its tip | Usual value |
| Check rails | 4.4 m long | **Estimated** |
| Point machine | 0.70 x 0.27 x 0.50 m | **Estimated** |

## Ground

| Source | Shows | Used for |
|---|---|---|
| IGN BD ORTHO, 40 cm, 46 images from Sète to Frontignan, Licence Ouverte 2.0 | The line from above | Average colours, limits between plants, bare soil and roads |
| [Montbazin, Hérault 11](https://commons.wikimedia.org/wiki/File:Montbazin,_Hérault_11.jpg) | Garrigue path beside the Gardiole | Red soil with pale stones, half-dry grass |
| [Garrigue, Pinet](https://commons.wikimedia.org/wiki/File:Garrigue,_Pinet,_Hérault.jpg) | Garrigue, 15 km from Sète | Bushes over pale stony ground |
| [Étang de Vic 01](https://commons.wikimedia.org/wiki/File:Étang_de_Vic,_Vic-la-Gardiole_01.jpg), CC BY-SA 3.0 | Lagoon beside the line | Shell beach, dry salt marsh, ripples |
| [Voie ferrée depuis la Gardiole](https://commons.wikimedia.org/wiki/File:Vic-la-Gardiole_voie_ferrée.JPG), CC BY-SA 4.0 | The line and the marsh from above | Distribution of the marsh, fields and garrigue |

**From the orthophoto to an albedo.** An old road measures (0.166, 0.211, 0.240) in linear colour on the image. Old asphalt reflects about 12 % of the light, without colour. Hence the gain (0.68, 0.60, 0.52) used by the terrain shader. The position of the sun during the flight is estimated.

## Scanned grounds

Used under CC0 1.0, which allows any use and asks for no credit. `library.py` downloads them once into `build/material_sources/`, which git ignores. Average colours are **estimated** for the coast of Languedoc in summer.

| Layer | Period | Source | Used for |
|---|---|---|---|
| `ploughed_soil` | 4 m | [Farm Soil](https://polyhaven.com/a/farm_soil), Poly Haven. The furrows, 50 cm apart, are drawn | Ploughed fields |
| `crop_rows` | 2.5 m | [Ground 104](https://ambientcg.com/view?id=Ground104), ambientCG | Harvested fields and young crops |
| `meadow` | 2.5 m | [Grass Ground](https://polyhaven.com/a/grass_ground), Poly Haven | Half-green grass |
| `withered_grass` | 2 m | [Withered Grass](https://polyhaven.com/a/withered_grass), Poly Haven | Dry grass |
| `green_grass` | 1.25 m | [Grass 004](https://ambientcg.com/view?id=Grass004), ambientCG | Green grass |
| `leaf_litter` | 2.5 m | [Forest Leaves 03](https://polyhaven.com/a/forest_leaves_03), Poly Haven | Under broadleaved trees |
| `pine_litter` | 2 m | [Forest Ground 03](https://polyhaven.com/a/forrest_ground_03), Poly Haven | Under pines |
| `stony_soil` | 3.125 m | [Forest Ground 04](https://polyhaven.com/a/forest_ground_04), Poly Haven | Vineyards |

## Forecourts and streets

| Layer | Period | Relief | Seen on | Used for |
|---|---|---|---|---|
| `concrete_slabs` | 4 m | Joints 8 mm deep | [Concrete Floor 02](https://polyhaven.com/a/concrete_floor_02), [Cracked Concrete](https://polyhaven.com/a/cracked_concrete) | Four slabs of 2 m, stains, thin cracks |
| `old_asphalt` | 5 m | Chips 3 mm, cracks 7 mm | [Asphalt 02](https://polyhaven.com/a/asphalt_02), [Asphalt 04](https://polyhaven.com/a/asphalt_04) | Long cracks, pale chips, soft patches |
| `paving_stones` | 2.5 m | Joints 4.5 mm deep | [Stone Pavers](https://polyhaven.com/a/stone_pavers), [Paving Stones 128](https://ambientcg.com/view?id=PavingStones128) | Rows of 312 mm, stones of 375 to 875 mm |

Their colours are **estimated** from the known reflectance of old concrete, worn asphalt and limestone. No photo of the forecourt of Sète was measured.

## Surfaces of the trains and of the buildings

For `content/surfaces.ron`. The size is what one repetition covers in reality, so it is the recommended `size_metres`. The colour is a neutral grey on average and the engine keeps that of the glTF. Streaks, ribs, planks and tiles run along v, and water flows towards +v.

| Layer | `size_metres` | What it holds at this size | Seen on |
|---|---|---|---|
| `grained_plastic` | 0.12 | Pebbles of 0.9 mm, 0.1 mm deep | [Plastic 012 A](https://ambientcg.com/view?id=Plastic012A) |
| `smooth_plastic` | 0.25 | Waves of 2 to 5 mm, faint scratches | [Plastic 013 A](https://ambientcg.com/view?id=Plastic013A), [Plastic 010](https://ambientcg.com/view?id=Plastic010) |
| `rubber` | 0.25 | Fine grain, dust, nicks | [Rubber 004](https://ambientcg.com/view?id=Rubber004) |
| `leather` | 0.20 | Pebbles of 1.7 mm, 0.15 mm deep, creases | [Leather 037](https://ambientcg.com/view?id=Leather037), [Leather Red 02](https://polyhaven.com/a/leather_red_02) |
| `seat_fabric` | 0.10 | Cut pile in rows of 2 mm, fibres | [Barman moquette](https://commons.wikimedia.org/wiki/File:Barman_moquette.jpg) of the London Underground, [Velour Velvet](https://polyhaven.com/a/velour_velvet) |
| `floor_vinyl` | 0.30 | Studs of 5.7 mm every 12.5 mm, 0.35 mm high, chips of 1 to 2.5 mm | Speckle: [Altro Transflor](https://www.altro.com/us/products/altro-transflor-tungsten), train floors. The studs are **estimated** |
| `floor_plate` | 0.24 | Tears of 26 x 7.6 mm every 20 mm, 1.6 mm high | [Diamond plate](https://commons.wikimedia.org/wiki/File:Diamond_Plate.jpg), [Diamond Plate 008 A](https://ambientcg.com/view?id=DiamondPlate008A) |
| `painted_metal` | 0.50 | Orange peel of 3 to 7 mm, chips under 4 mm, dust | [Orange peel effect](https://commons.wikimedia.org/wiki/File:Orange_Peel_Effect.jpg), [Painted Metal 004](https://ambientcg.com/view?id=PaintedMetal004) |
| `brushed_metal` | 0.15 | Lines along v, 0.3 to 2.5 mm apart | [Metal 052 C](https://ambientcg.com/view?id=Metal052C) for the wear only: the lines are **estimated** |
| `cast_metal` | 0.20 | Sand grain of 1 to 4 mm, pits of 0.4 to 2 mm, rubbed bumps | **Estimated**: no close photo found |
| `dirty_steel` | 1.0 | Brown dust, grease, runs along v, splashes | [Rusty Metal 02](https://polyhaven.com/a/rusty_metal_02), [Rusty Metal Sheet](https://polyhaven.com/a/rusty_metal_sheet) |
| `galvanised_steel` | 0.40 | Angular crystals of 5 to 30 mm | [Feuerverzinkte Oberfläche](https://commons.wikimedia.org/wiki/File:Feuerverzinkte_Oberfl%C3%A4che.jpg), [Galvanizers Association of Australia](https://www.gaa.com.au/aesthetic-of-hdg/) |
| `perforated_sheet` | 0.10 | Holes of 2.8 mm every 5 mm | [Sheet Metal 002](https://ambientcg.com/view?id=SheetMetal002). Size **estimated** |
| `ribbed_sheet` | 1.60 | Ribs 22 mm high every 200 mm. At 0.40, ribs every 50 mm | [Box Profile Metal Sheet](https://polyhaven.com/a/box_profile_metal_sheet), [Corrugated Iron 02](https://polyhaven.com/a/corrugated_iron_02) |
| `composite_panel` | 1.0 | Long mould waves, faint cloth print every 8 mm, washing marks | **Estimated**: no close photo found |
| `limestone_blocks` | 2.40 | Courses of 360 to 456 mm, stones of 330 to 870 mm, joints of about 10 mm | [Large Sandstone Blocks](https://polyhaven.com/a/large_sandstone_blocks), [White Sandstone Blocks 02](https://polyhaven.com/a/white_sandstone_blocks_02) |
| `render_wall` | 2.50 | Floated grain of 1 mm, runs, thin cracks | [Plaster 001](https://ambientcg.com/view?id=Plaster001), [Painted Plaster 017](https://ambientcg.com/view?id=PaintedPlaster017) |
| `concrete_wall` | 2.40 | Two plywood sheets of 1.2 x 2.4 m, tie holes, air bubbles | [Concrete Wall 008](https://polyhaven.com/a/concrete_wall_008) |
| `roof_tiles` | 2.0 | Covers every 222 mm, courses of 333 mm | [Clay Roof Tiles 02](https://polyhaven.com/a/clay_roof_tiles_02). An exposed length of 322 mm and 13.5 covers per m² are usual, from a search summary of the Chausson data sheets, not opened |
| `wood_planks` | 1.20 | Planks of 150 mm along v, gaps of 3 mm | [Weathered Planks](https://polyhaven.com/a/weathered_planks), [Wood Floor 040](https://ambientcg.com/view?id=WoodFloor040) |
| `brick_wall` | 1.40 | Bricks of 220 x 60 mm, joints of 10 mm | [Brick Wall 10](https://polyhaven.com/a/brick_wall_10), [Brick Wall 005](https://polyhaven.com/a/brick_wall_005) |
| `painted_wood` | 0.60 | Brush marks and grain along v, a few flakes to the wood | [Wood Peeling Paint Weathered](https://polyhaven.com/a/wood_peeling_paint_weathered), [Painted Wood 007 A](https://ambientcg.com/view?id=PaintedWood007A) |
| `textured_paint` | 0.15 | Soft bumps that touch each other, about every 1.5 mm, 0.1 mm high. At 0.50, the thick coating of the ceilings | [Desk of B 82500](https://commons.wikimedia.org/wiki/File:Pupitre_Bibi_82500.jpg) |
| `patterned_velour` | 0.20 | The pile of `seat_fabric`, with a motif every 50 mm: a dash of 25 mm and two parallelograms | [Seats of X 76500](https://commons.wikimedia.org/wiki/File:Int%C3%A9rieur_d%27un_TER_X_76500_SNCF_3_%282019%29.jpg), [corner bench](http://autorails.free.fr/Agc/DSCI0024.JPG). Pitch **estimated** |
| `coated_fabric` | 0.10 | Plain weave of 1 mm threads half drowned in rubber. At 0.075, a roller blind | Bellows of [B 82500 at Retiers](https://commons.wikimedia.org/wiki/File:Retiers_gare_-_B_82500_01.JPG), from afar. The weave is **estimated** |
| `bristles` | 0.05 | Hairs of 0.25 mm along v, some across the others | **Estimated**: no close photo found |
| `smudged_glass` | 0.30 | Flat. Finger marks, wiping arcs and dust, in the roughness. At 0.15, sooty glaze | **Estimated**: no close photo found |
| `speckled_laminate` | 0.20 | Grains of 0.5 to 1.5 mm | [Tables of B 81500](https://commons.wikimedia.org/wiki/File:Int%C3%A9rieur_de_SNCF_Class_B_81500_3.jpg), from afar. The grain is **estimated** |
| `anodised_aluminium` | 0.15 | Fine grain, faint extrusion lines along v | **Estimated**: no close photo found |
| `grooved_aluminium` | 0.16 | Grooves along v every 8 mm, 1.5 mm deep | Floor of the gangway of [X 76500](https://commons.wikimedia.org/wiki/File:Int%C3%A9rieur_d%27un_TER_X_76500_SNCF_4_%282019%29.jpg). Sizes **estimated** |
| `worn_steel` | 0.20 | Crossed scratches, pits, faint heat stains | [Coupler](https://commons.wikimedia.org/wiki/File:Attelage_Scharfenberg_P1100504.jpg) |
| `wire_braid` | 0.03 | Strands of 1.5 mm, six wires each, crossed at 45 degrees | **Estimated**: no close photo found |
| `dusty_paint` | 0.80 | Brown film, runs along v, rubbed patches | Bogies of [B 82500 at Retiers](https://commons.wikimedia.org/wiki/File:Retiers_gare_-_B_82500_01.JPG) |
| `old_paint` | 0.60 | Brushed coats, chips of 1 to 15 mm, rust runs | Columns of the shed of [Sète](https://commons.wikimedia.org/wiki/File:S%C3%A8te_TER_TGV_2026_28.jpg), [Green Metal Rust](https://polyhaven.com/a/green_metal_rust) |
| `carved_stone` | 1.20 | No joint. Shells of 1 to 4 mm, rain runs, lichen | [Front of the station of Sète](https://commons.wikimedia.org/wiki/File:S%C3%A8te_station_2025_4.jpg) |
| `terracotta` | 0.60 | No tile. Sandy grain, firing clouds, soot, lichen | [Shelter of Vic-Mireval](https://commons.wikimedia.org/wiki/File:Mireval_gare_1.jpg), [Clay Roof Tiles](https://polyhaven.com/a/clay_roof_tiles) |
| `dirty_skylight` | 1.50 | Fibres, yellowing and dirt in long streaks | Rooflights of [Sète](https://commons.wikimedia.org/wiki/File:Gare_de_S%C3%A8te_2023_12.jpg) |

The Poly Haven and ambientCG scans are CC0. They were only looked at, like the photos. The relief depths are **estimated**.

## Missing

Close photos of the fastenings, of a switch at Sète and of the salt marsh ground, the seats, the floor and the desk of the Z 27500, and one evenly lit photo of each surface with a ruler (see section 5 of the survey).

## Scanned walls

Used under CC0 1.0. `masonry.py` downloads them once into `build/material_sources/`, and makes sheets of four repetitions by two where no part comes back in a line. Average colours are **estimated**. The size is that of a sheet, along then up: some are larger than the real wall, so that their stones suit a structure of the railway.

| Sheet | Size | Scan, Poly Haven |
|---|---|---|
| `masonry_concrete` | 8 x 4 m | [Concrete Layers 02](https://polyhaven.com/a/concrete_layers_02) |
| `masonry_shotcrete` | 8 x 4 m | [Rough Concrete](https://polyhaven.com/a/rough_concrete), enlarged |
| `masonry_cut_stone` | 12 x 6 m | [Sandstone Blocks 05](https://polyhaven.com/a/sandstone_blocks_05) |
| `masonry_rubble` | 9.2 x 4.6 m | [Rock Wall 04](https://polyhaven.com/a/rock_wall_04) |
| `masonry_rock_blocks` | 12 x 6 m | [Japanese Stone Wall](https://polyhaven.com/a/japanese_stone_wall), enlarged |
| `masonry_brick` | 12 x 6 m | [Brick Wall 006](https://polyhaven.com/a/brick_wall_006) |
| `masonry_dark_brick` | 12 x 6 m | [Brick Wall 001](https://polyhaven.com/a/brick_wall_001) |
| `masonry_rock` | 16 x 8 m | [Rock Face 03](https://polyhaven.com/a/rock_face_03), enlarged |
