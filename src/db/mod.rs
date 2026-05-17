mod dir;
mod stream;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::{fs, io};

use anyhow::{Context, Result};
use bincode::Options;
use ouroboros::self_referencing;

pub use crate::db::dir::{Dir, Epoch, Rank};
pub use crate::db::stream::{Stream, StreamOptions};
use crate::{config, util};

/// Error returned when attempting to modify a read-only database.
#[derive(Debug)]
pub struct DatabaseReadOnlyError;

impl std::fmt::Display for DatabaseReadOnlyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "database is read-only: backup of the corrupted database failed, cannot modify until the issue is resolved")
    }
}

impl std::error::Error for DatabaseReadOnlyError {}

/// Reason why the database failed to open.
#[derive(Debug)]
pub enum DatabaseFailureReason {
    /// Database version is not supported.
    VersionMismatch { got: u32, expected: u32 },
    /// Database data is corrupted.
    Corrupted { error: String },
}

/// Status of the database after opening.
#[derive(Debug)]
pub enum DatabaseOpenStatus {
    /// Database file did not exist, created empty database.
    Created,
    /// Database existed and was loaded successfully.
    Loaded,
    /// Database existed but was empty.
    Empty,
    /// Database version was incompatible, successfully backed up and reinitialized.
    VersionMismatchBackedUp {
        backup_path: PathBuf,
        got: u32,
        expected: u32,
    },
    /// Database was corrupted, successfully backed up and reinitialized.
    CorruptedBackedUp {
        backup_path: PathBuf,
        error: String,
    },
    /// Database version was incompatible, backup failed, reinitialized anyway.
    VersionMismatchBackupFailed {
        got: u32,
        expected: u32,
        backup_error: String,
    },
    /// Database was corrupted, backup failed, reinitialized anyway.
    CorruptedBackupFailed {
        error: String,
        backup_error: String,
    },
}

impl DatabaseOpenStatus {
    pub fn print_warning(&self) {
        let stderr = io::stderr();
        let mut stderr = stderr.lock();
        match self {
            DatabaseOpenStatus::Created | DatabaseOpenStatus::Loaded | DatabaseOpenStatus::Empty => {}
            DatabaseOpenStatus::VersionMismatchBackedUp { backup_path, got, expected } => {
                let _ = writeln!(
                    stderr,
                    "zoxide: warning: database version incompatible (got {}, supports {}), backed up to {}",
                    got, expected, backup_path.display()
                );
                let _ = writeln!(stderr, "zoxide: initializing empty database");
            }
            DatabaseOpenStatus::CorruptedBackedUp { backup_path, error } => {
                let _ = writeln!(
                    stderr,
                    "zoxide: warning: database is corrupted, backed up to {}",
                    backup_path.display()
                );
                let _ = writeln!(stderr, "zoxide: warning: {}", error);
                let _ = writeln!(stderr, "zoxide: initializing empty database");
            }
            DatabaseOpenStatus::VersionMismatchBackupFailed { got, expected, backup_error } => {
                let _ = writeln!(
                    stderr,
                    "zoxide: warning: database version incompatible (got {}, supports {}), and backup failed: {}",
                    got, expected, backup_error
                );
                let _ = writeln!(stderr, "zoxide: initializing empty database");
            }
            DatabaseOpenStatus::CorruptedBackupFailed { error, backup_error } => {
                let _ = writeln!(
                    stderr,
                    "zoxide: warning: database is corrupted, and backup failed: {}",
                    backup_error
                );
                let _ = writeln!(stderr, "zoxide: warning: {}", error);
                let _ = writeln!(stderr, "zoxide: initializing empty database");
            }
        }
    }
}

#[self_referencing]
pub struct Database {
    path: PathBuf,
    bytes: Vec<u8>,
    #[borrows(bytes)]
    #[covariant]
    pub dirs: Vec<Dir<'this>>,
    dirty: bool,
    read_only: bool,
}

impl Database {
    const VERSION: u32 = 3;

    pub fn open() -> Result<(Self, DatabaseOpenStatus)> {
        let data_dir = config::data_dir()?;
        Self::open_dir(data_dir)
    }

    pub fn open_dir(data_dir: impl AsRef<Path>) -> Result<(Self, DatabaseOpenStatus)> {
        let data_dir = data_dir.as_ref();
        let path = data_dir.join("db.zo");
        let path = fs::canonicalize(&path).unwrap_or(path);

        match fs::read(&path) {
            Ok(bytes) => {
                if bytes.is_empty() {
                    return Ok((Self::new(path, Vec::new(), |_| Vec::new(), false, false), DatabaseOpenStatus::Empty));
                }
                match Self::try_new(path.clone(), bytes, |bytes| Self::deserialize_detect_reason(bytes), false, false) {
                    Ok(db) => Ok((db, DatabaseOpenStatus::Loaded)),
                    Err(reason) => {
                        Self::handle_failed_database(&path, reason)
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                // Create data directory, but don't create any file yet. The file will be
                // created later by [`Database::save`] if any data is modified.
                fs::create_dir_all(data_dir).with_context(|| {
                    format!("unable to create data directory: {}", data_dir.display())
                })?;
                Ok((Self::new(path, Vec::new(), |_| Vec::new(), false, false), DatabaseOpenStatus::Created))
            }
            Err(e) => {
                Err(e).with_context(|| format!("could not read from database: {}", path.display()))
            }
        }
    }

    fn deserialize_detect_reason(bytes: &[u8]) -> std::result::Result<Vec<Dir<'_>>, DatabaseFailureReason> {
        // Assume a maximum size for the database. This prevents bincode from throwing
        // strange errors when it encounters invalid data.
        const MAX_SIZE: u64 = 32 << 20; // 32 MiB
        let deserializer = &mut bincode::options().with_fixint_encoding().with_limit(MAX_SIZE);

        // Split bytes into sections.
        let version_size = deserializer.serialized_size(&Self::VERSION).unwrap() as _;
        if bytes.len() < version_size {
            return Err(DatabaseFailureReason::Corrupted {
                error: "file too small to contain valid database".to_string(),
            });
        }
        let (bytes_version, bytes_dirs) = bytes.split_at(version_size);

        // Deserialize version first to detect version mismatch.
        match deserializer.deserialize::<u32>(bytes_version) {
            Ok(version) if version == Self::VERSION => {
                deserializer.deserialize::<Vec<Dir<'_>>>(bytes_dirs)
                    .map_err(|e| DatabaseFailureReason::Corrupted { error: e.to_string() })
            }
            Ok(version) => {
                Err(DatabaseFailureReason::VersionMismatch {
                    got: version,
                    expected: Self::VERSION,
                })
            }
            Err(e) => {
                Err(DatabaseFailureReason::Corrupted { error: e.to_string() })
            }
        }
    }

    fn handle_failed_database(path: &Path, reason: DatabaseFailureReason) -> Result<(Self, DatabaseOpenStatus)> {
        match util::backup_file(path) {
            Ok(backup_path) => {
                // Backup succeeded - remove corrupted file, allow writes
                let _ = fs::remove_file(path);
                let db = Self::new(path.to_path_buf(), Vec::new(), |_| Vec::new(), false, false);

                let status = match reason {
                    DatabaseFailureReason::VersionMismatch { got, expected } => {
                        DatabaseOpenStatus::VersionMismatchBackedUp { backup_path, got, expected }
                    }
                    DatabaseFailureReason::Corrupted { error } => {
                        DatabaseOpenStatus::CorruptedBackedUp { backup_path, error }
                    }
                };
                Ok((db, status))
            }
            Err(backup_err) => {
                // Backup failed - KEEP the corrupted file, mark database as read-only
                // to prevent overwriting the only evidence
                let db = Self::new(path.to_path_buf(), Vec::new(), |_| Vec::new(), false, true);

                let backup_error = backup_err.to_string();
                let status = match reason {
                    DatabaseFailureReason::VersionMismatch { got, expected } => {
                        DatabaseOpenStatus::VersionMismatchBackupFailed { got, expected, backup_error }
                    }
                    DatabaseFailureReason::Corrupted { error } => {
                        DatabaseOpenStatus::CorruptedBackupFailed { error, backup_error }
                    }
                };
                Ok((db, status))
            }
        }
    }

    pub fn save(&mut self) -> Result<()> {
        // Only write to disk if the database is modified.
        if !self.dirty() {
            return Ok(());
        }

        if self.is_read_only() {
            return Err(DatabaseReadOnlyError.into());
        }

        let bytes = Self::serialize(self.dirs())?;
        util::write(self.borrow_path(), bytes).context("could not write to database")?;
        self.with_dirty_mut(|dirty| *dirty = false);

        Ok(())
    }

    /// Increments the rank of a directory, or creates it if it does not exist.
    pub fn add(&mut self, path: impl AsRef<str> + Into<String>, by: Rank, now: Epoch) -> Result<()> {
        if self.is_read_only() {
            return Err(DatabaseReadOnlyError.into());
        }
        self.with_dirs_mut(|dirs| match dirs.iter_mut().find(|dir| dir.path == path.as_ref()) {
            Some(dir) => dir.rank = (dir.rank + by).max(0.0),
            None => {
                dirs.push(Dir { path: path.into().into(), rank: by.max(0.0), last_accessed: now })
            }
        });
        self.with_dirty_mut(|dirty| *dirty = true);
        Ok(())
    }

    /// Creates a new directory. This will create a duplicate entry if this
    /// directory is already in the database, it is expected that the user
    /// either does a check before calling this, or calls `dedup()`
    /// afterward.
    pub fn add_unchecked(&mut self, path: impl AsRef<str> + Into<String>, rank: Rank, now: Epoch) -> Result<()> {
        if self.is_read_only() {
            return Err(DatabaseReadOnlyError.into());
        }
        self.with_dirs_mut(|dirs| {
            dirs.push(Dir { path: path.into().into(), rank, last_accessed: now })
        });
        self.with_dirty_mut(|dirty| *dirty = true);
        Ok(())
    }

    /// Increments the rank and updates the last_accessed of a directory, or
    /// creates it if it does not exist.
    pub fn add_update(&mut self, path: impl AsRef<str> + Into<String>, by: Rank, now: Epoch) -> Result<()> {
        if self.is_read_only() {
            return Err(DatabaseReadOnlyError.into());
        }
        self.with_dirs_mut(|dirs| match dirs.iter_mut().find(|dir| dir.path == path.as_ref()) {
            Some(dir) => {
                dir.rank = (dir.rank + by).max(0.0);
                dir.last_accessed = now;
            }
            None => {
                dirs.push(Dir { path: path.into().into(), rank: by.max(0.0), last_accessed: now })
            }
        });
        self.with_dirty_mut(|dirty| *dirty = true);
        Ok(())
    }

    /// Removes the directory with `path` from the store. This does not preserve
    /// ordering, but is O(1).
    pub fn remove(&mut self, path: impl AsRef<str>) -> Result<bool> {
        if self.is_read_only() {
            return Err(DatabaseReadOnlyError.into());
        }
        Ok(match self.dirs().iter().position(|dir| dir.path == path.as_ref()) {
            Some(idx) => {
                self.swap_remove(idx)?;
                true
            }
            None => false,
        })
    }

    pub fn swap_remove(&mut self, idx: usize) -> Result<()> {
        if self.is_read_only() {
            return Err(DatabaseReadOnlyError.into());
        }
        self.with_dirs_mut(|dirs| dirs.swap_remove(idx));
        self.with_dirty_mut(|dirty| *dirty = true);
        Ok(())
    }

    pub fn age(&mut self, max_age: Rank) -> Result<()> {
        if self.is_read_only() {
            return Err(DatabaseReadOnlyError.into());
        }
        let mut dirty = false;
        self.with_dirs_mut(|dirs| {
            let total_age = dirs.iter().map(|dir| dir.rank).sum::<Rank>();
            if total_age > max_age {
                let factor = 0.9 * max_age / total_age;
                for idx in (0..dirs.len()).rev() {
                    let dir = &mut dirs[idx];
                    dir.rank *= factor;
                    if dir.rank < 1.0 {
                        dirs.swap_remove(idx);
                    }
                }
                dirty = true;
            }
        });
        self.with_dirty_mut(|dirty_prev| *dirty_prev |= dirty);
        Ok(())
    }

    pub fn dedup(&mut self) -> Result<()> {
        if self.is_read_only() {
            return Err(DatabaseReadOnlyError.into());
        }
        // Sort by path, so that equal paths are next to each other.
        self.sort_by_path();

        let mut dirty = false;
        self.with_dirs_mut(|dirs| {
            for idx in (1..dirs.len()).rev() {
                // Check if curr_dir and next_dir have equal paths.
                let curr_dir = &dirs[idx];
                let next_dir = &dirs[idx - 1];
                if next_dir.path != curr_dir.path {
                    continue;
                }

                // Merge curr_dir's rank and last_accessed into next_dir.
                let rank = curr_dir.rank;
                let last_accessed = curr_dir.last_accessed;
                let next_dir = &mut dirs[idx - 1];
                next_dir.last_accessed = next_dir.last_accessed.max(last_accessed);
                next_dir.rank += rank;

                // Delete curr_dir.
                dirs.swap_remove(idx);
                dirty = true;
            }
        });
        self.with_dirty_mut(|dirty_prev| *dirty_prev |= dirty);
        Ok(())
    }

    pub fn sort_by_path(&mut self) {
        if !self.dirs().is_empty() {
            self.with_dirs_mut(|dirs| dirs.sort_unstable_by(|dir1, dir2| dir1.path.cmp(&dir2.path)));
            self.with_dirty_mut(|dirty| *dirty = true);
        }
    }

    pub fn sort_by_score(&mut self, now: Epoch) {
        if !self.dirs().is_empty() {
            self.with_dirs_mut(|dirs| {
                dirs.sort_unstable_by(|dir1: &Dir, dir2: &Dir| {
                    dir1.score(now).total_cmp(&dir2.score(now))
                })
            });
            self.with_dirty_mut(|dirty| *dirty = true);
        }
    }

    pub fn dirty(&self) -> bool {
        *self.borrow_dirty()
    }

    pub fn is_read_only(&self) -> bool {
        *self.borrow_read_only()
    }

    pub fn dirs(&self) -> &[Dir<'_>] {
        self.borrow_dirs()
    }

    fn serialize(dirs: &[Dir<'_>]) -> Result<Vec<u8>> {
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

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add() {
        let data_dir = tempfile::tempdir().unwrap();
        let path = if cfg!(windows) { r"C:\foo\bar" } else { "/foo/bar" };
        let now = 946684800;

        {
            let (mut db, _) = Database::open_dir(data_dir.path()).unwrap();
            db.add(path, 1.0, now).unwrap();
            db.add(path, 1.0, now).unwrap();
            db.save().unwrap();
        }

        {
            let (db, _) = Database::open_dir(data_dir.path()).unwrap();
            assert_eq!(db.dirs().len(), 1);

            let dir = &db.dirs()[0];
            assert_eq!(dir.path, path);
            assert!((dir.rank - 2.0).abs() < 0.01);
            assert_eq!(dir.last_accessed, now);
        }
    }

    #[test]
    fn remove() {
        let data_dir = tempfile::tempdir().unwrap();
        let path = if cfg!(windows) { r"C:\foo\bar" } else { "/foo/bar" };
        let now = 946684800;

        {
            let (mut db, _) = Database::open_dir(data_dir.path()).unwrap();
            db.add(path, 1.0, now).unwrap();
            db.save().unwrap();
        }

        {
            let (mut db, _) = Database::open_dir(data_dir.path()).unwrap();
            assert!(db.remove(path).unwrap());
            db.save().unwrap();
        }

        {
            let (mut db, _) = Database::open_dir(data_dir.path()).unwrap();
            assert!(db.dirs().is_empty());
            assert!(!db.remove(path).unwrap());
            db.save().unwrap();
        }
    }
}
