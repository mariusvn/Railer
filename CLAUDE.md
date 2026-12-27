# Railer

Train simulator in Rust with a homemade engine. Read `docs/PLAN.md` and `docs/ROADMAP.md` before starting a stage, and `docs/RENDERING.md` before touching rendering.

## Testing and building

This is one of the main rules: do not over-test.

- Build only when it is really necessary, not after every small edit.
- Finish a whole section first, then run one big test pass that covers it: build, tests, lints, and a check in the running game.
- Group everything to verify into that single pass. Prefer one large test over many small ones.
- Write few automated tests, only for logic that can break silently.
- If a build or test fails, fix everything it reports before running it again.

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

## Language

- Everything in the project is in English: code, comments, file names, user-facing text, logs, errors, documentation and commit messages.
- The user often writes in French. That is only for coordination: reply in French, but keep the project in English.
- A translation system may be added later. Until then, write user-facing text in English and do not build one.

## Licence

The project is non-commercial, which the GPL does not allow (see `docs/PLAN.md`). So GPL and AGPL code, including Open Rails, cannot be copied or translated into this project.

Looking at how Open Rails and other projects solve a problem is fine and encouraged. Understand the idea, the formula or the behaviour, then write our own implementation with our own structure and names.
