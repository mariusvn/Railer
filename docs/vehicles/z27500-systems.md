# Z 27500: systems to simulate

Plan of the simulation module of the Z 27500, 4 cars, Occitanie version (1,500 V only). It relies on the contract of [TRAIN_SYSTEMS.md](../TRAIN_SYSTEMS.md). Dimensions, efforts and brake timings stay in the [data sheet](z27500.md). It runs when the player drives. When the game says that an AI drives, our module answers with the simple version instead, with the present values of `vehicle.ron`: a choice of this train, not a rule of the game. Written 2026-12-28, and coded the same day in `crates/railer-z27500`. Differences: with a broken main pipe, the pantograph stays up, since a check valve and the auxiliary compressor keep its tank full; the parking brake only sets under 1 m/s; only the breaker of the compressor can trip by itself, on its simulated fault.

**Status**: *confirmed* (the source is about this series or the AGC family), *weak* (forum, or simulator manual), *estimated* (our choice, reason given).

## 1. What is known

### Air

| Fact | Status | Source |
|---|---|---|
| Compressed air made on trailer R1, with a 400 l reservoir | confirmed | [A2], [DOC] |
| A single compressor | shown so on a simplified diagram; a forum post speaks of several | [A2], weak |
| It fills the main reservoir pipe (CP), which runs along the whole train and through the coupler | confirmed | [BEA15], [A2] |
| A second pipe, the brake pipe (CG), only carries the brake order: low pressure applies, high pressure releases | confirmed | [A2] |
| One brake panel per bogie, so 5 on a 4-car set: distributor, control reservoir, release valves, isolating cock | confirmed; 5 deduced from "one per bogie" | [BEA15], [A2] |
| Without the main reservoir pipe, each panel keeps enough air for 3 emergency brakings | confirmed | [A2] |
| The emergency push button BP(URG) empties the brake pipe by itself, without electricity | confirmed on the diagram; said to be mechanical by staff | [A2], [CH40] |
| Electro-pneumatic brake | confirmed, without any detail | [BEA15] |

### Electricity

| Fact | Status | Source |
|---|---|---|
| Two 72 V networks. **Permanent**: always there while the battery holds, for the emergency lighting and the end lamps. **Prepared**: once the driver has prepared the train, for controls, safety systems, lighting | confirmed | [BEA15] |
| Preparing: the button BP(Q-BA) feeds a train line, which closes and holds the battery contactors (C-BA) of the whole train | confirmed | [BEA15] |
| The breaker CC(Q-BA) protects this order. When it trips, the prepared 72 V is lost on the whole train | confirmed | [BEA15] |
| Occitanie sets have one pantograph, type AX 017. Those with two choose the right one by themselves | confirmed | [DOC], [CDR] |
| 1,500 V DC bus, one inverter per motor bogie, two motors each | confirmed | [WAG], [FER] |
| Braking resistors on the roof of both motor cars | confirmed | [DOC] |
| The DC bus feeds converters for the auxiliaries | confirmed for the family, without number or power | [FER] |
| The line breaker (DJ) can be opened by its switch, by the safety equipment or by an automatic device | confirmed | [ATE] |

### Brakes and grip

| Fact | Status | Source |
|---|---|---|
| Track brakes are lowered by air from their own reservoir (RA-FEM), through a valve (VE-FEM) that needs the prepared 72 V. The magnets need it too | confirmed | [BEA15] |
| They only come into action **above about 18 km/h**, and lift by themselves **below about 15 km/h** | confirmed in 2013. Trials in 2014 found 2 km/h possible; whether it was applied is unknown | [BEA13] |
| Sanding: by the driver, or automatic when wheels slip and in an emergency. First motor axle only. No automatic sanding below 30 km/h. A lamp shows it, and the driver can stop it | confirmed | [BEA13] |
| 60 l of sand per box, about 140 minutes | confirmed | [BEA13] |
| Emergency braking cancels the traction | confirmed | [ATE] |

### Cab

| Fact | Status | Source |
|---|---|---|
| Brake handle: `DESSERRAGE`, `MARCHE`, `SERRAGE`, `URGENCE`, as modelled | confirmed by photo | [BEA15], figure 16 |
| Isolating switches exist for the VACMA, the KVB, the signal repetition (RS) and one marked BI | confirmed | [ATE] |
| Lamps `LS(TT)`, `LS(DJ)`, `LS(FR)DJ` for traction and breaker, `LS(F)S` and `LS(F)D` for brake applied and released, `LS(FIEF)` | weak | [CDR] |
| An on-board computer (SIE) helps to prepare and to troubleshoot | confirmed | [DOC] |

The names of the other breakers of the cabinet were **not found**, nor the capacity of the battery, the settings of the compressor, the power of the auxiliaries, the way the doors are driven, or a wiring diagram.

## 2. The accident that serves as a test

On 20 October 2015, set Z 27673/674 hit cattle at 138 km/h ([BEA15]). The electric coupler was crushed: short circuit of the preparation line, breakers CC(Q-BA) tripped, battery contactors open, no more 72 V. The track brakes stayed up, the lights and the radio went out. The shock also opened the release valves of the four bogies, one after the other. The train ran on for about 20 km.

If the systems are linked as they should be, the module reproduces it without a single line written for it. **It is the reference scenario of this plan.**

## 3. The classes

One instance per real device. Each only knows the links it is plugged into.

| Class | Instances | Plugged into | Does |
|---|---|---|---|
| `Battery` | 1 (estimated) | permanent 72 V | Charge, voltage that drops when empty |
| `BatteryContactor` | 1 | permanent and prepared 72 V, preparation line | Closed while the preparation line is fed |
| `CircuitBreaker` | 1 per circuit | one circuit | Opens by hand, or when the current is too high |
| `Pantograph` | 1 | overhead line, roof line, main reservoir pipe, prepared 72 V | Rises with air, falls without |
| `LineBreaker` | 1 | roof line, DC bus, prepared 72 V | Closes on order if there is a line voltage. Opens on order, on a safety stop, on an overload or without 72 V |
| `AuxiliaryConverter` | 1 (estimated) | DC bus, three-phase network, 72 V | Feeds the compressor, air conditioning and fans, and charges the battery |
| `TractionInverter` | 2 | DC bus, one motor bogie | Pulls, or brakes into its resistor |
| `BrakingResistor` | 2 | its inverter | Takes the energy of the electric brake, heats up |
| `Compressor` | 1 | three-phase network, main reservoir pipe | Runs between two pressures |
| `AuxiliaryCompressor` | 1 (estimated) | permanent 72 V, tank of the pantograph | Raises the pantograph when the reservoir is empty |
| `ParkingBrake` | 1 | a spring, held off by air or by hand (estimated) | Holds a parked train whose air has leaked away |
| `AirTank` | main, 5 panels, track brake | one pipe, through a check valve | Volume and pressure |
| `DriverBrakeValve` | 1 per cab | main reservoir pipe, brake pipe | Equalising reservoir and the four positions of the handle |
| `EmergencyValve` | push button, safety systems | brake pipe | Opens it to the atmosphere |
| `BrakePanel` | 5 | brake pipe, its tank, cylinders of its bogie, electric effort obtained | Distributor, isolating cock, release valve, slide protection |
| `TrackBrake` | 2 | its tank, prepared 72 V, emergency order | Lowers above 18 km/h, lifts below 15 km/h |
| `SandingUnit` | 2 | prepared 72 V, main reservoir pipe | Sand on the first motor axle |
| `DoorSide` | 2 | prepared 72 V, door loop | Opens and closes. Motor or air: unknown, electric by default (estimated) |
| `SafetyLoop` | emergency, doors | contacts in series | Broken by any open contact or by the loss of 72 V |
| `Vacma`, `SignalRepetition`, `SpeedControl` | 1 each | their breaker, isolating switch, emergency loop | What `equipment/` already does, plus the VACMA |
| `CabLamps`, `Headlights` | - | 72 V | Lit only if fed |

### Order inside one step

Controls, then 72 V, high voltage, auxiliaries, air, safety loops, brakes, traction, values shown. A link read before it is written gives the value of the previous step, 10 ms late: that is not visible, and the result is always the same.

### Rules for every class

- **Two values for every threshold**, one to go on and one to go off. With a single one, a weak battery would make the contactor close and open a hundred times per second.
- **What trips stays tripped** until someone resets it.
- **A missing signal is the safe one**: no current, no order and no answer mean "brake" and "do not pull".
- **Air is never created**: what leaves a tank arrives somewhere or goes outside. A cylinder never gets more than its tank, nor the brake pipe more than the main reservoir.

### Links, kept simple

- **Electric network**: fed or not, one voltage, the sum of the currents asked. No resistance, no phase.
- **Air pipe or tank**: volume and pressure at constant temperature. The flow between two of them follows the difference in pressure, and never goes past the balance.
- **Loop or train line**: closed or open.

## 4. What each cut does

Expected results, to be checked in the game through the control API.

| Opened or failed | What follows |
|---|---|
| Breaker of the compressor | Reservoir falls with each braking and door movement. The brake pipe can no longer be refilled in the end, then the brakes stay applied |
| Auxiliary converter | No compressor, no air conditioning, battery no longer charged. Everything goes out when it is empty |
| Line breaker | No traction and no auxiliaries. **The electric brake still works**, in its resistor |
| One inverter | Half the traction and half the electric brake. Air takes over on that bogie |
| Pantograph lowered | Same as the line breaker, which opens |
| CC(Q-BA), so the prepared 72 V | Line breaker open, emergency loop broken, track brakes unavailable, cab dark. The gauges, which are pneumatic, still show the pressures |
| Breaker of the KVB, signal repetition or VACMA | Emergency braking. Only the isolating switch allows the train to run without the system |
| Isolating cock of one panel | That bogie no longer brakes with air: longer stops |
| Main reservoir pipe broken | Pressure to zero, pantograph falls. Three emergency brakings left in each panel |
| Empty sand boxes | Nothing visible, until the rails are slippery |

Low air leads to the longest chain: reservoir empty, pantograph down, line breaker open, no compressor. Only the auxiliary compressor gets out of it.

Two choices here are ours, by the usual fail-safe rule, and are not in any source: losing the 72 V breaks the emergency loop, and a safety system without power brakes the train.

### Dead ends to avoid

| Situation | Way out |
|---|---|
| No air, so no pantograph, so no compressor | Auxiliary compressor, on the battery |
| Battery flat, so no contactor, so no charge | The contactor opens while the battery still has enough to start once. Below that, "Prepare the train" in the systems panel, as if a depot had helped |
| Train left cold on a slope, air leaking away | Parking brake |
| Safety stop in the middle of the line, breaker open | Easy handling closes it again. In manual handling, the display says what to do |

### Leaving an emergency braking

Each cause latches, and the traction only comes back **once the lever has gone through zero**, whatever cut it. Otherwise the train would leave by itself when the power returns.

| Cause | Ends when | Status |
|---|---|---|
| Brake handle | It leaves the emergency position | as today |
| Push button BP(URG) | It is pulled out. Separate from the handle | as on the photo |
| Signal repetition | The signal is acknowledged | data sheet, section 10 |
| KVB | The train stands still, after BP(FC) if a carré was passed | data sheet, section 10 |
| VACMA | The pedal is pressed again, at a stand | estimated |
| Loss of the prepared 72 V | It is back | estimated |

### Electric and air brakes together

Today the share of the electric brake is computed from the speed alone. If an inverter is out, its bogie would then not brake at all above 20 km/h. The brake panel must start from the **effort really obtained**, with one exception:

| The electric brake gives less because | Air |
|---|---|
| Too slow, inverter out, 72 V lost, resistor too hot | Makes up the difference |
| The wheels slide | Adds nothing: more effort would lock them |

### Other cases

- **Emergency below 18 km/h**: the track brakes stay up. If the train then runs away and passes 18 km/h, they come down.
- **Pantograph lowered under load**: the breaker opens first, then the pantograph goes down. The voltage only arrives when it touches the wire, not when the switch is turned.
- **Breaker closed again on a fault that is still there**: it trips again.
- **Emergency while pulling, or in reverse**: traction cut at once, and the reverser is locked until the train stands still.
- **Doors**: loss of the 72 V while they are open keeps the traction cut. While running, they stay locked.
- **Lost focus or pause**: the pedal of the VACMA is released with the keys. It counts as held until the player has driven again for a few seconds.

## 5. What changes from today

| Today | Then |
|---|---|
| Track brake at full force down to a standstill | Lifts below 15 km/h. Emergency stops get slightly longer: check rows 16 to 18 of the data sheet and calibrate again if needed |
| One group of motor axles, one group of trailer axles | 5 bogies, so that one of them can be isolated |
| Reservoir without any effect | Feeds the panels, the pantograph and the track brakes |
| Line breaker closed as soon as it is asked | Order, then button held until the lamps go out |
| No VACMA | 55 s held, 2.5 s released, then emergency (values in the data sheet) |
| No sanding | Manual and automatic |
| Lamps `lamp_line_breaker_order`, `lamp_traction_off`, `lamp_brake_released`, `lamp_brake_applied` exist in the cab model without any use | Lit by the module |

The VACMA is an option in the launcher, off by default: holding a pedal does not suit every player.

### Starting from cold

1. BP(Q-BA): battery contactors, cab alive.
2. Unlock the lever box: end lamps.
3. Acknowledge the signal lamp.
4. Raise the pantograph. With an empty reservoir, the auxiliary compressor first runs for a while: usual on electric trains, not confirmed here.
5. Line breaker on, then hold to close until the lamps go out.
6. Auxiliaries and compressor start, pressures rise.
7. Brake test with the FIEF, emergency brake test, VACMA and KVB tests.

`Ready` starts after step 7, with the reservoir full. It stays the default.

## 6. Steps

They start after step C of [TRAIN_SYSTEMS.md](../TRAIN_SYSTEMS.md).

| Step | Content | Done when |
|---|---|---|
| Z1. 72 V and high voltage | Battery, contactor, breakers, pantograph, auxiliary compressor, line breaker, converter | Cold start by hand up to a closed line breaker. Opening CC(Q-BA) puts everything out |
| Z2. Air | Compressor, tanks, both pipes, brake valve, 5 panels, isolating cocks, parking brake | Rows 16 to 23 of the data sheet still pass. Three emergency brakings without the main pipe, not many more |
| Z3. Traction by bogie | Two inverters, resistors, blending with air, sanding | Rows 1 to 14 still pass. One inverter cut: half the effort, and the same service stop within 5% |
| Z4. Safety loops | Emergency, doors, VACMA, KVB and signal repetition with their breakers, track brakes | The accident of 2015 is reproduced through the control API |
| Z5. Cab | Cabinet of breakers, remaining lamps, FIEF, systems panel | Everything can be done with the mouse. Mockup approved first for the panel |

One subagent can write Z1 while another writes Z2: they only share the links. Z3 to Z5 follow one another. Z1 and Z2 are first tried apart, with a fixed pressure and a fixed voltage. The dead ends can only be tried once both are joined.

Automated tests, few and large:

1. The existing performance tests, run on the detailed train **and** on its simple version.
2. `Ready` left alone for a minute, then a cold start that ends in the same state.
3. The accident of 2015: CC(Q-BA) tripped, main pipe broken, release valves opened one after the other. Four cars instead of three, so only the chain of events is compared, not the distances.
4. The runaway of Mérens in 2013: 4% slope, almost no grip, no sand. The train slides back despite the emergency braking, and its speed swings between 12 and 20 km/h because the track brakes come down and lift ([BEA13]). It checks grip, sanding and track brakes together.

**Not simulated**: heat of the motors, air conditioning in detail, parking brake wear, on-board computer screens, 25 kV, coupling of two sets until the game can couple trains.

## 7. Still to find

- Photo of the breaker cabinet of a Z 27500, sharp enough to read the labels. **The most useful one**: without it, the names are ours and marked as such.
- Settings of the compressor and its low-pressure limit, battery capacity, power of the auxiliaries.
- Whether doors are electric or pneumatic.
- How the parking brake works, and whether there is an auxiliary compressor.
- Which safety systems open the line breaker. A simulator manual says so of the VACMA only.
- Whether the track brake threshold was lowered after 2014.

## Sources

Read for facts, nothing copied. [CDR] documents a simulator add-on: a hint, never a proof.

| Key | Source |
|---|---|
| [BEA15] | BEA-TT report 2015-013, pages 16, 17, 25 to 29 and 31 to 35, read on the ERA copy |
| [A2] | Its annexes 2 and 3, SNCF diagrams of the AGC air brake and track brake |
| [ATE] | Its extract of the event recorder (event names) |
| [BEA13] | BEA-TT report on Mérens-les-Vals, pages 27 to 30 |
| [DOC] | DocRail, Z 27500, read in full |
| [CDR] | Les Compagnons du Rail, Z 27500 manual, pages 7 and 13 to 20 |
| [FER] | Ferrovia, AGC: enthusiast page |
| [WAG] | French Wikipedia, AGC family |
| [CH40] | cheminots.net, staff post of 22 October 2015 |

[BEA15]: https://www.era.europa.eu/system/files/2023-07/FR%2020.10.2015%20Rapport_Serqueux_VF.pdf
[A2]: https://www.era.europa.eu/system/files/2023-07/FR%2020.10.2015%20Rapport_Serqueux_VF.pdf
[ATE]: https://www.era.europa.eu/system/files/2023-07/FR%2020.10.2015%20Rapport_Serqueux_VF.pdf
[BEA13]: https://www.era.europa.eu/system/files/2023-07/FR%2018.12.2013%20Rapport_M%C3%A9rens_VF.pdf
[DOC]: https://docrail.fr/les-agc-automotrice-grande-capacite-chapitre-1-les-z-27500/
[CDR]: https://dl.lescompagnonsdurail.fr/Manuels/Documentation_ZGC.pdf
[FER]: https://grool149.github.io/ferrovia/tr/agc.html
[WAG]: https://fr.wikipedia.org/wiki/Autorail_%C3%A0_grande_capacit%C3%A9
[CH40]: https://www.cheminots.net/topic/40904-derive-dun-agc-sur-20-kms/page/3/
