# SNCF Corail coaches

Passenger coaches of the SNCF, 3,786 built from 1975 to 1988 (2,335 Vtu with a saloon, 1,451 Vu with compartments). Air conditioning, Y 32 bogies, 160 or 200 km/h. Three of them are modelled, in the livery they were delivered in, as photographed together in the night trains at Cerbère around 2010, behind BB 26000: see the [references of the model](../../assets/cad/corail/REFERENCES.md).

| Coach | Folder | What |
|---|---|---|
| B11tu (Vtu 75) | `corail_b11tu` | Second class, saloon, 2+2, 88 seats |
| A10tu (Vtu 75) | `corail_a10tu` | First class, saloon, 2+1, 58 seats |
| B10c10ux (Vu 75) | `corail_couchette` | Second class couchettes, ten compartments of six berths and one for the attendant, 60 berths |

| Value | Figure | Status | Source |
|---|---|---|---|
| Length over buffers | 26.400 m | confirmed | [WIK], [TEC] |
| Width, height | 2.825, 4.050 m | confirmed | [WIK] |
| Distance between pivots | 18.306 m (Vtu), 19.000 m (Vu 75 and 78) | one source, agrees with the photos | [WIK] |
| Bogie Y 32: wheelbase | 2.560 m | confirmed, painted on the bogie | photos |
| Wheel diameter | 0.920 m | estimated, usual for a coach, agrees with the photos | - |
| Tare | 42 t | confirmed for the family, the same for the three here | [WIK], [TEC] |
| Seats | 88, 58, 60 berths | confirmed | [WIK] |
| Top speed | 160 km/h before renovation, 200 for some | confirmed | [WIK], [OPE] |
| Wheel slide protection | fitted | confirmed | [WIK] |
| Brakes | two discs on each axle, no blocks | seen on the photos | - |
| Doors | folding, one on each side of each end | confirmed for the Vtu 75 to 80; the couchette coaches have the same | [COP], [DEW] |
| Payload, brake force, running resistance, door times | see `vehicle.ron` | estimated | - |

- On a Vtu the doors stand about 1.5 m from the ends: the toilets are beyond them, at one end only, where the small windows are. On a Vu they are at the very ends.
- No cab and no headlights. Two red lamps at each end.

**Consists**: each coach alone, `corail_7_day` (two first class, five second), `corail_6_night` (one second class and five couchette coaches) and `corail_bb26000_7`. Their compositions are invented.

[WIK]: https://fr.wikipedia.org/wiki/Voiture_Corail
[TEC]: https://www.techno-science.net/definition/1604.html
[OPE]: http://www.bb25187.eu/DocEnLigne/Doc_SNCF_Vu75/SNCF_Corail_VuVtu75_VL.pdf
[COP]: https://copeps.fr/actualites/gerance-des-voitures-vtu-sncf/
[DEW]: https://dewiki.de/Lexikon/Corail-Wagen
