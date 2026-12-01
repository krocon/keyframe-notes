//! The API key of an AI provider: only in the keychain of the system. Never in a file, an
//! event or a log – and never back in the window once it was sent: [`Secret`] has no
//! `Serialize`, hides its text in `Debug` and is wiped when it is dropped.
//! Taken from Files and Folders (`secret.rs`, `remote/credentials.rs`).

use crate::error::{AppError, AppErrorCode};
use serde::{Deserialize, Deserializer};
use zeroize::Zeroizing;

pub const SERVICE: &str = "io.github.krocon.keyframenotes";
pub const MAX_KEY_CHARS: usize = 512;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    pub fn new(text: impl Into<String>) -> Self {
        Secret(Zeroizing::new(text.into()))
    }

    /// The secret itself – only for the header of a request.
    pub fn expose(&self) -> &str {
        self.0.as_str()
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(***)")
    }
}

impl<'de> Deserialize<'de> for Secret {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = Zeroizing::new(String::deserialize(d)?);
        if text.chars().count() > MAX_KEY_CHARS {
            return Err(serde::de::Error::custom("key too long"));
        }
        Ok(Secret(text))
    }
}

/// A key as a provider gives it out: one word without blanks or control characters.
pub fn valid_key(key: &Secret) -> bool {
    let k = key.expose();
    !k.is_empty() && k.chars().count() <= MAX_KEY_CHARS && k.chars().all(|c| c.is_ascii_graphic())
}

fn unavailable(message: impl Into<String>) -> AppError {
    AppError::new(AppErrorCode::KeychainUnavailable, message, None)
}

/// Where keys are kept. `account` is a fixed name such as `ai:anthropic`.
pub trait KeyStore: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<Secret>, AppError>;
    fn set(&self, account: &str, key: &Secret) -> Result<(), AppError>;
    fn delete(&self, account: &str) -> Result<(), AppError>;
}

#[cfg(target_os = "macos")]
fn native_store() -> Result<std::sync::Arc<keyring_core::CredentialStore>, String> {
    apple_native_keyring_store::keychain::Store::new()
        .map(|s| s as std::sync::Arc<keyring_core::CredentialStore>)
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
fn native_store() -> Result<std::sync::Arc<keyring_core::CredentialStore>, String> {
    windows_native_keyring_store::Store::new()
        .map(|s| s as std::sync::Arc<keyring_core::CredentialStore>)
        .map_err(|e| e.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn native_store() -> Result<std::sync::Arc<keyring_core::CredentialStore>, String> {
    dbus_secret_service_keyring_store::Store::new()
        .map(|s| s as std::sync::Arc<keyring_core::CredentialStore>)
        .map_err(|e| e.to_string())
}

/// The keychain of this system through `keyring-core`.
pub struct Keychain {
    ready: Result<(), String>,
}

impl Keychain {
    /// Sets the keychain up once; a failure makes it unavailable (every call says so).
    pub fn new() -> Self {
        Keychain {
            ready: native_store().map(keyring_core::set_default_store),
        }
    }

    fn entry(&self, account: &str) -> Result<keyring_core::Entry, AppError> {
        self.ready.clone().map_err(unavailable)?;
        keyring_core::Entry::new(SERVICE, account).map_err(|e| unavailable(e.to_string()))
    }
}

impl Default for Keychain {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyStore for Keychain {
    fn get(&self, account: &str) -> Result<Option<Secret>, AppError> {
        match self.entry(account)?.get_password() {
            Ok(text) => Ok(Some(Secret::new(Zeroizing::new(text).as_str()))),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(unavailable(e.to_string())),
        }
    }

    fn set(&self, account: &str, key: &Secret) -> Result<(), AppError> {
        self.entry(account)?
            .set_password(key.expose())
            .map_err(|e| unavailable(e.to_string()))
    }

    fn delete(&self, account: &str) -> Result<(), AppError> {
        match self.entry(account)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(unavailable(e.to_string())),
        }
    }
}

/// A keychain in memory, for tests.
#[derive(Default)]
pub struct MemoryKeys {
    pub broken: bool,
    keys: std::sync::Mutex<std::collections::HashMap<String, Secret>>,
}

impl MemoryKeys {
    /// A keychain that cannot be used.
    pub fn broken() -> Self {
        MemoryKeys {
            broken: true,
            ..MemoryKeys::default()
        }
    }
}

impl KeyStore for MemoryKeys {
    fn get(&self, account: &str) -> Result<Option<Secret>, AppError> {
        if self.broken {
            return Err(unavailable("no keychain"));
        }
        Ok(self.keys.lock().unwrap().get(account).cloned())
    }

    fn set(&self, account: &str, key: &Secret) -> Result<(), AppError> {
        if self.broken {
            return Err(unavailable("no keychain"));
        }
        self.keys
            .lock()
            .unwrap()
            .insert(account.to_string(), key.clone());
        Ok(())
    }

    fn delete(&self, account: &str) -> Result<(), AppError> {
        if self.broken {
            return Err(unavailable("no keychain"));
        }
        self.keys.lock().unwrap().remove(account);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_never_shows_itself() {
        let s = Secret::new("sk-ant-geheim");
        assert_eq!(format!("{s:?}"), "Secret(***)");
        assert_eq!(s.expose(), "sk-ant-geheim");
        let from_json: Secret = serde_json::from_str("\"sk-1\"").unwrap();
        assert_eq!(from_json.expose(), "sk-1");
        let long = format!("\"{}\"", "a".repeat(MAX_KEY_CHARS + 1));
        assert!(serde_json::from_str::<Secret>(&long).is_err());
    }

    #[test]
    fn a_key_is_one_word() {
        assert!(valid_key(&Secret::new("sk-ant-api03-AbC_123")));
        for bad in ["", "a b", "a\nb", "schlüssel", "a\u{0000}"] {
            assert!(!valid_key(&Secret::new(bad)), "{bad:?}");
        }
    }

    #[test]
    fn keys_in_memory() {
        let k = MemoryKeys::default();
        assert_eq!(k.get("ai:anthropic").unwrap(), None);
        k.set("ai:anthropic", &Secret::new("x")).unwrap();
        assert_eq!(k.get("ai:anthropic").unwrap().unwrap().expose(), "x");
        k.delete("ai:anthropic").unwrap();
        k.delete("ai:anthropic").unwrap();
        assert_eq!(k.get("ai:anthropic").unwrap(), None);
        let broken = MemoryKeys::broken();
        assert_eq!(
            broken.get("x").unwrap_err().code,
            AppErrorCode::KeychainUnavailable
        );
    }
}
