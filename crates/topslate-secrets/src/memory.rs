//! A secret store that lives in memory, for tests.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::secret::{Secret, SecretError, SecretStore};

#[derive(Default)]
pub struct MemoryStore {
    values: Mutex<HashMap<String, String>>,
}

impl MemoryStore {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, String>>, SecretError> {
        self.values
            .lock()
            .map_err(|_| SecretError::Unavailable("the store is poisoned".into()))
    }
}

impl SecretStore for MemoryStore {
    fn get(&self, name: &str) -> Result<Option<Secret>, SecretError> {
        Ok(self.lock()?.get(name).cloned().map(Secret::new))
    }

    fn set(&self, name: &str, value: Secret) -> Result<(), SecretError> {
        self.lock()?
            .insert(name.to_string(), value.expose().to_string());
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), SecretError> {
        self.lock()?.remove(name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret::{Secret, SecretStore};

    #[test]
    fn memory_store_round_trips() {
        let m = MemoryStore::default();
        assert!(m.get("gemini").unwrap().is_none());
        m.set("gemini", Secret::new("value-12345".into())).unwrap();
        assert_eq!(m.get("gemini").unwrap().unwrap().expose(), "value-12345");
        m.delete("gemini").unwrap();
        m.delete("gemini").unwrap();
        assert!(m.get("gemini").unwrap().is_none());
    }
}
