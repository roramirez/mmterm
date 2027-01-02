/// Returns `true` if `--version` or `-V` appears in the given argument iterator.
pub(crate) fn version_requested(mut args: impl Iterator<Item = String>) -> bool {
    args.any(|a| a == "--version" || a == "-V")
}

/// Returns `true` if `--help` or `-h` appears in the given argument iterator.
pub(crate) fn help_requested(mut args: impl Iterator<Item = String>) -> bool {
    args.any(|a| a == "--help" || a == "-h")
}

pub(crate) fn print_help() {
    println!("{}", help_text());
}

/// The text `--help` prints.
pub(crate) fn help_text() -> String {
    format!(
        "mmterm {version}

A cross-platform CPU-rendered terminal emulator.

Usage: mmterm [OPTIONS] [-e <command> [args...]]

Options:
  --version, -V       Print version and exit
  --help,    -h       Print this help and exit
  --debug             Enable debug logging to ~/.mmterm/debug-<ts>.log
  --scope <name>      Use a named session scope (~/.config/mmterm/sessions/<name>.toml)
  --scope=<name>      Same as --scope <name>
  -s <name>           Short form of --scope
  --list-scopes       Print all saved scope names and exit
  --new-theme <name>  Create a theme file from the current theme and exit
  --maximized         Start with the window maximized
  --fullscreen        Start with the window in fullscreen (wins over --maximized)
  --working-directory <dir>
                      Start the first pane in <dir> (also --working-directory=<dir>)
  -e <command> [args...]
                      Run <command> in the first pane instead of the shell; the pane
                      closes when it exits. Must be last: everything after -e
                      belongs to the command

With --working-directory or -e the saved session is neither restored nor
overwritten for that launch.",
        version = env!("MMTERM_VERSION")
    )
}

/// How the window should be sized at startup, when requested on the command line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StartupWindowMode {
    Maximized,
    Fullscreen,
}

/// Extracts the startup window mode from `--maximized` / `--fullscreen`.
///
/// `--fullscreen` takes precedence when both are present.
pub(crate) fn startup_window_mode(args: impl Iterator<Item = String>) -> Option<StartupWindowMode> {
    let mut mode = None;
    for a in args {
        match a.as_str() {
            "--fullscreen" => return Some(StartupWindowMode::Fullscreen),
            "--maximized" => mode = Some(StartupWindowMode::Maximized),
            _ => {}
        }
    }
    mode
}

/// Extracts the `--scope <name>` / `--scope=<name>` / `-s <name>` value from args.
pub(crate) fn scope_from_args(args: impl Iterator<Item = String>) -> Option<String> {
    let args: Vec<String> = args.collect();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--scope" || args[i] == "-s" {
            return args.get(i + 1).cloned();
        }
        if let Some(val) = args[i].strip_prefix("--scope=") {
            return Some(val.to_string());
        }
        i += 1;
    }
    None
}

/// Extracts the `--new-theme <name>` / `--new-theme=<name>` value from args.
/// A missing name yields an empty one, which theme creation rejects.
pub(crate) fn new_theme_from_args(args: impl Iterator<Item = String>) -> Option<String> {
    let args: Vec<String> = args.collect();
    args.iter().enumerate().find_map(|(i, a)| {
        if a == "--new-theme" {
            Some(args.get(i + 1).cloned().unwrap_or_default())
        } else {
            a.strip_prefix("--new-theme=").map(str::to_string)
        }
    })
}

/// What `--new-theme` prints once the file exists.
pub(crate) fn new_theme_message(name: &str, base: &str, path: &str) -> String {
    format!(
        "Created theme \"{name}\" from \"{base}\":
  {path}

Pick it in the config panel (Theme field) or set it in config.toml:
  [theme]
  name = \"{name}\"

While it is the active theme, every save of the file is applied to all tabs."
    )
}

/// Returns `true` if `--list-scopes` appears in the given argument iterator.
pub(crate) fn list_scopes_requested(mut args: impl Iterator<Item = String>) -> bool {
    args.any(|a| a == "--list-scopes")
}

/// Returns the debug log path when `--debug` is in `args`, otherwise `None`.
pub fn debug_log_path(mut args: impl Iterator<Item = String>) -> Option<String> {
    if !args.any(|a| a == "--debug") {
        return None;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    let dir = format!("{home}/.mmterm");
    std::fs::create_dir_all(&dir).ok()?;
    let ts = chrono::Local::now().format("%Y%m%dT%H%M%S");
    Some(format!("{dir}/debug-{ts}.log"))
}

/// The option that ends mmterm's own arguments: what follows is a command.
const COMMAND_FLAG: &str = "-e";
const WORKING_DIRECTORY_FLAG: &str = "--working-directory";

/// The arguments that are mmterm's own: everything before the first `-e`.
/// What follows `-e` belongs to the command it runs, so `mmterm -e ls -h`
/// must not be read as a request for help, nor `-e ssh -s x` as a scope.
pub(crate) fn own_args(args: impl Iterator<Item = String>) -> Vec<String> {
    args.take_while(|a| a != COMMAND_FLAG).collect()
}

/// What the first pane of this launch runs, and where.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LaunchOptions {
    /// `--working-directory`: the directory the first pane starts in.
    pub working_directory: Option<std::path::PathBuf>,
    /// `-e`: program and arguments the first pane runs instead of the shell;
    /// empty means the shell.
    pub command: Vec<String>,
}

impl LaunchOptions {
    /// A launch that asks for a specific first pane is a one-off: it neither
    /// restores the saved session nor writes over it.
    pub(crate) fn is_one_off(&self) -> bool {
        self.working_directory.is_some() || !self.command.is_empty()
    }
}

/// A command line mmterm cannot act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UsageError {
    /// `--working-directory` with no directory after it (or an empty one).
    MissingDirectory,
    /// `-e` with nothing after it.
    MissingCommand,
}

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingDirectory => write!(f, "`--working-directory` needs a directory"),
            Self::MissingCommand => write!(f, "`-e` needs a command to run"),
        }
    }
}

/// Extracts `--working-directory <dir>` / `--working-directory=<dir>` and
/// `-e <command> [args...]` from args.
///
/// `-e` ends mmterm's own options: every argument after it, whatever it looks
/// like, is the command. The directory is returned as written; checking that
/// it exists is [`resolve_working_directory`]'s job. When the directory is
/// given more than once the last one wins.
pub(crate) fn launch_from_args(
    args: impl Iterator<Item = String>,
) -> Result<LaunchOptions, UsageError> {
    let mut launch = LaunchOptions::default();
    let mut args = args;
    while let Some(arg) = args.next() {
        if arg == COMMAND_FLAG {
            launch.command = args.collect();
            if launch.command.is_empty() {
                return Err(UsageError::MissingCommand);
            }
            break;
        }
        let dir = if arg == WORKING_DIRECTORY_FLAG {
            // `-e` right after it is the command flag, not a directory name;
            // a directory really called `-e` needs the `=` form.
            match args.next() {
                Some(next) if next != COMMAND_FLAG => next,
                _ => return Err(UsageError::MissingDirectory),
            }
        } else if let Some(val) = arg
            .strip_prefix(WORKING_DIRECTORY_FLAG)
            .and_then(|rest| rest.strip_prefix('='))
        {
            val.to_string()
        } else {
            continue;
        };
        if dir.is_empty() {
            return Err(UsageError::MissingDirectory);
        }
        launch.working_directory = Some(std::path::PathBuf::from(dir));
    }
    Ok(launch)
}

/// Checks the `--working-directory` value and makes it absolute. A relative
/// path is taken from the directory mmterm was started in. `Err` carries the
/// reason, ready for [`crate::startup::FatalError::WorkingDirectory`].
pub(crate) fn resolve_working_directory(
    dir: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let resolved = std::fs::canonicalize(dir).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "no such directory".to_string(),
        std::io::ErrorKind::PermissionDenied => "permission denied".to_string(),
        _ => e.to_string(),
    })?;
    if resolved.is_dir() {
        Ok(resolved)
    } else {
        Err("not a directory".to_string())
    }
}

#[cfg(test)]
#[path = "cli_test.rs"]
mod tests;
