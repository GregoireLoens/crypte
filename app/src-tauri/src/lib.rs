//! Backend Tauri de Crypte : commandes pilotant `crypte-core`.
//!
//! État : un seul coffre ouvert à la fois, dans un `Mutex<Option<Vault>>`.
//! `vault_lock` drop le coffre → le mot de passe maître est zéroïsé.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

use crypte_core::audit::{audit, AuditReport};
use crypte_core::generator::{generate_password, PasswordOptions};
use crypte_core::keyfile::{generate_keyfile, KeyFile};
use crypte_core::transfer::{
    read_import_csv, read_import_json, write_export_csv, write_export_json, write_private_file,
    ImportReport,
};
use crypte_core::vault::{
    BackupInfo, Credentials, EntryDetails, EntryDraft, EntryInfo, GroupInfo, TotpStatus, Vault,
};

pub mod error;

use error::CommandError;

type CmdResult<T> = std::result::Result<T, CommandError>;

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
    /// Vrai si une sauvegarde `.bak` est disponible.
    pub backup_available: bool,
}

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
    fn validate(&self) -> CmdResult<()> {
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

const SETTINGS_FILE: &str = "settings.json";

/// Accès au coffre ouvert, erreur si verrouillé.
fn with_vault<F, T>(state: State<'_, AppState>, f: F) -> CmdResult<T>
where
    F: FnOnce(&mut Vault) -> CmdResult<T>,
{
    let mut guard = state
        .vault
        .lock()
        .map_err(|e| CommandError::internal(e.to_string()))?;
    let vault = guard
        .as_mut()
        .ok_or_else(|| CommandError::locked("coffre non ouvert"))?;
    f(vault)
}

fn parse_uuid(s: &str) -> CmdResult<Uuid> {
    Uuid::parse_str(s).map_err(CommandError::from)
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
/// Association coffre → fichier clé (JSON), une entrée par coffre déjà ouvert
/// avec un fichier clé : rouvrir un coffre retrouve le bon fichier même si
/// d'autres coffres ont été ouverts entre-temps (comme KeePassXC, qui stocke
/// l'association par base).
const KEYFILES_FILE: &str = "keyfiles.json";
/// Ancien emplacement global (un seul fichier clé) : migré puis supprimé.
const LEGACY_LAST_KEYFILE_FILE: &str = "last-keyfile.txt";

/// Association chemin de coffre → chemin de fichier clé.
type KeyfileMap = std::collections::BTreeMap<String, String>;

fn config_file(app: &AppHandle, name: &str) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|dir| dir.join(name))
}

fn last_vault_file(app: &AppHandle) -> Option<PathBuf> {
    config_file(app, LAST_VAULT_FILE)
}

fn keyfiles_file(app: &AppHandle) -> Option<PathBuf> {
    config_file(app, KEYFILES_FILE)
}

/// Lit l'association coffre → fichier clé (vide si absente ou corrompue).
fn read_keyfile_map(file: &Path) -> KeyfileMap {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

/// Écrit l'association coffre → fichier clé (best effort).
fn write_keyfile_map(file: &Path, map: &KeyfileMap) {
    if let Ok(json) = serde_json::to_string_pretty(map) {
        write_config_file(file, &json);
    }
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

fn write_config_file(file: &Path, value: &str) {
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Écriture atomique et permissions propriétaire (0600 sur Unix).
    let _ = write_private_file(file, value.as_bytes());
}

fn status_of(vault: &Vault) -> VaultStatus {
    VaultStatus {
        path: vault.path().display().to_string(),
        dirty: vault.is_dirty(),
        keyfile: vault.keyfile_path(),
        backup_available: vault.has_backup(),
    }
}

fn read_settings(file: &Path) -> Settings {
    std::fs::read_to_string(file)
        .ok()
        .and_then(|raw| serde_json::from_str::<Settings>(&raw).ok())
        .map(Settings::clamped)
        .unwrap_or_default()
}

fn write_settings(file: &Path, settings: &Settings) -> CmdResult<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(CommandError::from)?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(CommandError::from)?;
    write_private_file(file, json.as_bytes()).map_err(CommandError::from)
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

/// Fichier clé associé à un coffre déjà ouvert avec un fichier clé.
///
/// L'association est mémorisée **par coffre** : ouvrir un autre coffre ne fait
/// pas ressurgir le fichier clé précédent. L'entrée est purgée si le fichier
/// clé a disparu du disque. L'ancien fichier global `last-keyfile.txt` est
/// migré vers cette association lors du premier appel, puis supprimé.
#[tauri::command]
fn keyfile_for_vault(app: AppHandle, vault: String) -> CmdResult<Option<String>> {
    let Some(file) = keyfiles_file(&app) else {
        return Ok(None);
    };
    let mut map = read_keyfile_map(&file);
    if let Some(path) = map.get(&vault) {
        if Path::new(path).is_file() {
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
    let legacy = read_last_keyfile(&legacy_file);
    let is_last_vault = last_vault_file(&app)
        .and_then(|f| read_last_vault(&f))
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

// -- Fichiers clés -----------------------------------------------------------

/// Vérifie qu'un fichier clé est lisible et non vide (feedback UI immédiat).
#[tauri::command]
fn keyfile_check(path: String) -> CmdResult<()> {
    KeyFile::load(&path).map(|_| ()).map_err(CommandError::from)
}

/// Génère un fichier clé (32 octets aléatoires, format KeePass) sur disque.
#[tauri::command]
fn keyfile_generate(path: String) -> CmdResult<()> {
    generate_keyfile(&path).map_err(CommandError::from)
}

/// Construit les credentials d'un coffre à partir de ce que l'UI fournit :
/// mot de passe facultatif + fichier clé facultatif.
fn build_credentials(password: &str, keyfile_path: Option<&str>) -> CmdResult<Credentials> {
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
fn remember_keyfile(app: &AppHandle, status: &VaultStatus) {
    if let Some(file) = keyfiles_file(app) {
        let mut map = read_keyfile_map(&file);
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

/// Ouvre (ou crée) le coffre, mémorise les chemins du coffre et du fichier clé.
fn finish_open(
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
        .map_err(|e| CommandError::from(e).with_path(Path::new(&path)))?;
    finish_open(&app, state, vault)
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
        .map_err(|e| CommandError::from(e).with_path(Path::new(&path)))?;
    finish_open(&app, state, vault)
}

/// Verrouille : drop le coffre (mot de passe maître zéroïsé).
#[tauri::command]
fn vault_lock(state: State<'_, AppState>) -> CmdResult<()> {
    *state
        .vault
        .lock()
        .map_err(|e| CommandError::internal(e.to_string()))? = None;
    Ok(())
}

/// Sauvegarde le coffre ouvert (atomique).
#[tauri::command]
fn vault_save(state: State<'_, AppState>) -> CmdResult<VaultStatus> {
    with_vault(state, |vault| {
        vault.save().map_err(CommandError::from)?;
        Ok(status_of(vault))
    })
}

/// Statut du coffre courant (`None` si verrouillé).
#[tauri::command]
fn vault_status(state: State<'_, AppState>) -> CmdResult<Option<VaultStatus>> {
    let guard = state
        .vault
        .lock()
        .map_err(|e| CommandError::internal(e.to_string()))?;
    Ok(guard.as_ref().map(status_of))
}

/// Change le mot de passe maître et/ou le fichier clé (re-chiffrement atomique).
///
/// `delete_snapshots` : supprime aussi les instantanés `.bak` horodatés
/// (sinon ils sont conservés, ouvrables avec l'ancien facteur).
#[tauri::command]
fn vault_rekey(
    app: AppHandle,
    state: State<'_, AppState>,
    password: String,
    keyfile: Option<String>,
    delete_snapshots: bool,
) -> CmdResult<VaultStatus> {
    let credentials = build_credentials(&password, keyfile.as_deref())?;
    let mut guard = state
        .vault
        .lock()
        .map_err(|e| CommandError::internal(e.to_string()))?;
    let vault = guard
        .as_mut()
        .ok_or_else(|| CommandError::locked("coffre non ouvert"))?;
    vault
        .rekey_with_options(credentials, delete_snapshots)
        .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
    let status = status_of(vault);
    drop(guard);
    remember_keyfile(&app, &status);
    Ok(status)
}

/// Restaure le coffre depuis sa sauvegarde `.bak` roulante.
#[tauri::command]
fn vault_restore_backup(state: State<'_, AppState>) -> CmdResult<VaultStatus> {
    with_vault(state, |vault| {
        vault
            .restore_backup()
            .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
        Ok(status_of(vault))
    })
}

/// Crée un instantané `.bak` horodaté du coffre (enregistre d'abord les
/// modifications en attente pour que l'instantané corresponde à l'état affiché).
#[tauri::command]
fn vault_backup_create(state: State<'_, AppState>) -> CmdResult<BackupInfo> {
    with_vault(state, |vault| {
        if vault.is_dirty() {
            vault
                .save()
                .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
        }
        vault
            .create_backup()
            .map_err(|e| CommandError::from(e).with_path(vault.path()))
    })
}

/// Liste les instantanés `.bak` horodatés du coffre courant.
#[tauri::command]
fn vault_backup_list(state: State<'_, AppState>) -> CmdResult<Vec<BackupInfo>> {
    with_vault(state, |vault| Ok(vault.list_backups()))
}

/// Restaure un instantané `.bak` horodaté (instantané de sécurité créé avant).
#[tauri::command]
fn vault_backup_restore(state: State<'_, AppState>, name: String) -> CmdResult<VaultStatus> {
    with_vault(state, |vault| {
        vault
            .restore_backup_file(&name)
            .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
        Ok(status_of(vault))
    })
}

/// Supprime un instantané `.bak` horodaté et retourne la liste restante.
#[tauri::command]
fn vault_backup_delete(state: State<'_, AppState>, name: String) -> CmdResult<Vec<BackupInfo>> {
    with_vault(state, |vault| {
        vault
            .delete_backup_file(&name)
            .map_err(|e| CommandError::from(e).with_path(vault.path()))?;
        Ok(vault.list_backups())
    })
}

/// Rapport d'audit local du coffre ouvert.
#[tauri::command]
fn vault_audit(state: State<'_, AppState>) -> CmdResult<AuditReport> {
    with_vault(state, |vault| Ok(audit(vault)))
}

/// Exporte le coffre (JSON ou CSV, secrets en clair) vers `path`.
#[tauri::command]
fn vault_export(state: State<'_, AppState>, path: String, format: String) -> CmdResult<usize> {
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
fn vault_import(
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

/// Lit les réglages persistés (valeurs par défaut si absents/corrompus).
#[tauri::command]
fn settings_get(app: AppHandle) -> CmdResult<Settings> {
    Ok(config_file(&app, SETTINGS_FILE)
        .map(|file| read_settings(&file))
        .unwrap_or_default())
}

/// Valide et enregistre les réglages.
#[tauri::command]
fn settings_update(app: AppHandle, settings: Settings) -> CmdResult<Settings> {
    settings.validate()?;
    let file = config_file(&app, SETTINGS_FILE)
        .ok_or_else(|| CommandError::internal("dossier de configuration indisponible"))?;
    write_settings(&file, &settings)?;
    Ok(settings)
}

// -- Groupes (dossiers) --------------------------------------------------------

#[tauri::command]
fn groups_list(state: State<'_, AppState>) -> CmdResult<Vec<GroupInfo>> {
    with_vault(state, |vault| Ok(vault.groups()))
}

#[tauri::command]
fn group_create(state: State<'_, AppState>, path: String) -> CmdResult<()> {
    with_vault(state, |vault| {
        vault.create_group(&path).map_err(CommandError::from)
    })
}

#[tauri::command]
fn group_rename(state: State<'_, AppState>, path: String, name: String) -> CmdResult<()> {
    with_vault(state, |vault| {
        vault.rename_group(&path, &name).map_err(CommandError::from)
    })
}

#[tauri::command]
fn group_delete(state: State<'_, AppState>, path: String) -> CmdResult<()> {
    with_vault(state, |vault| {
        vault.delete_group(&path).map_err(CommandError::from)
    })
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
    with_vault(state, |vault| vault.entry(uuid).map_err(CommandError::from))
}

#[tauri::command]
fn entry_add(state: State<'_, AppState>, group: String, draft: EntryDraft) -> CmdResult<String> {
    with_vault(state, |vault| {
        let uuid = vault.add_entry(&group, draft).map_err(CommandError::from)?;
        Ok(uuid.to_string())
    })
}

#[tauri::command]
fn entry_update(state: State<'_, AppState>, uuid: String, draft: EntryDraft) -> CmdResult<()> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        vault.update_entry(uuid, draft).map_err(CommandError::from)
    })
}

#[tauri::command]
fn entry_move(state: State<'_, AppState>, uuid: String, group: String) -> CmdResult<()> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        vault.move_entry(uuid, &group).map_err(CommandError::from)
    })
}

#[tauri::command]
fn entry_delete(state: State<'_, AppState>, uuid: String) -> CmdResult<()> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| {
        vault.delete_entry(uuid).map_err(CommandError::from)
    })
}

/// Code TOTP courant d'une entrée.
#[tauri::command]
fn entry_totp(state: State<'_, AppState>, uuid: String) -> CmdResult<TotpStatus> {
    let uuid = parse_uuid(&uuid)?;
    with_vault(state, |vault| vault.totp(uuid).map_err(CommandError::from))
}

/// Restaure une version historique d'une entrée.
#[tauri::command]
fn entry_restore_history(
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

/// Ajoute une pièce jointe lue depuis `source_path`.
#[tauri::command]
fn entry_attachment_add(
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
fn entry_attachment_export(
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
fn entry_attachment_remove(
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

// -- Générateur ----------------------------------------------------------------

/// Génère un mot de passe. Le retour est une `String` simple : l'UI l'envoie
/// au presse-papiers (auto-effacement géré côté frontend).
#[tauri::command]
fn generate(options: PasswordOptions) -> CmdResult<String> {
    let pw = generate_password(&options).map_err(CommandError::from)?;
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
            keyfile_for_vault,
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
            entry_totp,
            entry_restore_history,
            entry_attachment_add,
            entry_attachment_export,
            entry_attachment_remove,
            generate,
            vault_rekey,
            vault_restore_backup,
            vault_backup_create,
            vault_backup_list,
            vault_backup_restore,
            vault_backup_delete,
            vault_audit,
            vault_export,
            vault_import,
            settings_get,
            settings_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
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
    fn keyfile_map_round_trip_per_vault() {
        let dir = temp_dir("keyfiles");
        let file = dir.join(KEYFILES_FILE);

        assert!(read_keyfile_map(&file).is_empty());

        // Deux coffres, deux fichiers clés différents : l'association est
        // mémorisée par coffre, pas globalement.
        let mut map = read_keyfile_map(&file);
        map.insert("a.kdbx".into(), "a.key".into());
        map.insert("b.kdbx".into(), "b.key".into());
        write_keyfile_map(&file, &map);

        let map = read_keyfile_map(&file);
        assert_eq!(map.get("a.kdbx").map(String::as_str), Some("a.key"));
        assert_eq!(map.get("b.kdbx").map(String::as_str), Some("b.key"));

        // Oublier un coffre ne touche pas à l'association de l'autre.
        let mut map = read_keyfile_map(&file);
        map.remove("a.kdbx");
        write_keyfile_map(&file, &map);
        let map = read_keyfile_map(&file);
        assert!(!map.contains_key("a.kdbx"));
        assert_eq!(map.get("b.kdbx").map(String::as_str), Some("b.key"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupted_keyfile_map_reads_as_empty() {
        let dir = temp_dir("keyfiles-corrupt");
        let file = dir.join(KEYFILES_FILE);
        std::fs::write(&file, b"{not json").unwrap();
        assert!(read_keyfile_map(&file).is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn csp_is_strict_and_forbids_inline_scripts() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("JSON valide");
        let csp = conf["app"]["security"]["csp"]
            .as_str()
            .expect("CSP absente de tauri.conf.json");

        for directive in [
            "default-src 'self'",
            "style-src 'self'",
            "font-src 'self'",
            "img-src 'self'",
            "base-uri 'none'",
            "form-action 'none'",
            "object-src 'none'",
            "frame-ancestors 'none'",
        ] {
            assert!(
                csp.contains(directive),
                "directive CSP manquante : {directive}"
            );
        }
        assert!(
            !csp.contains("unsafe-inline"),
            "CSP trop permissive : {csp}"
        );
        assert!(!csp.contains("unsafe-eval"), "CSP trop permissive : {csp}");
        assert!(!csp.contains("https://"), "CSP ouverte au réseau : {csp}");
        assert!(!csp.contains('*'), "CSP avec wildcard : {csp}");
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
    fn settings_round_trip_and_corrupted_fallback() {
        let dir = temp_dir("settings");
        let file = dir.join(SETTINGS_FILE);

        // Fichier absent → valeurs par défaut.
        assert_eq!(read_settings(&file).clipboard_clear_seconds, 20);

        let custom = Settings {
            clipboard_clear_seconds: 45,
            auto_lock_minutes: 15,
            clear_clipboard_on_lock: false,
        };
        write_settings(&file, &custom).unwrap();
        let loaded = read_settings(&file);
        assert_eq!(loaded.clipboard_clear_seconds, 45);
        assert_eq!(loaded.auto_lock_minutes, 15);
        assert!(!loaded.clear_clipboard_on_lock);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        // JSON corrompu → repli sur les valeurs par défaut.
        std::fs::write(&file, "{pas du json").unwrap();
        assert_eq!(read_settings(&file).auto_lock_minutes, 5);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_uuid_has_a_dedicated_code() {
        let error = parse_uuid("pas-un-uuid").unwrap_err();
        assert_eq!(error.code, CommandErrorCode::InvalidUuid);
        assert!(error.message.starts_with("uuid invalide : "));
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
