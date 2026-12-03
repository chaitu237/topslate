//! The macOS Keychain.

use std::sync::LazyLock;

use keyring_core::{Entry, Error};

use crate::secret::{Secret, SecretError, SecretStore};

/// Connects the keychain once, the first time a secret is needed.
static STORE_READY: LazyLock<Result<(), String>> = LazyLock::new(|| {
    #[cfg(target_os = "macos")]
    {
        let store =
            apple_native_keyring_store::keychain::Store::new().map_err(|e| e.to_string())?;
        keyring_core::set_default_store(store);
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("only the macOS Keychain is supported in this version".to_string())
    }
});

/// Secrets in the operating system's keychain, under the product's own
/// service name. Each secret's name is its account.
#[derive(Default)]
pub struct KeychainStore;

impl KeychainStore {
    pub fn new() -> KeychainStore {
        KeychainStore
    }

    fn entry(name: &str) -> Result<Entry, SecretError> {
        if let Err(reason) = STORE_READY.as_ref() {
            return Err(SecretError::Unavailable(reason.clone()));
        }
        Entry::new(topslate_brand::KEYCHAIN_SERVICE, name).map_err(convert)
    }
}

impl SecretStore for KeychainStore {
    fn get(&self, name: &str) -> Result<Option<Secret>, SecretError> {
        match Self::entry(name)?.get_password() {
            Ok(value) => Ok(Some(Secret::new(value))),
            Err(Error::NoEntry) => Ok(None),
            Err(e) => Err(convert(e)),
        }
    }

    fn set(&self, name: &str, value: Secret) -> Result<(), SecretError> {
        Self::entry(name)?
            .set_password(value.expose())
            .map_err(convert)
    }

    fn delete(&self, name: &str) -> Result<(), SecretError> {
        match Self::entry(name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(e) => Err(convert(e)),
        }
    }
}

/// The keychain's own messages never contain the secret, so they are safe to pass on.
fn convert(error: Error) -> SecretError {
    match error {
        Error::NoStorageAccess(inner) => SecretError::Denied(inner.to_string()),
        other => SecretError::Unavailable(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::{Secret, SecretStore};

    #[test]
    #[ignore = "touches the real macOS Keychain; run by hand with --ignored"]
    fn keychain_round_trips() {
        let k = KeychainStore::new();
        k.set("phase0-selftest", Secret::new("selftest-value-123".into()))
            .unwrap();
        assert_eq!(
            k.get("phase0-selftest").unwrap().unwrap().expose(),
            "selftest-value-123"
        );
        k.delete("phase0-selftest").unwrap();
        assert!(k.get("phase0-selftest").unwrap().is_none());
        k.delete("phase0-selftest").unwrap();
    }
}
