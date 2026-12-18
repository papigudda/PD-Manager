use std::io::{self, Read, Write};

use serde::{de::DeserializeOwned, Serialize};

const MAX_NATIVE_MSG_BYTES: usize = 1024 * 1024;

/// Reads a single Chrome/Edge Native Messaging frame (`u32 LE length` + JSON UTF-8).
pub fn read_native_frame<R: Read, T: DeserializeOwned>(reader: &mut R) -> io::Result<Option<T>> {
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }

    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > MAX_NATIVE_MSG_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid native messaging frame length: {len}"),
        ));
    }

    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload)?;
    let parsed = serde_json::from_slice(&payload)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(parsed))
}

/// Writes a single Chrome/Edge Native Messaging frame (`u32 LE length` + JSON UTF-8).
pub fn write_native_frame<W: Write, T: Serialize>(writer: &mut W, msg: &T) -> io::Result<()> {
    let payload =
        serde_json::to_vec(msg).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    if payload.len() > MAX_NATIVE_MSG_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "native messaging response exceeds 1 MiB limit",
        ));
    }
    let len_bytes = (payload.len() as u32).to_le_bytes();
    writer.write_all(&len_bytes)?;
    writer.write_all(&payload)?;
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{BridgeCommand, BridgeReply};
    use std::io::Cursor;

    #[test]
    fn roundtrips_native_messaging_4_byte_le_frames() {
        let cmd = BridgeCommand::Ping;
        let mut wire = Vec::new();
        write_native_frame(&mut wire, &cmd).unwrap();

        let declared_len = u32::from_le_bytes([wire[0], wire[1], wire[2], wire[3]]) as usize;
        assert_eq!(declared_len, wire.len() - 4);

        let mut cursor = Cursor::new(wire);
        let decoded: BridgeCommand = read_native_frame(&mut cursor).unwrap().unwrap();
        assert!(matches!(decoded, BridgeCommand::Ping));
        assert!(read_native_frame::<_, BridgeCommand>(&mut cursor).unwrap().is_none());

        let reply = BridgeReply::Pong {
            app: "pd-manager".into(),
            version: "0.1.0".into(),
        };
        let mut out = Vec::new();
        write_native_frame(&mut out, &reply).unwrap();
        let mut rcur = Cursor::new(out);
        let decoded_reply: BridgeReply = read_native_frame(&mut rcur).unwrap().unwrap();
        assert!(matches!(decoded_reply, BridgeReply::Pong { .. }));
    }
}
