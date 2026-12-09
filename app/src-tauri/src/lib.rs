//! Backend Tauri de Crypte : commandes pilotant `crypte-core`.
//!
//! État : un seul coffre ouvert à la fois, dans un `Mutex<Option<Vault>>`.
//! `vault_lock` drop le coffre → le mot de passe maître est zéroïsé.

use std::path::Path;
use std::sync::Mutex;

use secrecy::{ExposeSecret, SecretString};
use serde::Serialize;
use tauri::State;
use uuid::Uuid;

use crypte_core::generator::{generate_password, PasswordOptions};
use crypte_core::vault::{EntryDetails, EntryDraft, EntryInfo, GroupInfo, Vault};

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

// -- Coffre -----------------------------------------------------------------

/// Crée un coffre neuf et l'ouvre.
#[tauri::command]
fn vault_create(
    state: State<'_, AppState>,
    path: String,
    password: String,
) -> CmdResult<VaultStatus> {
    let vault = Vault::create(&path, SecretString::new(password))
        .map_err(|e| crypte_core::error::context_path(&e, Path::new(&path)))?;
    let status = VaultStatus {
        path: vault.path().display().to_string(),
        dirty: vault.is_dirty(),
    };
    *state.vault.lock().map_err(to_string)? = Some(vault);
    Ok(status)
}

/// Ouvre un coffre `.kdbx` existant.
#[tauri::command]
fn vault_open(
    state: State<'_, AppState>,
    path: String,
    password: String,
) -> CmdResult<VaultStatus> {
    let vault = Vault::open(&path, SecretString::new(password))
        .map_err(|e| crypte_core::error::context_path(&e, Path::new(&path)))?;
    let status = VaultStatus {
        path: vault.path().display().to_string(),
        dirty: vault.is_dirty(),
    };
    *state.vault.lock().map_err(to_string)? = Some(vault);
    Ok(status)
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
