//! Security surface of the desktop app: the session's in-memory unlocked
//! crypto cache for encrypted notebooks, its unlock/lock commands, and the
//! opt-in "remember in the OS keyring" convenience.
//!
//! The cache is the *only* place a notebook key lives in this process. The
//! passphrase itself sits inside a zeroizing `age::secrecy::SecretString`
//! and is never serialized to the webview, never written to the log file,
//! and is dropped when the app locks (idle timeout) or exits. Storing the
//! resolved `NotebookCrypto` (rather than a plain `String`) also means a
//! v2 notebook derives its key once per unlock instead of once per command.
//! `get_notebook` in `notes.rs` attaches it to every notebook handle a
//! command resolves, so a single unlock covers all note operations for the
//! rest of the session.
//!
//! "Remember" talks to the desktop keyring through libsecret's
//! `secret-tool` CLI instead of pulling a whole D-Bus/secret-service crate
//! tree into this binary: GNOME Keyring / KWallet already expose it, it is
//! unlocked by the OS login, and its absence degrades to "type the
//! passphrase each time" rather than a build failure. The secret goes in on
//! stdin, never as a process argument. Real WebAuthn passkeys are not
//! available to a Tauri webview on Linux (WebKitGTK exposes no public-key
//! credential API), so the OS keyring is the honest closest integration.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use shiki_core::crypto::{self, NotebookCrypto};

use crate::commands::AppState;

impl AppState {
    /// The session's unlocked crypto handle for `notebook`, if any.
    pub fn cached_crypto(&self, notebook: &str) -> Option<NotebookCrypto> {
        self.unlocked.lock().unwrap().get(notebook).cloned()
    }

    /// True if `notebook` is unlocked for this session.
    pub fn is_unlocked(&self, notebook: &str) -> bool {
        self.unlocked.lock().unwrap().contains_key(notebook)
    }

    pub fn remember_crypto(&self, notebook: &str, crypto: NotebookCrypto) {
        self.unlocked
            .lock()
            .unwrap()
            .insert(notebook.to_string(), crypto);
    }

    /// Returns whether there was anything to forget.
    pub fn forget_crypto(&self, notebook: &str) -> bool {
        self.unlocked.lock().unwrap().remove(notebook).is_some()
    }

    /// Locks everything: returns how many notebooks were unlocked.
    pub fn forget_all_crypto(&self) -> usize {
        let mut map = self.unlocked.lock().unwrap();
        let count = map.len();
        map.clear();
        count
    }

    pub fn unlocked_notebook_names(&self) -> Vec<String> {
        self.unlocked.lock().unwrap().keys().cloned().collect()
    }

    /// Attaches the cached crypto (if any) to a notebook handle. Every
    /// command that touches note content must resolve its notebook through
    /// this, or it would read ciphertext as if it were plaintext.
    pub fn with_cached_crypto(&self, nb: shiki_core::Notebook) -> shiki_core::Notebook {
        match self.cached_crypto(&nb.name) {
            Some(crypto) => nb.with_crypto(Some(crypto)),
            None => nb,
        }
    }
}

/// Verifies a passphrase against the notebook's canary blob without touching
/// any real note. Pure enough to unit-test: the canary is just another
/// armored blob.
fn check_passphrase(crypto: &NotebookCrypto, canary: &str) -> Result<(), String> {
    match crypto::verify_canary(crypto, canary) {
        Ok(true) => Ok(()),
        Ok(false) => Err(
            "the canary file decrypted to an unexpected value (it may be corrupted)".to_string(),
        ),
        // A wrong passphrase is the overwhelmingly common case; age's own
        // error text adds nothing actionable beyond that.
        Err(_) => Err("wrong passphrase".to_string()),
    }
}

/// Shared by the typed and keyring paths: verify against the canary, then
/// keep the resolved crypto handle for this session.
fn unlock_with_passphrase(
    state: &AppState,
    notebook: &str,
    passphrase: String,
) -> Result<(), String> {
    let nb = state.store().get(notebook).map_err(|e| e.to_string())?;
    if !state.config().encrypt_for(notebook) {
        // Not an encrypted notebook: nothing to verify, nothing to cache.
        return Ok(());
    }
    let canary_path = nb.path.join(crypto::CANARY_FILE);
    let canary = std::fs::read_to_string(&canary_path).map_err(|_| {
        format!(
            "'{notebook}' has no {} canary file — unlock it once in the TUI or CLI",
            crypto::CANARY_FILE
        )
    })?;
    let crypto = NotebookCrypto::new(passphrase);
    check_passphrase(&crypto, &canary)?;
    state.remember_crypto(notebook, crypto);
    Ok(())
}

#[tauri::command(async)]
pub fn unlock_notebook(
    state: tauri::State<'_, AppState>,
    notebook: String,
    passphrase: String,
    remember: bool,
) -> Result<(), String> {
    unlock_with_passphrase(&state, &notebook, passphrase.clone())?;
    if remember {
        // Best effort: the notebook is unlocked either way, and failing the
        // whole unlock because the keyring is unavailable would be worse.
        if let Err(e) = keyring_store(&notebook, &passphrase) {
            eprintln!("shiki-desktop: could not save passphrase to the keyring: {e}");
        }
    }
    Ok(())
}

#[tauri::command(async)]
pub fn unlock_notebook_from_keyring(
    state: tauri::State<'_, AppState>,
    notebook: String,
) -> Result<(), String> {
    let passphrase = keyring_lookup(&notebook)
        .ok_or_else(|| "no passphrase for this notebook in the system keyring".to_string())?;
    unlock_with_passphrase(&state, &notebook, passphrase)
}

#[tauri::command]
pub fn lock_notebook(state: tauri::State<'_, AppState>, notebook: String) -> bool {
    state.forget_crypto(&notebook)
}

#[tauri::command]
pub fn lock_all_notebooks(state: tauri::State<'_, AppState>) -> usize {
    state.forget_all_crypto()
}

#[tauri::command]
pub fn unlocked_notebooks(state: tauri::State<'_, AppState>) -> Vec<String> {
    state.unlocked_notebook_names()
}

#[tauri::command(async)]
pub fn keyring_forget(notebook: String) -> bool {
    keyring_clear(&notebook)
}

#[tauri::command]
pub fn keyring_available() -> bool {
    secret_tool().is_some()
}

#[tauri::command(async)]
pub fn keyring_has(notebook: String) -> bool {
    keyring_lookup(&notebook).is_some()
}

// ---- OS keyring (libsecret CLI) ----

fn secret_tool() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("secret-tool"))
        .find(|candidate| candidate.is_file())
}

fn secret_tool_run(args: &[&str], stdin: Option<&str>) -> Result<std::process::Output, String> {
    let exe = secret_tool().ok_or("secret-tool (libsecret) not found")?;
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    shiki_core::process::strip_passphrase_env(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    if let Some(secret) = stdin {
        let mut pipe = child
            .stdin
            .take()
            .ok_or("could not open secret-tool stdin")?;
        pipe.write_all(secret.as_bytes())
            .map_err(|e| e.to_string())?;
    }
    child.wait_with_output().map_err(|e| e.to_string())
}

fn keyring_store(notebook: &str, passphrase: &str) -> Result<(), String> {
    let label = format!("shiki notebook: {notebook}");
    let out = secret_tool_run(
        &[
            "store",
            "--label",
            &label,
            "application",
            "shiki",
            "notebook",
            notebook,
        ],
        Some(passphrase),
    )?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn keyring_lookup(notebook: &str) -> Option<String> {
    let out = secret_tool_run(
        &["lookup", "application", "shiki", "notebook", notebook],
        None,
    )
    .ok()?;
    if !out.status.success() {
        return None;
    }
    let secret = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!secret.is_empty()).then_some(secret)
}

fn keyring_clear(notebook: &str) -> bool {
    secret_tool_run(
        &["clear", "application", "shiki", "notebook", notebook],
        None,
    )
    .map(|out| out.status.success())
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use shiki_config::Config;
    use shiki_core::NotebookStore;

    use super::*;

    fn test_state() -> AppState {
        AppState {
            config: Mutex::new(Config::default()),
            store: Mutex::new(NotebookStore::new(
                std::env::temp_dir().join("shiki-security-test"),
            )),
            load_error: None,
            unlocked: Mutex::new(HashMap::new()),
        }
    }

    #[test]
    fn crypto_cache_round_trips_and_locks() {
        let state = test_state();
        assert!(state.cached_crypto("work").is_none());
        assert!(!state.is_unlocked("work"));
        state.remember_crypto("work", NotebookCrypto::new("s3cret"));
        assert!(state.is_unlocked("work"));
        assert!(state.cached_crypto("work").is_some());
        assert!(state.forget_crypto("work"));
        assert!(!state.forget_crypto("work"));
        assert!(state.cached_crypto("work").is_none());
    }

    #[test]
    fn lock_all_clears_every_notebook() {
        let state = test_state();
        state.remember_crypto("a", NotebookCrypto::new("1"));
        state.remember_crypto("b", NotebookCrypto::new("2"));
        assert_eq!(state.forget_all_crypto(), 2);
        assert_eq!(state.forget_all_crypto(), 0);
    }

    #[test]
    fn canary_accepts_the_right_passphrase_and_rejects_the_rest() {
        let right = NotebookCrypto::new("correct horse");
        let canary = crypto::canary_blob(&right).unwrap();
        assert!(check_passphrase(&right, &canary).is_ok());

        let wrong = NotebookCrypto::new("battery staple");
        assert_eq!(
            check_passphrase(&wrong, &canary).unwrap_err(),
            "wrong passphrase"
        );

        // Decrypts cleanly but yields something else → corruption, not a
        // wrong passphrase (age would have failed authentication first).
        let other = NotebookCrypto::new("correct horse");
        let not_a_canary = other.encrypt("not the canary text").unwrap();
        assert!(check_passphrase(&right, &not_a_canary)
            .unwrap_err()
            .contains("corrupted"));
    }
}
