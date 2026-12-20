use keepass::db::{fields, Entry, EntryRef, TOTP};

use crate::error::{Error, Result};

use super::model::{CustomField, EntryDraft, EntryInfo, HistoryItem};

/// Champ interne (non exposé comme champ personnalisé) pour le favori.
pub(super) const FAVORITE_FIELD: &str = "crypte.favorite";

pub(super) fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_string()
    } else {
        format!("{prefix}/{name}")
    }
}

fn is_builtin_field(name: &str) -> bool {
    name.eq_ignore_ascii_case(fields::TITLE)
        || name.eq_ignore_ascii_case(fields::USERNAME)
        || name.eq_ignore_ascii_case(fields::PASSWORD)
        || name.eq_ignore_ascii_case(fields::URL)
        || name.eq_ignore_ascii_case(fields::NOTES)
        || name.eq_ignore_ascii_case(fields::OTP)
}

fn is_reserved_custom_name(name: &str) -> bool {
    is_builtin_field(name) || name.eq_ignore_ascii_case(FAVORITE_FIELD)
}

fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let trimmed = tag.trim();
        if trimmed.is_empty() {
            continue;
        }
        if out.iter().any(|t| t.eq_ignore_ascii_case(trimmed)) {
            continue;
        }
        out.push(trimmed.to_string());
    }
    out
}

pub(super) fn validate_draft(draft: &EntryDraft) -> Result<()> {
    if let Some(fields_to_check) = &draft.custom_fields {
        let mut seen = std::collections::HashSet::new();
        for field in fields_to_check {
            let name = field.name.trim();
            if name.is_empty() {
                return Err(Error::InvalidEntry("nom de champ personnalisé vide".into()));
            }
            if is_reserved_custom_name(name) {
                return Err(Error::InvalidEntry(format!(
                    "nom de champ réservé : {name}"
                )));
            }
            if !seen.insert(name.to_ascii_lowercase()) {
                return Err(Error::InvalidEntry(format!(
                    "champ personnalisé en double : {name}"
                )));
            }
            if name.len() > 255 {
                return Err(Error::InvalidEntry(
                    "nom de champ personnalisé trop long".into(),
                ));
            }
        }
    }
    if let Some(otp) = draft
        .otp
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let parsed: TOTP = otp
            .parse()
            .map_err(|e| Error::InvalidEntry(format!("URI TOTP invalide : {e}")))?;
        if parsed.period == 0 || parsed.period > 3600 || parsed.digits == 0 || parsed.digits > 10 {
            return Err(Error::InvalidEntry(
                "paramètres TOTP hors limites (période 1-3600 s, 1-10 chiffres)".into(),
            ));
        }
    }
    Ok(())
}

pub(super) fn apply_draft(entry: &mut Entry, draft: &EntryDraft) {
    if !draft.title.is_empty() {
        entry.set_unprotected(fields::TITLE, draft.title.clone());
    }
    if let Some(u) = &draft.username {
        entry.set_unprotected(fields::USERNAME, u.clone());
    }
    if let Some(p) = &draft.password {
        entry.set_protected(fields::PASSWORD, p.clone());
    }
    if let Some(u) = &draft.url {
        entry.set_unprotected(fields::URL, u.clone());
    }
    if let Some(n) = &draft.notes {
        entry.set_unprotected(fields::NOTES, n.clone());
    }
    if let Some(tags) = &draft.tags {
        entry.tags = normalize_tags(tags);
    }
    if let Some(otp) = &draft.otp {
        let trimmed = otp.trim();
        if trimmed.is_empty() {
            entry.fields.remove(fields::OTP);
        } else {
            entry.set_protected(fields::OTP, trimmed);
        }
    }
    if let Some(custom) = &draft.custom_fields {
        let to_remove: Vec<String> = entry
            .fields
            .keys()
            .filter(|k| !is_builtin_field(k) && !k.eq_ignore_ascii_case(FAVORITE_FIELD))
            .cloned()
            .collect();
        for key in to_remove {
            entry.fields.remove(&key);
        }
        for field in custom {
            let name = field.name.trim();
            if field.protected {
                entry.set_protected(name, field.value.clone());
            } else {
                entry.set_unprotected(name, field.value.clone());
            }
        }
    }
    if let Some(fav) = draft.favorite {
        if fav {
            entry.set_unprotected(FAVORITE_FIELD, "true");
        } else {
            entry.fields.remove(FAVORITE_FIELD);
        }
    }
}

pub(super) fn custom_fields_of(entry: &Entry) -> Vec<CustomField> {
    let mut out: Vec<CustomField> = entry
        .fields
        .iter()
        .filter(|(name, _)| !is_builtin_field(name) && !name.eq_ignore_ascii_case(FAVORITE_FIELD))
        .map(|(name, value)| CustomField {
            name: name.clone(),
            value: value.get().clone(),
            protected: value.is_protected(),
        })
        .collect();
    out.sort_by_key(|field| field.name.to_lowercase());
    out
}

pub(super) fn favorite_of(entry: &Entry) -> bool {
    entry.get(FAVORITE_FIELD) == Some("true")
}

pub(super) fn entry_info(entry: &EntryRef<'_>, group_path: &str) -> EntryInfo {
    EntryInfo {
        uuid: entry.id().uuid(),
        title: entry.get_title().unwrap_or("").to_string(),
        username: entry.get_username().map(str::to_string),
        url: entry.get_url().map(str::to_string),
        group: group_path.to_string(),
        tags: entry.tags.clone(),
        favorite: favorite_of(entry),
        has_totp: entry
            .get_raw_otp_value()
            .is_some_and(|v| !v.trim().is_empty()),
        last_modified: entry
            .times
            .last_modification
            .map(|time| time.and_utc().timestamp()),
    }
}

pub(super) fn history_of(entry: &EntryRef<'_>) -> Vec<HistoryItem> {
    let mut out = Vec::new();
    if let Some(history) = entry.history.as_ref() {
        for (index, version) in history.get_entries().iter().enumerate() {
            out.push(HistoryItem {
                index,
                title: version.get_title().unwrap_or("").to_string(),
                username: version.get_username().map(str::to_string),
                url: version.get_url().map(str::to_string),
                notes: version.get(fields::NOTES).map(str::to_string),
                tags: version.tags.clone(),
                favorite: favorite_of(version),
            });
        }
    }
    out
}
