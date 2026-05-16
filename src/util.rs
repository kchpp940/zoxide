use std::ffi::OsStr;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::SystemTime;
use std::{env, mem};

#[cfg(windows)]
use anyhow::anyhow;
use anyhow::{Context, Result, bail};

use crate::db::{Dir, Epoch};
use crate::error::SilentExit;

pub const SECOND: Epoch = 1;
pub const MINUTE: Epoch = 60 * SECOND;
pub const HOUR: Epoch = 60 * MINUTE;
pub const DAY: Epoch = 24 * HOUR;
pub const WEEK: Epoch = 7 * DAY;
pub const MONTH: Epoch = 30 * DAY;

pub struct Fzf(Command);

impl Fzf {
    const ERR_FZF_NOT_FOUND: &'static str = "could not find fzf, is it installed?";

    pub fn new() -> Result<Self> {
        // On Windows, CreateProcess implicitly searches the current working
        // directory for the executable, which is a potential security issue.
        // Instead, we resolve the path to the executable and then pass it to
        // CreateProcess.
        #[cfg(windows)]
        let program = which::which("fzf.exe").map_err(|_| anyhow!(Self::ERR_FZF_NOT_FOUND))?;
        #[cfg(not(windows))]
        let program = "fzf";

        // TODO: check version of fzf here.

        let mut cmd = Command::new(program);
        cmd.args([
            // Search mode
            "--delimiter=\t",
            "--nth=2",
            // Scripting
            "--read0",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());

        Ok(Fzf(cmd))
    }

    pub fn enable_preview(&mut self) -> &mut Self {
        // Previews are only supported on UNIX.
        if !cfg!(unix) {
            return self;
        }

        self.args([
            // Non-POSIX args are only available on certain operating systems.
            if cfg!(target_os = "linux") {
                r"--preview=\command -p ls -Cp --color=always --group-directories-first {2..}"
            } else {
                r"--preview=\command -p ls -Cp {2..}"
            },
            // Rounded edges don't display correctly on some terminals.
            "--preview-window=down,30%,sharp",
        ])
        .envs([
            // Enables colorized `ls` output on macOS / FreeBSD.
            ("CLICOLOR", "1"),
            // Forces colorized `ls` output when the output is not a
            // TTY (like in fzf's preview window) on macOS /
            // FreeBSD.
            ("CLICOLOR_FORCE", "1"),
            // Ensures that the preview command is run in a
            // POSIX-compliant shell, regardless of what shell the
            // user has selected.
            ("SHELL", "sh"),
        ])
    }

    pub fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.0.args(args);
        self
    }

    pub fn env<K, V>(&mut self, key: K, val: V) -> &mut Self
    where
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        self.0.env(key, val);
        self
    }

    pub fn envs<I, K, V>(&mut self, vars: I) -> &mut Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        self.0.envs(vars);
        self
    }

    pub fn spawn(&mut self) -> Result<FzfChild> {
        match self.0.spawn() {
            Ok(child) => Ok(FzfChild(child)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => bail!(Self::ERR_FZF_NOT_FOUND),
            Err(e) => Err(e).context("could not launch fzf"),
        }
    }
}

pub struct FzfChild(Child);

impl FzfChild {
    pub fn write(&mut self, dir: &Dir, now: Epoch) -> Result<Option<String>> {
        let handle = self.0.stdin.as_mut().unwrap();
        match write!(handle, "{}\0", dir.display().with_score(now).with_separator('\t')) {
            Ok(()) => Ok(None),
            Err(e) if e.kind() == io::ErrorKind::BrokenPipe => self.wait().map(Some),
            Err(e) => Err(e).context("could not write to fzf"),
        }
    }

    pub fn wait(&mut self) -> Result<String> {
        // Drop stdin to prevent deadlock.
        mem::drop(self.0.stdin.take());

        let mut stdout = self.0.stdout.take().unwrap();
        let mut output = String::new();
        stdout.read_to_string(&mut output).context("failed to read from fzf")?;

        let status = self.0.wait().context("wait failed on fzf")?;
        match status.code() {
            Some(0) => Ok(output),
            Some(1) => bail!("no match found"),
            Some(2) => bail!("fzf returned an error"),
            Some(130) => bail!(SilentExit { code: 130 }),
            Some(128..=254) | None => bail!("fzf was terminated"),
            _ => bail!("fzf returned an unknown error"),
        }
    }
}

/// Similar to [`fs::write`], but atomic (best effort on Windows).
pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> Result<()> {
    let path = path.as_ref();
    let contents = contents.as_ref();
    let dir = path.parent().unwrap();

    // Create a tmpfile.
    let (mut tmp_file, tmp_path) = tmpfile(dir)?;
    let result = (|| {
        // Write to the tmpfile.
        _ = tmp_file.set_len(contents.len() as u64);
        tmp_file
            .write_all(contents)
            .with_context(|| format!("could not write to file: {}", tmp_path.display()))?;

        // Set the owner of the tmpfile (UNIX only).
        #[cfg(unix)]
        if let Ok(metadata) = path.metadata() {
            use std::os::unix::fs::{MetadataExt, fchown};

            _ = fchown(&tmp_file, Some(metadata.uid()), Some(metadata.gid()));
        }

        // Close and rename the tmpfile.
        // In some cases, errors from the last write() are reported only on close().
        // Rust ignores errors from close(), since it occurs inside `Drop`. To
        // catch these errors, we manually call `File::sync_all()` first.
        tmp_file
            .sync_all()
            .with_context(|| format!("could not sync writes to file: {}", tmp_path.display()))?;
        mem::drop(tmp_file);
        rename(&tmp_path, path)
    })();
    // In case of an error, delete the tmpfile.
    if result.is_err() {
        _ = fs::remove_file(&tmp_path);
    }
    result
}

/// Atomically create a tmpfile in the given directory.
fn tmpfile(dir: impl AsRef<Path>) -> Result<(File, PathBuf)> {
    const MAX_ATTEMPTS: usize = 5;
    const TMP_NAME_LEN: usize = 16;
    let dir = dir.as_ref();

    let mut attempts = 0;
    loop {
        attempts += 1;

        // Generate a random name for the tmpfile.
        let mut name = String::with_capacity(TMP_NAME_LEN);
        name.push_str("tmp_");
        while name.len() < TMP_NAME_LEN {
            name.push(fastrand::alphanumeric());
        }
        let path = dir.join(name);

        // Atomically create the tmpfile.
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => break Ok((file, path)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempts < MAX_ATTEMPTS => {}
            Err(e) => {
                break Err(e).with_context(|| format!("could not create file: {}", path.display()));
            }
        }
    }
}

/// Similar to [`fs::rename`], but with retries on Windows.
fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> Result<()> {
    let from = from.as_ref();
    let to = to.as_ref();

    const MAX_ATTEMPTS: usize = if cfg!(windows) { 5 } else { 1 };
    let mut attempts = 0;

    loop {
        match fs::rename(from, to) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && attempts < MAX_ATTEMPTS => {
                attempts += 1
            }
            result => {
                break result.with_context(|| {
                    format!("could not rename file: {} -> {}", from.display(), to.display())
                });
            }
        }
    }
}

pub fn canonicalize(path: impl AsRef<Path>) -> Result<PathBuf> {
    dunce::canonicalize(&path)
        .with_context(|| format!("could not resolve path: {}", path.as_ref().display()))
}

pub fn current_dir() -> Result<PathBuf> {
    env::current_dir().context("could not get current directory")
}

pub fn current_time() -> Result<Epoch> {
    let current_time = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .context("system clock set to invalid time")?
        .as_secs();

    Ok(current_time)
}

pub fn path_to_str(path: &impl AsRef<Path>) -> Result<&str> {
    let path = path.as_ref();
    path.to_str().with_context(|| format!("invalid unicode in path: {}", path.display()))
}

/// Returns the absolute version of a path. Like
/// [`std::path::Path::canonicalize`], but doesn't resolve symlinks.
pub fn resolve_path(path: impl AsRef<Path>) -> Result<PathBuf> {
    let path = path.as_ref();
    let base_path;

    let mut components = path.components().peekable();
    let mut stack = Vec::new();

    // initialize root
    if cfg!(windows) {
        use std::path::Prefix;

        fn get_drive_letter(path: impl AsRef<Path>) -> Option<u8> {
            let path = path.as_ref();
            let mut components = path.components();

            match components.next() {
                Some(Component::Prefix(prefix)) => match prefix.kind() {
                    Prefix::Disk(drive_letter) | Prefix::VerbatimDisk(drive_letter) => {
                        Some(drive_letter)
                    }
                    _ => None,
                },
                _ => None,
            }
        }

        fn get_drive_path(drive_letter: u8) -> PathBuf {
            format!(r"{}:\", drive_letter as char).into()
        }

        fn get_drive_relative(drive_letter: u8) -> Result<PathBuf> {
            let path = current_dir()?;
            if Some(drive_letter) == get_drive_letter(&path) {
                return Ok(path);
            }

            if let Some(path) = env::var_os(format!("={}:", drive_letter as char)) {
                return Ok(path.into());
            }

            let path = get_drive_path(drive_letter);
            Ok(path)
        }

        match components.peek() {
            Some(Component::Prefix(prefix)) => match prefix.kind() {
                Prefix::Disk(drive_letter) => {
                    let disk = components.next().unwrap();
                    if components.peek() == Some(&Component::RootDir) {
                        let root = components.next().unwrap();
                        stack.push(disk);
                        stack.push(root);
                    } else {
                        base_path = get_drive_relative(drive_letter)?;
                        stack.extend(base_path.components());
                    }
                }
                Prefix::VerbatimDisk(drive_letter) => {
                    components.next();
                    if components.peek() == Some(&Component::RootDir) {
                        components.next();
                    }

                    base_path = get_drive_path(drive_letter);
                    stack.extend(base_path.components());
                }
                _ => bail!("invalid path: {}", path.display()),
            },
            Some(Component::RootDir) => {
                components.next();

                let current_dir = env::current_dir()?;
                let drive_letter = get_drive_letter(&current_dir).with_context(|| {
                    format!("could not get drive letter: {}", current_dir.display())
                })?;
                base_path = get_drive_path(drive_letter);
                stack.extend(base_path.components());
            }
            _ => {
                base_path = current_dir()?;
                stack.extend(base_path.components());
            }
        }
    } else if components.peek() == Some(&Component::RootDir) {
        let root = components.next().unwrap();
        stack.push(root);
    } else {
        base_path = current_dir()?;
        stack.extend(base_path.components());
    }

    for component in components {
        match component {
            Component::Normal(_) => stack.push(component),
            Component::CurDir => {}
            Component::ParentDir => {
                if stack.last() != Some(&Component::RootDir) {
                    stack.pop();
                }
            }
            Component::Prefix(_) | Component::RootDir => unreachable!(),
        }
    }

    Ok(stack.iter().collect())
}

/// Convert a string to lowercase, with a fast path for ASCII strings.
pub fn to_lowercase(s: impl AsRef<str>) -> String {
    let s = s.as_ref();
    if s.is_ascii() { s.to_ascii_lowercase() } else { s.to_lowercase() }
}

/// A path that has been normalized to match the format used in the database.
/// Can only be created via `normalize_path`, ensuring all paths passing
/// through this type use the same resolution logic.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NormalizedPath(PathBuf);

impl NormalizedPath {
    pub fn as_path(&self) -> &Path {
        &self.0
    }

    pub fn as_os_str(&self) -> &std::ffi::OsStr {
        self.0.as_os_str()
    }

    pub fn to_string_lossy(&self) -> std::borrow::Cow<'_, str> {
        self.0.to_string_lossy()
    }

    #[cfg(test)]
    pub fn from_path_unchecked(path: impl Into<PathBuf>) -> Self {
        NormalizedPath(path.into())
    }
}

impl std::ops::Deref for NormalizedPath {
    type Target = Path;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<Path> for NormalizedPath {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl From<NormalizedPath> for PathBuf {
    fn from(val: NormalizedPath) -> Self {
        val.0
    }
}

/// Normalize a path for comparison with database entries.
/// Uses the same resolution logic as when adding paths to the database.
pub fn normalize_path(path: impl AsRef<Path>, resolve_symlinks: bool) -> Result<NormalizedPath> {
    let path_buf = if resolve_symlinks {
        canonicalize(path)?
    } else {
        resolve_path(path)?
    };
    Ok(NormalizedPath(path_buf))
}

/// Compare two paths component-by-component, handling platform-specific
/// case sensitivity and separator differences.
pub fn path_starts_with(path: &Path, base_dir: &Path) -> bool {
    let mut path_components = path.components();
    let mut base_components = base_dir.components();

    loop {
        match (path_components.next(), base_components.next()) {
            (_, None) => return true,
            (None, _) => return false,
            (Some(pc), Some(bc)) => {
                if !components_equal(pc, bc) {
                    return false;
                }
            }
        }
    }
}

fn components_equal(a: Component<'_>, b: Component<'_>) -> bool {
    match (a, b) {
        (Component::Prefix(a), Component::Prefix(b)) => {
            #[cfg(windows)]
            {
                a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
            }
            #[cfg(not(windows))]
            {
                a == b
            }
        }
        (Component::RootDir, Component::RootDir) => true,
        (Component::CurDir, Component::CurDir) => true,
        (Component::ParentDir, Component::ParentDir) => true,
        (Component::Normal(a), Component::Normal(b)) => {
            #[cfg(windows)]
            {
                a.eq_ignore_ascii_case(b)
            }
            #[cfg(not(windows))]
            {
                a == b
            }
        }
        _ => false,
    }
}

/// Check if a path matches a glob pattern, using platform-consistent
/// case sensitivity. The path should already be normalized.
pub fn path_matches_pattern(path: &str, pattern: &glob::Pattern) -> bool {
    pattern.matches(path)
}

/// An exclude pattern that can be either a literal normalized path
/// or a glob pattern with a normalized root.
#[derive(Debug, Clone)]
pub enum ExcludePattern {
    /// A literal path that has been normalized.
    Literal(NormalizedPath),
    /// A glob pattern with a normalized root path.
    /// The root is the longest prefix without glob special characters,
    /// and the suffix is the remaining glob pattern.
    Glob {
        root: Option<NormalizedPath>,
        suffix: glob::Pattern,
    },
}

impl ExcludePattern {
    /// Create an exclude pattern from a path string.
    /// If the path contains glob special characters, it is split into a
    /// normalized root prefix and a glob suffix. Otherwise, it is fully
    /// normalized and treated as a literal path.
    pub fn from_path_str(path_str: &str, resolve_symlinks: bool) -> Result<Self> {
        if !contains_glob_special_chars(path_str) {
            let normalized = normalize_path(path_str, resolve_symlinks)?;
            return Ok(ExcludePattern::Literal(normalized));
        }

        let (root_str, suffix_str) = split_glob_root_and_suffix(path_str);

        let root = if root_str.is_empty() {
            None
        } else {
            Some(normalize_path(root_str, resolve_symlinks)?)
        };

        let suffix = glob::Pattern::new(suffix_str)
            .with_context(|| format!("invalid glob pattern: {path_str}"))?;

        Ok(ExcludePattern::Glob { root, suffix })
    }

    /// Create an exclude pattern from a path that should be treated as a literal.
    /// The path will be normalized before matching.
    pub fn literal(path: impl AsRef<Path>, resolve_symlinks: bool) -> Result<Self> {
        let normalized = normalize_path(path, resolve_symlinks)?;
        Ok(ExcludePattern::Literal(normalized))
    }

    /// Create an exclude pattern from a glob pattern string.
    #[allow(dead_code)]
    pub fn glob(pattern_str: &str, resolve_symlinks: bool) -> Result<Self> {
        Self::from_path_str(pattern_str, resolve_symlinks)
    }

    /// Check if the given path matches this exclude pattern.
    /// The path should be a normalized path from the database.
    pub fn matches(&self, path: &str) -> bool {
        match self {
            ExcludePattern::Literal(literal) => {
                path_starts_with(Path::new(path), literal.as_path())
            }
            ExcludePattern::Glob { root, suffix } => {
                let remaining: String = match root {
                    Some(root_path) => {
                        let path = Path::new(path);
                        if !path_starts_with(path, root_path.as_path()) {
                            return false;
                        }
                        let root_str = root_path.as_path().to_string_lossy();
                        let path_str = path.to_string_lossy();
                        if path_str.len() <= root_str.len() {
                            return false;
                        }
                        let after_root = &path_str[root_str.len()..];
                        after_root.strip_prefix('/').unwrap_or(after_root).to_string()
                    }
                    None => path.to_string(),
                };
                path_matches_pattern(&remaining, suffix)
            }
        }
    }
}

/// Check if a string contains glob special characters: *, ?, [, ]
fn contains_glob_special_chars(s: &str) -> bool {
    s.chars().any(|c| matches!(c, '*' | '?' | '[' | ']'))
}

/// Split a glob pattern into a root prefix (without glob special chars)
/// and a suffix (the remaining glob pattern).
///
/// For example:
/// - `/home/user/*/foo` → (`/home/user`, `*/foo`)
/// - `~/projects/**/target` → (`~/projects`, `**/target`)
/// - `*.rs` → (``, `*.rs`)
/// - `/foo/bar` → (`/foo/bar`, ``)
fn split_glob_root_and_suffix(pattern: &str) -> (&str, &str) {
    let mut last_separator_idx = 0;
    let mut split_idx = 0;
    let mut chars = pattern.char_indices();

    while let Some((idx, c)) = chars.next() {
        if matches!(c, '*' | '?' | '[' | ']') {
            split_idx = last_separator_idx;
            break;
        }
        if c == '/' || c == '\\' {
            last_separator_idx = idx + 1;
        }
        split_idx = idx + c.len_utf8();
    }

    if split_idx == 0 {
        ("", pattern)
    } else if split_idx == pattern.len() {
        if pattern == "/" || pattern == "\\" {
            (pattern, "")
        } else {
            let root = pattern.strip_suffix('/').unwrap_or(pattern);
            let root = root.strip_suffix('\\').unwrap_or(root);
            (root, "")
        }
    } else {
        let root = &pattern[..split_idx];
        let root = root.strip_suffix('/').unwrap_or(root);
        let root = root.strip_suffix('\\').unwrap_or(root);
        let suffix = &pattern[split_idx..];
        (root, suffix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("/home/user/*/foo", "/home/user", "*/foo")]
    #[case("/home/user/**/target", "/home/user", "**/target")]
    #[case("*.rs", "", "*.rs")]
    #[case("/foo/bar", "/foo/bar", "")]
    #[case("/foo/bar/", "/foo/bar", "")]
    #[case("~/projects/*/src", "~/projects", "*/src")]
    #[case("/a/b/c?/d", "/a/b", "c?/d")]
    #[case("/a/b/[cd]/e", "/a/b", "[cd]/e")]
    #[case("C:\\Users\\*\\Documents", "C:\\Users", "*\\Documents")]
    #[case("/", "/", "")]
    #[case("/a/b/*", "/a/b", "*")]
    #[case("/a/b*/c", "/a", "b*/c")]
    fn test_split_glob_root_and_suffix(
        #[case] pattern: &str,
        #[case] expected_root: &str,
        #[case] expected_suffix: &str,
    ) {
        let (root, suffix) = split_glob_root_and_suffix(pattern);
        assert_eq!(root, expected_root);
        assert_eq!(suffix, expected_suffix);
    }

    #[rstest]
    #[case("/home/user/*/foo", true)]
    #[case("*.rs", true)]
    #[case("/home/user/foo", false)]
    #[case("/a/b/c?/d", true)]
    #[case("/a/b/[cd]/e", true)]
    #[case("/foo/bar", false)]
    fn test_contains_glob_special_chars(
        #[case] s: &str,
        #[case] expected: bool,
    ) {
        assert_eq!(contains_glob_special_chars(s), expected);
    }
}
