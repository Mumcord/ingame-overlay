//! The names one application uses for its overlay, so that several applications can ship an
//! overlay built on this crate side by side.

/// Names of one application's overlay. Both sides (the application and its layer library) must
/// use the same values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct App {
    /// Base of the endpoint name (`@<id>-<uid>` on Linux, `\\.\pipe\<id>-<user>` on Windows),
    /// the game-side thread name and the log prefix, e.g. `"mumcord-overlay"`.
    pub id: &'static str,
    /// Environment variable that replaces the endpoint name, for isolated test runs.
    pub socket_env: &'static str,
    /// Environment variable that turns on diagnostics on the game side (`1`).
    pub debug_env: &'static str,
    /// Environment variable that switches the overlay off for one game (`1`). Name it as the
    /// `disable_environment` of the Vulkan layer manifest too.
    pub disable_env: &'static str,
}

impl App {
    /// Whether `var` is set to something other than empty or `0`.
    #[cfg(all(feature = "layer", target_os = "linux"))]
    pub(crate) fn flag(var: &str) -> bool {
        std::env::var_os(var).is_some_and(|v| !v.is_empty() && v != "0")
    }
}
