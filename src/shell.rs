

use crate::cmd::InitHook;

pub trait ShellCmd {
    fn validate(cmd: &str) -> Result<(), String>;
    fn keywords() -> &'static [&'static str];
}

macro_rules! define_shell_cmd {
    ($name:ident, $validate_fn:expr, $keywords:expr) => {
        #[derive(Debug, Clone, Eq, PartialEq)]
        pub struct $name<'a>(&'a str);

        impl<'a> $name<'a> {
            pub fn new(cmd: &'a str) -> Result<Self, String> {
                <Self as ShellCmd>::validate(cmd)?;
                Ok(Self(cmd))
            }
        }

        impl<'a> ShellCmd for $name<'a> {
            fn validate(cmd: &str) -> Result<(), String> {
                if cmd.is_empty() {
                    return Err("command name cannot be empty".to_string());
                }
                $validate_fn(cmd)?;
                let keywords = <Self as ShellCmd>::keywords();
                if keywords.contains(&cmd) {
                    return Err(format!(
                        "invalid command name '{}': '{}' is a shell keyword",
                        cmd, cmd
                    ));
                }
                Ok(())
            }

            fn keywords() -> &'static [&'static str] {
                $keywords
            }
        }
    };
}

fn validate_posix_identifier(cmd: &str) -> Result<(), String> {
    let mut chars = cmd.chars();
    let first_char = chars.next().unwrap();
    if !first_char.is_ascii_alphabetic() && first_char != '_' {
        return Err(format!(
            "invalid command name '{}': must start with a letter or underscore",
            cmd
        ));
    }
    for c in chars {
        if !c.is_ascii_alphanumeric() && c != '_' {
            return Err(format!(
                "invalid command name '{}': must contain only letters, digits, and underscores",
                cmd
            ));
        }
    }
    Ok(())
}

fn validate_powershell_identifier(cmd: &str) -> Result<(), String> {
    let mut chars = cmd.chars();
    let first_char = chars.next().unwrap();
    if !first_char.is_ascii_alphabetic() && first_char != '_' && first_char != '-' {
        return Err(format!(
            "invalid command name '{}': must start with a letter, underscore, or hyphen",
            cmd
        ));
    }
    for c in chars {
        if !c.is_ascii_alphanumeric() && c != '_' && c != '-' {
            return Err(format!(
                "invalid command name '{}': must contain only letters, digits, underscores, and hyphens",
                cmd
            ));
        }
    }
    Ok(())
}

fn validate_hyphen_identifier(cmd: &str) -> Result<(), String> {
    let mut chars = cmd.chars();
    let first_char = chars.next().unwrap();
    if !first_char.is_ascii_alphabetic() && first_char != '_' {
        return Err(format!(
            "invalid command name '{}': must start with a letter or underscore",
            cmd
        ));
    }
    for c in chars {
        if !c.is_ascii_alphanumeric() && c != '_' && c != '-' {
            return Err(format!(
                "invalid command name '{}': must contain only letters, digits, underscores, and hyphens",
                cmd
            ));
        }
    }
    Ok(())
}

const POSIX_KEYWORDS: &[&str] = &[
    "!", "alias", "and", "bg", "bind", "break", "builtin", "case", "cd", "command",
    "compgen", "complete", "continue", "declare", "dirs", "disown", "do", "done",
    "echo", "elif", "else", "enable", "eval", "exec", "exit", "export", "false",
    "fc", "fg", "fi", "for", "function", "getopts", "hash", "help", "history",
    "if", "in", "jobs", "kill", "let", "local", "logout", "popd", "printf",
    "pushd", "pwd", "read", "readonly", "return", "set", "shift", "source",
    "suspend", "test", "then", "time", "times", "trap", "true", "type", "typeset",
    "ulimit", "umask", "unalias", "unset", "until", "wait", "while",
];

const ZSH_KEYWORDS: &[&str] = &[
    "!", "alias", "and", "autoload", "bg", "bindkey", "break", "builtin", "case",
    "cd", "command", "compctl", "compdef", "compinit", "continue", "declare",
    "dirs", "disown", "do", "done", "echo", "elif", "else", "emulate", "enable",
    "eval", "exec", "exit", "export", "false", "fc", "fg", "fi", "for", "foreach",
    "function", "getopts", "hash", "history", "if", "in", "jobs", "kill", "let",
    "limit", "local", "logout", "popd", "printf", "pushd", "pwd", "r", "read",
    "readonly", "rehash", "return", "sched", "set", "setopt", "shift", "source",
    "suspend", "test", "then", "time", "times", "trap", "true", "type", "typeset",
    "ulimit", "umask", "unalias", "unset", "unsetopt", "until", "wait", "whence",
    "where", "which", "while", "zcompile", "zmodload", "zstyle",
];

const FISH_KEYWORDS: &[&str] = &[
    "!", "and", "begin", "bg", "bind", "block", "break", "builtin", "case", "cd",
    "command", "commandline", "complete", "continue", "count", "dirh", "dirs",
    "disown", "echo", "else", "emit", "end", "eval", "exec", "exit", "false",
    "fg", "fish", "fish_config", "fish_indent", "fish_pager", "fish_prompt",
    "fish_right_prompt", "fish_update_completions", "for", "function", "functions",
    "help", "history", "if", "in", "isatty", "jobs", "kill", "math", "nextd",
    "not", "open", "or", "popd", "prevd", "printf", "pushd", "pwd", "random",
    "read", "return", "set", "set_color", "source", "status", "string", "switch",
    "test", "then", "time", "true", "type", "ulimit", "umask", "vared", "wait",
    "while",
];

const POWERSHELL_KEYWORDS: &[&str] = &[
    "begin", "break", "catch", "class", "continue", "data", "define", "do",
    "dynamicparam", "else", "elseif", "end", "exit", "filter", "finally", "for",
    "foreach", "from", "function", "if", "in", "param", "process", "return",
    "switch", "throw", "trap", "try", "until", "using", "var", "while",
];

const NUSHELL_KEYWORDS: &[&str] = &[
    "alias", "and", "break", "catch", "continue", "def", "else", "export", "for",
    "if", "in", "let", "loop", "match", "mut", "not", "or", "return", "source",
    "try", "use", "while", "with-env",
];

const ELVISH_KEYWORDS: &[&str] = &[
    "and", "break", "catch", "continue", "del", "do", "else", "elif", "fn", "for",
    "if", "in", "not", "or", "return", "set", "tmp", "try", "use", "while",
];

const TCSH_KEYWORDS: &[&str] = &[
    "alias", "alloc", "bg", "bindkey", "break", "breaksw", "builtins", "case",
    "cd", "chdir", "command", "complete", "continue", "default", "dirs", "echo",
    "echotc", "else", "end", "endif", "endsw", "eval", "exec", "exit", "fg",
    "filetest", "foreach", "glob", "goto", "hashstat", "history", "hup", "if",
    "jobs", "kill", "limit", "log", "login", "logout", "ls-F", "nice", "nohup",
    "notify", "onintr", "popd", "printenv", "printf", "pushd", "pwd", "read",
    "rehash", "repeat", "return", "sched", "set", "setenv", "settc", "setty",
    "shift", "source", "stop", "suspend", "switch", "telltc", "then", "time",
    "umask", "unalias", "unhash", "unlimit", "unset", "unsetenv", "wait", "where",
    "while",
];

const XONSH_KEYWORDS: &[&str] = &[
    "and", "as", "assert", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "exec", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "print", "raise",
    "return", "try", "while", "with", "yield", "cd", "execx", "evalx", "source",
];

define_shell_cmd!(BashCmd, validate_posix_identifier, POSIX_KEYWORDS);
define_shell_cmd!(ZshCmd, validate_posix_identifier, ZSH_KEYWORDS);
define_shell_cmd!(FishCmd, validate_hyphen_identifier, FISH_KEYWORDS);
define_shell_cmd!(PowershellCmd, validate_powershell_identifier, POWERSHELL_KEYWORDS);
define_shell_cmd!(NushellCmd, validate_hyphen_identifier, NUSHELL_KEYWORDS);
define_shell_cmd!(ElvishCmd, validate_hyphen_identifier, ELVISH_KEYWORDS);
define_shell_cmd!(TcshCmd, validate_posix_identifier, TCSH_KEYWORDS);
define_shell_cmd!(PosixCmd, validate_posix_identifier, POSIX_KEYWORDS);
define_shell_cmd!(XonshCmd, validate_posix_identifier, XONSH_KEYWORDS);

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RenderedCmd {
    pub name: String,
    pub interactive_name: String,
    pub alias_defs: String,
    pub completions: String,
}

impl<'a> BashCmd<'a> {
    pub fn render(self) -> RenderedCmd {
        let name = self.0.to_string();
        let interactive_name = format!("{}i", self.0);
        let alias_defs = format!(
            "\\builtin unalias {name} &>/dev/null || \\builtin true\n\
function {name}() {{\n    __zoxide_z \"$@\"\n}}\n\n\
\\builtin unalias {interactive_name} &>/dev/null || \\builtin true\n\
function {interactive_name}() {{\n    __zoxide_zi \"$@\"\n}}",
            name = name,
            interactive_name = interactive_name
        );
        let completions = format!(
            "\\builtin complete -F __zoxide_z_complete -o filenames -- {name}\n\
\\builtin complete -r {interactive_name} &>/dev/null || \\builtin true",
            name = name,
            interactive_name = interactive_name
        );
        RenderedCmd { name, interactive_name, alias_defs, completions }
    }
}

impl<'a> PosixCmd<'a> {
    pub fn render(self) -> RenderedCmd {
        let name = self.0.to_string();
        let interactive_name = format!("{}i", self.0);
        let alias_defs = format!(
            "\\command unalias {name} >/dev/null 2>&1 || \\true\n\
{name}() {{\n    __zoxide_z \"$@\"\n}}\n\n\
\\command unalias {interactive_name} >/dev/null 2>&1 || \\true\n\
{interactive_name}() {{\n    __zoxide_zi \"$@\"\n}}",
            name = name,
            interactive_name = interactive_name
        );
        RenderedCmd { name, interactive_name, alias_defs, completions: String::new() }
    }
}

impl<'a> ZshCmd<'a> {
    pub fn render(self) -> RenderedCmd {
        let name = self.0.to_string();
        let interactive_name = format!("{}i", self.0);
        let alias_defs = format!(
            "function {name}() {{\n    __zoxide_z \"$@\"\n}}\n\n\
function {interactive_name}() {{\n    __zoxide_zi \"$@\"\n}}",
            name = name,
            interactive_name = interactive_name
        );
        let completions = format!(
            "[[ \"${{+functions[compdef]}}\" -ne 0 ]] && \\compdef __zoxide_z_complete {name}",
            name = name
        );
        RenderedCmd { name, interactive_name, alias_defs, completions }
    }
}

impl<'a> FishCmd<'a> {
    pub fn render(self) -> RenderedCmd {
        let name = self.0.to_string();
        let interactive_name = format!("{}i", self.0);
        let alias_defs = format!(
            "abbr --erase {name} &>/dev/null\n\
complete --erase --command {name}\n\
alias {name}=__zoxide_z\n\n\
abbr --erase {interactive_name} &>/dev/null\n\
complete --erase --command {interactive_name}\n\
alias {interactive_name}=__zoxide_zi",
            name = name,
            interactive_name = interactive_name
        );
        RenderedCmd { name, interactive_name, alias_defs, completions: String::new() }
    }
}

impl<'a> PowershellCmd<'a> {
    pub fn render(self) -> RenderedCmd {
        let name = self.0.to_string();
        let interactive_name = format!("{}i", self.0);
        let alias_defs = format!(
            "Microsoft.PowerShell.Utility\\Set-Alias -Name {name} -Value __zoxide_z -Option AllScope -Scope Global -Force\n\
Microsoft.PowerShell.Utility\\Set-Alias -Name {interactive_name} -Value __zoxide_zi -Option AllScope -Scope Global -Force",
            name = name,
            interactive_name = interactive_name
        );
        RenderedCmd { name, interactive_name, alias_defs, completions: String::new() }
    }
}

impl<'a> NushellCmd<'a> {
    pub fn render(self) -> RenderedCmd {
        let name = self.0.to_string();
        let interactive_name = format!("{}i", self.0);
        let alias_defs = format!(
            "alias {name} = __zoxide_z\n\
alias {interactive_name} = __zoxide_zi",
            name = name,
            interactive_name = interactive_name
        );
        RenderedCmd { name, interactive_name, alias_defs, completions: String::new() }
    }
}

impl<'a> ElvishCmd<'a> {
    pub fn render(self) -> RenderedCmd {
        let name = self.0.to_string();
        let interactive_name = format!("{}i", self.0);
        let alias_defs = format!(
            "edit:add-var {name}~ $__zoxide_z~\n\
edit:add-var {interactive_name}~ $__zoxide_zi~",
            name = name,
            interactive_name = interactive_name
        );
        let completions = format!(
            "set edit:completion:arg-completer[{name}] = $__zoxide_z_complete~",
            name = name
        );
        RenderedCmd { name, interactive_name, alias_defs, completions }
    }
}

impl<'a> TcshCmd<'a> {
    pub fn render(self) -> RenderedCmd {
        let name = self.0.to_string();
        let interactive_name = format!("{}i", self.0);
        let alias_defs = format!(
            "alias {name} __zoxide_z\n\
alias {interactive_name} __zoxide_zi",
            name = name,
            interactive_name = interactive_name
        );
        RenderedCmd { name, interactive_name, alias_defs, completions: String::new() }
    }
}

impl<'a> XonshCmd<'a> {
    pub fn render(self) -> RenderedCmd {
        let name = self.0.to_string();
        let interactive_name = format!("{}i", self.0);
        let alias_defs = format!(
            "builtins.aliases[\"{name}\"] = __zoxide_z  # type: ignore  # pylint:disable=no-member\n\
builtins.aliases[\"{interactive_name}\"] = __zoxide_zi  # type: ignore  # pylint:disable=no-member",
            name = name,
            interactive_name = interactive_name
        );
        RenderedCmd { name, interactive_name, alias_defs, completions: String::new() }
    }
}

macro_rules! make_opts {
    ($name:ident, $cmd_ty:ident) => {
        #[derive(Debug, Eq, PartialEq)]
        pub struct $name<'a> {
            pub cmd: Option<RenderedCmd>,
            pub hook: InitHook,
            pub echo: bool,
            pub resolve_symlinks: bool,
            pub _marker: std::marker::PhantomData<&'a $cmd_ty<'a>>,
        }

        impl<'a> $name<'a> {
            pub fn new(
                cmd: Option<$cmd_ty<'a>>,
                hook: InitHook,
                echo: bool,
                resolve_symlinks: bool,
            ) -> Self {
                Self {
                    cmd: cmd.map(|c| c.render()),
                    hook,
                    echo,
                    resolve_symlinks,
                    _marker: std::marker::PhantomData,
                }
            }
        }
    };
}

make_opts!(BashOpts, BashCmd);
make_opts!(ZshOpts, ZshCmd);
make_opts!(FishOpts, FishCmd);
make_opts!(PowershellOpts, PowershellCmd);
make_opts!(NushellOpts, NushellCmd);
make_opts!(ElvishOpts, ElvishCmd);
make_opts!(TcshOpts, TcshCmd);
make_opts!(PosixOpts, PosixCmd);
make_opts!(XonshOpts, XonshCmd);

macro_rules! make_template {
    ($name:ident, $opts_ty:ident, $path:expr) => {
        #[derive(::std::fmt::Debug, ::askama::Template)]
        #[template(path = $path)]
        pub struct $name<'a>(pub &'a $opts_ty<'a>);

        impl<'a> ::std::ops::Deref for $name<'a> {
            type Target = $opts_ty<'a>;
            fn deref(&self) -> &Self::Target {
                self.0
            }
        }
    };
}

make_template!(Bash, BashOpts, "bash.txt");
make_template!(Elvish, ElvishOpts, "elvish.txt");
make_template!(Fish, FishOpts, "fish.txt");
make_template!(Nushell, NushellOpts, "nushell.txt");
make_template!(Posix, PosixOpts, "posix.txt");
make_template!(Powershell, PowershellOpts, "powershell.txt");
make_template!(Tcsh, TcshOpts, "tcsh.txt");
make_template!(Xonsh, XonshOpts, "xonsh.txt");
make_template!(Zsh, ZshOpts, "zsh.txt");

#[cfg(feature = "nix-dev")]
#[cfg(test)]
mod tests {
    use askama::Template;
    use assert_cmd::Command;
    use rstest::rstest;
    use rstest_reuse::{apply, template};

    use super::*;

    #[template]
    #[rstest]
    fn opts(
        #[values(None, Some("z"))] cmd: Option<&str>,
        #[values(InitHook::None, InitHook::Prompt, InitHook::Pwd)] hook: InitHook,
        #[values(false, true)] echo: bool,
        #[values(false, true)] resolve_symlinks: bool,
    ) {
    }

    #[apply(opts)]
    fn bash_bash(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| BashCmd::new(c).ok());
        let opts = BashOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Bash(&opts).render().unwrap();
        Command::new("bash")
            .args(["--noprofile", "--norc", "-e", "-u", "-o", "pipefail", "-c", &source])
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn bash_shellcheck(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| BashCmd::new(c).ok());
        let opts = BashOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Bash(&opts).render().unwrap();

        Command::new("shellcheck")
            .args(["--enable=all", "-"])
            .write_stdin(source)
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn bash_shfmt(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| BashCmd::new(c).ok());
        let opts = BashOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let mut source = Bash(&opts).render().unwrap();
        source.push('\n');

        Command::new("shfmt")
            .args(["--diff", "--indent=4", "--language-dialect=bash", "--simplify", "-"])
            .write_stdin(source)
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn elvish_elvish(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| ElvishCmd::new(c).ok());
        let opts = ElvishOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let mut source = String::new();

        for line in Elvish(&opts).render().unwrap().lines().filter(|line| !line.contains("edit:")) {
            source.push_str(line);
            source.push('\n');
        }

        Command::new("elvish")
            .args(["-c", &source, "-norc"])
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn fish_no_builtin_abbr(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| FishCmd::new(c).ok());
        let opts = FishOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Fish(&opts).render().unwrap();
        assert!(
            !source.contains("builtin abbr"),
            "`builtin abbr` does not work on older versions of Fish"
        );
    }

    #[apply(opts)]
    fn fish_fish(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| FishCmd::new(c).ok());
        let opts = FishOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Fish(&opts).render().unwrap();

        let tempdir = tempfile::tempdir().unwrap();
        let tempdir = tempdir.path().to_str().unwrap();

        Command::new("fish")
            .env("HOME", tempdir)
            .args(["--command", &source, "--no-config", "--private"])
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn fish_fishindent(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| FishCmd::new(c).ok());
        let opts = FishOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let mut source = Fish(&opts).render().unwrap();
        source.push('\n');

        let tempdir = tempfile::tempdir().unwrap();
        let tempdir = tempdir.path().to_str().unwrap();

        Command::new("fish_indent")
            .env("HOME", tempdir)
            .write_stdin(source.to_string())
            .assert()
            .success()
            .stdout(source)
            .stderr("");
    }

    #[apply(opts)]
    fn nushell_nushell(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| NushellCmd::new(c).ok());
        let opts = NushellOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Nushell(&opts).render().unwrap();

        let tempdir = tempfile::tempdir().unwrap();
        let tempdir = tempdir.path();

        let assert = Command::new("nu")
            .env("HOME", tempdir)
            .args(["--commands", &source])
            .assert()
            .success()
            .stderr("");

        if opts.hook != InitHook::Pwd {
            assert.stdout("");
        }
    }

    #[apply(opts)]
    fn posix_bash(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| PosixCmd::new(c).ok());
        let opts = PosixOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Posix(&opts).render().unwrap();

        let assert = Command::new("bash")
            .args(["--posix", "--noprofile", "--norc", "-e", "-u", "-o", "pipefail", "-c", &source])
            .assert()
            .success()
            .stderr("");
        if opts.hook != InitHook::Pwd {
            assert.stdout("");
        }
    }

    #[apply(opts)]
    fn posix_dash(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| PosixCmd::new(c).ok());
        let opts = PosixOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Posix(&opts).render().unwrap();

        let assert =
            Command::new("dash").args(["-e", "-u", "-c", &source]).assert().success().stderr("");
        if opts.hook != InitHook::Pwd {
            assert.stdout("");
        }
    }

    #[apply(opts)]
    fn posix_shellcheck(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| PosixCmd::new(c).ok());
        let opts = PosixOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Posix(&opts).render().unwrap();

        Command::new("shellcheck")
            .args(["--enable=all", "-"])
            .write_stdin(source)
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn posix_shfmt(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| PosixCmd::new(c).ok());
        let opts = PosixOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let mut source = Posix(&opts).render().unwrap();
        source.push('\n');

        Command::new("shfmt")
            .args(["--diff", "--indent=4", "--language-dialect=posix", "--simplify", "-"])
            .write_stdin(source)
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn powershell_pwsh(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| PowershellCmd::new(c).ok());
        let opts = PowershellOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let mut source = "Set-StrictMode -Version latest\n".to_string();
        Powershell(&opts).render_into(&mut source).unwrap();

        Command::new("pwsh")
            .args(["-NoLogo", "-NonInteractive", "-NoProfile", "-Command", &source])
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn tcsh_tcsh(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| TcshCmd::new(c).ok());
        let opts = TcshOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Tcsh(&opts).render().unwrap();

        Command::new("tcsh")
            .args(["-e", "-f", "-s"])
            .write_stdin(source)
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn xonsh_black(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| XonshCmd::new(c).ok());
        let opts = XonshOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let mut source = Xonsh(&opts).render().unwrap();
        source.push('\n');

        Command::new("black")
            .args(["--check", "--diff", "-"])
            .write_stdin(source)
            .assert()
            .success()
            .stdout("");
    }

    #[apply(opts)]
    fn xonsh_mypy(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| XonshCmd::new(c).ok());
        let opts = XonshOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Xonsh(&opts).render().unwrap();

        Command::new("mypy").args(["--command", &source, "--strict"]).assert().success().stderr("");
    }

    #[apply(opts)]
    fn xonsh_pylint(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| XonshCmd::new(c).ok());
        let opts = XonshOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let mut source = Xonsh(&opts).render().unwrap();
        source.push('\n');

        Command::new("pylint")
            .args(["--from-stdin", "--persistent=n", "zoxide"])
            .write_stdin(source)
            .assert()
            .success()
            .stderr("");
    }

    #[apply(opts)]
    fn xonsh_xonsh(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| XonshCmd::new(c).ok());
        let opts = XonshOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Xonsh(&opts).render().unwrap();

        let tempdir = tempfile::tempdir().unwrap();
        let tempdir = tempdir.path().to_str().unwrap();

        Command::new("xonsh")
            .args(["-c", &source, "--no-rc"])
            .env("HOME", tempdir)
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn zsh_shellcheck(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| ZshCmd::new(c).ok());
        let opts = ZshOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Zsh(&opts).render().unwrap();

        Command::new("shellcheck")
            .args(["--enable=all", "-"])
            .write_stdin(source)
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }

    #[apply(opts)]
    fn zsh_zsh(cmd: Option<&str>, hook: InitHook, echo: bool, resolve_symlinks: bool) {
        let validated_cmd = cmd.and_then(|c| ZshCmd::new(c).ok());
        let opts = ZshOpts::new(validated_cmd, hook, echo, resolve_symlinks);
        let source = Zsh(&opts).render().unwrap();

        Command::new("zsh")
            .args(["-e", "-u", "-o", "pipefail", "--no-globalrcs", "--no-rcs", "-c", &source])
            .assert()
            .success()
            .stdout("")
            .stderr("");
    }
}
