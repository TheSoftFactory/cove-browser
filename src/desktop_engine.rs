//! Only launch the portable Chromium build pinned by this launcher. The adjacent
//! offline archive and the network response go through the same verification.
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File, Metadata},
    io::{self, BufReader, Read, Seek, Write},
    path::{Path, PathBuf},
    time::Duration,
};

struct Release {
    repository: &'static str,
    tag: &'static str,
    asset: &'static str,
    bytes: u64,
    sha256: &'static str,
    tree: &'static str,
    binary: &'static str,
    folders: &'static [&'static str],
}

#[cfg(windows)]
const ENGINE: Release = Release {
    repository: "ungoogled-chromium-windows",
    tag: "159.0.8154.112-1.1",
    asset: "ungoogled-chromium_159.0.8154.112-1.1_windows_x64.zip",
    bytes: 207_526_857,
    sha256: "0605aabc71e05a580023bc660d07ba2bbc704c2605f641d955e35d01d27d311f",
    tree: "407ea81fe75121cc67e7e2c1b23c994cb617169099b067ba5a85268e73e268d2",
    binary: "chrome.exe",
    folders: &["locales", "IwaKeyDistribution"],
};

#[cfg(target_os = "linux")]
const ENGINE: Release = Release {
    repository: "ungoogled-chromium-portablelinux",
    tag: "159.0.8154.112-1",
    asset: "ungoogled-chromium-159.0.8154.112-1-x86_64_linux.tar.xz",
    bytes: 167_768_944,
    sha256: "d80a20197637712e6d93d28803e7dc24fff72e567571284d6c6c5a5f3bceff1c",
    tree: "a6179b86be3ea126da0483594d375d07cf37c1a1d69571fecdb0ae5545504481",
    binary: "chrome",
    folders: &["locales"],
};

const MAX_FILES: usize = 1024;
const MAX_EXPANDED: u64 = 1024 * 1024 * 1024;

fn metadata(path: &Path) -> io::Result<Metadata> {
    let info = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Also reject junctions and other reparse points.
        if info.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other("Linked engine path"));
        }
    }
    if info.is_symlink() {
        return Err(io::Error::other("Linked engine path"));
    }
    Ok(info)
}

fn source(adjacent: &Path) -> Result<Box<dyn Read>> {
    match metadata(adjacent) {
        Ok(info) => {
            ensure!(
                info.is_file() && info.len() == ENGINE.bytes,
                "Invalid offline Chromium archive"
            );
            return Ok(Box::new(File::open(adjacent)?));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let url = format!(
        "https://github.com/ungoogled-software/{}/releases/download/{}/{}",
        ENGINE.repository, ENGINE.tag, ENGINE.asset
    );
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(5)
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .timeout_global(Some(Duration::from_secs(900)))
        .build();
    let response = ureq::Agent::new_with_config(config)
        .get(&url)
        .call()
        .context("Could not download Chromium from GitHub Releases")?;
    ensure!(
        response.status().as_u16() == 200,
        "Unexpected Chromium download response"
    );
    Ok(Box::new(response.into_body().into_reader()))
}

fn copy_verified(
    mut input: impl Read,
    mut output: impl Write,
    bytes: u64,
    digest: &str,
    progress: impl Fn(u64, u64),
) -> Result<()> {
    let mut buffer = [0; 65536];
    let mut hash = Sha256::new();
    let mut done = 0;
    let mut reported = 0;
    while done < bytes {
        let n = input.read(&mut buffer)?;
        ensure!(
            n > 0 && n as u64 <= bytes - done,
            "Wrong Chromium archive length"
        );
        output.write_all(&buffer[..n])?;
        hash.update(&buffer[..n]);
        done += n as u64;
        if done < bytes && done - reported >= 1024 * 1024 {
            progress(done, bytes);
            reported = done;
        }
    }
    ensure!(
        input.read(&mut buffer[..1])? == 0 && hex::encode(hash.finalize()) == digest,
        "Chromium archive failed verification"
    );
    progress(bytes, bytes);
    Ok(())
}

fn root() -> &'static str {
    ENGINE
        .asset
        .trim_end_matches(".zip")
        .trim_end_matches(".tar.xz")
}

// Both pinned archives have a single root, with files at most one folder
// below it. Only these literal folders are created, never an archive path.
fn relative(member: &str) -> Result<&str> {
    let name = member
        .strip_prefix(root())
        .and_then(|s| s.strip_prefix('/'))
        .context("Unexpected Chromium archive root")?;
    let leaf = match name.split_once('/') {
        Some((folder, file)) => {
            ensure!(ENGINE.folders.contains(&folder), "Invalid Chromium folder");
            file
        }
        None => name,
    };
    let stem = leaf
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    ensure!(
        (leaf == "First Run"
            || (!stem.is_empty()
                && !leaf.ends_with('.')
                && leaf
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))))
            && !matches!(stem.as_str(), "CON" | "AUX" | "PRN" | "NUL")
            && !(stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.as_bytes()[3].is_ascii_digit()),
        "Invalid Chromium file name"
    );
    Ok(name)
}

fn write_member(
    stage: &Path,
    member: &str,
    size: u64,
    input: impl Read,
    left: &mut u64,
) -> Result<()> {
    let name = relative(member)?;
    *left = left
        .checked_sub(size)
        .context("Oversized Chromium archive")?;
    let mut output = File::create_new(stage.join(name))?;
    ensure!(
        io::copy(&mut input.take(size + 1), &mut output)? == size,
        "Invalid Chromium file size"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if matches!(name, "chrome" | "chrome_crashpad_handler") {
            0o700
        } else {
            0o600
        };
        output.set_permissions(fs::Permissions::from_mode(mode))?;
    }
    Ok(())
}

#[cfg(windows)]
fn unpack(archive: File, stage: &Path) -> Result<()> {
    let mut zip = zip::ZipArchive::new(BufReader::new(archive))?;
    ensure!(
        zip.len() <= MAX_FILES && !zip.has_duplicate_names(),
        "Invalid Chromium ZIP index"
    );
    let mut left = MAX_EXPANDED;
    for i in 0..zip.len() {
        let entry = zip.by_index(i)?;
        ensure!(
            entry.is_file() && entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o100000),
            "Unexpected Chromium ZIP entry"
        );
        let member = std::str::from_utf8(entry.name_raw())?.to_owned();
        write_member(stage, &member, entry.size(), entry, &mut left)?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn unpack(archive: File, stage: &Path) -> Result<()> {
    let xz = lzma_rust2::XzReader::new_mem_limit(BufReader::new(archive), false, 128 * 1024);
    let mut tar = tar::Archive::new(xz);
    let mut left = MAX_EXPANDED;
    for (index, entry) in tar.entries()?.enumerate() {
        ensure!(index < MAX_FILES, "Too many Chromium archive members");
        let entry = entry?;
        let member = String::from_utf8(entry.path_bytes().into_owned())?;
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            let folder = member.trim_end_matches('/');
            ensure!(
                folder == root() || folder == format!("{}/locales", root()),
                "Unexpected Chromium folder"
            );
            continue;
        }
        ensure!(kind.is_file(), "Unexpected Chromium tar entry");
        write_member(stage, &member, entry.size(), entry, &mut left)?;
    }
    Ok(())
}

// Pin every file, including DLLs, helper processes and resources. Each record
// is the slash-separated relative name, NUL and raw SHA-256, sorted by name.
// No writable manifest in the cache can authorize a replacement binary.
fn tree_digest(dir: &Path) -> Result<String> {
    let mut records = BTreeMap::new();
    let mut left = MAX_EXPANDED;
    let mut buffer = [0; 65536];
    for folder in std::iter::once("").chain(ENGINE.folders.iter().copied()) {
        let path = if folder.is_empty() {
            dir.to_owned()
        } else {
            dir.join(folder)
        };
        ensure!(metadata(&path)?.is_dir(), "Missing Chromium directory");
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let name = entry
                .file_name()
                .into_string()
                .map_err(|_| anyhow::anyhow!("Invalid Chromium file name"))?;
            let info = metadata(&entry.path())?;
            if folder.is_empty() && info.is_dir() && ENGINE.folders.contains(&name.as_str()) {
                continue;
            }
            ensure!(
                info.is_file() && records.len() < MAX_FILES,
                "Unexpected Chromium entry"
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ensure!(
                    info.nlink() == 1 && info.mode() & 0o7022 == 0,
                    "Invalid Chromium permissions"
                );
                if folder.is_empty()
                    && matches!(name.as_str(), "chrome" | "chrome_crashpad_handler")
                {
                    ensure!(info.mode() & 0o100 != 0, "Chromium cannot execute");
                }
            }
            left = left
                .checked_sub(info.len())
                .context("Oversized Chromium installation")?;
            let mut file = File::open(entry.path())?.take(info.len() + 1);
            let mut hash = Sha256::new();
            loop {
                let n = file.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                hash.update(&buffer[..n]);
            }
            ensure!(
                file.limit() == 1,
                "Chromium file changed during verification"
            );
            let key = if folder.is_empty() {
                name
            } else {
                format!("{folder}/{name}")
            };
            records.insert(key, hash.finalize());
        }
    }
    let mut digest = Sha256::new();
    for (key, hash) in records {
        digest.update(key);
        digest.update([0]);
        digest.update(hash);
    }
    Ok(hex::encode(digest.finalize()))
}

fn verify(dir: &Path) -> Result<()> {
    ensure!(
        tree_digest(dir)? == ENGINE.tree,
        "Chromium installation failed verification"
    );
    Ok(())
}

fn install(data: &Path, adjacent: &Path, progress: impl Fn(u64, u64)) -> Result<PathBuf> {
    let info = metadata(data)?;
    ensure!(
        data.is_absolute() && info.is_dir(),
        "Missing private Cove directory"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            info.mode() & 0o077 == 0,
            "Cove requires a private directory"
        );
    }
    let destination = data.join(format!("Engine-{}", ENGINE.tag));
    let binary = destination.join(ENGINE.binary);
    match metadata(&destination) {
        Ok(_) => {
            verify(&destination).with_context(|| {
                format!(
                    "Close Cove and remove {} to reinstall Chromium",
                    destination.display()
                )
            })?;
            return Ok(binary);
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    progress(0, ENGINE.bytes);
    // Keep the same file handle from the verified copy through extraction.
    let mut archive = tempfile::tempfile_in(data)?;
    copy_verified(
        source(adjacent)?,
        &mut archive,
        ENGINE.bytes,
        ENGINE.sha256,
        progress,
    )?;
    archive.rewind()?;
    let stage = tempfile::Builder::new()
        .prefix(".engine-")
        .tempdir_in(data)?;
    for folder in ENGINE.folders {
        fs::create_dir(stage.path().join(folder))?;
    }
    unpack(archive, stage.path())?;
    verify(stage.path())?;
    // A concurrent first launch may have published the same version already.
    // Accept that directory only if it also passes the full check.
    match fs::rename(stage.path(), &destination) {
        Ok(()) => {
            let _ = stage.keep();
        }
        Err(e) if metadata(&destination).is_ok() => verify(&destination).context(e)?,
        Err(e) => return Err(e.into()),
    }
    Ok(binary)
}

pub fn ensure(data: &Path, progress: impl Fn(u64, u64)) -> Result<PathBuf> {
    ensure!(
        cfg!(target_arch = "x86_64"),
        "This Chromium package requires x86-64"
    );
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        // Some Linux distributions allow user namespaces only for specific
        // installed programs. Never grant this to a per-user writable path.
        let system = PathBuf::from(format!("/opt/cove-chromium-{}", ENGINE.tag));
        if system.try_exists()? {
            for path in [system.clone(), system.join(ENGINE.binary)] {
                let info = metadata(&path)?;
                ensure!(
                    info.uid() == 0 && info.mode() & 0o022 == 0,
                    "Invalid system Chromium permissions"
                );
            }
            verify(&system).context("Reinstall the system Cove engine")?;
            return Ok(system.join(ENGINE.binary));
        }
    }
    let adjacent = std::env::current_exe()?.with_file_name(ENGINE.asset);
    install(data, &adjacent, progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_archive_length_and_digest_are_both_required() -> Result<()> {
        let expected = hex::encode(Sha256::digest(b"abc"));
        for bad in [b"ab".as_slice(), b"abd", b"abcd"] {
            assert!(copy_verified(bad, io::sink(), 3, &expected, |_, _| panic!()).is_err());
        }
        let mut output = Vec::new();
        copy_verified(&b"abc"[..], &mut output, 3, &expected, |n, total| {
            assert_eq!((n, total), (3, 3));
        })?;
        assert_eq!(output, b"abc");
        Ok(())
    }

    #[test]
    fn rejects_escapes_devices_and_nested_paths() {
        assert!(relative("other/chrome").is_err());
        for bad in [
            "",
            "..",
            "../chrome",
            "/root",
            "locales/..",
            "locales/sub/file",
            "locales//test",
            "C:/a",
            r"..\a",
            "file:stream",
            "a.",
            "b ",
            "con",
            "COM1.log",
            "lpt9",
        ] {
            assert!(relative(&format!("{}/{bad}", root())).is_err(), "{bad}");
        }
        for good in ["chrome", "chrome.exe", "First Run", "locales/en-US.pak"] {
            assert_eq!(relative(&format!("{}/{good}", root())).unwrap(), good);
        }
    }

    #[test]
    fn extraction_does_not_overwrite_or_exceed_its_limit() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let name = format!("{}/test.dat", root());
        let mut left = 6;
        assert!(write_member(dir.path(), &name, 7, &b"1234567"[..], &mut left).is_err());
        write_member(dir.path(), &name, 3, &b"abc"[..], &mut left)?;
        assert!(write_member(dir.path(), &name, 3, &b"xyz"[..], &mut left).is_err());
        assert_eq!(fs::read(dir.path().join("test.dat"))?, b"abc");
        Ok(())
    }

    #[test]
    fn invalid_offline_input_and_incomplete_cache_fail_closed() -> Result<()> {
        let data = tempfile::tempdir()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(data.path(), fs::Permissions::from_mode(0o700))?;
        }
        let offline = data.path().join(ENGINE.asset);
        let dir = data.path().join(format!("Engine-{}", ENGINE.tag));
        fs::write(&offline, b"partial")?;
        assert!(install(data.path(), &offline, |_, _| {}).is_err());
        assert!(!dir.exists());
        fs::create_dir(&dir)?;
        fs::write(dir.join(ENGINE.binary), b"replacement")?;
        assert!(install(data.path(), &offline, |_, _| panic!()).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn linked_archive_and_cache_files_are_refused() -> Result<()> {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir()?;
        let other = tempfile::tempdir()?;
        let target = other.path().join("target");
        fs::write(&target, b"file")?;
        let linked = dir.path().join("linked");
        symlink(target, &linked)?;
        assert!(source(&linked).is_err());
        assert!(tree_digest(dir.path()).is_err());
        symlink(dir.path(), other.path().join("folder"))?;
        assert!(metadata(&other.path().join("folder")).is_err());
        Ok(())
    }
}
