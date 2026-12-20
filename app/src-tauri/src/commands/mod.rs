use uuid::Uuid;

use crate::error::CommandError;

mod attachments;
mod backups;
mod entries;
mod generator;
mod groups;
mod keyfiles;
mod settings;
mod transfer;
mod vault;

pub(crate) use attachments::{
    entry_attachment_add, entry_attachment_export, entry_attachment_remove,
};
pub(crate) use backups::{
    vault_backup_create, vault_backup_delete, vault_backup_list, vault_backup_restore,
    vault_restore_backup,
};
pub(crate) use entries::{
    entries_list, entries_search, entry_add, entry_delete, entry_get, entry_move,
    entry_restore_history, entry_totp, entry_update,
};
pub(crate) use generator::{generate, password_strength};
pub(crate) use groups::{group_create, group_delete, group_rename, groups_list};
pub(crate) use keyfiles::{keyfile_check, keyfile_for_vault, keyfile_generate};
pub(crate) use settings::{settings_get, settings_update};
pub(crate) use transfer::{vault_export, vault_import};
pub(crate) use vault::{
    last_vault_path, vault_audit, vault_create, vault_lock, vault_open, vault_rekey, vault_save,
    vault_status,
};

type CmdResult<T> = std::result::Result<T, CommandError>;

fn parse_uuid(s: &str) -> CmdResult<Uuid> {
    Uuid::parse_str(s).map_err(CommandError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::CommandErrorCode;

    #[test]
    fn invalid_uuid_has_a_dedicated_code() {
        let error = parse_uuid("pas-un-uuid").unwrap_err();
        assert_eq!(error.code, CommandErrorCode::InvalidUuid);
        assert!(error.message.starts_with("uuid invalide : "));
    }
}
