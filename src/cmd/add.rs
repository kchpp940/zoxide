use anyhow::Result;

use crate::cmd::{Add, Run};
use crate::db::Database;
use crate::{config, util};

impl Run for Add {
    fn run(&self) -> Result<()> {
        let exclude_dirs = config::exclude_dirs()?;
        let max_age = config::maxage()?;
        let now = util::current_time()?;

        let mut db = Database::open()?;

        for path in &self.paths {
            let path =
                if config::resolve_symlinks() { util::canonicalize } else { util::resolve_path }(
                    path,
                )?;
            let path_str = util::path_to_str(&path)?;

            // Ignore path if it's in the exclude list.
            if exclude_dirs.iter().any(|glob| glob.matches(path_str)) {
                continue;
            }

            // Validate the path - this ensures it's an absolute path to an existing
            // directory with no control characters.
            let validated_path = util::validate_path(path_str)
                .map_err(|e| anyhow::anyhow!("{e}: {path_str}"))?;

            let by = self.score.unwrap_or(1.0);
            db.add_update(validated_path, by, now);
        }

        if db.dirty() {
            db.age(max_age);
        }
        db.save()
    }
}
