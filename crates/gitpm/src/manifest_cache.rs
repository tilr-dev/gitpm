//! Optional workspace metadata. Never cache mutable refs or incomplete package sets.
use crate::{atomic_write, catalog::hex, error::Result, lock, packages::Package, txn};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Failed operations, repeat installs and previews must leave no changes.
#[derive(Default)]
pub(crate) struct Pending(RefCell<BTreeMap<(String, String), Vec<Package>>>);

impl Pending {
    pub fn publish(&mut self, root: &Path) {
        for ((source, commit), packages) in std::mem::take(self.0.get_mut()) {
            let _ = Cache::direct(root, &source).store(&commit, &packages);
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Cache<'a> {
    pub root: &'a Path,
    pub source: &'a str,
    pub pending: Option<&'a Pending>,
}

impl<'a> Cache<'a> {
    pub fn direct(root: &'a Path, source: &'a str) -> Self {
        Self {
            root,
            source,
            pending: None,
        }
    }

    fn path(&self, commit: &str) -> Option<PathBuf> {
        if !matches!(commit.len(), 40 | 64) || !commit.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let source = hex(&Sha256::digest(self.source.as_bytes()));
        let relative = format!("manifest-cache/{source}/{commit}.cache");
        txn::ensure_managed_parents(self.root, &relative).ok()?;
        Some(self.root.join(relative))
    }

    // Bind the checksum to the key too, so misplaced entries are misses.
    fn checksum(&self, commit: &str, data: &[u8]) -> String {
        hex(&Sha256::new()
            .chain_update(self.source)
            .chain_update([0])
            .chain_update(commit)
            .chain_update(data)
            .finalize())
    }

    pub fn read(&self, commit: &str) -> Option<Vec<Package>> {
        if let Some(pending) = self.pending
            && let Some(packages) = pending
                .0
                .borrow()
                .get(&(self.source.to_owned(), commit.to_owned()))
        {
            return Some(packages.clone());
        }
        let path = self.path(commit)?;
        if !fs::symlink_metadata(&path).ok()?.is_file() {
            return None;
        }
        let bytes = fs::read(path).ok()?;
        let (checksum, data) = bytes.split_at_checked(64)?;
        if checksum != self.checksum(commit, data).as_bytes() {
            return None;
        }
        serde_json::from_slice(data).ok()
    }

    /// Installation still verifies the selected package against Git. Publish
    /// that layout too when the caller installed a specific ref or catalog commit.
    pub fn remember(&self, commit: &str, packages: &[Package]) {
        if self.read(commit).is_none() {
            let _ = self.store(commit, packages);
        }
    }

    /// Cache writes are best effort. A failure only costs a future Git read.
    pub fn store(&self, commit: &str, packages: &[Package]) -> Result<()> {
        if let Some(pending) = self.pending {
            pending.0.borrow_mut().insert(
                (self.source.to_owned(), commit.to_owned()),
                packages.to_vec(),
            );
            return Ok(());
        }
        let Some(path) = self.path(commit) else {
            return Ok(());
        };
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let _lock = lock::try_lock(&dir.join("writer.lock"), "manifest cache busy")?;
        let staging = dir.join("staging");
        fs::create_dir(&staging).or_else(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists
                && fs::symlink_metadata(&staging)?.is_dir()
            {
                Ok(())
            } else {
                Err(e)
            }
        })?;
        atomic_write::remove_stale_temporaries(&staging)?;
        let data = serde_json::to_vec(packages)?;
        let mut bytes = self.checksum(commit, &data).into_bytes();
        bytes.extend(data);
        atomic_write::write_atomically(&staging.join("entry"), &path, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{TempDir, manifest};

    #[test]
    fn damaged_or_misplaced_entries_are_misses_and_next_write_cleans_staging() {
        let dir = TempDir::new("cached-layout");
        let cache = Cache::direct(dir.path(), "https://example.org/repo");
        let commit = "a".repeat(40);
        let other = "b".repeat(40);
        let packages = [Package {
            path: "packages/one".into(),
            manifest: manifest("826a054b-0fad-5e5a-8890-f87c6452943b", "1.0.0"),
        }];
        cache.store(&commit, &packages).unwrap();
        let entry = cache.path(&commit).unwrap();
        fs::copy(&entry, cache.path(&other).unwrap()).unwrap();
        assert!(cache.read(&other).is_none());
        fs::write(&entry, "truncated").unwrap();
        assert!(cache.read(&commit).is_none());
        let debris = entry.parent().unwrap().join("staging/entry-1-0.tmp");
        fs::write(&debris, "partial").unwrap();
        cache.remember(&commit, &packages);
        assert!(!debris.exists());
        assert_eq!(cache.read(&commit).unwrap()[0].path, packages[0].path);
    }
}
