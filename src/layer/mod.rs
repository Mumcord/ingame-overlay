//! The Linux game side: a Vulkan layer and an OpenGL `LD_PRELOAD` hook that draw the
//! application's overlay inside games (feature `layer`, Linux only).
//!
//! - **Vulkan:** the application installs an implicit layer manifest that points at its layer
//!   library, so every Vulkan game (also DXVK and VKD3D under Wine or Proton) loads it. See the
//!   README for the manifest.
//! - **OpenGL:** the same library, loaded with `LD_PRELOAD`, interposes `glXSwapBuffers` and
//!   `eglSwapBuffers` (and returns the same hooks from `glXGetProcAddress[ARB]` and
//!   `eglGetProcAddress`).
//!
//! The library is a small `cdylib` crate of the application that calls [`export_layer!`](crate::export_layer!) with
//! its [`LayerConfig`]. A background thread inside the game talks to the application (see
//! [`crate::client`]) and calls the application's renderer whenever the content changes, never
//! per frame; the render thread only uploads the finished image and draws it.
//!
//! **Input passthrough:** the layer only draws. It never reads, grabs, filters or delays
//! keyboard, mouse or controller input, and it never changes the game's window or cursor; all
//! input goes to the game unchanged. An overlay built on this crate is not interactive inside
//! the game.
//!
//! **Crash safety:** every entry point catches panics, the renderer is called inside
//! `catch_unwind`, and any failure (no application, a broken connection, a missing heartbeat, a
//! malformed message, a renderer that returns nothing, a Vulkan or GL error) means "draw
//! nothing" while the game's own call always goes through. When the application quits or
//! crashes, the overlay disappears within [`crate::client::STALE_AFTER`] and the game keeps
//! running.

use std::sync::OnceLock;

use crate::App;
use crate::frame::Frame;

mod gl;
mod log;
mod shared;
mod vulkan;

/// What an application's layer library draws and how it finds the application.
#[derive(Debug, Clone, Copy)]
pub struct LayerConfig {
    /// Endpoint and environment names; must match what the application uses.
    pub app: App,
    /// Turns the application's content into an image. Runs on the layer's background thread
    /// whenever the content changes (never per frame), with the display scale of the game's
    /// screen (1 up to 1080p, 2 at 4K). `None` draws nothing. A panic also draws nothing.
    pub render: fn(content: &[u8], display_scale: f32) -> Option<Frame>,
}

static CONFIG: OnceLock<&'static LayerConfig> = OnceLock::new();

/// The configuration the first exported entry point registered.
fn config() -> Option<&'static LayerConfig> {
    CONFIG.get().copied()
}

/// Exports the layer's entry points from the application's `cdylib` crate:
///
/// - `ingame_overlay_vkNegotiateLoaderLayerInterfaceVersion`, the function the Vulkan layer
///   manifest names under `functions.vkNegotiateLoaderLayerInterfaceVersion`;
/// - `glXSwapBuffers`, `eglSwapBuffers`, `glXGetProcAddress`, `glXGetProcAddressARB` and
///   `eglGetProcAddress` for the OpenGL hook through `LD_PRELOAD`.
///
/// Use it exactly once, in a crate with `crate-type = ["cdylib"]`, never in an application
/// binary: the OpenGL exports would replace the application's own GL functions.
///
/// ```ignore
/// static CONFIG: ingame_overlay::layer::LayerConfig = ingame_overlay::layer::LayerConfig {
///     app: my_app::OVERLAY,
///     render: my_app::render,
/// };
/// ingame_overlay::export_layer!(CONFIG);
/// ```
#[macro_export]
macro_rules! export_layer {
    ($config:path) => {
        /// Vulkan loader entry point.
        ///
        /// # Safety
        /// Called by the Vulkan loader with a valid pointer.
        #[unsafe(no_mangle)]
        pub unsafe extern "system" fn ingame_overlay_vkNegotiateLoaderLayerInterfaceVersion(
            info: *mut ::core::ffi::c_void,
        ) -> i32 {
            unsafe { $crate::layer::__private::vk_negotiate(&$config, info) }
        }

        /// # Safety
        /// Same contract as the real `glXSwapBuffers`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn glXSwapBuffers(
            display: *mut ::core::ffi::c_void,
            drawable: ::core::ffi::c_ulong,
        ) {
            unsafe { $crate::layer::__private::glx_swap_buffers(&$config, display, drawable) }
        }

        /// # Safety
        /// Same contract as the real `eglSwapBuffers`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn eglSwapBuffers(
            display: *mut ::core::ffi::c_void,
            surface: *mut ::core::ffi::c_void,
        ) -> ::core::ffi::c_uint {
            unsafe { $crate::layer::__private::egl_swap_buffers(&$config, display, surface) }
        }

        /// # Safety
        /// Same contract as the real `glXGetProcAddress`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn glXGetProcAddress(
            name: *const ::core::ffi::c_char,
        ) -> *const ::core::ffi::c_void {
            unsafe { $crate::layer::__private::glx_get_proc_address(&$config, name) }
        }

        /// # Safety
        /// Same contract as the real `glXGetProcAddressARB`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn glXGetProcAddressARB(
            name: *const ::core::ffi::c_char,
        ) -> *const ::core::ffi::c_void {
            unsafe { $crate::layer::__private::glx_get_proc_address_arb(&$config, name) }
        }

        /// # Safety
        /// Same contract as the real `eglGetProcAddress`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn eglGetProcAddress(
            name: *const ::core::ffi::c_char,
        ) -> *const ::core::ffi::c_void {
            unsafe { $crate::layer::__private::egl_get_proc_address(&$config, name) }
        }
    };
}

/// Used by [`export_layer!`](crate::export_layer!); not a stable interface.
#[doc(hidden)]
pub mod __private {
    use std::ffi::{c_char, c_uint, c_ulong, c_void};

    use super::{CONFIG, LayerConfig, gl, vulkan};

    fn configure(config: &'static LayerConfig) {
        CONFIG.get_or_init(|| config);
    }

    /// # Safety
    /// Called by the Vulkan loader with a valid pointer.
    pub unsafe fn vk_negotiate(config: &'static LayerConfig, info: *mut c_void) -> i32 {
        configure(config);
        unsafe { vulkan::negotiate_loader_layer_interface_version(info.cast()) }.as_raw()
    }

    /// # Safety
    /// Same contract as the real `glXSwapBuffers`.
    pub unsafe fn glx_swap_buffers(
        config: &'static LayerConfig,
        display: *mut c_void,
        drawable: c_ulong,
    ) {
        configure(config);
        unsafe { gl::glx_swap_buffers(display, drawable) }
    }

    /// # Safety
    /// Same contract as the real `eglSwapBuffers`.
    pub unsafe fn egl_swap_buffers(
        config: &'static LayerConfig,
        display: *mut c_void,
        surface: *mut c_void,
    ) -> c_uint {
        configure(config);
        unsafe { gl::egl_swap_buffers(display, surface) }
    }

    /// # Safety
    /// Same contract as the real `glXGetProcAddress`.
    pub unsafe fn glx_get_proc_address(
        config: &'static LayerConfig,
        name: *const c_char,
    ) -> *const c_void {
        configure(config);
        unsafe { gl::glx_get_proc_address(name) }
    }

    /// # Safety
    /// Same contract as the real `glXGetProcAddressARB`.
    pub unsafe fn glx_get_proc_address_arb(
        config: &'static LayerConfig,
        name: *const c_char,
    ) -> *const c_void {
        configure(config);
        unsafe { gl::glx_get_proc_address_arb(name) }
    }

    /// # Safety
    /// Same contract as the real `eglGetProcAddress`.
    pub unsafe fn egl_get_proc_address(
        config: &'static LayerConfig,
        name: *const c_char,
    ) -> *const c_void {
        configure(config);
        unsafe { gl::egl_get_proc_address(name) }
    }
}
