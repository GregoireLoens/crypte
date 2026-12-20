use tauri::AppHandle;

use crate::config::{config_file, read_settings, write_settings, Settings, SETTINGS_FILE};
use crate::error::CommandError;

use super::CmdResult;

/// Lit les réglages persistés (valeurs par défaut si le fichier est absent).
#[tauri::command]
pub(crate) fn settings_get(app: AppHandle) -> CmdResult<Settings> {
    match config_file(&app, SETTINGS_FILE) {
        Some(file) => read_settings(&file),
        None => Ok(Settings::default()),
    }
}

/// Valide et enregistre les réglages.
#[tauri::command]
pub(crate) fn settings_update(app: AppHandle, settings: Settings) -> CmdResult<Settings> {
    settings.validate()?;
    let file = config_file(&app, SETTINGS_FILE)
        .ok_or_else(|| CommandError::internal("dossier de configuration indisponible"))?;
    write_settings(&file, &settings)?;
    Ok(settings)
}
