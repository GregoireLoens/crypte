//! Coffre KDBX : ouverture, création, sauvegarde atomique, CRUD d'entrées.
//!
//! Le mot de passe maître est conservé en [`SecretString`] (zéroïsé au drop)
//! car la crate `keepass` prend la [`keepass::DatabaseKey`] *by value* : il
//! faut la reconstruire à chaque sauvegarde.
//!
//! Strategy d'accès par UUID : la crate stocke l'arbre dans des HashMap plates
//! avec des IDs. On localise d'abord `(GroupId, EntryId)` en lecture seule,
//! puis on mute via `db.group_mut(..).entry_mut(..)`.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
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
use crate::keyfile::KeyFile;

/// Clé maîtresse d'un coffre : mot de passe, fichier clé, ou les deux.
///
/// KeePass combine les facteurs présents ; un coffre protégé par fichier clé
/// seul s'ouvre avec `Credentials::default().with_keyfile(..)` (mot de passe
/// vide, qui n'entre pas dans la composition de la clé).
#[derive(Debug, Clone, Default)]
pub struct Credentials {
    password: Option<SecretString>,
    keyfile: Option<KeyFile>,
}

impl Credentials {
    /// Référence un mot de passe maître non vide.
    pub fn with_password(mut self, password: SecretString) -> Self {
        if !password.expose_secret().is_empty() {
            self.password = Some(password);
        }
        self
    }

    /// Ajoute un fichier clé (combiné au mot de passe s'il y en a un).
    pub fn with_keyfile(mut self, keyfile: KeyFile) -> Self {
        self.keyfile = Some(keyfile);
        self
    }

    /// Vrai si aucune clé n'est fournie (cas inutilisable).
    pub fn is_empty(&self) -> bool {
        self.password.is_none() && self.keyfile.is_none()
    }

    pub fn has_password(&self) -> bool {
        self.password.is_some()
    }

    pub fn keyfile(&self) -> Option<&KeyFile> {
        self.keyfile.as_ref()
    }

    /// Fichier clé sous forme de [`SecretString`] (copie), si présent.
    pub fn keyfile_secret(&self) -> Option<SecretString> {
        self.keyfile
            .as_ref()
            .map(|k| SecretString::from(String::from_utf8_lossy(k.as_bytes()).into_owned()))
    }

    /// Refuse des credentials vides avec un message exploitable par l'UI.
    fn validate(&self) -> Result<()> {
        if self.is_empty() {
            return Err(Error::InvalidCredentials(
                "mot de passe et/ou fichier clé requis".into(),
            ));
        }
        Ok(())
    }

    /// Reconstruit la [`DatabaseKey`] (by value côté crate) à chaque usage.
    fn to_database_key(&self) -> Result<DatabaseKey> {
        self.validate()?;
        let mut key = DatabaseKey::new();
        if let Some(password) = &self.password {
            key = key.with_password(password.expose_secret());
        }
        if let Some(keyfile) = &self.keyfile {
            key = key.with_keyfile(&mut keyfile.as_bytes())?;
        }
        Ok(key)
    }
}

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
}

/// Un coffre ouvert, prêt à être lu/modifié/sauvegardé.
pub struct Vault {
    db: Database,
    path: PathBuf,
    /// Clé maîtresse (mot de passe et/ou fichier clé) conservée car la crate
    /// prend la `DatabaseKey` *by value* : il faut la reconstruire à chaque
    /// sauvegarde.
    credentials: Credentials,
    dirty: bool,
}

impl Vault {
    /// Ouvre un coffre `.kdbx` existant avec un mot de passe maître seul.
    pub fn open(path: impl AsRef<Path>, password: SecretString) -> Result<Self> {
        Self::open_with(path, Credentials::default().with_password(password))
    }

    /// Ouvre un coffre `.kdbx` existant avec mot de passe et/ou fichier clé.
    pub fn open_with(path: impl AsRef<Path>, credentials: Credentials) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let key = credentials.to_database_key()?;
        // Validation défensive de l'en-tête (accès bornés + limites KDF) avant
        // de confier le fichier au parseur de la crate `keepass`.
        let data = std::fs::read(&path)?;
        crate::kdbx_guard::validate_header(&data)?;
        let db = Database::parse(&data, key)?;
        Ok(Self {
            db,
            path,
            credentials,
            dirty: false,
        })
    }

    /// Crée un coffre neuf (KDBX 4.1, Argon2 renforcé) et l'écrit sur disque,
    /// protégé par un mot de passe maître.
    pub fn create(path: impl AsRef<Path>, password: SecretString) -> Result<Self> {
        Self::create_with(path, Credentials::default().with_password(password))
    }

    /// Crée un coffre neuf protégé par mot de passe et/ou fichier clé.
    ///
    /// Refuse d'écraser un fichier existant : la création est réservée aux
    /// coffres neufs (un coffre existant s'ouvre, il ne se recrée pas).
    pub fn create_with(path: impl AsRef<Path>, credentials: Credentials) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        credentials.validate()?;
        // Réservation atomique du chemin (`create_new`) : pas de fenêtre
        // TOCTOU entre une vérification `exists()` et le renommage final.
        // Un fichier (ou dossier) déjà présent est refusé sans être touché.
        match open_private(&path, true) {
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                return Err(Error::AlreadyExists);
            }
            Err(e) => return Err(e.into()),
        }
        let mut vault = Self {
            db: Database::new(),
            path,
            credentials,
            dirty: true,
        };
        if let Err(e) = vault.write_atomic(false) {
            // Ne pas laisser le fichier de réservation vide derrière soi.
            let _ = std::fs::remove_file(&vault.path);
            return Err(e);
        }
        Ok(vault)
    }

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

    /// Aligne la version du format avant sauvegarde.
    ///
    /// `Database::upgrade` ne gère que KDBX 4.0 → 4.1. Un coffre KDBX 3.x
    /// (créé par KeePassXC CLI ou une ancienne version de KeePass) est lu sans
    /// perte par la crate ; son modèle interne est compatible avec l'écriture
    /// KDBX 4.1, on réaligne donc la version cible avant `upgrade()`.
    fn upgrade_format(&mut self) -> Result<()> {
        if matches!(self.db.config.version, keepass::DatabaseVersion::KDB3(_)) {
            self.db.config.version = keepass::CURRENT_TARGET_DATABASE_VERSION;
        }
        self.db.upgrade()?;
        Ok(())
    }

    /// Sauvegarde atomique : l'ancienne version est d'abord copiée en
    /// `.bak`, puis l'écriture se fait dans un temporaire suivi de `rename`.
    ///
    /// La crate `keepass` n'écrit que du KDBX 4.1 → `upgrade()` d'abord.
    /// Les paramètres KDF sont aussi renforcés s'ils sont trop faibles
    /// (voir [`harden_kdf`]) : les coffres créés par les anciennes versions
    /// sont donc corrigés à la première réécriture.
    pub fn save(&mut self) -> Result<()> {
        self.write_atomic(true)
    }

    /// Écriture atomique du coffre ; `keep_backup` conserve la version
    /// précédente en `.bak` (désactivé lors de la création initiale).
    fn write_atomic(&mut self, keep_backup: bool) -> Result<()> {
        harden_kdf(&mut self.db.config);
        // La clé est reconstruite *avant* d'écrire quoi que ce soit : un
        // fichier clé devenu illisible ne doit pas laisser un `.tmp` orphelin.
        let key = self.credentials.to_database_key()?;
        // L'ancienne version est conservée en `.bak` avant d'écraser le
        // coffre : en cas de corruption, la version précédente reste
        // récupérable.
        if keep_backup && self.path.exists() {
            self.write_backup()?;
        }
        // Les formats KDBX 4.0 et 3.x sont réécrits en KDBX 4.1 (la crate ne
        // sait pas convertir 3.x directement, voir `upgrade_format`).
        self.upgrade_format()?;
        let tmp = self.sibling(".tmp");
        {
            let mut file = open_private(&tmp, false)?;
            self.db.save(&mut file, key)?;
            file.flush()?;
            file.sync_all()?;
        }
        std::fs::rename(&tmp, &self.path)?;
        self.dirty = false;
        Ok(())
    }

    /// Copie atomique de la version précédente en `.bak` : écriture dans
    /// `.bak.tmp` puis `rename`, permissions propriétaire (0600) sur Unix.
    fn write_backup(&self) -> Result<()> {
        let bak_tmp = self.sibling(".bak.tmp");
        let bak = self.sibling(".bak");
        std::fs::copy(&self.path, &bak_tmp)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&bak_tmp, std::fs::Permissions::from_mode(0o600))?;
        }
        std::fs::rename(&bak_tmp, &bak)?;
        Ok(())
    }

    /// Chemin voisin du coffre avec un suffixe donné (`.tmp`, `.bak`…).
    fn sibling(&self, suffix: &str) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(suffix);
        self.path.with_file_name(name)
    }

    // -- Lecture ---------------------------------------------------------------

    /// Toutes les entrées du coffre, aplaties (ordre du disque).
    pub fn entries(&self) -> Vec<EntryInfo> {
        let mut out = Vec::new();
        Self::collect(&self.db.root(), "", None, &mut out);
        out
    }

    /// Tous les groupes du coffre en ordre préfixe (parent avant enfants),
    /// profondeurs et compteurs inclus — y compris les groupes vides,
    /// pour reconstruire l'arborescence côté UI.
    pub fn groups(&self) -> Vec<GroupInfo> {
        let mut out = Vec::new();
        for sub in self.db.root().groups() {
            Self::collect_groups(&sub, "", 0, &mut out);
        }
        out
    }

    fn collect_groups(
        group: &keepass::db::GroupRef<'_>,
        prefix: &str,
        depth: usize,
        out: &mut Vec<GroupInfo>,
    ) {
        let path = Self::join(prefix, &group.name);
        out.push(GroupInfo {
            name: group.name.clone(),
            path: path.clone(),
            depth,
            entries: group.entries().count(),
            total_entries: Self::count_entries(group),
        });
        for sub in group.groups() {
            Self::collect_groups(&sub, &path, depth + 1, out);
        }
    }

    fn count_entries(group: &keepass::db::GroupRef<'_>) -> usize {
        group.entries().count()
            + group
                .groups()
                .map(|sub| Self::count_entries(&sub))
                .sum::<usize>()
    }

    /// Recherche insensible à la casse sur titre, utilisateur, URL, notes
    /// et chemin du groupe parent.
    pub fn search(&self, query: &str) -> Vec<EntryInfo> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return self.entries();
        }
        let mut out = Vec::new();
        Self::collect(&self.db.root(), "", Some(&q), &mut out);
        out
    }

    /// Détails d'une entrée par UUID (mot de passe et notes inclus).
    pub fn entry(&self, uuid: Uuid) -> Result<EntryDetails> {
        let (gid, eid) = Self::locate(&self.db, uuid).ok_or(Error::EntryNotFound(uuid))?;
        let group = self
            .db
            .group(gid)
            .ok_or(Error::GroupNotFound(gid.to_string()))?;
        let entry_ref = group.entry(eid).ok_or(Error::EntryNotFound(uuid))?;
        let info = Self::entry_info(&entry_ref, &self.group_path(group.id()));
        Ok(EntryDetails {
            info,
            password: entry_ref.get_password().map(str::to_string),
            notes: entry_ref.get(fields::NOTES).map(str::to_string),
        })
    }

    /// Collecte les entrées aplaties ; `query = Some(q)` (déjà en minuscules)
    /// ne garde que celles dont titre, utilisateur, URL, notes ou chemin du
    /// groupe contiennent `q`.
    fn collect(
        group: &keepass::db::GroupRef<'_>,
        prefix: &str,
        query: Option<&str>,
        out: &mut Vec<EntryInfo>,
    ) {
        // La racine (parent absent) a un chemin vide, quel que soit son nom interne.
        let path = if group.parent().is_none() {
            prefix.to_string()
        } else {
            Self::join(prefix, &group.name)
        };
        for entry in group.entries() {
            let matches = match query {
                None => true,
                Some(q) => {
                    path.to_lowercase().contains(q)
                        || [
                            entry.get_title().unwrap_or(""),
                            entry.get_username().unwrap_or(""),
                            entry.get_url().unwrap_or(""),
                            entry.get(fields::NOTES).unwrap_or(""),
                        ]
                        .iter()
                        .any(|v| v.to_lowercase().contains(q))
                }
            };
            if matches {
                out.push(Self::entry_info(&entry, &path));
            }
        }
        for sub in group.groups() {
            Self::collect(&sub, &path, query, out);
        }
    }

    fn entry_info(entry: &keepass::db::EntryRef<'_>, group_path: &str) -> EntryInfo {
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

    /// Crée le groupe `path` (`A/B/C`, segments créés si absents).
    /// Le chemin doit être non vide (la racine n'est pas un groupe créable).
    pub fn create_group(&mut self, path: &str) -> Result<()> {
        if path.split('/').all(|s| s.trim().is_empty()) {
            return Err(Error::InvalidGroupOperation("chemin de groupe vide".into()));
        }
        self.ensure_group(path)?;
        self.dirty = true;
        Ok(())
    }

    /// Renomme le groupe `path` (dernier segment remplacé par `new_name`).
    /// Refuse la racine, un nom vide ou contenant `/`, et les collisions
    /// avec un dossier sibling (les chemins doivent rester non ambigus).
    pub fn rename_group(&mut self, path: &str, new_name: &str) -> Result<()> {
        let name = new_name.trim();
        if name.is_empty() || name.contains('/') {
            return Err(Error::InvalidGroupOperation(
                "nom de groupe vide ou contenant « / »".into(),
            ));
        }
        let gid = self
            .find_group(path)
            .filter(|id| *id != self.db.root().id())
            .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
        let parent_id = {
            let g = self
                .db
                .group(gid)
                .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
            g.parent().map(|p| p.id())
        }
        .ok_or_else(|| Error::InvalidGroupOperation("racine non renommable".into()))?;
        let parent = self
            .db
            .group(parent_id)
            .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
        let collision = parent.groups().any(|sibling| {
            sibling.id() != gid && sibling.name.to_lowercase() == name.to_lowercase()
        });
        if collision {
            return Err(Error::InvalidGroupOperation(format!(
                "un dossier « {name} » existe déjà ici"
            )));
        }
        let mut group = self
            .db
            .group_mut(gid)
            .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
        group.name = name.to_string();
        self.dirty = true;
        Ok(())
    }

    /// Supprime le groupe `path` et tout son contenu (sous-groupes et
    /// entrées incluses). La racine ne peut pas être supprimée.
    pub fn delete_group(&mut self, path: &str) -> Result<()> {
        let gid = self
            .find_group(path)
            .filter(|id| *id != self.db.root().id())
            .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
        let group = self
            .db
            .group_mut(gid)
            .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
        group.remove();
        self.dirty = true;
        Ok(())
    }

    /// Déplace une entrée vers le groupe `target_path` (créé si absent,
    /// `""` = racine). Le déplacement est fait par la crate sur le nœud
    /// existant : historique, pièces jointes et champs custom sont conservés.
    pub fn move_entry(&mut self, uuid: Uuid, target_path: &str) -> Result<()> {
        let (gid, eid) = Self::locate(&self.db, uuid).ok_or(Error::EntryNotFound(uuid))?;
        let target = self.ensure_group(target_path)?;
        if target == gid {
            return Ok(());
        }
        let mut group = self
            .db
            .group_mut(gid)
            .ok_or(Error::GroupNotFound(gid.to_string()))?;
        let mut entry = group.entry_mut(eid).ok_or(Error::EntryNotFound(uuid))?;
        entry.move_to(target)?;
        self.dirty = true;
        Ok(())
    }

    /// Enfant de `parent` nommé `name` (comparaison insensible à la casse).
    fn child_group(
        db: &Database,
        parent: keepass::db::GroupId,
        name: &str,
    ) -> Option<keepass::db::GroupId> {
        db.group(parent)?
            .groups()
            .find(|g| g.name.to_lowercase() == name.trim().to_lowercase())
            .map(|g| g.id())
    }

    /// ID du groupe `path` (`A/B/C`, insensible à la casse), `""` = racine.
    fn find_group(&self, path: &str) -> Option<keepass::db::GroupId> {
        let mut current = self.db.root().id();
        for part in path.split('/').filter(|s| !s.trim().is_empty()) {
            current = Self::child_group(&self.db, current, part)?;
        }
        Some(current)
    }

    /// Retourne l'ID du groupe `path` (`A/B/C`, insensible à la casse),
    /// en créant les groupes manquants. `""` = racine.
    fn ensure_group(&mut self, path: &str) -> Result<keepass::db::GroupId> {
        let mut current = self.db.root().id();
        for part in path.split('/').filter(|s| !s.trim().is_empty()) {
            let part = part.trim();
            let existing = Self::child_group(&self.db, current, part);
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

/// Ouvre un fichier en écriture avec permissions propriétaire (0600) sur Unix.
///
/// `create_new` réserve un chemin neuf de façon atomique ; sinon le fichier
/// est créé/tronqué et ses permissions réalignées sur 0600 (cas d'un `.tmp`
/// résiduel après un crash).
fn open_private(path: &Path, create_new: bool) -> io::Result<File> {
    let mut opts = OpenOptions::new();
    opts.write(true);
    if create_new {
        opts.create_new(true);
    } else {
        opts.create(true).truncate(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let file = opts.open(path)?;
    #[cfg(unix)]
    if !create_new {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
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
        assert!(matches!(
            config.kdf_config,
            KdfConfig::Aes { rounds: 600_000 }
        ));

        // Déjà au-dessus du seuil → intact.
        config.kdf_config = KdfConfig::Aes { rounds: 800_000 };
        harden_kdf(&mut config);
        assert!(matches!(
            config.kdf_config,
            KdfConfig::Aes { rounds: 800_000 }
        ));
    }

    #[test]
    fn create_writes_strong_kdf_to_disk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kdf.kdbx");

        // Création, puis réouverture depuis le disque : les paramètres
        // renforcés doivent avoir été écrits dans l'en-tête.
        Vault::create(&path, SecretString::from("master-pw".to_string())).unwrap();
        let vault = Vault::open(&path, SecretString::from("master-pw".to_string())).unwrap();
        let (iterations, memory) = argon2_params(&vault.db.config);
        assert_eq!(iterations, 3);
        assert_eq!(memory, 64 * 1024 * 1024);
    }

    #[test]
    fn save_upgrades_a_legacy_weak_vault() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.kdbx");
        let password = SecretString::from("master-pw".to_string());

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
            let db =
                Database::open(&mut file, DatabaseKey::new().with_password("master-pw")).unwrap();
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

    #[test]
    fn wrong_key_gets_an_actionable_french_message() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wrong-key.kdbx");
        Vault::create(&path, SecretString::from("master-pw".to_string())).unwrap();

        // Mauvais mot de passe : message français actionnable, pas
        // « Incorrect key » (anglais, technique) remonté par la crate.
        let err = match Vault::open(&path, SecretString::from("wrong-pw".to_string())) {
            Ok(_) => panic!("un coffre a été ouvert avec un mauvais mot de passe"),
            Err(e) => e,
        };
        assert!(
            matches!(err, Error::WrongKey),
            "erreur inattendue : {err:?}"
        );
        assert!(err.to_string().contains("vérifiez les deux facteurs"));
    }
}
