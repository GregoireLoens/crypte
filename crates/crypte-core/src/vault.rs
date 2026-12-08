//! Coffre KDBX : ouverture, création, sauvegarde atomique, CRUD d'entrées.
//!
//! Le mot de passe maître est conservé en [`SecretString`] (zéroïsé au drop)
//! car la crate `keepass` prend la [`keepass::DatabaseKey`] *by value* : il
//! faut la reconstruire à chaque sauvegarde.
//!
//! Strategy d'accès par UUID : la crate stocke l'arbre dans des HashMap plates
//! avec des IDs. On localise d'abord `(GroupId, EntryId)` en lecture seule,
//! puis on mute via `db.group_mut(..).entry_mut(..)`.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use keepass::{
    config::{DatabaseConfig, KdfConfig},
    db::fields,
    Database, DatabaseKey,
};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{Error, Result};

/// Une entrée du coffre, telle qu'exposée à l'UI (sans le mot de passe).
#[derive(Debug, Clone, Serialize)]
pub struct EntryInfo {
    pub uuid: Uuid,
    pub title: String,
    pub username: Option<String>,
    pub url: Option<String>,
    /// Chemin du groupe parent, ex. `Internet/Réseaux`. Vide pour la racine.
    pub group: String,
}

/// Détails d'une entrée, mot de passe inclus (à n'exposer qu'à l'UI locale).
#[derive(Debug, Clone, Serialize)]
pub struct EntryDetails {
    pub info: EntryInfo,
    pub password: Option<String>,
    pub notes: Option<String>,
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
}

/// Un coffre ouvert, prêt à être lu/modifié/sauvegardé.
pub struct Vault {
    db: Database,
    path: PathBuf,
    master: SecretString,
    dirty: bool,
}

impl Vault {
    /// Ouvre un coffre `.kdbx` existant.
    pub fn open(path: impl AsRef<Path>, password: SecretString) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let mut file = File::open(&path)?;
        let db = Database::open(
            &mut file,
            DatabaseKey::new().with_password(password.expose_secret()),
        )?;
        Ok(Self {
            db,
            path,
            master: password,
            dirty: false,
        })
    }

    /// Crée un coffre neuf (KDBX 4.1, Argon2 renforcé) et l'écrit sur disque.
    pub fn create(path: impl AsRef<Path>, password: SecretString) -> Result<Self> {
        let mut vault = Self {
            db: Database::new(),
            path: path.as_ref().to_path_buf(),
            master: password,
            dirty: true,
        };
        vault.save()?;
        Ok(vault)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Sauvegarde atomique : écrit dans un temporaire puis `rename`.
    ///
    /// La crate `keepass` n'écrit que du KDBX 4.1 → `upgrade()` d'abord.
    /// Les paramètres KDF sont aussi renforcés s'ils sont trop faibles
    /// (voir [`harden_kdf`]) : les coffres créés par les anciennes versions
    /// sont donc corrigés à la première réécriture.
    pub fn save(&mut self) -> Result<()> {
        harden_kdf(&mut self.db.config);
        let tmp = self.tmp_path();
        {
            let mut file = File::create(&tmp)?;
            self.db.upgrade()?;
            self.db.save(
                &mut file,
                DatabaseKey::new().with_password(self.master.expose_secret()),
            )?;
            file.flush()?;
            file.sync_all()?;
        }
        std::fs::rename(&tmp, &self.path)?;
        self.dirty = false;
        Ok(())
    }

    fn tmp_path(&self) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(".tmp");
        self.path.with_file_name(name)
    }

    // -- Lecture ---------------------------------------------------------------

    /// Toutes les entrées du coffre, aplaties (ordre du disque).
    pub fn entries(&self) -> Vec<EntryInfo> {
        let mut out = Vec::new();
        Self::collect(&self.db.root(), "", &mut out);
        out
    }

    /// Recherche insensible à la casse sur titre, utilisateur, URL et notes.
    pub fn search(&self, query: &str) -> Vec<EntryInfo> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return self.entries();
        }
        let mut out = Vec::new();
        Self::collect_search(&self.db.root(), "", &q, &mut out);
        out
    }

    /// Détails d'une entrée par UUID (mot de passe et notes inclus).
    pub fn entry(&self, uuid: Uuid) -> Result<EntryDetails> {
        let (gid, eid) = Self::locate(&self.db, uuid).ok_or(Error::EntryNotFound(uuid))?;
        let group = self.db.group(gid).ok_or(Error::GroupNotFound(gid.to_string()))?;
        let entry_ref = group.entry(eid).ok_or(Error::EntryNotFound(uuid))?;
        let info = Self::entry_info(&entry_ref, &self.group_path(group.id()));
        let entry = &entry_ref;
        Ok(EntryDetails {
            info,
            password: entry.get_password().map(str::to_string),
            notes: entry.get(fields::NOTES).map(str::to_string),
        })
    }

    fn collect(group: &keepass::db::GroupRef<'_>, prefix: &str, out: &mut Vec<EntryInfo>) {
        let path = Self::join(prefix, &group.name);
        for entry in group.entries() {
            out.push(Self::entry_info(&entry, &path));
        }
        for sub in group.groups() {
            Self::collect(&sub, &path, out);
        }
    }

    fn collect_search(
        group: &keepass::db::GroupRef<'_>,
        prefix: &str,
        q: &str,
        out: &mut Vec<EntryInfo>,
    ) {
        let path = Self::join(prefix, &group.name);
        for entry in group.entries() {
            let matches = [
                entry.get_title().unwrap_or(""),
                entry.get_username().unwrap_or(""),
                entry.get_url().unwrap_or(""),
                entry.get(fields::NOTES).unwrap_or(""),
            ]
            .iter()
            .any(|v| v.to_lowercase().contains(q));
            if matches {
                out.push(Self::entry_info(&entry, &path));
            }
        }
        for sub in group.groups() {
            Self::collect_search(&sub, &path, q, out);
        }
    }

    fn entry_info(
        entry: &keepass::db::EntryRef<'_>,
        group_path: &str,
    ) -> EntryInfo {
        EntryInfo {
            uuid: entry.id().uuid(),
            title: entry.get_title().unwrap_or("").to_string(),
            username: entry.get_username().map(str::to_string),
            url: entry.get_url().map(str::to_string),
            group: group_path.to_string(),
        }
    }

    fn join(prefix: &str, name: &str) -> String {
        if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{prefix}/{name}")
        }
    }

    /// Chemin complet d'un groupe (racine = "").
    fn group_path(&self, gid: keepass::db::GroupId) -> String {
        let mut parts: Vec<String> = Vec::new();
        let mut current = Some(gid);
        while let Some(id) = current {
            let g = match self.db.group(id) {
                Some(g) => g,
                None => break,
            };
            if g.parent().is_none() {
                break; // racine atteinte
            }
            parts.push(g.name.clone());
            current = g.parent().map(|p| p.id());
        }
        parts.reverse();
        parts.join("/")
    }

    /// Localise une entrée par UUID : `(groupe parent, entrée)`.
    fn locate(db: &Database, uuid: Uuid) -> Option<(keepass::db::GroupId, keepass::db::EntryId)> {
        fn walk(
            db: &Database,
            gid: keepass::db::GroupId,
            uuid: Uuid,
        ) -> Option<(keepass::db::GroupId, keepass::db::EntryId)> {
            let group = db.group(gid)?;
            for entry in group.entries() {
                if entry.id().uuid() == uuid {
                    return Some((gid, entry.id()));
                }
            }
            for sub in group.groups() {
                if let Some(found) = walk(db, sub.id(), uuid) {
                    return Some(found);
                }
            }
            None
        }
        walk(db, db.root().id(), uuid)
    }

    // -- Écriture ---------------------------------------------------------------

    /// Ajoute une entrée dans le groupe `group_path` (chaînes créées si
    /// absentes, `""` = racine). Retourne l'UUID de la nouvelle entrée.
    pub fn add_entry(&mut self, group_path: &str, draft: EntryDraft) -> Result<Uuid> {
        let gid = self.ensure_group(group_path)?;
        let mut group = self
            .db
            .group_mut(gid)
            .ok_or(Error::GroupNotFound(group_path.to_string()))?;
        let mut entry = group.add_entry();
        let uuid = entry.id().uuid();
        apply_draft(&mut entry, &draft);
        self.dirty = true;
        Ok(uuid)
    }

    /// Met à jour une entrée : les champs `Some` du draft écrasent, les `None`
    /// laissent la valeur existante intacte.
    pub fn update_entry(&mut self, uuid: Uuid, draft: EntryDraft) -> Result<()> {
        let (gid, eid) = Self::locate(&self.db, uuid).ok_or(Error::EntryNotFound(uuid))?;
        let mut group = self
            .db
            .group_mut(gid)
            .ok_or(Error::GroupNotFound(gid.to_string()))?;
        let mut entry = group.entry_mut(eid).ok_or(Error::EntryNotFound(uuid))?;
        apply_draft(&mut entry, &draft);
        self.dirty = true;
        Ok(())
    }

    /// Supprime une entrée par UUID.
    pub fn delete_entry(&mut self, uuid: Uuid) -> Result<()> {
        let (gid, eid) = Self::locate(&self.db, uuid).ok_or(Error::EntryNotFound(uuid))?;
        let mut group = self
            .db
            .group_mut(gid)
            .ok_or(Error::GroupNotFound(gid.to_string()))?;
        match group.entry_mut(eid) {
            Some(entry) => {
                entry.remove();
                self.dirty = true;
                Ok(())
            }
            None => Err(Error::EntryNotFound(uuid)),
        }
    }

    /// Retourne l'ID du groupe `path` (`A/B/C`, insensible à la casse),
    /// en créant les groupes manquants. `""` = racine.
    fn ensure_group(&mut self, path: &str) -> Result<keepass::db::GroupId> {
        let mut current = self.db.root().id();
        for part in path.split('/').filter(|s| !s.trim().is_empty()) {
            let part = part.trim();
            let existing = {
                let group = self
                    .db
                    .group(current)
                    .ok_or(Error::GroupNotFound(current.to_string()))?;
                let found = group
                    .groups()
                    .find(|g| g.name.eq_ignore_ascii_case(part))
                    .map(|g| g.id());
                found
            };
            current = match existing {
                Some(id) => id,
                None => {
                    let mut group = self
                        .db
                        .group_mut(current)
                        .ok_or(Error::GroupNotFound(current.to_string()))?;
                    let mut new = group.add_group();
                    new.name = part.to_string();
                    new.id()
                }
            };
        }
        Ok(current)
    }
}

/// Renforce les paramètres KDF d'une base s'ils sont trop faibles pour
/// KeePass, *in situ* (variante et version Argon2 conservées).
///
/// KeePass 2.55+ affiche « the key transformation settings are weak » quand
/// le KDF du fichier est en dessous de ses valeurs par défaut :
/// - Argon2d/Argon2id : `itérations × mémoire < 2 × 64 MiB` (défauts KeePass
///   : 2 itérations × 64 MiB) ;
/// - AES-KDF : `rounds < 600 000`.
///
/// Or les valeurs par défaut de la crate `keepass` 0.18 (50 itérations ×
/// 1 MiB) sont bien en dessous du seuil Argon2 : d'où l'avertissement « weak »
/// à l'ouverture. On remonte alors à 3 itérations × 64 MiB (1,5 × le seuil).
fn harden_kdf(config: &mut DatabaseConfig) {
    /// Seuil de faiblesse Argon2 : le produit par défaut de KeePass.
    const ARGON2_WEAK_WORK: u64 = 2 * 64 * 1024 * 1024; // 2 × 64 MiB
    /// Paramètres appliqués quand le KDF Argon2 est faible.
    const ARGON2_STRONG_ITERATIONS: u64 = 3;
    const ARGON2_STRONG_MEMORY: u64 = 64 * 1024 * 1024; // 64 MiB, en octets (spec KDBX4)
    /// Rounds AES-KDF par défaut de KeePass 2.55+.
    const AES_MIN_ROUNDS: u64 = 600_000;

    match &mut config.kdf_config {
        KdfConfig::Argon2 {
            iterations, memory, ..
        }
        | KdfConfig::Argon2id {
            iterations, memory, ..
        } => {
            if iterations.saturating_mul(*memory) < ARGON2_WEAK_WORK {
                *iterations = ARGON2_STRONG_ITERATIONS;
                *memory = ARGON2_STRONG_MEMORY;
            }
        }
        KdfConfig::Aes { rounds } if *rounds < AES_MIN_ROUNDS => {
            *rounds = AES_MIN_ROUNDS;
        }
        _ => {}
    }
}

fn apply_draft(entry: &mut keepass::db::EntryMut<'_>, draft: &EntryDraft) {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argon2_params(config: &DatabaseConfig) -> (u64, u64) {
        match &config.kdf_config {
            KdfConfig::Argon2 {
                iterations, memory, ..
            }
            | KdfConfig::Argon2id {
                iterations, memory, ..
            } => (*iterations, *memory),
            other => panic!("KDF inattendu : {other:?}"),
        }
    }

    #[test]
    fn default_crate_kdf_is_too_weak_for_keepass() {
        // Défaut de la crate keepass 0.18 : 50 itérations × 1 MiB, soit un
        // produit très en dessous du seuil KeePass (2 × 64 MiB).
        let config = DatabaseConfig::default();
        let (iterations, memory) = argon2_params(&config);
        assert!(iterations.saturating_mul(memory) < 2 * 64 * 1024 * 1024);
    }

    #[test]
    fn weak_argon2_is_hardened() {
        let mut config = DatabaseConfig::default(); // 50 × 1 MiB
        harden_kdf(&mut config);
        let (iterations, memory) = argon2_params(&config);
        assert_eq!(iterations, 3);
        assert_eq!(memory, 64 * 1024 * 1024);
        // Le produit dépasse désormais le seuil KeePass.
        assert!(iterations.saturating_mul(memory) >= 2 * 64 * 1024 * 1024);
    }

    #[test]
    fn strong_argon2_is_left_untouched() {
        let mut config = DatabaseConfig::default();
        // Paramètres déjà au-dessus du seuil (défaut KeePass : 2 × 64 MiB).
        if let KdfConfig::Argon2 {
            iterations, memory, ..
        } = &mut config.kdf_config
        {
            *iterations = 2;
            *memory = 64 * 1024 * 1024;
        }
        harden_kdf(&mut config);
        assert_eq!(argon2_params(&config), (2, 64 * 1024 * 1024));
    }

    #[test]
    fn weak_aes_kdf_is_bumped_to_keepass_default() {
        let mut config = DatabaseConfig::default();
        config.kdf_config = KdfConfig::Aes { rounds: 6_000 };
        harden_kdf(&mut config);
        assert!(matches!(config.kdf_config, KdfConfig::Aes { rounds: 600_000 }));

        // Déjà au-dessus du seuil → intact.
        config.kdf_config = KdfConfig::Aes { rounds: 800_000 };
        harden_kdf(&mut config);
        assert!(matches!(config.kdf_config, KdfConfig::Aes { rounds: 800_000 }));
    }

    #[test]
    fn create_writes_strong_kdf_to_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kdf.kdbx");

        // Création, puis réouverture depuis le disque : les paramètres
        // renforcés doivent avoir été écrits dans l'en-tête.
        Vault::create(&path, SecretString::new("master-pw".to_string())).unwrap();
        let vault = Vault::open(&path, SecretString::new("master-pw".to_string())).unwrap();
        let (iterations, memory) = argon2_params(&vault.db.config);
        assert_eq!(iterations, 3);
        assert_eq!(memory, 64 * 1024 * 1024);
    }

    #[test]
    fn save_upgrades_a_legacy_weak_vault() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.kdbx");
        let password = SecretString::new("master-pw".to_string());

        // Coffre « legacy » : écrit directement avec la crate, donc avec le
        // KDF faible par défaut (50 itérations × 1 MiB).
        {
            let db = Database::new();
            let mut file = File::create(&path).unwrap();
            db.save(&mut file, DatabaseKey::new().with_password("master-pw"))
                .unwrap();
        }
        let (before_i, before_m) = {
            let mut file = File::open(&path).unwrap();
            let db = Database::open(&mut file, DatabaseKey::new().with_password("master-pw"))
                .unwrap();
            argon2_params(&db.config)
        };
        assert_eq!((before_i, before_m), (50, 1024 * 1024));

        // Ouverture puis sauvegarde via Vault → le KDF doit être renforcé.
        let mut vault = Vault::open(&path, password.clone()).unwrap();
        vault.save().unwrap();

        let mut file = File::open(&path).unwrap();
        let db = Database::open(&mut file, DatabaseKey::new().with_password("master-pw")).unwrap();
        let (iterations, memory) = argon2_params(&db.config);
        assert_eq!((iterations, memory), (3, 64 * 1024 * 1024));
    }
}