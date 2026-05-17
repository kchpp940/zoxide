use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use anyhow::{Context, Result, bail};

/// Custom error type for early exit.
#[derive(Debug)]
pub struct SilentExit {
    pub code: u8,
}

impl Display for SilentExit {
    fn fmt(&self, _: &mut Formatter<'_>) -> fmt::Result {
        Ok(())
    }
}

impl Error for SilentExit {}

#[derive(Debug)]
pub enum FzfExit {
    Success(String),
    NoMatch,
    Cancel,
    Error,
    Terminated(u8),
    BrokenPipe,
    Unknown,
}

impl Display for FzfExit {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            FzfExit::Success(_) => Ok(()),
            FzfExit::NoMatch => Ok(()),
            FzfExit::Cancel => Ok(()),
            FzfExit::Error => f.write_str("fzf returned an error"),
            FzfExit::Terminated(_) => f.write_str("fzf was terminated"),
            FzfExit::BrokenPipe => Ok(()),
            FzfExit::Unknown => f.write_str("fzf returned an unknown error"),
        }
    }
}

impl Error for FzfExit {}

impl FzfExit {
    pub fn exit_code(&self) -> u8 {
        match self {
            FzfExit::Success(_) => 0,
            FzfExit::NoMatch => 1,
            FzfExit::Cancel => 130,
            FzfExit::Error => 1,
            FzfExit::Terminated(sig) => 128 + sig,
            FzfExit::BrokenPipe => 1,
            FzfExit::Unknown => 1,
        }
    }

    pub fn is_success(&self) -> bool {
        matches!(self, FzfExit::Success(_))
    }

    pub fn is_silent(&self) -> bool {
        matches!(self, FzfExit::NoMatch | FzfExit::Cancel | FzfExit::BrokenPipe)
    }

    pub fn should_save(&self) -> bool {
        self.is_success()
    }
}

pub trait BrokenPipeHandler {
    fn pipe_exit(self, device: &str) -> Result<()>;
}

impl BrokenPipeHandler for io::Result<()> {
    fn pipe_exit(self, device: &str) -> Result<()> {
        match self {
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => bail!(SilentExit { code: 0 }),
            result => result.with_context(|| format!("could not write to {device}")),
        }
    }
}
