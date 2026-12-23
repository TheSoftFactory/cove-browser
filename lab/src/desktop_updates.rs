//! Signed desktop updates. The original executable remains a usable launcher,
//! even on Windows where replacing a running program is unreliable.
use crate::{model::now, profile};
use anyhow::{Result, ensure};
use directories::BaseDirs;
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    thread::{self, JoinHandle},
    time::Duration,
};
use tempfile::NamedTempFile;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "TheSoftFactory/cove-browser";
const TARGET: &str = if cfg!(windows) {
    "chromium-windows-x64"
} else {
    "chromium-linux-x64"
};
const ASSET: &str = if cfg!(windows) {
    "Cove-Lab-Windows-x64.exe"
} else {
    "Cove-Lab-Linux-x64"
};
const PENDING: &str = "pending.json";
const IMAGE: &str = "pending.bin";
const ACTIVE: &str = "active.json";
const RELAUNCHED: &str = "COVE_DESKTOP_RELAUNCHED";
const META: usize = 8192;
const MAX: u64 = 512 * 1024 * 1024;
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
    let mut key = [0; 32];
    hex::decode_to_slice(include_str!("../desktop/update.pub").trim(), &mut key)?;
    VerifyingKey::from_bytes(&key).map_err(|_| anyhow::anyhow!("Invalid publisher key"))
}

fn authenticate(signed: &[u8], key: &VerifyingKey) -> Result<Manifest> {
    ensure!(signed.len() <= META, "Oversized signature");
    let envelope: Envelope = serde_json::from_slice(signed)?;
    let payload = hex::decode(envelope.payload)?;
    let signature = Signature::from_slice(&hex::decode(envelope.signature)?)
        .map_err(|_| anyhow::anyhow!("Invalid signature length"))?;
    key.verify_strict(&payload, &signature)
        .map_err(|_| anyhow::anyhow!("Update signature rejected"))?;
    let m: Manifest = serde_json::from_slice(&payload)?;
    ensure!(
        m.project == REPO && m.format == 1 && m.target == TARGET && m.asset == ASSET,
        "Wrong release channel"
    );
    version(&m.version)?;
    ensure!(
        (1..=MAX).contains(&m.bytes)
            && m.sha256.len() == 64
            && m.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid executable metadata"
    );
    Ok(m)
}

// Check freshness at download and again at activation. An installed version
// stays usable offline after 180 days. Its signature and bytes are still
// checked on each handoff from the original launcher.
fn verify(signed: &[u8], key: &VerifyingKey, current: &Version, clock: u64) -> Result<Manifest> {
    let m = authenticate(signed, key)?;
    ensure!(version(&m.version)? > *current, "Update must be newer");
    ensure!(
        m.issued <= clock.saturating_add(3600) && clock.saturating_sub(m.issued) <= 180 * DAY,
        "Signature expired or clock incorrect"
    );
    Ok(m)
}

impl Manifest {
    fn copy_verified(&self, mut input: impl Read, mut output: impl Write) -> Result<()> {
        let mut buf = [0; 65536];
        let mut remaining = self.bytes;
        let mut sha = Sha256::new();
        while remaining > 0 {
            let size = remaining.min(buf.len() as u64) as usize;
            input.read_exact(&mut buf[..size])?;
            sha.update(&buf[..size]);
            output.write_all(&buf[..size])?;
            remaining -= size as u64;
        }
        ensure!(
            input.read(&mut buf[..1])? == 0 && hex::encode(sha.finalize()) == self.sha256,
            "Digest or size mismatch"
        );
        Ok(())
    }

    fn path(&self, dir: &Path) -> PathBuf {
        // Only the authenticated, canonical numeric version enters a filename.
        dir.join(format!(
            "Cove-Lab-{}{}",
            self.version,
            std::env::consts::EXE_SUFFIX
        ))
    }
}

fn signature() -> String {
    format!("cove-{TARGET}.json")
}

fn latest(data: &[u8], current: &Version) -> Result<Option<Version>> {
    let entries: Vec<Release> = serde_json::from_slice(data)?;
    let metadata = signature();
    Ok(entries
        .into_iter()
        .filter(|r| {
            !r.draft
                && [ASSET, metadata.as_str()]
                    .iter()
                    .all(|name| r.assets.iter().any(|a| a.name == *name))
        })
        .filter_map(|r| version(r.tag_name.strip_prefix("desktop-v")?).ok())
        .filter(|v| v > current)
        .max())
}

// Use a separate HTTPS client with no browser session, proxy credentials or
// API token. Release data cannot choose a URL, destination or command.
fn client() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .proxy(None)
        .max_redirects(5)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(600)))
        .user_agent(concat!("Cove-Lab/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent()
}

fn fetch(agent: &ureq::Agent, url: &str, limit: u64) -> Result<impl Read + use<>> {
    let response = agent.get(url).call()?;
    ensure!(
        response.status() == 200 && response.body().content_length().is_none_or(|n| n <= limit),
        "Unexpected release response"
    );
    Ok(response.into_body().into_reader().take(limit + 1))
}

fn small(agent: &ureq::Agent, url: &str, limit: usize) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    fetch(agent, url, limit as u64)?.read_to_end(&mut data)?;
    ensure!(data.len() <= limit, "Oversized metadata");
    Ok(data)
}

struct Pending {
    signed: Vec<u8>,
    version: String,
    file: NamedTempFile,
}
impl Pending {
    fn read(dir: &Path, signed: Vec<u8>, manifest: Manifest, input: impl Read) -> Result<Self> {
        let mut file = NamedTempFile::new_in(dir)?;
        manifest.copy_verified(input, &mut file)?;
        file.as_file().sync_all()?;
        Ok(Self {
            signed,
            version: manifest.version,
            file,
        })
    }

    fn stage(self, dir: &Path) -> Result<String> {
        self.file.persist(dir.join(IMAGE))?;
        profile::atomic(&dir.join(PENDING), &self.signed)?;
        Ok(format!(
            "{} verified. Quit all profiles and reopen to install.",
            self.version
        ))
    }
}

fn download_for(dir: &Path, current: &Version) -> Result<Option<Pending>> {
    let agent = client();
    let data = small(
        &agent,
        &format!("https://api.github.com/repos/{REPO}/releases?per_page=30"),
        2 * 1024 * 1024,
    )?;
    let Some(next) = latest(&data, current)? else {
        return Ok(None);
    };
    let base = format!("https://github.com/{REPO}/releases/download/desktop-v{next}");
    let signed = small(&agent, &format!("{base}/{}", signature()), META)?;
    let manifest = verify(&signed, &publisher()?, current, now())?;
    ensure!(manifest.version == next.to_string(), "Tag mismatch");
    let body = fetch(&agent, &format!("{base}/{ASSET}"), manifest.bytes)?;
    Ok(Some(Pending::read(dir, signed, manifest, body)?))
}

fn directory(data: &Path) -> Option<PathBuf> {
    let base = BaseDirs::new()?;
    if cfg!(debug_assertions)
        || !cfg!(target_arch = "x86_64")
        || std::env::var_os("COVE_LAB_ROOT").is_some()
        || data != base.data_local_dir().join("CoveLabDesktop")
    {
        return None;
    }
    Some(base.data_local_dir().join("CoveLabDesktopUpdates"))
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
    for name in [PENDING, IMAGE] {
        let _ = fs::remove_file(dir.join(name));
    }
}

fn ordinary(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(info) => {
            ensure!(info.is_file(), "Expected an ordinary file");
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn inactive(data: &Path) -> Result<bool> {
    fn busy(root: &Path) -> Result<bool> {
        for name in ["desktop.lock", "CoveDesk/busy"] {
            let path = root.join(name);
            if ordinary(&path)? {
                let lock = File::options().write(true).open(path)?;
                if fs2::FileExt::try_lock_exclusive(&lock).is_err() {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
    if busy(data)? {
        return Ok(false);
    }
    for entry in fs::read_dir(data)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with("Isolated-")
            && entry.file_type()?.is_dir()
            && busy(&entry.path())?
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn installed(dir: &Path, key: &VerifyingKey) -> Result<Option<(Vec<u8>, Manifest)>> {
    let path = dir.join(ACTIVE);
    if !ordinary(&path)? {
        return Ok(None);
    }
    let bytes = profile::read_limited(&path, META)?;
    let manifest = authenticate(&bytes, key)?;
    Ok(Some((bytes, manifest)))
}

fn version_floor(installed: Option<&Manifest>, current: &Version) -> Result<Version> {
    match installed {
        Some(m) => Ok(version(&m.version)?.max(current.clone())),
        None => Ok(current.clone()),
    }
}

fn verified_image(path: &Path, m: &Manifest) -> Result<File> {
    ensure!(ordinary(path)?, "Missing installed executable");
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ denies writes and deletion until spawn. Open a
        // reparse point itself so we can reject it instead of following it.
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options
            .share_mode(1)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    let info = file.metadata()?;
    ensure!(
        info.is_file() && info.len() == m.bytes,
        "Invalid executable"
    );
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        ensure!(
            info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
            "Unexpected executable reparse point"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            info.permissions().mode() & 0o7777 == 0o500,
            "Invalid executable permissions"
        );
    }
    m.copy_verified(&file, io::sink())?;
    Ok(file)
}

fn command(path: &Path, _image: &File) -> Command {
    #[cfg(target_os = "linux")]
    {
        // Execute the exact open inode we verified, even if the name changes.
        use std::os::{fd::AsRawFd, unix::process::CommandExt};
        let mut cmd = Command::new(format!("/proc/self/fd/{}", _image.as_raw_fd()));
        cmd.arg0(path);
        cmd
    }
    #[cfg(not(target_os = "linux"))]
    Command::new(path)
}

// Copy into a fresh file so a staged path can never redirect a permission
// change to another file. Close the writable handle before starting the app.
fn prepare(dir: &Path, manifest: &Manifest) -> Result<PathBuf> {
    let staged = dir.join(IMAGE);
    ensure!(ordinary(&staged)?, "Missing staged file");
    let mut next = NamedTempFile::new_in(dir)?;
    manifest.copy_verified(File::open(staged)?, &mut next)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        next.as_file()
            .set_permissions(fs::Permissions::from_mode(0o500))?;
    }
    next.as_file().sync_all()?;
    let path = manifest.path(dir);
    next.persist(&path)?;
    Ok(path)
}

fn install_lock(dir: &Path) -> Result<File> {
    let path = dir.join("install.lock");
    ordinary(&path)?;
    let file = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    fs2::FileExt::lock_exclusive(&file)?;
    Ok(file)
}

// The signed active manifest is the commit point. No process replaces or
// unlinks its own executable. Failed handoffs restore the previous manifest.
fn handoff(
    dir: &Path,
    data: &Path,
    current: &Version,
    key: &VerifyingKey,
    clock: u64,
    mut launch: impl FnMut(&Path, &File, bool) -> Result<()>,
) -> Result<bool> {
    let _lock = install_lock(dir)?;
    let active = installed(dir, key)?;
    let previous = active.as_ref().map(|(_, m)| m);
    let floor = version_floor(previous, current)?;
    let mut failed = None;

    if dir.join(PENDING).try_exists()?
        && Settings::read(dir).is_ok_and(|s| s.enabled)
        && inactive(data)?
    {
        let result = (|| -> Result<()> {
            let signed = profile::read_limited(&dir.join(PENDING), META)?;
            let manifest = verify(&signed, key, &floor, clock)?;
            let path = prepare(dir, &manifest)?;
            let image = verified_image(&path, &manifest)?;
            let marker = dir.join(ACTIVE);
            profile::atomic(&marker, &signed)?;
            if let Err(error) = launch(&path, &image, false) {
                match &active {
                    Some((bytes, _)) => profile::atomic(&marker, bytes)?,
                    None => fs::remove_file(&marker)?,
                }
                drop(image);
                let _ = fs::remove_file(path);
                return Err(error);
            }
            Ok(())
        })();
        clear(dir);
        match result {
            Ok(()) => {
                if let Some(old) = previous
                    && old.version != current.to_string()
                {
                    let _ = fs::remove_file(old.path(dir));
                }
                return Ok(true);
            }
            Err(error) => failed = Some(error),
        }
    }
    if let Some(old) = previous
        && floor > *current
    {
        let path = old.path(dir);
        let image = verified_image(&path, old)?;
        launch(&path, &image, failed.is_some())?;
        return Ok(true);
    }
    if let Some(error) = failed {
        return Err(error);
    }
    Ok(false)
}

/// Called only by the outer desktop launcher, before acquiring profile locks.
/// Any error leaves that launcher available to continue the normal startup.
pub fn startup(data: &Path, args: &[String]) -> Result<()> {
    let Some(dir) = directory(data) else {
        return Ok(());
    };
    if std::env::var_os(RELAUNCHED).is_some() || !dir.try_exists()? {
        return Ok(());
    }
    profile::private_dir(&dir)?;
    if handoff(
        &dir,
        data,
        &version(VERSION)?,
        &publisher()?,
        now(),
        |path, image, failed| {
            let mut app = command(path, image);
            app.args(args)
                .env(RELAUNCHED, "1")
                .env_remove("COVE_UPDATE_FAILED");
            if failed {
                app.env("COVE_UPDATE_FAILED", "1");
            }
            app.spawn()?;
            Ok(())
        },
    )? {
        std::process::exit(0);
    }
    Ok(())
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
        let data = workspace.parent()?;
        if workspace != data.join("CoveDesk") {
            return None;
        }
        let dir = directory(data)?;
        profile::private_dir(&dir).ok()?;
        let settings = Settings::read(&dir).ok()?;
        let status = if std::env::var_os("COVE_UPDATE_FAILED").is_some() {
            "Update skipped. Check folder access and try again."
        } else if !settings.enabled {
            "Automatic updates off."
        } else if dir.join(PENDING).is_file() {
            "Update staged. Quit all profiles and reopen."
        } else {
            "Daily GitHub checks. Updates install on reopening."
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
        json!({"enabled": self.settings.enabled, "busy": self.busy.is_some(), "status": self.status})
    }

    pub fn delay(&self) -> Duration {
        Duration::from_secs(if self.busy.is_some() { 2 } else { 3600 })
    }

    pub fn toggle(&mut self, enabled: bool) -> Result<()> {
        let next = Settings { enabled, last: 0 };
        let lock = install_lock(&self.dir)?;
        next.save(&self.dir)?;
        self.settings = next;
        if !enabled {
            self.canceled = self.busy.is_some();
            clear(&self.dir);
            self.status = "Automatic updates off.".into();
        } else {
            self.status = "Automatic updates on.".into();
            drop(lock);
            self.poll(true);
        }
        Ok(())
    }

    fn finish(&self, pending: Pending) -> Result<String> {
        let _lock = install_lock(&self.dir)?;
        ensure!(Settings::read(&self.dir)?.enabled, "Updates disabled");
        pending.stage(&self.dir)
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
                Ok(Ok(None)) => "No newer signed desktop release found.".into(),
                _ => "Update check or verification failed. Retry later.".into(),
            };
            return true;
        }
        if !self.settings.enabled || self.busy.is_some() || self.dir.join(PENDING).is_file() {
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
            self.status = "Checking signed desktop releases…".into();
            self.busy = Some(thread::spawn(move || {
                let active = installed(&dir, &publisher()?)?;
                let floor = version_floor(active.as_ref().map(|(_, m)| m), &version(VERSION)?)?;
                download_for(&dir, &floor)
            }));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    const CLOCK: u64 = 1_800_000_000;

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[42; 32])
    }

    fn sign(doc: &Value) -> Vec<u8> {
        let bytes = serde_json::to_vec(doc).unwrap();
        serde_json::to_vec(&json!({
            "payload":hex::encode(&bytes),
            "signature":hex::encode(key().sign(&bytes).to_bytes()),
        }))
        .unwrap()
    }

    fn fixture(next: &str) -> Value {
        json!({
            "project":REPO, "format":1, "target":TARGET, "asset":ASSET, "version":next,
            "issued":CLOCK, "bytes":next.len(), "sha256":hex::encode(Sha256::digest(next.as_bytes()))
        })
    }

    fn current() -> Version {
        version("1.0.0").unwrap()
    }

    fn candidate(dir: &Path, next: &str) -> Pending {
        let signed = sign(&fixture(next));
        let m = verify(&signed, &key().verifying_key(), &current(), CLOCK).unwrap();
        Pending::read(dir, signed, m, next.as_bytes()).unwrap()
    }

    #[test]
    fn channel_version_freshness_and_exact_bytes_are_bound() {
        let signing = key().verifying_key();
        let check = |bytes: &[u8]| verify(bytes, &signing, &current(), CLOCK);
        let doc = fixture("2.0.0");
        let good = sign(&doc);
        let m = check(&good).unwrap();
        let mut out = Vec::new();
        m.copy_verified(&b"2.0.0"[..], &mut out).unwrap();
        assert_eq!(out, b"2.0.0");
        for bad in ["2.0.", "2.0.1", "2.0.00"] {
            assert!(m.copy_verified(bad.as_bytes(), io::sink()).is_err());
        }
        for (field, value) in [
            ("version", json!("1.0.0")),
            ("version", json!("0.9.9")),
            ("version", json!("2.0.0-beta")),
            ("version", json!("2.0.0+build")),
            ("version", json!("../2.0.0")),
            ("format", json!(2)),
            ("project", json!("other")),
            ("target", json!("chromium-mac-arm64")),
            ("asset", json!("../file")),
            ("bytes", json!(0)),
            ("bytes", json!(MAX + 1)),
            ("issued", json!(CLOCK - 180 * DAY - 1)),
            ("issued", json!(CLOCK + 3601)),
            ("sha256", json!("x".repeat(64))),
            ("other", json!("unknown")),
        ] {
            let mut changed = doc.clone();
            changed[field] = value;
            assert!(check(&sign(&changed)).is_err(), "{field}");
        }
        assert!(verify(&good, &publisher().unwrap(), &current(), CLOCK).is_err());
        let mut envelope: Value = serde_json::from_slice(&good).unwrap();
        envelope["payload"] = json!("7b7d");
        assert!(check(&serde_json::to_vec(&envelope).unwrap()).is_err());
        assert!(check(&vec![0; META + 1]).is_err());
    }

    #[test]
    fn numeric_desktop_tags_require_both_assets_and_https() {
        let release = |tag: &str, draft: bool, asset: &str| {
            json!({
                "tag_name":tag, "draft":draft, "assets":[{"name":asset},{"name":signature()}]
            })
        };
        let list = json!([
            release("lab-v9.0.0", false, ASSET),
            release("v8.0.0", false, ASSET),
            release("desktop-v7.0.0", true, ASSET),
            release("desktop-v6.0.0", false, "other"),
            release("desktop-v5.0.0/pre", false, ASSET),
            release("desktop-v1.0.10", false, ASSET),
            release("desktop-v1.0.9", false, ASSET),
        ]);
        let bytes = serde_json::to_vec(&list).unwrap();
        let next = version("1.0.10").unwrap();
        assert_eq!(latest(&bytes, &current()).unwrap(), Some(next.clone()));
        assert!(latest(&bytes, &next).unwrap().is_none());
        assert!(matches!(
            client().get("http://example.invalid/").call(),
            Err(ureq::Error::RequireHttpsOnly(_))
        ));
    }

    #[test]
    fn rollback_replay_and_offline_restart() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let signing = key().verifying_key();
        candidate(dir, "2.0.0").stage(dir)?;
        assert!(handoff(
            dir,
            dir,
            &current(),
            &signing,
            CLOCK,
            |p, _, failed| {
                assert!(!failed);
                assert_eq!(fs::read(p)?, b"2.0.0");
                Ok(())
            }
        )?);
        assert!(!dir.join(PENDING).exists() && !dir.join(IMAGE).exists());

        // An old launcher cannot use a release below its installed version.
        candidate(dir, "1.5.0").stage(dir)?;
        assert!(handoff(
            dir,
            dir,
            &current(),
            &signing,
            CLOCK,
            |p, _, failed| {
                assert!(failed);
                assert_eq!(fs::read(p)?, b"2.0.0");
                Ok(())
            }
        )?);

        candidate(dir, "3.0.0").stage(dir)?;
        let mut tries = Vec::new();
        assert!(handoff(
            dir,
            dir,
            &current(),
            &signing,
            CLOCK,
            |p, _, failed| {
                tries.push(fs::read_to_string(p)?);
                ensure!(failed, "Simulated process creation failure");
                Ok(())
            }
        )?);
        assert_eq!(tries, ["3.0.0", "2.0.0"]);
        assert!(handoff(
            dir,
            dir,
            &current(),
            &signing,
            CLOCK + 181 * DAY,
            |p, _, failed| {
                assert!(!failed);
                assert_eq!(fs::read(p)?, b"2.0.0");
                Ok(())
            }
        )?);
        assert!(!handoff(
            dir,
            dir,
            &version("2.0.0")?,
            &signing,
            CLOCK,
            |_, _, _| unreachable!()
        )?);
        Ok(())
    }

    #[test]
    fn failed_checks_never_start_unverified_bytes() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let signing = key().verifying_key();
        let reject = |clock| {
            handoff(
                dir,
                dir,
                &current(),
                &signing,
                clock,
                |_, _, _| unreachable!(),
            )
        };
        candidate(dir, "2.0.0").stage(dir)?;
        fs::write(dir.join(IMAGE), b"2.0.1")?;
        assert!(reject(CLOCK).is_err());
        candidate(dir, "2.0.0").stage(dir)?;
        assert!(reject(CLOCK + 181 * DAY).is_err());
        assert!(!dir.join(ACTIVE).exists());
        candidate(dir, "2.0.0").stage(dir)?;
        assert!(handoff(
            dir,
            dir,
            &current(),
            &signing,
            CLOCK,
            |_, _, _| Ok(())
        )?);
        let path = installed(dir, &signing)?.unwrap().1.path(dir);
        #[cfg(unix)]
        {
            let moved = dir.join("moved");
            fs::rename(&path, &moved)?;
            std::os::unix::fs::symlink(&moved, &path)?;
            assert!(reject(CLOCK).is_err());
        }
        fs::remove_file(&path)?;
        fs::write(&path, b"2.0.1")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o500))?;
        }
        assert!(reject(CLOCK).is_err());
        fs::write(dir.join(ACTIVE), b"{}")?;
        assert!(reject(CLOCK).is_err());
        Ok(())
    }

    #[test]
    fn profile_locks_defer_activation_and_disabling_cancels_staging() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        let signing = key().verifying_key();
        candidate(dir, "2.0.0").stage(dir)?;
        for root in [dir.to_owned(), dir.join("Isolated-42")] {
            fs::create_dir_all(root.join("CoveDesk"))?;
            for name in ["desktop.lock", "CoveDesk/busy"] {
                let lock = File::create(root.join(name))?;
                fs2::FileExt::try_lock_exclusive(&lock)?;
                assert!(!handoff(
                    dir,
                    dir,
                    &current(),
                    &signing,
                    CLOCK,
                    |_, _, _| unreachable!()
                )?);
                assert!(dir.join(PENDING).exists());
            }
        }
        assert!(inactive(dir)?);
        assert!(handoff(
            dir,
            dir,
            &current(),
            &signing,
            CLOCK,
            |_, _, _| Ok(())
        )?);
        candidate(dir, "3.0.0").stage(dir)?;
        let job = candidate(dir, "4.0.0");
        let mut u = Updater {
            dir: dir.into(),
            settings: Settings::read(dir)?,
            busy: Some(thread::spawn(move || Ok(Some(job)))),
            canceled: false,
            status: String::new(),
        };
        assert_eq!(u.state()["enabled"], true);
        u.toggle(false)?;
        while !u.poll(false) {
            thread::yield_now();
        }
        assert_eq!(u.state()["busy"], false);
        assert!(!Settings::read(dir)?.enabled);
        assert!(!dir.join(PENDING).exists() && !dir.join(IMAGE).exists());
        assert!(!u.poll(true));
        assert!(handoff(
            dir,
            dir,
            &current(),
            &signing,
            CLOCK,
            |path, _, failed| {
                assert!(!failed);
                assert_eq!(fs::read(path)?, b"2.0.0");
                Ok(())
            }
        )?);
        Ok(())
    }

    #[test]
    fn platform_handoff_can_start_a_real_executable() -> Result<()> {
        let path = std::env::current_exe()?;
        let file = File::open(&path)?;
        let status = command(&path, &file)
            .args(["--exact", "no-such-test"])
            .stdout(std::process::Stdio::null())
            .status()?;
        assert!(status.success());
        Ok(())
    }

    fn old_version() -> Result<Version> {
        version(&std::env::var("COVE_OLD_VERSION").unwrap_or_else(|_| "0.0.0".into()))
    }

    #[test]
    #[ignore = "Requires the final independently signed executable and manifest"]
    fn rehearsal() -> Result<()> {
        let release = PathBuf::from(std::env::var("COVE_RELEASE_DIR")?);
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let signing = publisher()?;
        let old = old_version()?;
        let signed = profile::read_limited(&release.join(signature()), META)?;
        let m = verify(&signed, &signing, &old, now())?;
        assert_eq!(m.version, VERSION);
        let path = m.path(dir);
        Pending::read(dir, signed, m, File::open(release.join(ASSET))?)?.stage(dir)?;
        for _ in 0..2 {
            assert!(handoff(dir, dir, &old, &signing, now(), |p, _, failed| {
                assert_eq!(p, path);
                assert!(!failed);
                Ok(())
            })?);
        }
        assert!(!handoff(
            dir,
            dir,
            &version(VERSION)?,
            &signing,
            now(),
            |_, _, _| unreachable!()
        )?);
        Ok(())
    }

    #[test]
    #[ignore = "Requires the public signed GitHub release"]
    fn public_channel() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let p = download_for(temp.path(), &old_version()?)?.unwrap();
        assert_eq!(p.version, VERSION);
        assert!(download_for(temp.path(), &version(VERSION)?)?.is_none());
        Ok(())
    }
}
