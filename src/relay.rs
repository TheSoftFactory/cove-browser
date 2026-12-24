//! Each device publishes its own encrypted document. A peer can add to the local
//! library, never overwrite existing spaces or publish cookies or executable code.
use super::*;
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce, aead::Aead};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use zeroize::Zeroizing;
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const MAX: usize = 16 * 1024 * 1024;
#[derive(Serialize, Deserialize)]
struct Link {
    title: String,
    url: String,
    space: Option<String>,
    theme: usize,
    folder: Option<String>,
    pinned: bool,
}
#[derive(Serialize, Deserialize)]
struct Bundle {
    version: u8,
    device: String,
    name: String,
    time: u64,
    links: Vec<Link>,
    boards: Vec<Board>,
}
impl Bundle {
    fn capture(device: &str, name: &str, s: &Session) -> Self {
        let s = s.durable();
        let links = s
            .tabs
            .iter()
            .map(|t| {
                let room = s.space(t.space);
                Link {
                    space: room.map(|r| r.name.clone()),
                    theme: room.map_or(0, |r| r.theme),
                    title: t.title().to_owned(),
                    url: t.pin.clone().unwrap_or_else(|| t.url.clone()),
                    pinned: t.pin.is_some(),
                    folder: room
                        .and_then(|r| r.folders.iter().find(|f| f.id == t.folder))
                        .map(|f| f.name.clone()),
                }
            })
            .collect();
        Self {
            version: 1,
            device: device.into(),
            name: name.into(),
            time: 0,
            links,
            boards: s.boards.clone(),
        }
    }
    fn valid(&self) -> bool {
        self.version == 1
            && !label(&self.name).is_empty()
            && self.links.len() <= 20000
            && self.links.iter().all(|l| {
                web(&l.url).is_some()
                    && l.title.len() <= 32768
                    && l.space.as_ref().is_none_or(|s| !label(s).is_empty())
                    && l.folder.as_ref().is_none_or(|s| !label(s).is_empty())
            })
            && self.boards.iter().all(Board::valid)
    }
    fn merge(&self, s: &mut Session) -> usize {
        let mut n = 0;
        let mut known: std::collections::HashSet<_> = s
            .tabs
            .iter()
            .map(|t| {
                (
                    t.space,
                    t.folder,
                    t.pin.clone().unwrap_or_else(|| t.url.clone()),
                )
            })
            .collect();
        for l in &self.links {
            let id = if let Some(space) = &l.space {
                let name = label(space);
                s.spaces
                    .iter()
                    .find(|r| r.name == name)
                    .map(|r| r.id)
                    .unwrap_or_else(|| s.add_space(&name, l.theme))
            } else {
                0
            };
            let folder = if let Some(name) = l.folder.as_deref().filter(|_| id != 0) {
                let name = label(name);
                s.space(id)
                    .unwrap()
                    .folders
                    .iter()
                    .find(|f| f.name == name)
                    .map(|f| f.id)
                    .unwrap_or_else(|| s.add_folder(id, &name))
            } else {
                0
            };
            if known.insert((id, folder, l.url.clone())) {
                s.insert(
                    id,
                    &l.title,
                    &l.url,
                    folder,
                    l.pinned || folder != 0 || id == 0,
                );
                n += 1;
            }
        }
        for board in &self.boards {
            let mut b = board.clone();
            b.id = 0;
            if !s.boards.iter().any(|o| {
                let mut other = o.clone();
                other.id = 0;
                serde_json::to_vec(&other).ok() == serde_json::to_vec(&b).ok()
            }) {
                b.id = s.alloc();
                s.boards.push(b);
                n += 1;
            }
        }
        n
    }
}
pub struct Relay {
    dir: PathBuf,
    device: String,
    name: String,
    key: Zeroizing<[u8; 32]>,
    previous: Option<[u8; 32]>,
    others: Vec<Bundle>,
    checked: Instant,
}
fn seal(key: &[u8; 32], raw: &[u8]) -> Result<Vec<u8>> {
    let nonce = random::<24>();
    let data = XChaCha20Poly1305::new(key.into())
        .encrypt(XNonce::from_slice(&nonce), raw)
        .map_err(|_| "Encryption failed")?;
    let mut buf = nonce.to_vec();
    buf.extend(data);
    Ok(buf)
}
fn open(key: &[u8; 32], bytes: &[u8]) -> Result<Bundle> {
    if bytes.len() < 40 || bytes.len() > MAX {
        return Err("Invalid library size".into());
    }
    let raw = XChaCha20Poly1305::new(key.into())
        .decrypt(XNonce::from_slice(&bytes[..24]), &bytes[24..])
        .map_err(|_| "Cannot unlock this library")?;
    let raw = Zeroizing::new(raw);
    let mut data: Bundle = serde_json::from_slice(&raw)?;
    // Older peers may have saved sign-in URLs or plain HTTP links.
    data.links.retain_mut(|link| {
        if security::transient(&link.url) {
            return false;
        }
        if let Some(url) = web(&link.url) {
            link.url = url;
        }
        if security::transient(&link.title) {
            link.title.clear();
        }
        true
    });
    for board in &mut data.boards {
        security::clean_board(board);
        for card in &mut board.cards {
            if let Some(url) = web(&card.url) {
                card.url = url;
            }
        }
    }
    if !data.valid() {
        return Err("Invalid library".into());
    }
    Ok(data)
}
impl Relay {
    pub fn connect(local: &Path, dir: PathBuf, name: String, key: &str) -> Result<Self> {
        let dir = dir.canonicalize()?;
        let root = local.canonicalize()?;
        if dir.starts_with(&root) || root.starts_with(&dir) {
            return Err("Choose a folder outside the Cove profile".into());
        }
        if name.is_empty() {
            return Err("Give this device a name".into());
        }
        let key = if key.trim().is_empty() {
            random::<32>()
        } else {
            hex::decode(key.trim())?
                .try_into()
                .map_err(|_| "A pairing key has 64 characters")?
        };
        let path = local.join("device");
        let device = if path.exists() {
            String::from_utf8(profile::read_limited(&path, 24)?)?
        } else {
            let id = hex::encode(random::<12>());
            profile::atomic(&path, id.as_bytes())?;
            id
        };
        if device.len() != 24 || !device.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid device ID".into());
        }
        let mut this = Self {
            dir,
            device,
            name,
            key: Zeroizing::new(key),
            previous: None,
            others: vec![],
            checked: Instant::now(),
        };
        this.scan(true)?;
        Ok(this)
    }
    pub fn key(&self) -> String {
        hex::encode(self.key.as_slice())
    }
    pub fn status(&self) -> Value {
        json!({"name":self.name,"peers":self.others.iter().map(|b|json!({"name":label(&b.name),"time":b.time,"id":b.device,"links":b.links.len(),"boards":b.boards.len()})).collect::<Vec<_>>()})
    }
    pub fn merge(&self, s: &mut Session, id: &str) -> Result<usize> {
        let peer = self
            .others
            .iter()
            .find(|b| b.device == id)
            .ok_or("Refresh devices and try again")?;
        let mut next = s.clone();
        let n = peer.merge(&mut next);
        if !next.validate() {
            return Err("Unable to merge this library".into());
        }
        *s = next;
        Ok(n)
    }
    pub fn due(&self) -> bool {
        self.checked.elapsed().as_secs() >= 15
    }
    pub fn update(&mut self, s: &Session) -> Result<()> {
        self.checked = Instant::now();
        let mut draft = Bundle::capture(&self.device, &self.name, s);
        // Keep a change detector instead of another plaintext copy of the entire library.
        let fingerprint: [u8; 32] = {
            let bytes = Zeroizing::new(serde_json::to_vec(&draft)?);
            Sha256::digest(bytes.as_slice()).into()
        };
        let file = self.dir.join(format!("cove-{}.bin", self.device));
        if Some(fingerprint) != self.previous || !file.exists() {
            draft.time = now();
            let bytes = Zeroizing::new(serde_json::to_vec(&draft)?);
            let data = seal(&self.key, &bytes)?;
            if data.len() > MAX || !draft.valid() {
                return Err("Library exceeds sync limits".into());
            }
            profile::atomic(&file, &data)?;
            self.previous = Some(fingerprint);
        }
        self.scan(false)
    }
    fn scan(&mut self, first: bool) -> Result<()> {
        let mut peers = vec![];
        let mut total = 0u64;
        let mut checked = 0;
        let mut unlocked = 0;
        for entry in fs::read_dir(&self.dir)?.flatten() {
            if !entry.file_type()?.is_file() {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Some(id) = name
                .strip_prefix("cove-")
                .and_then(|v| v.strip_suffix(".bin"))
            else {
                continue;
            };
            if id.len() != 24 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                continue;
            }
            if checked >= 32 {
                break;
            }
            checked += 1;
            if entry.metadata()?.len() > MAX as u64 {
                continue;
            }
            if id == self.device && !first {
                continue;
            }
            total += entry.metadata()?.len();
            if total > 64 * 1024 * 1024 {
                return Err("Shared folder exceeds 64 MiB".into());
            }
            if let Ok(b) = open(&self.key, &profile::read_limited(&entry.path(), MAX)?) {
                if b.device == id {
                    unlocked += 1;
                    if b.device != self.device {
                        peers.push(b);
                    }
                }
            } else if id == self.device {
                return Err("That folder already contains this device. Check your key.".into());
            }
        }
        if first && checked > 0 && unlocked == 0 {
            return Err(
                "No matching key. Check your pairing key or choose an empty folder.".into(),
            );
        }
        peers.sort_by_key(|b| std::cmp::Reverse(b.time));
        self.others = peers;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pairing_keeps_the_profile_outside_the_shared_tree() {
        let root = tempfile::tempdir().unwrap();
        let local = root.path().join("profile");
        let child = local.join("shared");
        fs::create_dir_all(&child).unwrap();
        for path in [root.path(), &local, &child] {
            assert!(Relay::connect(&local, path.to_owned(), "Test".into(), "").is_err());
        }
        assert!(!local.join("device").exists());
    }
    #[test]
    fn encrypted_rejects_wrong_key_and_damaged_file() {
        let key = random();
        let raw = serde_json::to_vec(&Bundle::capture("foo", "Test", &Session::default())).unwrap();
        let mut data = seal(&key, &raw).unwrap();
        assert!(open(&key, &data).is_ok());
        assert!(open(&random(), &data).is_err());
        data[25] ^= 1;
        assert!(open(&key, &data).is_err());
        assert!(open(&key, &[]).is_err());
    }
    #[test]
    fn paired_devices_merge_once_and_do_not_share_boosts() {
        let (a, b, d) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let mut laptop =
            Relay::connect(a.path(), d.path().to_owned(), "Laptop".into(), "").unwrap();
        let mut first = Session::default();
        first.insert(1, "Link", "https://example.org", 0, false);
        first.boosts.push(Boost {
            host: "example.org".into(),
            profile: 0,
            enabled: true,
            css: "p{}".into(),
        });
        laptop.update(&first).unwrap();
        assert!(Relay::connect(b.path(), d.path().to_owned(), "Other".into(), "").is_err());
        let desktop = Relay::connect(
            b.path(),
            d.path().to_owned(),
            "Desktop".into(),
            &laptop.key(),
        )
        .unwrap();
        let mut second = Session::default();
        assert_eq!(desktop.merge(&mut second, &laptop.device).unwrap(), 1);
        assert_eq!(desktop.merge(&mut second, &laptop.device).unwrap(), 0);
        assert!(second.boosts.is_empty());
        assert!(second.validate());
    }

    #[test]
    fn received_library_filters_legacy_sign_in_links() {
        let mut snapshot = Bundle::capture("test", "Peer", &Session::default());
        snapshot.links[0].url = "https://example.org/?code=TEST_CALLBACK".into();
        snapshot.links[1].url = "http://example.org/help".into();
        let key = random();
        let data = seal(&key, &serde_json::to_vec(&snapshot).unwrap()).unwrap();
        let imported = open(&key, &data).unwrap();
        assert!(
            !imported
                .links
                .iter()
                .any(|l| l.url.contains("TEST_CALLBACK"))
        );
        assert!(
            imported
                .links
                .iter()
                .any(|l| l.url == "https://example.org/help")
        );
    }
    #[test]
    fn snapshots_exclude_transient_parameters() {
        let mut s = Session::default();
        s.insert(
            1,
            "",
            "https://example.org/callback#access_token=DEMO_ONCE",
            0,
            false,
        );
        let snap = Bundle::capture("laptop", "Test", &s);
        assert!(!serde_json::to_string(&snap).unwrap().contains("DEMO_ONCE"));
        assert!(snap.valid());
    }
}
