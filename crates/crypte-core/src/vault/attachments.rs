use keepass::db::{EntryRef, Value};
use uuid::Uuid;

use crate::error::{Error, Result};

use super::model::{AttachmentInfo, Vault};

/// Taille maximale d'une pièce jointe ajoutée (25 Mio).
const MAX_ATTACHMENT_BYTES: usize = 25 * 1024 * 1024;

impl Vault {
    /// Ajoute (ou remplace) une pièce jointe protégée à une entrée.
    pub fn add_attachment(&mut self, uuid: Uuid, name: &str, data: Vec<u8>) -> Result<()> {
        let name = validate_attachment_name(name)?;
        if data.is_empty() {
            return Err(Error::InvalidAttachment("pièce jointe vide".into()));
        }
        if data.len() > MAX_ATTACHMENT_BYTES {
            return Err(Error::InvalidAttachment(format!(
                "pièce jointe trop volumineuse ({} octets, max {MAX_ATTACHMENT_BYTES})",
                data.len()
            )));
        }
        let mut entry = self.entry_mut(uuid)?;
        if entry.as_ref().attachment_by_name(&name).is_some() {
            return Err(Error::InvalidAttachment(format!(
                "une pièce jointe « {name} » existe déjà"
            )));
        }
        let mut tracked = entry.track_changes();
        tracked.add_attachment(name, Value::protected(data));
        tracked.edit(|_| {});
        self.dirty = true;
        Ok(())
    }

    /// Contenu binaire d'une pièce jointe.
    pub fn attachment_data(&self, uuid: Uuid, name: &str) -> Result<Vec<u8>> {
        let entry_ref = self.entry_ref(uuid)?;
        let attachment = entry_ref.attachment_by_name(name).ok_or_else(|| {
            Error::InvalidAttachment(format!("pièce jointe introuvable : {name}"))
        })?;
        Ok(attachment.get().clone())
    }

    /// Retire une pièce jointe d'une entrée.
    pub fn remove_attachment(&mut self, uuid: Uuid, name: &str) -> Result<()> {
        let mut entry = self.entry_mut(uuid)?;
        if entry.as_ref().attachment_by_name(name).is_none() {
            return Err(Error::InvalidAttachment(format!(
                "pièce jointe introuvable : {name}"
            )));
        }
        let mut tracked = entry.track_changes();
        tracked.as_mut().remove_attachment_by_name(name);
        tracked.edit(|_| {});
        self.dirty = true;
        Ok(())
    }
}

fn validate_attachment_name(name: &str) -> Result<String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('\0')
    {
        return Err(Error::InvalidAttachment(
            "nom de pièce jointe invalide (vide, chemin ou caractère interdit)".into(),
        ));
    }
    if trimmed.len() > 255 {
        return Err(Error::InvalidAttachment(
            "nom de pièce jointe trop long".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub(super) fn attachments_of(entry: &EntryRef<'_>) -> Vec<AttachmentInfo> {
    let mut out: Vec<AttachmentInfo> = entry
        .attachments_named()
        .map(|(name, attachment)| AttachmentInfo {
            name: name.to_string(),
            size: attachment.get().len(),
            protected: attachment.is_protected(),
        })
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}
