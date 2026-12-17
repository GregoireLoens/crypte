//! Audit local du coffre : mots de passe faibles, réutilisés et anciens.
//!
//! Aucune donnée ne quitte la machine ; le rapport ne contient jamais les
//! mots de passe eux-mêmes, seulement les métadonnées des entrées.

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use uuid::Uuid;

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

/// Estime la force d'un mot de passe localement.
///
/// Retourne un score de 0 (vide) à 4 (fort) et une estimation d'entropie en
/// bits (longueur × log2(taille de l'alphabet) avec pénalités de diversité et
/// petite liste locale de mots de passe courants).
pub fn password_strength(password: &str) -> (u8, f64) {
    let len = password.chars().count();
    if len == 0 {
        return (0, 0.0);
    }

    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_symbol = password
        .chars()
        .any(|c| !c.is_ascii_alphanumeric() && !c.is_whitespace());
    let mut pool = 0u32;
    if has_lower {
        pool += 26;
    }
    if has_upper {
        pool += 26;
    }
    if has_digit {
        pool += 10;
    }
    if has_symbol {
        pool += 33;
    }
    if pool == 0 {
        pool = 95;
    }

    let mut bits = len as f64 * f64::from(pool).log2();
    let unique = password.chars().collect::<HashSet<_>>().len();
    if unique <= 2 {
        bits *= 0.4;
    } else if unique <= 4 {
        bits *= 0.7;
    }

    const COMMON: &[&str] = &[
        "password",
        "123456",
        "12345678",
        "123456789",
        "qwerty",
        "azerty",
        "motdepasse",
        "admin",
        "letmein",
        "welcome",
        "abc123",
        "password1",
        "111111",
        "000000",
    ];
    let lower = password.to_ascii_lowercase();
    if COMMON.iter().any(|common| lower == *common) {
        bits = bits.min(20.0);
    }

    let score = if bits < 40.0 {
        1
    } else if bits < 60.0 {
        2
    } else if bits < 80.0 {
        3
    } else {
        4
    };
    (score, bits)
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

/// Analyse le coffre ouvert et produit le rapport d'audit local.
pub fn audit(vault: &Vault) -> AuditReport {
    let now = keepass::db::Times::now();
    let mut report = AuditReport::default();
    let mut by_password: HashMap<String, Vec<AuditEntry>> = HashMap::new();

    for info in vault.entries() {
        report.total_entries += 1;
        let Ok(details) = vault.entry(info.uuid) else {
            continue;
        };
        let password = details.password.unwrap_or_default();
        let (score, _bits) = password_strength(&password);
        let length = password.chars().count();
        let entry = summarize(&info, score, length);

        if score <= WEAK_SCORE_MAX {
            report.weak.push(entry.clone());
        }
        if !info.has_totp {
            report.without_totp += 1;
        }
        if !password.is_empty() {
            by_password.entry(password).or_default().push(entry.clone());
        }
        if let Some(times) = vault.last_modified(info.uuid) {
            if let Some(last) = times.last_modification {
                let days = now.signed_duration_since(last).num_days();
                if days > OLD_PASSWORD_DAYS {
                    report.old.push(entry);
                }
            }
        }
    }

    report
        .weak
        .sort_by(|a, b| a.score.cmp(&b.score).then_with(|| a.title.cmp(&b.title)));
    report.old.sort_by_key(|entry| entry.title.to_lowercase());

    let mut reused: Vec<ReusedGroup> = by_password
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
    report.reused = reused;
    report
}
