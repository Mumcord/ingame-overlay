//! An in-game overlay for Linux games: a Vulkan layer and an OpenGL `LD_PRELOAD` hook that draw
//! an application's overlay inside games, and the local channel between the application and
//! the game.
//!
//! - [`server`] (Linux): the application listens on a per-user endpoint ([`endpoint`]), learns
//!   which game connected ([`wire::Hello`]) and streams its content and a heartbeat.
//! - [`client`]: the game side of the channel, on a background thread inside the game.
//! - `layer` (feature `layer`, Linux): the Vulkan layer and OpenGL hook. The application's
//!   renderer turns the content into a [`frame::Frame`], which the layer draws on top of every
//!   presented image.
//!
//! The content is opaque to this crate, so what the overlay shows (and its settings) stays in
//! the application. The overlay never takes input: everything goes to the game. Any failure on
//! either side means "draw nothing"; the game keeps running.
//!
//! Everything except the layer is std-only (plus `libc` on Linux for the peer check).

mod app;
pub mod client;
pub mod endpoint;
pub mod frame;
#[cfg(all(feature = "layer", target_os = "linux"))]
pub mod layer;
#[cfg(target_os = "linux")]
pub mod server;
pub mod wire;

pub use app::App;
pub use frame::{Corner, Frame, Image};
pub use wire::{Api, Hello, Message};
