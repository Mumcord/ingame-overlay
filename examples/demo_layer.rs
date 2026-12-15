//! The layer library for `examples/demo_app.rs`: renders the app's level meter. Built as a
//! `cdylib` (`cargo build --features layer --example demo_layer`), it is what an application
//! ships next to its binary; see the README for the Vulkan manifest and `LD_PRELOAD`.

#[cfg(target_os = "linux")]
mod linux {
    use ingame_overlay::layer::LayerConfig;
    use ingame_overlay::{App, Corner, Frame, Image};

    /// Must match `examples/demo_app.rs`.
    static CONFIG: LayerConfig = LayerConfig {
        app: App {
            id: "ingame-overlay-demo",
            socket_env: "INGAME_OVERLAY_DEMO_SOCKET",
            debug_env: "INGAME_OVERLAY_DEMO_DEBUG",
            disable_env: "INGAME_OVERLAY_DEMO_DISABLE",
        },
        render,
    };

    ingame_overlay::export_layer!(CONFIG);

    /// Content: `u8` corner, `u8` level, RGBA of the bar. Anything else draws nothing.
    fn render(content: &[u8], scale: f32) -> Option<Frame> {
        let [corner, level, r, g, b, a] = *content else {
            return None;
        };
        let corner = match corner {
            0 => Corner::TopLeft,
            1 => Corner::TopRight,
            2 => Corner::BottomLeft,
            3 => Corner::BottomRight,
            _ => return None,
        };
        // Small positive sizes.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let px = |v: f32| (v * scale).round() as u32;
        let (width, height) = (px(200.0), px(24.0));
        let mut image = Image::new(width, height);
        let filled = width * u32::from(level) / 255;
        for y in 0..height {
            for x in 0..width {
                // Premultiplied: a dark translucent background, the bar on top.
                let pixel = if x < filled {
                    premultiply([r, g, b, a])
                } else {
                    [0, 0, 0, 140]
                };
                let i = ((y * width + x) * 4) as usize;
                image.pixels[i..i + 4].copy_from_slice(&pixel);
            }
        }
        Some(Frame {
            image,
            corner,
            margin: px(16.0),
        })
    }

    fn premultiply([r, g, b, a]: [u8; 4]) -> [u8; 4] {
        // At most 255 * 255 / 255.
        #[allow(clippy::cast_possible_truncation)]
        let m = |c: u8| (u16::from(c) * u16::from(a) / 255) as u8;
        [m(r), m(g), m(b), a]
    }
}
