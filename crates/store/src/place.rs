//! Where the vault is, and why it is there.
//!
//! The vault is a folder a person owns, not the application's private storage: it is
//! pointed at, remembered, and refused when it sits inside a repository. That contract
//! is this application's, so it stays here. What the suite shares — that the operating
//! system's per-user data folder is a last resort and that a folder is only chosen after
//! it proves writable — comes from [`vn_platform::paths`].
//!
//! The environment arrives as a value rather than being read from the process, so a
//! test can ask "what would happen on a machine whose HOME is this?" without changing
//! the machine.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::StoreError;

/// The folder name the application owns in the home directory.
///
/// Kept as the default even though the platform has its own data folder: it is the
/// folder every existing vault is in, and moving it would make a year of records look
/// like they had been lost.
pub const VAULT_FOLDER: &str = ".vn-finance";

/// The file name the ledger uses.
pub const LEDGER_INVOICES: &str = "ledger/invoices.jsonl";
/// The file name the completions use.
pub const OBLIGATION_COMPLETIONS: &str = "obligations/completions.jsonl";
/// The file name the audit log uses.
pub const AUDIT_LOG: &str = "audit/audit.jsonl";
/// The profile's file name.
pub const PROFILE_FILE: &str = "profile.json";
/// The window's own preferences: today, the theme.
pub const SETTINGS_FILE: &str = "settings.json";
/// The archived-documents folder.
pub const DOCUMENTS_DIR: &str = "documents";
/// The document index's file name.
pub const DOCUMENT_INDEX: &str = "documents/index.json";

/// The environment the location logic reads.
///
/// A value, not a global: the process environment is read once at startup and
/// passed in, so a test states the machine it is pretending to be.
#[derive(Debug, Clone, Default)]
pub struct Env {
    vars: BTreeMap<String, String>,
    windows: bool,
}

impl Env {
    /// The real process environment.
    #[must_use]
    pub fn from_process() -> Self {
        let mut vars = BTreeMap::new();
        for key in [
            "USERPROFILE",
            "HOME",
            "XDG_DATA_HOME",
            "VN_FINANCE_DATA_DIR",
            "VN_FINANCE_ALLOW_IN_REPO",
            // The rule pack's door: the window has no command line, so a pack outside
            // the ones the application looks for can only arrive this way.
            crate::pack::PACK_ENV,
        ] {
            if let Ok(value) = std::env::var(key) {
                vars.insert(key.to_owned(), value);
            }
        }
        Self {
            vars,
            windows: cfg!(windows),
        }
    }

    /// An environment for a test, with the variables it names.
    #[must_use]
    pub fn for_test(vars: &[(&str, &str)], windows: bool) -> Self {
        Self {
            vars: vars
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
            windows,
        }
    }

    /// One variable, when it is set.
    #[must_use]
    pub fn var(&self, key: &str) -> Option<&str> {
        self.vars.get(key).map(String::as_str)
    }

    /// One variable, treating blank as unset — which is how the reference reads them.
    #[must_use]
    pub fn non_blank(&self, key: &str) -> Option<&str> {
        self.var(key).filter(|value| !value.trim().is_empty())
    }

    /// Whether this is pretending to be Windows.
    #[must_use]
    pub fn is_windows(&self) -> bool {
        self.windows
    }

    /// The home directory the platform would report.
    #[must_use]
    pub fn home(&self) -> Option<PathBuf> {
        let key = if self.windows { "USERPROFILE" } else { "HOME" };
        self.non_blank(key).map(PathBuf::from)
    }
}

/// Where the vault folder came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VaultLocationSource {
    /// A flag on this run.
    Flag,
    /// `VN_FINANCE_DATA_DIR`.
    Env,
    /// The folder remembered in the pointer file.
    Pointer,
    /// The default.
    Default,
}

impl VaultLocationSource {
    /// The phrase the interface uses for it.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Flag => "flag",
            Self::Env => "env",
            Self::Pointer => "pointer",
            Self::Default => "default",
        }
    }
}

/// The small file that remembers the folder someone picked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultPointer {
    /// The folder.
    pub path: String,
    /// When it was chosen.
    #[serde(default)]
    pub chosen_at: String,
    /// Which interface chose it, for the audit line.
    #[serde(default)]
    pub by: String,
}

/// Which folder is the vault, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedVault {
    /// The folder.
    pub dir: PathBuf,
    /// Where that choice came from.
    pub source: VaultLocationSource,
    /// The pointer file, whether or not it exists.
    pub pointer_path: PathBuf,
    /// What the pointer said, when it was the thing that decided.
    pub pointer: Option<VaultPointer>,
}

/// Where the vault lives when nobody said otherwise.
///
/// `~/.vn-finance` is a fine default for a developer and a bad one for everybody
/// else: it is a hidden folder in the home directory, which is to say a folder the
/// person who owns the data cannot find. That is why the location is **remembered**
/// once it has been chosen. It is also where every existing vault is, so moving the
/// default would be a migration, not a port.
#[must_use]
pub fn default_data_dir(env: &Env) -> PathBuf {
    if env.is_windows() {
        return env.home().unwrap_or_default().join(VAULT_FOLDER);
    }
    let base = match env.non_blank("XDG_DATA_HOME") {
        Some(xdg) => PathBuf::from(xdg),
        None => env.home().unwrap_or_default().join(".local").join("share"),
    };
    base.join("vn-finance")
}

/// The pointer file's path. It lives beside the default vault, never inside a chosen
/// one, because a file that says where the vault is cannot live where you would have
/// to find it first.
#[must_use]
pub fn vault_pointer_path(env: &Env) -> PathBuf {
    default_data_dir(env).join("vault-location.json")
}

/// Read the remembered folder.
///
/// A pointer that cannot be read is **not** a reason to lose access to the data: it
/// is ignored, and resolution falls back to the default, which the interface can then
/// offer to change again.
#[must_use]
pub fn read_vault_pointer(env: &Env) -> Option<VaultPointer> {
    let file = vn_platform::store::JsonFile::<serde_json::Value>::new(vault_pointer_path(env));
    let load = file.load();
    if !load.is_loaded() {
        return None;
    }
    let path = load
        .value
        .get("path")
        .and_then(serde_json::Value::as_str)?
        .trim()
        .to_owned();
    if path.is_empty() {
        return None;
    }
    Some(VaultPointer {
        path,
        chosen_at: load
            .value
            .get("chosenAt")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        by: load
            .value
            .get("by")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("desconhecido")
            .to_owned(),
    })
}

/// Remember the chosen folder.
///
/// # Errors
///
/// [`StoreError::Io`] when the pointer cannot be written.
pub fn write_vault_pointer(dir: &Path, by: &str, at: &str, env: &Env) -> Result<VaultPointer, StoreError> {
    let pointer = VaultPointer {
        path: absolute(dir).display().to_string(),
        chosen_at: at.to_owned(),
        by: by.to_owned(),
    };
    let mut text = serde_json::to_string_pretty(&pointer).map_err(|error| StoreError::Io {
        path: vault_pointer_path(env).display().to_string(),
        message: error.to_string(),
    })?;
    text.push('\n');
    vn_platform::store::write_atomic(&vault_pointer_path(env), text.as_bytes()).map_err(|error| {
        StoreError::Io {
            path: vault_pointer_path(env).display().to_string(),
            message: error.to_string(),
        }
    })?;
    Ok(pointer)
}

/// Which folder is the vault, and why.
#[must_use]
pub fn resolve_vault_location(explicit: Option<&Path>, env: &Env) -> ResolvedVault {
    let pointer_path = vault_pointer_path(env);
    if let Some(dir) = explicit.filter(|dir| !dir.as_os_str().is_empty()) {
        return ResolvedVault {
            dir: absolute(dir),
            source: VaultLocationSource::Flag,
            pointer_path,
            pointer: None,
        };
    }
    if let Some(from_env) = env.non_blank("VN_FINANCE_DATA_DIR") {
        return ResolvedVault {
            dir: absolute(Path::new(from_env)),
            source: VaultLocationSource::Env,
            pointer_path,
            pointer: None,
        };
    }
    if let Some(pointer) = read_vault_pointer(env) {
        return ResolvedVault {
            dir: absolute(Path::new(&pointer.path)),
            source: VaultLocationSource::Pointer,
            pointer_path,
            pointer: Some(pointer),
        };
    }
    ResolvedVault {
        dir: default_vault(env),
        source: VaultLocationSource::Default,
        pointer_path,
        pointer: None,
    }
}

/// The default folder, after the suite's writability probe.
///
/// `~/.vn-finance` is tried first, because that is where every existing vault is. A
/// machine where it cannot be written falls back to the platform's per-user data folder
/// — the suite's own policy — rather than refusing to open a window.
fn default_vault(env: &Env) -> PathBuf {
    let preferred = default_data_dir(env);
    if vn_platform::paths::probe(&preferred) {
        return preferred;
    }
    vn_platform::paths::Paths::for_app("vn-finance", "VN_FINANCE")
        .map(|paths| paths.data_dir)
        .unwrap_or(preferred)
}

/// Make a path absolute without touching the filesystem's symlinks.
#[must_use]
pub fn absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// `true` when the folder already holds vault data.
#[must_use]
pub fn looks_like_vault(dir: &Path) -> bool {
    dir.join(PROFILE_FILE).exists() || dir.join(DOCUMENTS_DIR).is_dir() || dir.join(LEDGER_INVOICES).exists()
}
