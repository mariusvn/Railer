# Railer

Train simulator in Rust with a homemade engine. Read `docs/PLAN.md` and `docs/ROADMAP.md` before starting a stage, and `docs/RENDERING.md` before touching rendering.

## Testing and building

This is one of the main rules: do not over-test.

- Build only when it is really necessary, not after every small edit.
- Finish a whole section first, then run one big test pass that covers it: build, tests, lints, and a check in the running game. Do not overtest, only test if necessary, because the tests are taking too long and slows the iterative process.
- Group everything to verify into that single pass. Prefer one large test over many small ones.
- Write few automated tests, only for logic that can break silently.
- If a build or test fails, fix everything it reports before running it again.
- If the test does not need a real 150km route, use the dummy route that loads faster
- When testing and performance is not the point, please set `opt-level` to 0 or so.

## Crates

A change only compiles its own crate again, then those that use it. From the bottom up:

| Crate | What |
|---|---|
| `railer-sim`, `railer-train*`, `railer-z27500` | Track, physics and file formats. Contract, parts and systems of the trains |
| `railer-import` | Import of real data, track laying |
| `railer-scenery` | Ground, plants, buildings, track: tiles and meshes, on the processor |
| `railer-renderer` | Renderer, shaders (`src/renderer/shaders`), scene, weather |
| `railer-play` | A trip without its screens: simulation, cameras, keys, settings, streaming |
| `railer-audio` | Sounds |
| `railer-editor` | Core of the route editor |
| `railer-game` | `GameState`: cab, driving, photo mode, loading, opening the editor |
| `railer-widgets`, `railer-editor-interface`, `railer-interface` | Shared controls, screens of the editor, screens of the game |
| `railer` | Window, main loop, control API |

- Put new code as high as it can go, in the crate that uses it. Something that two crates need goes to the lower one.
- While writing, `cargo check -p <crate>` and `cargo test -p <crate>` are enough. The whole workspace is for the big test pass.

## Control API

A development build, or `--control`, listens on `http://localhost:4777`. `--control-port 4778` listens elsewhere, when another session runs its own game. `curl localhost:4777/` lists every command with its fields and an example: read the entry of a command before its first use, since the list is long.

```sh
curl -s localhost:4777/ | jq -r '.commands[] | "\(.method) \(.path)"'                    # names only
curl -s localhost:4777/ | jq '.commands[] | select(.path == "/trip")'                     # one of them
```

| Commands | For |
|---|---|
| `GET /state`, `/signals`, `/level_crossings`, `/sound`, `/cab`, `/train/systems`, `/traffic` | Read the game. `/state` is long: filter it with `jq` |
| `/trip`, `/train`, `/time`, `/weather`, `/screen`, `/view`, `/camera`, `/signals/look` | Put the game in a situation. `/time` can pause and advance by steps of 10 ms |
| `/controls`, `/action`, `/change_cab`, `/next_trip`, `/cab/click`, `/cab/hover`, `/train/systems/change` | Drive |
| `GET /contracts`, `/contracts/take`, `/contracts/hand_in`, `GET /switches`, `/switches/throw`, `GET /way`, `/foot` | The career by hand |
| `GET /screenshot?width=1280&height=720&interface=true` | PNG image of any size, the window can be minimised |
| `/wait` | Replies once everything around the camera is loaded |
| `/batch` | Several commands in one request |
| `GET /people`, `/people/density`, `/people/line_up`, `GET /cars`, `/cars/density` | Passengers and road traffic |
| `/passes`, `/quality`, `/profile`, `/display` | Rendering |
| `/photo`, `/photo/save`, `/photo/close`, `/fast_run`, `GET /fast_run/result` | Photo mode, and frame times along a whole trip |
| `/editor/open`, `/editor/apply`, `/editor/view`, `GET /editor`, `GET /editor/content?part=track`, `GET /editor/problems`, `/editor/test`, `/editor/save`, `/editor/close`... | The route editor |
| `/quit` | Close the game |

All the others are `POST` with a JSON body, `{}` when there is nothing to say.

- **Batch**: use it as soon as there are two commands. They run in order, with frames drawn between them. It stops at the first failure, whose status and message it gives, unless `keep_going` is true. `quiet` only replies with the last result. An image goes to the file of `save_to`, from the folder of the game: `build/` is ignored by git.

  ```sh
  curl -s localhost:4777/batch -d '{"quiet": true, "commands": [
    {"path": "/trip", "body": {"route": "test_route", "train": "z27500_4_cars", "origin": 1, "destination": 4}},
    {"path": "/view", "body": {"view": "external", "car": 1}},
    {"path": "/wait"},
    {"path": "/screenshot?width=1280&height=720", "save_to": "build/view.png"}]}'
  ```

- **Screenshots** are drawn once, without anti-aliasing: jagged edges and noise in them are not faults. Add `anti_aliasing=true` only to judge the final look: it averages 16 images.
- Check logic with `/state`, `/editor/content` and `/editor/problems` rather than with images.
- To add a command: its handler and its entry in `crates/railer/src/control/commands.rs`, `editor.rs` or `editor_view.rs`. Its description there is its documentation. Update the table above only for a new kind of command.

## Subagents

When subagents are used, whether you chose to start them or the user asked for them, you are the orchestrator and project manager.

- Subagents only write code. They must never compile, run tests, or launch the project. This includes `cargo build`, `cargo check`, `cargo clippy`, `cargo test` and `cargo run`.
- Only the orchestrator compiles, tests and launches the project, once the subagents' work is assembled.
- The orchestrator splits the work, gives each subagent its own files so that two never edit the same one, reviews the results, and fixes integration problems.
- Repeat the no-compile rule in every subagent brief.

## User interface

Always make an HTML mockup before writing any native UI. Claude designs better in HTML than directly in native rendering.

- This applies to every screen, panel, menu and HUD, in the game and in the editor, and to any real redesign of an existing one.
- Store mockups in `docs/ui-mockups/`, with the others. Reuse the shared `style.css` and look at the existing mockups first, so that all screens feel like one game.
- Look at the rendered mockup, then show it to the user and wait for their approval before coding the native version.
- The native version follows the approved mockup: same layout, spacing, colours, fonts and states. Compare screenshots of both during the gate check.
- Only design what the native UI can draw. If something has to change in the native version, update the mockup too.

## 3D models

Every 3D model is based on photos of the real equipment or building. Never model from memory.

- Before modelling, search the internet for references: several angles (front, side, rear, roof, underside if possible), close-ups of the details, and drawings or dimensions.
- Look at the photos themselves, not just their descriptions. For a precise series or station, check that they show that one and not a similar one.
- List the links used in `assets/cad/<object>/REFERENCES.md`, with what each one shows and which dimensions are confirmed or estimated.
- When the model is done, compare renders with the photos from the same angles and fix the differences.
- Photos are for looking only: do not commit them or turn them into textures unless their licence allows it.
- If good references cannot be found, say so and ask the user for photos instead of inventing.
- If its a bridge or a level crossing, check the alignment and angle of the real one, don't just use a 90 degrees angle and forget about it. Also check if its not mirrored (it happened a few time that you just used a mirrored angle).

## Language

- Everything in the project is in English: code, comments, file names, user-facing text, logs, errors, documentation and commit messages.
- The user often writes in French. That is only for coordination: reply in French, but keep the project in English.
- A translation system may be added later. Until then, write user-facing text in English and do not build one.

## Licence

The project is non-commercial, which the GPL does not allow (see `docs/PLAN.md`). So GPL and AGPL code, including Open Rails, cannot be copied or translated into this project.

Looking at how Open Rails and other projects solve a problem is fine and encouraged. Understand the idea, the formula or the behaviour, then write our own implementation with our own structure and names.
