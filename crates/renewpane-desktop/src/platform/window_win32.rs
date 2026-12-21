use renewpane_core::domain::ids::SafeHttpUrl;

use crate::glass::quality::HardwareSignals;

pub fn open_safe_url(raw: &str) -> Result<(), String> {
    let validated = SafeHttpUrl::parse(raw).map_err(|e| e.to_string())?;
    open_validated_url(&validated)
}

pub fn open_validated_url(url: &SafeHttpUrl) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let verb: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
        let target: Vec<u16> = OsStr::new(url.as_str())
            .encode_wide()
            .chain(Some(0))
            .collect();

        // SAFETY: Null-terminated UTF-16 strings passed to ShellExecuteW with validated http/https URL.
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (result as isize) <= 32 {
            return Err(format!(
                "ShellExecuteW failed with code {}",
                result as isize
            ));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Ok(())
    }
}

pub fn query_hardware_signals() -> HardwareSignals {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_REMOTESESSION};
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        // SAFETY: GetSystemMetrics with SM_REMOTESESSION has no pointer arguments.
        let is_rdp_session = unsafe { GetSystemMetrics(SM_REMOTESESSION) } != 0;

        // SAFETY: SYSTEM_POWER_STATUS is a plain C struct of integers.
        let mut power: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        // SAFETY: Valid mutable pointer to SYSTEM_POWER_STATUS.
        let battery_saver_active =
            unsafe { GetSystemPowerStatus(&mut power) } != 0 && power.SystemStatusFlag == 1;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let reduced_transparency = hkcu
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|k| k.get_value::<u32, _>("EnableTransparency"))
            .map(|v| v == 0)
            .unwrap_or(false);

        let high_contrast = hkcu
            .open_subkey(r"Control Panel\Accessibility\HighContrast")
            .and_then(|k| k.get_value::<String, _>("Flags"))
            .and_then(|s| s.parse::<u32>().map_err(|_| std::io::Error::other("parse")))
            .map(|flags| (flags & 1) != 0)
            .unwrap_or(false);

        HardwareSignals {
            is_software_adapter: false,
            is_rdp_session,
            battery_saver_active,
            reduced_transparency,
            high_contrast,
        }
    }
    #[cfg(not(windows))]
    {
        HardwareSignals::default()
    }
}

pub fn query_reduced_motion() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
        };
        let mut enabled: i32 = 1;
        // SAFETY: Valid pointer to i32 out-param for SPI_GETCLIENTAREAANIMATION.
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut enabled as *mut i32).cast(),
                0,
            )
        };
        ok != 0 && enabled == 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn query_system_is_light() -> bool {
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
            .map(|v| v != 0)
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}
