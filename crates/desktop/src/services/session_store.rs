//! The saved session of a profile: which server, account and workspace, and the session token.
//!
//! The app bundle keeps the token in the macOS Keychain and the rest in `session.json`; other
//! builds (unsigned development binaries would make the system ask for permission after every
//! rebuild), tests and harness runs keep everything in `session.json`, readable by its owner only.
//! The last server signed in to is remembered separately, so it survives signing out.
//! Owns: `Saved`, `SessionStore`, `Secrets`. Not allowed: gpui, network.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// What signing in leaves behind.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub server: String,
    /// Empty in `session.json` when the token is held by `Secrets`.
    #[serde(default)]
    pub token: String,
    pub account_id: Uuid,
    pub workspace_id: Uuid,
}

/// A place for secrets other than a file: the system keychain, or a stand-in in tests.
pub trait Secrets {
    fn get(&self, key: &str) -> Option<String>;
    fn set(&self, key: &str, value: &str) -> Result<(), String>;
    fn delete(&self, key: &str);
}

/// The macOS login keychain.
#[cfg(target_os = "macos")]
struct Keychain;

#[cfg(target_os = "macos")]
const KEYCHAIN_SERVICE: &str = "dev.tracklet.desktop.session";

#[cfg(target_os = "macos")]
impl Secrets for Keychain {
    fn get(&self, key: &str) -> Option<String> {
        let b = security_framework::passwords::get_generic_password(KEYCHAIN_SERVICE, key).ok()?;
        String::from_utf8(b).ok()
    }
    fn set(&self, key: &str, value: &str) -> Result<(), String> {
        security_framework::passwords::set_generic_password(KEYCHAIN_SERVICE, key, value.as_bytes())
            .map_err(|e| e.to_string())
    }
    fn delete(&self, key: &str) {
        // Missing already is as good as deleted.
        let _ = security_framework::passwords::delete_generic_password(KEYCHAIN_SERVICE, key);
    }
}

/// The keychain of a real run of the app bundle, else nothing.
fn system_secrets() -> Option<Box<dyn Secrets>> {
    #[cfg(target_os = "macos")]
    if !cfg!(test) && !crate::cli::harness_run() && super::bundle::is_bundled() {
        return Some(Box::new(Keychain));
    }
    None
}

/// The session files of one profile.
pub struct SessionStore {
    dir: PathBuf,
    profile: String,
    secrets: Option<Box<dyn Secrets>>,
}

impl SessionStore {
    /// The store of this run's profile (`None`: no configuration directory).
    pub fn open(profile: &str) -> Option<SessionStore> {
        let dir = super::paths::config_root()?.join(profile);
        Some(SessionStore::at(dir, profile, system_secrets()))
    }

    pub fn at(dir: PathBuf, profile: &str, secrets: Option<Box<dyn Secrets>>) -> SessionStore {
        SessionStore {
            dir,
            profile: profile.to_string(),
            secrets,
        }
    }

    fn session_file(&self) -> PathBuf {
        self.dir.join("session.json")
    }

    fn server_file(&self) -> PathBuf {
        self.dir.join("server")
    }

    fn key(&self, server: &str) -> String {
        format!("{}@{server}", self.profile)
    }

    fn read_file(&self) -> Option<Saved> {
        serde_json::from_slice(&crate::platform::fs::read(self.session_file()).ok()?).ok()
    }

    /// The saved session, with its token.
    pub fn load(&self) -> Option<Saved> {
        let mut saved = self.read_file()?;
        if saved.token.is_empty() {
            saved.token = self.secrets.as_ref()?.get(&self.key(&saved.server))?;
        }
        Some(saved)
    }

    /// Save `session`; the token goes to the keychain when there is one that takes it.
    pub fn save(&self, session: &Saved) -> std::io::Result<()> {
        // A session of another server leaves nothing behind.
        if let (Some(old), Some(secrets)) = (self.read_file(), &self.secrets)
            && old.server != session.server
        {
            secrets.delete(&self.key(&old.server));
        }
        let mut on_disk = session.clone();
        if let Some(secrets) = &self.secrets {
            match secrets.set(&self.key(&session.server), &session.token) {
                Ok(()) => on_disk.token.clear(),
                Err(e) => eprintln!("keychain unavailable, keeping the session in a file: {e}"),
            }
        }
        let bytes = serde_json::to_vec(&on_disk).map_err(std::io::Error::other)?;
        write_private(&self.session_file(), &bytes)?;
        self.remember_server(&session.server);
        Ok(())
    }

    /// Forget the session (the server stays remembered).
    pub fn clear(&self) {
        if let (Some(old), Some(secrets)) = (self.read_file(), &self.secrets) {
            secrets.delete(&self.key(&old.server));
        }
        let _ = crate::platform::fs::remove_file(self.session_file());
    }

    pub fn remember_server(&self, server: &str) {
        let _ = write_private(&self.server_file(), server.as_bytes());
    }

    /// The server last signed in to.
    pub fn last_server(&self) -> Option<String> {
        let s = crate::platform::fs::read_to_string(self.server_file()).ok()?;
        Some(s.trim().to_string()).filter(|s| !s.is_empty())
    }
}

/// `localStorage` belongs to this site alone and replaces an entry at once.
#[cfg(target_family = "wasm")]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    crate::platform::fs::write(path, bytes)
}

/// Write through a temporary file that only its owner can ever read.
#[cfg(not(target_family = "wasm"))]
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let dir = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    crate::platform::fs::create_dir_all(dir)?;
    let tmp = path.with_extension("tmp");
    let _ = crate::platform::fs::remove_file(&tmp);
    let mut options = crate::platform::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    crate::platform::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use parking_lot::Mutex;
    use std::collections::HashMap;
    use std::sync::Arc;

    /// A keychain in memory; `broken` refuses writes.
    #[derive(Clone, Default)]
    struct Mock {
        items: Arc<Mutex<HashMap<String, String>>>,
        broken: bool,
    }

    impl Secrets for Mock {
        fn get(&self, key: &str) -> Option<String> {
            self.items.lock().get(key).cloned()
        }
        fn set(&self, key: &str, value: &str) -> Result<(), String> {
            if self.broken {
                return Err("locked".into());
            }
            self.items.lock().insert(key.into(), value.into());
            Ok(())
        }
        fn delete(&self, key: &str) {
            self.items.lock().remove(key);
        }
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "tracklet-session-test-{}-{name}",
            std::process::id()
        ));
        let _ = crate::platform::fs::remove_dir_all(&d);
        d
    }

    fn saved(server: &str) -> Saved {
        Saved {
            server: server.into(),
            token: "sess_secret".into(),
            account_id: Uuid::from_u128(1),
            workspace_id: Uuid::from_u128(2),
        }
    }

    fn file(d: &Path) -> String {
        crate::platform::fs::read_to_string(d.join("session.json")).unwrap()
    }

    #[test]
    fn the_token_lives_in_the_keychain_when_there_is_one() {
        let d = dir("keychain");
        let mock = Mock::default();
        let store = SessionStore::at(d.clone(), "default", Some(Box::new(mock.clone())));
        store.save(&saved("https://a.example")).unwrap();
        assert!(!file(&d).contains("sess_secret"));
        assert_eq!(store.load(), Some(saved("https://a.example")));
        assert_eq!(mock.items.lock().len(), 1);
        // Another server replaces the item; signing out removes it.
        store.save(&saved("https://b.example")).unwrap();
        let keys: Vec<String> = mock.items.lock().keys().cloned().collect();
        assert_eq!(keys, ["default@https://b.example"]);
        store.clear();
        assert!(mock.items.lock().is_empty());
        assert_eq!(store.load(), None);
        assert_eq!(store.last_server().as_deref(), Some("https://b.example"));
        let _ = crate::platform::fs::remove_dir_all(d);
    }

    #[test]
    fn without_a_keychain_the_file_is_private_and_an_old_one_is_tightened() {
        let d = dir("file");
        crate::platform::fs::create_dir_all(&d).unwrap();
        // A session written by an earlier build: world readable, token inside.
        crate::platform::fs::write(
            d.join("session.json"),
            serde_json::to_vec(&saved("http://localhost:8080")).unwrap(),
        )
        .unwrap();
        let store = SessionStore::at(d.clone(), "default", None);
        let old = store.load().expect("old sessions still load");
        store.save(&old).unwrap();
        assert!(file(&d).contains("sess_secret"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = crate::platform::fs::metadata(d.join("session.json"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        store.clear();
        assert_eq!(store.load(), None);
        let _ = crate::platform::fs::remove_dir_all(d);
    }

    #[test]
    fn a_file_session_moves_into_the_keychain_and_a_locked_one_falls_back() {
        let d = dir("move");
        SessionStore::at(d.clone(), "p", None)
            .save(&saved("https://a.example"))
            .unwrap();
        let mock = Mock::default();
        let store = SessionStore::at(d.clone(), "p", Some(Box::new(mock.clone())));
        let s = store.load().unwrap();
        store.save(&s).unwrap();
        assert!(!file(&d).contains("sess_secret"));
        assert_eq!(store.load(), Some(s.clone()));
        let locked = SessionStore::at(
            d.clone(),
            "p",
            Some(Box::new(Mock {
                broken: true,
                ..Mock::default()
            })),
        );
        locked.save(&s).unwrap();
        assert!(file(&d).contains("sess_secret"));
        assert_eq!(locked.load(), Some(s));
        let _ = crate::platform::fs::remove_dir_all(d);
    }

    #[test]
    fn tests_never_reach_the_system_keychain() {
        assert!(system_secrets().is_none());
    }
}
