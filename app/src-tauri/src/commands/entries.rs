use tauri::State;

use crypte_core::vault::{EntryDetails, EntryDraft, EntryInfo, TotpStatus};

use crate::error::CommandError;
use crate::state::{with_vault, AppState};

use super::{parse_uuid, CmdResult};

#[tauri::command]
pub(crate) fn entries_list(state: State<'_, AppState>) -> CmdResult<Vec<EntryInfo>> {
    with_vault(state, |vault| Ok(vault.entries()))
}

#[tauri::command]
pub(crate) fn entries_search(
    state: State<'_, AppState>,
    query: String,
) -> CmdResult<Vec<EntryInfo>> {
    with_vault(state, |vault| Ok(vault.search(&query)))
}

#[tauri::command]
pub(crate) fn entry_get(state: State<'_, AppState>, uuid: String) -> CmdResult<EntryDetails> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| vault.entry(uuid).map_err(CommandError::from))
}

#[tauri::command]
pub(crate) fn entry_add(
    state: State<'_, AppState>,
    group: String,
    draft: EntryDraft,
) -> CmdResult<String> {
    with_vault(state, |vault| {
        let uuid = vault.add_entry(&group, draft).map_err(CommandError::from)?;
        Ok(uuid.to_string())
    })
}

#[tauri::command]
pub(crate) fn entry_update(
    state: State<'_, AppState>,
    uuid: String,
    draft: EntryDraft,
) -> CmdResult<()> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        vault.update_entry(uuid, draft).map_err(CommandError::from)
    })
}

#[tauri::command]
pub(crate) fn entry_move(state: State<'_, AppState>, uuid: String, group: String) -> CmdResult<()> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        vault.move_entry(uuid, &group).map_err(CommandError::from)
    })
}

#[tauri::command]
pub(crate) fn entry_delete(state: State<'_, AppState>, uuid: String) -> CmdResult<()> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        vault.delete_entry(uuid).map_err(CommandError::from)
    })
}

/// Code TOTP courant d'une entrée.
#[tauri::command]
pub(crate) fn entry_totp(state: State<'_, AppState>, uuid: String) -> CmdResult<TotpStatus> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| vault.totp(uuid).map_err(CommandError::from))
}

/// Restaure une version historique d'une entrée.
#[tauri::command]
pub(crate) fn entry_restore_history(
    state: State<'_, AppState>,
    uuid: String,
    index: usize,
) -> CmdResult<EntryDetails> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        vault
            .restore_history(uuid, index)
            .map_err(CommandError::from)?;
        vault.entry(uuid).map_err(CommandError::from)
    })
}
