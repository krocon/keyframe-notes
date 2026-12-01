//! The `PATH` used to look for the tools. An app started from the Finder (or some desktop
//! menus) has a minimal `PATH`, so the usual places for programs are put in front of it:
//! standard places (only existing folders) > the app's own `PATH`.
//!
//! Taken from Files and Folders (`shell/env.rs`: `merge_path`, `fallback_dirs`,
//! `parse_path_helper`). Not taken over: asking the login shell for its `PATH` – that runs the
//! user's profile; whether Keyframe Notes should do it is decided in design 001.
//!
//! Nothing here logs values or paths.

use std::path::{Path, PathBuf};

const SEP: char = if cfg!(windows) { ';' } else { ':' };

/// `first` (only existing folders) > `app` (the app's own `PATH`); no duplicates, no empty
/// entries.
pub fn merge_path(first: &[PathBuf], app: &str, exists: impl Fn(&Path) -> bool) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut add = |s: &str| {
        if !s.is_empty() && !out.iter().any(|o| o == s) {
            out.push(s.to_string());
        }
    };
    for p in first {
        if let Some(s) = p.to_str()
            && !s.contains(SEP)
            && exists(p)
        {
            add(s);
        }
    }
    for s in app.split(SEP) {
        add(s);
    }
    out.join(&SEP.to_string())
}

/// `path_helper -s` output (`PATH="a:b"; export PATH;`) → its entries.
pub fn parse_path_helper(out: &str) -> Vec<PathBuf> {
    out.lines()
        .filter_map(|l| l.trim().strip_prefix("PATH=\""))
        .filter_map(|rest| rest.split_once('"').map(|(v, _)| v))
        .flat_map(|v| v.split(':'))
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// Standard places for programs. macOS: what `/etc/paths` names, Homebrew, then the user's
/// own folders; Linux: the user's own folders (the system ones are in the app's `PATH`).
pub fn standard_dirs(macos: bool, home: Option<&Path>, path_helper: &[PathBuf]) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    if macos {
        v.extend(path_helper.iter().cloned());
        for p in ["/opt/homebrew/bin", "/opt/homebrew/sbin", "/usr/local/bin"] {
            v.push(PathBuf::from(p));
        }
    }
    if let Some(h) = home {
        v.push(h.join(".local").join("bin"));
        v.push(h.join(".deno").join("bin"));
        v.push(h.join(".cargo").join("bin"));
    }
    v
}

/// The entries of `/etc/paths` and `/etc/paths.d` (macOS, read once).
fn system_paths() -> &'static [PathBuf] {
    static PATHS: std::sync::OnceLock<Vec<PathBuf>> = std::sync::OnceLock::new();
    PATHS.get_or_init(|| {
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("/usr/libexec/path_helper")
                .arg("-s")
                .env_clear()
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| parse_path_helper(&String::from_utf8_lossy(&o.stdout)))
                .unwrap_or_default()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Vec::new()
        }
    })
}

/// The environment a tool is started with: only `PATH`. Blocks on macOS the first time
/// (`path_helper`, a few milliseconds). Windows: empty – a program inherits what it needs.
pub fn tool_env() -> Vec<(String, String)> {
    if cfg!(windows) {
        return Vec::new();
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let first = standard_dirs(cfg!(target_os = "macos"), home.as_deref(), system_paths());
    let app = std::env::var("PATH").unwrap_or_default();
    vec![("PATH".to_string(), merge_path(&first, &app, |p| p.is_dir()))]
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn merge_path_order_duplicates_and_missing_folders() {
        let first = [
            PathBuf::from("/opt/homebrew/bin"),
            PathBuf::from("/missing"),
            PathBuf::from("/with:colon"),
            PathBuf::from("/usr/bin"),
        ];
        let exists = |p: &Path| p != Path::new("/missing");
        assert_eq!(
            merge_path(&first, "/usr/bin:/bin::/opt/homebrew/bin", exists),
            "/opt/homebrew/bin:/usr/bin:/bin"
        );
        assert_eq!(merge_path(&[], "", exists), "");
    }

    #[test]
    fn path_helper_and_standard_dirs() {
        let out = "PATH=\"/usr/local/bin:/usr/bin::/bin\"; export PATH;\n";
        let ph = parse_path_helper(out);
        assert_eq!(
            ph,
            [
                PathBuf::from("/usr/local/bin"),
                PathBuf::from("/usr/bin"),
                PathBuf::from("/bin")
            ]
        );
        assert!(parse_path_helper("garbage").is_empty());
        let home = Path::new("/Users/ü");
        let mac = standard_dirs(true, Some(home), &ph);
        assert_eq!(mac[0], PathBuf::from("/usr/local/bin"));
        assert!(mac.contains(&PathBuf::from("/opt/homebrew/bin")));
        assert!(mac.contains(&home.join(".local/bin")));
        assert!(mac.contains(&home.join(".deno/bin")));
        assert_eq!(
            standard_dirs(false, Some(home), &ph),
            [
                home.join(".local/bin"),
                home.join(".deno/bin"),
                home.join(".cargo/bin")
            ]
        );
        assert!(standard_dirs(false, None, &[]).is_empty());
    }

    #[test]
    fn the_tool_environment_is_only_an_absolute_search_path() {
        let env = tool_env();
        assert_eq!(env.len(), 1);
        assert_eq!(env[0].0, "PATH");
        assert!(!env[0].1.split(':').any(str::is_empty));
    }
}
