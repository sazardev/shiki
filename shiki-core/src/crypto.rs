//! Per-notebook encryption at rest, built on `age`.
//!
//! Every note is one ASCII-armored age blob (frontmatter + body), so git
//! still treats it as text (`git diff`/`git log -p` don't flip to "binary
//! files differ"), even though the diff itself is opaque ciphertext noise —
//! see the history modal's decrypt-then-diff handling in `shiki-tui`.
//!
//! Two on-disk formats exist, told apart by the canary file
//! (`.shiki-encryption`, always an age *passphrase* blob):
//!
//! * **Legacy (v1)**: the canary holds a fixed text and every note is its
//!   own age *passphrase* (scrypt) blob. Simple, and every note is
//!   self-contained, but each read runs a fresh scrypt (seconds, in a release
//!   build) because every file carries its own salt — opening a folder of notes
//!   costs one scrypt per note.
//! * **Notebook key (v2)**: the canary holds the passphrase-protected
//!   secret of a random age post-quantum (ML-KEM-768 + X25519) identity,
//!   and notes are encrypted to its public key. Unlocking runs scrypt once
//!   (on the canary); reading a note afterwards is a plain public-key
//!   decrypt, so navigation no longer scales with the number of notes, and
//!   nothing needs to cache decrypted text.
//!
//! The passphrase is still the only thing the user remembers; the
//! notebook key is never a user-managed file, it lives inside the canary.
//! The trade-off against v1: v1 notes survive losing the canary (the
//! passphrase alone opens each one), v2 notes do not, so the canary must be
//! kept — it is committed with the notes like any other file. (age forbids
//! mixing a passphrase stanza with other recipients, so a note cannot carry
//! both a fast and a self-contained way in.)
//!
//! A [`NotebookCrypto`] learns which format its notebook uses from the
//! canary ([`verify_canary`], or lazily, from the first note that needs
//! it, once attached with `Notebook::with_crypto`) and then stays that way.
//! v1 notebooks keep working unchanged; `shiki notebook upgrade` converts
//! one to v2, and `shiki notebook rekey` just re-wraps the existing notebook
//! key under a new passphrase (no note rewrites).

use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use age::secrecy::zeroize::Zeroizing;
use age::secrecy::{ExposeSecret, SecretString};

use crate::{Error, Result};

/// The exact header `age`'s ASCII-armor format always starts a blob with —
/// sniffing for this is how `Note::from_file` tells "this file is
/// encrypted, and needs a passphrase to read" apart from "this file just
/// has no frontmatter," rather than one silently masquerading as the other.
const ARMOR_HEADER: &str = "-----BEGIN AGE ENCRYPTED FILE-----";

/// True if `contents` looks like an age-armored blob — a cheap prefix
/// check, not a real parse. Used to route a file through decryption (or
/// report a clear "needs a passphrase" error) before it ever reaches
/// `Note::try_parse_frontmatter`/`synthesize_frontmatter`, which have no
/// notion of ciphertext and would otherwise treat an encrypted file as
/// plain text with no frontmatter.
pub fn looks_encrypted(contents: &str) -> bool {
    contents.trim_start().starts_with(ARMOR_HEADER)
}

/// How a notebook's notes are encrypted, learned from its canary.
enum Mode {
    /// v1: every note is its own passphrase (scrypt) blob.
    Legacy,
    /// v2: notes are encrypted to this notebook identity's public key.
    Identity(age::pq::Identity),
}

/// A notebook's encryption state — the passphrase, plus (for a v2
/// notebook) the notebook key it unlocks. Cheap to clone: clones share the
/// resolved key, so unlocking one of them unlocks all of them and the
/// (slow) passphrase key derivation is never repeated for the same session.
#[derive(Clone)]
pub struct NotebookCrypto {
    /// Wrapped in `Arc` so cloning the crypto handle (common in the TUI /
    /// desktop session caches) shares one zeroizing copy instead of
    /// allocating and leaving behind extra passphrase buffers.
    passphrase: Arc<SecretString>,
    /// Filled once, by `create` or by reading the canary. Empty means "the
    /// canary has not been read yet": an unattached object encrypts in the
    /// legacy format (a primitive for tests/legacy callers), while an
    /// object attached to a notebook resolves its canary before writing.
    mode: Arc<OnceLock<Mode>>,
    /// Where to find the canary, if this object was attached to a notebook
    /// (`Notebook::with_crypto`). Lets the format be resolved lazily, the
    /// first time it matters, instead of on every attach.
    canary_source: Arc<OnceLock<CanarySource>>,
}

struct CanarySource {
    path: std::path::PathBuf,
    fs: Arc<dyn crate::fs::FileStore>,
}

/// Deliberately never prints `passphrase` — `Notebook` derives `Debug`,
/// and a notebook's crypto field ending up in a log line or `{:?}` status
/// message would otherwise leak the passphrase in plain text.
impl std::fmt::Debug for NotebookCrypto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotebookCrypto").finish_non_exhaustive()
    }
}

impl NotebookCrypto {
    /// A crypto object for an *existing* notebook: it works in the legacy
    /// format until the notebook's canary has been read (see
    /// [`verify_canary`]), which switches it to the notebook key if the
    /// notebook has one.
    pub fn new(passphrase: impl Into<String>) -> Self {
        Self {
            passphrase: Arc::new(SecretString::from(passphrase.into())),
            mode: Arc::new(OnceLock::new()),
            canary_source: Arc::new(OnceLock::new()),
        }
    }

    /// A crypto object for a notebook that is being encrypted now:
    /// generates a fresh notebook key, so everything it encrypts is in the
    /// v2 format. Write [`canary_blob`] alongside the notes it encrypts, or
    /// they cannot be opened again.
    pub fn create(passphrase: impl Into<String>) -> Self {
        let crypto = Self::new(passphrase);
        let _ = crypto
            .mode
            .set(Mode::Identity(age::pq::Identity::generate()));
        crypto
    }

    /// True once the canary has been read (or the key created), i.e. this
    /// object knows which format its notebook uses.
    pub fn is_resolved(&self) -> bool {
        self.mode.get().is_some()
    }

    /// True if this object encrypts to a notebook key (v2) rather than
    /// per-note passphrases (v1).
    pub fn uses_notebook_key(&self) -> bool {
        matches!(self.mode.get(), Some(Mode::Identity(_)))
    }

    /// A v2 crypto object with a *fresh* notebook key under this object's
    /// passphrase. Used when upgrading a legacy notebook to the notebook-key
    /// format (or deliberately rotating the key): the caller must write the
    /// new canary before re-encrypting any note.
    pub fn with_new_notebook_key(&self) -> Self {
        let next = Self {
            passphrase: Arc::clone(&self.passphrase),
            mode: Arc::new(OnceLock::new()),
            canary_source: Arc::new(OnceLock::new()),
        };
        let _ = next.mode.set(Mode::Identity(age::pq::Identity::generate()));
        next
    }

    /// Returns a fresh handle for the same notebook key protected by
    /// `new_passphrase`, once `self` has resolved a v2 notebook key (call
    /// [`verify_canary`] first). Legacy notebooks have no wrapped key to
    /// re-wrap — run `shiki notebook upgrade` to convert them first.
    pub fn rewrap(&self, new_passphrase: impl Into<String>) -> Result<Self> {
        let identity = match self.resolve()? {
            Some(Mode::Identity(identity)) => identity.clone(),
            Some(Mode::Legacy) => {
                return Err(Error::Encryption(
                    "this notebook uses the legacy per-note format; run `shiki notebook upgrade` to convert it"
                        .into(),
                ));
            }
            None => {
                return Err(Error::Encryption(
                    "this notebook's canary has not been read yet".into(),
                ));
            }
        };
        let next = Self::new(new_passphrase);
        let _ = next.mode.set(Mode::Identity(identity));
        Ok(next)
    }

    /// Remembers where the canary of the notebook at `notebook_path` lives,
    /// so the format can be resolved on first use. Does no I/O and no key
    /// derivation: a read-only session on a legacy notebook never pays for
    /// the canary at all.
    pub(crate) fn attach_notebook(
        &self,
        notebook_path: &std::path::Path,
        fs: &Arc<dyn crate::fs::FileStore>,
    ) {
        let _ = self.canary_source.set(CanarySource {
            path: notebook_path.join(CANARY_FILE),
            fs: Arc::clone(fs),
        });
    }

    /// The notebook's format, resolving it from an attached canary first if
    /// that has not happened yet (one passphrase key derivation, shared by
    /// every clone). `None` only for an *unattached* object that was never
    /// given a notebook key (the legacy primitive used by tests and by a
    /// passphrase-only operation).
    ///
    /// An attached notebook whose canary cannot be read (or whose
    /// passphrase does not open it) is a hard error, never a silent fallback
    /// to legacy encryption — writing a v1 note into a v2 notebook with a
    /// missing canary would mask the real problem and lose the fast format.
    fn resolve(&self) -> Result<Option<&Mode>> {
        if self.mode.get().is_none() {
            if let Some(source) = self.canary_source.get() {
                let canary = source.fs.read_to_string(&source.path).map_err(|e| {
                    Error::Encryption(format!(
                        "could not read {}: {e} — keep the canary file with an encrypted notebook",
                        source.path.display()
                    ))
                })?;
                if !verify_canary(self, &canary)? {
                    return Err(Error::Encryption(
                        "the canary file decrypted to an unexpected value — it may be corrupted"
                            .into(),
                    ));
                }
            }
        }
        Ok(self.mode.get())
    }

    /// A fresh `SecretString` copy for `age`, which takes owned secrets.
    /// The copy zeroizes on drop; the prototype lives in the shared `Arc`.
    fn passphrase_secret(&self) -> SecretString {
        SecretString::from(self.passphrase.expose_secret().to_owned())
    }

    /// Encrypts `plaintext` to an ASCII-armored blob: to the notebook key if
    /// there is one, otherwise to the passphrase (legacy).
    pub fn encrypt(&self, plaintext: &str) -> Result<String> {
        if let Some(Mode::Identity(identity)) = self.resolve()? {
            let recipient = identity.to_public();
            let encryptor =
                age::Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))
                    .map_err(|e| Error::Encryption(format!("could not set up encryption: {e}")))?;
            return armor(encryptor, plaintext);
        }
        self.encrypt_with_passphrase(plaintext)
    }

    /// Decrypts an ASCII-armored blob back to plaintext. A wrong passphrase
    /// (or genuinely corrupted ciphertext) surfaces as `Error::Encryption`
    /// with a message clear enough to act on, never a panic or silent
    /// garbage output. Handles both formats: a passphrase blob (legacy, or
    /// a note not yet converted) always opens with the passphrase; a blob
    /// encrypted to the notebook key needs the key to have been resolved.
    pub fn decrypt(&self, armored: &str) -> Result<String> {
        let reader = age::armor::ArmoredReader::new(armored.as_bytes());
        let decryptor = age::Decryptor::new(reader)
            .map_err(|e| Error::Encryption(format!("could not read ciphertext: {e}")))?;
        if decryptor.is_scrypt() {
            let identity = age::scrypt::Identity::new(self.passphrase_secret());
            return read_plaintext(
                decryptor.decrypt(std::iter::once(&identity as &dyn age::Identity)),
            );
        }
        match self.resolve()? {
            Some(Mode::Identity(identity)) => {
                read_plaintext(decryptor.decrypt(std::iter::once(identity as &dyn age::Identity)))
            }
            Some(Mode::Legacy) => Err(Error::Encryption(
                "this note is encrypted to a notebook key, but the notebook's canary \
                 describes the legacy format — one of the two files is from a different notebook"
                    .into(),
            )),
            None => Err(Error::Encryption(
                "this note is encrypted to a notebook key, which is not unlocked \
                 (no canary is attached to this crypto object)"
                    .into(),
            )),
        }
    }

    /// Encrypts to the passphrase (age scrypt). Used for legacy notes and
    /// always for the canary itself, which has to open with the passphrase
    /// alone.
    fn encrypt_with_passphrase(&self, plaintext: &str) -> Result<String> {
        let recipient = age::scrypt::Recipient::new(self.passphrase_secret());
        let encryptor =
            age::Encryptor::with_recipients(std::iter::once(&recipient as &dyn age::Recipient))
                .map_err(|e| Error::Encryption(format!("could not set up encryption: {e}")))?;
        armor(encryptor, plaintext)
    }

    /// Decrypts a blob that must be a passphrase blob (the canary). The
    /// result is zeroized on drop — for a v2 canary it contains the notebook
    /// private key.
    fn decrypt_with_passphrase(&self, armored: &str) -> Result<Zeroizing<String>> {
        let identity = age::scrypt::Identity::new(self.passphrase_secret());
        let reader = age::armor::ArmoredReader::new(armored.as_bytes());
        let decryptor = age::Decryptor::new(reader)
            .map_err(|e| Error::Encryption(format!("could not read ciphertext: {e}")))?;
        read_plaintext(decryptor.decrypt(std::iter::once(&identity as &dyn age::Identity)))
            .map(Zeroizing::new)
    }
}

/// Writes `plaintext` through `encryptor` into an ASCII-armored string.
fn armor(encryptor: age::Encryptor, plaintext: &str) -> Result<String> {
    let mut armored = Vec::new();
    {
        let armored_writer =
            age::armor::ArmoredWriter::wrap_output(&mut armored, age::armor::Format::AsciiArmor)
                .map_err(|e| Error::Encryption(e.to_string()))?;
        let mut writer = encryptor
            .wrap_output(armored_writer)
            .map_err(|e| Error::Encryption(e.to_string()))?;
        writer
            .write_all(plaintext.as_bytes())
            .map_err(|e| Error::Encryption(e.to_string()))?;
        writer
            .finish()
            .map_err(|e| Error::Encryption(e.to_string()))?
            .finish()
            .map_err(|e| Error::Encryption(e.to_string()))?;
    }
    Ok(String::from_utf8_lossy(&armored).into_owned())
}

/// Reads a decrypt result to the end as UTF-8 text, mapping both a failed
/// decrypt (wrong passphrase) and a failed read to `Error::Encryption`.
fn read_plaintext<R: Read>(reader: std::result::Result<R, age::DecryptError>) -> Result<String> {
    let mut reader = reader
        .map_err(|e| Error::Encryption(format!("could not decrypt (wrong passphrase?): {e}")))?;
    let mut plaintext = String::new();
    reader
        .read_to_string(&mut plaintext)
        .map_err(|e| Error::Encryption(e.to_string()))?;
    Ok(plaintext)
}

/// A fixed plaintext used to validate a passphrase without touching any
/// real note — committed as `.shiki-encryption` at a notebook's root the
/// moment encryption is enabled, so a typo'd passphrase is caught
/// immediately rather than discovered only after bulk re-encrypting every
/// note with the wrong key. For a v2 notebook the canary also carries the
/// notebook key (see the module docs).
pub const CANARY_FILE: &str = ".shiki-encryption";
const CANARY_PLAINTEXT: &str = "shiki-encryption-canary";
const CANARY_V2_PREFIX: &str = "shiki-encryption-v2\n";

/// Builds the content `CANARY_FILE` should hold: always a passphrase blob,
/// holding the fixed canary text (legacy) or the notebook key (v2).
pub fn canary_blob(crypto: &NotebookCrypto) -> Result<String> {
    match crypto.mode.get() {
        Some(Mode::Identity(identity)) => {
            let key = identity.to_string();
            let plaintext = Zeroizing::new(format!("{CANARY_V2_PREFIX}{}", key.expose_secret()));
            crypto.encrypt_with_passphrase(&plaintext)
        }
        _ => crypto.encrypt_with_passphrase(CANARY_PLAINTEXT),
    }
}

/// Writes the canary through a temporary file in the same directory, then
/// renames it into place. For v2 the canary holds the notebook private key,
/// so truncating it mid-write would lose the notebook — the old file stays
/// intact until the replacement is complete.
pub fn write_canary(path: &Path, blob: &str) -> Result<()> {
    let tmp = path.with_file_name(format!("{CANARY_FILE}.tmp-{}", std::process::id()));
    std::fs::write(&tmp, blob.as_bytes())?;
    if let Err(rename_error) = std::fs::rename(&tmp, path) {
        // On Windows `rename` does not replace an existing file. Remove the
        // old canary only after the complete replacement exists on disk.
        if path.exists() {
            if let Err(remove_error) = std::fs::remove_file(path) {
                let _ = std::fs::remove_file(&tmp);
                return Err(Error::Encryption(format!(
                    "could not replace {}: {rename_error}; removing the old file also failed: {remove_error}",
                    path.display()
                )));
            }
            if let Err(e) = std::fs::rename(&tmp, path) {
                let _ = std::fs::remove_file(&tmp);
                return Err(Error::Io(e));
            }
        } else {
            let _ = std::fs::remove_file(&tmp);
            return Err(Error::Io(rename_error));
        }
    }
    Ok(())
}

/// Verifies `passphrase` against an already-written canary blob. `Ok(true)`
/// means the passphrase is correct — and, as a side effect, `crypto` now
/// knows which format its notebook uses (and holds the notebook key, for
/// v2), so it can read and write notes afterwards. `Ok(false)` means
/// decryption succeeded but produced something other than a canary (a
/// corrupted canary file, not a wrong passphrase — decrypt would normally
/// error first); `Err` is the common case, a wrong passphrase failing to
/// decrypt at all.
pub fn verify_canary(crypto: &NotebookCrypto, armored: &str) -> Result<bool> {
    let plain = crypto.decrypt_with_passphrase(armored)?;
    if plain.as_str() == CANARY_PLAINTEXT {
        let _ = crypto.mode.set(Mode::Legacy);
        return Ok(true);
    }
    if let Some(key) = plain.strip_prefix(CANARY_V2_PREFIX) {
        let identity = key.trim().parse::<age::pq::Identity>().map_err(|e| {
            Error::Encryption(format!(
                "the notebook key in {CANARY_FILE} is unreadable: {e}"
            ))
        })?;
        let _ = crypto.mode.set(Mode::Identity(identity));
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypts_and_decrypts_round_trip() {
        let crypto = NotebookCrypto::new("correct horse battery staple");
        let armored = crypto.encrypt("---\ntitle: T\n---\n\nbody").unwrap();
        assert!(looks_encrypted(&armored));
        let plain = crypto.decrypt(&armored).unwrap();
        assert_eq!(plain, "---\ntitle: T\n---\n\nbody");
    }

    #[test]
    fn wrong_passphrase_fails_to_decrypt() {
        let crypto = NotebookCrypto::new("correct passphrase");
        let armored = crypto.encrypt("secret content").unwrap();
        let wrong = NotebookCrypto::new("wrong passphrase");
        assert!(wrong.decrypt(&armored).is_err());
    }

    #[test]
    fn plain_text_does_not_look_encrypted() {
        assert!(!looks_encrypted("---\ntitle: T\n---\n\nbody"));
        assert!(!looks_encrypted(""));
    }

    #[test]
    fn canary_round_trips_and_rejects_wrong_passphrase() {
        let crypto = NotebookCrypto::new("open sesame");
        let blob = canary_blob(&crypto).unwrap();
        assert!(verify_canary(&crypto, &blob).unwrap());

        let wrong = NotebookCrypto::new("not sesame");
        assert!(verify_canary(&wrong, &blob).is_err());
    }

    fn is_passphrase_blob(armored: &str) -> bool {
        age::Decryptor::new(age::armor::ArmoredReader::new(armored.as_bytes()))
            .unwrap()
            .is_scrypt()
    }

    #[test]
    fn an_unresolved_crypto_still_writes_passphrase_notes() {
        let crypto = NotebookCrypto::new("legacy");
        assert!(!crypto.is_resolved());
        let note = crypto.encrypt("body").unwrap();
        assert!(is_passphrase_blob(&note));
        assert!(is_passphrase_blob(&canary_blob(&crypto).unwrap()));
    }

    #[test]
    fn a_created_crypto_writes_notebook_key_notes() {
        let crypto = NotebookCrypto::create("open sesame");
        assert!(crypto.uses_notebook_key());
        let note = crypto.encrypt("---\ntitle: T\n---\n\nbody").unwrap();
        assert!(looks_encrypted(&note));
        assert!(
            !is_passphrase_blob(&note),
            "notes must not carry a scrypt stanza"
        );
        assert_eq!(crypto.decrypt(&note).unwrap(), "---\ntitle: T\n---\n\nbody");
        // the canary stays a passphrase blob, so the passphrase alone opens it
        assert!(is_passphrase_blob(&canary_blob(&crypto).unwrap()));
    }

    #[test]
    fn a_fresh_object_learns_the_notebook_key_from_the_canary() {
        let creator = NotebookCrypto::create("open sesame");
        let note = creator.encrypt("secret body").unwrap();
        let canary = canary_blob(&creator).unwrap();

        // a later session only has the passphrase
        let later = NotebookCrypto::new("open sesame");
        assert!(!later.is_resolved());
        assert!(
            later.decrypt(&note).is_err(),
            "no key before the canary is read"
        );
        assert!(verify_canary(&later, &canary).unwrap());
        assert!(later.uses_notebook_key());
        assert_eq!(later.decrypt(&note).unwrap(), "secret body");
    }

    #[test]
    fn a_wrong_passphrase_is_rejected_for_a_v2_canary() {
        let creator = NotebookCrypto::create("right");
        let canary = canary_blob(&creator).unwrap();
        let wrong = NotebookCrypto::new("wrong");
        assert!(verify_canary(&wrong, &canary).is_err());
        assert!(!wrong.is_resolved());
    }

    #[test]
    fn a_legacy_canary_keeps_the_notebook_legacy() {
        let legacy = NotebookCrypto::new("old school");
        let canary = canary_blob(&legacy).unwrap();
        let later = NotebookCrypto::new("old school");
        assert!(verify_canary(&later, &canary).unwrap());
        assert!(later.is_resolved());
        assert!(!later.uses_notebook_key());
        assert!(is_passphrase_blob(&later.encrypt("body").unwrap()));
    }

    #[test]
    fn legacy_notes_stay_readable_next_to_notebook_key_notes() {
        // a notebook mid-conversion: some notes still passphrase blobs
        let legacy = NotebookCrypto::new("mixed").encrypt("old note").unwrap();
        let v2 = NotebookCrypto::create("mixed");
        assert_eq!(v2.decrypt(&legacy).unwrap(), "old note");
    }

    #[test]
    fn clones_share_the_resolved_key() {
        let creator = NotebookCrypto::create("shared");
        let note = creator.encrypt("body").unwrap();
        let canary = canary_blob(&creator).unwrap();
        let session = NotebookCrypto::new("shared");
        let copy = session.clone();
        assert!(verify_canary(&session, &canary).unwrap());
        assert_eq!(copy.decrypt(&note).unwrap(), "body");
    }

    #[test]
    fn reading_many_notebook_key_notes_runs_no_key_derivation() {
        // The point of the format: a passphrase blob costs a scrypt per
        // read (hundreds of milliseconds each), a notebook key blob does
        // not. 60 reads would take many seconds if any of them derived a
        // key from the passphrase.
        let crypto = NotebookCrypto::create("fast");
        let notes: Vec<String> = (0..60)
            .map(|i| crypto.encrypt(&format!("note {i}")).unwrap())
            .collect();
        let started = std::time::Instant::now();
        for (i, note) in notes.iter().enumerate() {
            assert_eq!(crypto.decrypt(note).unwrap(), format!("note {i}"));
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "decrypting 60 notebook-key notes took {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn rewrap_keeps_the_notebook_key_and_changes_the_passphrase() {
        let creator = NotebookCrypto::create("old pass");
        let note = creator.encrypt("body").unwrap();
        let canary = canary_blob(&creator).unwrap();

        let session = NotebookCrypto::new("old pass");
        assert!(verify_canary(&session, &canary).unwrap());
        let rewrapped = session.rewrap("new pass").unwrap();
        let new_canary = canary_blob(&rewrapped).unwrap();

        let new_session = NotebookCrypto::new("new pass");
        assert!(verify_canary(&new_session, &new_canary).unwrap());
        assert_eq!(new_session.decrypt(&note).unwrap(), "body");

        let old_session = NotebookCrypto::new("old pass");
        assert!(verify_canary(&old_session, &new_canary).is_err());
        let old_canary = NotebookCrypto::new("old pass");
        assert!(verify_canary(&old_canary, &canary).unwrap());
        assert_eq!(old_canary.decrypt(&note).unwrap(), "body");
    }

    #[test]
    fn rewrap_rejects_a_legacy_canary() {
        let legacy = NotebookCrypto::new("old pass");
        let canary = canary_blob(&legacy).unwrap();
        let session = NotebookCrypto::new("old pass");
        assert!(verify_canary(&session, &canary).unwrap());
        assert!(session.rewrap("new pass").is_err());
    }

    #[test]
    fn with_new_notebook_key_uses_a_fresh_key_same_passphrase() {
        let legacy = NotebookCrypto::new("pass");
        let old_note = legacy.encrypt("old").unwrap();
        let fresh = legacy.with_new_notebook_key();
        assert!(fresh.uses_notebook_key());
        let new_note = fresh.encrypt("new").unwrap();
        assert!(!is_passphrase_blob(&new_note));
        assert_eq!(fresh.decrypt(&new_note).unwrap(), "new");
        // old legacy notes stay readable by the same passphrase through the
        // legacy `NotebookCrypto::new` path, not by the fresh key alone
        assert_eq!(legacy.decrypt(&old_note).unwrap(), "old");
    }

    #[test]
    fn an_attached_crypto_without_a_canary_errors_instead_of_writing_legacy() {
        let tmp = tempfile::tempdir().unwrap();
        let creator = NotebookCrypto::create("open sesame");
        let nb = crate::Notebook::new("vault", tmp.path().to_path_buf())
            .with_crypto(Some(creator.clone()));
        // write a v2 note while the canary still exists, then lose the canary
        let note = creator.encrypt("secret").unwrap();
        let later = NotebookCrypto::new("open sesame");
        let attached = crate::Notebook::new("vault", tmp.path().to_path_buf())
            .with_crypto(Some(later.clone()));
        assert!(later.decrypt(&note).is_err());
        let err = attached
            .create_note("New", "body")
            .expect_err("must not silently write a legacy note when the canary is missing");
        assert!(
            err.to_string().contains("canary") || err.to_string().contains(".shiki-encryption"),
            "{err}"
        );
        let err = later.decrypt(&note).unwrap_err().to_string();
        assert!(err.contains("canary"), "{err}");
        let _ = nb;
    }

    #[test]
    fn write_canary_replaces_an_existing_canary_and_leaves_no_temp() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join(CANARY_FILE);
        write_canary(&path, "first").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "first");
        write_canary(&path, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        let leftovers: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name())
            .filter(|n| n != CANARY_FILE)
            .collect();
        assert!(leftovers.is_empty(), "leftover temp files: {leftovers:?}");
    }
}
