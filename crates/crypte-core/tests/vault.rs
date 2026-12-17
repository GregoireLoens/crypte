//! Tests d'intégration du coffre : création, CRUD, recherche, réouverture.

use secrecy::SecretString;

use crypte_core::vault::{EntryDraft, Vault};

fn pw(s: &str) -> SecretString {
    SecretString::from(s.to_string())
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
fn groups_tree_counts_and_search() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("groups.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    vault.add_entry("Internet/GitHub", draft("GitHub")).unwrap();
    vault.add_entry("Internet/GitHub", draft("GitLab")).unwrap();
    vault
        .add_entry("Internet/Mail", draft("Boîte mail"))
        .unwrap();
    vault.add_entry("", draft("Racine")).unwrap();

    // Arbre en ordre préfixe, avec profondeurs et compteurs directs/totaux.
    let groups = vault.groups();
    let summary: Vec<(&str, usize, usize, usize)> = groups
        .iter()
        .map(|g| (g.path.as_str(), g.depth, g.entries, g.total_entries))
        .collect();
    assert_eq!(
        summary,
        [
            ("Internet", 0, 0, 3),
            ("Internet/GitHub", 1, 2, 2),
            ("Internet/Mail", 1, 1, 1),
        ]
    );

    // La recherche matche aussi le chemin du dossier.
    assert_eq!(vault.search("github").len(), 2); // titre + dossier des deux
    assert_eq!(vault.search("internet/mail").len(), 1);
    assert_eq!(vault.search("introuvable-xyz").len(), 0);
}

#[test]
fn rename_move_delete_groups_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tree.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    let uuid = vault.add_entry("Internet/GitHub", draft("GitHub")).unwrap();
    vault
        .add_entry("Internet/Mail", draft("Boîte mail"))
        .unwrap();

    // Renommage d'un dossier feuille.
    vault.rename_group("Internet/GitHub", "Code").unwrap();
    assert_eq!(vault.entry(uuid).unwrap().info.group, "Internet/Code");

    // Collision avec un sibling et nom invalide : refusés.
    assert!(vault.rename_group("Internet/Code", "mail").is_err());
    assert!(vault.rename_group("Internet/Code", "a/b").is_err());
    assert!(vault.rename_group("Internet/Code", "  ").is_err());

    // Déplacement d'entrée : le groupe cible est créé, le contenu suit.
    vault.move_entry(uuid, "Banque/Cartes").unwrap();
    let details = vault.entry(uuid).unwrap();
    assert_eq!(details.info.group, "Banque/Cartes");
    assert_eq!(details.password.as_deref(), Some("s3cr3t-!"));
    assert_eq!(details.info.username.as_deref(), Some("gloens"));

    // Groupe vide créé puis supprimé (avec son sous-groupe).
    vault.create_group("Vide/Sous-vide").unwrap();
    assert!(vault.groups().iter().any(|g| g.path == "Vide/Sous-vide"));
    vault.delete_group("Vide").unwrap();
    assert!(!vault.groups().iter().any(|g| g.path.starts_with("Vide")));
    assert!(vault.delete_group("").is_err());

    // Round-trip disque : l'arbre survit à la sauvegarde/réouverture.
    vault.save().unwrap();
    let reopened = Vault::open(&path, pw("master-pw")).unwrap();
    let groups = reopened.groups();
    let paths: Vec<&str> = groups.iter().map(|g| g.path.as_str()).collect();
    // Le dossier source vidé par le déplacement persiste (groupe vide conservé).
    assert_eq!(
        paths,
        [
            "Internet",
            "Internet/Code",
            "Internet/Mail",
            "Banque",
            "Banque/Cartes"
        ]
    );
    assert_eq!(reopened.entry(uuid).unwrap().info.group, "Banque/Cartes");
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
    assert!(vault.update_entry(missing, draft("x")).is_err());
}

#[test]
fn save_keeps_backup_of_previous_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("backup.kdbx");
    let bak = dir.path().join("backup.kdbx.bak");

    // Création : aucun fichier précédent → pas de backup.
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    assert!(!bak.exists());

    // Première réécriture : le backup contient la version vide.
    vault.add_entry("", draft("Avant")).unwrap();
    vault.save().unwrap();
    assert!(bak.exists());
    assert_eq!(
        Vault::open(&bak, pw("master-pw")).unwrap().entries().len(),
        0
    );

    // Seconde réécriture : le backup contient la version à 1 entrée.
    vault.add_entry("", draft("Après")).unwrap();
    vault.save().unwrap();
    assert_eq!(
        Vault::open(&bak, pw("master-pw")).unwrap().entries().len(),
        1
    );
    assert_eq!(
        Vault::open(&path, pw("master-pw")).unwrap().entries().len(),
        2
    );

    // La copie atomique ne laisse pas de `.bak.tmp` derrière elle.
    assert!(!dir.path().join("backup.kdbx.bak.tmp").exists());

    // Permissions propriétaire (0600) sur le coffre et son backup.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(&bak), 0o600);
    }
}

#[test]
fn save_failure_does_not_corrupt_existing_vault() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fragile.kdbx");
    let bak = dir.path().join("fragile.kdbx.bak");

    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    vault.add_entry("", draft("Avant")).unwrap();
    vault.save().unwrap();

    // Empêche l'écriture du backup : un dossier occupe le chemin `.bak`.
    std::fs::remove_file(&bak).unwrap();
    std::fs::create_dir(&bak).unwrap();

    vault.add_entry("", draft("Après")).unwrap();
    assert!(vault.save().is_err());

    // Le coffre d'origine est intact (il n'a pas été réécrit).
    let reopened = Vault::open(&path, pw("master-pw")).unwrap();
    assert_eq!(reopened.entries().len(), 1);
}

#[test]
fn create_invalid_credentials_leaves_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("vide.kdbx");

    // Crédentials invalides (aucun facteur) : refusé avant toute écriture.
    let res = Vault::create_with(&path, crypte_core::vault::Credentials::default());
    assert!(res.is_err());
    assert!(!path.exists());
}

#[test]
fn create_refuses_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("exists.kdbx");

    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    vault.add_entry("", draft("Original")).unwrap();
    vault.save().unwrap();
    drop(vault);

    // Création sur un fichier existant → refusée, fichier intact.
    let err = Vault::create(&path, pw("autre-pw"));
    assert!(matches!(err, Err(crypte_core::Error::AlreadyExists)));
    let reopened = Vault::open(&path, pw("master-pw")).unwrap();
    assert_eq!(reopened.entries().len(), 1);
}
