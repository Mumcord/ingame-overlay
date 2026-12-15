# ingame-overlay

An in-game overlay for Linux games in Rust: a **Vulkan layer** and an **OpenGL `LD_PRELOAD` hook** that draw your application's overlay inside games, and the **local IPC channel** that feeds them.

- **Vulkan:** an implicit layer, so every Vulkan game loads it, including DXVK and VKD3D games under Wine or Proton. Reaches games inside the Steam Linux Runtime container.
- **OpenGL:** the same library, loaded with `LD_PRELOAD`, draws in `glXSwapBuffers` / `eglSwapBuffers`.
- **Your content, your renderer:** the channel carries opaque bytes. Your application decides what they mean; your layer library turns them into an image whenever they change (never per frame). The crate knows nothing about what you show.
- **Never in the way:** the overlay only draws. It never takes input, and any failure means "draw nothing" while the game keeps running.

Licence: `MIT OR Apache-2.0`. Minimum Rust version: 1.88.

> **Status: 0.1, not published on crates.io yet.** Extracted from [Mumcord](https://github.com/Mumcord/mumcord), where it shows who is talking inside games. Use it as a git dependency for now.

## How it fits together

```text
 your application                                 the game process
 ┌──────────────────────┐   abstract Unix socket   ┌───────────────────────────────────┐
 │ server::start(APP,   │ ◄──── Hello ──────────── │ your layer library (cdylib)       │
 │   your Provider)     │ ───── Content, ────────► │  background thread: client::run   │
 │                      │       Heartbeat          │   → your render(content) → Image  │
 └──────────────────────┘                          │  render thread: draws the image   │
                                                   │   in vkQueuePresentKHR / SwapBuf  │
                                                   └───────────────────────────────────┘
```

1. The game loads your layer library (Vulkan manifest or `LD_PRELOAD`). On its first frame the layer starts a background thread that connects to your application and says which game it is ([`Hello`]: graphics API, pid, Steam app id, executable name).
2. Your application's [`server::Provider`] decides per game what to show and returns it as bytes. The server sends changes (polled every 100 ms) and a heartbeat every second.
3. On the game side your `render` function turns those bytes into a premultiplied RGBA [`Image`] plus a corner and a margin. The render thread uploads it once and draws it on top of every presented frame.

## Quick start

```toml
[dependencies]
ingame-overlay = { git = "https://github.com/Mumcord/ingame-overlay", tag = "v0.1.0" }
```

Pick your names once; both sides must use the same values:

```rust
pub const OVERLAY: ingame_overlay::App = ingame_overlay::App {
    id: "myapp-overlay",                 // endpoint @myapp-overlay-<uid>, log prefix
    socket_env: "MYAPP_OVERLAY_SOCKET",  // replaces the endpoint name (tests)
    debug_env: "MYAPP_OVERLAY_DEBUG",    // 1 = diagnostics on the game's stderr
    disable_env: "MYAPP_OVERLAY_DISABLE" // 1 = no overlay in this game
};
```

**Application side** (Linux):

```rust
use std::sync::Arc;
use ingame_overlay::{Hello, server};

struct Show;

impl server::Provider for Show {
    type Game = String;
    fn connected(&self, hello: &Hello) -> Option<String> {
        Some(hello.exe.clone()) // None = this game gets no overlay
    }
    fn content(&self, game: &mut String) -> Vec<u8> {
        format!("hello {game}").into_bytes() // empty = draw nothing
    }
}

let _server = server::start(OVERLAY, Arc::new(Show))?;
```

**Game side:** a separate crate with `crate-type = ["cdylib"]` that depends on `ingame-overlay` with the `layer` feature:

```rust
use ingame_overlay::layer::LayerConfig;
use ingame_overlay::{Corner, Frame, Image};

static CONFIG: LayerConfig = LayerConfig { app: OVERLAY, render };
ingame_overlay::export_layer!(CONFIG);

fn render(content: &[u8], display_scale: f32) -> Option<Frame> {
    let image: Image = draw_somehow(content, display_scale)?; // premultiplied RGBA
    Some(Frame { image, corner: Corner::TopRight, margin: 16 })
}
```

Never call `export_layer!` in your application binary: it exports `glXSwapBuffers` and friends, which would replace your own GL functions.

A complete, runnable pair is in [`examples/demo_app.rs`](examples/demo_app.rs) and [`examples/demo_layer.rs`](examples/demo_layer.rs): a level meter that rises and falls in the top-right corner.

```sh
cargo build --features layer --example demo_layer
cargo run --example demo_app
LD_PRELOAD=$PWD/target/debug/examples/libdemo_layer.so glxgears   # in another terminal
```

## Installing the Vulkan layer

The Vulkan loader finds implicit layers through JSON manifests. For a per-user install, write one to `$XDG_DATA_HOME/vulkan/implicit_layer.d/` (default `~/.local/share/vulkan/implicit_layer.d/`); a system package can use `/usr/share/vulkan/implicit_layer.d/`. Every Vulkan program started afterwards loads the layer.

```json
{
  "file_format_version": "1.2.0",
  "layer": {
    "name": "VK_LAYER_MYAPP_overlay",
    "type": "GLOBAL",
    "library_path": "/usr/lib/myapp/libmyapp_overlay_layer.so",
    "api_version": "1.3.0",
    "implementation_version": "1",
    "description": "MyApp in-game overlay",
    "functions": {
      "vkNegotiateLoaderLayerInterfaceVersion": "ingame_overlay_vkNegotiateLoaderLayerInterfaceVersion"
    },
    "disable_environment": {
      "MYAPP_OVERLAY_DISABLE": "1"
    }
  }
}
```

- `name` is yours; it must start with `VK_LAYER_` and be unique on the system.
- `library_path` must be absolute. Point it at a copy of the library that stays put, for example a per-version folder under `$XDG_DATA_HOME`: running games keep the library mapped, so updating or removing your application (or unmounting its AppImage) must never pull the file away from them. Write a new copy through a temporary file and a rename, never in place.
- `functions.vkNegotiateLoaderLayerInterfaceVersion` must be exactly `ingame_overlay_vkNegotiateLoaderLayerInterfaceVersion`.
- `disable_environment` lets a user switch the overlay off for one game (for example as a Steam launch option: `MYAPP_OVERLAY_DISABLE=1 %command%`). The layer checks the same variable itself, so it also covers `LD_PRELOAD`.
- Remove the manifest when the user turns the overlay off globally. Then no game loads the layer at all.
- Check that a game picked it up: `VK_LOADER_DEBUG=layer` lists the loaded layers; `MYAPP_OVERLAY_DEBUG=1` prints the layer's own diagnostics to the game's stderr (Proton: `PROTON_LOG=1`, then `steam-<appid>.log`). The diagnostics contain sizes and counts, never your content.

**OpenGL games** do not load Vulkan layers. Start them with the library preloaded, for example as a Steam launch option: `LD_PRELOAD="$LD_PRELOAD:/usr/lib/myapp/libmyapp_overlay_layer.so" %command%`. Programs that look up the swap function with `dlsym` on their own library handle are not reached. Only one library built on this crate can hook OpenGL in a process (the first one preloaded wins); Vulkan layers of several applications coexist.

## Behaviour you can rely on

- **Input passthrough.** The layer only draws. It never reads, grabs, filters or delays keyboard, mouse or controller input and never changes the game's window or cursor. All input goes to the game; the overlay is not interactive.
- **Crash-safe fallback.** If your application is not running, quits, crashes or hangs, the game side draws nothing: a closed connection ends the session at once, a missing heartbeat after 3 seconds ([`client::STALE_AFTER`]). It retries every 2 seconds. Every entry point catches panics, your renderer runs inside `catch_unwind`, and the game's own present or swap call always goes through, also when drawing fails.
- **Never blocks the game.** IPC and rendering run on a background thread; the render thread only takes the finished image with `try_lock` and keeps the previous one if it is busy.
- **Same user only.** The endpoint is an abstract Unix socket (`@<id>-<uid>`), reachable from the Steam Linux Runtime and Flatpak because they share the host's network namespace. Abstract sockets have no file permissions, so both sides check the peer's uid (`SO_PEERCRED`) and refuse other users.
- **Bounded input.** Every frame is at most 64 KiB; every length is checked and anything malformed closes the connection.

## Anti-cheat

Read [ANTI-CHEAT.md](ANTI-CHEAT.md) before you ship. In short: the layer is code inside the game process, the same technique as the Steam overlay or MangoHud, and some anti-cheat systems refuse or punish that. Keep the overlay off by default for games known to object and tell users plainly.

## Platforms

- **Linux:** everything (server, client, layer).
- **Windows:** the protocol, the client and the named-pipe endpoint build (for a future graphics hook); there is no server and no layer.
- **macOS and others:** the protocol builds; the client reports `Unsupported`.

## Support

Bug reports and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). Security problems: [SECURITY.md](SECURITY.md).

## Licence

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT licence](LICENSE-MIT) at your option. Where the code came from: [ORIGIN.md](ORIGIN.md).

[`Hello`]: src/wire.rs
[`Image`]: src/frame.rs
[`server::Provider`]: src/server.rs
[`client::STALE_AFTER`]: src/client.rs
