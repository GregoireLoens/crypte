use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use keepass::{
    config::{DatabaseConfig, KdfConfig},
    Database, DatabaseKey,
};
use secrecy::SecretString;

use crate::error::atomic::{self, WriteMode};
use crate::error::{Error, Result};

use super::credentials::Credentials;
use super::model::Vault;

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
        let mut vault = Self {
            db: Database::new(),
            path,
            credentials,
            dirty: true,
        };
        harden_kdf(&mut vault.db.config);
        let key = vault.credentials.to_database_key()?;
        vault.upgrade_format()?;
        // `CreateNew` publie par rename sans remplacement (ou lien physique en
        // repli) : aucun fichier vide n'est réservé et un chemin existant, même
        // apparu concurremment, n'est jamais écrasé.
        match vault.write_database(key, WriteMode::CreateNew) {
            Ok(()) => {
                vault.dirty = false;
                Ok(vault)
            }
            Err(Error::Io(error)) if error.kind() == io::ErrorKind::AlreadyExists => {
                Err(Error::AlreadyExists)
            }
            Err(error) => Err(error),
        }
    }

    /// Change les facteurs de protection du coffre (mot de passe et/ou fichier clé).
    ///
    /// Réécrit atomiquement le coffre avec la nouvelle clé, puis tente de
    /// supprimer le `.bak` roulant et les instantanés horodatés. Ces suppressions
    /// post-commit sont best-effort : leurs erreurs sont ignorées, sans rollback.
    pub fn rekey(&mut self, new_credentials: Credentials) -> Result<()> {
        self.rekey_with_options(new_credentials, true)
    }

    /// Variante de [`rekey`] contrôlant le sort des instantanés horodatés.
    ///
    /// La suppression du `.bak` roulant (lié à l'ancien facteur) est tentée en
    /// best-effort après le commit. Si `delete_snapshots` est faux, les instantanés
    /// horodatés sont conservés
    /// tels quels (avertissement UI : ils restent ouvrables avec l'ancien
    /// facteur et ne seront pas restaurables avec le nouveau).
    pub fn rekey_with_options(
        &mut self,
        new_credentials: Credentials,
        delete_snapshots: bool,
    ) -> Result<()> {
        new_credentials.validate()?;
        let key = new_credentials.to_database_key()?;
        harden_kdf(&mut self.db.config);
        self.upgrade_format()?;
        self.write_database(key, WriteMode::Replace)?;
        self.credentials = new_credentials;
        self.dirty = false;
        // Post-commit historique, volontairement best-effort : un échec de
        // suppression ne provoque ni erreur tardive ni faux rollback du rekey.
        // Les anciens noms fixes ne sont plus supprimés aveuglément : ils peuvent
        // appartenir à une autre opération ou à un fichier préexistant.
        let _ = std::fs::remove_file(self.sibling(".bak"));
        if delete_snapshots {
            // Le listage reste lui aussi best-effort après le commit : propager
            // une erreur ici créerait un échec tardif sans aucun rollback possible.
            if let Ok(backups) = self.try_list_backups() {
                for backup in backups {
                    if let Ok(path) = self.backup_path(&backup.name) {
                        let _ = std::fs::remove_file(path);
                    }
                }
            }
        }
        Ok(())
    }

    /// Remplace le coffre par le contenu d'un fichier `.bak` donné, après
    /// validation et instantané de sécurité de l'état courant.
    pub(super) fn restore_from_path(&mut self, source: &Path) -> Result<()> {
        let data = match std::fs::read(source) {
            Ok(d) => d,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(Error::NoBackup),
            Err(e) => return Err(e.into()),
        };
        crate::kdbx_guard::validate_header(&data)?;
        let key = self.credentials.to_database_key()?;
        let db = Database::parse(&data, key)?;
        // Instantané de sécurité de l'état courant avant remplacement.
        if self.path.is_file() {
            let _ = self.copy_current_to_snapshot()?;
        }
        atomic::write(&self.path, WriteMode::Replace, |file| -> Result<()> {
            file.write_all(&data)?;
            Ok(())
        })?;
        self.db = db;
        self.dirty = false;
        Ok(())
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
        self.write_atomic()
    }

    /// Écriture atomique du coffre, avec conservation de la version précédente
    /// en `.bak` avant le remplacement.
    fn write_atomic(&mut self) -> Result<()> {
        harden_kdf(&mut self.db.config);
        // La clé est reconstruite avant la création du temporaire : un échec de
        // dérivation ne laisse donc aucun fichier temporaire.
        let key = self.credentials.to_database_key()?;
        // L'ancienne version est conservée en `.bak` avant d'écraser le
        // coffre : en cas de corruption, la version précédente reste
        // récupérable.
        if self.path.exists() {
            self.write_backup()?;
        }
        // Les formats KDBX 4.0 et 3.x sont réécrits en KDBX 4.1 (la crate ne
        // sait pas convertir 3.x directement, voir `upgrade_format`).
        self.upgrade_format()?;
        self.write_database(key, WriteMode::Replace)?;
        self.dirty = false;
        Ok(())
    }

    /// Sérialise la base dans le temporaire privé ; flush, sync et métadonnées
    /// sont assurés par la primitive avant son unique point de publication.
    fn write_database(&self, key: DatabaseKey, mode: WriteMode) -> Result<()> {
        atomic::write(&self.path, mode, |file| -> Result<()> {
            self.db.save(file, key)?;
            Ok(())
        })
        .map(|_| ())
    }

    /// Copie atomique de la version précédente en `.bak` dans un temporaire
    /// unique déjà en `0600`, puis flush, sync et rename. Si le coffre principal
    /// échoue ensuite, ce `.bak` déjà publié n'est pas supprimé rétroactivement.
    fn write_backup(&self) -> Result<()> {
        let mut source = File::open(&self.path)?;
        let bak = self.sibling(".bak");
        atomic::write(&bak, WriteMode::Replace, |destination| -> Result<()> {
            std::io::copy(&mut source, destination)?;
            Ok(())
        })?;
        Ok(())
    }

    /// Chemin voisin du coffre avec un suffixe donné (par exemple `.bak`).
    pub(super) fn sibling(&self, suffix: &str) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(suffix);
        self.path.with_file_name(name)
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
pub(super) fn harden_kdf(config: &mut DatabaseConfig) {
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
