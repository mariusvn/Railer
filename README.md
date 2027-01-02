# Railer

A train simulator written from scratch in Rust, with its own engine. You run a small railway company on a real line in the south of France, from Avignon to Nîmes, Montpellier, Sète, Narbonne, Perpignan and Port-Bou, laid from open data: shunting by hand in the yards, then speed on the line.

![A Z 27500 leaving Vic-Mireval](docs/images/train.jpg)

> [!WARNING]
> **Railer is in development, and nothing is in its final state.** The line is unfinished: between Narbonne and Port-Bou, the stations have no building yet. The trains, their sounds, the career and its prices will change too, and a new version may not read the saves of an older one.

## Download

Get `Railer-0.1.0-setup.exe` from the [releases page](https://github.com/mariusvn/Railer/releases) and start it. It is there to try the work in progress, more than as a finished release. **It is the only file you need**: it downloads the rest of the game, about 2.1 GB, while it installs. Windows may warn that the publisher is unknown, since the installer is not signed.

Version 0.1.0 holds the line Avignon - Port-Bou, the Z 27500, the BB 26000 and the Eaos wagons. **The rest of this page describes the code in this repository, which is ahead of it**: the other trains, the passengers, the cars, the loads and the yard tools come with the next version. The [changelog](CHANGELOG.md) lists what is new.

## What is in it

- **A career of manual work.** You set every switch yourself, on the map, even while the train runs. Take contracts, fetch wagons by their numbers, bring them to a named track, and hand the contract in. Hard braking, shocks and curves taken too fast damage the load, and so the pay. No other train and no timetable: nothing makes you wait. It is new, and its prices are first guesses.
- **A map for everything.** The whole network, with a search by name, switches that can be thrown from any distance, named tracks, wagons in the colour of their contract, and a line that shows where your train goes now. In free drive, it shows the other trains live instead, and sets the way for you.
- **Freight and shunting.** Yards at Nîmes and at the Prés-d'Arènes in Montpellier, sidings at Lunel, Sète, Port-la-Nouvelle and Perpignan. Eleven kinds of goods, each with its weight, its price and at most one weakness. Going round your own wagons is part of the game.
- **Passengers.** They wait on the platforms, sit on the benches, get on and off through the open doors, and take their seats. Children wave at the trains. They never make you wait.
- **Life beside the line.** Cars drive on the roads and stop at the level crossings, others are parked, and yard workers walk along the sidings.
- **On foot.** Leave the cab, walk along the train, couple and uncouple by hand.
- **Driving.** Traction, electric and air brakes, doors, pantograph, horn, wipers, all in a cab whose controls can be clicked. Adhesion drops on wet rails, and wheels slip or slide.
- **A real line.** 304 km from Avignon to Port-Bou, with 38 stations, buildings, fields, vineyards, woods, lagoons and hills, placed from public data. From Narbonne to Port-Bou, the stations have no building yet. Shorter routes cover parts of it.
- **Signals.** The real ones of the line, with block sections, routes, signal repetition and the KVB speed control. One limit on the screen says how fast you may go at any moment, so they need not be known by heart.
- **Other trains**, in free drive. They follow the services of the line, stop, meet and wait for one another, under a dispatcher that plans them. At a closed signal, the game says which one goes first and when it leaves. Fast forward shortens the wait.
- **Free drive.** Without a company: choose a line, a train, a time, the weather and how many other trains there are. Trips are saved at any time, even while moving.
- **Weather, seasons and time.** Green grass in spring, golden vineyards in autumn, bare ones in winter. Sun position by date and time, clouds and their shadows, fog, rain on the windscreen, night with lit stations.
- **A route editor**, from the import of real data to the test drive. See [below](#the-route-editor).
- **A photo mode**, with focus, aperture, time and weather.

Seven trains can be driven, each in its own way:

| Train | |
|---|---|
| BB 63500 | Small diesel locomotive, at ease in the yards |
| BB 7200, BB 26000 | Electric locomotives that hold the speed you choose |
| CC 6500 | Electric locomotive driven notch by notch, with two gears |
| Z 7300 | Two-car electric railcar, driven by notches |
| Z 27500 | Regional electric trainset of four cars |
| Z 56300 | Regional trainset of six cars, on two decks |

The locomotives pull Corail coaches or ten kinds of freight wagons, with their loads in sight. Other trains can be [added](docs/TRAIN_AUTHORING.md) without changing the game. The [plan](docs/PLAN.md) says what comes next, and the [roadmap](docs/ROADMAP.md) in which order.

| | |
|---|---|
| ![The cab](docs/images/cab.jpg) | ![Sète station](docs/images/sete.jpg) |
| ![At dusk](docs/images/night.jpg) | ![The saloon, seen from the track](docs/images/saloon.jpg) |
| ![The map, with its contracts](docs/images/map.jpg) | ![A BB 26000 and its wagons](docs/images/freight.jpg) |
| ![Rain on the windscreen](docs/images/rain.jpg) | ![The route editor](docs/images/editor.jpg) |
| ![Passengers at Montpellier Saint-Roch](docs/images/platform.jpg) | ![In a Corail coach](docs/images/coach.jpg) |

## The route editor

It is part of the game: same rendering, and a test drive at any time.

![A path that shapes the ground beside a bridge, with its profile](docs/images/editor-terrain.jpg)

- **Import.** Track, curves, gradients, signals, relief, aerial photos, buildings, woods, water and roads, from open data. A source is a small text file, so other countries can be added without code. Each one can be shown over the route.
- **Track (F5).** Lays the real tracks with fitted curves and shows how far they are from the sources. Draw, add parallel tracks, switches, signals, signs and speed limits, and move any point: the ground follows the rails.
- **Profile (F6).** Gradients, bridges and tunnels, along the line and over the real ground.
- **Terrain (F7).** Areas and 3D paths, stacked in layers and groups, that raise or level the ground, paint it, or clear grass, plants, buildings, objects or roads. The imported ground is never changed: hide or delete a layer and it comes back.
- **Scenery (F8).** Stations and other models, buildings, plants by area, platforms, catenary.
- **Yards (F10).** Makes a depot, a workshop or a goods yard of an existing track, or lays a whole yard with its switches in one click, and leaves trains on it.
- **Structures.** Bridges, level crossings, retaining walls and tunnel mouths built from a few sizes, fitted to the road and the track under the pointer. Tunnels are drawn along the track. A list shows the structures that a route misses.
- **Test drive (F9)** on the chosen path, without saving first.
- **Checks.** A list of problems, such as a missing bridge or a switch that no signal protects, sometimes with a fix.
- **Long routes.** Only a few kilometres around the camera are loaded, so even a line of 304 km stays smooth to edit. Such a line is cut into squares on the disk, and a save only writes what changed.
- **Safe work.** Undo, automatic saves, and a backup of the previous version at each save.

Terrain layers are described in [TERRAIN_LAYERS.md](docs/TERRAIN_LAYERS.md), the rest in the [plan](docs/PLAN.md#route-editor).

## Requirements

- Windows 10 or 11, 64-bit
- A graphics card with an up-to-date Vulkan driver
- For version 0.1.0, 4.2 GB of disk space, plus 2.1 GB during the installation

The target is 60 fps in 1080p on a mid-range card. So far it has only been measured on an RTX 4090. The options have four quality levels and an upscaler.

## Default keys

They follow the position of the keys, so the letters below are those of a QWERTY keyboard. The options show the ones of your keyboard, and let you change them. Gamepads are supported.

| Key | Action | Key | Action |
|---|---|---|---|
| D | More traction | Q, E | Left and right doors |
| A | More electric brake | Space, B | Horn, high and low |
| W | Release the air brake | L | Headlights |
| S | Apply the air brake | V | Wipers |
| Backspace | Emergency brake | 1, 2, 3, 4 | Cab, external, trackside, free camera |
| R, F | Forward, reverse | F1, F2, F3 | Driving display, forces, debug panel |
| P | Pantograph | F4, Esc | Photo mode, menu |
| O | Line breaker, held to close it | F5 | Train systems |
| Z | Vigilance pedal | X | Sanding |
| K | Change cab, once stopped | M, N | Map and contracts |
| J | Couple | G | Your train, to uncouple |
| T | Fast forward, once stopped | Enter | Acknowledge a signal |
| C | Pass a closed signal, when allowed | H | Leave or enter a cab, couple by hand |

The debug panel gives money, ends a contract, skips time and changes the weather, to test the game.

## Building from source

With the latest stable [Rust](https://rustup.rs) (1.101 or later) and the Visual Studio C++ build tools:

```powershell
git clone https://github.com/mariusvn/Railer.git
cd Railer
cargo run --release -p railer
```

**Models, textures, sounds and terrain are not in this repository**, because of their size. Without them the game builds and starts, but the train is invisible, there is no sound, and the line has neither relief nor buildings. The scripts that make most of them are in [assets](assets), and the terrain comes from the import of the editor.

Without `--release`, the game compiles faster but runs much slower. If the Vulkan SDK is installed, such a build also checks every graphics call, which slows it down a lot. To play without these checks:

```powershell
$env:WGPU_VALIDATION = "0"; cargo run -p railer
```

To open a route in the editor:

```powershell
cargo run --release -p railer -- --editor vic_mireval_sete
```

## Repository

| Folder | Content |
|---|---|
| `crates/railer` | The application: the window and the control API |
| `crates/railer-scenery` | Ground, plants, buildings and track, computed as meshes and tiles, without graphics |
| `crates/railer-renderer` | Everything that is drawn with the graphics card, and the shaders |
| `crates/railer-play` | A trip without its screens: train, passengers, cars, cameras, keys, loading of the surroundings |
| `crates/railer-game` | State of the game: screens, cab, driving, photo mode, loading of a trip |
| `crates/railer-editor` | Core of the route editor, without interface |
| `crates/railer-interface`, `crates/railer-editor-interface`, `crates/railer-widgets` | Screens of the game, of the editor, and what they share |
| `crates/railer-audio` | Sounds |
| `crates/railer-sim` | Track, trains and physics, without graphics, and the file formats |
| `crates/railer-import` | Import of real data, and track laying |
| `crates/railer-train*`, `crates/railer-z27500` | Interface for trains made as WASM, and the systems of the Z 27500 |
| `content` | Routes, vehicles and trains, as text files |
| `assets` | Scripts that make the models, people, cars, plants, textures and sounds |
| `docs` | [Plan](docs/PLAN.md), [roadmap](docs/ROADMAP.md), [living world](docs/WORLD.md), [signals](docs/SIGNALS.md), [rendering](docs/RENDERING.md), [terrain layers](docs/TERRAIN_LAYERS.md), [making a train](docs/TRAIN_AUTHORING.md), [packaging](docs/PACKAGING.md), data sheets of the trains, survey of the line, interface mockups |
| `tools` | Packaging, test yard, measure of what the passengers and the cars cost |

To report a bug or help, see [CONTRIBUTING.md](CONTRIBUTING.md). Most of the code is written with Claude, Anthropic's AI model, under the rules in [CLAUDE.md](CLAUDE.md).

## Licences

You can play, read, modify and share Railer, but **not sell it**. This is public code, not open source in the official sense, which requires allowing commercial use.

| Part | Licence |
|---|---|
| Code | [PolyForm Noncommercial 1.0.0](LICENSE.md) |
| Models, textures, sounds and the scripts in `assets` | [CC BY-NC-SA 4.0](assets/cad/LICENSE) |
| Passengers, from Microsoft Rocketbox | [MIT](assets/people/LICENSE) |
| Cars, from AWSIM | [CC BY-NC 4.0](assets/cars/LICENSE) |
| Track layouts derived from OpenStreetMap and SNCF data | [ODbL 1.0](content/routes/LICENSE.md) |
| Rust libraries | [Their own licences](THIRD_PARTY_LICENSES.md) |

## Data

- © [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors, ODbL 1.0
- © IGN: BD TOPO, BD ORTHO, LiDAR HD and RGE ALTI, Licence Ouverte 2.0
- SNCF Réseau open data, ODbL, some of it from 2018 copies republished by signal.eu.org
- For Port-Bou, © Instituto Geográfico Nacional de España and © Institut Cartogràfic i Geològic de Catalunya, CC BY 4.0

Railer is an amateur project. It is not affiliated with SNCF, the Occitanie Region, Alstom or any other company, and is not endorsed by them. Its trains carry no logo of an operator: the Z 27500 wears a neutral livery, and the others colours that their series wore.
