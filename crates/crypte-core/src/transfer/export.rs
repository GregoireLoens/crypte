use std::io::Write;
use std::path::Path;

use crate::error::atomic::{self, WriteMode};
use crate::error::Result;
use crate::vault::Vault;

use super::codec::{json_error, serialize_csv};
use super::model::ExportEntry;

fn collect_export(vault: &Vault) -> Result<Vec<ExportEntry>> {
    let mut out = Vec::new();
    for info in vault.entries() {
        let details = vault.entry(info.uuid)?;
        out.push(ExportEntry {
            group: info.group,
            title: info.title,
            username: info.username,
            password: details.password,
            url: info.url,
            notes: details.notes,
            tags: info.tags,
            custom_fields: details.custom_fields,
            otp: details.otp,
            favorite: info.favorite,
        });
    }
    out.sort_by(|a, b| {
        (a.group.to_lowercase(), a.title.to_lowercase())
            .cmp(&(b.group.to_lowercase(), b.title.to_lowercase()))
    });
    Ok(out)
}

/// Sérialise le coffre en JSON (tableau d'entrées, secrets inclus).
pub fn export_json(vault: &Vault) -> Result<String> {
    let entries = collect_export(vault)?;
    serde_json::to_string_pretty(&entries).map_err(json_error)
}

/// Sérialise le coffre en CSV (colonnes standards KeePassXC + tags/OTP).
pub fn export_csv(vault: &Vault) -> Result<String> {
    let entries = collect_export(vault)?;
    let bytes = serialize_csv(&entries)?;
    String::from_utf8(bytes).map_err(json_error)
}

/// Écrit des octets de façon atomique avec permissions propriétaire (`0600`).
///
/// Cette enveloppe publique conserve son historique et sa signature ; la
/// primitive partagée garantit le temporaire unique et son nettoyage RAII.
pub fn write_private_file(path: impl AsRef<Path>, data: &[u8]) -> Result<()> {
    atomic::write(path.as_ref(), WriteMode::Replace, |file| -> Result<()> {
        file.write_all(data)?;
        Ok(())
    })?;
    Ok(())
}

/// Exporte le coffre en JSON dans `path` (écriture atomique `0600`).
pub fn write_export_json(vault: &Vault, path: impl AsRef<Path>) -> Result<usize> {
    let entries = collect_export(vault)?;
    let data = serde_json::to_string_pretty(&entries).map_err(json_error)?;
    write_private_file(path, data.as_bytes())?;
    Ok(entries.len())
}

/// Exporte le coffre en CSV dans `path` (écriture atomique `0600`).
pub fn write_export_csv(vault: &Vault, path: impl AsRef<Path>) -> Result<usize> {
    let entries = collect_export(vault)?;
    let count = entries.len();
    let bytes = serialize_csv(&entries)?;
    write_private_file(path, &bytes)?;
    Ok(count)
}
