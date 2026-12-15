//! The application side of the channel (Linux). One accept loop; each connected game gets a
//! thread that reads its [`Hello`], then streams the content and a heartbeat. Writes use a short
//! timeout so a stuck game only drops its own connection. The socket is abstract (see
//! [`crate::endpoint`]) so games inside the Steam Linux Runtime container reach it; connections
//! from other users are refused.

use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::App;
use crate::wire::{self, Hello, Message};

/// How often a heartbeat goes to every game.
pub const HEARTBEAT: Duration = Duration::from_secs(1);
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
/// How often each game's thread asks the [`Provider`] for new content.
pub const POLL: Duration = Duration::from_millis(100);

/// What the application shows in each game.
pub trait Provider: Send + Sync + 'static {
    /// Per-game state, e.g. which game it is.
    type Game: Send + 'static;

    /// A game connected and introduced itself. `None` refuses it: it is told to draw nothing
    /// and the connection is closed.
    fn connected(&self, hello: &Hello) -> Option<Self::Game>;

    /// The current content for `game`; empty = draw nothing. Called every [`POLL`]; only changes
    /// are sent. Must not block for long.
    fn content(&self, game: &mut Self::Game) -> Vec<u8>;

    /// A game went away (closed, crashed or stopped reading).
    fn disconnected(&self, game: Self::Game) {
        drop(game);
    }
}

/// Owns the listener thread; dropping it stops accepting. The abstract name is released when
/// the listener closes, so there is no socket file to clean up.
#[derive(Debug)]
pub struct Server {
    app: App,
    running: Arc<AtomicBool>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        // Unblock the accept by connecting once.
        let _ = crate::endpoint::connect(&self.app);
    }
}

/// Starts serving `app`'s endpoint. Fails with `AddrInUse` while another instance already
/// serves this user.
pub fn start<P: Provider>(app: App, provider: Arc<P>) -> std::io::Result<Server> {
    let listener = crate::endpoint::bind(&app)?;
    let running = Arc::new(AtomicBool::new(true));
    let server = Server {
        app,
        running: running.clone(),
    };
    std::thread::Builder::new()
        .name(format!("{}-ipc", app.id))
        .spawn(move || accept_loop(&app, &listener, &provider, &running))?;
    Ok(server)
}

fn accept_loop<P: Provider>(
    app: &App,
    listener: &UnixListener,
    provider: &Arc<P>,
    running: &AtomicBool,
) {
    for stream in listener.incoming() {
        if !running.load(Ordering::Relaxed) {
            return;
        }
        let Ok(stream) = stream else { continue };
        if !crate::endpoint::same_user(&stream) {
            continue;
        }
        let provider = provider.clone();
        // One thread per game; it ends when the game disconnects. Without a thread that game
        // simply gets no overlay.
        let _ = std::thread::Builder::new()
            .name(format!("{}-game", app.id))
            .spawn(move || serve_game(stream, provider.as_ref()));
    }
}

fn send(stream: &mut UnixStream, message: &Message) -> bool {
    message
        .encode()
        .is_ok_and(|frame| stream.write_all(&frame).is_ok())
}

fn serve_game<P: Provider>(mut stream: UnixStream, provider: &P) {
    if stream.set_write_timeout(Some(WRITE_TIMEOUT)).is_err()
        || stream.set_read_timeout(Some(WRITE_TIMEOUT)).is_err()
    {
        return;
    }
    let hello = match wire::read_message(&mut stream) {
        Ok(Message::Hello(h)) if h.version == wire::VERSION => h,
        // Unknown version or wrong first message: draw nothing and close.
        Ok(_) | Err(_) => {
            send(&mut stream, &Message::Content(Vec::new()));
            return;
        }
    };
    let Some(mut game) = provider.connected(&hello) else {
        send(&mut stream, &Message::Content(Vec::new()));
        return;
    };
    stream_content(&mut stream, provider, &mut game);
    provider.disconnected(game);
}

fn stream_content<P: Provider>(stream: &mut UnixStream, provider: &P, game: &mut P::Game) {
    let mut last = provider.content(game);
    if !send(stream, &Message::Content(last.clone())) {
        return;
    }
    let mut last_beat = Instant::now();
    loop {
        std::thread::sleep(POLL);
        let content = provider.content(game);
        if content != last {
            if !send(stream, &Message::Content(content.clone())) {
                return;
            }
            last = content;
        }
        if last_beat.elapsed() >= HEARTBEAT {
            last_beat = Instant::now();
            if !send(stream, &Message::Heartbeat) {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fixed(Mutex<Vec<u8>>);

    impl Provider for Fixed {
        type Game = String;

        fn connected(&self, hello: &Hello) -> Option<String> {
            (hello.exe != "refused").then(|| hello.exe.clone())
        }

        fn content(&self, _game: &mut String) -> Vec<u8> {
            self.0.lock().map(|c| c.clone()).unwrap_or_default()
        }
    }

    fn app(id: &'static str) -> App {
        App {
            id,
            socket_env: "INGAME_OVERLAY_SERVER_TEST_UNUSED",
            debug_env: "INGAME_OVERLAY_SERVER_TEST_UNUSED",
            disable_env: "INGAME_OVERLAY_SERVER_TEST_UNUSED",
        }
    }

    fn hello(exe: &str) -> Message {
        Message::Hello(Hello {
            version: wire::VERSION,
            api: wire::Api::Vulkan,
            pid: std::process::id(),
            steam_app_id: None,
            exe: exe.into(),
        })
    }

    #[test]
    fn games_get_the_content_and_its_changes() {
        let app = app("ingame-overlay-server-test-content");
        let provider = Arc::new(Fixed(Mutex::new(b"one".to_vec())));
        let _server = start(app, provider.clone()).expect("start");
        let mut game = crate::endpoint::connect(&app).expect("connect");
        game.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("timeout");
        assert!(send(&mut game, &hello("game")));
        assert_eq!(
            wire::read_message(&mut game).expect("first"),
            Message::Content(b"one".to_vec())
        );
        *provider.0.lock().expect("lock") = b"two".to_vec();
        let next = loop {
            match wire::read_message(&mut game).expect("next") {
                Message::Heartbeat => {}
                other => break other,
            }
        };
        assert_eq!(next, Message::Content(b"two".to_vec()));
    }

    #[test]
    fn refused_games_are_told_to_draw_nothing() {
        let app = app("ingame-overlay-server-test-refused");
        let _server = start(app, Arc::new(Fixed(Mutex::new(b"x".to_vec())))).expect("start");
        let mut game = crate::endpoint::connect(&app).expect("connect");
        assert!(send(&mut game, &hello("refused")));
        assert_eq!(
            wire::read_message(&mut game).expect("answer"),
            Message::Content(Vec::new())
        );
        assert!(wire::read_message(&mut game).is_err(), "closed");
    }
}
