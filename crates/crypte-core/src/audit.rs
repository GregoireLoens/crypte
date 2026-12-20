//! Audit local du coffre : mots de passe faibles, réutilisés et anciens.
//!
//! Aucune donnée ne quitte la machine ; le rapport ne contient jamais les
//! mots de passe eux-mêmes, seulement les métadonnées des entrées.

use std::collections::HashMap;

use serde::Serialize;
use uuid::Uuid;

use crate::error::Result;
use crate::password::password_strength;
use crate::vault::{EntryInfo, Vault};

/// Score minimal considéré comme faible (1 = faible, 2 = moyen, 3 = solide, 4 = fort).
const WEAK_SCORE_MAX: u8 = 2;
/// Ancienneté (jours) à partir de laquelle un mot de passe est signalé.
const OLD_PASSWORD_DAYS: i64 = 180;

/// Entrée signalée par l'audit (sans secret).
#[derive(Debug, Clone, Serialize)]
pub struct AuditEntry {
    pub uuid: Uuid,
    pub title: String,
    pub username: Option<String>,
    pub group: String,
    pub score: u8,
    pub length: usize,
}

/// Groupe de mots de passe identiques réutilisés sur plusieurs entrées.
#[derive(Debug, Clone, Serialize)]
pub struct ReusedGroup {
    pub count: usize,
    pub entries: Vec<AuditEntry>,
}

/// Rapport d'audit local.
#[derive(Debug, Clone, Default, Serialize)]
pub struct AuditReport {
    pub total_entries: usize,
    pub weak: Vec<AuditEntry>,
    pub reused: Vec<ReusedGroup>,
    pub old: Vec<AuditEntry>,
    pub without_totp: usize,
}

fn summarize(info: &EntryInfo, score: u8, length: usize) -> AuditEntry {
    AuditEntry {
        uuid: info.uuid,
        title: info.title.clone(),
        username: info.username.clone(),
        group: info.group.clone(),
        score,
        length,
    }
}

/// Enregistrement privé lu avant l'analyse, avec une couture `Result` pour
/// distinguer une entrée lisible d'une erreur de lecture.
struct AuditRecord {
    info: EntryInfo,
    password: String,
    age_days: Option<i64>,
}

/// Lit les entrées sans décider de la politique à appliquer aux erreurs.
/// L'horloge est capturée une seule fois, comme dans l'audit historique.
fn vault_records(vault: &Vault) -> (usize, impl Iterator<Item = Result<AuditRecord>> + '_) {
    let now = keepass::db::Times::now();
    let entries = vault.entries();
    let total_entries = entries.len();
    let records = entries.into_iter().map(move |info| {
        let details = vault.entry(info.uuid)?;
        let password = details.password.unwrap_or_default();
        let age_days = vault.last_modified(info.uuid).and_then(|times| {
            times
                .last_modification
                .map(|last| now.signed_duration_since(last).num_days())
        });
        Ok(AuditRecord {
            info,
            password,
            age_days,
        })
    });
    (total_entries, records)
}

/// Accumule le rapport à partir d'entrées lisibles. Ce builder unique garantit
/// que l'API stricte et l'API historique partagent scores, seuils et tris.
struct ReportBuilder {
    report: AuditReport,
    by_password: HashMap<String, Vec<AuditEntry>>,
}

impl ReportBuilder {
    fn new(total_entries: usize) -> Self {
        Self {
            report: AuditReport {
                total_entries,
                ..AuditReport::default()
            },
            by_password: HashMap::new(),
        }
    }

    fn push(&mut self, record: AuditRecord) {
        let AuditRecord {
            info,
            password,
            age_days,
        } = record;
        let strength = password_strength(&password);
        let length = password.chars().count();
        let entry = summarize(&info, strength.score, length);

        if strength.score <= WEAK_SCORE_MAX {
            self.report.weak.push(entry.clone());
        }
        if !info.has_totp {
            self.report.without_totp += 1;
        }
        if !password.is_empty() {
            self.by_password
                .entry(password)
                .or_default()
                .push(entry.clone());
        }
        if age_days.is_some_and(|days| days > OLD_PASSWORD_DAYS) {
            self.report.old.push(entry);
        }
    }

    fn finish(mut self) -> AuditReport {
        self.report
            .weak
            .sort_by(|a, b| a.score.cmp(&b.score).then_with(|| a.title.cmp(&b.title)));
        self.report
            .old
            .sort_by_key(|entry| entry.title.to_lowercase());

        let mut reused: Vec<ReusedGroup> = self
            .by_password
            .into_values()
            .filter(|entries| entries.len() > 1)
            .map(|entries| ReusedGroup {
                count: entries.len(),
                entries,
            })
            .collect();
        reused.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| a.entries[0].title.cmp(&b.entries[0].title))
        });
        self.report.reused = reused;
        self.report
    }
}

/// Couture stricte privée : la lecture s'arrête sur la première erreur et la
/// propage, sans transformer le rapport en résultat partiel.
fn try_audit_records(
    records: impl IntoIterator<Item = Result<AuditRecord>>,
    total_entries: usize,
) -> Result<AuditReport> {
    let mut builder = ReportBuilder::new(total_entries);
    for record in records {
        builder.push(record?);
    }
    Ok(builder.finish())
}

/// Couture historique privée : seules les erreurs sont filtrées ici, jamais
/// dans le chemin strict. `total_entries` conserve l'ancien comptage global.
fn audit_records_lossy(
    records: impl IntoIterator<Item = Result<AuditRecord>>,
    total_entries: usize,
) -> AuditReport {
    let mut builder = ReportBuilder::new(total_entries);
    for record in records.into_iter().filter_map(|record| record.ok()) {
        builder.push(record);
    }
    builder.finish()
}

/// Analyse le coffre ouvert et produit le rapport d'audit local.
///
/// Toute erreur de lecture d'une entrée est propagée : aucun rapport partiel
/// n'est renvoyé en cas d'échec.
pub fn try_audit(vault: &Vault) -> Result<AuditReport> {
    let (total_entries, records) = vault_records(vault);
    try_audit_records(records, total_entries)
}

/// Analyse le coffre ouvert avec l'ancienne politique d'erreur.
///
/// # Dépréciation
///
/// **Cette API est dépréciée** : utiliser [`try_audit`]. Elle demeure uniquement
/// pour la compatibilité semver avec les appelants externes. Les erreurs de
/// lecture sont silencieusement ignorées et le rapport peut donc être partiel,
/// voire paraître sain alors que des entrées n'ont pas pu être analysées.
/// `total_entries` compte toujours toutes les entrées détectées, y compris
/// celles dont la lecture a échoué ; les autres compteurs ne portent que sur
/// les entrées lisibles.
#[deprecated(
    since = "1.2.0",
    note = "utiliser try_audit pour propager les erreurs au lieu de produire un rapport partiel"
)]
pub fn audit(vault: &Vault) -> AuditReport {
    let (total_entries, records) = vault_records(vault);
    audit_records_lossy(records, total_entries)
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;

    use super::*;
    use crate::error::Error;
    use crate::vault::EntryDraft;

    const STRONG_PASSWORD: &str = "Unique-Mot-De-Passe-Tres-Long-9876!";

    fn record(title: &str, password: &str, age_days: Option<i64>, has_totp: bool) -> AuditRecord {
        AuditRecord {
            info: EntryInfo {
                uuid: Uuid::new_v4(),
                title: title.to_string(),
                username: None,
                url: None,
                group: String::new(),
                tags: Vec::new(),
                favorite: false,
                has_totp,
                last_modified: None,
            },
            password: password.to_string(),
            age_days,
        }
    }

    #[test]
    #[allow(deprecated)]
    fn valid_vault_report_is_unchanged_between_strict_and_legacy_apis() {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::create(
            dir.path().join("audit.kdbx"),
            SecretString::from("master-pw".to_string()),
        )
        .unwrap();
        let reused_password = "Même-Mot-De-Passe-Solide-42!";
        for (title, password) in [
            ("Faible Z", "password"),
            ("Faible A", "123456"),
            ("Moyen", "Abcdef1!"),
            ("Réutilisé B", reused_password),
            ("Réutilisé A", reused_password),
            ("Unique", STRONG_PASSWORD),
            ("Vide", ""),
        ] {
            vault
                .add_entry(
                    "",
                    EntryDraft {
                        title: title.to_string(),
                        password: Some(password.to_string()),
                        ..EntryDraft::default()
                    },
                )
                .unwrap();
        }

        let strict = try_audit(&vault).unwrap();
        let legacy = audit(&vault);

        assert_eq!(
            serde_json::to_value(&strict).unwrap(),
            serde_json::to_value(&legacy).unwrap()
        );
        assert_eq!(strict.total_entries, 7);
        assert_eq!(
            strict
                .weak
                .iter()
                .map(|entry| entry.title.as_str())
                .collect::<Vec<_>>(),
            ["Vide", "Faible A", "Faible Z", "Moyen"]
        );
        assert_eq!(
            strict
                .weak
                .iter()
                .map(|entry| entry.score)
                .collect::<Vec<_>>(),
            [0, 1, 1, 2]
        );
        assert_eq!(strict.reused.len(), 1);
        assert_eq!(strict.reused[0].count, 2);
        assert_eq!(
            strict.reused[0]
                .entries
                .iter()
                .map(|entry| entry.title.as_str())
                .collect::<Vec<_>>(),
            ["Réutilisé B", "Réutilisé A"]
        );
        assert_eq!(strict.without_totp, 7);
        assert!(strict.old.is_empty());
    }

    #[test]
    fn strict_report_preserves_thresholds_and_ordering() {
        let records = vec![
            Ok(record(
                "Exact 180",
                &format!("{STRONG_PASSWORD}0"),
                Some(180),
                true,
            )),
            Ok(record(
                "z Ancien",
                &format!("{STRONG_PASSWORD}1"),
                Some(181),
                false,
            )),
            Ok(record(
                "A ancien",
                &format!("{STRONG_PASSWORD}2"),
                Some(365),
                true,
            )),
            Ok(record(
                "Futur",
                &format!("{STRONG_PASSWORD}3"),
                Some(-1),
                false,
            )),
            Ok(record(
                "Zèbre 1",
                "Groupe-Reutilise-Solide-0001!",
                None,
                true,
            )),
            Ok(record(
                "Zèbre 2",
                "Groupe-Reutilise-Solide-0001!",
                None,
                true,
            )),
            Ok(record(
                "Alpha 1",
                "Groupe-Reutilise-Solide-0002!",
                None,
                true,
            )),
            Ok(record(
                "Alpha 2",
                "Groupe-Reutilise-Solide-0002!",
                None,
                true,
            )),
            Ok(record(
                "Bêta 1",
                "Groupe-Reutilise-Solide-0003!",
                None,
                true,
            )),
            Ok(record(
                "Bêta 2",
                "Groupe-Reutilise-Solide-0003!",
                None,
                true,
            )),
            Ok(record(
                "Bêta 3",
                "Groupe-Reutilise-Solide-0003!",
                None,
                true,
            )),
        ];
        let total_entries = records.len();

        let report = try_audit_records(records, total_entries).unwrap();

        assert!(report.weak.is_empty());
        assert_eq!(
            report
                .old
                .iter()
                .map(|entry| entry.title.as_str())
                .collect::<Vec<_>>(),
            ["A ancien", "z Ancien"]
        );
        assert_eq!(
            report
                .reused
                .iter()
                .map(|group| (group.count, group.entries[0].title.as_str()))
                .collect::<Vec<_>>(),
            [(3, "Bêta 1"), (2, "Alpha 1"), (2, "Zèbre 1")]
        );
        assert_eq!(report.without_totp, 2);
    }

    #[test]
    fn strict_audit_propagates_an_injected_read_error() {
        let missing = Uuid::new_v4();
        let records = vec![
            Ok(record("Lisible", STRONG_PASSWORD, None, true)),
            Err(Error::EntryNotFound(missing)),
            Ok(record("Non analysée", STRONG_PASSWORD, None, true)),
        ];

        let error = try_audit_records(records, 3).unwrap_err();

        assert!(matches!(
            error,
            Error::EntryNotFound(uuid) if uuid == missing
        ));
    }

    #[test]
    fn legacy_audit_remains_explicitly_lossy() {
        let missing = Uuid::new_v4();
        let records = vec![
            Ok(record("Faible lisible", "password", None, false)),
            Err(Error::EntryNotFound(missing)),
            Ok(record("Forte lisible", STRONG_PASSWORD, None, true)),
        ];

        let report = audit_records_lossy(records, 3);

        assert_eq!(report.total_entries, 3);
        assert_eq!(report.weak.len(), 1);
        assert_eq!(report.weak[0].title, "Faible lisible");
        assert_eq!(report.without_totp, 1);
        assert!(report.reused.is_empty());
        assert!(report.old.is_empty());
    }
}
