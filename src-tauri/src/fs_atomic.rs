//! Small helpers for files written by the app: atomic replace and keeping a broken file
//! aside instead of overwriting it. Taken from Files and Folders (`fs_atomic.rs`).

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Whether `p` is a plain file – not a link, a folder or a pipe. What somebody else may have
/// put into a folder is only ever read when it is one.
pub fn is_plain_file(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}

/// A folder of ours inside a folder of ours: there, as a real folder, or not there yet. A
/// link with that name would lead out of the folder and is refused.
pub fn real_dir_or_absent(p: &Path) -> io::Result<()> {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => Ok(()),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a real folder (a link or a file with that name)",
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// Writes `bytes` atomically: a new temp file in the target directory, flush, rename.
/// Creates the directory if needed. On error the old file is untouched. The temp file has
/// a random name and is only ever created – a link planted under a guessed name is not
/// followed, and a link in place of `file` is replaced, not written through.
pub fn write_atomic(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = file
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "file has no directory"))?;
    fs::create_dir_all(dir)?;
    let name = file.file_name().unwrap_or_default().to_os_string();
    let mut last = io::Error::new(io::ErrorKind::AlreadyExists, "no free temp name");
    for _ in 0..8 {
        let mut tmp_name = name.clone();
        tmp_name.push(format!(".tmp-{}", crate::text::new_marker()));
        let tmp = file.with_file_name(tmp_name);
        let mut f = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                last = e;
                continue;
            }
            Err(e) => return Err(e),
        };
        let result = (|| {
            f.write_all(bytes)?;
            f.sync_all()?;
            drop(f);
            fs::rename(&tmp, file)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        return result;
    }
    Err(last)
}

/// Renames `file` to `<name>.bad` (replacing an older one). `None` if that failed.
pub fn keep_broken_file(file: &Path) -> Option<PathBuf> {
    let mut name = file.file_name()?.to_os_string();
    name.push(".bad");
    let bad = file.with_file_name(name);
    fs::rename(file, &bad).ok().map(|_| bad)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn writes_atomically_and_creates_the_directory() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("a b/ü.json");
        write_atomic(&file, b"1").unwrap();
        write_atomic(&file, b"2").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"2");
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn keeps_a_broken_file() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("x.json");
        fs::write(&file, "bad").unwrap();
        let bad = keep_broken_file(&file).unwrap();
        assert_eq!(fs::read_to_string(bad).unwrap(), "bad");
        assert!(!file.exists());
        assert!(keep_broken_file(&file).is_none());
    }

    /// Review 001 #2b: a link planted where a temp file would be made must not be followed.
    #[cfg(unix)]
    #[test]
    fn a_planted_link_is_never_written_through() {
        let dir = tempdir().unwrap();
        let victim = dir.path().join("victim.txt");
        fs::write(&victim, "wichtig").unwrap();
        let file = dir.path().join("ours").join("data.json");
        fs::create_dir(file.parent().unwrap()).unwrap();
        // the name the old code used, and the target itself as a link
        let planted = file.with_file_name(format!("data.json.tmp-{}", std::process::id()));
        std::os::unix::fs::symlink(&victim, &planted).unwrap();
        std::os::unix::fs::symlink(&victim, &file).unwrap();
        write_atomic(&file, b"neu").unwrap();
        assert_eq!(fs::read_to_string(&victim).unwrap(), "wichtig");
        assert_eq!(fs::read(&file).unwrap(), b"neu");
        assert!(
            fs::symlink_metadata(&file).unwrap().is_file(),
            "the link was replaced, not followed"
        );
    }
}
