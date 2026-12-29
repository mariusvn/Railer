# Railer

A train simulator written from scratch in Rust, with its own engine. You drive a regional electric trainset on a real line in the south of France, between Avignon, Nîmes, Montpellier, Sète and Narbonne, laid from open data.

![A Z 27500 leaving Vic-Mireval](docs/images/train.jpg)

> [!NOTE]
> Railer is in development. There is no release yet. Releases will be **Windows installers** on the [releases page](https://github.com/mariusvn/Railer/releases).

## What is in it

- **Driving.** Traction, electric and air brakes, doors, pantograph, horn, wipers, all in a cab whose controls can be clicked. Adhesion drops on wet rails, and wheels slip or slide.
- **A real line.** Three stations, about 35,000 buildings, vineyards, woods, lagoons and hills, placed from public data.
- **Weather and time.** Sun position by date and time, clouds and their shadows, fog, rain on the windscreen, night with lit stations.
- **A route editor.** Imports real data, lays track with fitted curves, edits the profile and the scenery, and lets you test drive at once.
- **A photo mode**, with focus, aperture, time and weather.

The line has its real signals, with block sections, routes, signal repetition and the KVB speed control. There are no other trains yet. The [plan](docs/PLAN.md) says what comes next, and the [roadmap](docs/ROADMAP.md) what is done.

| | |
|---|---|
| ![The cab](docs/images/cab.jpg) | ![Sète station](docs/images/sete.jpg) |
| ![At dusk](docs/images/night.jpg) | ![The saloon, seen from the track](docs/images/saloon.jpg) |
| ![Rain on the windscreen](docs/images/rain.jpg) | ![The route editor](docs/images/editor.jpg) |

## Requirements

- Windows 10 or 11, 64-bit
- A graphics card with an up-to-date Vulkan driver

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
| R, F | Forward, reverse | F1, F2, F3 | Driving display, forces, rendering time |
| P | Pantograph | F4, Esc | Photo mode, menu |
| O | Line breaker, held to close it | F5 | Train systems |
| Z | Vigilance pedal | X | Sanding |

## Building from source

With the latest stable [Rust](https://rustup.rs) (1.101 or later) and the Visual Studio C++ build tools:

```powershell
git clone https://github.com/mariusvn/Railer.git
cd Railer
cargo run --release -p railer
```

**Models, textures, sounds and terrain are not in this repository**, because of their size. Without them the game builds and starts, but the train is invisible, there is no sound, and the line has neither relief nor buildings. The scripts that make most of them are in [assets](assets), and the terrain comes from the import of the editor.

To open a route in the editor:

```powershell
cargo run --release -p railer -- --editor vic_mireval_sete
```

## Repository

| Folder | Content |
|---|---|
| `crates/railer` | The game: renderer, cab, interface, sound, editor |
| `crates/railer-sim` | Track, trains and physics, without graphics, and the file formats |
| `crates/railer-import` | Import of real data, and track laying |
| `content` | Routes, vehicles and trains, as text files |
| `assets` | Scripts that make the models, plants, textures and sounds |
| `docs` | [Plan](docs/PLAN.md), [roadmap](docs/ROADMAP.md), [rendering](docs/RENDERING.md), [packaging](docs/PACKAGING.md), survey of the line, interface mockups |
| `tools` | Packaging |

To report a bug or help, see [CONTRIBUTING.md](CONTRIBUTING.md). Most of the code is written with Claude, Anthropic's AI model, under the rules in [CLAUDE.md](CLAUDE.md).

## Licences

You can play, read, modify and share Railer, but **not sell it**. This is public code, not open source in the official sense, which requires allowing commercial use.

| Part | Licence |
|---|---|
| Code | [PolyForm Noncommercial 1.0.0](LICENSE.md) |
| Models, textures, sounds and the scripts in `assets` | [CC BY-NC-SA 4.0](assets/cad/LICENSE) |
| Track layouts derived from OpenStreetMap and SNCF data | [ODbL 1.0](content/routes/LICENSE.md) |
| Rust libraries | [Their own licences](THIRD_PARTY_LICENSES.md) |

## Data

- © [OpenStreetMap](https://www.openstreetmap.org/copyright) contributors, ODbL 1.0
- © IGN: BD TOPO, BD ORTHO, LiDAR HD and RGE ALTI, Licence Ouverte 2.0
- SNCF Réseau open data, ODbL, some of it from 2018 copies republished by signal.eu.org

Railer is an amateur project. It is not affiliated with SNCF, the Occitanie Region, Alstom or any other company, and is not endorsed by them. Its trains wear a neutral livery.
