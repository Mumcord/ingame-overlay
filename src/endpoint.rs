//! Where the application listens. Both ends compute the same per-user endpoint.

#[cfg(any(target_os = "linux", windows))]
use crate::App;

/// Linux: an abstract Unix socket (`@<id>-<uid>`), not a file in `$XDG_RUNTIME_DIR`.
/// Games in the Steam Linux Runtime (pressure-vessel) or Flatpak get their own runtime directory
/// that only contains selected forwarded sockets, so a socket file there is invisible to them;
/// they do share the host's network namespace, which is where abstract sockets live. Abstract
/// sockets have no file permissions, so both ends check that the other side runs as the same
/// user ([`same_user`]). [`App::socket_env`] replaces the name (isolated test runs).
#[cfg(target_os = "linux")]
pub fn name(app: &App) -> String {
    std::env::var(app.socket_env)
        .ok()
        .filter(|n| !n.is_empty())
        // Safety: getuid cannot fail and has no preconditions.
        .unwrap_or_else(|| format!("{}-{}", app.id, unsafe { libc::getuid() }))
}

#[cfg(target_os = "linux")]
fn address(app: &App) -> std::io::Result<std::os::unix::net::SocketAddr> {
    use std::os::linux::net::SocketAddrExt;
    std::os::unix::net::SocketAddr::from_abstract_name(name(app))
}

/// Binds the endpoint. Fails with `AddrInUse` while another instance (or anything else) holds it.
#[cfg(target_os = "linux")]
pub fn bind(app: &App) -> std::io::Result<std::os::unix::net::UnixListener> {
    std::os::unix::net::UnixListener::bind_addr(&address(app)?)
}

/// Connects to the application; refuses a listener that runs as another user (a squatter on
/// the name).
#[cfg(target_os = "linux")]
pub fn connect(app: &App) -> std::io::Result<std::os::unix::net::UnixStream> {
    let stream = std::os::unix::net::UnixStream::connect_addr(&address(app)?)?;
    if same_user(&stream) {
        Ok(stream)
    } else {
        Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
    }
}

/// Whether the process on the other end runs as our user (`SO_PEERCRED`; the kernel maps the
/// uid across user namespaces, so a game in a container still reports the host uid).
#[cfg(target_os = "linux")]
pub fn same_user(stream: &std::os::unix::net::UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // Safety: `cred` and `len` are valid for writes and `len` holds the buffer size.
    let ok = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut cred).cast(),
            &raw mut len,
        )
    } == 0;
    // Safety: getuid cannot fail and has no preconditions.
    ok && cred.uid == unsafe { libc::getuid() }
}

/// Named pipe per Windows user name (`\\.\pipe\<id>-<user>`). The application creates it with
/// the default security descriptor, which only grants the creating user (and SYSTEM /
/// administrators) access.
#[cfg(windows)]
pub fn path(app: &App) -> Option<std::path::PathBuf> {
    let user = std::env::var("USERNAME").ok()?;
    let safe: String = user
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    Some(std::path::PathBuf::from(format!(
        r"\\.\pipe\{}-{safe}",
        app.id
    )))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    const APP: App = App {
        id: "ingame-overlay-endpoint-test",
        socket_env: "INGAME_OVERLAY_ENDPOINT_TEST_SOCKET",
        debug_env: "INGAME_OVERLAY_ENDPOINT_TEST_DEBUG",
        disable_env: "INGAME_OVERLAY_ENDPOINT_TEST_DISABLE",
    };

    #[test]
    fn connects_to_the_same_user_without_a_file() {
        let unique = format!("ingame-overlay-test-{}", std::process::id());
        // Safety: the only test that reads or writes this variable.
        unsafe { std::env::set_var(APP.socket_env, &unique) };
        assert_eq!(name(&APP), unique);
        let listener = bind(&APP).expect("bind");
        assert_eq!(
            bind(&APP).expect_err("second bind").kind(),
            std::io::ErrorKind::AddrInUse
        );
        let client = connect(&APP).expect("connect");
        let (server_side, _) = listener.accept().expect("accept");
        assert!(same_user(&client));
        assert!(same_user(&server_side));
        drop(listener);
        assert!(connect(&APP).is_err(), "the name is gone with the listener");
    }
}
