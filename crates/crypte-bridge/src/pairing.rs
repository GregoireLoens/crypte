//! Appairage des extensions navigateur : jetons aléatoires, stockage des
//! empreintes SHA-256 et vérification en temps constant.
//!
//! Le jeton brut n'est jamais écrit sur disque côté application : seul son
//! SHA-256 est conservé dans `browser-pairings.json` (`0600`). L'extension le
//! garde dans `storage.local` (inaccessible aux content scripts).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::protocol::codes;

const MAX_EXTENSION_ID_LEN: usize = 200;
const MAX_LABEL_LEN: usize = 120;

/// Entrée persistée (empreinte uniquement).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct PairingRecord {
    extension_id: String,
    browser: String,
    label: String,
    token_sha256: String,
    paired_at: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PairingFile {
    #[serde(default = "default_version")]
    version: u32,
    #[serde(default)]
    pairings: BTreeMap<String, PairingRecord>,
}

fn default_version() -> u32 {
    1
}

/// Vue publique d'un appairage (jamais l'empreinte ni le jeton).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairingInfo {
    pub extension_id: String,
    pub browser: String,
    pub label: String,
    pub paired_at: i64,
}

/// Alias documentaire pour l'UI.
pub type PairingSummary = PairingInfo;

/// Magasin d'appairages persisté en JSON (`0600`).
#[derive(Debug, Clone, Default)]
pub struct PairingStore {
    records: BTreeMap<String, PairingRecord>,
    path: Option<PathBuf>,
}

fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn sanitize_label(value: &str, field: &str) -> Result<String, (String, String)> {
    let cleaned: String = value
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_LABEL_LEN)
        .collect();
    if cleaned.is_empty() {
        return Err((codes::BAD_REQUEST.to_string(), format!("{field} manquant")));
    }
    Ok(cleaned)
}

fn validate_extension_id(value: &str) -> Result<String, (String, String)> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.len() > MAX_EXTENSION_ID_LEN
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err((
            codes::BAD_REQUEST.to_string(),
            "identifiant d'extension invalide".into(),
        ));
    }
    Ok(trimmed.to_string())
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    hex(&digest)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

impl PairingStore {
    /// Ouvre le magasin au chemin donné (fichier absent ou corrompu → vide).
    pub fn load(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let data = std::fs::read_to_string(&path).ok();
        let file = data
            .as_deref()
            .and_then(|raw| serde_json::from_str::<PairingFile>(raw).ok())
            .unwrap_or_default();
        Self {
            records: file.pairings,
            path: Some(path),
        }
    }

    /// Magasin en mémoire (tests).
    pub fn in_memory() -> Self {
        Self::default()
    }

    fn save(&self) -> Result<(), (String, String)> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| (codes::INTERNAL.to_string(), format!("config : {e}")))?;
        }
        let file = PairingFile {
            version: 1,
            pairings: self.records.clone(),
        };
        let json = serde_json::to_vec_pretty(&file)
            .map_err(|e| (codes::INTERNAL.to_string(), format!("config : {e}")))?;
        write_private_atomic(path, &json).map_err(|e| {
            (
                codes::INTERNAL.to_string(),
                format!("écriture config : {e}"),
            )
        })
    }

    pub fn list(&self) -> Vec<PairingInfo> {
        self.records
            .values()
            .map(|r| PairingInfo {
                extension_id: r.extension_id.clone(),
                browser: r.browser.clone(),
                label: r.label.clone(),
                paired_at: r.paired_at,
            })
            .collect()
    }

    /// Crée (ou remplace) l'appairage d'une extension et retourne le jeton brut
    /// à remettre à l'extension ainsi que sa vue publique.
    pub fn add(
        &mut self,
        extension_id: &str,
        browser: &str,
        label: &str,
    ) -> Result<(String, PairingInfo), (String, String)> {
        let extension_id = validate_extension_id(extension_id)?;
        let browser = sanitize_label(browser, "navigateur")?;
        let label = sanitize_label(label, "libellé")?;
        let mut token_bytes = [0u8; 32];
        rand::rng().fill(&mut token_bytes);
        let token = hex(&token_bytes);
        token_bytes.fill(0);
        let record = PairingRecord {
            extension_id: extension_id.clone(),
            browser,
            label,
            token_sha256: hash_token(&token),
            paired_at: now_seconds(),
        };
        let info = PairingInfo {
            extension_id: record.extension_id.clone(),
            browser: record.browser.clone(),
            label: record.label.clone(),
            paired_at: record.paired_at,
        };
        self.records.insert(extension_id, record);
        if let Err(err) = self.save() {
            // Ne pas garder un appairage non persisté.
            self.records.remove(&info.extension_id);
            return Err(err);
        }
        Ok((token, info))
    }

    /// Révoque un appairage ; retourne vrai s'il existait.
    pub fn revoke(&mut self, extension_id: &str) -> Result<bool, (String, String)> {
        let removed = self.records.remove(extension_id.trim()).is_some();
        if removed {
            self.save()?;
        }
        Ok(removed)
    }

    /// Vérifie le couple (identifiant d'extension, jeton) en temps constant.
    pub fn verify(&self, extension_id: &str, token: &str) -> bool {
        let Some(record) = self.records.get(extension_id.trim()) else {
            return false;
        };
        if token.is_empty() || token.len() > 512 {
            return false;
        }
        let candidate = hash_token(token);
        constant_time_eq(candidate.as_bytes(), record.token_sha256.as_bytes())
    }

    pub fn is_paired(&self, extension_id: &str) -> bool {
        self.records.contains_key(extension_id.trim())
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

/// Écriture atomique `0600` (Unix) pour le fichier d'appairage.
fn write_private_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("json.tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&tmp)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    let result = (|| -> std::io::Result<()> {
        file.write_all(data)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_verify_revoke_and_persist() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("browser-pairings.json");
        let mut store = PairingStore::load(&file);
        assert!(store.is_empty());

        let (token, info) = store
            .add(
                "chrome-extension://abcdefghijklmnopabcdefghijklmnop/",
                "Chrome",
                "Crypte",
            )
            .unwrap();
        assert_eq!(token.len(), 64);
        assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(store.verify(
            "chrome-extension://abcdefghijklmnopabcdefghijklmnop/",
            &token
        ));
        assert!(!store.verify(
            "chrome-extension://abcdefghijklmnopabcdefghijklmnop/",
            "mauvais-jeton"
        ));
        assert!(!store.verify("autre-extension", &token));

        // Le fichier ne contient jamais le jeton brut.
        let raw = std::fs::read_to_string(&file).unwrap();
        assert!(!raw.contains(&token));
        assert!(raw.contains("token_sha256"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        // Rechargement depuis le disque.
        let mut reloaded = PairingStore::load(&file);
        assert_eq!(reloaded.len(), 1);
        assert!(reloaded.verify(
            "chrome-extension://abcdefghijklmnopabcdefghijklmnop/",
            &token
        ));
        assert_eq!(reloaded.list()[0], info);

        // Révocation persistée.
        assert!(reloaded
            .revoke("chrome-extension://abcdefghijklmnopabcdefghijklmnop/")
            .unwrap());
        assert!(!reloaded.verify(
            "chrome-extension://abcdefghijklmnopabcdefghijklmnop/",
            &token
        ));
        assert!(PairingStore::load(&file).is_empty());
    }

    #[test]
    fn rejects_invalid_extension_ids_and_labels() {
        let mut store = PairingStore::in_memory();
        for bad_id in ["", "   ", "a b", "ligne\nretour", &"x".repeat(201)] {
            assert!(store.add(bad_id, "Chrome", "Crypte").is_err());
        }
        assert!(store.add("ext-ok", "", "Crypte").is_err());
        assert!(store.add("ext-ok", "Chrome", "\n\t").is_err());
        assert!(store.is_empty());
    }

    #[test]
    fn corrupted_file_loads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("browser-pairings.json");
        std::fs::write(&file, "{corrompu").unwrap();
        assert!(PairingStore::load(&file).is_empty());
    }
}
