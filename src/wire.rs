//! The binary protocol (version [`VERSION`]).
//!
//! Every message is a frame: a little-endian `u16` payload length (at most [`MAX_PAYLOAD`])
//! followed by the payload, whose first byte is the message type. Strings are UTF-8 with a `u8`
//! byte length (longer ones are cut at a character boundary when encoding). Decoding checks every
//! length and rejects anything malformed or unknown, so either side can drop a bad peer.
//!
//! | Type | Message     | Direction    | Payload after the type byte |
//! | ---- | ----------- | ------------ | --------------------------- |
//! | 1    | `Hello`     | game → app   | magic `IGOV`, `u16` version, `u8` api, `u32` pid, `u32` Steam app id (0 = none), str executable |
//! | 2    | `Content`   | app → game   | the application's own bytes; empty = draw nothing |
//! | 3    | `Heartbeat` | app → game   | – |
//!
//! The content is opaque to this crate: the application decides what it means and the game side
//! turns it into an image with the application's renderer (see `LayerConfig` in the `layer`
//! module). [`Reader`] and [`put_str`] help to build such payloads with the same conventions.

/// Protocol version; a game and an application only talk when both use the same one.
pub const VERSION: u16 = 1;
/// Largest payload of one frame in bytes, including the type byte.
pub const MAX_PAYLOAD: usize = u16::MAX as usize;
/// Largest content in bytes ([`MAX_PAYLOAD`] minus the type byte).
pub const MAX_CONTENT: usize = MAX_PAYLOAD - 1;

const MAGIC: &[u8; 4] = b"IGOV";
const TYPE_HELLO: u8 = 1;
const TYPE_CONTENT: u8 = 2;
const TYPE_HEARTBEAT: u8 = 3;

/// The graphics API the game draws with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    /// Vulkan, including DXVK and VKD3D under Wine or Proton.
    Vulkan,
    /// OpenGL through GLX or EGL.
    OpenGl,
    /// Direct3D 11 (reserved for a Windows hook).
    D3d11,
    /// Direct3D 12 (reserved for a Windows hook).
    D3d12,
}

impl Api {
    fn code(self) -> u8 {
        match self {
            Api::Vulkan => 1,
            Api::OpenGl => 2,
            Api::D3d11 => 3,
            Api::D3d12 => 4,
        }
    }

    fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            1 => Api::Vulkan,
            2 => Api::OpenGl,
            3 => Api::D3d11,
            4 => Api::D3d12,
            _ => return None,
        })
    }
}

/// A game that loaded the overlay introduces itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    /// The game side's [`VERSION`].
    pub version: u16,
    /// The graphics API the overlay is drawn with.
    pub api: Api,
    /// The game's process id.
    pub pid: u32,
    /// From Steam's `SteamAppId` / `SteamGameId` environment, `None` outside Steam.
    pub steam_app_id: Option<u32>,
    /// Executable file name, e.g. `cs2` or `Game-Win64-Shipping.exe` (Proton).
    pub exe: String,
}

/// One message of the protocol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// The game introduces itself; always the first message on a connection.
    Hello(Hello),
    /// What to draw, in the application's own format; empty = draw nothing.
    Content(Vec<u8>),
    /// The application is still there. Sent every second; see [`crate::client::STALE_AFTER`].
    Heartbeat,
}

/// Why a frame or payload was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The payload ended early or has bytes left over.
    Length,
    /// Unknown message type, bad magic, unknown enum value or invalid UTF-8.
    Invalid,
    /// A frame header announced more than [`MAX_PAYLOAD`] bytes, or the content is too large.
    TooLarge,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            DecodeError::Length => "wrong message length",
            DecodeError::Invalid => "invalid message",
            DecodeError::TooLarge => "message too large",
        })
    }
}

impl std::error::Error for DecodeError {}

impl Message {
    /// The complete frame (length header and payload). Fails with [`DecodeError::TooLarge`] for
    /// content over [`MAX_CONTENT`] bytes.
    pub fn encode(&self) -> Result<Vec<u8>, DecodeError> {
        let mut out = vec![0, 0];
        match self {
            Message::Hello(h) => {
                out.push(TYPE_HELLO);
                out.extend_from_slice(MAGIC);
                out.extend_from_slice(&h.version.to_le_bytes());
                out.push(h.api.code());
                out.extend_from_slice(&h.pid.to_le_bytes());
                out.extend_from_slice(&h.steam_app_id.unwrap_or(0).to_le_bytes());
                put_str(&mut out, &h.exe);
            }
            Message::Content(content) => {
                if content.len() > MAX_CONTENT {
                    return Err(DecodeError::TooLarge);
                }
                out.push(TYPE_CONTENT);
                out.extend_from_slice(content);
            }
            Message::Heartbeat => out.push(TYPE_HEARTBEAT),
        }
        let len = u16::try_from(out.len() - 2).map_err(|_| DecodeError::TooLarge)?;
        out[..2].copy_from_slice(&len.to_le_bytes());
        Ok(out)
    }

    /// Decodes one payload (the bytes after the frame header).
    pub fn decode(payload: &[u8]) -> Result<Message, DecodeError> {
        let mut r = Reader::new(payload);
        let message = match r.u8()? {
            TYPE_HELLO => {
                if r.take(4)? != MAGIC {
                    return Err(DecodeError::Invalid);
                }
                let version = r.u16()?;
                let api = Api::from_code(r.u8()?).ok_or(DecodeError::Invalid)?;
                let pid = r.u32()?;
                let steam = r.u32()?;
                let exe = r.str()?;
                Message::Hello(Hello {
                    version,
                    api,
                    pid,
                    steam_app_id: (steam != 0).then_some(steam),
                    exe,
                })
            }
            TYPE_CONTENT => Message::Content(r.rest().to_vec()),
            TYPE_HEARTBEAT => Message::Heartbeat,
            _ => return Err(DecodeError::Invalid),
        };
        r.finish()?;
        Ok(message)
    }
}

/// Payload length from a frame header.
pub fn frame_len(header: [u8; 2]) -> Result<usize, DecodeError> {
    let len = usize::from(u16::from_le_bytes(header));
    if len == 0 {
        Err(DecodeError::Length)
    } else if len > MAX_PAYLOAD {
        Err(DecodeError::TooLarge)
    } else {
        Ok(len)
    }
}

/// Reads one frame from a blocking reader.
pub fn read_message(reader: &mut impl std::io::Read) -> std::io::Result<Message> {
    let mut header = [0u8; 2];
    reader.read_exact(&mut header)?;
    let len = frame_len(header).map_err(std::io::Error::other)?;
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload)?;
    Message::decode(&payload).map_err(std::io::Error::other)
}

/// Appends `s` as a `u8` byte length and its UTF-8 bytes, cut at a character boundary after
/// 255 bytes.
pub fn put_str(out: &mut Vec<u8>, s: &str) {
    let mut end = s.len().min(usize::from(u8::MAX));
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    // `end` ≤ 255.
    out.push(u8::try_from(end).unwrap_or(0));
    out.extend_from_slice(&s.as_bytes()[..end]);
}

/// Reads little-endian numbers and [`put_str`] strings from a payload, checking every length.
#[derive(Debug)]
pub struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    /// Starts at the beginning of `bytes`.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    /// The next `n` bytes.
    pub fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.0.len() < n {
            return Err(DecodeError::Length);
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }

    /// Everything that is left.
    pub fn rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.0)
    }

    /// One byte.
    pub fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    /// A little-endian `u16`.
    pub fn u16(&mut self) -> Result<u16, DecodeError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    /// A little-endian `u32`.
    pub fn u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A string written by [`put_str`].
    pub fn str(&mut self) -> Result<String, DecodeError> {
        let len = usize::from(self.u8()?);
        let bytes = self.take(len)?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| DecodeError::Invalid)
    }

    /// Fails with [`DecodeError::Length`] when bytes are left over.
    pub fn finish(self) -> Result<(), DecodeError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(DecodeError::Length)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(message: &Message) -> Message {
        let frame = message.encode().expect("encode");
        let len = frame_len([frame[0], frame[1]]).expect("length");
        assert_eq!(len, frame.len() - 2);
        Message::decode(&frame[2..]).expect("decode")
    }

    fn hello() -> Hello {
        Hello {
            version: VERSION,
            api: Api::Vulkan,
            pid: 4242,
            steam_app_id: Some(730),
            exe: "cs2".into(),
        }
    }

    #[test]
    fn every_message_round_trips() {
        for message in [
            Message::Hello(hello()),
            Message::Hello(Hello {
                api: Api::OpenGl,
                steam_app_id: None,
                ..hello()
            }),
            Message::Content(Vec::new()),
            Message::Content(vec![1, 2, 3]),
            Message::Content(vec![7; MAX_CONTENT]),
            Message::Heartbeat,
        ] {
            assert_eq!(round_trip(&message), message);
        }
    }

    #[test]
    fn oversized_content_is_refused() {
        assert_eq!(
            Message::Content(vec![0; MAX_CONTENT + 1]).encode(),
            Err(DecodeError::TooLarge)
        );
    }

    #[test]
    fn long_strings_are_cut_at_a_character_boundary() {
        let mut out = Vec::new();
        put_str(&mut out, &"ä".repeat(200));
        assert_eq!(out[0], 254);
        let mut r = Reader::new(&out);
        assert_eq!(r.str().expect("str"), "ä".repeat(127));
        r.finish().expect("nothing left");
    }

    #[test]
    fn malformed_payloads_are_rejected() {
        let frame = Message::Hello(hello()).encode().expect("encode");
        let payload = &frame[2..];
        assert_eq!(Message::decode(&[]), Err(DecodeError::Length));
        assert_eq!(Message::decode(&[99]), Err(DecodeError::Invalid));
        assert_eq!(
            Message::decode(&payload[..payload.len() - 1]),
            Err(DecodeError::Length)
        );
        let mut extra = payload.to_vec();
        extra.push(0);
        assert_eq!(Message::decode(&extra), Err(DecodeError::Length));
        let mut magic = payload.to_vec();
        magic[1] = b'X';
        assert_eq!(Message::decode(&magic), Err(DecodeError::Invalid));
        assert_eq!(
            Message::decode(&[TYPE_HEARTBEAT, 0]),
            Err(DecodeError::Length)
        );
        assert_eq!(frame_len([0, 0]), Err(DecodeError::Length));
    }

    #[test]
    fn frames_are_read_from_a_stream() {
        let mut bytes = Message::Content(b"abc".to_vec()).encode().expect("encode");
        bytes.extend(Message::Heartbeat.encode().expect("encode"));
        let mut stream = bytes.as_slice();
        assert_eq!(
            read_message(&mut stream).expect("first"),
            Message::Content(b"abc".to_vec())
        );
        assert_eq!(
            read_message(&mut stream).expect("second"),
            Message::Heartbeat
        );
        assert!(read_message(&mut stream).is_err());
    }
}
