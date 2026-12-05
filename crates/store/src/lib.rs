//! The local vault.
//!
//! Everything lives in one directory the person owns: the profile, the invoice
//! ledger, the document index, the obligation completions and the audit log. No
//! server, no sync, no telemetry. Backup is copying a folder, deletion is deleting
//! a folder, and both statements are true only because nothing here writes
//! anywhere else.
//!
//! The ledger is append-only JSONL rather than a mutable table. For a tax record,
//! "what did I record, and when" is as important as "what is the current value",
//! and an append-only file answers both without a database engine.
//!
//! This crate is the only place in the workspace that touches the filesystem. Every
//! function that computes something still takes its inputs as parameters; the one
//! exception is [`now_iso8601`], which exists because an audit line without a
//! timestamp is not a record — and it formats a timestamp the suite's clock-free
//! arithmetic owns.
//!
//! ## Four things this implementation does that the reference did not
//!
//! 1. **Atomic writes are actually atomic.** The suite's [`vn_platform::store`] owns
//!    the unique temporary name, the sync and the rename.
//! 2. **Appends are synced.** `sync_data` after each line, so a power cut does not
//!    lose the invoice the person just recorded.
//! 3. **One window at a time.** The suite's [`vn_platform::instance::InstanceGuard`]
//!    holds the folder for the window's lifetime.
//! 4. **The size walk is cached.** `describe` walked every file on every model
//!    build; it now runs once and is invalidated by a write.

#![warn(missing_docs)]
#![forbid(unsafe_code)]
#![allow(unreachable_pub)]

mod place;

pub mod corpus;
pub mod documents;
pub mod model;
pub mod pack;
pub mod risk;
pub mod settings;
pub mod vault;

/// The vault's own location vocabulary, at the path it has always had.
///
/// The generic folder policy moved to [`vn_platform::paths`], but the vault's contract
/// — a pointer file, a remembered choice, a default folder every existing vault is in —
/// is this application's. The legacy-vault test reads these names, so the path stays.
pub mod location {
    pub use crate::place::{
        AUDIT_LOG, DOCUMENT_INDEX, DOCUMENTS_DIR, Env, LEDGER_INVOICES, OBLIGATION_COMPLETIONS, PROFILE_FILE,
        ResolvedVault, SETTINGS_FILE, VaultLocationSource, VaultPointer, absolute, default_data_dir,
        looks_like_vault, read_vault_pointer, resolve_vault_location, vault_pointer_path,
        write_vault_pointer,
    };
}

pub use corpus::{CORPUS_DIR, CorpusLoad, read_corpus};
pub use documents::{DocumentEntry, sanitise_document_name};
pub use location::{
    Env, ResolvedVault, VaultLocationSource, VaultPointer, looks_like_vault, resolve_vault_location,
    vault_pointer_path,
};
pub use model::{DashboardModel, ModelConfig, build_model};
pub use pack::{PACK_DIR, PACK_ENV, PackCandidate, PackOrigin, PackResolution, PackSearch, resolve_pack};
pub use risk::{DataDirRisk, RiskLevel, check_data_dir_risk, find_git_root};
pub use settings::{Settings, Theme};
pub use vault::{AuditEvent, CompletionRecord, Vault, VaultStats};

use core::fmt;

/// The current instant as `YYYY-MM-DDTHH:MM:SS.mmmZ`, in UTC.
///
/// The suite reads the clock in `vn-platform` and formats it in `vn-core`; this is the
/// one line that joins the two, so a record written by this application reads exactly
/// like a record written by the reference.
#[must_use]
pub fn now_iso8601() -> String {
    vn_core::time::format_unix_millis(vn_platform::store::now_unix_millis())
}

/// Milliseconds since the Unix epoch.
#[must_use]
pub fn now_epoch_millis() -> i64 {
    vn_platform::store::now_unix_millis()
}

/// Why the vault could not be read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreError {
    /// A file operation failed.
    Io {
        /// The path involved.
        path: String,
        /// What the operating system said.
        message: String,
    },
    /// A JSON file is not JSON.
    NotJson {
        /// The path involved.
        path: String,
        /// What the parser said.
        message: String,
    },
    /// One line of a JSONL file is not JSON.
    Corrupt {
        /// The file, relative to the vault.
        path: String,
        /// The line number, counting from one.
        line: usize,
        /// What the parser said.
        message: String,
    },
    /// A document was named but is not on disk.
    MissingFile {
        /// The absolute path that was tried.
        path: String,
    },
    /// An upload arrived with no bytes.
    EmptyUpload,
    /// Another process holds the vault.
    Locked {
        /// What could not be acquired.
        path: String,
        /// Why.
        message: String,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, message } => write!(f, "{path}: {message}"),
            Self::NotJson { path, message } => write!(f, "{path} não é JSON válido: {message}"),
            Self::Corrupt { path, line, message } => {
                write!(f, "{path}:{line} está corrompido: {message}")
            }
            Self::MissingFile { path } => write!(f, "ficheiro não encontrado: {path}"),
            Self::EmptyUpload => f.write_str("o ficheiro recebido está vazio."),
            Self::Locked { path, message } => {
                write!(f, "o cofre está em uso ({path}): {message}")
            }
        }
    }
}

impl std::error::Error for StoreError {}

/// A `std::io::Error` with the path that caused it.
pub(crate) fn io_error(path: &std::path::Path, error: &std::io::Error) -> StoreError {
    StoreError::Io {
        path: path.display().to_string(),
        message: error.to_string(),
    }
}
