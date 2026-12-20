//! Backend Tauri de Crypte : commandes pilotant `crypte-core`.

mod commands;
mod config;
pub mod error;
mod session;
mod state;

use commands::*;
pub use config::Settings;
pub use state::{AppState, VaultStatus};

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
            password_strength,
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
}
