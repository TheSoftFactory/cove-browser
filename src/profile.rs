use crate::model::*;
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub struct Profile {
    pub dir: PathBuf,
    _lock: File,
    last: Vec<u8>,
}
impl Profile {
    pub fn open(dir: PathBuf) -> io::Result<(Self, Session)> {
        fs::create_dir_all(&dir)?;
        let lock = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("busy"))?;
        fs2::FileExt::try_lock_exclusive(&lock).map_err(|_| {
            io::Error::new(
                io::ErrorKind::WouldBlock,
                "This Cove profile is already open.",
            )
        })?;
        let path = dir.join("session.json");
        let (state, last) = match fs::read(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Session::default(), vec![]),
            Err(e) => return Err(e),
            Ok(bytes) => {
                let s=serde_json::from_slice::<Session>(&bytes).ok().filter(Session::validate)
                    .ok_or_else(||io::Error::other(format!("Cannot read {}. It has been left intact. Check previous.json in the same folder.",path.display())))?;
                atomic(&dir.join("previous.json"), &bytes)?;
                (s, bytes)
            }
        };
        Ok((
            Self {
                dir,
                _lock: lock,
                last,
            },
            state,
        ))
    }
    pub fn save(&mut self, s: &Session) -> io::Result<()> {
        let bytes = serde_json::to_vec(s)?;
        if bytes != self.last {
            atomic(&self.dir.join("session.json"), &bytes)?;
            self.last = bytes;
        }
        Ok(())
    }
}
pub fn atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f = NamedTempFile::new_in(path.parent().unwrap())?;
    f.write_all(bytes)?;
    f.as_file().sync_all()?;
    f.persist(path)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_and_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_owned();
        let (mut p, mut s) = Profile::open(path.clone()).unwrap();
        assert!(Profile::open(path.clone()).is_err());
        s.current = 2;
        p.save(&s).unwrap();
        drop(p);
        let (p, s) = Profile::open(path.clone()).unwrap();
        assert_eq!(s.current, 2);
        assert!(path.join("previous.json").is_file());
        drop(p);
        fs::write(path.join("session.json"), "oops").unwrap();
        assert!(Profile::open(path.clone()).is_err());
        assert_eq!(
            fs::read_to_string(path.join("session.json")).unwrap(),
            "oops"
        );
    }
}
