use std::path::{Path, PathBuf};

use keepass::Database;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::credentials::Credentials;

/// Une entrée du coffre, telle qu'exposée à l'UI (sans le mot de passe).
#[derive(Debug, Clone, Serialize)]
pub struct EntryInfo {
    pub uuid: Uuid,
    pub title: String,
    pub username: Option<String>,
    pub url: Option<String>,
    /// Chemin du groupe parent, ex. `Internet/Réseaux`. Vide pour la racine.
    pub group: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub has_totp: bool,
    /// Dernière modification (timestamp Unix en secondes).
    pub last_modified: Option<i64>,
}

/// Champ personnalisé d'une entrée (protégé ou non).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomField {
    pub name: String,
    pub value: String,
    #[serde(default)]
    pub protected: bool,
}

/// Métadonnées d'une pièce jointe (le contenu n'est jamais sérialisé ici).
#[derive(Debug, Clone, Serialize)]
pub struct AttachmentInfo {
    pub name: String,
    pub size: usize,
    pub protected: bool,
}

/// Version historique d'une entrée (sans les secrets).
#[derive(Debug, Clone, Serialize)]
pub struct HistoryItem {
    pub index: usize,
    pub title: String,
    pub username: Option<String>,
    pub url: Option<String>,
    pub notes: Option<String>,
    pub tags: Vec<String>,
    pub favorite: bool,
}

/// Statut courant d'un code TOTP (sans révéler le secret).
#[derive(Debug, Clone, Serialize)]
pub struct TotpStatus {
    pub code: String,
    /// Secondes restantes avant le prochain code.
    pub valid_for: u64,
    pub period: u64,
    pub digits: u32,
    pub issuer: Option<String>,
    pub label: String,
}

/// Détails d'une entrée, mot de passe inclus (à n'exposer qu'à l'UI locale).
#[derive(Debug, Clone, Serialize)]
pub struct EntryDetails {
    pub info: EntryInfo,
    pub password: Option<String>,
    pub notes: Option<String>,
    pub custom_fields: Vec<CustomField>,
    pub otp: Option<String>,
    pub attachments: Vec<AttachmentInfo>,
    pub history: Vec<HistoryItem>,
}

/// Un groupe (dossier) du coffre, pour la navigation en arborescence.
#[derive(Debug, Clone, Serialize)]
pub struct GroupInfo {
    pub name: String,
    /// Chemin complet du groupe, ex. `Internet/Réseaux`.
    pub path: String,
    /// Profondeur dans l'arbre (0 = groupe de premier niveau).
    pub depth: usize,
    /// Entrées directement dans ce groupe.
    pub entries: usize,
    /// Entrées du groupe et de tous ses sous-groupes.
    pub total_entries: usize,
}

/// Données pour créer ou mettre à jour une entrée.
///
/// Les champs `None` laissent la valeur existante intacte (update) ;
/// à la création, ils restent vides.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EntryDraft {
    pub title: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub url: Option<String>,
    pub notes: Option<String>,
    /// `None` = conserver les tags existants ; `Some` = remplace la liste.
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    /// `None` = conserver les champs personnalisés ; `Some` = remplace la liste.
    #[serde(default)]
    pub custom_fields: Option<Vec<CustomField>>,
    /// URI `otpauth://` (TOTP) ; chaîne vide pour effacer, `None` pour conserver.
    #[serde(default)]
    pub otp: Option<String>,
    /// `None` = conserver ; `Some` = définit/retire le favori.
    #[serde(default)]
    pub favorite: Option<bool>,
}

/// Métadonnées d'un instantané `.bak` horodaté (sans contenu ni secret).
#[derive(Debug, Clone, Serialize)]
pub struct BackupInfo {
    pub name: String,
    /// Taille du fichier chiffré en octets.
    pub size_bytes: u64,
    /// Dernière modification (timestamp Unix en secondes, 0 si indisponible).
    pub created_at: i64,
}

/// Un coffre ouvert, prêt à être lu/modifié/sauvegardé.
pub struct Vault {
    pub(super) db: Database,
    pub(super) path: PathBuf,
    /// Clé maîtresse (mot de passe et/ou fichier clé) conservée car la crate
    /// prend la `DatabaseKey` *by value* : il faut la reconstruire à chaque
    /// sauvegarde.
    pub(super) credentials: Credentials,
    pub(super) dirty: bool,
}

impl Vault {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Chemin du fichier clé utilisé pour ce coffre, s'il y en a un.
    pub fn keyfile_path(&self) -> Option<String> {
        self.credentials.keyfile()?.name().map(str::to_string)
    }
}
