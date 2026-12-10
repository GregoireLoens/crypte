//! Backend Tauri de Crypte : commandes pilotant `crypte-core`.
//!
//! État : un seul coffre ouvert à la fois, dans un `Mutex<Option<Vault>>`.
//! `vault_lock` drop le coffre → le mot de passe maître est zéroïsé.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use secrecy::{ExposeSecret, SecretString};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

use crypte_core::generator::{generate_password, PasswordOptions};
use crypte_core::keyfile::{generate_keyfile, KeyFile};
use crypte_core::vault::{Credentials, EntryDetails, EntryDraft, EntryInfo, GroupInfo, Vault};

type CmdResult<T> = std::result::Result<T, String>;

/// État de l'application : un coffre ouvert, ou rien.
#[derive(Default)]
pub struct AppState {
    vault: Mutex<Option<Vault>>,
}

/// Statut du coffre courant, exposé à l'UI.
#[derive(Debug, Clone, Serialize)]
pub struct VaultStatus {
    pub path: String,
    pub dirty: bool,
    /// Fichier clé utilisé pour ce coffre (`null` si mot de passe seul).
    pub keyfile: Option<String>,
}

fn to_string<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Accès au coffre ouvert, erreur si verrouillé.
fn with_vault<F, T>(state: State<'_, AppState>, f: F) -> CmdResult<T>
where
    F: FnOnce(&mut Vault) -> CmdResult<T>,
{
    let mut guard = state.vault.lock().map_err(to_string)?;
    let vault = guard.as_mut().ok_or("coffre non ouvert")?;
    f(vault)
}

fn parse_uuid(s: &str) -> CmdResult<Uuid> {
    Uuid::parse_str(s).map_err(|e| format!("uuid invalide : {e}"))
}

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
/// Chemin du fichier clé utilisé par le dernier coffre (facultatif).
const LAST_KEYFILE_FILE: &str = "last-keyfile.txt";

fn config_file(app: &AppHandle, name: &str) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|dir| dir.join(name))
}

fn last_vault_file(app: &AppHandle) -> Option<PathBuf> {
    config_file(app, LAST_VAULT_FILE)
}

fn last_keyfile_file(app: &AppHandle) -> Option<PathBuf> {
    config_file(app, LAST_KEYFILE_FILE)
}

/// Lit le dernier coffre mémorisé, seulement s'il existe toujours sur disque.
fn read_last_vault(file: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(file).ok()?;
    let path = raw.trim();
    (!path.is_empty() && Path::new(path).is_file()).then(|| path.to_string())
}

/// Fichier clé mémorisé, seulement s'il existe toujours sur disque.
fn read_last_keyfile(file: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(file).ok()?;
    let path = raw.trim();
    (!path.is_empty() && Path::new(path).is_file()).then(|| path.to_string())
}

/// Mémorise le chemin du coffre qui vient d'être ouvert/créé (best effort :
/// un échec d'écriture ne doit pas empêcher le déverrouillage).
fn write_last_vault(file: &Path, vault_path: &str) {
    write_config_file(file, vault_path);
}

/// Mémorise (ou oublie, avec `None`) le fichier clé associé au coffre.
fn write_last_keyfile(file: &Path, keyfile_path: Option<&str>) {
    match keyfile_path {
        Some(path) => write_config_file(file, path),
        // Un coffre ouvert sans fichier clé ne doit pas garder l'ancien chemin.
        None => {
            let _ = std::fs::remove_file(file);
        }
    }
}

fn write_config_file(file: &Path, value: &str) {
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(file, value);
}

/// Chemin du dernier coffre ouvert, à présélectionner au lancement.
#[tauri::command]
fn last_vault_path(app: AppHandle) -> CmdResult<Option<String>> {
    let Some(file) = last_vault_file(&app) else {
        return Ok(None);
    };
    let last = read_last_vault(&file);
    if last.is_none() {
        // Entrée absente/périmée (fichier déplacé ou supprimé) : on nettoie.
        let _ = std::fs::remove_file(&file);
    }
    Ok(last)
}

/// Chemin du fichier clé utilisé par le dernier coffre, s'il y en avait un.
#[tauri::command]
fn last_keyfile_path(app: AppHandle) -> CmdResult<Option<String>> {
    let Some(file) = last_keyfile_file(&app) else {
        return Ok(None);
    };
    let last = read_last_keyfile(&file);
    if last.is_none() {
        let _ = std::fs::remove_file(&file);
    }
    Ok(last)
}

// -- Fichiers clés -----------------------------------------------------------

/// Vérifie qu'un fichier clé est lisible et non vide (feedback UI immédiat).
#[tauri::command]
fn keyfile_check(path: String) -> CmdResult<()> {
    KeyFile::load(&path).map(|_| ()).map_err(to_string)
}

/// Génère un fichier clé (32 octets aléatoires, format KeePass) sur disque.
#[tauri::command]
fn keyfile_generate(path: String) -> CmdResult<()> {
    generate_keyfile(&path).map_err(to_string)
}

/// Construit les credentials d'un coffre à partir de ce que l'UI fournit :
/// mot de passe facultatif + fichier clé facultatif.
fn build_credentials(password: &str, keyfile_path: Option<&str>) -> CmdResult<Credentials> {
    let mut credentials = Credentials::default();
    if !password.is_empty() {
        credentials = credentials.with_password(SecretString::from(password.to_string()));
    }
    if let Some(keyfile_path) = keyfile_path.filter(|p| !p.trim().is_empty()) {
        let keyfile = KeyFile::load(keyfile_path).map_err(to_string)?;
        credentials = credentials.with_keyfile(keyfile);
    }
    if credentials.is_empty() {
        return Err("mot de passe et/ou fichier clé requis".to_string());
    }
    Ok(credentials)
}

/// Ouvre (ou crée) le coffre, mémorise les chemins du coffre et du fichier clé.
fn finish_open(
    app: &AppHandle,
    state: State<'_, AppState>,
    vault: Vault,
    keyfile_path: Option<&str>,
) -> CmdResult<VaultStatus> {
    let status = VaultStatus {
        path: vault.path().display().to_string(),
        dirty: vault.is_dirty(),
        keyfile: keyfile_path.map(str::to_string),
    };
    if let Some(file) = last_vault_file(app) {
        write_last_vault(&file, &status.path);
    }
    if let Some(file) = last_keyfile_file(app) {
        write_last_keyfile(&file, status.keyfile.as_deref());
    }
    *state.vault.lock().map_err(to_string)? = Some(vault);
    Ok(status)
}

// -- Coffre -----------------------------------------------------------------

/// Crée un coffre neuf et l'ouvre (mot de passe et/ou fichier clé).
#[tauri::command]
fn vault_create(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    password: String,
    keyfile: Option<String>,
) -> CmdResult<VaultStatus> {
    let credentials = build_credentials(&password, keyfile.as_deref())?;
    let vault = Vault::create_with(&path, credentials)
        .map_err(|e| crypte_core::error::context_path(&e, Path::new(&path)))?;
    finish_open(&app, state, vault, keyfile.as_deref())
}

/// Ouvre un coffre `.kdbx` existant (mot de passe et/ou fichier clé).
#[tauri::command]
fn vault_open(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    password: String,
    keyfile: Option<String>,
) -> CmdResult<VaultStatus> {
    let credentials = build_credentials(&password, keyfile.as_deref())?;
    let vault = Vault::open_with(&path, credentials)
        .map_err(|e| crypte_core::error::context_path(&e, Path::new(&path)))?;
    finish_open(&app, state, vault, keyfile.as_deref())
}

/// Verrouille : drop le coffre (mot de passe maître zéroïsé).
#[tauri::command]
fn vault_lock(state: State<'_, AppState>) -> CmdResult<()> {
    *state.vault.lock().map_err(to_string)? = None;
    Ok(())
}

/// Sauvegarde le coffre ouvert (atomique).
#[tauri::command]
fn vault_save(state: State<'_, AppState>) -> CmdResult<VaultStatus> {
    with_vault(state, |vault| {
        vault.save().map_err(to_string)?;
        Ok(VaultStatus {
            path: vault.path().display().to_string(),
            dirty: vault.is_dirty(),
            keyfile: vault.keyfile_path(),
        })
    })
}

/// Statut du coffre courant (`None` si verrouillé).
#[tauri::command]
fn vault_status(state: State<'_, AppState>) -> CmdResult<Option<VaultStatus>> {
    let guard = state.vault.lock().map_err(to_string)?;
    Ok(guard.as_ref().map(|v| VaultStatus {
        path: v.path().display().to_string(),
        dirty: v.is_dirty(),
        keyfile: v.keyfile_path(),
    }))
}

// -- Groupes (dossiers) --------------------------------------------------------

#[tauri::command]
fn groups_list(state: State<'_, AppState>) -> CmdResult<Vec<GroupInfo>> {
    with_vault(state, |vault| Ok(vault.groups()))
}

#[tauri::command]
fn group_create(state: State<'_, AppState>, path: String) -> CmdResult<()> {
    with_vault(state, |vault| vault.create_group(&path).map_err(to_string))
}

#[tauri::command]
fn group_rename(state: State<'_, AppState>, path: String, name: String) -> CmdResult<()> {
    with_vault(state, |vault| {
        vault.rename_group(&path, &name).map_err(to_string)
    })
}

#[tauri::command]
fn group_delete(state: State<'_, AppState>, path: String) -> CmdResult<()> {
    with_vault(state, |vault| vault.delete_group(&path).map_err(to_string))
}

// -- Entrées ------------------------------------------------------------------

#[tauri::command]
fn entries_list(state: State<'_, AppState>) -> CmdResult<Vec<EntryInfo>> {
    with_vault(state, |vault| Ok(vault.entries()))
}

#[tauri::command]
fn entries_search(state: State<'_, AppState>, query: String) -> CmdResult<Vec<EntryInfo>> {
    with_vault(state, |vault| Ok(vault.search(&query)))
}

#[tauri::command]
fn entry_get(state: State<'_, AppState>, uuid: String) -> CmdResult<EntryDetails> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| vault.entry(uuid).map_err(to_string))
}

#[tauri::command]
fn entry_add(state: State<'_, AppState>, group: String, draft: EntryDraft) -> CmdResult<String> {
    with_vault(state, |vault| {
        let uuid = vault.add_entry(&group, draft).map_err(to_string)?;
        Ok(uuid.to_string())
    })
}

#[tauri::command]
fn entry_update(state: State<'_, AppState>, uuid: String, draft: EntryDraft) -> CmdResult<()> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        vault.update_entry(uuid, draft).map_err(to_string)
    })
}

#[tauri::command]
fn entry_move(state: State<'_, AppState>, uuid: String, group: String) -> CmdResult<()> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        vault.move_entry(uuid, &group).map_err(to_string)
    })
}

#[tauri::command]
fn entry_delete(state: State<'_, AppState>, uuid: String) -> CmdResult<()> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| vault.delete_entry(uuid).map_err(to_string))
}

// -- Générateur ----------------------------------------------------------------

/// Génère un mot de passe. Le retour est une `String` simple : l'UI l'envoie
/// au presse-papiers (auto-effacement géré côté frontend).
#[tauri::command]
fn generate(options: PasswordOptions) -> CmdResult<String> {
    let pw = generate_password(&options).map_err(to_string)?;
    Ok(pw.expose_secret().to_string())
}

// -- Bootstrap -----------------------------------------------------------------

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            last_vault_path,
            last_keyfile_path,
            keyfile_check,
            keyfile_generate,
            vault_create,
            vault_open,
            vault_lock,
            vault_save,
            vault_status,
            groups_list,
            group_create,
            group_rename,
            group_delete,
            entries_list,
            entries_search,
            entry_get,
            entry_add,
            entry_update,
            entry_move,
            entry_delete,
            generate,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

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

        assert_eq!(read_last_vault(&file), None);
        write_last_vault(&file, vault.to_str().unwrap());
        assert_eq!(read_last_vault(&file), vault.to_str().map(str::to_string));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn last_vault_ignored_when_file_gone() {
        let dir = temp_dir("last-vault-gone");
        let file = dir.join(LAST_VAULT_FILE);
        write_last_vault(&file, dir.join("absent.kdbx").to_str().unwrap());
        assert_eq!(read_last_vault(&file), None);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn last_keyfile_round_trip_and_cleared_without_keyfile() {
        let dir = temp_dir("last-keyfile");
        let keyfile = dir.join("coffre.key");
        std::fs::write(&keyfile, [0u8; 32]).unwrap();
        let file = dir.join(LAST_KEYFILE_FILE);

        assert_eq!(read_last_keyfile(&file), None);
        write_last_keyfile(&file, Some(keyfile.to_str().unwrap()));
        assert_eq!(
            read_last_keyfile(&file),
            keyfile.to_str().map(str::to_string)
        );

        // Un coffre ouvert sans fichier clé oublie l'ancien chemin.
        write_last_keyfile(&file, None);
        assert!(!file.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn credentials_require_password_or_keyfile() {
        assert!(build_credentials("", None).is_err());
        assert!(build_credentials("", Some("  ")).is_err());

        let pw_only = build_credentials("master-pw", None).unwrap();
        assert!(pw_only.has_password() && pw_only.keyfile().is_none());

        let dir = temp_dir("creds-keyfile");
        let keyfile = dir.join("coffre.key");
        std::fs::write(&keyfile, [1u8; 32]).unwrap();
        let key_only = build_credentials("", Some(keyfile.to_str().unwrap())).unwrap();
        assert!(!key_only.has_password() && key_only.keyfile().is_some());

        // Fichier clé inexistant → erreur explicite.
        assert!(build_credentials("", Some(dir.join("absent.key").to_str().unwrap())).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
