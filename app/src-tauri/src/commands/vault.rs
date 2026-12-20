use std::path::Path;

use tauri::{AppHandle, State};

use crypte_core::audit::{try_audit, AuditReport};
use crypte_core::vault::Vault;

use crate::config::{last_vault_file, read_last_vault};
use crate::error::CommandError;
use crate::session::{build_credentials, finish_open, remember_keyfile};
use crate::state::{status_of, with_vault, AppState, VaultStatus};

use super::CmdResult;

/// Chemin du dernier coffre ouvert, à présélectionner au lancement.
#[tauri::command]
pub(crate) fn last_vault_path(app: AppHandle) -> CmdResult<Option<String>> {
    let Some(file) = last_vault_file(&app) else {
        return Ok(None);
    };
    let last = read_last_vault(&file)?;
    if last.is_none() {
        // Entrée absente/périmée (fichier déplacé ou supprimé) : on nettoie.
        let _ = std::fs::remove_file(&file);
    }
    Ok(last)
}

/// Crée un coffre neuf et l'ouvre (mot de passe et/ou fichier clé).
#[tauri::command]
pub(crate) fn vault_create(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    password: String,
    keyfile: Option<String>,
) -> CmdResult<VaultStatus> {
    let credentials = build_credentials(&password, keyfile.as_deref())?;
    let vault = Vault::create_with(&path, credentials)
        .map_err(|e| CommandError::from(e).with_path(Path::new(&path)))?;
    finish_open(&app, state, vault)
}

/// Ouvre un coffre `.kdbx` existant (mot de passe et/ou fichier clé).
#[tauri::command]
pub(crate) fn vault_open(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    password: String,
    keyfile: Option<String>,
) -> CmdResult<VaultStatus> {
    let credentials = build_credentials(&password, keyfile.as_deref())?;
    let vault = Vault::open_with(&path, credentials)
        .map_err(|e| CommandError::from(e).with_path(Path::new(&path)))?;
    finish_open(&app, state, vault)
}

/// Verrouille : drop le coffre (mot de passe maître zéroïsé).
#[tauri::command]
pub(crate) fn vault_lock(state: State<'_, AppState>) -> CmdResult<()> {
    *state
        .vault
        .lock()
        .map_err(|e| CommandError::internal(e.to_string()))? = None;
    Ok(())
}

/// Sauvegarde le coffre ouvert (atomique).
#[tauri::command]
pub(crate) fn vault_save(state: State<'_, AppState>) -> CmdResult<VaultStatus> {
    with_vault(state, |vault| {
        vault.save().map_err(CommandError::from)?;
        Ok(status_of(vault))
    })
}

/// Statut du coffre courant (`None` si verrouillé).
#[tauri::command]
pub(crate) fn vault_status(state: State<'_, AppState>) -> CmdResult<Option<VaultStatus>> {
    let guard = state
        .vault
        .lock()
        .map_err(|e| CommandError::internal(e.to_string()))?;
    Ok(guard.as_ref().map(status_of))
}

/// Change le mot de passe maître et/ou le fichier clé (re-chiffrement atomique).
///
/// `delete_snapshots` : supprime aussi les instantanés `.bak` horodatés
/// (sinon ils sont conservés, ouvrables avec l'ancien facteur).
#[tauri::command]
pub(crate) fn vault_rekey(
    app: AppHandle,
    state: State<'_, AppState>,
    password: String,
    keyfile: Option<String>,
    delete_snapshots: bool,
) -> CmdResult<VaultStatus> {
    let credentials = build_credentials(&password, keyfile.as_deref())?;
    let mut guard = state
        .vault
        .lock()
        .map_err(|e| CommandError::internal(e.to_string()))?;
    let vault = guard
        .as_mut()
        .ok_or_else(|| CommandError::locked("coffre non ouvert"))?;
    vault
        .rekey_with_options(credentials, delete_snapshots)
        .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
    let status = status_of(vault);
    drop(guard);
    remember_keyfile(&app, &status);
    Ok(status)
}

/// Rapport d'audit local du coffre ouvert.
#[tauri::command]
pub(crate) fn vault_audit(state: State<'_, AppState>) -> CmdResult<AuditReport> {
    with_vault(state, |vault| try_audit(vault).map_err(CommandError::from))
}
