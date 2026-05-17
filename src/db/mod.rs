mod dir;
mod stream;

use std::path::{Path, PathBuf};
use std::{fs, io};

use anyhow::{Context, Result, bail};
use bincode::Options;
use serde::{Deserialize, Serialize};

pub use crate::db::dir::{Dir, Epoch, Rank};
pub use crate::db::stream::{Stream, StreamOptions};
use crate::{config, util};
use crate::util::ValidatedPath;

/// Result of adding a directory to the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddOutcome {
    /// A new entry was added to the database.
    Added,
    /// An existing entry was updated (rank incremented, optionally last_accessed updated).
    Updated,
}

/// Intermediate type for deserializing database entries before validation.
///
/// This allows us to deserialize entries from old database files that may
/// contain invalid paths, then filter them out during validation.
#[derive(Debug, Deserialize, Serialize)]
struct RawDir {
    pub path: String,
    pub rank: Rank,
    pub last_accessed: Epoch,
}

pub struct Database {
    path: PathBuf,
    dirs: Vec<Dir>,
    dirty: bool,
}

impl Database {
    const VERSION: u32 = 3;

    pub fn open() -> Result<Self> {
        let data_dir = config::data_dir()?;
        Self::open_dir(data_dir)
    }

    pub fn open_dir(data_dir: impl AsRef<Path>) -> Result<Self> {
        let data_dir = data_dir.as_ref();
        let path = data_dir.join("db.zo");
        let path = fs::canonicalize(&path).unwrap_or(path);

        match fs::read(&path) {
            Ok(bytes) => {
                let (dirs, skipped) = Self::deserialize(&bytes)?;
                if skipped > 0 {
                    eprintln!("warning: skipped {skipped} invalid entries while loading database");
                }
                Ok(Self { path, dirs, dirty: false })
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // Create data directory, but don't create any file yet. The file will be
                // created later by [`Database::save`] if any data is modified.
                fs::create_dir_all(data_dir).with_context(|| {
                    format!("unable to create data directory: {}", data_dir.display())
                })?;
                Ok(Self { path, dirs: Vec::new(), dirty: false })
            }
            Err(e) => {
                Err(e).with_context(|| format!("could not read from database: {}", path.display()))
            }
        }
    }

    pub fn save(&mut self) -> Result<()> {
        // Only write to disk if the database is modified.
        if !self.dirty() {
            return Ok(());
        }

        let bytes = Self::serialize(&self.dirs)?;
        util::write(&self.path, bytes).context("could not write to database")?;
        self.dirty = false;

        Ok(())
    }

    /// Increments the rank of a directory, or creates it if it does not exist.
    ///
    /// The path must be pre-validated as a [`ValidatedPath`]. Returns `Ok(AddOutcome)`
    /// indicating whether the entry was added or updated.
    pub fn add(&mut self, path: ValidatedPath, by: Rank, now: Epoch) -> AddOutcome {
        match self.dirs.iter_mut().find(|dir| dir.path == path) {
            Some(dir) => {
                dir.rank = (dir.rank + by).max(0.0);
                self.dirty = true;
                AddOutcome::Updated
            }
            None => {
                self.dirs.push(Dir { path, rank: by.max(0.0), last_accessed: now });
                self.dirty = true;
                AddOutcome::Added
            }
        }
    }

    /// Creates a new directory entry without checking for duplicates. This will
    /// create a duplicate entry if this directory is already in the database.
    /// It is expected that the user either does a check before calling this,
    /// or calls `dedup()` afterward.
    ///
    /// The path must be pre-validated as a [`ValidatedPath`].
    pub fn add_unchecked(&mut self, path: ValidatedPath, rank: Rank, now: Epoch) {
        self.dirs.push(Dir { path, rank, last_accessed: now });
        self.dirty = true;
    }

    /// Increments the rank and updates the last_accessed of a directory, or
    /// creates it if it does not exist.
    ///
    /// The path must be pre-validated as a [`ValidatedPath`]. Returns `Ok(AddOutcome)`
    /// indicating whether the entry was added or updated.
    pub fn add_update(&mut self, path: ValidatedPath, by: Rank, now: Epoch) -> AddOutcome {
        match self.dirs.iter_mut().find(|dir| dir.path == path) {
            Some(dir) => {
                dir.rank = (dir.rank + by).max(0.0);
                dir.last_accessed = now;
                self.dirty = true;
                AddOutcome::Updated
            }
            None => {
                self.dirs.push(Dir { path, rank: by.max(0.0), last_accessed: now });
                self.dirty = true;
                AddOutcome::Added
            }
        }
    }

    /// Removes the directory with `path` from the store. This does not preserve
    /// ordering, but is O(1).
    pub fn remove(&mut self, path: impl AsRef<str>) -> bool {
        match self.dirs.iter().position(|dir| dir.path == path.as_ref()) {
            Some(idx) => {
                self.swap_remove(idx);
                true
            }
            None => false,
        }
    }

    pub fn swap_remove(&mut self, idx: usize) {
        self.dirs.swap_remove(idx);
        self.dirty = true;
    }

    pub fn age(&mut self, max_age: Rank) {
        let total_age = self.dirs.iter().map(|dir| dir.rank).sum::<Rank>();
        if total_age > max_age {
            let factor = 0.9 * max_age / total_age;
            for idx in (0..self.dirs.len()).rev() {
                let dir = &mut self.dirs[idx];
                dir.rank *= factor;
                if dir.rank < 1.0 {
                    self.dirs.swap_remove(idx);
                }
            }
            self.dirty = true;
        }
    }

    pub fn dedup(&mut self) {
        // Sort by path, so that equal paths are next to each other.
        self.sort_by_path();

        for idx in (1..self.dirs.len()).rev() {
            // Check if curr_dir and next_dir have equal paths.
            let curr_dir = &self.dirs[idx];
            let next_dir = &self.dirs[idx - 1];
            if next_dir.path != curr_dir.path {
                continue;
            }

            // Merge curr_dir's rank and last_accessed into next_dir.
            let rank = curr_dir.rank;
            let last_accessed = curr_dir.last_accessed;
            let next_dir = &mut self.dirs[idx - 1];
            next_dir.last_accessed = next_dir.last_accessed.max(last_accessed);
            next_dir.rank += rank;

            // Delete curr_dir.
            self.dirs.swap_remove(idx);
            self.dirty = true;
        }
    }

    pub fn sort_by_path(&mut self) {
        self.dirs.sort_unstable_by(|dir1, dir2| dir1.path.cmp(&dir2.path));
        self.dirty = true;
    }

    pub fn sort_by_score(&mut self, now: Epoch) {
        self.dirs.sort_unstable_by(|dir1: &Dir, dir2: &Dir| {
            dir1.score(now).total_cmp(&dir2.score(now))
        });
        self.dirty = true;
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn dirs(&self) -> &[Dir] {
        &self.dirs
    }

    fn serialize(dirs: &[Dir]) -> Result<Vec<u8>> {
        (|| -> bincode::Result<_> {
            // Preallocate buffer with combined size of sections.
            let buffer_size =
                bincode::serialized_size(&Self::VERSION)? + bincode::serialized_size(&dirs)?;
            let mut buffer = Vec::with_capacity(buffer_size as usize);

            // Serialize sections into buffer.
            bincode::serialize_into(&mut buffer, &Self::VERSION)?;
            bincode::serialize_into(&mut buffer, &dirs)?;

            Ok(buffer)
        })()
        .context("could not serialize database")
    }

    fn deserialize(bytes: &[u8]) -> Result<(Vec<Dir>, usize)> {
        // Assume a maximum size for the database. This prevents bincode from throwing
        // strange errors when it encounters invalid data.
        const MAX_SIZE: u64 = 32 << 20; // 32 MiB
        let deserializer = &mut bincode::options().with_fixint_encoding().with_limit(MAX_SIZE);

        // Split bytes into sections.
        let version_size = deserializer.serialized_size(&Self::VERSION).unwrap() as _;
        if bytes.len() < version_size {
            bail!("could not deserialize database: corrupted data");
        }
        let (bytes_version, bytes_dirs) = bytes.split_at(version_size);

        // Deserialize sections.
        let version = deserializer.deserialize(bytes_version)?;
        let (raw_dirs, skipped_corrupted) = match version {
            Self::VERSION => {
                // Deserialize into RawDir first, then validate each entry.
                match deserializer.deserialize::<Vec<RawDir>>(bytes_dirs) {
                    Ok(raw_dirs) => (raw_dirs, 0),
                    Err(_) => {
                        // If the entire vector deserialization fails, try to recover by
                        // deserializing entries one by one.
                        let mut raw_dirs = Vec::new();
                        let mut remaining = bytes_dirs;
                        let mut skipped = 0;
                        while !remaining.is_empty() {
                            match deserializer.deserialize::<RawDir>(remaining) {
                                Ok(raw_dir) => {
                                    remaining = &remaining[deserializer
                                        .serialized_size(&raw_dir)
                                        .unwrap() as usize..];
                                    raw_dirs.push(raw_dir);
                                }
                                Err(_) => {
                                    // Skip this corrupted entry and continue
                                    skipped += 1;
                                    break; // Can't reliably recover from mid-stream corruption
                                }
                            }
                        }
                        (raw_dirs, skipped)
                    }
                }
            }
            version => {
                bail!("unsupported version (got {version}, supports {})", Self::VERSION)
            }
        };

        // Validate each RawDir, converting to Dir and filtering out invalid paths.
        let mut dirs = Vec::with_capacity(raw_dirs.len());
        let mut skipped_invalid = 0;
        for raw_dir in raw_dirs {
            match util::validate_path(&raw_dir.path) {
                Ok(validated_path) => {
                    dirs.push(Dir {
                        path: validated_path,
                        rank: raw_dir.rank,
                        last_accessed: raw_dir.last_accessed,
                    });
                }
                Err(_) => {
                    skipped_invalid += 1;
                }
            }
        }

        Ok((dirs, skipped_corrupted + skipped_invalid))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::validate_path;
    use std::fs;

    #[test]
    fn add() {
        let data_dir = tempfile::tempdir().unwrap();
        let test_dir = data_dir.path().join("foo").join("bar");
        fs::create_dir_all(&test_dir).unwrap();
        let path = test_dir.to_str().unwrap();
        let validated_path = validate_path(path).unwrap();
        let now = 946684800;

        {
            let mut db = Database::open_dir(data_dir.path()).unwrap();
            db.add(validated_path.clone(), 1.0, now);
            db.add(validated_path, 1.0, now);
            db.save().unwrap();
        }

        {
            let db = Database::open_dir(data_dir.path()).unwrap();
            assert_eq!(db.dirs().len(), 1);

            let dir = &db.dirs()[0];
            assert_eq!(dir.path.as_str(), path);
            assert!((dir.rank - 2.0).abs() < 0.01);
            assert_eq!(dir.last_accessed, now);
        }
    }

    #[test]
    fn remove() {
        let data_dir = tempfile::tempdir().unwrap();
        let test_dir = data_dir.path().join("foo").join("bar");
        fs::create_dir_all(&test_dir).unwrap();
        let path = test_dir.to_str().unwrap();
        let validated_path = validate_path(path).unwrap();
        let now = 946684800;

        {
            let mut db = Database::open_dir(data_dir.path()).unwrap();
            db.add(validated_path, 1.0, now);
            db.save().unwrap();
        }

        {
            let mut db = Database::open_dir(data_dir.path()).unwrap();
            assert!(db.remove(path));
            db.save().unwrap();
        }

        {
            let mut db = Database::open_dir(data_dir.path()).unwrap();
            assert!(db.dirs().is_empty());
            assert!(!db.remove(path));
            db.save().unwrap();
        }
    }
}
