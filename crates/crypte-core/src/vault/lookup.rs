use keepass::db::{fields, EntryId, EntryMut, EntryRef, TOTP};
use uuid::Uuid;

use crate::error::{Error, Result};

use super::attachments::attachments_of;
use super::convert::{custom_fields_of, entry_info, favorite_of, history_of};
use super::model::{EntryDetails, EntryDraft, TotpStatus, Vault};

impl Vault {
    /// Accès direct à l'entrée via l'index `EntryId` de la crate keepass.
    pub(super) fn entry_ref(&self, uuid: Uuid) -> Result<EntryRef<'_>> {
        self.db
            .entry(EntryId::from_uuid(uuid))
            .ok_or(Error::EntryNotFound(uuid))
    }

    /// Accès mutable direct, sans parcourir l'arbre des groupes.
    pub(super) fn entry_mut(&mut self, uuid: Uuid) -> Result<EntryMut<'_>> {
        self.db
            .entry_mut(EntryId::from_uuid(uuid))
            .ok_or(Error::EntryNotFound(uuid))
    }

    /// Horodatages d'une entrée (pour le rapport d'audit).
    pub(crate) fn last_modified(&self, uuid: Uuid) -> Option<keepass::db::Times> {
        self.db
            .entry(EntryId::from_uuid(uuid))
            .map(|entry| entry.times.clone())
    }

    /// Détails d'une entrée par UUID (mot de passe et notes inclus).
    pub fn entry(&self, uuid: Uuid) -> Result<EntryDetails> {
        let entry_ref = self.entry_ref(uuid)?;
        let gid = entry_ref.parent().id();
        let group = self
            .db
            .group(gid)
            .ok_or_else(|| Error::GroupNotFound(gid.to_string()))?;
        let info = entry_info(&entry_ref, &self.group_path(group.id()));
        let otp = entry_ref
            .get_raw_otp_value()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Ok(EntryDetails {
            info,
            password: entry_ref.get_password().map(str::to_string),
            notes: entry_ref.get(fields::NOTES).map(str::to_string),
            custom_fields: custom_fields_of(&entry_ref),
            otp,
            attachments: attachments_of(&entry_ref),
            history: history_of(&entry_ref),
        })
    }

    /// Restaure une version historique (champs, tags, champs custom, OTP et
    /// favori) ; la version courante est archivée dans l'historique au passage.
    pub fn restore_history(&mut self, uuid: Uuid, index: usize) -> Result<()> {
        let draft = {
            let entry_ref = self.entry_ref(uuid)?;
            let hist = entry_ref.historical(index).ok_or_else(|| {
                Error::InvalidEntry(format!("version d'historique {index} introuvable"))
            })?;
            EntryDraft {
                title: hist.get_title().unwrap_or("").to_string(),
                username: Some(hist.get_username().unwrap_or("").to_string()),
                password: Some(hist.get_password().unwrap_or("").to_string()),
                url: Some(hist.get_url().unwrap_or("").to_string()),
                notes: Some(hist.get(fields::NOTES).unwrap_or("").to_string()),
                tags: Some(hist.tags.clone()),
                custom_fields: Some(custom_fields_of(&hist)),
                otp: Some(hist.get_raw_otp_value().unwrap_or("").to_string()),
                favorite: Some(favorite_of(&hist)),
            }
        };
        self.update_entry(uuid, draft)
    }

    /// Code TOTP courant d'une entrée et temps restant.
    pub fn totp(&self, uuid: Uuid) -> Result<TotpStatus> {
        let entry_ref = self.entry_ref(uuid)?;
        let otp: TOTP = entry_ref
            .get_otp()
            .map_err(|e| Error::InvalidEntry(format!("TOTP invalide : {e}")))?;
        if otp.period == 0 || otp.period > 3600 || otp.digits == 0 || otp.digits > 10 {
            return Err(Error::InvalidEntry(
                "paramètres TOTP hors limites (période 1-3600 s, 1-10 chiffres)".into(),
            ));
        }
        let code = otp
            .value_now()
            .map_err(|e| Error::InvalidEntry(format!("horloge système indisponible : {e}")))?;
        Ok(TotpStatus {
            code: code.code,
            valid_for: code.valid_for.as_secs(),
            period: code.period.as_secs(),
            digits: otp.digits,
            issuer: otp.issuer.clone(),
            label: otp.label.clone(),
        })
    }
}
