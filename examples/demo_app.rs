//! A tiny application that feeds the demo layer (`examples/demo_layer.rs`): a level meter that
//! rises and falls, shown in the top-right corner of every game that loaded the layer.
//!
//! ```sh
//! cargo build --features layer --example demo_layer
//! cargo run --example demo_app
//! # in another terminal, any OpenGL program (or a Vulkan one with the manifest from the README):
//! LD_PRELOAD=$PWD/target/debug/examples/libdemo_layer.so glxgears
//! ```
//!
//! The content format (shared with the demo layer): `u8` corner (0–3), `u8` level (0–255),
//! then the RGBA colour of the bar.

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use std::sync::Arc;
    use std::time::Instant;

    use ingame_overlay::{App, Hello, server};

    /// Must match `examples/demo_layer.rs`.
    const APP: App = App {
        id: "ingame-overlay-demo",
        socket_env: "INGAME_OVERLAY_DEMO_SOCKET",
        debug_env: "INGAME_OVERLAY_DEMO_DEBUG",
        disable_env: "INGAME_OVERLAY_DEMO_DISABLE",
    };

    struct Meter {
        start: Instant,
    }

    impl server::Provider for Meter {
        type Game = ();

        fn connected(&self, hello: &Hello) -> Option<()> {
            println!(
                "{} connected ({:?}, pid {})",
                hello.exe, hello.api, hello.pid
            );
            Some(())
        }

        fn content(&self, _game: &mut ()) -> Vec<u8> {
            let t = self.start.elapsed().as_secs_f32();
            // 0–255 by construction.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let level = ((t * 2.0).sin() * 0.5 + 0.5) * 255.0;
            vec![1, level as u8, 80, 200, 120, 255]
        }

        fn disconnected(&self, _game: ()) {
            println!("a game disconnected");
        }
    }

    let _server = server::start(
        APP,
        Arc::new(Meter {
            start: Instant::now(),
        }),
    )?;
    println!(
        "listening on @{}; press Ctrl+C to stop",
        ingame_overlay::endpoint::name(&APP)
    );
    loop {
        std::thread::park();
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("The demo needs Linux.");
}
