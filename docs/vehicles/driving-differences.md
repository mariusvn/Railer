# What makes each train different to drive

Research of 2027-01-01. What the game does of it is [at the end](#in-the-game-since-2027-01-02). Each fact has its source and how far to trust it:

- **Rule**: official text of the EPSF. **Technical**: document on the equipment. **Driver**: a railwayman on a forum, one person's word. **Fan**: written by an enthusiast.

What could work on each desk: [desks.md](desks.md).

## By train

| Train | Traction | Electric brake | Air brake | What the driver feels |
|---|---|---|---|---|
| BB 63500 | Diesel: one lever for the engine | None | H7A valve, direct brake at the end of the traction lever | One hand does everything when shunting. Slow on the line |
| CC 6500 | Resistors, 48 notches passed one by one | Resistors, 25 notches | PBL 2, direct brake | Plan ahead: the notches come slowly |
| Z 7300 | Resistors, notches, no dial of the notches | Resistors | Two brake levers on the desk of its sister, the Z 7500 | An old machine in a modern shape: lamps tell where the notches are |
| BB 7200 | Chopper: a lever asks for a current, another one for a speed | Resistors. Energy back to the line on BB 7411 to 7440 only | PBL 2, direct brake | Smooth. The set speed pulls and brakes by itself |
| BB 26000 | Electronics, 320 kN at the start | Resistors, strong | PBL type, slow to react (drivers) | Holds a heavy train downhill with the electric brake alone |
| Corail | - | - | Electropneumatic, discs | The whole train brakes at once |
| Z 27500 | Inverters | Resistors | See [its sheet](z27500.md) | Already in the game |
| Z 56300 | Inverters, permanent magnets | Resistors on the roof | Discs in the middle, track brakes | Modern and quiet. Horn on a pedal. Very little found on its driving |

## Traction

**CC 6500** ([ACT], [APC], [EPF], technical)
- The wheel gives impulses. On the brake side: `P` prepare, `-` one notch back, `S` keep, `+` one notch more, `FR` all notches by themselves. `-` and `+` spring back to `S`. The traction side is the same with `PR` for all notches, read on a photo of the desk.
- Starts in series-parallel: notches 1 to 28. Then parallel: 29 to 48. Only notches 28 and 48 have no resistor left. Eight notches of field weakening.
- A lever gives a third coupling, all motors in series, to start gently under a weak overhead line. The wheel must go back to 0 to leave it.
- The notches are slower than on other locomotives of its time: "you always have to think ahead" ([ACT]).
- Two gears, changed by hand at a stand, breaker open, brakes applied: 100 km/h for freight, 160 or 200 for passengers (220 at first). Starting effort 130 kN with the fast gear. With the slow one the sources disagree: 285 kN on the curve, 235 kN in the text of the same sheet ([EPF]).
- When it slips: a lamp, the notches stop, sand falls by itself ([APC]).

**Z 7300** ([Z2F], drivers; [Z2W])
- Contactors and resistors, no chopper, chosen for the price.
- Two couplings, then field weakening: 3 or 4 notches, the drivers disagree. Lamps show the resistors, series and parallel. No dial of the notches.
- An automatic mode keeps what the driver asked for and does it when it becomes possible. A current limiter always works.
- Staying on a resistor notch can melt the resistors (drivers, for machines of this kind, without a time).

**BB 7200** ([ACT], [ELE], technical)
- The wheel asks for a current. Another lever, on the right of the desk, has `F` brake, `0`, `T` traction, then a scale of speeds: `VI`.
- With a set speed, the wheel gives the largest current. The machine pulls, eases off near the speed, holds it, and brakes with the resistors when the train goes too fast. It only uses the brake of the locomotive, never to stop a train ([RC2], rule).
- BB 7343 to 7380 and 7411 to 7440: 100 km/h, no set speed, and less effort on the front motor, which the start lifts.
- 295 kN at the start, 4,040 kW ([B72]). No figure found for its electric brake.

**BB 26000** ([S26], drivers)
- Its electric brake held 1,800 t down a grade where the BB 27000 needed the air brake too.
- Its brake pipe empties slowly, and its compressor is a little small.
- No source found on its desk or its set speed.

**BB 63500** ([F63], a driver; docs of the model)
- "Full power for the whole trip" with a train, and not above 60 km/h. Shunting is where it is good, thanks to the direct brake.
- Both traction levers are marked by the ends of the locomotive: see [its references](../../assets/cad/bb63500/REFERENCES.md).

## Brakes

**Direct brake** ([DIR], technical; [F301], rule): said to be only on locomotives, but the Z 7500 seems to have one too. Air goes straight to their own cylinders, 3.5 bar at most, full in less than 3 s, empty in less than 5 s. For a locomotive alone, shunting, approaching wagons, stopping before a buffer, and when it slips. With both brakes applied, the stronger one counts.

**H7A and PBL 2** ([H7A], [PBL], technical): the same brake, two different gestures.
- H7A, a handle with six places that stays where it is put: overcharge, quick filling, running, neutral, service, emergency. To release by steps, go back and forth between running and neutral. Forget it on running and everything releases.
- PBL 2, a lever that springs back: push to apply or release, let go to keep. Buttons for quick filling, overcharge and emergency.

**Freight or passenger** ([AIR], technical): a lever on each vehicle, locomotive included.

| | Cylinders full | Cylinders empty |
|---|---|---|
| Passenger (P) | 3 to 6 s | 15 to 20 s |
| Freight (G) | 18 to 30 s | 45 to 60 s |

**Long trains** ([AIR], [FEP], technical): on 700 m, the last vehicle starts to brake 2.5 s after the first. Its pipe takes 14.5 s to empty and 43.5 s to fill. Released too early, the front pulls on a rear that still brakes, and a coupling may break.

**Electropneumatic brake** ([FEP], technical): valves along the train empty and fill the pipe everywhere at once. 180 m less to stop 20 coaches from 160 km/h. Needed at 200 km/h, and at 160 beyond 470 m.

**Electric brake**
- Alone, by its lever: only the locomotive brakes. For holding a speed downhill, never for stopping ([RC2], rule). The wagons press on the locomotive.
- So it is forbidden alone on switches limited to 30 km/h or less ([RC2], rule). On the BB 26000, a note of the freight company forbids it alone below 40 km/h everywhere ([S10], drivers).
- With the train brake: it starts below 4.65 bar, and the cylinders of the locomotive stay empty while it works, down to about 27 km/h on a BB 22200, the sister of the BB 7200 ([ELE], technical).
- Its effort may not change by more than 30 kN a second on a locomotive ([F006], rule).

**Starting** ([RC2], rule): pull gently until every coupling is stretched, then accelerate. On a grade, release the brakes while the power comes up, and sand before. No sand on switches, nor with a locomotive alone.

**Vigilance device** ([VAC], technical): sound after 2.5 s without contact, or 55 s of contact without a change, then emergency brake 2.5 s later. Armed between 3 and 15 km/h.

## In the game since 2027-01-02

Pieces of equipment in `crates/railer-train-parts/src/simple/`, chosen in each vehicle file. What is estimated says so there.

| Subject | State |
|---|---|
| Pressure wave along the train, slack between wagons, freight times of the wagons, electric brake combined with air | There before |
| Direct brake | On every locomotive and the Z 7300. Its stronger pressure counts |
| Sand | By hand, and by itself after a slip, unless the button that stops it is held. None on the BB 63500 |
| Slip protection | None on the BB 63500, CC 6500 and Z 7300, slow on the BB 7200, electronic on the others |
| Notches | Two couplings, series start, field weakening, heat of the resistors, electric brake by notches. The camshaft waits when the current is too high or the wheels slip |
| Two gears of the CC 6500 | 130 kN to 200 km/h, or 285 kN to 100 km/h. At a standstill, breaker open, in the panel of systems |
| Set speed | BB 7200, BB 26000, Z 27500, Z 56300. Traction and electric brake only, never the air brake |
| Diesel engine | BB 63500: start, stop, fuel pump, speed of the engine, no line needed |
| Freight position of the locomotives | Chosen by the game: freight as soon as the train has a freight wagon |
| Electropneumatic brake | Ordered by the BB 7200, BB 26000 and CC 6500, obeyed by the Corail |
| Handle of the H7A | BB 63500: it stays where it is put |
| Cold start | Battery, air for the pantograph, closing button held, compressor, oil pumps. By itself in easy handling |
| KVB data | Six wheels and a class. By themselves in easy handling, else read when validated |
| Vigilance device | On all, isolated until the player puts it in service |
| Electric brake alone on slow switches | Loses points in the trip report. The track gives no speed to a switch: the limit of the line stands for it |

Left out: the game does not ask for a brake test, though the player can do one with both brakes.

## Not found

Effort of the electric brake of the BB 7200 and BB 26000, desk of the BB 26000, exact brake valve of the Z 7300, notches of the BB 63500, driving of the Z 56300, how long a resistor lasts.

DocRail and some of the PDF files refuse automatic reading: only what the model session had noted from DocRail is used here.

[ACT]: https://actgv.fr/wp-content/uploads/2017/09/Commande_traction_DEFINITIF.pdf
[APC]: https://apcc6570.fr/cc-6500-caracteristiques/
[EPF]: https://documents.epfl.ch/groups/t/tr/traction/www/documents/Fich0765.pdf
[Z2F]: https://www.cheminots.net/topic/18899-z-7300-z-7500-z-9500-z-9600-z-11500-z2-sujet-officiel/
[Z2W]: https://fr.wikipedia.org/wiki/Z2_(automotrice)
[B72]: https://fr.wikipedia.org/wiki/BB_7200
[S26]: https://www.cheminots.net/topic/21656-bb-26000-sujet-officiel/page/16/
[S10]: https://www.cheminots.net/topic/21656-bb-26000-sujet-officiel/page/10/
[F63]: https://www.cheminots.net/topic/6091-bb-60000-sujet-officiel/page/2/
[ELE]: http://lesiteferroviaire.free.fr/Le%20freinage%20electrique.htm
[DIR]: http://lesiteferroviaire.free.fr/le%20frein%20direct.htm
[H7A]: http://lesiteferroviaire.free.fr/H7A.htm
[PBL]: http://lesiteferroviaire.free.fr/le%20pbl2.htm
[AIR]: http://lesiteferroviaire.free.fr/Problemes%20lies%20au%20frein%20pneumatique.htm
[FEP]: http://lesiteferroviaire.free.fr/Le%20FEP.htm
[VAC]: http://lesiteferroviaire.free.fr/LA%20VA.htm
[F301]: https://securite-ferroviaire.fr/sites/default/files/reglementations/pdf/2023-03/sam-f301-v1.pdf
[F006]: https://www.securite-ferroviaire.fr/sites/default/files/reglementations/pdf/2023-03/sam-f006-v1-mac.pdf
[RC2]: https://securite-ferroviaire.fr/sites/default/files/reglementations/pdf/2023-03/rc-ab-2d-num-1-v1-mac.pdf
