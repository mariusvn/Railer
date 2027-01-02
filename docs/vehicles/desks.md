# Desks: what could work in each cab

Inventory of 2027-01-01, made on photos of the real desks and on our models. **Batches 1 to 4 are in the game since 2027-01-02**, but for what the end of this page says. What the systems behind them do: [driving-differences.md](driving-differences.md).

## Where each desk stood before

| Train | Parts that worked | Main parts that did nothing |
|---|---|---|
| Z 27500 | 59, with its cabinet of breakers | Set speed |
| Z 7300 | 32 | Direct brake, sand, KVB buttons, battery voltmeter, clock, most switches, field weakening |
| CC 6500 | 31 | Direct brake, field weakening, repeater of the notches, brake current, six oil pump lamps, series start, two thirds of the switches |
| Z 56300 | 31 | Set speed, sand, cameras, second screen, signs on the screen |
| BB 26000 | 30 | Direct brake, set speed, sand, brake release, KVB wheels, digital speedometer, clock, about 28 lamps of the box |
| BB 63500 | 24 | Engine speed, battery charge, start and stop, field weakening, water and oil |
| BB 7200 | Was being modelled | The same family as the BB 26000, with the current of each motor and of each field |

In `cab.ron`, `Control("name")` and `Value("name")` take anything that a train declares. `ClockHours`, `DigitalSpeed`, `LampTest` and `Unused` are in [TRAIN_AUTHORING.md](../TRAIN_AUTHORING.md#the-cab). Each part that moves is a node of its own in the models.

## Batch 1: nothing new to simulate

The game already knows the value. Only the desk has to show it.

| Part | Trains |
|---|---|
| Clock, with the time of the game | BB 26000, BB 7200, Z 7300, in the speed recorder of the CC 6500 |
| Digital speedometer | BB 26000, BB 7200 |
| One needle of brake cylinder for each bogie | BB 7200, CC 6500 |
| Lamps: signal to acknowledge, brake applied, traction cut, pantograph, compressor | All |
| Lamp test button: every lamp of the desk lights | BB 26000, BB 7200, Z 7300 |
| Light of the desk, tail lights, left and right lamps one by one | All |
| KVB: brightness of its windows, `TEST` button | All but the BB 63500 |

## Batch 2: comes with the systems already proposed

| System | Parts that come alive | Trains |
|---|---|---|
| Direct brake | Its lever, and the cylinder needle that moves without the brake pipe | All locomotives. The Z 7300 has two brake levers as well |
| Sand | `BP-SA` to sand, `BP(A)SA` to stop the automatic sand, lamp `SA` | BB 26000, BB 7200, CC 6500, Z 7300 |
| Slipping | Lamp `PATIN`, and the two motor meters that no longer agree | All |
| Notches | Wheel with its real places, repeater of the notches, field weakening lever, brake current, `SERIES START` switch, lamps of the couplings | CC 6500, Z 7300 |
| Set speed | Its lever and its dial | BB 7200, Z 27500. On the BB 26000 a knob is marked `Z(VI)` on our model: to be checked |
| Diesel | Fuel pump, start, stop, engine speed, battery charge, fault lamp, field weakening with its lamp | BB 63500 |
| Brake valve | `GD` quick filling, overcharge and its lamp, neutral and its lamp, `BP-FEP` and the lamp `FEP` | BB 26000, BB 7200, CC 6500 |

Places of the wheel of the CC 6500, read on the photo of the desk: `PR  +  STOP  -  0  P  -  STOP  +  FR`, traction on the left, brake on the right.

## Batch 3: small systems of their own, worth the work

**KVB data panel** ([KVB]). The driver gives their train to the speed control, with wheels:

| Wheels | Meaning | Example |
|---|---|---|
| `V`, two | Top speed, in tens of km/h | 10: 100 km/h |
| `L`, one | Length, in hundreds of metres | 4: 400 m. 0 for a locomotive alone |
| `D`, three | Deceleration, in cm/s² | 094: 0.94 m/s² |
| Class | `VO` passengers, `ME` express freight, `MA` freight | |

- On the BB 26000, BB 7200 and CC 6500. Railcars have no such panel: theirs is set once and for all.
- The photo of BB 7275, ready to leave for Paris, shows 16 4 094. A locomotive alone is 10 0 057 `ME`.
- Fits the career: after coupling or leaving wagons, the values must change. Too careful and the train is slowed down for nothing, too bold and the curve is wrong.
- The speed control of the game already uses the length and the deceleration of the train: only the way in is new.

**Starting from cold** ([PAN], [JRT]): battery voltmeter, at least 50 V. Air, at least 5 to 6.5 bar to raise the pantograph. `DISJONCTEUR`, then `ENCLENCHEMENT` held until the lamps go out. Compressor on `AUTO`, or `DIRECT` to fill faster, and then the driver watches the pressure. Six oil pump lamps go out one by one on the CC 6500. The Z 27500 already does this.

**Brake test** ([TST]): hold the locomotive with the direct brake, apply, watch, release. Needed each time a train is made up, so after each coupling.

**Vigilance device** ([VAC]): its test and its alarm button are on the desks of the CC 6500, BB 7200 and Z 7300.

## Batch 4: moves, clicks, changes almost nothing

Heating, windscreen washer, heated windscreen, light of the machine room, radio, loudness knobs, sun blind, glove box. Cheap, and a cab feels dead without them. They must not look broken: each one clicks, moves and says its name.

## Left out

Isolating switches, breakers under lead seals, emergency controls and the GSM-R radio: they only matter with faults, and only the Z 27500 has faults. The cameras of the Z 56300 would draw the scene again for each picture: too heavy for what they bring.

## Not in the game

- The buttons of the KVB other than `VAL`, and the knobs of brightness and loudness: they move and do nothing.
- Lights of the desk, tail lights, left and right lamps one by one: they move and do nothing either.
- Many lamps of the box of the BB 26000, whose meaning was not found: they stay dark.
- The brake test: nothing asks for it.

## To be checked

- BB 26000: which lever is the direct brake, where the set speed is, and what the 32 squares of the lamp box say. Half of the labels on our model are estimated.
- CC 6500: the names of the switches on our model are not those of the photo of CC 6558. Upper row on the photo: `DISJONCTEUR`, `ENCLENCH DJ`, `COMPRESSEUR AUTO`, `DIRECT`, blank, `CHAUFFAGE`, `VITRE CHAUFFANTE`, `DEMARRAGE SERIE`. Lower row: two signs of lamps, `PUPITRE`, `FANAL GAUCHE`, `FANAL DROIT`, `PROJECTEURS`, `ANNUL ALARME VA`, `ESSAI VA`.
- Z 7300: no good photo of its own desk. The ones used are of a Z 7500 and a Z 9500, its sisters.
- Z 56300: photos of a dual voltage set for another region.

[KVB]: http://lesiteferroviaire.free.fr/kvb.htm
[PAN]: http://lesiteferroviaire.free.fr/Montee%20du%20pantographe.htm
[JRT]: http://lesiteferroviaire.free.fr/Le%20JRT.htm
[TST]: http://lesiteferroviaire.free.fr/Les%20essais%20de%20frein.htm
[VAC]: http://lesiteferroviaire.free.fr/LA%20VA.htm

Photos: links in the references of each model, in `assets/cad/<train>/REFERENCES.md`.
