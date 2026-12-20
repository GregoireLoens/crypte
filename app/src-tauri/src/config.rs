use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crypte_core::transfer::write_private_file;

use crate::error::CommandError;

type CmdResult<T> = std::result::Result<T, CommandError>;

/// Réglages non secrets persistés dans le dossier de configuration de l'app.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Délai d'effacement du presse-papiers (secondes, 5 à 120).
    pub clipboard_clear_seconds: u64,
    /// Verrouillage automatique après inactivité en minutes (0 = jamais, max 240).
    pub auto_lock_minutes: u64,
    /// Effacer le presse-papiers au verrouillage manuel/automatique.
    pub clear_clipboard_on_lock: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            clipboard_clear_seconds: 20,
            auto_lock_minutes: 5,
            clear_clipboard_on_lock: true,
        }
    }
}

impl Settings {
    pub(crate) fn validate(&self) -> CmdResult<()> {
        if !(5..=120).contains(&self.clipboard_clear_seconds) {
            return Err(CommandError::invalid_input(
                "délai presse-papiers hors limites (5 à 120 s)",
            ));
        }
        if self.auto_lock_minutes > 240 {
            return Err(CommandError::invalid_input(
                "verrouillage automatique hors limites (0 à 240 min)",
            ));
        }
        Ok(())
    }

    fn clamped(mut self) -> Self {
        self.clipboard_clear_seconds = self.clipboard_clear_seconds.clamp(5, 120);
        self.auto_lock_minutes = self.auto_lock_minutes.min(240);
        self
    }
}

pub(crate) const SETTINGS_FILE: &str = "settings.json";

// -- Dernier coffre ouvert -------------------------------------------------
//
// Le chemin du dernier coffre est persisté dans un fichier du dossier de
// configuration de l'app (`last-vault.txt`, jamais de mot de passe ni de
// contenu de fichier clé), lu au lancement pour présélectionner ce coffre sur
// l'écran de verrouillage.
// On passe par le backend plutôt que le `localStorage` du WebView : son
// origine change entre dev (`localhost:1420`) et prod (`tauri://localhost`),
// ce qui perdait la présélection d'un mode à l'autre.

const LAST_VAULT_FILE: &str = "last-vault.txt";
/// Association coffre → fichier clé (JSON), une entrée par coffre déjà ouvert
/// avec un fichier clé : rouvrir un coffre retrouve le bon fichier même si
/// d'autres coffres ont été ouverts entre-temps (comme KeePassXC, qui stocke
/// l'association par base).
const KEYFILES_FILE: &str = "keyfiles.json";
/// Ancien emplacement global (un seul fichier clé) : migré puis supprimé.
pub(crate) const LEGACY_LAST_KEYFILE_FILE: &str = "last-keyfile.txt";

/// Association chemin de coffre → chemin de fichier clé.
pub(crate) type KeyfileMap = std::collections::BTreeMap<String, String>;

pub(crate) fn config_file(app: &AppHandle, name: &str) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|dir| dir.join(name))
}

pub(crate) fn last_vault_file(app: &AppHandle) -> Option<PathBuf> {
    config_file(app, LAST_VAULT_FILE)
}

pub(crate) fn keyfiles_file(app: &AppHandle) -> Option<PathBuf> {
    config_file(app, KEYFILES_FILE)
}

/// Lit l'association coffre → fichier clé. Seule l'absence de fichier donne
/// une map vide ; une corruption ou une erreur I/O est remontée à l'appelant.
pub(crate) fn read_keyfile_map(file: &Path) -> CmdResult<KeyfileMap> {
    let raw = match std::fs::read_to_string(file) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(KeyfileMap::new());
        }
        Err(e) => return Err(CommandError::from(e)),
    };
    serde_json::from_str(&raw).map_err(|e| {
        CommandError::invalid_input(format!("association de fichiers clés invalide : {e}"))
    })
}

/// Écrit l'association coffre → fichier clé (best effort).
pub(crate) fn write_keyfile_map(file: &Path, map: &KeyfileMap) {
    if let Ok(json) = serde_json::to_string_pretty(map) {
        write_config_file(file, &json);
    }
}

pub(crate) fn path_is_file(path: &Path) -> CmdResult<bool> {
    match std::fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(CommandError::from(e)),
    }
}

fn read_existing_path(file: &Path) -> CmdResult<Option<String>> {
    let raw = match std::fs::read_to_string(file) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(CommandError::from(e)),
    };
    let path = raw.trim();
    if path.is_empty() {
        return Ok(None);
    }
    if path_is_file(Path::new(path))? {
        Ok(Some(path.to_string()))
    } else {
        Ok(None)
    }
}

/// Lit le dernier coffre mémorisé, seulement s'il existe toujours sur disque.
pub(crate) fn read_last_vault(file: &Path) -> CmdResult<Option<String>> {
    read_existing_path(file)
}

/// Fichier clé mémorisé, seulement s'il existe toujours sur disque.
pub(crate) fn read_last_keyfile(file: &Path) -> CmdResult<Option<String>> {
    read_existing_path(file)
}

/// Mémorise le chemin du coffre qui vient d'être ouvert/créé (best effort :
/// un échec d'écriture ne doit pas empêcher le déverrouillage).
pub(crate) fn write_last_vault(file: &Path, vault_path: &str) {
    write_config_file(file, vault_path);
}

fn write_config_file(file: &Path, value: &str) {
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Écriture atomique et permissions propriétaire (0600 sur Unix).
    let _ = write_private_file(file, value.as_bytes());
}

pub(crate) fn read_settings(file: &Path) -> CmdResult<Settings> {
    let raw = match std::fs::read_to_string(file) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Settings::default());
        }
        Err(e) => return Err(CommandError::from(e)),
    };
    serde_json::from_str::<Settings>(&raw)
        .map(Settings::clamped)
        .map_err(|e| CommandError::invalid_input(format!("réglages invalides : {e}")))
}

pub(crate) fn write_settings(file: &Path, settings: &Settings) -> CmdResult<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(CommandError::from)?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(CommandError::from)?;
    write_private_file(file, json.as_bytes()).map_err(CommandError::from)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::error::CommandErrorCode;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("crypte-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn last_vault_round_trip() {
        let dir = temp_dir("last-vault");
        let vault = dir.join("coffre.kdbx");
        std::fs::write(&vault, b"x").unwrap();
        let file = dir.join(LAST_VAULT_FILE);

        assert_eq!(read_last_vault(&file).unwrap(), None);
        write_last_vault(&file, vault.to_str().unwrap());
        assert_eq!(
            read_last_vault(&file).unwrap(),
            vault.to_str().map(str::to_string)
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn last_vault_ignored_when_file_gone() {
        let dir = temp_dir("last-vault-gone");
        let file = dir.join(LAST_VAULT_FILE);
        write_last_vault(&file, dir.join("absent.kdbx").to_str().unwrap());
        assert_eq!(read_last_vault(&file).unwrap(), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keyfile_map_round_trip_per_vault() {
        let dir = temp_dir("keyfiles");
        let file = dir.join(KEYFILES_FILE);

        assert!(read_keyfile_map(&file).unwrap().is_empty());

        // Deux coffres, deux fichiers clés différents : l'association est
        // mémorisée par coffre, pas globalement.
        let mut map = read_keyfile_map(&file).unwrap();
        map.insert("a.kdbx".into(), "a.key".into());
        map.insert("b.kdbx".into(), "b.key".into());
        write_keyfile_map(&file, &map);

        let map = read_keyfile_map(&file).unwrap();
        assert_eq!(map.get("a.kdbx").map(String::as_str), Some("a.key"));
        assert_eq!(map.get("b.kdbx").map(String::as_str), Some("b.key"));

        // Oublier un coffre ne touche pas à l'association de l'autre.
        let mut map = read_keyfile_map(&file).unwrap();
        map.remove("a.kdbx");
        write_keyfile_map(&file, &map);
        let map = read_keyfile_map(&file).unwrap();
        assert!(!map.contains_key("a.kdbx"));
        assert_eq!(map.get("b.kdbx").map(String::as_str), Some("b.key"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupted_keyfile_map_is_an_error_and_is_preserved() {
        let dir = temp_dir("keyfiles-corrupt");
        let file = dir.join(KEYFILES_FILE);
        std::fs::write(&file, b"{not json").unwrap();
        let error = read_keyfile_map(&file).unwrap_err();
        assert_eq!(error.code, CommandErrorCode::InvalidInput);
        assert_eq!(std::fs::read(&file).unwrap(), b"{not json");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn settings_defaults_validation_and_clamping() {
        let defaults = Settings::default();
        assert_eq!(defaults.clipboard_clear_seconds, 20);
        assert_eq!(defaults.auto_lock_minutes, 5);
        assert!(defaults.clear_clipboard_on_lock);
        assert!(defaults.validate().is_ok());

        let bad_clipboard = Settings {
            clipboard_clear_seconds: 2,
            ..Settings::default()
        };
        let error = bad_clipboard.validate().unwrap_err();
        assert_eq!(error.code, CommandErrorCode::InvalidInput);
        assert_eq!(
            error.message,
            "délai presse-papiers hors limites (5 à 120 s)"
        );
        let bad_auto_lock = Settings {
            auto_lock_minutes: 999,
            ..Settings::default()
        };
        let error = bad_auto_lock.validate().unwrap_err();
        assert_eq!(error.code, CommandErrorCode::InvalidInput);
        assert_eq!(
            error.message,
            "verrouillage automatique hors limites (0 à 240 min)"
        );

        let clamped = bad_auto_lock.clamped();
        assert_eq!(clamped.auto_lock_minutes, 240);
        assert_eq!(bad_clipboard.clamped().clipboard_clear_seconds, 5);
    }

    #[test]
    fn settings_round_trip_and_corrupted_error() {
        let dir = temp_dir("settings");
        let file = dir.join(SETTINGS_FILE);

        // Fichier absent → valeurs par défaut.
        assert_eq!(read_settings(&file).unwrap().clipboard_clear_seconds, 20);

        let custom = Settings {
            clipboard_clear_seconds: 45,
            auto_lock_minutes: 15,
            clear_clipboard_on_lock: false,
        };
        write_settings(&file, &custom).unwrap();
        let loaded = read_settings(&file).unwrap();
        assert_eq!(loaded.clipboard_clear_seconds, 45);
        assert_eq!(loaded.auto_lock_minutes, 15);
        assert!(!loaded.clear_clipboard_on_lock);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        // JSON corrompu → erreur explicite, sans réécrire le fichier.
        std::fs::write(&file, "{pas du json").unwrap();
        let error = read_settings(&file).unwrap_err();
        assert_eq!(error.code, CommandErrorCode::InvalidInput);
        assert_eq!(std::fs::read(&file).unwrap(), b"{pas du json");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
