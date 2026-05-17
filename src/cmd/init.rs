use std::io::{self, Write};

use anyhow::{Context, Result};
use askama::Template;

use crate::cmd::{Init, InitShell, Run};
use crate::config;
use crate::error::BrokenPipeHandler;
use crate::shell::{
    Bash, BashCmd, BashOpts, Elvish, ElvishCmd, ElvishOpts, Fish, FishCmd, FishOpts, Nushell,
    NushellCmd, NushellOpts, Posix, PosixCmd, PosixOpts, Powershell, PowershellCmd,
    PowershellOpts, Tcsh, TcshCmd, TcshOpts, Xonsh, XonshCmd, XonshOpts, Zsh, ZshCmd, ZshOpts,
};

fn render_template<T: Template>(template: &T) -> Result<String> {
    template.render().context("could not render template")
}

fn write_output(source: &str) -> Result<()> {
    writeln!(io::stdout(), "{source}").pipe_exit("stdout")
}

impl Run for Init {
    fn run(&self) -> Result<()> {
        let echo = config::echo();
        let resolve_symlinks = config::resolve_symlinks();

        let source = match self.shell {
            InitShell::Bash => {
                let cmd = if self.no_cmd {
                    None
                } else {
                    Some(BashCmd::new(&self.cmd).map_err(|e| anyhow::anyhow!(e))?)
                };
                let opts = BashOpts::new(cmd, self.hook, echo, resolve_symlinks);
                render_template(&Bash(&opts))?
            }
            InitShell::Zsh => {
                let cmd = if self.no_cmd {
                    None
                } else {
                    Some(ZshCmd::new(&self.cmd).map_err(|e| anyhow::anyhow!(e))?)
                };
                let opts = ZshOpts::new(cmd, self.hook, echo, resolve_symlinks);
                render_template(&Zsh(&opts))?
            }
            InitShell::Fish => {
                let cmd = if self.no_cmd {
                    None
                } else {
                    Some(FishCmd::new(&self.cmd).map_err(|e| anyhow::anyhow!(e))?)
                };
                let opts = FishOpts::new(cmd, self.hook, echo, resolve_symlinks);
                render_template(&Fish(&opts))?
            }
            InitShell::Powershell => {
                let cmd = if self.no_cmd {
                    None
                } else {
                    Some(PowershellCmd::new(&self.cmd).map_err(|e| anyhow::anyhow!(e))?)
                };
                let opts = PowershellOpts::new(cmd, self.hook, echo, resolve_symlinks);
                render_template(&Powershell(&opts))?
            }
            InitShell::Nushell => {
                let cmd = if self.no_cmd {
                    None
                } else {
                    Some(NushellCmd::new(&self.cmd).map_err(|e| anyhow::anyhow!(e))?)
                };
                let opts = NushellOpts::new(cmd, self.hook, echo, resolve_symlinks);
                render_template(&Nushell(&opts))?
            }
            InitShell::Elvish => {
                let cmd = if self.no_cmd {
                    None
                } else {
                    Some(ElvishCmd::new(&self.cmd).map_err(|e| anyhow::anyhow!(e))?)
                };
                let opts = ElvishOpts::new(cmd, self.hook, echo, resolve_symlinks);
                render_template(&Elvish(&opts))?
            }
            InitShell::Tcsh => {
                let cmd = if self.no_cmd {
                    None
                } else {
                    Some(TcshCmd::new(&self.cmd).map_err(|e| anyhow::anyhow!(e))?)
                };
                let opts = TcshOpts::new(cmd, self.hook, echo, resolve_symlinks);
                render_template(&Tcsh(&opts))?
            }
            InitShell::Posix => {
                let cmd = if self.no_cmd {
                    None
                } else {
                    Some(PosixCmd::new(&self.cmd).map_err(|e| anyhow::anyhow!(e))?)
                };
                let opts = PosixOpts::new(cmd, self.hook, echo, resolve_symlinks);
                render_template(&Posix(&opts))?
            }
            InitShell::Xonsh => {
                let cmd = if self.no_cmd {
                    None
                } else {
                    Some(XonshCmd::new(&self.cmd).map_err(|e| anyhow::anyhow!(e))?)
                };
                let opts = XonshOpts::new(cmd, self.hook, echo, resolve_symlinks);
                render_template(&Xonsh(&opts))?
            }
        };

        write_output(&source)
    }
}
