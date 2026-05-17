#![allow(clippy::single_component_path_imports)]

mod cmd;
mod config;
mod db;
mod error;
mod import;
mod shell;
mod util;

use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

use clap::Parser;

use crate::cmd::{Cmd, Run};
use crate::error::{FzfExit, SilentExit};

pub fn main() -> ExitCode {
    // Forcibly disable backtraces.
    unsafe { env::remove_var("RUST_LIB_BACKTRACE") };
    unsafe { env::remove_var("RUST_BACKTRACE") };

    match Cmd::parse().run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            if let Some(SilentExit { code }) = e.downcast_ref::<SilentExit>() {
                return (*code).into();
            }
            if let Some(exit) = e.downcast_ref::<FzfExit>() {
                if exit.is_silent() {
                    return exit.exit_code().into();
                } else {
                    _ = writeln!(io::stderr(), "zoxide: {exit}");
                    return ExitCode::FAILURE;
                }
            }
            _ = writeln!(io::stderr(), "zoxide: {e:?}");
            ExitCode::FAILURE
        }
    }
}
