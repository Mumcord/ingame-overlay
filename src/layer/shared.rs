//! State shared by the Vulkan and OpenGL paths: the background IPC thread and the finished
//! overlay frame it publishes for the render thread.
//!
//! The render thread never waits: it compares [`generation`] with what it last uploaded and only
//! then tries to take the frame with `try_lock`; if the IPC thread holds the lock that frame
//! keeps the previous image.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once, OnceLock};

use crate::frame::{Frame, display_scale_for};
use crate::wire::{self, Api, Hello};

static FRAME: Mutex<Option<Arc<Frame>>> = Mutex::new(None);
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Display scale (f32 bits) the IPC thread renders at; set from the swapchain height.
static DISPLAY_SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0
static START: Once = Once::new();
static DISABLED: OnceLock<bool> = OnceLock::new();

/// Bumped every time the frame changes.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// The current frame, or `Err(())` when the IPC thread is publishing right now (try again next
/// frame). Never blocks.
pub fn try_frame() -> Result<Option<Arc<Frame>>, ()> {
    match FRAME.try_lock() {
        Ok(slot) => Ok(slot.clone()),
        Err(std::sync::TryLockError::Poisoned(p)) => Ok(p.into_inner().clone()),
        Err(std::sync::TryLockError::WouldBlock) => Err(()),
    }
}

fn publish(frame: Option<Frame>) {
    let mut slot = FRAME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *slot = frame.map(Arc::new);
    GENERATION.fetch_add(1, Ordering::Release);
}

pub fn set_display_height(height: u32) {
    DISPLAY_SCALE.store(display_scale_for(height).to_bits(), Ordering::Relaxed);
}

/// Starts the IPC thread once per process. Errors only mean no overlay.
pub fn start(api: Api) {
    let Some(config) = super::config() else {
        return;
    };
    START.call_once(|| {
        let hello = hello(api);
        super::log::debug!(
            "active: {:?}, exe {:?}, Steam app {:?}",
            hello.api,
            hello.exe,
            hello.steam_app_id
        );
        let spawned = std::thread::Builder::new()
            .name(config.app.id.into())
            .spawn(move || run(config, &hello));
        // Without the thread there is simply no overlay; the game is unaffected.
        drop(spawned);
    });
}

fn run(config: &'static super::LayerConfig, hello: &Hello) -> ! {
    crate::client::run(&config.app, hello, |content| {
        let frame = content.and_then(|content| {
            let scale = f32::from_bits(DISPLAY_SCALE.load(Ordering::Relaxed));
            // A panicking renderer only means no overlay; the game is unaffected.
            std::panic::catch_unwind(|| (config.render)(content, scale))
                .ok()
                .flatten()
                .filter(|f| f.image.is_valid())
        });
        // Only sizes: the content may be personal and stays out of the log.
        match (content, &frame) {
            (None, _) => super::log::debug!("not connected or nothing to show"),
            (Some(c), Some(f)) => super::log::debug!(
                "content of {} bytes, overlay {}x{}",
                c.len(),
                f.image.width,
                f.image.height
            ),
            (Some(c), None) => {
                super::log::debug!("content of {} bytes, nothing to draw", c.len());
            }
        }
        publish(frame);
    })
}

fn hello(api: Api) -> Hello {
    let steam_app_id = ["SteamAppId", "SteamGameId"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .find_map(|v| v.trim().parse::<u32>().ok().filter(|id| *id > 0));
    Hello {
        version: wire::VERSION,
        api,
        pid: std::process::id(),
        steam_app_id,
        exe: exe_name(),
    }
}

/// The game's executable name. Under Wine/Proton `argv[0]` is the Windows path of the game's
/// `.exe`, which is what applications match against; natively it is the program path.
fn exe_name() -> String {
    let argv0 = std::fs::read("/proc/self/cmdline")
        .ok()
        .and_then(|raw| {
            raw.split(|b| *b == 0)
                .next()
                .map(|a| String::from_utf8_lossy(a).into_owned())
        })
        .unwrap_or_default();
    base_name(&argv0).to_owned()
}

fn base_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Whether the overlay is off for this process: the user set [`crate::App::disable_env`] (the
/// variable the Vulkan manifest names as its disable switch), or no application configured the
/// layer. Read once; the render path calls it every frame.
pub fn disabled() -> bool {
    *DISABLED.get_or_init(|| super::config().is_none_or(|c| crate::App::flag(c.app.disable_env)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exe_names_come_from_unix_and_windows_paths() {
        assert_eq!(base_name("/usr/bin/vkcube"), "vkcube");
        assert_eq!(
            base_name(r"Z:\games\Foo\Foo-Win64-Shipping.exe"),
            "Foo-Win64-Shipping.exe"
        );
        assert_eq!(base_name("cs2"), "cs2");
    }

    #[test]
    fn frames_are_published_with_a_new_generation() {
        let before = generation();
        publish(None);
        assert!(generation() > before);
        assert!(matches!(try_frame(), Ok(None)));
    }
}
