//! The macOS Chromium preview has its own signing key, target and release tags.
//! Only signed, unexpired, strictly newer packages reach the bundle installer.
use crate::{model::now, profile};
use anyhow::{Context, Result, bail, ensure};
use directories::BaseDirs;
use ed25519_dalek::{Signature, VerifyingKey};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    os::unix::{fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread::{self, JoinHandle},
    time::Duration,
};
use tempfile::{NamedTempFile, TempDir};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "TheSoftFactory/cove-browser";
const TARGET: &str = "chromium-mac-arm64";
const SIGNATURE: &str = "cove-chromium-mac-arm64.json";
const ZIP: &str = "Cove-Lab-Mac-arm64.zip";
const APP: &str = "Cove Lab.app";
const MARKER: &str = "Contents/Resources/chromium-updates";
const MAX: u64 = 512 * 1024 * 1024;
const META: usize = 8192;
const DAY: u64 = 86400;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    payload: String,
    signature: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    project: String,
    format: u8,
    version: String,
    target: String,
    asset: String,
    bytes: u64,
    sha256: String,
    issued: u64,
}
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
}

fn version(text: &str) -> Result<Version> {
    let v = Version::parse(text)?;
    ensure!(
        v.pre.is_empty() && v.build.is_empty() && v.to_string() == text,
        "Expected numeric version"
    );
    Ok(v)
}
fn publisher() -> Result<VerifyingKey> {
    let mut key = [0u8; 32];
    hex::decode_to_slice(include_str!("../mac/update.pub").trim(), &mut key)?;
    VerifyingKey::from_bytes(&key).map_err(|_| anyhow::anyhow!("Invalid publisher key"))
}
fn verify(signed: &[u8], key: &VerifyingKey, current: &str, clock: u64) -> Result<Manifest> {
    ensure!(signed.len() <= META, "Oversized signature");
    let envelope: Envelope = serde_json::from_slice(signed)?;
    let payload = hex::decode(envelope.payload)?;
    let signature = Signature::from_slice(&hex::decode(envelope.signature)?)
        .map_err(|_| anyhow::anyhow!("Invalid signature length"))?;
    key.verify_strict(&payload, &signature)
        .map_err(|_| anyhow::anyhow!("Update signature rejected"))?;
    let m: Manifest = serde_json::from_slice(&payload)?;
    ensure!(
        m.project == REPO && m.format == 1 && m.target == TARGET && m.asset == ZIP,
        "Wrong release channel"
    );
    ensure!(
        version(&m.version)? > version(current)?,
        "Update must be newer"
    );
    ensure!(
        (1..=MAX).contains(&m.bytes)
            && m.sha256.len() == 64
            && m.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid package metadata"
    );
    ensure!(
        m.issued <= clock.saturating_add(3600) && clock.saturating_sub(m.issued) <= 180 * DAY,
        "Signature expired or clock incorrect"
    );
    Ok(m)
}
impl Manifest {
    // Hash exactly the bytes copied into the private staging area. Never
    // re-open an unverified path for extraction or hold the ZIP in memory.
    fn copy_verified(&self, mut input: impl Read, mut output: impl Write) -> Result<()> {
        let mut buf = [0; 65536];
        let mut remaining = self.bytes;
        let mut sha = Sha256::new();
        while remaining > 0 {
            let count = input.read(&mut buf)?;
            ensure!(
                count > 0 && count as u64 <= remaining,
                "Invalid download length"
            );
            sha.update(&buf[..count]);
            output.write_all(&buf[..count])?;
            remaining -= count as u64;
        }
        ensure!(
            input.read(&mut buf[..1])? == 0 && hex::encode(sha.finalize()) == self.sha256,
            "Digest or size mismatch"
        );
        Ok(())
    }
}
fn latest(data: &[u8], current: &str) -> Result<Option<Version>> {
    let current = version(current)?;
    let entries: Vec<Release> = serde_json::from_slice(data)?;
    Ok(entries
        .into_iter()
        .filter(|r| {
            !r.draft
                && [ZIP, SIGNATURE]
                    .iter()
                    .all(|name| r.assets.iter().any(|a| a.name == *name))
        })
        .filter_map(|r| version(r.tag_name.strip_prefix("lab-v")?).ok())
        .filter(|v| *v > current)
        .max())
}

// Never take a URL, path or subprocess argument from a release asset.
fn fetch<T>(url: &str, limit: u64, read: impl FnOnce(&mut dyn Read) -> Result<T>) -> Result<T> {
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--silent",
            "--fail",
            "--location",
            "--max-redirs",
            "5",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "600",
            "--max-filesize",
            &limit.to_string(),
            "--user-agent",
            concat!("Cove-Lab/", env!("CARGO_PKG_VERSION")),
            "--url",
            url,
        ])
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut pipe = child.stdout.take().context("Downloader unavailable")?;
    let result = read(&mut pipe);
    drop(pipe);
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    let data = result?;
    ensure!(status.success(), "Could not reach GitHub Releases");
    Ok(data)
}
fn small(url: &str, limit: usize) -> Result<Vec<u8>> {
    fetch(url, limit as u64, |pipe| {
        let mut data = Vec::new();
        pipe.take(limit as u64 + 1).read_to_end(&mut data)?;
        ensure!(data.len() <= limit, "Oversized metadata");
        Ok(data)
    })
}
struct Pending {
    version: String,
    signed: Vec<u8>,
    archive: NamedTempFile,
}
fn download(dir: PathBuf) -> Result<Option<Pending>> {
    download_for(dir, VERSION)
}
fn download_for(dir: PathBuf, current: &str) -> Result<Option<Pending>> {
    let data = small(
        &format!("https://api.github.com/repos/{REPO}/releases?per_page=30"),
        2 * 1024 * 1024,
    )?;
    let Some(next) = latest(&data, current)? else {
        return Ok(None);
    };
    let base = format!("https://github.com/{REPO}/releases/download/lab-v{next}");
    let signed = small(&format!("{base}/{SIGNATURE}"), META)?;
    let manifest = verify(&signed, &publisher()?, current, now())?;
    ensure!(manifest.version == next.to_string(), "Tag mismatch");
    let mut archive = NamedTempFile::new_in(dir)?;
    fetch(&format!("{base}/{ZIP}"), manifest.bytes, |pipe| {
        manifest.copy_verified(pipe, &mut archive)
    })?;
    archive.as_file().sync_all()?;
    Ok(Some(Pending {
        version: manifest.version,
        signed,
        archive,
    }))
}

fn app_path() -> Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let app = exe.ancestors().nth(3).context("Not a bundle")?;
    ensure!(
        !cfg!(debug_assertions)
            && cfg!(target_arch = "aarch64")
            && app.ends_with(APP)
            && exe.ends_with("Contents/MacOS/cove-lab")
            && std::env::var_os("COVE_LAB_ROOT").is_none()
            && !app
                .components()
                .any(|c| c.as_os_str() == "AppTranslocation")
            && app
                .join(MARKER)
                .symlink_metadata()
                .is_ok_and(|m| m.is_file()),
        "Unsupported installation"
    );
    Ok(app.to_owned())
}
fn info(app: &Path, field: &str) -> Result<String> {
    let out = Command::new("/usr/bin/plutil")
        .args(["-extract", field, "raw"])
        .arg(app.join("Contents/Info.plist"))
        .output()?;
    ensure!(out.status.success(), "Invalid application metadata");
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}
fn team(app: &Path) -> Result<String> {
    ensure!(
        Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(app)
            .output()?
            .status
            .success(),
        "Invalid app signature"
    );
    let details = Command::new("/usr/bin/codesign")
        .arg("-dvv")
        .arg(app)
        .output()?;
    ensure!(details.status.success(), "Cannot read signing identity");
    String::from_utf8(details.stderr)?
        .lines()
        .find_map(|l| l.strip_prefix("TeamIdentifier=").map(str::to_owned))
        .context("No team information")
}
fn exchange(left: &Path, right: &Path) -> Result<()> {
    renameat_with(CWD, left, CWD, right, RenameFlags::EXCHANGE)
        .context("Atomic exchange unavailable")?;
    Ok(())
}
fn commit(app: &Path, stage: TempDir) -> Result<PathBuf> {
    // Never unlink the live bundle. Even a crash at the exchange boundary
    // leaves a complete version at its original name. Retain the old one.
    let candidate = stage.path().join(APP);
    exchange(app, &candidate)?;
    let _ = stage.keep();
    Ok(candidate)
}
fn install(app: &Path, dir: &Path, current: &str) -> Result<PathBuf> {
    let signed = profile::read_limited(&dir.join(SIGNATURE), META)?;
    let m = verify(&signed, &publisher()?, current, now())?;
    ensure!(
        info(app, "CFBundleShortVersionString")? == current,
        "Application changed"
    );
    let parent = app.parent().context("Missing parent")?;
    let stage = tempfile::Builder::new()
        .prefix(&format!("Cove Lab {current} backup-"))
        .tempdir_in(parent)?;
    let archive = stage.path().join("verified.zip");
    let input = File::options()
        .read(true)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(dir.join(ZIP))?;
    ensure!(input.metadata()?.is_file(), "Invalid download");
    {
        let mut file = File::create_new(&archive)?;
        m.copy_verified(input, &mut file)?;
        file.sync_all()?;
    }
    ensure!(
        Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(&archive)
            .arg(stage.path())
            .env_clear()
            .output()?
            .status
            .success(),
        "Cannot extract package"
    );
    fs::remove_file(archive)?;
    let candidate = stage.path().join(APP);
    ensure!(
        candidate.symlink_metadata()?.is_dir()
            && candidate.join(MARKER).symlink_metadata()?.is_file()
            && candidate
                .join("Contents/MacOS/cove-lab")
                .symlink_metadata()?
                .is_file()
            && info(&candidate, "CFBundleIdentifier")? == "org.covebrowser.chromiumlab3"
            && info(&candidate, "CFBundleExecutable")? == "cove-lab"
            && info(&candidate, "CFBundleShortVersionString")? == m.version,
        "Unexpected bundle"
    );
    let before = team(app)?;
    let after = team(&candidate)?;
    ensure!(
        before == "not set" || before == after,
        "Signing team changed"
    );
    if after != "not set" {
        ensure!(
            Command::new("/usr/sbin/spctl")
                .args(["--assess", "--type", "execute"])
                .arg(&candidate)
                .output()?
                .status
                .success(),
            "Gatekeeper assessment failed"
        );
    }
    commit(app, stage)
}

fn directory() -> Result<PathBuf> {
    Ok(BaseDirs::new()
        .context("Missing data folder")?
        .data_local_dir()
        .join("CoveLabUpdates"))
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    enabled: bool,
    last: u64,
}
impl Settings {
    fn read(dir: &Path) -> Result<Self> {
        match profile::read_limited(&dir.join("settings.json"), 512) {
            Ok(data) => Ok(serde_json::from_slice(&data)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self {
                enabled: true,
                last: 0,
            }),
            Err(e) => Err(e.into()),
        }
    }
    fn save(&self, dir: &Path) -> Result<()> {
        profile::atomic(&dir.join("settings.json"), &serde_json::to_vec(self)?)?;
        Ok(())
    }
}
fn clear(dir: &Path) {
    for f in [SIGNATURE, ZIP] {
        let _ = fs::remove_file(dir.join(f));
    }
}
fn inactive(data: &Path) -> Result<bool> {
    let busy = |p: &Path| -> Result<bool> {
        for name in ["SingletonLock", "SingletonSocket"] {
            match p.join(name).symlink_metadata() {
                Ok(_) => return Ok(true),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
        }
        Ok(false)
    };
    if busy(data)? {
        return Ok(false);
    }
    for item in fs::read_dir(data)? {
        let item = item?;
        if item.file_name().to_string_lossy().starts_with("Isolated-") && busy(&item.path())? {
            return Ok(false);
        }
    }
    Ok(true)
}
/// Only the outer launcher installs. Background link opens must not switch
/// files beneath a running primary or separate profile.
pub fn startup(data: &Path, args: &[String]) -> Result<()> {
    let Ok(app) = app_path() else { return Ok(()) };
    let dir = directory()?;
    if !dir.join(SIGNATURE).is_file() {
        return Ok(());
    }
    profile::private_dir(&dir)?;
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
        .open(dir.join("install.lock"))?;
    fs2::FileExt::try_lock_exclusive(&lock)?;
    if !Settings::read(&dir)?.enabled || !inactive(data)? {
        return Ok(());
    }
    let result = install(&app, &dir, VERSION);
    clear(&dir);
    let backup = result?;
    let error = Command::new(app.join("Contents/MacOS/cove-lab"))
        .args(args)
        .exec();
    exchange(&backup, &app)?;
    bail!("New launcher failed, previous app restored: {error}")
}

pub(crate) struct Updater {
    dir: PathBuf,
    settings: Settings,
    busy: Option<JoinHandle<Result<Option<Pending>>>>,
    canceled: bool,
    status: String,
}
impl Updater {
    pub fn open(workspace: &Path) -> Option<Self> {
        app_path().ok()?;
        if workspace
            != BaseDirs::new()?
                .data_local_dir()
                .join("CoveChromiumLab3/CoveDesk")
        {
            return None;
        }
        let dir = directory().ok()?;
        profile::private_dir(&dir).ok()?;
        let settings = Settings::read(&dir).ok()?;
        let status = if std::env::var_os("COVE_UPDATE_FAILED").is_some() {
            "Install skipped. Check folder access and try again."
        } else if dir.join(SIGNATURE).is_file() {
            "Update staged. Quit all profiles and reopen."
        } else if settings.enabled {
            "Daily GitHub checks. Updates install on reopening."
        } else {
            "Automatic updates off."
        }
        .into();
        Some(Self {
            dir,
            settings,
            busy: None,
            canceled: false,
            status,
        })
    }
    pub fn state(&self) -> Value {
        json!({"enabled":self.settings.enabled,"busy":self.busy.is_some(),"status":self.status})
    }
    pub fn delay(&self) -> Duration {
        Duration::from_secs(if self.busy.is_some() { 2 } else { 3600 })
    }
    pub fn toggle(&mut self, enabled: bool) -> Result<()> {
        let next = Settings { enabled, last: 0 };
        next.save(&self.dir)?;
        self.settings = next;
        if !enabled {
            self.canceled = self.busy.is_some();
            clear(&self.dir);
            self.status = "Automatic updates off.".into();
        } else {
            self.status = "Automatic updates on.".into();
            self.poll(true);
        }
        Ok(())
    }
    fn finish(&self, pending: Pending) -> Result<String> {
        pending.archive.persist(self.dir.join(ZIP))?;
        profile::atomic(&self.dir.join(SIGNATURE), &pending.signed)?;
        Ok(format!(
            "{} verified. Quit all profiles and reopen to install.",
            pending.version
        ))
    }
    pub fn poll(&mut self, manual: bool) -> bool {
        if self.busy.as_ref().is_some_and(|job| job.is_finished()) {
            let job = self.busy.take().unwrap().join();
            if self.canceled {
                self.canceled = false;
                if self.settings.enabled {
                    self.poll(true);
                }
                return true;
            }
            self.status = match job {
                Ok(Ok(Some(p))) => self
                    .finish(p)
                    .unwrap_or_else(|_| "Could not save update.".into()),
                Ok(Ok(None)) => "No newer signed Chromium preview found.".into(),
                _ => "Update check or verification failed. Retry later.".into(),
            };
            return true;
        }
        if !self.settings.enabled || self.busy.is_some() || self.dir.join(SIGNATURE).is_file() {
            return false;
        }
        let clock = now();
        if !manual && clock >= self.settings.last && clock - self.settings.last < DAY {
            return false;
        }
        self.settings.last = clock;
        if self.settings.save(&self.dir).is_err() {
            self.status = "Cannot write update settings.".into();
        } else {
            let dir = self.dir.clone();
            self.status = "Checking signed Chromium previews…".into();
            self.busy = Some(thread::spawn(move || download(dir)));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    fn signed(k: &SigningKey, doc: &serde_json::Value) -> Vec<u8> {
        let payload = serde_json::to_vec(doc).unwrap();
        serde_json::to_vec(&json!({"signature":hex::encode(k.sign(&payload).to_bytes()),"payload":hex::encode(payload)})).unwrap()
    }
    #[test]
    fn bind_channel_time_version_and_archive() {
        let k = SigningKey::from_bytes(&[7; 32]);
        let key = k.verifying_key();
        let clock = 1_800_000_000;
        let doc = json!({"project":REPO,"format":1,"target":TARGET,"version":"2.0.0","asset":ZIP,"bytes":3,"issued":clock,"sha256":hex::encode(Sha256::digest(b"app"))});
        let good = signed(&k, &doc);
        let check = |data: &[u8]| verify(data, &key, "1.9.0", clock);
        let m = check(&good).unwrap();
        let mut ok = Vec::new();
        m.copy_verified(&b"app"[..], &mut ok).unwrap();
        assert_eq!(ok, b"app");
        for bytes in ["ap", "apX", "appX"] {
            assert!(m.copy_verified(bytes.as_bytes(), io::sink()).is_err());
        }
        for (field, bad) in [
            ("version", json!("1.9.0")),
            ("version", json!("1.8.9")),
            ("version", json!("3.0.0-beta")),
            ("target", json!("mac-arm64")),
            ("project", json!("different")),
            ("asset", json!("Cove-Mac-arm64.zip")),
            ("issued", json!(clock - 181 * 86400)),
            ("issued", json!(clock + 3601)),
            ("bytes", json!(MAX + 1)),
            ("extra", json!("untrusted")),
        ] {
            let mut other = doc.clone();
            other[field] = bad;
            assert!(check(&signed(&k, &other)).is_err(), "{field}");
        }
        assert!(verify(&good, &publisher().unwrap(), "1.9.0", clock).is_err());
        let mut changed: serde_json::Value = serde_json::from_slice(&good).unwrap();
        changed["payload"] = json!("7b7d");
        assert!(check(&serde_json::to_vec(&changed).unwrap()).is_err());
    }
    #[test]
    fn release_selection_excludes_webkit_and_partial_uploads() {
        let r = |tag: &str, draft: bool, asset: &str| json!({"tag_name":tag,"assets":[{"name":SIGNATURE},{"name":asset}],"draft":draft});
        let list = json!([
            r("v9.0.0", false, ZIP),
            r("lab-v4.0.0", true, ZIP),
            r("lab-v3.1.1", false, "other"),
            r("lab-v1.0.0", false, ZIP),
            r("lab-v2.0.0", false, ZIP)
        ]);
        let bytes = serde_json::to_vec(&list).unwrap();
        assert_eq!(
            latest(&bytes, "1.0.0").unwrap().unwrap().to_string(),
            "2.0.0"
        );
        assert!(latest(&bytes, "2.0.0").unwrap().is_none());
    }
    #[test]
    fn interrupted_update_always_leaves_a_complete_app() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Cove Lab.app");
        let staging = tempfile::tempdir_in(dir.path()).unwrap();
        let next = staging.path().join("Cove Lab.app");
        for (p, b) in [(&app, "old"), (&next, "new")] {
            fs::create_dir(p).unwrap();
            fs::write(p.join("executable"), b).unwrap();
        }
        assert!(exchange(&app, &dir.path().join("absent")).is_err());
        assert_eq!(fs::read(app.join("executable")).unwrap(), b"old");
        let backup = commit(&app, staging).unwrap();
        assert_eq!(fs::read(app.join("executable")).unwrap(), b"new");
        assert_eq!(fs::read(backup.join("executable")).unwrap(), b"old");
        exchange(&backup, &app).unwrap();
        assert_eq!(fs::read(app.join("executable")).unwrap(), b"old");
    }
    #[test]
    fn running_profiles_defer_install_and_disabling_removes_staging() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        let isolated = dir.join("Isolated-2");
        fs::create_dir(&isolated).unwrap();
        assert!(inactive(dir).unwrap());
        // A live singleton symlink can point at a host name, not a file.
        std::os::unix::fs::symlink("host-123", isolated.join("SingletonLock")).unwrap();
        assert!(!inactive(dir).unwrap());
        let mut u = Updater {
            dir: dir.into(),
            settings: Settings::read(dir).unwrap(),
            busy: None,
            status: String::new(),
            canceled: false,
        };
        fs::write(dir.join(ZIP), b"pending").unwrap();
        fs::write(dir.join(SIGNATURE), b"unverified").unwrap();
        u.toggle(false).unwrap();
        assert!(!Settings::read(dir).unwrap().enabled);
        assert!(!dir.join(ZIP).exists() && !dir.join(SIGNATURE).exists());
        assert!(!u.poll(true));
    }
    #[test]
    #[ignore = "Requires a previous app and the final independently signed release package"]
    fn rehearsal() {
        let from = PathBuf::from(std::env::var_os("COVE_OLD_APP").unwrap());
        let release = PathBuf::from(std::env::var_os("COVE_RELEASE_DIR").unwrap());
        let temp = tempfile::tempdir().unwrap();
        let app = temp.path().join(APP);
        assert!(
            Command::new("/usr/bin/ditto")
                .arg(&from)
                .arg(&app)
                .status()
                .unwrap()
                .success()
        );
        let old = info(&app, "CFBundleShortVersionString").unwrap();
        let backup = install(&app, &release, &old).unwrap();
        assert_eq!(info(&app, "CFBundleShortVersionString").unwrap(), VERSION);
        assert_eq!(info(&backup, "CFBundleShortVersionString").unwrap(), old);
        assert!(install(&app, &release, VERSION).is_err());
        team(&app).unwrap();
        team(&backup).unwrap();
        exchange(&backup, &app).unwrap();
        assert_eq!(info(&app, "CFBundleShortVersionString").unwrap(), old);
        team(&app).unwrap();
    }
    #[test]
    #[ignore = "Requires the previous version and the public GitHub release"]
    fn public_channel() {
        let dir = tempfile::tempdir().unwrap();
        let p = download_for(
            dir.path().to_owned(),
            &std::env::var("COVE_OLD_VERSION").unwrap(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(p.version, VERSION);
        assert!(download(dir.path().to_owned()).unwrap().is_none());
    }
}
