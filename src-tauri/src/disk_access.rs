//! Full Disk Access on macOS. Without it the system does not let this app – or yt-dlp, which
//! it starts – read the data of other apps: the cookie store of a browser among them
//! (measured 2026-12-02, macOS 27.2: `kTCCServiceSystemPolicyAppDataDetailed does not allow
//! prompting; recording denied`, yt-dlp then says "could not find chrome cookies database").
//! An app cannot request Full Disk Access – the user switches it on in System Settings. So
//! this module only **looks** whether it is there and knows the page to open.
//!
//! Taken over from Files and Folders (`src-tauri/src/disk_access.rs`, same author, MIT).
//!
//! There is no API for the state. The usual probe: open a file only Full Disk Access
//! may read (the TCC databases). Such a probe never raises a prompt.

use serde::Serialize;
use std::io::ErrorKind;
use std::path::Path;

/// What the probe found. Keep in sync with `DiskAccess` in
/// `src/app/core/diskaccess/disk-access.models.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DiskAccess {
    /// Full Disk Access is switched on for this app.
    Granted,
    /// macOS refused the probe: the data of other apps cannot be read.
    Denied,
    /// The probe files are missing or failed in another way – nothing is claimed.
    Unknown,
    /// Not macOS: there is nothing to grant.
    NotNeeded,
}

/// The page "Privacy & Security → Full Disk Access" of System Settings.
pub const SETTINGS_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";

/// Files only Full Disk Access may read, relative to a root (`/` or the home folder).
const PROBE: &str = "Library/Application Support/com.apple.TCC/TCC.db";

/// The verdict from the outcomes of the probes (`None` = opened). Pure.
pub fn judge(outcomes: &[Option<ErrorKind>]) -> DiskAccess {
    if outcomes.iter().any(Option::is_none) {
        DiskAccess::Granted
    } else if outcomes.contains(&Some(ErrorKind::PermissionDenied)) {
        DiskAccess::Denied
    } else {
        DiskAccess::Unknown
    }
}

/// Opens (and reads nothing of) the probe file below each root.
pub fn probe(roots: &[&Path]) -> DiskAccess {
    let outcomes: Vec<Option<ErrorKind>> = roots
        .iter()
        .map(|root| {
            std::fs::File::open(root.join(PROBE))
                .err()
                .map(|e| e.kind())
        })
        .collect();
    judge(&outcomes)
}

/// The state for this app; blocking (two `open` calls).
pub fn status(home: Option<&Path>) -> DiskAccess {
    if !cfg!(target_os = "macos") {
        return DiskAccess::NotNeeded;
    }
    let mut roots = vec![Path::new("/")];
    if let Some(home) = home {
        roots.insert(0, home);
    }
    probe(&roots)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_readable_probe_is_enough() {
        assert_eq!(
            judge(&[Some(ErrorKind::PermissionDenied), None]),
            DiskAccess::Granted
        );
    }

    #[test]
    fn a_refused_probe_means_denied() {
        assert_eq!(
            judge(&[Some(ErrorKind::NotFound), Some(ErrorKind::PermissionDenied)]),
            DiskAccess::Denied
        );
    }

    #[test]
    fn missing_probes_claim_nothing() {
        assert_eq!(judge(&[Some(ErrorKind::NotFound)]), DiskAccess::Unknown);
        assert_eq!(judge(&[]), DiskAccess::Unknown);
    }

    #[test]
    fn the_probe_opens_the_file_below_each_root() {
        let with = tempfile::tempdir().unwrap();
        let without = tempfile::tempdir().unwrap();
        let file = with.path().join(PROBE);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"").unwrap();
        assert_eq!(probe(&[without.path()]), DiskAccess::Unknown);
        assert_eq!(probe(&[without.path(), with.path()]), DiskAccess::Granted);
    }

    #[test]
    fn other_systems_need_nothing() {
        if !cfg!(target_os = "macos") {
            assert_eq!(status(None), DiskAccess::NotNeeded);
        }
    }

    #[test]
    fn the_settings_page_is_a_fixed_system_url() {
        assert!(SETTINGS_URL.starts_with("x-apple.systempreferences:"));
    }

    #[test]
    fn the_dto_is_camel_case() {
        assert_eq!(
            serde_json::to_string(&DiskAccess::NotNeeded).unwrap(),
            "\"notNeeded\""
        );
    }
}
