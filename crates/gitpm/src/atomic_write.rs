//! Atomic file publication shared by locked catalog and workspace writers.
use crate::error::Result;
use std::{
    fs,
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

#[cfg(test)]
thread_local! {
    pub(crate) static CRASH_WRITE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// A directory treated as a separate mount: a rename across its boundary fails with EXDEV.
    pub(crate) static MOUNT_POINT: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// Stage at `<temp_prefix>-<pid>-<counter>.tmp`, sync, then publish with rename.
/// The caller holds the destination's writer lock and cleans stale temporaries.
pub(crate) fn write_atomically(temp_prefix: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (temporary, mut file) = loop {
        let mut name = temp_prefix.as_os_str().to_os_string();
        name.push(format!(
            "-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let temporary = std::path::PathBuf::from(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error.into()),
        }
    };
    #[cfg(test)]
    if CRASH_WRITE.replace(false) {
        file.write_all(&bytes[..bytes.len() / 2])?;
        panic!("simulated crash during atomic write");
    }
    let result = (|| -> Result<()> {
        file.write_all(bytes)?;
        sync_file(&file)?;
        drop(file);
        #[cfg(test)]
        if MOUNT_POINT.with_borrow(|mount| {
            mount
                .as_ref()
                .is_some_and(|m| temporary.starts_with(m) != path.starts_with(m))
        }) {
            return Err(std::io::Error::from(std::io::ErrorKind::CrossesDevices).into());
        }
        fs::rename(&temporary, path)?;
        sync_file(&fs::File::open(path.parent().unwrap())?)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(all(test, target_os = "macos"))]
thread_local! {
    pub(crate) static FSYNC_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(target_os = "macos")]
pub(crate) fn sync_file(file: &fs::File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;

    // Match Git's default writeout-only mode on macOS.
    // SAFETY: The borrowed File keeps this descriptor open for the call.
    if unsafe { libc::fsync(file.as_raw_fd()) } == -1 {
        return Err(std::io::Error::last_os_error());
    }
    #[cfg(test)]
    FSYNC_CALLS.set(FSYNC_CALLS.get() + 1);
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn sync_file(file: &fs::File) -> std::io::Result<()> {
    file.sync_all()
}

/// Under the writer lock every temporary is from a dead writer.
pub(crate) fn remove_stale_temporaries(dir: &Path) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name();
        if kind.is_dir() {
            remove_stale_temporaries(&entry.path())?;
        } else if kind.is_file() && name.to_string_lossy().ends_with(".tmp") {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}
