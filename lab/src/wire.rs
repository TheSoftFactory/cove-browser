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
