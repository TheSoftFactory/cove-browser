//! Independent release verification. GitHub is an untrusted transport.
//! No signing keys, arbitrary download URLs or install commands enter the UI.
use crate::{model::now, profile, Message, Proxy};
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, String>;
const REPO: &str = "TheSoftFactory/cove-browser";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const PUBLIC: &str = include_str!("../packaging/update.pub");
const MAX: usize = 64 * 1024 * 1024;
const META: usize = 8192;
const INTERVAL: u64 = 86400;
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const TARGET: (&str, &str) = ("mac-arm64", "Cove-Mac-arm64.zip");
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
const TARGET: (&str, &str) = ("mac-intel", "Cove-Mac-intel.zip");
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
const TARGET: (&str, &str) = ("windows-x64", "Cove-Windows-x64.exe");
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const TARGET: (&str, &str) = ("linux-x64", "Cove-Linux-x64");
#[cfg(not(any(
    all(target_os = "macos", target_arch = "aarch64"),
    target_arch = "x86_64"
)))]
const TARGET: (&str, &str) = ("unsupported", "");

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    payload: String,
    signature: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    project: String,
    format: u8,
    version: String,
    target: String,
    asset: String,
    bytes: usize,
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

fn version(s: &str) -> Result<Version> {
    let parsed = Version::parse(s).map_err(|_| "Invalid release version")?;
    if !parsed.pre.is_empty() || !parsed.build.is_empty() || parsed.to_string() != s {
        return Err("Expected a numeric release version".into());
    }
    Ok(parsed)
}
fn verify(bytes: &[u8], key: &VerifyingKey, current: &Version, clock: u64) -> Result<Manifest> {
    if bytes.len() > META {
        return Err("Update envelope too large".into());
    }
    let env: Envelope = serde_json::from_slice(bytes).map_err(|_| "Invalid update envelope")?;
    let payload = hex::decode(env.payload).map_err(|_| "Invalid manifest encoding")?;
    let signature = Signature::from_slice(
        &hex::decode(env.signature).map_err(|_| "Invalid signature encoding")?,
    )
    .map_err(|_| "Invalid signature length")?;
    key.verify_strict(&payload, &signature)
        .map_err(|_| "Update signature rejected")?;
    let m: Manifest = serde_json::from_slice(&payload).map_err(|_| "Invalid release metadata")?;
    if m.project != REPO
        || m.format != 1
        || m.target != TARGET.0
        || m.asset != TARGET.1
        || TARGET.1.is_empty()
    {
        return Err("Wrong update target".into());
    }
    if &version(&m.version)? <= current {
        return Err("Update is not newer".into());
    }
    if !(1..=MAX).contains(&m.bytes)
        || m.sha256.len() != 64
        || !m.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err("Invalid package metadata".into());
    }
    if m.issued > clock.saturating_add(3600) || clock.saturating_sub(m.issued) > 180 * 86400 {
        return Err("Release signature outside validity window. Check your clock.".into());
    }
    Ok(m)
}
fn trusted(bytes: &[u8]) -> Result<Manifest> {
    let raw: [u8; 32] = hex::decode(PUBLIC.trim())
        .map_err(|_| "Invalid public key")?
        .try_into()
        .map_err(|_| "Invalid public key size")?;
    let key = VerifyingKey::from_bytes(&raw).map_err(|_| "Invalid public key")?;
    verify(bytes, &key, &version(VERSION)?, now())
}
impl Manifest {
    fn package(&self, bytes: &[u8]) -> Result<()> {
        if self.bytes != bytes.len() || hex::encode(Sha256::digest(bytes)) != self.sha256 {
            return Err("Update file size or digest rejected".into());
        }
        Ok(())
    }
}

// Use OS curl without shell interpolation, user config, browser cookies, or
// API tokens. Both network and local reads have a hard size bound.
fn get(url: &str, limit: usize) -> Result<Vec<u8>> {
    #[cfg(windows)]
    let curl = r"C:\Windows\System32\curl.exe";
    #[cfg(not(windows))]
    let curl = "/usr/bin/curl";
    let mut command = Command::new(curl);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .args([
            "-q",
            "--fail",
            "--silent",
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
            "90",
            "--max-filesize",
            &limit.to_string(),
            "--user-agent",
            concat!("Cove/", env!("CARGO_PKG_VERSION")),
            "--url",
            url,
        ])
        .env_remove("CURL_CA_BUNDLE")
        .env_remove("SSL_CERT_FILE")
        .env_remove("SSL_CERT_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "The system curl client is unavailable")?;
    let mut body = Vec::new();
    let result = child
        .stdout
        .take()
        .ok_or("Missing downloader output")?
        .take(limit as u64 + 1)
        .read_to_end(&mut body);
    if result.is_err() || body.len() > limit {
        let _ = child.kill();
    }
    let ok = child.wait().is_ok_and(|s| s.success());
    if !ok || result.is_err() || body.len() > limit {
        return Err("Could not fetch a verified update. Retry later.".into());
    }
    Ok(body)
}
fn latest(data: &[u8], current: &Version) -> Result<Option<Version>> {
    let entries: Vec<Release> = serde_json::from_slice(data).map_err(|_| "Invalid release list")?;
    let name = format!("cove-{}.json", TARGET.0);
    Ok(entries
        .into_iter()
        .filter(|r| {
            !r.draft
                && [name.as_str(), TARGET.1]
                    .iter()
                    .all(|file| r.assets.iter().any(|a| a.name == *file))
        })
        .filter_map(|r| version(r.tag_name.strip_prefix('v')?).ok())
        .filter(|v| v > current)
        .max())
}
struct Pending {
    signed: Vec<u8>,
    image: Vec<u8>,
    version: String,
}
fn download() -> Result<Option<Pending>> {
    let index = get(
        &format!("https://api.github.com/repos/{REPO}/releases?per_page=30"),
        2 * 1024 * 1024,
    )?;
    let Some(next) = latest(&index, &version(VERSION)?)? else {
        return Ok(None);
    };
    let base = format!("https://github.com/{REPO}/releases/download/v{next}");
    let signed = get(&format!("{base}/cove-{}.json", TARGET.0), META)?;
    let m = trusted(&signed)?;
    if m.version != next.to_string() {
        return Err("Release tag mismatch".into());
    }
    let image = get(&format!("{base}/{}", TARGET.1), m.bytes)?;
    m.package(&image)?;
    Ok(Some(Pending {
        signed,
        image,
        version: m.version,
    }))
}
fn store(dir: &Path, pending: &Pending) -> Result<()> {
    profile::private_dir(dir).map_err(|_| "Cannot create private update folder")?;
    profile::atomic(&dir.join("image"), &pending.image).map_err(|_| "Cannot stage update")?;
    profile::atomic(&dir.join("signed.json"), &pending.signed)
        .map_err(|_| "Cannot save manifest")?;
    Ok(())
}
fn clear(dir: &Path) {
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return;
    }
    for f in ["signed.json", "image"] {
        let _ = fs::remove_file(dir.join(f));
    }
}
#[derive(Serialize, Deserialize)]
struct Settings {
    enabled: bool,
    last: u64,
}
pub struct Updater {
    dir: PathBuf,
    enabled: bool,
    available: bool,
    busy: bool,
    canceled: bool,
    last: u64,
    status: String,
}
impl Updater {
    pub fn new(root: &Path) -> Self {
        let dir = root.join("updates");
        let valid_dir = match dir.symlink_metadata() {
            Ok(meta) => meta.is_dir(),
            Err(err) => err.kind() == std::io::ErrorKind::NotFound,
        };
        let available =
            valid_dir && install_path().is_ok() && std::env::var_os("COVE_PROFILE").is_none();
        let config = valid_dir
            .then_some(())
            .and_then(|_| profile::read_limited(&dir.join("settings.json"), 512).ok())
            .and_then(|v| serde_json::from_slice::<Settings>(&v).ok());
        let last = config.as_ref().map_or(0, |v| v.last);
        let enabled =
            available && config.map_or(!dir.join("settings.json").exists(), |v| v.enabled);
        Self {
            dir,
            available,
            enabled,
            last,
            busy: false,
            canceled: false,
            status: if enabled {
                "Daily GitHub checks. Verified updates install at next launch."
            } else if available {
                "Automatic updates are off."
            } else {
                "Automatic installation is off for this build or custom profile."
            }
            .into(),
        }
    }
    pub fn state(&self) -> serde_json::Value {
        serde_json::json!({"version":VERSION,"enabled":self.enabled,"available":self.available,"busy":self.busy,"status":self.status})
    }
    fn save(&self) -> Result<()> {
        profile::private_dir(&self.dir).map_err(|_| "Cannot create update folder")?;
        let bytes = serde_json::to_vec(&Settings {
            enabled: self.enabled,
            last: self.last,
        })
        .map_err(|_| "Cannot store update settings")?;
        profile::atomic(&self.dir.join("settings.json"), &bytes)
            .map_err(|_| "Cannot store update settings".into())
    }
    pub fn set(&mut self, enabled: bool) -> Result<()> {
        if !self.available {
            return Err("Installation unavailable".into());
        }
        let previous = self.enabled;
        self.enabled = enabled;
        if let Err(err) = self.save() {
            self.enabled = previous;
            return Err(err);
        }
        if !enabled {
            self.canceled = self.busy;
            self.last = 0;
            clear(&self.dir);
            self.status = "Automatic updates are off.".into();
        } else {
            self.status = "Automatic updates enabled.".into();
        }
        Ok(())
    }
    pub fn check(&mut self, proxy: &Proxy, manual: bool) {
        if !self.available || self.busy || !self.enabled {
            return;
        }
        if !manual && self.last <= now() && now().saturating_sub(self.last) < INTERVAL {
            return;
        }
        self.busy = true;
        self.canceled = false;
        self.last = now();
        self.status = "Checking signed releases…".into();
        let _ = self.save();
        let proxy = proxy.clone();
        std::thread::spawn(move || {
            let result = download();
            let _ = proxy.send_event(Message::Update(Box::new(Response(result))));
        });
    }
    pub fn complete(&mut self, r: Response) -> Option<String> {
        self.busy = false;
        if self.canceled || !self.enabled {
            return None;
        }
        self.status = match r.0 {
            Ok(Some(p)) => {
                if let Err(e) = store(&self.dir, &p) {
                    e
                } else {
                    let note = format!("Cove {} verified. Quit and reopen to update.", p.version);
                    self.status = note.clone();
                    return Some(note);
                }
            }
            Ok(None) => "No newer signed release found.".into(),
            Err(e) => e,
        };
        None
    }
    pub fn startup(&mut self) -> bool {
        if !self.enabled
            || !self.dir.symlink_metadata().is_ok_and(|m| m.is_dir())
            || !self.dir.join("signed.json").is_file()
        {
            return false;
        }
        let result = apply(&self.dir);
        if let Err(e) = &result {
            self.status = format!("Update skipped · {e}");
        }
        clear(&self.dir);
        result.is_ok()
    }
}
pub struct Response(Result<Option<Pending>>);
impl std::fmt::Debug for Response {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Update response")
    }
}

fn install_path() -> Result<PathBuf> {
    if cfg!(debug_assertions) || TARGET.1.is_empty() {
        return Err("Development or unsupported build".into());
    }
    let exe = std::env::current_exe().map_err(|_| "Cannot locate browser")?;
    #[cfg(target_os = "macos")]
    {
        let bundle = exe
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent)
            .ok_or("Not a bundle")?;
        if !bundle.ends_with("Cove.app")
            || !exe.ends_with("Contents/MacOS/cove")
            || bundle
                .components()
                .any(|c| c.as_os_str() == "AppTranslocation")
        {
            return Err("Move Cove.app to a writable Applications folder".into());
        }
        if !bundle.join("Contents/Resources/official-updates").is_file() {
            return Err("Source build".into());
        }
        Ok(bundle.to_owned())
    }
    #[cfg(not(target_os = "macos"))]
    {
        if !exe.with_file_name("cove-updates.enabled").is_file() {
            return Err("Source build".into());
        }
        Ok(exe)
    }
}

fn apply(dir: &Path) -> Result<()> {
    profile::private_dir(dir).map_err(|_| "Invalid update directory")?;
    let signed =
        profile::read_limited(&dir.join("signed.json"), META).map_err(|_| "Missing manifest")?;
    let manifest = trusted(&signed)?;
    let bytes =
        profile::read_limited(&dir.join("image"), manifest.bytes).map_err(|_| "Missing image")?;
    manifest.package(&bytes)?;
    let path = install_path()?;
    replace(&path, &bytes, &manifest.version)
}
fn swap(path: &Path, candidate: &Path, backup: &Path) -> Result<()> {
    if backup.symlink_metadata().is_ok() {
        return Err("A previous backup already exists".into());
    }
    fs::rename(path, backup).map_err(|_| "Cannot move old version. Check folder permissions.")?;
    if fs::rename(candidate, path).is_err() {
        fs::rename(backup, path)
            .map_err(|_| "Restore the previous version from the adjacent backup")?;
        return Err("Installation failed. Previous version restored.".into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn replace(path: &Path, image: &[u8], version: &str) -> Result<()> {
    fn info(app: &Path, field: &str) -> Result<String> {
        let output = Command::new("/usr/bin/plutil")
            .args(["-extract", field, "raw"])
            .arg(app.join("Contents/Info.plist"))
            .output()
            .map_err(|_| "Cannot inspect bundle")?;
        if !output.status.success() {
            return Err("Invalid bundle metadata".into());
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
    fn signed_team(app: &Path) -> Result<String> {
        if !Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(app)
            .status()
            .is_ok_and(|v| v.success())
        {
            return Err("Invalid Apple code signature".into());
        }
        let r = Command::new("/usr/bin/codesign")
            .arg("-dvv")
            .arg(app)
            .output()
            .map_err(|_| "Cannot read signing identity")?;
        String::from_utf8_lossy(&r.stderr)
            .lines()
            .find_map(|l| l.strip_prefix("TeamIdentifier="))
            .map(str::to_owned)
            .ok_or("Missing team information".into())
    }
    let tmp = tempfile::tempdir_in(path.parent().ok_or("Missing parent")?)
        .map_err(|_| "Move Cove to a writable Applications folder")?;
    let zip = tmp.path().join("verified.zip");
    profile::atomic(&zip, image).map_err(|_| "Cannot save update")?;
    if !Command::new("/usr/bin/ditto")
        .args(["-x", "-k"])
        .arg(&zip)
        .arg(tmp.path())
        .status()
        .is_ok_and(|s| s.success())
    {
        return Err("Invalid update archive".into());
    }
    let candidate = tmp.path().join("Cove.app");
    if !candidate
        .join("Contents/Resources/official-updates")
        .is_file()
        || !candidate.symlink_metadata().is_ok_and(|m| m.is_dir())
        || info(&candidate, "CFBundleIdentifier")? != "org.covebrowser.desktop"
        || info(&candidate, "CFBundleShortVersionString")? != version
        || info(&candidate, "CFBundleExecutable")? != "cove"
    {
        return Err("Unexpected application or version".into());
    }
    let old = signed_team(path)?;
    let next = signed_team(&candidate)?;
    if old != "not set" && old != next {
        return Err("Apple signing team changed".into());
    }
    if next != "not set"
        && !Command::new("/usr/sbin/spctl")
            .args(["--assess", "--type", "execute"])
            .arg(&candidate)
            .status()
            .is_ok_and(|s| s.success())
    {
        return Err("Gatekeeper assessment failed".into());
    }
    swap(
        path,
        &candidate,
        &path.with_file_name(format!("Cove-{VERSION}.previous.app")),
    )
}
#[cfg(not(target_os = "macos"))]
fn replace(path: &Path, image: &[u8], _: &str) -> Result<()> {
    let parent = path.parent().ok_or("Missing install folder")?;
    let tmp =
        tempfile::tempdir_in(parent).map_err(|_| "Move Cove to a writable installation folder")?;
    let candidate = tmp.path().join("verified");
    profile::atomic(&candidate, image).map_err(|_| "Cannot save new binary")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&candidate, fs::Permissions::from_mode(0o755))
            .map_err(|_| "Cannot set executable permission")?;
    }
    swap(
        path,
        &candidate,
        &path.with_file_name(format!("cove-{VERSION}.previous")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use serde_json::json;
    const CLOCK: u64 = 1_800_000_000;

    fn fixture() -> Manifest {
        Manifest {
            project: REPO.into(),
            format: 1,
            version: "3.0.1".into(),
            target: TARGET.0.into(),
            asset: TARGET.1.into(),
            bytes: 3,
            sha256: hex::encode(Sha256::digest(b"app")),
            issued: CLOCK,
        }
    }
    fn test_key() -> SigningKey {
        SigningKey::from_bytes(&[42; 32])
    }
    fn sign(m: &Manifest) -> Vec<u8> {
        let payload = serde_json::to_vec(m).unwrap();
        let sig = test_key().sign(&payload);
        serde_json::to_vec(&Envelope {
            signature: hex::encode(sig.to_bytes()),
            payload: hex::encode(payload),
        })
        .unwrap()
    }
    fn check(envelope: &[u8]) -> Result<Manifest> {
        verify(
            envelope,
            &test_key().verifying_key(),
            &version("3.0.0")?,
            CLOCK,
        )
    }
    #[test]
    fn signature_and_package_both_required() {
        let signed = sign(&fixture());
        let m = check(&signed).unwrap();
        m.package(b"app").unwrap();
        assert!(m.package(b"apq").is_err());
        assert!(m.package(b"app ").is_err());
        assert!(trusted(&signed).is_err());
        let mut e: Envelope = serde_json::from_slice(&signed).unwrap();
        e.payload = hex::encode(
            serde_json::to_vec(&Manifest {
                version: "4.0.0".into(),
                ..fixture()
            })
            .unwrap(),
        );
        assert!(check(&serde_json::to_vec(&e).unwrap()).is_err());
        let mut e: Envelope = serde_json::from_slice(&signed).unwrap();
        e.signature = "00".repeat(64);
        assert!(check(&serde_json::to_vec(&e).unwrap()).is_err());
        assert!(check(&vec![0; META + 1]).is_err());
    }
    #[test]
    fn rejects_replays_unexpected_targets_and_stale_signatures() {
        for input in ["3.0.0", "2.9.0", "3.0.2+build", "4.0.0-beta", "../3.0.1"] {
            assert!(check(&sign(&Manifest {
                version: input.into(),
                ..fixture()
            }))
            .is_err());
        }
        for m in [
            Manifest {
                project: "elsewhere".into(),
                ..fixture()
            },
            Manifest {
                target: "other".into(),
                ..fixture()
            },
            Manifest {
                asset: "../binary".into(),
                ..fixture()
            },
            Manifest {
                format: 2,
                ..fixture()
            },
            Manifest {
                issued: CLOCK + 3601,
                ..fixture()
            },
            Manifest {
                issued: CLOCK - 181 * 86400,
                ..fixture()
            },
            Manifest {
                bytes: MAX + 1,
                ..fixture()
            },
            Manifest {
                bytes: 0,
                ..fixture()
            },
        ] {
            assert!(check(&sign(&m)).is_err());
        }
    }
    #[test]
    fn release_uses_numeric_versions_and_complete_assets() {
        let entry = |tag: &str, draft: bool| json!({"draft":draft,"tag_name":tag,"assets":[{"name":TARGET.1},{"name":format!("cove-{}.json",TARGET.0)}]});
        let entries = json!([entry("v2.0.1",false),entry("v2.0.10",false),entry("v2.0.9",false),entry("v8.0.0",true),entry("v8.0.0/foo",false),{"draft":false,"tag_name":"v9.0.0","assets":[]}]);
        let data = serde_json::to_vec(&entries).unwrap();
        assert_eq!(
            latest(&data, &version("2.0.0").unwrap()).unwrap(),
            Some(version("2.0.10").unwrap())
        );
        assert!(latest(&data, &version("2.0.10").unwrap())
            .unwrap()
            .is_none());
    }
    #[test]
    fn failed_swap_restores_old_version_and_never_clobbers_backup() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("app");
        let new = d.path().join("staged");
        let old = d.path().join("old");
        fs::write(&p, b"original").unwrap();
        assert!(swap(&p, &new, &old).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"original");
        fs::write(&new, b"next").unwrap();
        swap(&p, &new, &old).unwrap();
        assert!(swap(&p, &new, &old).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"next");
        assert_eq!(fs::read(&old).unwrap(), b"original");
    }
    #[test]
    #[cfg(unix)]
    fn cleanup_never_follows_an_update_directory_link() {
        let temp = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let file = other.path().join("image");
        fs::write(&file, b"fixture").unwrap();
        let link = temp.path().join("updates");
        std::os::unix::fs::symlink(other.path(), &link).unwrap();
        clear(&link);
        assert_eq!(fs::read(file).unwrap(), b"fixture");
        assert!(!Updater::new(temp.path()).available);
    }
    #[test]
    fn disabling_discards_staged_and_in_flight_downloads() {
        let temp = tempfile::tempdir().unwrap();
        let mut updater = Updater::new(temp.path());
        updater.available = true;
        updater.set(true).unwrap();
        let package = || Pending {
            signed: sign(&fixture()),
            image: b"app".to_vec(),
            version: "3.0.1".into(),
        };
        store(&updater.dir, &package()).unwrap();
        updater.busy = true;
        updater.set(false).unwrap();
        updater.set(true).unwrap();
        assert!(updater.complete(Response(Ok(Some(package())))).is_none());
        assert!(!updater.dir.join("signed.json").exists() && !updater.dir.join("image").exists());
    }
}
