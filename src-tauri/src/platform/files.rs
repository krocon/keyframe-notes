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
    if clone_file(from, to).is_ok() {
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
