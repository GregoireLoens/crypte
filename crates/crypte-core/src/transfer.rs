//! Import / export CSV et JSON du coffre.
//!
//! Les exports contiennent des secrets **en clair** (mot de passe, notes,
//! OTP, champs personnalisés) : ils sont réservés à une action explicite de
//! l'utilisateur et écrits atomiquement avec des permissions propriétaire
//! (`0600` sur Unix). Aucun export n'est déclenché automatiquement.

use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::vault::{CustomField, EntryDraft, Vault};

/// Compte-rendu d'un import.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportReport {
    pub imported: usize,
    pub skipped: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ExportEntry {
    #[serde(default)]
    group: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    password: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    custom_fields: Vec<CustomField>,
    #[serde(default)]
    otp: Option<String>,
    #[serde(default)]
    favorite: bool,
}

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

fn json_error(e: impl std::fmt::Display) -> Error {
    Error::InvalidEntry(format!("export/import JSON : {e}"))
}

/// Sérialise le coffre en JSON (tableau d'entrées, secrets inclus).
pub fn export_json(vault: &Vault) -> Result<String> {
    let entries = collect_export(vault)?;
    serde_json::to_string_pretty(&entries).map_err(json_error)
}

/// Encode les tags sans changer le format des cas simples (`dev;pro`).
/// Une cellule JSON est utilisée uniquement lorsque le format historique serait
/// ambigu (séparateur, guillemet ou crochet dans un tag).
fn encode_tags(tags: &[String]) -> Result<String> {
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
fn decode_tags(raw: &str) -> Vec<String> {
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

fn serialize_csv(entries: &[ExportEntry]) -> Result<Vec<u8>> {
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

/// Sérialise le coffre en CSV (colonnes standards KeePassXC + tags/OTP).
pub fn export_csv(vault: &Vault) -> Result<String> {
    let entries = collect_export(vault)?;
    let bytes = serialize_csv(&entries)?;
    String::from_utf8(bytes).map_err(json_error)
}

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

/// Écrit des octets de façon atomique avec permissions propriétaire (`0600`).
pub fn write_private_file(path: impl AsRef<Path>, data: &[u8]) -> Result<()> {
    let path = path.as_ref();
    let mut tmp_name = path.as_os_str().to_os_string();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    let write_result = (|| -> Result<()> {
        let mut file = open_private(&tmp)?;
        file.write_all(data)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

fn open_private(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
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
