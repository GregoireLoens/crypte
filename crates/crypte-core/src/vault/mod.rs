//! Coffre KDBX : ouverture, création, sauvegarde atomique, CRUD d'entrées.
//!
//! Le mot de passe maître est conservé en `SecretString` (zéroïsé au drop)
//! car la crate `keepass` prend la `DatabaseKey` *by value* : il faut la
//! reconstruire à chaque sauvegarde. Les sous-modules regroupent les
//! responsabilités sans modifier les chemins publics historiques.

mod attachments;
mod backups;
mod convert;
mod credentials;
mod entries;
mod groups;
mod lookup;
mod model;
mod persistence;

pub use credentials::Credentials;
pub use model::{
    AttachmentInfo, BackupInfo, CustomField, EntryDetails, EntryDraft, EntryInfo, GroupInfo,
    HistoryItem, TotpStatus, Vault,
};

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::UNIX_EPOCH;

    use keepass::{
        config::{DatabaseConfig, KdfConfig},
        Database, DatabaseKey,
    };
    use secrecy::SecretString;

    use super::backups::utc_timestamp;
    use super::persistence::harden_kdf;
    use super::Vault;
    use crate::error::Error;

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
    fn utc_timestamp_is_stable_and_validates_snapshot_names() {
        use std::time::Duration;
        assert_eq!(utc_timestamp(UNIX_EPOCH), "1970-01-01-000000");
        assert_eq!(
            utc_timestamp(UNIX_EPOCH + Duration::from_secs(1_765_900_000)),
            "2025-12-16-154640"
        );
        assert_eq!(
            utc_timestamp(UNIX_EPOCH + Duration::from_secs(1_709_164_800)),
            "2024-02-29-000000"
        );
        assert_eq!(
            utc_timestamp(UNIX_EPOCH + Duration::from_secs(1_709_251_199)),
            "2024-02-29-235959"
        );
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
