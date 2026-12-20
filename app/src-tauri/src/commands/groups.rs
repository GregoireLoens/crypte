use tauri::State;

use crypte_core::vault::GroupInfo;

use crate::error::CommandError;
use crate::state::{with_vault, AppState};

use super::CmdResult;

#[tauri::command]
pub(crate) fn groups_list(state: State<'_, AppState>) -> CmdResult<Vec<GroupInfo>> {
    with_vault(state, |vault| Ok(vault.groups()))
}

#[tauri::command]
pub(crate) fn group_create(state: State<'_, AppState>, path: String) -> CmdResult<()> {
    with_vault(state, |vault| {
        vault.create_group(&path).map_err(CommandError::from)
    })
}

#[tauri::command]
pub(crate) fn group_rename(
    state: State<'_, AppState>,
    path: String,
    name: String,
) -> CmdResult<()> {
    with_vault(state, |vault| {
        vault.rename_group(&path, &name).map_err(CommandError::from)
    })
}

#[tauri::command]
pub(crate) fn group_delete(state: State<'_, AppState>, path: String) -> CmdResult<()> {
    with_vault(state, |vault| {
        vault.delete_group(&path).map_err(CommandError::from)
    })
}
