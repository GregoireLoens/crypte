//! Tests d'intégration du coffre : création, CRUD, recherche, réouverture.

use secrecy::SecretString;

use crypte_core::vault::{EntryDraft, Vault};

fn pw(s: &str) -> SecretString {
    SecretString::new(s.to_string())
}

fn draft(title: &str) -> EntryDraft {
    EntryDraft {
        title: title.to_string(),
        username: Some("gloens".to_string()),
        password: Some("s3cr3t-!".to_string()),
        url: Some("https://example.com".to_string()),
        notes: Some("note de test".to_string()),
        ..Default::default()
    }
}

#[test]
fn create_save_reopen_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("coffre.kdbx");

    // Création + ajout d'entrées dans des groupes imbriqués.
    let uuid = {
        let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
        let u1 = vault.add_entry("Internet/GitHub", draft("GitHub")).unwrap();
        let u2 = vault.add_entry("", draft("Racine")).unwrap();
        assert_ne!(u1, u2);
        vault.save().unwrap();
        u1
    };

    assert!(path.exists());

    // Réouverture et vérifications.
    let vault = Vault::open(&path, pw("master-pw")).unwrap();
    assert!(!vault.is_dirty());
    assert_eq!(vault.entries().len(), 2);

    let details = vault.entry(uuid).unwrap();
    assert_eq!(details.info.title, "GitHub");
    assert_eq!(details.info.group, "Internet/GitHub");
    assert_eq!(details.info.username.as_deref(), Some("gloens"));
    assert_eq!(details.password.as_deref(), Some("s3cr3t-!"));
    assert_eq!(details.notes.as_deref(), Some("note de test"));

    // Mauvais mot de passe maître → erreur KDBX.
    let bad = Vault::open(&path, pw("mauvais"));
    assert!(bad.is_err());
}

#[test]
fn search_matches_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("search.kdbx");

    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    vault.add_entry("", draft("GitHub")).unwrap();
    vault.add_entry("", draft("Forgejo")).unwrap();
    vault.save().unwrap();

    assert_eq!(vault.search("git").len(), 1);
    assert_eq!(vault.search("GITHUB").len(), 1); // insensible à la casse
    assert_eq!(vault.search("example.com").len(), 2); // URL
    assert_eq!(vault.search("note").len(), 2); // notes
    assert_eq!(vault.search("").len(), 2); // vide = tout
    assert_eq!(vault.search("rien").len(), 0);
}

#[test]
fn update_and_delete() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("crud.kdbx");

    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    let uuid = vault.add_entry("", draft("Titre initial")).unwrap();
    assert!(vault.is_dirty());

    // Update partiel : seul le titre change, le mot de passe est intact.
    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "Titre modifié".to_string(),
                ..Default::default()
            },
        )
        .unwrap();
    let details = vault.entry(uuid).unwrap();
    assert_eq!(details.info.title, "Titre modifié");
    assert_eq!(details.password.as_deref(), Some("s3cr3t-!"));

    // Delete.
    vault.delete_entry(uuid).unwrap();
    assert!(vault.entry(uuid).is_err());
    assert_eq!(vault.entries().len(), 0);

    // Pas de fichier temporaire orphelin après sauvegarde.
    vault.save().unwrap();
    let tmp = dir.path().join("crud.kdbx.tmp");
    assert!(!tmp.exists());
}

#[test]
fn entry_not_found() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("empty.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    let missing = uuid::Uuid::new_v4();
    assert!(matches!(
        vault.entry(missing),
        Err(crypte_core::Error::EntryNotFound(_))
    ));
    assert!(vault.delete_entry(missing).is_err());
    assert!(vault
        .update_entry(missing, draft("x"))
        .is_err());
}