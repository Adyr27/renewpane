use std::ffi::OsString;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use renewpane_core::net::updater::{SemVer, UpdateError};

pub fn sibling_old_path(exe_path: &Path) -> PathBuf {
    let mut os: OsString = exe_path.as_os_str().to_os_string();
    os.push(".old");
    PathBuf::from(os)
}

pub fn staging_path_for_current_exe(version: SemVer) -> Result<PathBuf, String> {
    let current = std::env::current_exe().map_err(|e| format!("cannot locate app file: {e}"))?;
    let dir = current
        .parent()
        .ok_or_else(|| "cannot resolve app folder".to_string())?;
    Ok(dir.join(format!(".Renewpane-update-{version}.tmp")))
}

pub fn check_exe_dir_writable() -> Result<(), String> {
    let current = std::env::current_exe().map_err(|e| format!("cannot locate app file: {e}"))?;
    let dir = current
        .parent()
        .ok_or_else(|| "cannot resolve app folder".to_string())?;
    let probe = dir.join(".Renewpane-write-probe.tmp");
    let _ = std::fs::remove_file(&probe);
    match OpenOptions::new().write(true).create_new(true).open(&probe) {
        Ok(file) => {
            drop(file);
            let _ = std::fs::remove_file(&probe);
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::PermissionDenied => Err(
            "Renewpane is inside a protected folder and cannot update itself here. Download the new version from GitHub instead."
                .to_string(),
        ),
        Err(err) => Err(format!("Cannot write to app folder: {err}")),
    }
}

/// Atomically moves `target_exe` to `<target_exe>.old` and promotes `staged_tmp` into `target_exe`.
/// On promotion failure, rolls `<target_exe>.old` back to `target_exe` and deletes `staged_tmp`.
pub fn swap_staged_binary_with_rollback(
    target_exe: &Path,
    staged_tmp: &Path,
) -> Result<PathBuf, String> {
    swap_staged_binary_with_fn(target_exe, staged_tmp, |from, to| std::fs::rename(from, to))
}

fn swap_staged_binary_with_fn<F>(
    target_exe: &Path,
    staged_tmp: &Path,
    mut rename_fn: F,
) -> Result<PathBuf, String>
where
    F: FnMut(&Path, &Path) -> std::io::Result<()>,
{
    if !staged_tmp.is_file() {
        return Err("Update file is missing before install.".to_string());
    }
    if !target_exe.is_file() {
        return Err("Current app file is missing.".to_string());
    }

    let backup_exe = sibling_old_path(target_exe);
    if backup_exe.exists() {
        let _ = std::fs::remove_file(&backup_exe);
    }

    if let Err(err) = rename_fn(target_exe, &backup_exe) {
        let _ = std::fs::remove_file(staged_tmp);
        return Err(format!("Could not prepare update swap: {err}"));
    }

    if let Err(err) = rename_fn(staged_tmp, target_exe) {
        let _ = rename_fn(&backup_exe, target_exe);
        let _ = std::fs::remove_file(staged_tmp);
        return Err(format!("Could not install new version: {err}"));
    }

    Ok(backup_exe)
}

pub fn apply_verified_update_and_restart(staged_tmp: &Path) -> Result<(), String> {
    let current_exe =
        std::env::current_exe().map_err(|e| format!("cannot locate app file: {e}"))?;
    let backup_exe = swap_staged_binary_with_rollback(&current_exe, staged_tmp)?;

    // Direct CreateProcessW relaunch with zero shell / cmd / PowerShell involvement.
    if let Err(err) = Command::new(&current_exe).spawn() {
        let _ = std::fs::remove_file(&current_exe);
        let _ = std::fs::rename(&backup_exe, &current_exe);
        return Err(format!("Could not restart updated app: {err}"));
    }

    Ok(())
}

pub fn cleanup_old_files_in_dir(current_exe: &Path) {
    if let Some(dir) = current_exe.parent() {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    let is_stale_tmp = (name.starts_with(".Renewpane-update-")
                        && name.ends_with(".tmp"))
                        || name == ".Renewpane-write-probe.tmp";
                    if is_stale_tmp {
                        let _ = std::fs::remove_file(&path);
                    }
                }
            }
        }
    }

    let old_path = sibling_old_path(current_exe);
    if !old_path.exists() {
        return;
    }

    for attempt in 0..10 {
        match std::fs::remove_file(&old_path) {
            Ok(()) => break,
            Err(_) if attempt < 9 => {
                std::thread::sleep(Duration::from_millis(250));
            }
            Err(_) => break,
        }
    }
}

/// Deterministic zero-CLI-argument boot cleanup for any `.old` or stale `.tmp` files left by an update.
pub fn spawn_old_exe_cleanup_on_boot() {
    let Ok(current_exe) = std::env::current_exe() else {
        return;
    };
    let old_path = sibling_old_path(&current_exe);
    let has_stale_tmp = current_exe
        .parent()
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .map(|entries| {
            entries.flatten().any(|e| {
                e.file_name().to_str().is_some_and(|n| {
                    n.starts_with(".Renewpane-update-") || n == ".Renewpane-write-probe.tmp"
                })
            })
        })
        .unwrap_or(false);

    if old_path.exists() || has_stale_tmp {
        std::thread::spawn(move || {
            cleanup_old_files_in_dir(&current_exe);
        });
    }
}

pub fn friendly_update_error(err: &UpdateError) -> String {
    match err {
        UpdateError::OfflineBlocked => {
            "Offline Mode is on. Turn it off in Settings to check for updates.".to_string()
        }
        UpdateError::ChecksumMismatch { .. } | UpdateError::InvalidChecksums { .. } => {
            "The update file did not pass our safety check, so nothing was changed. Please try again later."
                .to_string()
        }
        UpdateError::InvalidExecutableHeader | UpdateError::BinaryTooLarge { .. } => {
            "The downloaded update file looked incomplete. Nothing was changed.".to_string()
        }
        UpdateError::MissingAsset(_) | UpdateError::InvalidRelease(_) => {
            "This release does not have an automatic Windows download yet. You can check GitHub directly."
                .to_string()
        }
        UpdateError::Network(_) => {
            "Could not reach GitHub right now. Check your internet connection and try again."
                .to_string()
        }
        UpdateError::Io(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            "Renewpane does not have permission to write in its folder. Move Renewpane.exe to a normal folder like Desktop or Downloads."
                .to_string()
        }
        UpdateError::Io(e) => format!("Could not save update file: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn desktop_exe_swap_rollback_and_unicode_space_path() {
        let root =
            std::env::temp_dir().join(format!("renewpane_update_test_{}", uuid::Uuid::new_v4()));
        let unicode_dir = root.join("Temp Renewpane 日本語");
        fs::create_dir_all(&unicode_dir).unwrap();

        let target_exe = unicode_dir.join("My Renewpane.exe");
        let staged_tmp = unicode_dir.join(".Renewpane-update-1.1.0.tmp");
        let unrelated = unicode_dir.join("notes.txt");

        fs::write(&target_exe, b"OLD_BINARY_BYTES").unwrap();
        fs::write(&staged_tmp, b"NEW_BINARY_BYTES").unwrap();
        fs::write(&unrelated, b"keep me").unwrap();

        // 1. Successful swap creates `.old` backup and promotes `.tmp`
        let old_path = swap_staged_binary_with_rollback(&target_exe, &staged_tmp).unwrap();
        assert_eq!(old_path, unicode_dir.join("My Renewpane.exe.old"));
        assert_eq!(fs::read(&target_exe).unwrap(), b"NEW_BINARY_BYTES");
        assert_eq!(fs::read(&old_path).unwrap(), b"OLD_BINARY_BYTES");
        assert!(!staged_tmp.exists());

        // 2. Cleanup removes `.old` and stale `.tmp` files while leaving user files untouched
        let stale_tmp = unicode_dir.join(".Renewpane-update-1.0.9.tmp");
        fs::write(&stale_tmp, b"stale").unwrap();
        cleanup_old_files_in_dir(&target_exe);
        assert!(!old_path.exists());
        assert!(!stale_tmp.exists());
        assert!(unrelated.exists());

        // 3. Simulated promotion failure rolls back `.old` -> target exe cleanly:
        let rollback_tmp = unicode_dir.join(".Renewpane-update-rollback.tmp");
        fs::write(&rollback_tmp, b"BAD_NEW_BYTES").unwrap();
        let mut step = 0usize;
        let err = swap_staged_binary_with_fn(&target_exe, &rollback_tmp, |from, to| {
            step += 1;
            if step == 2 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "simulated promote failure",
                ));
            }
            fs::rename(from, to)
        })
        .unwrap_err();
        assert!(err.contains("Could not install new version"));
        assert_eq!(fs::read(&target_exe).unwrap(), b"NEW_BINARY_BYTES");
        assert!(!old_path.exists());
        assert!(!rollback_tmp.exists());

        let _ = fs::remove_dir_all(&root);
    }
}
