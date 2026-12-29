# Ordinary bridges between Nîmes and Avignon: references

86 models: 20 over the line, 66 under it. The Rhône bridge, the viaducts of Beaucaire and of the Durance, the tunnel, the high-speed bridge of Nîmes-Pont-du-Gard and the covered trench are in `assets/cad/rhone_line_structures`. No photo is stored in the project.

- `over_line.py`: road and rail decks, mostly from the table `DECKS`.
- `under_line.py`: small bridges from the table `OPENINGS` with the shape of `assets/cad/rail_bridges`, stone viaducts, and the flyover of Tarascon.

Names follow the kilometre point of SNCF where no street name is known. Line 810000 has KP 0 to 27, line 830000 has KP 741 to 763.

## Placing the models

- **Origin**: midway between the two tracks, or on the track where there is only one, at the top of the rail. `tarascon_rail_flyover` has its origin on the upper track.
- **+X** follows the track towards Sète, **+Z** points to its right.
- Places and heights are those of the track laid in `avignon_narbonne` on 2026-12-28. If the track moves, the bridges move with it.
- Under every bridge of the second table the tracks need a structure of type bridge, as long as the opening with 1 m on each side. Otherwise the terrain fills the opening.

### Over the line

| Model | Lambert-93 | Plane of the route | Heading of +Z, L93 | Heading of +Z, route | Rail, NGF |
|---|---|---|---|---|---|
| `nimes_yard_flyover` | 810774.4, 6306000.2 | 50455.08, 42891.07 | 318.6° | 319.2° | 51.64 |
| `justice_road_bridge` | 812446.2, 6306445.4 | 52130.97, 43319.63 | 3.7° | 4.3° | 48.73 |
| `a9_nimes_motorway_bridge` | 813927.7, 6306110.2 | 53608.97, 42969.88 | 11.8° | 12.4° | 46.26 |
| `mas_du_sorbier_road_bridge` | 813949.6, 6306104.2 | 53630.89, 42963.67 | 18.3° | 18.8° | 46.19 |
| `kp_20_82_road_bridge` | 815275.9, 6305593.4 | 54951.93, 42439.82 | 21.1° | 21.7° | 44.21 |
| `kp_17_68_road_bridge` | 818205.4, 6304463.0 | 57869.84, 41280.60 | 21.1° | 21.7° | 52.78 |
| `kp_17_64_road_bridge` | 818239.7, 6304449.8 | 57904.01, 41267.03 | 21.1° | 21.7° | 52.90 |
| `bellegarde_road_bridge` | 820154.5, 6303711.0 | 59811.14, 40509.36 | 21.1° | 21.7° | 59.10 |
| `saint_gervasy_rail_flyover` | 820878.4, 6303399.6 | 60531.92, 40190.85 | 28.1° | 28.7° | 60.39 |
| `pont_du_gard_access_road_bridge` | 821000.2, 6303331.9 | 60652.96, 40121.93 | 30.1° | 30.6° | 60.39 |
| `kp_9_99_road_bridge` | 824314.9, 6300076.0 | 63934.84, 36833.56 | 19.2° | 19.8° | 60.01 |
| `kp_5_62_road_bridge` | 828125.3, 6301806.9 | 67761.90, 38526.12 | 318.3° | 318.9° | 29.71 |
| `kp_4_23_road_bridge` | 829303.7, 6302494.7 | 68946.98, 39202.11 | 349.3° | 349.8° | 20.68 |
| `kp_758_55_road_bridge` | 836432.9, 6304351.6 | 76093.86, 40987.34 | 336.5° | 337.1° | 13.46 |
| `frigolet_road_bridge` | 840164.0, 6306478.2 | 79845.93, 43076.14 | 332.4° | 333.0° | 20.03 |
| `barbentane_road_bridge` | 843248.6, 6312496.5 | 82991.03, 49062.99 | 291.6° | 292.2° | 21.19 |
| `villeneuve_rail_bridge_west` | 843893.9, 6316928.1 | 83680.96, 53488.00 | 268.5° | 269.1° | 22.36 |
| `prefex_footbridge` | 843896.1, 6316995.2 | 83683.80, 53555.02 | 275.2° | 275.8° | 22.46 |
| `villeneuve_rail_bridge_east` | 844004.3, 6316994.3 | 83791.95, 53553.00 | 271.6° | 272.2° | 22.11 |
| `gigognan_road_bridge` | 844235.9, 6315744.5 | 84010.94, 52300.98 | 248.6° | 249.2° | 21.93 |

### Under the line

| Model | Lambert-93 | Plane of the route | Heading of +Z, L93 | Heading of +Z, route | Rail, NGF |
|---|---|---|---|---|---|
| `kp_25_98_rail_bridge` | 810513.3, 6305633.8 | 50190.36, 42527.27 | 292.7° | 293.3° | 50.21 |
| `kp_24_77_rail_bridge` | 811477.6, 6306299.8 | 51161.11, 43183.62 | 343.8° | 344.4° | 51.74 |
| `kp_24_46_rail_bridge` | 811766.7, 6306375.3 | 51450.94, 43256.33 | 348.5° | 349.1° | 51.65 |
| `kp_21_55_rail_bridge` | 814583.2, 6305860.7 | 54261.97, 42713.93 | 21.1° | 21.7° | 44.47 |
| `kp_21_27_rail_bridge` | 814844.1, 6305760.0 | 54521.87, 42610.67 | 21.1° | 21.7° | 44.37 |
| `kp_21_02_rail_bridge` | 815084.1, 6305667.4 | 54760.89, 42515.72 | 21.1° | 21.7° | 44.28 |
| `vistre_rail_bridge` | 815348.3, 6305565.4 | 55024.07, 42411.16 | 21.1° | 21.7° | 44.18 |
| `kp_20_28_rail_bridge` | 815769.7, 6305402.9 | 55443.77, 42244.42 | 21.1° | 21.7° | 44.23 |
| `kp_17_29_rail_bridge` | 818558.0, 6304327.0 | 58221.03, 41141.08 | 21.1° | 21.7° | 54.29 |
| `kp_16_44_rail_bridge` | 819352.1, 6304020.6 | 59011.95, 40826.87 | 21.1° | 21.7° | 56.48 |
| `kp_13_23_rail_bridge` | 822084.2, 6302416.4 | 61727.72, 39195.76 | 48.7° | 49.2° | 60.47 |
| `kp_12_47_rail_bridge` | 822587.2, 6301844.5 | 62224.94, 38618.95 | 48.7° | 49.2° | 60.52 |
| `kp_8_23_viaduct` | 825767.4, 6300778.2 | 65394.09, 37521.14 | 320.9° | 321.5° | 48.76 |
| `kp_7_56_rail_bridge` | 826372.8, 6301051.7 | 66002.13, 37788.59 | 341.4° | 341.9° | 44.06 |
| `kp_7_08_viaduct` | 826836.6, 6301163.0 | 66466.97, 37895.20 | 350.7° | 351.3° | 40.71 |
| `kp_6_57_rail_bridge` | 827336.5, 6301283.9 | 66967.96, 38011.10 | 339.4° | 340.0° | 37.09 |
| `kp_6_29_rail_bridge` | 827584.6, 6301396.9 | 67217.20, 38121.63 | 331.6° | 332.2° | 35.05 |
| `kp_4_89_viaduct` | 828686.8, 6302260.7 | 68327.84, 38974.27 | 329.2° | 329.8° | 25.23 |
| `kp_4_68_rail_bridge` | 828880.1, 6302361.2 | 68522.06, 39072.87 | 335.8° | 336.4° | 23.73 |
| `kp_4_42_rail_bridge` | 829123.1, 6302451.1 | 68765.92, 39160.28 | 343.6° | 344.2° | 21.96 |
| `kp_2_89_rail_bridge` | 830612.7, 6302332.1 | 70254.14, 39026.37 | 20.5° | 21.1° | 11.98 |
| `kp_2_52_rail_bridge` | 830944.0, 6302166.6 | 70583.78, 38857.63 | 29.5° | 30.1° | 11.69 |
| `kp_1_80_rail_bridge` | 831614.3, 6301877.9 | 71251.09, 38562.29 | 13.2° | 13.7° | 12.37 |
| `canal_du_rhone_a_sete_rail_bridge` | 832500.6, 6301746.2 | 72135.95, 38421.65 | 8.2° | 8.8° | 17.50 |
| `tarascon_station_rail_bridge` | 833539.3, 6301704.8 | 73174.08, 38369.84 | 332.3° | 332.9° | 16.96 |
| `tarascon_street_viaduct` | 833755.2, 6301818.9 | 73391.10, 38481.82 | 332.1° | 332.7° | 15.89 |
| `kp_762_74_rail_bridge` | 833900.7, 6301378.4 | 73532.20, 38039.94 | 286.0° | 286.6° | 11.88 |
| `kp_762_45_rail_bridge` | 833981.6, 6301659.4 | 73615.83, 38320.05 | 286.1° | 286.6° | 11.70 |
| `kp_762_38_rail_bridge` | 834000.0, 6301723.6 | 73634.94, 38384.02 | 286.1° | 286.6° | 11.65 |
| `tarascon_rail_flyover` | 834108.3, 6302101.7 | 73746.95, 38761.03 | 300.9° | 301.5° | 17.02 |
| `kp_761_84_rail_bridge` | 834149.7, 6302248.2 | 73789.82, 38907.05 | 285.3° | 285.9° | 11.62 |
| `tarascon_north_vault` | 834177.8, 6302246.4 | 73817.90, 38905.03 | 288.1° | 288.7° | 16.08 |
| `kp_761_04_rail_bridge` | 834417.6, 6303007.7 | 74065.29, 39663.84 | 298.3° | 298.9° | 11.81 |
| `kp_759_89_rail_bridge` | 835211.4, 6303809.7 | 74867.12, 40457.77 | 331.1° | 331.7° | 12.02 |
| `kp_759_41_rail_bridge` | 835650.5, 6304011.1 | 75308.12, 40654.70 | 336.5° | 337.1° | 12.29 |
| `kp_759_22_rail_bridge` | 835818.6, 6304084.3 | 75476.93, 40726.17 | 336.5° | 337.1° | 12.74 |
| `kp_759_15_rail_bridge` | 835890.4, 6304115.5 | 75549.12, 40756.73 | 336.5° | 337.1° | 12.93 |
| `kp_758_22_rail_bridge` | 836739.8, 6304485.2 | 76402.07, 41117.82 | 336.5° | 337.1° | 13.81 |
| `kp_757_51_rail_bridge` | 837378.7, 6304794.8 | 77044.00, 41421.01 | 322.6° | 323.2° | 14.56 |
| `kp_757_04_rail_bridge` | 837705.9, 6305128.6 | 77374.58, 41751.41 | 313.8° | 314.3° | 15.05 |
| `kp_756_81_rail_bridge` | 837882.8, 6305279.0 | 77552.95, 41900.08 | 326.8° | 327.4° | 15.29 |
| `kp_756_34_rail_bridge` | 838298.5, 6305503.5 | 77970.84, 42120.31 | 332.4° | 333.0° | 15.91 |
| `kp_755_79_rail_bridge` | 838782.1, 6305756.2 | 78456.95, 42368.10 | 332.4° | 333.0° | 17.04 |
| `kp_754_35_rail_bridge` | 840062.5, 6306425.1 | 79743.93, 43024.15 | 332.4° | 333.0° | 20.02 |
| `kp_753_63_rail_bridge` | 840661.8, 6306816.0 | 80347.09, 43408.90 | 315.0° | 315.6° | 19.60 |
| `kp_753_24_rail_bridge` | 840897.3, 6307121.6 | 80585.72, 43712.17 | 300.2° | 300.8° | 19.37 |
| `kp_751_74_rail_bridge` | 841514.5, 6308488.0 | 81216.61, 45072.24 | 300.8° | 301.4° | 19.23 |
| `kp_749_52_rail_bridge` | 842490.6, 6310419.8 | 82212.09, 46993.99 | 277.3° | 277.9° | 20.27 |
| `kp_749_42_rail_bridge` | 842506.0, 6310518.8 | 82228.47, 47092.91 | 280.3° | 280.9° | 20.33 |
| `kp_745_88_rail_bridge` | 843772.9, 6313822.0 | 83528.67, 50383.14 | 291.6° | 292.2° | 24.37 |
| `kp_745_37_rail_bridge` | 843961.9, 6314299.6 | 83722.40, 50858.84 | 291.6° | 292.2° | 25.56 |
| `rocade_rail_bridge` | 843989.4, 6314369.2 | 83750.63, 50928.15 | 291.6° | 292.2° | 25.87 |
| `avignon_canal_rail_bridge_west` | 843896.6, 6316882.2 | 83683.19, 53442.02 | 265.0° | 265.6° | 21.85 |
| `avignon_canal_rail_bridge_east` | 844009.0, 6316910.3 | 83795.85, 53468.98 | 261.8° | 262.4° | 21.76 |
| `avignon_street_rail_bridge` | 844400.3, 6317492.1 | 84193.01, 54046.86 | 355.4° | 356.0° | 22.72 |
| `avignon_station_street_rail_bridge` | 844704.3, 6317497.8 | 84497.07, 54049.46 | 358.8° | 359.4° | 23.07 |
| `avignon_station_south_rail_bridge` | 844705.6, 6317466.6 | 84498.05, 54018.32 | 8.4° | 9.0° | 22.85 |
| `avignon_boulevard_rail_bridge_south` | 845041.0, 6317472.7 | 84833.46, 54020.95 | 350.8° | 351.4° | 24.15 |
| `avignon_boulevard_rail_bridge_north` | 845055.9, 6317520.5 | 84848.92, 54068.61 | 358.7° | 359.3° | 23.30 |
| `avignon_east_rail_bridge_1` | 845238.2, 6317517.0 | 85031.13, 54063.31 | 348.9° | 349.4° | 23.43 |
| `avignon_east_rail_bridge_2` | 845359.9, 6317526.4 | 85152.91, 54071.47 | 356.1° | 356.6° | 23.50 |
| `avignon_east_rail_bridge_3` | 845571.2, 6317556.7 | 85364.52, 54099.67 | 343.4° | 344.0° | 23.64 |
| `avignon_east_rail_bridge_4` | 845675.0, 6317599.5 | 85468.81, 54141.41 | 334.2° | 334.8° | 23.71 |
| `avignon_east_rail_bridge_5` | 845782.3, 6317663.5 | 85576.77, 54204.32 | 323.9° | 324.5° | 23.77 |
| `avignon_east_rail_bridge_6` | 845939.2, 6317821.6 | 85735.23, 54360.83 | 305.6° | 306.2° | 24.06 |
| `avignon_east_rail_bridge_7` | 846039.2, 6317983.8 | 85836.89, 54522.06 | 298.7° | 299.3° | 24.44 |

## Photos

From [Panoramax](https://panoramax.fr), CC BY-SA 4.0 or Licence Ouverte 2.0.

| Model | What it shows | Pictures |
|---|---|---|
| `kp_25_98` | Vault beside two flat spans, stone and concrete | [2022](https://api.panoramax.xyz/#focus=pic&pic=3b0d428b-16d5-456d-a96c-db8c3b3b442e), [2026](https://api.panoramax.xyz/#focus=pic&pic=eb0a684e-d76e-403d-89e8-ba911e1d37d7) |
| `nimes_yard_flyover` | Winged pier, from a train | [2016](https://api.panoramax.xyz/#focus=pic&pic=a2637b83-7839-4fcd-bdcc-5215e89b2a12), [2016](https://api.panoramax.xyz/#focus=pic&pic=26e98904-8626-44b6-87bb-8b0e459820b0) |
| `justice_road_bridge` | Concrete balustrade between two roads | [2022](https://api.panoramax.xyz/#focus=pic&pic=be44d666-d72f-4164-973d-5cbe69263b5a), [2026](https://api.panoramax.xyz/#focus=pic&pic=155ae705-780f-4d0c-9d8c-10956006b22c) |
| `a9_nimes_motorway_bridge` | Trusses from the road, and the underside from a train | [2016](https://api.panoramax.xyz/#focus=pic&pic=196461a7-b1c7-4c42-9ce6-f46ae6b1b962), [2018](https://api.panoramax.xyz/#focus=pic&pic=3f90e416-0fa8-4733-a8d8-298c6ed3b025) |
| `a9_nimes_motorway_bridge`, `mas_du_sorbier` | Truss from close by, stone abutment of the small bridge | [2016](https://api.panoramax.xyz/#focus=pic&pic=b9e2f544-371d-4f8d-ba90-0ab09db1dfac), [2026](https://api.panoramax.xyz/#focus=pic&pic=0d53e702-1a50-499c-855c-4bf118fdce3b) |
| `kp_20_82_road_bridge` | Three rails, mesh screens | [2023](https://api.panoramax.xyz/#focus=pic&pic=ab827583-d5d4-40d4-a935-db6c001972d9), [2022](https://api.panoramax.xyz/#focus=pic&pic=90d0f85d-82aa-4af2-a930-8d24832cbef4) |
| `kp_17_68_road_bridge` | Three rails, mesh screens | [2023](https://api.panoramax.xyz/#focus=pic&pic=15b776d5-2b29-4e27-9e5a-006d34c494fb) |
| `bellegarde_road_bridge` | Concrete posts and rails, screens | [2016](https://api.panoramax.xyz/#focus=pic&pic=4d43c525-63c2-434f-9c42-f4dd7743b5cf), [2023](https://api.panoramax.xyz/#focus=pic&pic=b32696d4-99d5-4618-8b88-6c477630b5f5) |
| `tarascon_station_rail_bridge` | Vault, wing walls | [2026](https://api.panoramax.xyz/#focus=pic&pic=9a7775fe-fedc-40d4-a2a0-4f39c15555af), [2026](https://api.panoramax.xyz/#focus=pic&pic=cdc22fe9-7463-48b6-9152-f3893953bd33) |
| `tarascon_street_viaduct` | Flat arches over the streets, small arches, blind arches, pilasters | [2026](https://api.panoramax.xyz/#focus=pic&pic=ef6b4ce3-4797-4204-9792-f1d1dec275bc), [2026](https://api.panoramax.xyz/#focus=pic&pic=21849e2a-03e5-457c-b8a4-c03e6cb32929) |
| `kp_762_74` | Concrete box, railing | [2026](https://api.panoramax.xyz/#focus=pic&pic=5e656829-c801-4060-a0b1-f0b7b23dec53), [2026](https://api.panoramax.xyz/#focus=pic&pic=1894653d-3ff9-46ad-905c-949139f4060d) |
| `kp_762_38` | Two spans, stone abutments | [2026](https://api.panoramax.xyz/#focus=pic&pic=6b5284f4-bfd2-4439-ac08-1e002ffe8cbf), [2026](https://api.panoramax.xyz/#focus=pic&pic=f1a6a6b4-648d-4055-96ae-f9038895d20e) |
| `tarascon_north_vault` | Stone vault and wing walls | [2026](https://api.panoramax.xyz/#focus=pic&pic=2fd6b006-d106-4129-9342-ec4f24ae617e), [2026](https://api.panoramax.xyz/#focus=pic&pic=a4c4fad6-7d02-4bb4-b016-4de2f39d0e1b) |
| `kp_761_04` | Two skewed spans | [2026](https://api.panoramax.xyz/#focus=pic&pic=4c3bf97b-6576-4efd-a532-53b5998d0781), [2026](https://api.panoramax.xyz/#focus=pic&pic=34e144d3-c0e7-4b4d-9987-b9ef73f92c9f) |
| `kp_759_41` | Concrete frame | [2026](https://api.panoramax.xyz/#focus=pic&pic=a204dc90-e3c5-4fce-8006-1c8032b4bf8f), [2026](https://api.panoramax.xyz/#focus=pic&pic=472731d6-432d-46c2-8097-e0b6805d8733) |
| `kp_759_22` | Slab on stone abutments | [2026](https://api.panoramax.xyz/#focus=pic&pic=45700502-a3da-4709-844b-370860de0beb), [2026](https://api.panoramax.xyz/#focus=pic&pic=7860bb4f-e69d-47ab-bd45-7c9aae949edb) |
| `kp_758_22` | Slab, from far | [2026](https://api.panoramax.xyz/#focus=pic&pic=28e1cb00-1a87-4e51-acf2-91f0b4dede1d) |
| `kp_757_04` | Slab on stone abutments | [2026](https://api.panoramax.xyz/#focus=pic&pic=b7a78253-a8ad-4818-892c-ea5a6d6d1cdb), [2026](https://api.panoramax.xyz/#focus=pic&pic=74029b5e-10b0-4616-bebc-f40e0b68d6da) |
| `kp_755_79` | Stone vault with a cornice | [2026](https://api.panoramax.xyz/#focus=pic&pic=5d8efd82-0939-4b02-a9e2-f5cc2a7d5965), [2026](https://api.panoramax.xyz/#focus=pic&pic=11efe21f-b844-47bc-b082-7db8f89fdaa3) |
| `kp_754_35` | Two low spans | [2026](https://api.panoramax.xyz/#focus=pic&pic=8fe07790-97d0-44e8-aa22-b8d02dadd33d), [2026](https://api.panoramax.xyz/#focus=pic&pic=9af8b585-2809-412f-8e9d-0ea8a49025df) |
| `frigolet_road_bridge` | Green railing | [2026](https://api.panoramax.xyz/#focus=pic&pic=dbee5951-b62d-488f-bf30-3fb41c34bc3b), [2026](https://api.panoramax.xyz/#focus=pic&pic=c1c7d2d7-5054-4318-ab0c-b818cc05dcae) |
| `kp_753_63` | Concrete slab | [2026](https://api.panoramax.xyz/#focus=pic&pic=0d790687-283d-4364-bce2-d0fce3282363), [2026](https://api.panoramax.xyz/#focus=pic&pic=59ec25e1-83ae-4f12-97ba-2b3fbac9e941) |
| `kp_749_52` | Slab on abutments | [2026](https://api.panoramax.xyz/#focus=pic&pic=f9be5a9a-75a9-49cf-9db1-8bbfb85bacde), [2026](https://api.panoramax.xyz/#focus=pic&pic=da9bc236-c283-40d2-be16-b3b20a13dc31) |
| `barbentane_road_bridge` | Three steel rails | [2025](https://api.panoramax.xyz/#focus=pic&pic=55f9a90f-5a3f-417c-8d7b-8994a46c54c5), [2025](https://api.panoramax.xyz/#focus=pic&pic=878f54bf-3b2c-4004-98ff-aaa6415ff6e8) |
| `kp_745_88` | Concrete slab and walls | [2025](https://api.panoramax.xyz/#focus=pic&pic=d7143f5d-b4e3-4cec-b69d-b74f6a5aa3b9), [2025](https://api.panoramax.xyz/#focus=pic&pic=ad272cd2-f8bc-4844-9483-c407b57d4599) |
| `avignon_canal_rail_bridge_west` | Concrete spans on piers | [2025](https://api.panoramax.xyz/#focus=pic&pic=b26c9cc3-8469-439f-b06f-f50568a233ba), [2025](https://api.panoramax.xyz/#focus=pic&pic=f0c72f5a-1ed2-476e-ac07-4eedc4131810) |
| `rocade_rail_bridge` | Abutment with pebbles | [2019](https://api.panoramax.xyz/#focus=pic&pic=1ad5f4c2-6ac7-4073-8d4d-15af6a997065), [2025](https://api.panoramax.xyz/#focus=pic&pic=01e8c4db-4d8d-41c9-b6d6-b48e5ac0a9f0) |
| `avignon_canal_rail_bridge_east` | Vault on a stone pier | [2025](https://api.panoramax.xyz/#focus=pic&pic=2053e428-8cc0-486d-9e1a-28fccf11de32), [2025](https://api.panoramax.xyz/#focus=pic&pic=bcc5b0d0-74af-454b-a5b2-027b556d9f08) |
| `gigognan_road_bridge` | Barriers, leaning glazed screen | [2017](https://api.panoramax.xyz/#focus=pic&pic=5f264657-7f80-4086-a71d-01061962460f), [2025](https://api.panoramax.xyz/#focus=pic&pic=3c1852ee-3b15-4196-bfef-696af581da52) |
| `gigognan_road_bridge` | Precast panels on the other side | [2017](https://api.panoramax.xyz/#focus=pic&pic=1097cb82-2e3f-4876-92e8-6368172356ed), [2025](https://api.panoramax.xyz/#focus=pic&pic=789f58c1-4770-4ace-8925-c97fc8a485b5) |
| `avignon_street_rail_bridge` | Columns in the middle of the street | [2016](https://api.panoramax.xyz/#focus=pic&pic=9c88b343-0c90-48cb-a592-706f2089299e), [2024](https://api.panoramax.xyz/#focus=pic&pic=73ae37bd-27bb-4420-b4e2-57965f8f0b4a) |
| `avignon_boulevard_rail_bridge_south` | Columns, stone walls | [2024](https://api.panoramax.xyz/#focus=pic&pic=33fdfd0d-9d0e-4358-8563-109af857187f), [2024](https://api.panoramax.xyz/#focus=pic&pic=7de71dfd-ffab-4fe3-add2-c38c10626e8d) |
| `avignon_boulevard_rail_bridge_north` | Columns, stone walls | [2019](https://api.panoramax.xyz/#focus=pic&pic=e7ce91b6-bdd8-4d9a-8296-fb58326d3e7e), [2016](https://api.panoramax.xyz/#focus=pic&pic=bbb8a22b-b1e2-4068-8fe0-bf6ab05ad41a) |
| `avignon_east_rail_bridge_1` | Steel edge beam, stone walls | [2024](https://api.panoramax.xyz/#focus=pic&pic=3335f7d8-cfb1-4133-a85a-2cea6bd6efba), [2019](https://api.panoramax.xyz/#focus=pic&pic=cd07be8c-6ef3-4c74-bcc7-5c6a2387aa73) |
| `avignon_east_rail_bridge_3` | Under the deck | [2025](https://api.panoramax.xyz/#focus=pic&pic=93ffa93f-0554-4b82-ac8d-881cebfe547f), [2025](https://api.panoramax.xyz/#focus=pic&pic=4bb6a114-2637-4858-b6ae-7f6d99f7c7f1) |
| `avignon_east_rail_bridge_5` | Two spans, stone piers | [2017](https://api.panoramax.xyz/#focus=pic&pic=01ed8dc6-bbe3-4445-b551-7c90344818b6), [2024](https://api.panoramax.xyz/#focus=pic&pic=ebcac250-4c6c-4d5e-acb1-407ca8a565a8) |
| `avignon_east_rail_bridge_6` | Two spans between vaults | [2017](https://api.panoramax.xyz/#focus=pic&pic=16ad1782-c71a-4745-b6ff-bff5be7cac82), [2024](https://api.panoramax.xyz/#focus=pic&pic=628f72cf-3f9a-40e0-86b2-6cf4a65c5f68) |

**Not found**: every bridge between KP 13.3 and KP 0.9 of line 810000 (Pont-du-Gard to Beaucaire), both connections in the shape of a covered box, the Prefex footbridge, and the bridges of Villeneuve seen from the line.

## Dimensions

| Dimension | Status |
|---|---|
| Edges, skew, height and ends of the decks over the line | measured, IGN LiDAR HD, about 0.3 m |
| Openings, width of the deck and ground under the line | measured, IGN LiDAR HD, about 0.3 m |
| Decks over the tracks | at least 5.72 m above the rail for roads and 5.6 m for railways: the contact wire of the game is at 5.5 m. The thickness of the lowest decks is reduced for that |
| Trusses of the A9 | ends measured on the orthophoto, 144 m; height 4.2 m above the road and 30 panels estimated on the photos; places of the piers **assumed** |
| Supports of the other bridges over the line | shape from the photos where there is one, places **assumed** |
| Viaducts at KP 8.23, 7.08 and 4.89 | length, width and height measured; number and shape of the arches **assumed**. The buttresses at KP 8.23 are measured |
| Street viaduct of Tarascon | length and height measured, shape from photos, number of small arches estimated |
| Vaults at KP 4.68 and 753.24 | **assumed** |
| Slabs between KP 24.8 and KP 0.9 | openings measured, slab on stone abutments **assumed** |

## Found on the way

- Under the flyover of Tarascon, the LiDAR shows the two tracks of the Marseille line at 10.4 m NGF where the laid track is at 11.6 m: about 1 m too high. The slab is thinner than the real one for that, and leaves 4.31 m above the laid rail: the catenary still goes through it.
- At KP 8.23 the laid tracks are about 1.8 m to the left of the real ones. The viaduct is centred on the laid tracks.
- Not modelled, no opening seen on the LiDAR: KP 25.300, 23.479, 23.338, 22.324, 19.943, 14.081, 11.866 and 9.372, and the culvert of the Canal Puy.
- KP 23.776 of the survey is the road bridge of the Justice: nothing passes under the track there.

## Missing

Seen by the check of the editor ("Bridge missing?") after placing, not modelled on purpose. Places are in the plane of the route.

| Place | Segment, distances | What it is |
|---|---|---|
| 83878.8, 53821.1, near KP 742.2 | 306, 369 to 410 m | Skewed slab about 45 m long: the right-hand track crosses over another railway, 6 m lower. Same kind as `tarascon_rail_flyover` |
| 84832.6, 54030.6, Avignon-Centre | 305, 210 to 228 m | Deck of the lower track and its platform over the boulevard, between `avignon_boulevard_rail_bridge_south` and `_north`, about 18 m wide |
| 72272.9, 38400.9, near KP 0.75, Beaucaire | 309, 2426 to 2448 m, and 314, 344 to 368 m | Last 60 m of the Rhône bridge on the Beaucaire side: openings over two paths, and a pier with round turrets on both sides |

## Rebuilding

From the project root, for each model of `MODELS`, with the script it belongs to. All stay under 21,000 triangles at full detail.

```powershell
cad run assets/cad/rhone_line_bridges/under_line.py kp_21_55_rail_bridge
```

```powershell
uv run assets/cad/shared/trim_overlaps.py kp_21_55_rail_bridge
```

```powershell
& "C:\Program Files\Blender Foundation\Blender 5.3\blender.exe" --background --factory-startup --python assets/blender/optimize_building.py -- --script assets/cad/shared/structure_document.py --model kp_21_55_rail_bridge --output build/kp_21_55_rail_bridge/model.glb --max-triangles 14000 --expect kp_21_55_rail_bridge
```

Textures, see `assets/cad/structure_paint`: `bridge_concrete_painted`, 512, `tile=8`, on `bridge_concrete`; `bridge_masonry_painted`, 1024, `tile=8`, on `weathered_stone`, `viaduct_stone` and `rubble_stone`. The trusses of `a9_nimes_motorway_bridge` have their own: 2048, ground -1, `bridge_truss_paint`.
