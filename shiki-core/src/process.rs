//! Tiny process-environment helpers shared by anything that needs to know
//! whether an external binary is available, without executing it — plus
//! `run_with_timeout`, for the cases (voice recording, the new-notebook
//! wizard's `gh` preflight checks) that *do* need to actually run one, safely.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Removes shiki's passphrase environment variables from a child process.
/// External tools an editor, ssh or a publish binary never need them, and
/// anything that can read the child's environment (or its descendants) would
/// otherwise receive the notebook passphrase.
pub fn strip_passphrase_env(cmd: &mut Command) {
    cmd.env_remove("SHIKI_PASSPHRASE");
    cmd.env_remove("SHIKI_NEW_PASSPHRASE");
}

/// Whether `bin` exists somewhere on `$PATH` — a plain lookup, deliberately
/// not executing it (a `--version` probe could hang or have side effects for
/// an arbitrary configured/external binary). Shared by `shiki doctor` and
/// `publish::ensure_binary` so there's exactly one `$PATH` scan implementation,
/// not two copies that could drift.
pub fn on_path(bin: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    // Windows executables almost always carry an extension (`git.exe`, and
    // shims like VS Code's `code.cmd`), so a bare name has to be resolved
    // through `PATHEXT` there — checking for a file literally named `git`
    // missed every one of them. The exact-name scan stays as a fallback for
    // anything the resolver doesn't claim (an explicit path, a name that
    // already carries its extension), so no previously-found binary is lost.
    #[cfg(windows)]
    {
        let pathext = std::env::var("PATHEXT").ok();
        if resolve_on_path(bin, &path_var, pathext.as_deref()).is_some() {
            return true;
        }
    }
    std::env::split_paths(&path_var).any(|dir| dir.join(bin).is_file())
}

/// Resolves a bare program name against a `$PATH` value the way Windows
/// does: each directory in order, and within it each `$PATHEXT` extension in
/// order (`code` → `code.EXE`, `code.CMD`, …). A name that already carries
/// an extension is looked up verbatim; a name containing a path separator
/// is never resolved here — it's already a path, and the caller passes it
/// through unchanged. The extensionless file is deliberately *not* a
/// candidate: VS Code's `bin` dir also holds an extensionless `code` shell
/// script (meant for Git Bash), which `CreateProcess` cannot run — the
/// `code.cmd` beside it is the Windows entry point.
///
/// `path_env`/`pathext` are passed in explicitly (not read from the
/// environment) so this is unit-testable on any OS — the same seam
/// `agent_connect::find_shiki_mcp_on_path` uses. Only the Windows callers
/// consume the result for real; everywhere else this exists for its tests.
pub fn resolve_on_path(
    program: &str,
    path_env: &std::ffi::OsStr,
    pathext: Option<&str>,
) -> Option<std::path::PathBuf> {
    if program.is_empty() || program.contains(['/', '\\']) {
        return None;
    }
    let candidates: Vec<String> = if program_extension(program).is_some() {
        vec![program.to_string()]
    } else {
        pathext_extensions(pathext)
            .into_iter()
            .map(|ext| format!("{program}{ext}"))
            .collect()
    };
    std::env::split_paths(path_env).find_map(|dir| {
        candidates
            .iter()
            .map(|candidate| dir.join(candidate))
            .find(|candidate| candidate.is_file())
    })
}

/// The extension (including the dot) of a bare file name, or `None` when it
/// has none — a leading dot (`.bashrc`) doesn't count, and neither does a
/// trailing one (`code.`).
fn program_extension(program: &str) -> Option<&str> {
    let dot = program.rfind('.')?;
    if dot == 0 || dot == program.len() - 1 {
        return None;
    }
    Some(&program[dot..])
}

/// `$PATHEXT` parsed into dotted extensions, in order, entries normalized
/// to carry their leading dot (`EXE` and `.EXE` both become `.EXE`). An
/// unset or empty `PATHEXT` falls back to Windows' own default
/// (`.COM;.EXE;.BAT;.CMD`).
///
/// Only the extensions `CreateProcess` can actually spawn survive the
/// filter: a stock Windows `PATHEXT` also lists `.VBS;.JS;.WSF;.PY;…`,
/// which run through file associations in a shell but not from
/// `Command::new` — resolving a bare name to `tool.vbs` in an early
/// directory would shadow a perfectly spawnable `tool.exe` in a later one
/// (and make `on_path` claim binaries that then fail to launch). A
/// `PATHEXT` naming only unspawnable extensions therefore resolves to no
/// candidates at all, leaving the caller to its plain-name fallback.
fn pathext_extensions(pathext: Option<&str>) -> Vec<String> {
    /// Extensions `CreateProcess` launches directly (batch files go through
    /// `cmd.exe` inside `std`, never an association handler).
    const SPAWNABLE: [&str; 4] = [".COM", ".EXE", ".BAT", ".CMD"];
    let parsed: Vec<String> = pathext
        .unwrap_or_default()
        .split(';')
        .map(str::trim)
        .filter(|ext| !ext.is_empty())
        .map(|ext| {
            if let Some(dotted) = ext.strip_prefix('.') {
                format!(".{dotted}")
            } else {
                format!(".{ext}")
            }
        })
        .filter(|ext| {
            SPAWNABLE
                .iter()
                .any(|spawnable| ext.eq_ignore_ascii_case(spawnable))
        })
        .collect();
    if pathext.is_none_or(|value| value.split(';').all(|ext| ext.trim().is_empty())) {
        SPAWNABLE.into_iter().map(str::to_string).collect()
    } else {
        parsed
    }
}

/// Outcome of one `run_with_timeout` call: whether the command succeeded,
/// plus its stderr (collected rather than inherited, so a caller can surface
/// *why* only if it actually needs to).
pub struct CommandOutcome {
    pub success: bool,
    pub stderr: String,
}

/// Runs `command`, killing it if it hasn't exited within `timeout` — std-only,
/// so a command that hangs (a recorder opening a missing audio device, `gh`
/// waiting on a stalled network call) fails fast instead of wedging whatever
/// called it. Originally `shiki-core/src/voice.rs`'s own private helper;
/// promoted here once the new-notebook wizard's `gh auth status`/`gh repo
/// view` preflight checks needed the exact same "run a real external command
/// safely" primitive — one implementation, not two copies that could drift.
pub fn run_with_timeout(command: &mut Command, timeout: Duration) -> CommandOutcome {
    command.stdout(Stdio::null()).stderr(Stdio::piped());
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            return CommandOutcome {
                success: false,
                stderr: format!("could not spawn: {e}"),
            };
        }
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut buf = String::new();
                if let Some(mut err) = child.stderr.take() {
                    let _ = err.read_to_string(&mut buf);
                }
                return CommandOutcome {
                    success: status.success(),
                    stderr: buf,
                };
            }
            Ok(None) => {
                if start.elapsed() > timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return CommandOutcome {
                        success: false,
                        stderr: format!("timed out after {}s", timeout.as_secs()),
                    };
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                return CommandOutcome {
                    success: false,
                    stderr: format!("{e}"),
                };
            }
        }
    }
}

/// Whether an SSH key/agent is available at all — checked before offering
/// the new-notebook wizard's SSH source kind, purely advisory (still lets
/// the user proceed either way, just warns if nothing was found). Checks
/// `SSH_AUTH_SOCK` (an agent is loaded — `git.rs::build_callbacks` tries it
/// first, via `Cred::ssh_key_from_agent`) or a handful of the most common
/// default key file names under `~/.ssh`, since a key can exist without an
/// agent running (`build_callbacks` also tries those key files directly, and
/// honours `~/.ssh/config` via `ssh -G`; the git credential helper only
/// helps for HTTPS remotes).
#[cfg(feature = "home-dir-expand")]
pub fn ssh_agent_or_key_available() -> bool {
    if std::env::var_os("SSH_AUTH_SOCK").is_some() {
        return true;
    }
    let Some(home) = directories::BaseDirs::new().map(|d| d.home_dir().to_path_buf()) else {
        return false;
    };
    let ssh_dir = home.join(".ssh");
    ["id_ed25519", "id_rsa", "id_ecdsa"]
        .iter()
        .any(|name| ssh_dir.join(name).is_file())
}

/// Without `home-dir-expand` there's no `directories` dependency to resolve a
/// home directory — falls back to just the agent-socket check, same
/// "degrade gracefully, don't add a new dependency" contract `expand_home`
/// already follows below.
#[cfg(not(feature = "home-dir-expand"))]
pub fn ssh_agent_or_key_available() -> bool {
    std::env::var_os("SSH_AUTH_SOCK").is_some()
}

/// Expands a leading `~` (or `~/...`) to the user's home directory; anything
/// else — including a plain `/absolute` or `./relative` path — is returned
/// unchanged for the caller to resolve against the current directory
/// itself. A `~` that can't be resolved (no home directory at all) also
/// comes back unchanged, so a caller can decide whether that's an error or
/// just something to pass along.
#[cfg(feature = "home-dir-expand")]
pub fn expand_home(path: &str) -> std::path::PathBuf {
    if let Some(rest) = path.strip_prefix('~') {
        if let Some(home) = directories::BaseDirs::new().map(|d| d.home_dir().to_path_buf()) {
            let rest = rest.strip_prefix('/').unwrap_or(rest);
            return if rest.is_empty() {
                home
            } else {
                home.join(rest)
            };
        }
    }
    std::path::PathBuf::from(path)
}

/// Without the `home-dir-expand` feature (default-on for every existing
/// consumer — see `shiki-core/Cargo.toml`), there's no `directories`
/// dependency at all, so a leading `~` is left untouched rather than
/// resolved — same "return unchanged" contract this function already uses
/// for an unresolvable home directory.
#[cfg(not(feature = "home-dir-expand"))]
pub fn expand_home(path: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(path)
}

/// Whether `pid` is still a live process.
///
/// On Unix, `kill(pid, 0)` sends no signal but performs the usual permission
/// checks: success or a permission error both mean the process exists (we
/// may just not be allowed to signal it), while `ESRCH` means no such
/// process. On Windows there's no cheap equivalent, so this conservatively
/// reports `true` — a stale capture-daemon port file is then caught by the
/// TCP connect timeout instead (the user-visible symptom is still handled,
/// just not the file cleanup done here on Unix).
pub fn is_pid_alive(pid: u32) -> bool {
    #[cfg(all(unix, feature = "unix-process-check"))]
    {
        if pid == 0 || pid > i32::MAX as u32 {
            return false;
        }
        // SAFETY: signal 0 performs no signal delivery, and `pid` was
        // range-checked above.
        let ret = unsafe { libc::kill(pid as i32, 0) };
        if ret == 0 {
            return true;
        }
        std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
    }
    // Without the `unix-process-check` feature (default-on for every
    // existing consumer — see `shiki-core/Cargo.toml`), there's no `libc`
    // dependency at all, so this falls back to the same conservative
    // "assume alive" `true` Windows already uses above.
    #[cfg(all(unix, not(feature = "unix-process-check")))]
    {
        let _ = pid;
        true
    }
    #[cfg(windows)]
    {
        let _ = pid;
        true
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_process_is_alive() {
        assert!(is_pid_alive(std::process::id()));
    }

    #[cfg(unix)]
    #[test]
    fn strip_passphrase_env_removes_both_variables() {
        let mut cmd = Command::new("sh");
        cmd.args([
            "-c",
            "printf '%s|%s' \"$SHIKI_PASSPHRASE\" \"$SHIKI_NEW_PASSPHRASE\"",
        ])
        .env("SHIKI_PASSPHRASE", "old-secret")
        .env("SHIKI_NEW_PASSPHRASE", "new-secret");
        strip_passphrase_env(&mut cmd);
        let out = cmd.output().unwrap();
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout), "|");
    }

    #[cfg(unix)]
    #[test]
    fn run_with_timeout_reports_the_real_exit_status() {
        let ok = run_with_timeout(&mut Command::new("true"), Duration::from_secs(5));
        assert!(ok.success);
        let fail = run_with_timeout(&mut Command::new("false"), Duration::from_secs(5));
        assert!(!fail.success);
    }

    #[cfg(unix)]
    #[test]
    fn run_with_timeout_kills_a_hanging_command() {
        let res = run_with_timeout(Command::new("sleep").arg("5"), Duration::from_millis(200));
        assert!(!res.success);
        assert!(res.stderr.contains("timed out"));
    }

    #[test]
    fn expand_home_leaves_non_tilde_paths_untouched() {
        assert_eq!(
            expand_home("/abs/path"),
            std::path::PathBuf::from("/abs/path")
        );
        assert_eq!(
            expand_home("./relative"),
            std::path::PathBuf::from("./relative")
        );
    }

    #[cfg(feature = "home-dir-expand")]
    #[test]
    fn expand_home_expands_a_tilde_when_a_home_exists() {
        // The sandbox/CI always has a home directory, so this asserts the
        // expansion path; the no-home fallback is the untouched-path branch
        // covered above.
        if let Some(home) = directories::BaseDirs::new().map(|d| d.home_dir().to_path_buf()) {
            assert_eq!(expand_home("~"), home);
            assert_eq!(expand_home("~/notes"), home.join("notes"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn nonexistent_pid_is_not_alive() {
        // u32::MAX is not a valid pid on any real system.
        assert!(!is_pid_alive(u32::MAX));
    }

    /// Writes an empty file named `name` in `dir` and returns its path —
    /// the `resolve_on_path` tests below fabricate a Windows-style `PATH`
    /// entry (a `.cmd` shim next to nothing else, say) out of plain files,
    /// which works on any OS because the resolver only checks existence.
    fn touch(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, "").unwrap();
        path
    }

    #[test]
    fn resolve_on_path_finds_a_cmd_shim_for_a_bare_name() {
        // The VS Code-on-Windows shape: `code` exists on `PATH` only as
        // `code.cmd`, which a bare `Command::new("code")` can never spawn
        // (std only omits the `.exe` extension). Lowercase `PATHEXT` here
        // because the test runner's filesystem may be case-sensitive where
        // a real Windows one is not.
        let dir = tempfile::tempdir().unwrap();
        let shim = touch(dir.path(), "code.cmd");
        let path_env = std::env::join_paths([dir.path()]).unwrap();
        assert_eq!(
            resolve_on_path("code", &path_env, Some(".exe;.cmd")),
            Some(shim)
        );
    }

    #[test]
    fn resolve_on_path_respects_pathext_order() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "code.exe");
        let cmd = touch(dir.path(), "code.cmd");
        let path_env = std::env::join_paths([dir.path()]).unwrap();
        assert_eq!(
            resolve_on_path("code", &path_env, Some(".exe;.cmd")),
            Some(dir.path().join("code.exe"))
        );
        assert_eq!(
            resolve_on_path("code", &path_env, Some(".cmd;.exe")),
            Some(cmd)
        );
    }

    #[test]
    fn resolve_on_path_uses_the_default_pathext_when_unset() {
        let dir = tempfile::tempdir().unwrap();
        // Uppercase, matching the built-in default's spelling.
        let exe = touch(dir.path(), "tool.EXE");
        let path_env = std::env::join_paths([dir.path()]).unwrap();
        assert_eq!(resolve_on_path("tool", &path_env, None), Some(exe.clone()));
        assert_eq!(
            resolve_on_path("tool", &path_env, Some("")),
            Some(exe.clone())
        );
        assert_eq!(resolve_on_path("tool", &path_env, Some(";;")), Some(exe));
    }

    #[test]
    fn resolve_on_path_normalizes_dotless_pathext_entries() {
        let dir = tempfile::tempdir().unwrap();
        let exe = touch(dir.path(), "tool.exe");
        let path_env = std::env::join_paths([dir.path()]).unwrap();
        assert_eq!(
            resolve_on_path("tool", &path_env, Some("exe;cmd")),
            Some(exe)
        );
    }

    #[test]
    fn resolve_on_path_looks_up_a_name_with_an_extension_verbatim() {
        let dir = tempfile::tempdir().unwrap();
        let cmd = touch(dir.path(), "code.cmd");
        let path_env = std::env::join_paths([dir.path()]).unwrap();
        assert_eq!(
            resolve_on_path("code.cmd", &path_env, Some(".EXE")),
            Some(cmd)
        );
        assert_eq!(
            resolve_on_path("code.exe", &path_env, Some(".EXE;.CMD")),
            None
        );
    }

    #[test]
    fn resolve_on_path_searches_later_directories() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let exe = touch(second.path(), "later.exe");
        let path_env = std::env::join_paths([first.path(), second.path()]).unwrap();
        assert_eq!(resolve_on_path("later", &path_env, Some(".exe")), Some(exe));
    }

    #[test]
    fn resolve_on_path_is_directory_major() {
        // Windows searches directory by directory: `code.cmd` in an early
        // directory wins over `code.exe` in a later one, even though
        // `.EXE` outranks `.CMD` within a single directory.
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let cmd = touch(first.path(), "code.cmd");
        touch(second.path(), "code.exe");
        let path_env = std::env::join_paths([first.path(), second.path()]).unwrap();
        assert_eq!(
            resolve_on_path("code", &path_env, Some(".exe;.cmd")),
            Some(cmd)
        );
    }

    #[test]
    fn resolve_on_path_skips_extensions_createprocess_cannot_spawn() {
        // A stock `PATHEXT` also lists `.VBS`, `.JS`, `.PY`, … — runnable
        // through shell associations, but not from `Command::new`. They
        // must not shadow a spawnable namesake in a later directory.
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        touch(first.path(), "tool.vbs");
        let exe = touch(second.path(), "tool.exe");
        let path_env = std::env::join_paths([first.path(), second.path()]).unwrap();
        assert_eq!(
            resolve_on_path("tool", &path_env, Some(".vbs;.exe")),
            Some(exe.clone())
        );
        // …and a `PATHEXT` naming only unspawnables resolves to nothing,
        // rather than falling back to the default list.
        assert_eq!(resolve_on_path("tool", &path_env, Some(".vbs;.js")), None);
    }

    #[test]
    fn program_extension_edges() {
        assert_eq!(program_extension("code"), None);
        assert_eq!(program_extension(".code"), None);
        assert_eq!(program_extension("code."), None);
        assert_eq!(program_extension("code.cmd"), Some(".cmd"));
    }

    #[test]
    fn resolve_on_path_never_claims_a_path_or_a_missing_program() {
        let dir = tempfile::tempdir().unwrap();
        touch(dir.path(), "code.cmd");
        let path_env = std::env::join_paths([dir.path()]).unwrap();
        // Already a path, not a bare name — the caller keeps it as-is.
        assert_eq!(resolve_on_path("bin/code", &path_env, Some(".CMD")), None);
        assert_eq!(resolve_on_path(r"bin\code", &path_env, Some(".CMD")), None);
        assert_eq!(resolve_on_path("", &path_env, Some(".CMD")), None);
        assert_eq!(
            resolve_on_path("absent", &path_env, Some(".EXE;.CMD")),
            None
        );
    }
}
