//! Opening the vault, and everything a page needs from it.
//!
//! A session owns three things for the lifetime of the window: the folder (locked, so
//! a second window cannot write to it), the rule pack (found on disk or compiled in,
//! for the year the window opened on), and the environment it resolved. Nothing here
//! decides anything either; it loads, and it rebuilds the model on demand.

use std::path::PathBuf;

use vn_platform::instance::InstanceGuard;
use vnf_core::rollover::PackDiff;
use vnf_core::rules::PackError;
use vnf_core::types::LoadedPack;
use vnf_store::location::{Env, VaultLocationSource, resolve_vault_location, vault_pointer_path};
use vnf_store::model::{DashboardModel, ModelConfig, ModelError, build_model};
use vnf_store::pack::{PackOrigin, PackResolution, PackSearch, resolve_pack};
use vnf_store::risk::{RiskLevel, check_data_dir_risk};
use vnf_store::{CorpusLoad, StoreError, Vault};

/// Why the window could not open a vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    /// A second window already has this folder.
    Locked(String),
    /// The folder is somewhere this application refuses to keep data.
    Refused(String),
    /// The vault could not be read.
    Store(String),
    /// The rule pack compiled into the binary is broken, or there is none.
    Pack(String),
}

impl core::fmt::Display for OpenError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Locked(message) | Self::Refused(message) | Self::Store(message) => f.write_str(message),
            Self::Pack(message) => write!(f, "não foi possível usar qualquer pacote de regras: {message}"),
        }
    }
}

impl std::error::Error for OpenError {}

/// Everything the window holds open.
pub struct Session {
    vault: Vault,
    pack: PackResolution,
    /// The documents the pack's citations are checked against.
    corpus: CorpusLoad,
    /// What moved between the pack in use and the one compiled in.
    changes: Option<PackDiff>,
    env: Env,
    /// Held for the lifetime of the window; dropping it releases the vault.
    _lock: InstanceGuard,
    version: String,
    runtime: String,
}

impl Session {
    /// Open the vault this machine resolves, and lock it.
    ///
    /// `year` decides which rule pack is looked for: the window opened in 2027 asks
    /// for `pt/2027.json` first and falls back to the newest pack the application can
    /// trust when that year has not been written yet.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when the folder is refused, already held by another window, or
    /// cannot be read, and when no rule pack at all can be loaded.
    pub fn open(version: &str, year: i64) -> Result<Self, OpenError> {
        let env = Env::from_process();
        let resolved = resolve_vault_location(None, &env);
        let risk = check_data_dir_risk(&resolved.dir);
        if risk.level == RiskLevel::Fatal
            && let Some(message) = risk.message
        {
            return Err(OpenError::Refused(message));
        }
        Self::open_in(&resolved.dir, &env, version, year)
    }

    /// Open a named folder, which is what a test does.
    ///
    /// # Errors
    ///
    /// [`OpenError`] when the folder cannot be created, is already held by another
    /// window, cannot be read, or when no rule pack at all can be loaded.
    pub fn open_in(dir: &std::path::Path, env: &Env, version: &str, year: i64) -> Result<Self, OpenError> {
        std::fs::create_dir_all(dir)
            .map_err(|error| OpenError::Store(format!("{}: {error}", dir.display())))?;
        let lock = InstanceGuard::acquire(dir).map_err(|error| OpenError::Locked(error.to_string()))?;
        let vault = Vault::new(dir);
        vault
            .ensure()
            .map_err(|error| OpenError::Store(error.to_string()))?;
        // A failed audit line is not a reason to refuse to open: the vault is still
        // readable, and the person can see the window.
        let _ = vault.append_audit("vault.opened", Some("janela"), &vnf_store::now_iso8601());
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf));
        let pack = resolve_pack(
            year,
            &PackSearch {
                explicit: None,
                env,
                exe_dir: exe_dir.as_deref(),
            },
        )
        .map_err(|error: PackError| OpenError::Pack(error.to_string()))?;
        // The evidence is read once, like the pack: the documents ship with the
        // application and do not change while the window is open. A folder that cannot
        // be read costs the checks, not the window.
        let corpus = match pack.sources_dir.as_deref() {
            Some(dir) => vnf_store::corpus::read_corpus(dir).unwrap_or_else(|error| CorpusLoad {
                root: Some(dir.to_path_buf()),
                notes: vec![error.to_string()],
                ..CorpusLoad::none()
            }),
            None => CorpusLoad::none(),
        };
        // A pack the application was given is compared with the one it was built with,
        // so the Regras page can say what moved. The comparison is the domain's own
        // function, the one `cargo xtask rules diff` prints.
        let changes = match vnf_core::rules::load_embedded() {
            Ok(embedded) if embedded.checksum != pack.loaded.checksum => {
                Some(vnf_core::rollover::diff(&embedded.pack, &pack.loaded.pack))
            }
            _ => None,
        };
        Ok(Self {
            vault,
            pack,
            corpus,
            changes,
            env: env.clone(),
            _lock: lock,
            version: version.to_owned(),
            runtime: runtime_line(),
        })
    }

    /// The vault.
    #[must_use]
    pub fn vault(&self) -> &Vault {
        &self.vault
    }

    /// The rule pack in use.
    #[must_use]
    pub fn pack(&self) -> &LoadedPack {
        &self.pack.loaded
    }

    /// Where the pack's bytes came from.
    #[must_use]
    pub fn pack_origin(&self) -> PackOrigin {
        self.pack.origin
    }

    /// Where the folder came from.
    #[must_use]
    pub fn data_dir_source(&self) -> VaultLocationSource {
        resolve_vault_location(None, &self.env).source
    }

    /// The pointer file that remembers a chosen folder.
    #[must_use]
    pub fn pointer_path(&self) -> PathBuf {
        vault_pointer_path(&self.env)
    }

    /// The application's version.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Rebuild the model for a date and year.
    ///
    /// # Errors
    ///
    /// [`ModelError`] when the vault cannot be read or a stored date is malformed.
    pub fn reload(&self, today: &str, year: i64) -> Result<DashboardModel, ModelError> {
        build_model(
            &self.vault,
            &ModelConfig {
                year,
                today: today.to_owned(),
                version: self.version.clone(),
                runtime: self.runtime.clone(),
                pack: &self.pack.loaded,
                pack_origin: self.pack.origin,
                pack_exact: self.pack.exact,
                pack_rejected: &self.pack.rejected,
                corpus: &self.corpus,
                changes: self.changes.as_ref(),
                data_dir_source: self.data_dir_source(),
                pointer_path: self.pointer_path(),
            },
        )
    }
}

/// The line the Diagnóstico page shows in place of the reference's Node version.
fn runtime_line() -> String {
    format!("{} · {}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Turn a store error into the message a page shows.
#[must_use]
pub fn describe(error: &StoreError) -> String {
    error.to_string()
}
