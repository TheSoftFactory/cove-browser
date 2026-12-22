use serde_json::Value;
use std::io::{self, Read, Write};

const LIMIT: usize = 1024 * 1024;

pub fn read(input: &mut impl Read) -> io::Result<Value> {
    let mut header = [0; 4];
    input.read_exact(&mut header)?;
    let len = u32::from_ne_bytes(header) as usize;
    if !(1..=LIMIT).contains(&len) {
        return Err(io::Error::other("Invalid native frame length"));
    }
    let mut body = vec![0; len];
    input.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body)?)
}
pub fn send(out: &mut impl Write, value: &Value) -> io::Result<()> {
    let b = serde_json::to_vec(value)?;
    if b.len() > LIMIT {
        return Err(io::Error::other("Message too long"));
    }
    out.write_all(&(b.len() as u32).to_ne_bytes())?;
    out.write_all(&b)?;
    out.flush()
}

/// A large workspace can exceed Chromium's one MiB host-to-browser frame.
/// Preserve UTF-8 boundaries by splitting the serialized bytes, not the text.
#[allow(dead_code)]
pub fn workspace(out: &mut impl Write, value: &Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() <= LIMIT {
        out.write_all(&(bytes.len() as u32).to_ne_bytes())?;
        out.write_all(&bytes)?;
        return out.flush();
    }
    if bytes.len() > 65 * LIMIT {
        return Err(io::Error::other("Workspace exceeds transfer limit"));
    }
    let mut parts = bytes.chunks(480 * 1024).peekable();
    while let Some(part) = parts.next() {
        send(
            out,
            &serde_json::json!({"event":"part","value":hex::encode(part),"last":parts.peek().is_none()}),
        )?;
    }
    Ok(())
}

#[allow(dead_code)]
pub fn read_workspace(input: &mut impl Read) -> io::Result<Value> {
    let mut part = read(input)?;
    if part["event"] != "part" {
        return Ok(part);
    }
    let mut buf = Vec::new();
    loop {
        if part["event"] != "part" {
            return Err(io::Error::other("Expected continuation"));
        }
        let b =
            hex::decode(part["value"].as_str().unwrap_or_default()).map_err(io::Error::other)?;
        if b.is_empty() || buf.len() + b.len() > 65 * LIMIT {
            return Err(io::Error::other("Invalid workspace size"));
        }
        buf.extend_from_slice(&b);
        if part["last"] == true {
            break;
        }
        part = read(input)?;
    }
    Ok(serde_json::from_slice(&buf)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_frames() {
        for n in [0, 8, LIMIT + 1, u32::MAX as usize] {
            assert!(read(&mut (n as u32).to_ne_bytes().as_slice()).is_err());
        }
        assert!(read(&mut b"\x02\0\0\0xx".as_slice()).is_err());
    }
    #[test]
    fn large_workspace_round_trip() {
        let mut buf = Vec::new();
        let page = serde_json::json!({"event":"update","value":"café".repeat(250000)});
        workspace(&mut buf, &page).unwrap();
        let mut src = buf.as_slice();
        let mut joined = Vec::new();
        loop {
            let m = read(&mut src).unwrap();
            assert_eq!(m["event"], "part");
            joined.extend(hex::decode(m["value"].as_str().unwrap()).unwrap());
            if m["last"] == true {
                break;
            }
        }
        assert!(src.is_empty());
        assert_eq!(serde_json::from_slice::<Value>(&joined).unwrap(), page);
    }
    #[test]
    fn preserves_boundaries() {
        let mut buf = Vec::new();
        let v = serde_json::json!({"title":"海","id":4});
        for _ in 0..2 {
            send(&mut buf, &v).unwrap();
        }
        let mut src = buf.as_slice();
        for _ in 0..2 {
            assert_eq!(read(&mut src).unwrap(), v);
        }
        assert!(src.is_empty());
    }
}
