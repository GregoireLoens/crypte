use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use zeroize::Zeroizing;

use crate::error::atomic::{self, WriteMode};
use crate::error::{Error, Result};

use super::model::{BackupInfo, Vault};

impl Vault {
    /// Vrai si une sauvegarde `.bak` est disponible.
    pub fn has_backup(&self) -> bool {
        self.sibling(".bak").is_file()
    }

    /// Crée un instantané `.bak` horodaté de la version enregistrée du coffre.
    ///
    /// Nom voisin : `<coffre>.<AAAA-MM-JJ-HHMMSS>.bak` (suffixe `-2`, `-3`…
    /// en cas de collision dans la même seconde). Écriture atomique et
    /// permissions `0600` ; le fichier est une copie chiffrée telle quelle.
    pub fn create_backup(&mut self) -> Result<BackupInfo> {
        if self.dirty {
            return Err(Error::InvalidBackup(
                "le coffre contient des modifications non enregistrées".into(),
            ));
        }
        let data = std::fs::read(&self.path)?;
        crate::kdbx_guard::validate_header(&data)?;
        self.copy_current_to_snapshot()
    }

    /// Liste les instantanés horodatés du coffre courant, du plus récent au
    /// plus ancien. Seuls les fichiers réguliers suivant strictement le motif
    /// du coffre sont retenus (le `.bak` roulant est exclu).
    ///
    /// Un répertoire parent absent ou un instantané supprimé pendant le parcours
    /// (`NotFound`) signifie une absence. Les autres erreurs de `read_dir`, des
    /// entrées et des métadonnées sont propagées afin de ne pas confondre une
    /// panne d'accès avec un répertoire réellement vide.
    pub fn try_list_backups(&self) -> Result<Vec<BackupInfo>> {
        let mut out = Vec::new();
        let entries = match std::fs::read_dir(self.parent_dir()) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(out),
            Err(error) => return Err(error.into()),
        };
        for entry in entries {
            let entry = entry?;
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if !self.is_snapshot_name(&name) {
                continue;
            }
            let meta = match std::fs::symlink_metadata(entry.path()) {
                Ok(meta) => meta,
                // Le candidat est optionnel : il a pu être supprimé après sa
                // lecture dans le répertoire. Les autres erreurs restent visibles.
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            };
            if !meta.file_type().is_file() {
                continue;
            }
            let created_at = meta
                .modified()?
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            out.push(BackupInfo {
                name,
                size_bytes: meta.len(),
                created_at,
            });
        }
        out.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(out)
    }

    /// Liste les instantanés en ignorant les erreurs, pour compatibilité externe.
    ///
    /// Cette version dépréciée est volontairement *lossy* : toute erreur est
    /// convertie en liste vide et ne peut donc pas être distinguée d'une absence
    /// de sauvegardes. Les nouveaux appels doivent utiliser
    /// [`Vault::try_list_backups`].
    #[deprecated(
        since = "1.2.0",
        note = "utiliser try_list_backups pour distinguer une liste vide d'une erreur"
    )]
    pub fn list_backups(&self) -> Vec<BackupInfo> {
        self.try_list_backups().unwrap_or_default()
    }

    /// Restaure un instantané horodaté par son nom (basename uniquement).
    ///
    /// L'état courant est d'abord copié dans un nouvel instantané de sécurité
    /// (restauration réversible), puis la sauvegarde choisie est validée
    /// (en-tête KDBX + ouverture avec les facteurs actuels) et remplace le
    /// coffre atomiquement. En cas d'échec, le coffre courant est intact.
    pub fn restore_backup_file(&mut self, name: &str) -> Result<()> {
        let path = self.backup_path(name)?;
        self.restore_from_path(&path)
    }

    /// Restaure le coffre depuis sa sauvegarde `.bak` roulante après validation
    /// avec les facteurs actuels, puis remplace le fichier principal
    /// atomiquement (avec instantané de sécurité de l'état courant).
    pub fn restore_backup(&mut self) -> Result<()> {
        let bak = self.sibling(".bak");
        self.restore_from_path(&bak)
    }

    /// Supprime un instantané horodaté par son nom (fichier régulier seul).
    pub fn delete_backup_file(&self, name: &str) -> Result<()> {
        let path = self.backup_path(name)?;
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Err(Error::InvalidBackup(format!(
                    "sauvegarde introuvable : {name}"
                )))
            }
            Err(e) => return Err(e.into()),
        };
        if !meta.file_type().is_file() {
            return Err(Error::InvalidBackup(format!(
                "sauvegarde invalide (fichier régulier attendu) : {name}"
            )));
        }
        std::fs::remove_file(&path)?;
        Ok(())
    }

    pub(super) fn copy_current_to_snapshot(&self) -> Result<BackupInfo> {
        let data = Zeroizing::new(std::fs::read(&self.path)?);
        let prefix = self.snapshot_prefix()?;
        let stamp = utc_timestamp(SystemTime::now());
        for attempt in 0..10_000u32 {
            let suffix = if attempt == 0 {
                String::new()
            } else {
                format!("-{}", attempt + 1)
            };
            let name = format!("{prefix}{stamp}{suffix}.bak");
            let path = self.path.with_file_name(&name);
            // Le nom n'est plus simplement testé puis renommé : CreateNew
            // arbitre la collision au moment de la publication. Les métadonnées
            // lues avant rename décrivent le même inode après publication.
            match atomic::write(&path, WriteMode::CreateNew, |file| -> Result<()> {
                file.write_all(data.as_slice())?;
                Ok(())
            }) {
                Ok(metadata) => {
                    let created_at = metadata
                        .modified()
                        .ok()
                        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                        .map(|duration| duration.as_secs() as i64)
                        .unwrap_or(0);
                    return Ok(BackupInfo {
                        name,
                        size_bytes: metadata.len(),
                        created_at,
                    });
                }
                Err(Error::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists => {
                    // Un pair a publié ce nom entre-temps : essayer le suffixe
                    // suivant sans toucher à son instantané.
                }
                Err(error) => return Err(error),
            }
        }
        Err(Error::InvalidBackup(
            "impossible de trouver un nom de sauvegarde libre".into(),
        ))
    }

    fn snapshot_prefix(&self) -> Result<String> {
        let file_name = self
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .ok_or_else(|| Error::InvalidBackup("chemin de coffre invalide".into()))?;
        Ok(format!("{file_name}."))
    }

    fn is_snapshot_name(&self, name: &str) -> bool {
        self.parse_snapshot_timestamp(name).is_some()
    }

    /// Valide strictement `<coffre>.<AAAA-MM-JJ-HHMMSS>[-N].bak` pour ce coffre.
    fn parse_snapshot_timestamp<'a>(&self, name: &'a str) -> Option<&'a str> {
        let prefix = self.snapshot_prefix().ok()?;
        let rest = name.strip_prefix(&prefix)?;
        let body = rest.strip_suffix(".bak")?;
        let bytes = body.as_bytes();
        // 17 octets ASCII : AAAA-MM-JJ-HHMMSS, éventuellement suivis de -N.
        // Refuser tout Unicode avant split_at évite de couper un caractère.
        if !body.is_ascii() || bytes.len() < 17 {
            return None;
        }
        let (stamp, extra) = body.split_at(17);
        let s = stamp.as_bytes();
        let digit = |i: usize| s[i].is_ascii_digit();
        let shape_ok = digit(0)
            && digit(1)
            && digit(2)
            && digit(3)
            && s[4] == b'-'
            && digit(5)
            && digit(6)
            && s[7] == b'-'
            && digit(8)
            && digit(9)
            && s[10] == b'-'
            && digit(11)
            && digit(12)
            && digit(13)
            && digit(14)
            && digit(15)
            && digit(16);
        if !shape_ok {
            return None;
        }
        let num = |a: usize, b: usize| stamp[a..b].parse::<u32>().ok();
        let year = num(0, 4)?;
        let month = num(5, 7)?;
        let day = num(8, 10)?;
        let hour = num(11, 13)?;
        let minute = num(13, 15)?;
        let second = num(15, 17)?;
        if !(1..=12).contains(&month) || hour > 23 || minute > 59 || second > 60 {
            return None;
        }
        let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let max_day = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap_year => 29,
            2 => 28,
            _ => return None,
        };
        if day == 0 || day > max_day {
            return None;
        }
        if !extra.is_empty() {
            let suffix = extra.strip_prefix('-')?;
            if suffix.is_empty() || !suffix.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
        }
        Some(body)
    }

    pub(super) fn backup_path(&self, name: &str) -> Result<PathBuf> {
        if name.contains('/') || name.contains('\\') || name.contains('\0') {
            return Err(Error::InvalidBackup(
                "nom de sauvegarde invalide (chemin interdit)".into(),
            ));
        }
        if !self.is_snapshot_name(name) {
            return Err(Error::InvalidBackup(format!(
                "nom de sauvegarde invalide : {name}"
            )));
        }
        Ok(self.path.with_file_name(name))
    }

    fn parent_dir(&self) -> &Path {
        match self.path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        }
    }
}

/// Horodatage UTC `AAAA-MM-JJ-HHMMSS` sans dépendance de calendrier.
pub(super) fn utc_timestamp(time: SystemTime) -> String {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let minute = (rem % 3_600) / 60;
    let second = rem % 60;
    // Algorithme civil_from_days (Howard Hinnant), epoch 1970-01-01.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    format!("{year:04}-{month:02}-{day:02}-{hour:02}{minute:02}{second:02}")
}
