# Contributing

Thanks for helping. Reports of games where the overlay does not show, or where an anti-cheat objects to it, are as valuable as code.

## Before you open a pull request

- Open an issue first for anything larger than a small fix, so the direction can be agreed.
- Run `cargo fmt --all`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --all-features` and `cargo doc --no-deps --all-features`. CI runs the same checks on Linux, Windows and macOS.
- Try the demo (`examples/demo_app.rs` and `examples/demo_layer.rs`) with a Vulkan and an OpenGL program when you change the layer.
- Keep changes small and focused, one logical change per commit, with a clear message ([Conventional Commits](https://www.conventionalcommits.org/) style: `feat:`, `fix:`, `docs:`).
- New logic needs tests. A bug fix starts with a test that reproduces the bug.
- Add a line under `[Unreleased]` in `CHANGELOG.md` for every user-visible change.
- Public items need documentation; the documentation build must stay free of warnings.

## Code rules

- The game's render thread never waits: no blocking locks, I/O or allocation per frame on the present or swap path. IPC and rendering belong on the background thread.
- Any failure draws nothing and lets the game's own call through. Every entry point catches panics.
- The layer only draws: no input handling, no changes to the game's window, memory or files. Nothing that hides the layer from anti-cheat software.
- Never log content; diagnostics stay at sizes and counts.
- No `unwrap` in library code. Comments explain why, not what.
- Changes to the shaders (`shaders/*.vert`, `shaders/*.frag`) need the compiled `.spv` files updated in the same commit.

## Licence

By submitting a contribution you agree that it is licensed under `MIT OR Apache-2.0`, the same as the crate, without additional terms.

Releases: see [RELEASING.md](RELEASING.md).
