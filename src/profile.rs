use crate::model::*;
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

// Leave existing Chromium profiles in place so their saved logins, workspace
// and permissions remain attached to the same data directory.
const PREVIEW: &str = if cfg!(target_os = "macos") {
    "CoveChromiumLab3"
} else {
    "CoveLabDesktop"
};

pub fn browser_root(base: &Path) -> io::Result<PathBuf> {
    for name in ["CoveChromium", PREVIEW] {
        let path = base.join(name);
        match path.symlink_metadata() {
            Ok(info) if info.is_dir() => return Ok(path),
            Ok(_) => return Err(io::Error::other("Cove needs a real profile directory")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(base.join("CoveChromium"))
}

#[test]
fn browser_directory_preserves_existing_profiles() {
    let root = tempfile::tempdir().unwrap();
    let choose = || browser_root(root.path());
    let new = root.path().join("CoveChromium");
    let previous = root.path().join(PREVIEW);
    assert_eq!(choose().unwrap(), new);
    fs::create_dir(&previous).unwrap();
    assert_eq!(choose().unwrap(), previous);
    fs::write(&new, "invalid").unwrap();
    assert!(choose().is_err());
    fs::remove_file(&new).unwrap();
    fs::create_dir(&new).unwrap();
    assert_eq!(choose().unwrap(), new);
    assert!(previous.is_dir());
}

pub struct Profile {
    pub dir: PathBuf,
    _lock: File,
    last: Vec<u8>,
}
impl Profile {
    pub fn open(dir: PathBuf) -> io::Result<(Self, Session)> {
        private_dir(&dir)?;
        if dir
            .join("busy")
            .symlink_metadata()
            .is_ok_and(|m| !m.is_file())
        {
            return Err(io::Error::other("Invalid profile lock"));
        }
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
        let (state, last) = match read_limited(&path, SESSION_LIMIT) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (Session::default(), vec![]),
            Err(e) => return Err(e),
            Ok(bytes) => {
                let invalid = || {
                    io::Error::other(format!(
                        "Cannot read {}. It has been left intact. Check previous.json in the same folder.",
                        path.display()
                    ))
                };
                let mut s: Session = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
                s.rules.retain(|r| !crate::security::transient(&r.pattern));
                if !s.validate() {
                    return Err(invalid());
                }
                s.normalize_links();
                let s = s.durable().into_owned();
                let clean = serde_json::to_vec(&s)?;
                atomic(&dir.join("previous.json"), &clean)?;
                if clean != bytes {
                    atomic(&path, &clean)?;
                }
                (s, clean)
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
        let bytes = serde_json::to_vec(&s.durable())?;
        if bytes.len() > SESSION_LIMIT {
            return Err(io::Error::other(
                "Session too large. Export links and close unused tabs.",
            ));
        }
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
const SESSION_LIMIT: usize = 64 * 1024 * 1024;

pub fn private_dir(dir: &Path) -> io::Result<()> {
    if !dir.is_absolute() {
        return Err(io::Error::other(
            "Choose an absolute, dedicated Cove directory",
        ));
    }
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;
    let info = dir.symlink_metadata()?;
    if !info.is_dir() {
        return Err(io::Error::other("Cove needs a real directory"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if info.permissions().mode() & 0o077 != 0 {
            // Migrate legacy data directories without chmod on arbitrary user paths.
            if (dir.join("session.json").is_file() && dir.join("busy").is_file())
                || (dir.file_name().is_some_and(|n| n == "incoming")
                    && dir.parent().is_some_and(|p| p.join("busy").is_file()))
            {
                fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
            } else {
                return Err(io::Error::other(
                    "Choose a dedicated profile directory accessible only to your user.",
                ));
            }
        }
    }
    Ok(())
}
// Existing engine folders can predate private modes. They remain inside
// the private profile. Check each component before passing a path to the OS.
pub fn engine_dir(parent: &Path, name: &str) -> io::Result<PathBuf> {
    if Path::new(name).file_name() != Some(std::ffi::OsStr::new(name)) {
        return Err(io::Error::other("Invalid browser data folder name"));
    }
    let dir = parent.join(name);
    let mut builder = fs::DirBuilder::new();
    builder.recursive(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    if let Err(e) = builder.create(&dir)
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e);
    }
    if !dir.symlink_metadata()?.is_dir() {
        return Err(io::Error::other("Browser data requires an ordinary folder"));
    }
    Ok(dir)
}
pub fn read_limited(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    use std::io::Read;
    let info = path.symlink_metadata()?;
    if !info.is_file() || info.len() > limit as u64 {
        return Err(io::Error::other(
            "Expected an ordinary file within the size limit",
        ));
    }
    let mut data = Vec::with_capacity(info.len() as usize);
    File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut data)?;
    if data.len() > limit {
        return Err(io::Error::other("File exceeds the size limit"));
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lock_and_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("data");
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

    #[cfg(unix)]
    #[test]
    fn private_files_and_directory() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("profile");
        let (mut profile, s) = Profile::open(p.clone()).unwrap();
        profile.save(&s).unwrap();
        for path in [&p, &p.join("session.json")] {
            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o077, 0);
        }
        assert!(read_limited(&p.join("session.json"), 10).is_err());
        let other = dir.path().join("other");
        symlink(&p, &other).unwrap();
        assert!(private_dir(&other).is_err());
        let sites = engine_dir(&p, "sites").unwrap();
        assert_eq!(sites.metadata().unwrap().permissions().mode() & 0o077, 0);
        assert!(engine_dir(&sites, "../other").is_err());
        symlink(&p, sites.join("linked")).unwrap();
        assert!(engine_dir(&sites, "linked").is_err());
        assert_eq!(engine_dir(&p, "sites").unwrap(), sites);
    }
    #[test]
    fn sanitize_old_session_before_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("upgrade");
        let (p, mut s) = Profile::open(dir.clone()).unwrap();
        drop(p);
        s.insert(1, "", "https://example.org/?token=DEMO_ONCE", 0, false);
        fs::write(dir.join("session.json"), serde_json::to_vec(&s).unwrap()).unwrap();
        let (_p, s) = Profile::open(dir.clone()).unwrap();
        assert_eq!(s.tabs.last().unwrap().url, "https://example.org/");
        for name in ["session.json", "previous.json"] {
            assert!(
                !fs::read_to_string(dir.join(name))
                    .unwrap()
                    .contains("DEMO_ONCE")
            );
        }
    }
}
