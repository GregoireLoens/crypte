use tauri::State;

use crypte_core::transfer::{
    read_import_csv, read_import_json, write_export_csv, write_export_json, ImportReport,
};

use crate::error::CommandError;
use crate::state::{with_vault, AppState};

use super::CmdResult;

/// Exporte le coffre (JSON ou CSV, secrets en clair) vers `path`.
#[tauri::command]
pub(crate) fn vault_export(
    state: State<'_, AppState>,
    path: String,
    format: String,
) -> CmdResult<usize> {
    with_vault(state, |vault| match format.to_ascii_lowercase().as_str() {
        "json" => write_export_json(vault, &path).map_err(CommandError::from),
        "csv" => write_export_csv(vault, &path).map_err(CommandError::from),
        other => Err(CommandError::invalid_input(format!(
            "format d'export inconnu : {other}"
        ))),
    })
}

/// Importe des entrées (JSON ou CSV) dans le coffre et sauvegarde.
#[tauri::command]
pub(crate) fn vault_import(
    state: State<'_, AppState>,
    path: String,
    format: String,
) -> CmdResult<ImportReport> {
    with_vault(state, |vault| {
        let report = match format.to_ascii_lowercase().as_str() {
            "json" => read_import_json(vault, &path),
            "csv" => read_import_csv(vault, &path),
            other => {
                return Err(CommandError::invalid_input(format!(
                    "format d'import inconnu : {other}"
                )))
            }
        }
        .map_err(CommandError::from)?;
        if report.imported > 0 {
            vault
                .save()
                .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
        }
        Ok(report)
    })
}
