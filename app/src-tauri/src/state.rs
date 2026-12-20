//! État partagé de l'application : un seul coffre ouvert à la fois, dans un
//! `Mutex<Option<Vault>>`. `vault_lock` drop le coffre → le mot de passe maître
//! est zéroïsé.

use std::sync::Mutex;

use serde::Serialize;
use tauri::State;

use crypte_core::vault::Vault;

use crate::error::CommandError;

type CmdResult<T> = std::result::Result<T, CommandError>;

/// État de l'application : un coffre ouvert, ou rien.
#[derive(Default)]
pub struct AppState {
    pub(crate) vault: Mutex<Option<Vault>>,
}

/// Statut du coffre courant, exposé à l'UI.
#[derive(Debug, Clone, Serialize)]
pub struct VaultStatus {
    pub path: String,
    pub dirty: bool,
    /// Fichier clé utilisé pour ce coffre (`null` si mot de passe seul).
    pub keyfile: Option<String>,
    /// Vrai si une sauvegarde `.bak` est disponible.
    pub backup_available: bool,
}

/// Accès au coffre ouvert, erreur si verrouillé.
pub(crate) fn with_vault<F, T>(state: State<'_, AppState>, f: F) -> CmdResult<T>
where
    F: FnOnce(&mut Vault) -> CmdResult<T>,
{
    let mut guard = state
        .vault
        .lock()
        .map_err(|e| CommandError::internal(e.to_string()))?;
    let vault = guard
        .as_mut()
        .ok_or_else(|| CommandError::locked("coffre non ouvert"))?;
    f(vault)
}

pub(crate) fn status_of(vault: &Vault) -> VaultStatus {
    VaultStatus {
        path: vault.path().display().to_string(),
        dirty: vault.is_dirty(),
        keyfile: vault.keyfile_path(),
        backup_available: vault.has_backup(),
    }
}
