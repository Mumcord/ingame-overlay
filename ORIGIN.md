# Origin

The code of this crate was taken from the `crates/overlay-ipc` and `crates/overlay-layer` directories of [Mumcord](https://github.com/Mumcord/mumcord) at commit `ccfe2f659e596ff221b5b2b7c242a53d0007a84d` and continues here under `MIT OR Apache-2.0`. Mumcord itself is licensed under `AGPL-3.0-only`; its authors relicensed these parts for this crate.

The git history of the two directories was kept (`git filter-repo`); the first commits therefore still show the Mumcord layout and names. The commit "refactor: turn the Mumcord overlay crates into ingame-overlay" made the protocol, the layer and the names generic.

What stayed in Mumcord: what the overlay shows (who is talking, the channel name), its panel renderer and font, its settings, the per-game decisions and the anti-cheat list it applies, and the end-to-end checks against its own layer. Mumcord uses this crate for its Linux in-game overlay.
