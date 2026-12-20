use std::path::Path;

use tauri::AppHandle;

use crypte_core::keyfile::{generate_keyfile, KeyFile};

use crate::config::{
    config_file, keyfiles_file, last_vault_file, path_is_file, read_keyfile_map, read_last_keyfile,
    read_last_vault, write_keyfile_map, LEGACY_LAST_KEYFILE_FILE,
};
use crate::error::CommandError;

use super::CmdResult;

/// Fichier clé associé à un coffre déjà ouvert avec un fichier clé.
///
/// L'association est mémorisée **par coffre** : ouvrir un autre coffre ne fait
/// pas ressurgir le fichier clé précédent. L'entrée est purgée si le fichier
/// clé a disparu du disque. L'ancien fichier global `last-keyfile.txt` est
/// migré vers cette association lors du premier appel, puis supprimé.
#[tauri::command]
pub(crate) fn keyfile_for_vault(app: AppHandle, vault: String) -> CmdResult<Option<String>> {
    let Some(file) = keyfiles_file(&app) else {
        return Ok(None);
    };
    let mut map = read_keyfile_map(&file)?;
    if let Some(path) = map.get(&vault) {
        if path_is_file(Path::new(path))? {
            return Ok(Some(path.clone()));
        }
        // Fichier clé déplacé ou supprimé : on oublie l'association périmée.
        map.remove(&vault);
        write_keyfile_map(&file, &map);
    }

    // Migration de l'ancien fichier global : il ne concerne que le dernier
    // coffre ouvert, on ne l'associe donc qu'à celui-ci.
    let Some(legacy_file) = config_file(&app, LEGACY_LAST_KEYFILE_FILE) else {
        return Ok(None);
    };
    let legacy = read_last_keyfile(&legacy_file)?;
    let is_last_vault = match last_vault_file(&app) {
        Some(file) => read_last_vault(&file)?,
        None => None,
    }
    .is_some_and(|last| last == vault);
    match (legacy, is_last_vault) {
        (Some(keyfile), true) => {
            map.insert(vault, keyfile.clone());
            write_keyfile_map(&file, &map);
            let _ = std::fs::remove_file(&legacy_file);
            Ok(Some(keyfile))
        }
        _ => Ok(None),
    }
}

/// Vérifie qu'un fichier clé est lisible et non vide (feedback UI immédiat).
#[tauri::command]
pub(crate) fn keyfile_check(path: String) -> CmdResult<()> {
    KeyFile::load(&path).map(|_| ()).map_err(CommandError::from)
}

/// Génère un fichier clé (32 octets aléatoires, format KeePass) sur disque.
#[tauri::command]
pub(crate) fn keyfile_generate(path: String) -> CmdResult<()> {
    generate_keyfile(&path).map_err(CommandError::from)
}
