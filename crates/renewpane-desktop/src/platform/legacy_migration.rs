use renewpane_core::ports::AutoStartError;

pub const LEGACY_AUTOSTART_VALUE_NAME: &str = "SubRadar";

pub trait AutoStartRegistryStore {
    fn get_value(&self, name: &str) -> Result<Option<String>, AutoStartError>;
    fn set_value(&mut self, name: &str, value: &str) -> Result<(), AutoStartError>;
    fn delete_value(&mut self, name: &str) -> Result<(), AutoStartError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutostartMigrationOutcome {
    Migrated,
    AlreadyConfigured,
    NoLegacyEntry,
}

/// Migrates a legacy `SubRadar` HKCU Run autostart entry to `Renewpane` pointing to
/// `current_exe_quoted`, without overwriting an existing `Renewpane` entry.
pub fn migrate_legacy_autostart_with<S: AutoStartRegistryStore>(
    store: &mut S,
    new_value_name: &str,
    current_exe_quoted: &str,
) -> Result<AutostartMigrationOutcome, AutoStartError> {
    if store.get_value(new_value_name)?.is_some() {
        return Ok(AutostartMigrationOutcome::AlreadyConfigured);
    }
    let Some(_legacy_val) = store.get_value(LEGACY_AUTOSTART_VALUE_NAME)? else {
        return Ok(AutostartMigrationOutcome::NoLegacyEntry);
    };

    store.set_value(new_value_name, current_exe_quoted)?;
    let _ = store.delete_value(LEGACY_AUTOSTART_VALUE_NAME);
    Ok(AutostartMigrationOutcome::Migrated)
}

#[cfg(windows)]
struct WinRegRunStore {
    run_key: winreg::RegKey,
}

#[cfg(windows)]
impl WinRegRunStore {
    fn open_hkcu_run() -> Result<Self, AutoStartError> {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (run_key, _) = hkcu
            .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
            .map_err(|e| AutoStartError::Registry(e.to_string()))?;
        Ok(Self { run_key })
    }
}

#[cfg(windows)]
impl AutoStartRegistryStore for WinRegRunStore {
    fn get_value(&self, name: &str) -> Result<Option<String>, AutoStartError> {
        match self.run_key.get_value::<String, _>(name) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AutoStartError::Registry(e.to_string())),
        }
    }

    fn set_value(&mut self, name: &str, value: &str) -> Result<(), AutoStartError> {
        self.run_key
            .set_value(name, &value)
            .map_err(|e| AutoStartError::Registry(e.to_string()))
    }

    fn delete_value(&mut self, name: &str) -> Result<(), AutoStartError> {
        match self.run_key.delete_value(name) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(AutoStartError::Registry(e.to_string())),
        }
    }
}

pub fn migrate_legacy_autostart(
    new_value_name: &str,
) -> Result<AutostartMigrationOutcome, AutoStartError> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| AutoStartError::Registry(e.to_string()))?;
        let quoted = format!("\"{}\"", exe.display());
        let mut store = WinRegRunStore::open_hkcu_run()?;
        migrate_legacy_autostart_with(&mut store, new_value_name, &quoted)
    }
    #[cfg(not(windows))]
    {
        let _ = new_value_name;
        Ok(AutostartMigrationOutcome::NoLegacyEntry)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[derive(Default)]
    struct MockRunStore {
        entries: BTreeMap<String, String>,
    }

    impl AutoStartRegistryStore for MockRunStore {
        fn get_value(&self, name: &str) -> Result<Option<String>, AutoStartError> {
            Ok(self.entries.get(name).cloned())
        }

        fn set_value(&mut self, name: &str, value: &str) -> Result<(), AutoStartError> {
            self.entries.insert(name.to_string(), value.to_string());
            Ok(())
        }

        fn delete_value(&mut self, name: &str) -> Result<(), AutoStartError> {
            self.entries.remove(name);
            Ok(())
        }
    }

    #[test]
    fn migrates_legacy_subradar_autostart_to_renewpane_exe() {
        let mut store = MockRunStore::default();
        store.entries.insert(
            LEGACY_AUTOSTART_VALUE_NAME.to_string(),
            "\"C:\\Apps\\SubRadar.exe\"".to_string(),
        );

        let outcome =
            migrate_legacy_autostart_with(&mut store, "Renewpane", "\"C:\\Apps\\Renewpane.exe\"")
                .unwrap();

        assert_eq!(outcome, AutostartMigrationOutcome::Migrated);
        assert_eq!(
            store.entries.get("Renewpane").map(String::as_str),
            Some("\"C:\\Apps\\Renewpane.exe\"")
        );
        assert!(!store.entries.contains_key(LEGACY_AUTOSTART_VALUE_NAME));
    }

    #[test]
    fn does_not_overwrite_existing_renewpane_autostart_entry() {
        let mut store = MockRunStore::default();
        store.entries.insert(
            "Renewpane".to_string(),
            "\"C:\\Custom\\Renewpane.exe\"".to_string(),
        );
        store.entries.insert(
            LEGACY_AUTOSTART_VALUE_NAME.to_string(),
            "\"C:\\Old\\SubRadar.exe\"".to_string(),
        );

        let outcome =
            migrate_legacy_autostart_with(&mut store, "Renewpane", "\"C:\\New\\Renewpane.exe\"")
                .unwrap();

        assert_eq!(outcome, AutostartMigrationOutcome::AlreadyConfigured);
        assert_eq!(
            store.entries.get("Renewpane").map(String::as_str),
            Some("\"C:\\Custom\\Renewpane.exe\"")
        );
    }

    #[test]
    fn returns_no_legacy_entry_when_run_key_absent() {
        let mut store = MockRunStore::default();
        let outcome =
            migrate_legacy_autostart_with(&mut store, "Renewpane", "\"C:\\Apps\\Renewpane.exe\"")
                .unwrap();
        assert_eq!(outcome, AutostartMigrationOutcome::NoLegacyEntry);
        assert!(store.entries.is_empty());
    }
}
