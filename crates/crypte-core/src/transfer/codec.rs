use crate::error::{Error, Result};

use super::model::ExportEntry;

pub(super) fn json_error(e: impl std::fmt::Display) -> Error {
    Error::InvalidEntry(format!("export/import JSON : {e}"))
}

/// Encode les tags sans changer le format des cas simples (`dev;pro`).
/// Une cellule JSON est utilisée uniquement lorsque le format historique serait
/// ambigu (séparateur, guillemet ou crochet dans un tag).
pub(super) fn encode_tags(tags: &[String]) -> Result<String> {
    let needs_json = tags.iter().any(|tag| {
        tag.chars()
            .any(|c| matches!(c, ';' | ',' | '[' | ']' | '"'))
    });
    if needs_json {
        serde_json::to_string(tags).map_err(json_error)
    } else {
        Ok(tags.join(";"))
    }
}

/// Lit aussi bien les cellules JSON produites par Crypte que les anciens
/// exports où les tags étaient séparés par `;` ou `,`.
pub(super) fn decode_tags(raw: &str) -> Vec<String> {
    if raw.starts_with('[') {
        if let Ok(tags) = serde_json::from_str::<Vec<String>>(raw) {
            return tags;
        }
    }
    raw.split([';', ','])
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(str::to_string)
        .collect()
}

pub(super) fn serialize_csv(entries: &[ExportEntry]) -> Result<Vec<u8>> {
    let mut writer = csv::WriterBuilder::new().from_writer(Vec::new());
    writer
        .write_record([
            "Group", "Title", "Username", "Password", "URL", "Notes", "Tags", "OTP",
        ])
        .map_err(json_error)?;
    for entry in entries {
        let tags = encode_tags(&entry.tags)?;
        writer
            .write_record([
                entry.group.as_str(),
                entry.title.as_str(),
                entry.username.as_deref().unwrap_or_default(),
                entry.password.as_deref().unwrap_or_default(),
                entry.url.as_deref().unwrap_or_default(),
                entry.notes.as_deref().unwrap_or_default(),
                tags.as_str(),
                entry.otp.as_deref().unwrap_or_default(),
            ])
            .map_err(json_error)?;
    }
    writer.into_inner().map_err(|e| json_error(e.error()))
}
