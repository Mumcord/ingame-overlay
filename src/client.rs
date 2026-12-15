//! The game side of the channel. Runs on its own background thread inside the game, never on
//! the game's render thread: it connects, reads messages with blocking I/O and hands every change
//! to a callback, which publishes the result for the render thread to pick up without waiting.
//!
//! Crash safety: every failure (no application, a closed or broken connection, a malformed
//! message, a missing heartbeat) only ends the session and reports "draw nothing"; the client
//! then tries again every [`RETRY_EVERY`]. The game never waits for the application.

use std::io::Write;
use std::time::Duration;

use crate::App;
use crate::wire::{self, Hello, Message};

/// The application sends a heartbeat every second; three missed ones make the content stale.
pub const STALE_AFTER: Duration = Duration::from_secs(3);
/// Pause between connection attempts while the application is not running.
pub const RETRY_EVERY: Duration = Duration::from_secs(2);

/// Applies one incoming message to the current content. Returns whether it changed.
pub fn apply(message: Message, content: &mut Vec<u8>) -> bool {
    match message {
        Message::Content(c) => {
            let changed = *content != c;
            *content = c;
            changed
        }
        Message::Heartbeat | Message::Hello(_) => false,
    }
}

/// Connects to the application forever, calling `on_update` whenever what to draw changes:
/// `Some(content)` with the application's content, `None` while not connected, stale or when
/// the content is empty. Never returns.
pub fn run(app: &App, hello: &Hello, mut on_update: impl FnMut(Option<&[u8]>)) -> ! {
    loop {
        if let Ok(stream) = connect(app) {
            serve(stream, hello, &mut on_update);
            on_update(None);
        }
        std::thread::sleep(RETRY_EVERY);
    }
}

fn serve(mut stream: Stream, hello: &Hello, on_update: &mut impl FnMut(Option<&[u8]>)) {
    let Ok(frame) = Message::Hello(hello.clone()).encode() else {
        return;
    };
    if stream.write_all(&frame).is_err() {
        return;
    }
    let mut content = Vec::new();
    // A read error is a closed, broken or silent (stale) connection; all end the session.
    while let Ok(message) = wire::read_message(&mut stream) {
        if apply(message, &mut content) {
            on_update((!content.is_empty()).then_some(content.as_slice()));
        }
    }
}

#[cfg(target_os = "linux")]
type Stream = std::os::unix::net::UnixStream;

#[cfg(target_os = "linux")]
fn connect(app: &App) -> std::io::Result<Stream> {
    let stream = crate::endpoint::connect(app)?;
    stream.set_read_timeout(Some(STALE_AFTER))?;
    stream.set_write_timeout(Some(STALE_AFTER))?;
    Ok(stream)
}

/// A named pipe opened as a file. There is no read timeout on a synchronous pipe handle; a hung
/// application would keep the old content, so the application closes the pipe when it quits,
/// which ends the read.
#[cfg(windows)]
type Stream = std::fs::File;

#[cfg(windows)]
fn connect(app: &App) -> std::io::Result<Stream> {
    let path = crate::endpoint::path(app)
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
}

#[cfg(not(any(target_os = "linux", windows)))]
type Stream = std::io::Empty;

#[cfg(not(any(target_os = "linux", windows)))]
fn connect(_app: &App) -> std::io::Result<Stream> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_new_content_counts_as_a_change() {
        let mut content = Vec::new();
        assert!(apply(Message::Content(vec![1]), &mut content));
        assert_eq!(content, vec![1]);
        assert!(!apply(Message::Content(vec![1]), &mut content));
        assert!(!apply(Message::Heartbeat, &mut content));
        assert!(apply(Message::Content(Vec::new()), &mut content));
        assert!(content.is_empty());
    }
}
