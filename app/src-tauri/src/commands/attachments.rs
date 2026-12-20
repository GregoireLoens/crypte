use tauri::State;

use crypte_core::transfer::write_private_file;
use crypte_core::vault::EntryDetails;

use crate::error::CommandError;
use crate::state::{with_vault, AppState};

use super::{parse_uuid, CmdResult};

/// Ajoute une pièce jointe lue depuis `source_path`.
#[tauri::command]
pub(crate) fn entry_attachment_add(
    state: State<'_, AppState>,
    uuid: String,
    name: String,
    source_path: String,
) -> CmdResult<EntryDetails> {
    let uuid = parse_uuid(&uuid)?;
    let metadata = std::fs::metadata(&source_path).map_err(CommandError::from)?;
    if !metadata.is_file() {
        return Err(CommandError::invalid_input(
            "la source de la pièce jointe n'est pas un fichier",
        ));
    }
    if metadata.len() > 25 * 1024 * 1024 {
        return Err(CommandError::invalid_input(
            "pièce jointe trop volumineuse (max 25 Mio)",
        ));
    }
    let data = std::fs::read(&source_path).map_err(CommandError::from)?;
    with_vault(state, |vault| {
        vault
            .add_attachment(uuid, &name, data)
            .map_err(CommandError::from)?;
        vault.entry(uuid).map_err(CommandError::from)
    })
}

/// Exporte une pièce jointe vers `target_path` (permissions `0600`).
#[tauri::command]
pub(crate) fn entry_attachment_export(
    state: State<'_, AppState>,
    uuid: String,
    name: String,
    target_path: String,
) -> CmdResult<()> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        let data = vault
            .attachment_data(uuid, &name)
            .map_err(CommandError::from)?;
        write_private_file(&target_path, &data).map_err(CommandError::from)
    })
}

/// Retire une pièce jointe d'une entrée.
#[tauri::command]
pub(crate) fn entry_attachment_remove(
    state: State<'_, AppState>,
    uuid: String,
    name: String,
) -> CmdResult<EntryDetails> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        vault
            .remove_attachment(uuid, &name)
            .map_err(CommandError::from)?;
        vault.entry(uuid).map_err(CommandError::from)
    })
}
