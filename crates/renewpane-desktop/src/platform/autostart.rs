use renewpane_core::ports::{AutoStartError, AutoStartManager};

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Renewpane";

#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsAutoStart;

impl WindowsAutoStart {
    pub fn migrate_legacy_if_present(&self) {
        let _ = crate::platform::legacy_migration::migrate_legacy_autostart(VALUE_NAME);
    }
}

impl AutoStartManager for WindowsAutoStart {
    fn is_enabled(&self) -> Result<bool, AutoStartError> {
        #[cfg(windows)]
        {
            use winreg::enums::HKEY_CURRENT_USER;
            use winreg::RegKey;
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let Ok(run_key) = hkcu.open_subkey(RUN_SUBKEY) else {
                return Ok(false);
            };
            let val: Result<String, _> = run_key.get_value(VALUE_NAME);
            Ok(val.is_ok())
        }
        #[cfg(not(windows))]
        {
            Ok(false)
        }
    }

    fn set_enabled(&self, enabled: bool) -> Result<(), AutoStartError> {
        #[cfg(windows)]
        {
            use winreg::enums::HKEY_CURRENT_USER;
            use winreg::RegKey;
            let hkcu = RegKey::predef(HKEY_CURRENT_USER);
            let (run_key, _) = hkcu
                .create_subkey(RUN_SUBKEY)
                .map_err(|e| AutoStartError::Registry(e.to_string()))?;

            if enabled {
                let exe =
                    std::env::current_exe().map_err(|e| AutoStartError::Registry(e.to_string()))?;
                let quoted = format!("\"{}\"", exe.display());
                run_key
                    .set_value(VALUE_NAME, &quoted)
                    .map_err(|e| AutoStartError::Registry(e.to_string()))?;
            } else {
                match run_key.delete_value(VALUE_NAME) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(AutoStartError::Registry(e.to_string())),
                }
            }
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let _ = enabled;
            Ok(())
        }
    }
}
