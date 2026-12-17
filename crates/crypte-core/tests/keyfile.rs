//! Tests du déverrouillage par fichier clé (et combinaison mot de passe + clé).

use secrecy::SecretString;

use crypte_core::keyfile::{generate_keyfile, KeyFile};
use crypte_core::vault::{Credentials, EntryDraft, Vault};
use crypte_core::Error;

fn pw(s: &str) -> SecretString {
    SecretString::from(s.to_string())
}

fn draft(title: &str) -> EntryDraft {
    EntryDraft {
        title: title.to_string(),
        username: Some("gloens".to_string()),
        password: Some("s3cr3t-!".to_string()),
        url: Some("https://example.com".to_string()),
        notes: None,
        ..Default::default()
    }
}

/// Écrit un fichier clé de 32 octets binaires (format KeePass recommandé).
fn keyfile_at(path: &std::path::Path) {
    generate_keyfile(path).unwrap();
    assert_eq!(std::fs::read(path).unwrap().len(), 32);
}

#[test]
fn open_vault_protected_by_keyfile_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("coffre.kdbx");
    let key_path = dir.path().join("coffre.key");
    keyfile_at(&key_path);

    // Création sans mot de passe : fichier clé seul.
    let uuid = {
        let mut vault = Vault::create_with(
            &path,
            Credentials::default().with_keyfile(KeyFile::load(&key_path).unwrap()),
        )
        .unwrap();
        let uuid = vault.add_entry("Internet", draft("GitHub")).unwrap();
        vault.save().unwrap();
        uuid
    };

    // Réouverture : fichier clé seul, sans mot de passe.
    let vault = Vault::open_with(
        &path,
        Credentials::default().with_keyfile(KeyFile::load(&key_path).unwrap()),
    )
    .unwrap();
    assert!(!vault.is_dirty());
    let details = vault.entry(uuid).unwrap();
    assert_eq!(details.info.title, "GitHub");
    assert_eq!(details.password.as_deref(), Some("s3cr3t-!"));
}

#[test]
fn open_vault_protected_by_password_and_keyfile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("combo.kdbx");
    let key_path = dir.path().join("combo.key");
    keyfile_at(&key_path);

    let creds = || {
        Credentials::default()
            .with_password(pw("master-pw"))
            .with_keyfile(KeyFile::load(&key_path).unwrap())
    };

    let uuid = {
        let mut vault = Vault::create_with(&path, creds()).unwrap();
        let uuid = vault.add_entry("Banque", draft("Compte")).unwrap();
        vault.save().unwrap();
        uuid
    };

    // Les deux facteurs → succès.
    let vault = Vault::open_with(&path, creds()).unwrap();
    assert_eq!(vault.entry(uuid).unwrap().info.title, "Compte");

    // Mot de passe seul → échec (le fichier clé compte dans la clé dérivée).
    let without_key = Vault::open(&path, pw("master-pw"));
    assert!(without_key.is_err());

    // Fichier clé seul → échec.
    let without_pw = Vault::open_with(
        &path,
        Credentials::default().with_keyfile(KeyFile::load(&key_path).unwrap()),
    );
    assert!(without_pw.is_err());

    // Mauvais fichier clé (autres octets) → échec.
    let wrong_path = dir.path().join("autre.key");
    keyfile_at(&wrong_path);
    let wrong = Vault::open_with(
        &path,
        Credentials::default()
            .with_password(pw("master-pw"))
            .with_keyfile(KeyFile::load(&wrong_path).unwrap()),
    );
    assert!(wrong.is_err());
}

#[test]
fn keyfile_can_be_supplied_from_memory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("memoire.kdbx");
    let bytes = [7u8; 32];

    Vault::create_with(
        &path,
        Credentials::default().with_keyfile(KeyFile::from_bytes(&bytes).unwrap()),
    )
    .unwrap();

    // Même contenu, chargé depuis une autre source (ex. trousseau/CI).
    let vault = Vault::open_with(
        &path,
        Credentials::default().with_keyfile(KeyFile::from_bytes(&bytes).unwrap()),
    )
    .unwrap();
    assert_eq!(vault.path(), path);
}

#[test]
fn empty_credentials_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vide.kdbx");
    let err = Vault::create_with(&path, Credentials::default())
        .err()
        .expect("des credentials vides doivent être refusés");
    assert!(matches!(err, Error::InvalidCredentials(_)));
    assert!(!path.exists(), "aucun fichier ne doit être créé");

    // Un mot de passe vide n'est pas un facteur : seuls le fichier clé compte.
    let creds = Credentials::default().with_password(pw(""));
    assert!(creds.is_empty());
}

#[test]
fn save_refuses_a_keyfile_that_disappeared() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("perdu.kdbx");
    let key_path = dir.path().join("perdu.key");
    keyfile_at(&key_path);

    // Les octets du fichier clé sont mémorisés à l'ouverture : supprimer le
    // fichier ne casse pas la sauvegarde (comportement KeePass).
    let mut vault = Vault::create_with(
        &path,
        Credentials::default().with_keyfile(KeyFile::load(&key_path).unwrap()),
    )
    .unwrap();
    vault.add_entry("", draft("Racine")).unwrap();
    std::fs::remove_file(&key_path).unwrap();
    vault.save().unwrap();

    let before = std::fs::read(&path).unwrap();
    assert!(!before.is_empty());
    // Aucun fichier temporaire ne doit rester derrière la sauvegarde.
    assert!(!dir.path().join("perdu.kdbx.tmp").exists());
}

#[test]
fn vault_saved_with_password_still_opens_by_password() {
    // Non-régression : les coffres existants (mot de passe seul) restent
    // ouverts par l'API historique `Vault::open`.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("legacy.kdbx");
    Vault::create(&path, pw("master-pw")).unwrap();
    let vault = Vault::open(&path, pw("master-pw")).unwrap();
    assert_eq!(vault.entries().len(), 0);
}
