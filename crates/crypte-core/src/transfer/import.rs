use std::collections::HashSet;
use std::path::Path;

use crate::error::{Error, Result};
use crate::vault::{EntryDraft, Vault};

use super::codec::{decode_tags, json_error};
use super::model::{ExportEntry, ImportReport};

fn empty_to_none(value: Option<String>) -> Option<String> {
    value.and_then(|v| {
        let trimmed = v.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    })
}

fn normalize_group(group: &str) -> String {
    group
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

fn duplicate_key(group: &str, title: &str, username: Option<&str>, url: Option<&str>) -> String {
    format!(
        "{}\u{1f}{}\u{1f}{}\u{1f}{}",
        group.to_lowercase(),
        title.trim().to_lowercase(),
        username.unwrap_or("").trim().to_lowercase(),
        url.unwrap_or("").trim().to_lowercase()
    )
}

fn import_entries(vault: &mut Vault, entries: Vec<ExportEntry>) -> ImportReport {
    let mut report = ImportReport::default();
    let mut seen: HashSet<String> = vault
        .entries()
        .iter()
        .map(|info| {
            duplicate_key(
                &info.group,
                &info.title,
                info.username.as_deref(),
                info.url.as_deref(),
            )
        })
        .collect();

    for (index, entry) in entries.into_iter().enumerate() {
        let title = entry.title.trim().to_string();
        if title.is_empty() {
            report
                .errors
                .push(format!("entrée {} : titre vide, ignorée", index + 1));
            continue;
        }
        let group = normalize_group(&entry.group);
        let username = empty_to_none(entry.username);
        let url = empty_to_none(entry.url);
        let key = duplicate_key(&group, &title, username.as_deref(), url.as_deref());
        if !seen.insert(key) {
            report.skipped += 1;
            continue;
        }
        let draft = EntryDraft {
            title: title.clone(),
            username,
            password: entry.password,
            url,
            notes: entry.notes,
            tags: Some(entry.tags),
            custom_fields: Some(entry.custom_fields),
            otp: empty_to_none(entry.otp),
            favorite: Some(entry.favorite),
        };
        match vault.add_entry(&group, draft) {
            Ok(_) => report.imported += 1,
            Err(e) => report.errors.push(format!("« {title} » : {e}")),
        }
    }
    report
}

/// Importe des entrées depuis un tableau JSON exporté par Crypte.
pub fn import_json(vault: &mut Vault, content: &str) -> Result<ImportReport> {
    let entries: Vec<ExportEntry> = serde_json::from_str(content).map_err(json_error)?;
    Ok(import_entries(vault, entries))
}

fn header_index(headers: &csv::StringRecord, aliases: &[&str]) -> Option<usize> {
    headers.iter().position(|header| {
        let normalized = header
            .trim_start_matches('\u{feff}')
            .trim()
            .to_ascii_lowercase();
        aliases.iter().any(|alias| normalized == *alias)
    })
}

/// Importe des entrées depuis un CSV (format Crypte ou export KeePassXC).
pub fn import_csv(vault: &mut Vault, content: &str) -> Result<ImportReport> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::None)
        .from_reader(content.as_bytes());
    let headers = reader.headers().map_err(json_error)?.clone();

    let col = |aliases: &[&str]| header_index(&headers, aliases);
    let group_i = col(&["group", "groupe", "dossier", "folder"]);
    let title_i = col(&["title", "titre", "nom", "name"]);
    let username_i = col(&["username", "user", "utilisateur", "login"]);
    let password_i = col(&["password", "mot de passe", "mot_de_passe", "motdepasse"]);
    let url_i = col(&["url", "site", "site web", "website"]);
    let notes_i = col(&["notes", "note", "commentaire", "comment"]);
    let tags_i = col(&["tags", "tag"]);
    let otp_i = col(&["otp", "totp"]);

    let Some(title_i) = title_i else {
        return Err(Error::InvalidEntry(
            "CSV sans colonne « Title » reconnue".into(),
        ));
    };

    // Les espaces sont des données, notamment dans les mots de passe et les
    // notes. Seuls les noms de colonnes sont normalisés dans header_index.
    let get = |record: &csv::StringRecord, index: Option<usize>| -> Option<String> {
        index
            .and_then(|i| record.get(i))
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    };

    let mut entries = Vec::new();
    let mut parse_errors = Vec::new();
    for (line, record) in reader.records().enumerate() {
        let record = match record {
            Ok(r) => r,
            Err(e) => {
                parse_errors.push(format!("ligne {} : {e}", line + 2));
                continue;
            }
        };
        let title = get(&record, Some(title_i)).unwrap_or_default();
        let tags = get(&record, tags_i)
            .map(|raw| decode_tags(&raw))
            .unwrap_or_default();
        entries.push(ExportEntry {
            group: get(&record, group_i).unwrap_or_default(),
            title,
            username: get(&record, username_i),
            password: get(&record, password_i),
            url: get(&record, url_i),
            notes: get(&record, notes_i),
            tags,
            custom_fields: Vec::new(),
            otp: get(&record, otp_i),
            favorite: false,
        });
    }

    let mut report = import_entries(vault, entries);
    report.errors.extend(parse_errors);
    Ok(report)
}

/// Lit un fichier JSON et importe ses entrées dans le coffre.
pub fn read_import_json(vault: &mut Vault, path: impl AsRef<Path>) -> Result<ImportReport> {
    let content = std::fs::read_to_string(path)?;
    import_json(vault, &content)
}

/// Lit un fichier CSV et importe ses entrées dans le coffre.
pub fn read_import_csv(vault: &mut Vault, path: impl AsRef<Path>) -> Result<ImportReport> {
    let content = std::fs::read_to_string(path)?;
    import_csv(vault, &content)
}
