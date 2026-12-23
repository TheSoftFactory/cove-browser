//! Opt-in, offline transfer of a closed WebKit workspace. Profile::open
//! normalizes the session and replaces previous.json, so never call it here.
use cove_lab::{model::Session, profile};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::Path,
};
use tempfile::NamedTempFile;

const LIMIT: usize = 64 * 1024 * 1024;
const USAGE: &str = "Use --migrate-webkit (--dry-run|--apply) SOURCE_PROFILE LAB_ROOT or --migrate-webkit --restore BACKUP_DIR NEW_PROFILE";

fn directory(path: &Path, private: bool) -> io::Result<()> {
    let info = path.symlink_metadata()?;
    let mask = if private { 0o077 } else { 0o022 };
    if !path.is_absolute()
        || !info.is_dir()
        || info.mode() & mask != 0
        || path.canonicalize()? != path
    {
        return Err(io::Error::other(
            "Use real absolute directories, private profiles and a destination only you can write",
        ));
    }
    Ok(())
}

fn require_new(path: &Path) -> io::Result<()> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Destination exists. Choose a fresh location.",
        )),
    }
}

fn create_directory(path: &Path) -> io::Result<()> {
    fs::DirBuilder::new().mode(0o700).create(path)
}

fn lock(dir: &Path, new: bool) -> io::Result<File> {
    let path = dir.join("busy");
    if !new {
        let info = path.symlink_metadata()?;
        if !info.is_file() || info.nlink() != 1 {
            return Err(io::Error::other("Expected a regular workspace lock"));
        }
    }
    let file = File::options()
        .read(true)
        .write(new)
        .create_new(new)
        .mode(0o600)
        .open(path)?;
    fs2::FileExt::try_lock_exclusive(&file)
        .map_err(|_| io::Error::other("Quit Cove before transferring a workspace"))?;
    Ok(file)
}

// Publish only a complete file. Even if another process won a race after
// preflight, never replace any file it created.
fn write_new(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut file = NamedTempFile::new_in(path.parent().ok_or_else(|| io::Error::other(USAGE))?)?;
    file.write_all(contents)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path)?;
    if profile::read_limited(path, contents.len())? != contents {
        return Err(io::Error::other("Workspace copy failed verification"));
    }
    Ok(())
}

fn install(dir: &Path, bytes: &[u8]) -> io::Result<()> {
    create_directory(dir)?;
    let _lock = lock(dir, true)?;
    write_new(&dir.join("session.json"), bytes)
}

fn read(dir: &Path) -> io::Result<(Session, Vec<u8>)> {
    let path = dir.join("session.json");
    if path.symlink_metadata()?.nlink() != 1 {
        return Err(io::Error::other("Expected a single workspace file"));
    }
    let bytes = profile::read_limited(&path, LIMIT)?;
    let invalid = || io::Error::other("Expected an intact session saved by Cove 0.4.2");
    let mut session: Session = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if !session.validate() {
        return Err(invalid());
    }
    // Only back up the exact format written by 0.4.2. Reject unknown fields,
    // stale callback data and noncanonical links instead of making extra copies.
    session.normalize_links();
    if serde_json::to_vec(&session.durable())? != bytes {
        return Err(invalid());
    }
    Ok((session, bytes))
}

fn checksum(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn restore(backup: &Path, dest: &Path) -> io::Result<()> {
    directory(backup, true)?;
    directory(dest.parent().ok_or_else(|| io::Error::other(USAGE))?, false)?;
    if dest.starts_with(backup) {
        return Err(io::Error::other("Choose a location outside the backup"));
    }
    require_new(dest)?;
    let (_, bytes) = read(backup)?;
    if profile::read_limited(&backup.join("session.sha256"), 64)? != checksum(&bytes).as_bytes() {
        return Err(io::Error::other("The workspace backup has changed"));
    }
    install(dest, &bytes)?;
    println!("{}", json!({"restored":true}));
    Ok(())
}

pub fn run(args: &[String]) -> io::Result<()> {
    let [mode, from, to] = args else {
        return Err(io::Error::other(USAGE));
    };
    let (source, root) = (Path::new(from), Path::new(to));
    match mode.as_str() {
        "--restore" => return restore(source, root),
        "--dry-run" | "--apply" => {}
        _ => return Err(io::Error::other(USAGE)),
    }
    directory(source, true)?;
    directory(root, false)?;
    if root.starts_with(source) {
        return Err(io::Error::other("Choose a root outside the WebKit profile"));
    }
    let backup = root.join("CoveWebKitBackup");
    let browser = root.join("CoveChromiumLab3");
    require_new(&backup)?;
    require_new(&browser)?;

    let _lock = lock(source, false)?;
    let (mut session, bytes) = read(source)?;
    let report = json!({
        "mode":mode,
        "profiles":session.profiles.len(),
        "spaces":session.spaces.len(),
        "folders":session.spaces.iter().map(|s| s.folders.len()).sum::<usize>(),
        "pins":session.tabs.iter().filter(|t| t.pin.is_some()).count(),
        "saved_links":session.tabs.len(),
        "archived_links":session.archive.len(),
        "boards":session.boards.len(),
        "boosts_to_disable":session.boosts.iter().filter(|b| b.enabled).count(),
        "rules_to_disable":session.rules.iter().filter(|r| r.enabled).count(),
        "pause_auto_archive":session.hours != 0,
    });
    // Keep site styles and routing inactive until reviewed. Opening the copy
    // must not immediately archive links just because they predate migration.
    for boost in &mut session.boosts {
        boost.enabled = false;
    }
    for rule in &mut session.rules {
        rule.enabled = false;
    }
    session.hours = 0;
    let migrated = serde_json::to_vec(&session)?;
    if migrated.len() > LIMIT || !session.validate() {
        return Err(io::Error::other("Cannot transfer this workspace"));
    }
    if mode == "--apply" {
        create_directory(&backup)?;
        write_new(&backup.join("session.json"), &bytes)?;
        write_new(&backup.join("session.sha256"), checksum(&bytes).as_bytes())?;
        create_directory(&browser)?;
        install(&browser.join("CoveDesk"), &migrated)?;
    }
    println!("{report}");
    Ok(())
}
