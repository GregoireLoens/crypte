use tauri::{AppHandle, State};

use secrecy::SecretString;

use crypte_core::keyfile::KeyFile;
use crypte_core::vault::{Credentials, Vault};

use crate::config::{
    config_file, keyfiles_file, last_vault_file, read_keyfile_map, write_keyfile_map,
    write_last_vault, LEGACY_LAST_KEYFILE_FILE,
};
use crate::error::CommandError;
use crate::state::{status_of, AppState, VaultStatus};

type CmdResult<T> = std::result::Result<T, CommandError>;

/// Construit les credentials d'un coffre à partir de ce que l'UI fournit :
/// mot de passe facultatif + fichier clé facultatif.
pub(crate) fn build_credentials(
    password: &str,
    keyfile_path: Option<&str>,
) -> CmdResult<Credentials> {
    let mut credentials = Credentials::default();
    if !password.is_empty() {
        credentials = credentials.with_password(SecretString::from(password.to_string()));
    }
    if let Some(keyfile_path) = keyfile_path.filter(|p| !p.trim().is_empty()) {
        let keyfile = KeyFile::load(keyfile_path).map_err(CommandError::from)?;
        credentials = credentials.with_keyfile(keyfile);
    }
    if credentials.is_empty() {
        return Err(CommandError::invalid_input(
            "mot de passe et/ou fichier clé requis",
        ));
    }
    Ok(credentials)
}

/// Mémorise l'association coffre → fichier clé (et nettoie l'ancien format).
pub(crate) fn remember_keyfile(app: &AppHandle, status: &VaultStatus) {
    if let Some(file) = keyfiles_file(app) {
        // Best effort volontaire : ne jamais écraser une association corrompue
        // et ne pas empêcher le déverrouillage pour un échec de persistance.
        if let Ok(mut map) = read_keyfile_map(&file) {
            match status.keyfile.as_deref() {
                Some(keyfile) => {
                    map.insert(status.path.clone(), keyfile.to_string());
                }
                None => {
                    map.remove(&status.path);
                }
            }
            write_keyfile_map(&file, &map);
            if let Some(legacy) = config_file(app, LEGACY_LAST_KEYFILE_FILE) {
                let _ = std::fs::remove_file(legacy);
            }
        }
    }
}

/// Ouvre (ou crée) le coffre, mémorise les chemins du coffre et du fichier clé.
pub(crate) fn finish_open(
    app: &AppHandle,
    state: State<'_, AppState>,
    vault: Vault,
) -> CmdResult<VaultStatus> {
    let status = status_of(&vault);
    if let Some(file) = last_vault_file(app) {
        write_last_vault(&file, &status.path);
    }
    // Association par coffre : un coffre ouvert sans fichier clé oublie
    // l'ancienne association (jamais de fichier clé hérité d'un autre coffre).
    remember_keyfile(app, &status);
    *state
        .vault
        .lock()
        .map_err(|e| CommandError::internal(e.to_string()))? = Some(vault);
    Ok(status)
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
    fn credentials_require_password_or_keyfile() {
        let error = build_credentials("", None).unwrap_err();
        assert_eq!(error.code, CommandErrorCode::InvalidInput);
        assert_eq!(error.message, "mot de passe et/ou fichier clé requis");

        let error = build_credentials("", Some("  ")).unwrap_err();
        assert_eq!(error.code, CommandErrorCode::InvalidInput);

        let pw_only = build_credentials("master-pw", None).unwrap();
        assert!(pw_only.has_password() && pw_only.keyfile().is_none());

        let dir = temp_dir("creds-keyfile");
        let keyfile = dir.join("coffre.key");
        std::fs::write(&keyfile, [1u8; 32]).unwrap();
        let key_only = build_credentials("", Some(keyfile.to_str().unwrap())).unwrap();
        assert!(!key_only.has_password() && key_only.keyfile().is_some());

        // Fichier clé inexistant → erreur d'E/S explicite.
        let error =
            build_credentials("", Some(dir.join("absent.key").to_str().unwrap())).unwrap_err();
        assert_eq!(error.code, CommandErrorCode::Io);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
