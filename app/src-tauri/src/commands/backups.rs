use tauri::State;

use crypte_core::vault::BackupInfo;

use crate::error::CommandError;
use crate::state::{status_of, with_vault, AppState, VaultStatus};

use super::CmdResult;

/// Restaure le coffre depuis sa sauvegarde `.bak` roulante.
#[tauri::command]
pub(crate) fn vault_restore_backup(state: State<'_, AppState>) -> CmdResult<VaultStatus> {
    with_vault(state, |vault| {
        vault
            .restore_backup()
            .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
        Ok(status_of(vault))
    })
}

/// Crée un instantané `.bak` horodaté du coffre (enregistre d'abord les
/// modifications en attente pour que l'instantané corresponde à l'état affiché).
#[tauri::command]
pub(crate) fn vault_backup_create(state: State<'_, AppState>) -> CmdResult<BackupInfo> {
    with_vault(state, |vault| {
        if vault.is_dirty() {
            vault
                .save()
                .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
        }
        vault
            .create_backup()
            .map_err(|e| CommandError::from(e).with_path(vault.path()))
    })
}

/// Liste les instantanés `.bak` horodatés du coffre courant.
#[tauri::command]
pub(crate) fn vault_backup_list(state: State<'_, AppState>) -> CmdResult<Vec<BackupInfo>> {
    with_vault(state, |vault| {
        vault
            .try_list_backups()
            .map_err(|e| CommandError::from(e).with_path(vault.path()))
    })
}

/// Restaure un instantané `.bak` horodaté (instantané de sécurité créé avant).
#[tauri::command]
pub(crate) fn vault_backup_restore(
    state: State<'_, AppState>,
    name: String,
) -> CmdResult<VaultStatus> {
    with_vault(state, |vault| {
        vault
            .restore_backup_file(&name)
            .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
        Ok(status_of(vault))
    })
}

/// Supprime un instantané `.bak` horodaté et retourne la liste restante.
#[tauri::command]
pub(crate) fn vault_backup_delete(
    state: State<'_, AppState>,
    name: String,
) -> CmdResult<Vec<BackupInfo>> {
    with_vault(state, |vault| {
        vault
            .delete_backup_file(&name)
            .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
        vault
            .try_list_backups()
            .map_err(|e| CommandError::from(e).with_path(vault.path()))
    })
}
