# Ground and track materials: references

Every texture and stone here is drawn by `generate.py`. No photo or third-party texture is used in them. The photos below were opened on 27 December 2026 and are for looking only.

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

## Missing

Close photos of the fastenings, of a switch at Sète and of the salt marsh ground, and one evenly lit photo of each surface with a ruler (see section 5 of the survey).
