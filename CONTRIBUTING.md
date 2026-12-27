# Contributing

Thank you for your interest. Railer is a small hobby project, so answers can take a while.

## Reporting a bug

Open an [issue](https://github.com/mariusvn/Railer/issues/new/choose) with what you did, what you expected and what happened. For a crash or a wrong picture, add your graphics card, your driver version and the messages of the console.

## Proposing a change

Open an issue before writing anything large: the [plan](docs/PLAN.md) and the [roadmap](docs/ROADMAP.md) say what is wanted and in which order.

Before a pull request:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

There is no continuous integration: please run these three commands yourself, and say in the pull request what you checked in the game.

- **English everywhere**: code, comments, file names, interface texts, documentation and commit messages.
- **Explicit names**, and comments only for what the code cannot say.
- **Tests** for logic that can break without being noticed. Few of them, but useful ones.
- **Interface**: an HTML mockup in `docs/ui-mockups/` comes before the native version.
- **Models**: based on photos of the real thing. The links go in a `REFERENCES.md`, not the photos.
- **Data**: give the source, its licence and its credit.

## No GPL or AGPL code

Railer cannot be sold, and the GPL allows selling, so the two do not mix. Do not copy or translate code from Open Rails or any other GPL or AGPL project. Reading how they solve a problem, then writing your own solution, is fine. The same goes for files made for other games.

## Licence of your contribution

By contributing, you agree that your work is published under the licence of the part it belongs to, as listed in the [README](README.md#licences), and you confirm that you have the right to give it.
