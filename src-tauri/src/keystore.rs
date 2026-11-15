//! Database key storage in the operating system's credential store
//! (macOS Keychain, Windows Credential Manager). The key is never written to disk by Stella.

use stella_db::DbKey;

const SERVICE: &str = "in.stella.desktop";
const ACCOUNT: &str = "database-key-v1";

#[derive(Debug)]
pub enum KeyError {
    /// No key stored. Fine for a new installation; fatal if a database already exists.
    Missing,
    Store(String),
}

impl std::fmt::Display for KeyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeyError::Missing => f.write_str("no key stored"),
            KeyError::Store(e) => write!(f, "credential store error: {e}"),
        }
    }
}

fn init_store() -> Result<(), KeyError> {
    static INIT: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    INIT.get_or_init(|| {
        #[cfg(target_os = "macos")]
        let store = apple_native_keyring_store::keychain::Store::new().map_err(|e| e.to_string())?;
        #[cfg(target_os = "windows")]
        let store = windows_native_keyring_store::Store::new().map_err(|e| e.to_string())?;
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            keyring_core::set_default_store(store);
            Ok(())
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        Err("Stella supports Windows and macOS".to_string())
    })
    .clone()
    .map_err(KeyError::Store)
}

fn entry() -> Result<keyring_core::Entry, KeyError> {
    init_store()?;
    keyring_core::Entry::new(SERVICE, ACCOUNT).map_err(|e| KeyError::Store(e.to_string()))
}

pub fn load() -> Result<DbKey, KeyError> {
    match entry()?.get_password() {
        Ok(hex) => DbKey::from_hex(&hex).map_err(|_| KeyError::Store("stored key is malformed".into())),
        Err(keyring_core::Error::NoEntry) => Err(KeyError::Missing),
        Err(e) => Err(KeyError::Store(e.to_string())),
    }
}

pub fn create() -> Result<DbKey, KeyError> {
    let key = DbKey::generate().map_err(|e| KeyError::Store(e.to_string()))?;
    entry()?.set_password(&key.to_hex()).map_err(|e| KeyError::Store(e.to_string()))?;
    Ok(key)
}
