//! System credential slots have persistent identifiers, independent of the UI language.
//! Write the new namespace. Look up the same legacy slot only on NoEntry (never on a
//! denied/locked vault); do not enumerate or export secrets during a brand upgrade.
use keyring::{Entry as SystemEntry, Error, Result};

pub(crate) struct Entry {
    current: SystemEntry,
    legacy_service: String,
    slot: String,
}
impl Entry {
    pub(crate) fn new(service: &str, slot: &str) -> Result<Self> {
        let suffix = service
            .strip_prefix("Qiyu.")
            .ok_or_else(|| Error::Invalid("service".into(), "not a Qiyu service".into()))?;
        Ok(Self {
            current: SystemEntry::new(service, slot)?,
            legacy_service: format!("Jarvis.{suffix}"),
            slot: slot.into(),
        })
    }
    fn legacy(&self) -> Result<SystemEntry> {
        SystemEntry::new(&self.legacy_service, &self.slot)
    }
    pub(crate) fn get_password(&self) -> Result<String> {
        match self.current.get_password() {
            Err(Error::NoEntry) => self.legacy()?.get_password(),
            other => other,
        }
    }
    pub(crate) fn set_password(&self, value: &str) -> Result<()> {
        self.current.set_password(value)
    }
    pub(crate) fn delete_credential(&self) -> Result<()> {
        // Remove the fallback first so deleting a newly saved password cannot resurrect its predecessor.
        match self.legacy()?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => (),
            Err(e) => return Err(e),
        }
        match self.current.delete_credential() {
            Err(Error::NoEntry) => Ok(()),
            result => result,
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn a_legacy_slot_is_read_only_until_explicitly_replaced_or_forgotten() {
        // No enumeration: use a new random identity, never a live account.
        let tmp = tempfile::tempdir().unwrap();
        let slot = tmp.path().file_name().unwrap().to_str().unwrap();
        let old = SystemEntry::new("Jarvis.BrandTest", slot).unwrap();
        let current = SystemEntry::new("Qiyu.BrandTest", slot).unwrap();
        let entry = Entry::new("Qiyu.BrandTest", slot).unwrap();
        struct Cleanup<'a>(&'a Entry);
        impl Drop for Cleanup<'_> {
            fn drop(&mut self) {
                let _ = self.0.delete_credential();
            }
        }
        let _guard = Cleanup(&entry);
        old.set_password("old fixture").unwrap();
        assert_eq!(entry.get_password().unwrap(), "old fixture");
        assert!(matches!(current.get_password(), Err(Error::NoEntry)));
        entry.set_password("new fixture").unwrap();
        assert_eq!(entry.get_password().unwrap(), "new fixture");
        entry.delete_credential().unwrap();
        assert!(matches!(old.get_password(), Err(Error::NoEntry)));
        assert!(matches!(entry.get_password(), Err(Error::NoEntry)));
    }
}
