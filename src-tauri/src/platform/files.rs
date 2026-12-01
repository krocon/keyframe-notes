//! Copying a large file into a folder of ours: as a clone where the file system can do that
//! (APFS: at once and without using space), else piece by piece – with progress and a way out.

use std::io::{self, Read, Write};
use std::path::Path;

const CHUNK: usize = 1024 * 1024;

/// Clones `from` to `to` (which must not exist). `Err` when the file system cannot clone –
/// then the caller copies.
#[cfg(target_os = "macos")]
pub fn clone_file(from: &Path, to: &Path) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| {
        CString::new(p.as_os_str().as_bytes())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains a NUL byte"))
    };
    let (src, dst) = (c(from)?, c(to)?);
    // SAFETY: both pointers are valid NUL-terminated strings for the duration of the call
    if unsafe { libc::clonefile(src.as_ptr(), dst.as_ptr(), 0) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(target_os = "macos"))]
pub fn clone_file(_from: &Path, _to: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "no clone on this system",
    ))
}

/// A clone carries the flags and the mode of its source: a file the user locked (read-only,
/// "Locked" in the Finder) would give a copy that can neither be moved into place nor ever
/// be removed with its folder. The copy is a file of ours: unlocked, `rw-r--r--`.
fn make_ours(file: &Path) -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let c = std::ffi::CString::new(file.as_os_str().as_bytes())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains a NUL byte"))?;
        // SAFETY: a valid NUL-terminated string for the duration of the call
        if unsafe { libc::chflags(c.as_ptr(), 0) } != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o644))?;
    }
    #[cfg(not(unix))]
    let _ = file;
    Ok(())
}

/// How a file got to its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copied {
    Clone,
    Copy,
}

/// Copies `from` to the new file `to` – as a clone when possible, else piece by piece
/// ([`copy_pieces`]). `to` is only ever created: an existing file (or a link) with that name
/// is an error.
pub fn copy_new(
    from: &Path,
    to: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
    keep_going: &dyn Fn() -> bool,
) -> io::Result<(Copied, u64)> {
    if std::fs::symlink_metadata(to).is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "the target exists",
        ));
    }
    // looked at again right before it is read: a folder would be cloned as a whole, a pipe
    // would never finish opening
    if !std::fs::metadata(from)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the source is no plain file",
        ));
    }
    if clone_file(from, to).is_ok() {
        make_ours(to)?;
        return Ok((Copied::Clone, std::fs::metadata(to)?.len()));
    }
    copy_pieces(from, to, on_progress, keep_going).map(|n| (Copied::Copy, n))
}

/// Copies piece by piece. `on_progress(done, total)` is called after every piece;
/// `keep_going` is asked before every piece, and `false` ends the copy with
/// [`io::ErrorKind::Interrupted`]. A copy that does not finish leaves no file.
pub fn copy_pieces(
    from: &Path,
    to: &Path,
    on_progress: &mut dyn FnMut(u64, u64),
    keep_going: &dyn Fn() -> bool,
) -> io::Result<u64> {
    let mut source = std::fs::File::open(from)?;
    let total = source.metadata()?.len();
    let mut target = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    let result = (|| {
        let mut buf = vec![0u8; CHUNK];
        let mut done = 0u64;
        loop {
            if !keep_going() {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
            }
            let n = source.read(&mut buf)?;
            if n == 0 {
                break;
            }
            target.write_all(&buf[..n])?;
            done += n as u64;
            on_progress(done, total);
        }
        target.sync_all()?;
        Ok(done)
    })();
    if result.is_err() {
        drop(target);
        let _ = std::fs::remove_file(to);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use tempfile::tempdir;

    #[test]
    fn a_copy_has_the_same_bytes_and_never_replaces_a_file() {
        let d = tempdir().unwrap();
        let from = d.path().join("quelle ü.mp4");
        let bytes: Vec<u8> = (0..3 * CHUNK + 17).map(|i| (i % 251) as u8).collect();
        std::fs::write(&from, &bytes).unwrap();
        let to = d.path().join("ziel.mp4");
        let (how, n) = copy_new(&from, &to, &mut |_, _| {}, &|| true).unwrap();
        assert_eq!(n, bytes.len() as u64);
        assert_eq!(std::fs::read(&to).unwrap(), bytes);
        assert_eq!(
            std::fs::read(&from).unwrap(),
            bytes,
            "the source is untouched"
        );
        if cfg!(target_os = "macos") {
            // the temp folder of a Mac is APFS
            assert_eq!(how, Copied::Clone);
        }
        // the name is taken: nothing is written
        let e = copy_new(&from, &to, &mut |_, _| {}, &|| true).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(
            copy_new(
                &d.path().join("fehlt.mp4"),
                &d.path().join("x"),
                &mut |_, _| {},
                &|| true
            )
            .unwrap_err()
            .kind(),
            io::ErrorKind::NotFound
        );
    }

    /// A source the user locked (read-only, or "Locked" in the Finder): a clone carries that
    /// over – and then the copy could neither be moved into place nor ever be removed.
    #[cfg(unix)]
    #[test]
    fn the_copy_of_a_locked_file_is_a_file_of_ours() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempdir().unwrap();
        let from = d.path().join("gesperrt.mp4");
        std::fs::write(&from, b"video").unwrap();
        std::fs::set_permissions(&from, std::fs::Permissions::from_mode(0o444)).unwrap();
        #[cfg(target_os = "macos")]
        set_flags(&from, libc::UF_IMMUTABLE);
        let to = d.path().join("ziel.mp4");
        let copied = copy_new(&from, &to, &mut |_, _| {}, &|| true);
        // the test folder must be removable whatever happens next
        #[cfg(target_os = "macos")]
        set_flags(&from, 0);
        copied.unwrap();
        let mode = std::fs::metadata(&to).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o644);
        std::fs::rename(&to, d.path().join("video.mp4")).unwrap();
        std::fs::remove_file(d.path().join("video.mp4")).unwrap();
    }

    #[cfg(target_os = "macos")]
    fn set_flags(path: &Path, flags: u32) {
        use std::os::unix::ffi::OsStrExt;
        let c = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
        // SAFETY: a valid NUL-terminated path
        assert_eq!(unsafe { libc::chflags(c.as_ptr(), flags) }, 0);
    }

    #[test]
    fn what_is_no_plain_file_is_not_copied() {
        let d = tempdir().unwrap();
        let folder = d.path().join("ordner.mp4");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("x"), b"x").unwrap();
        let to = d.path().join("ziel.mp4");
        let e = copy_new(&folder, &to, &mut |_, _| {}, &|| true).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
        assert!(!to.exists(), "a folder is never cloned as a video");
    }

    #[test]
    fn a_real_copy_reports_its_progress_and_can_be_cancelled() {
        let d = tempdir().unwrap();
        let from = d.path().join("quelle.mp4");
        let bytes = vec![7u8; 2 * CHUNK + 5];
        std::fs::write(&from, &bytes).unwrap();
        let to = d.path().join("ziel.mp4");
        let seen = Cell::new(0u64);
        let n = copy_pieces(
            &from,
            &to,
            &mut |done, total| {
                assert_eq!(total, bytes.len() as u64);
                assert!(done > seen.get());
                seen.set(done);
            },
            &|| true,
        )
        .unwrap();
        assert_eq!((n, seen.get()), (bytes.len() as u64, bytes.len() as u64));
        assert_eq!(std::fs::read(&to).unwrap(), bytes);
        // cancelled after the first piece: no half file stays
        let to = d.path().join("abgebrochen.mp4");
        let pieces = Cell::new(0);
        let e = copy_pieces(&from, &to, &mut |_, _| {}, &|| {
            pieces.set(pieces.get() + 1);
            pieces.get() < 2
        })
        .unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::Interrupted);
        assert!(!to.exists());
    }
}
