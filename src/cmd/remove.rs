use anyhow::{Result, bail};

use crate::cmd::{Remove, Run};
use crate::db::Database;
use crate::util;

impl Run for Remove {
    fn run(&self) -> Result<()> {
        let mut db = Database::open()?;
        let resolve_symlinks = crate::config::resolve_symlinks();

        for path in &self.paths {
            if !db.remove(path) {
                let normalized = util::normalize_path(path, resolve_symlinks)?;
                let normalized_str = util::path_to_str(&normalized)?;
                if normalized_str == path || !db.remove(normalized_str) {
                    bail!("path not found in database: {path}")
                }
            }
        }

        db.save()
    }
}
