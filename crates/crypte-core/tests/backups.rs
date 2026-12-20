//! Tests des sauvegardes `.bak` horodatées : création, liste, restauration,
//! suppression, interaction avec le rekey et permissions propriétaire.

use std::fs;

use secrecy::SecretString;

use crypte_core::vault::{Credentials, EntryDraft, Vault};
use crypte_core::Error;

fn pw(s: &str) -> SecretString {
    SecretString::from(s.to_string())
}

fn title_draft(title: &str) -> EntryDraft {
    EntryDraft {
        title: title.to_string(),
        username: Some("alice".into()),
        password: Some("secret-123".into()),
        url: Some("https://example.com".into()),
        ..Default::default()
    }
}

fn titles(vault: &Vault) -> Vec<String> {
    vault.entries().into_iter().map(|e| e.title).collect()
}

#[test]
fn try_list_backups_returns_empty_for_readable_or_missing_directory() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("coffres");
    let path = parent.join("coffre.kdbx");
    fs::create_dir(&parent).unwrap();
    let vault = Vault::create(&path, pw("master-pw")).unwrap();

    // Le répertoire est lisible et contient le coffre, mais aucun instantané.
    assert!(matches!(
        vault.try_list_backups(),
        Ok(backups) if backups.is_empty()
    ));

    // Seul NotFound sur ce chemin optionnel peut encore signifier une absence.
    fs::remove_file(&path).unwrap();
    fs::remove_dir(&parent).unwrap();
    assert!(matches!(
        vault.try_list_backups(),
        Ok(backups) if backups.is_empty()
    ));
}

#[test]
#[allow(deprecated)]
fn read_dir_failure_is_an_error_while_deprecated_list_backups_stays_lossy() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("coffres");
    let path = parent.join("coffre.kdbx");
    fs::create_dir(&parent).unwrap();
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    let snapshot = vault.create_backup().unwrap();

    // L'ancienne API reste utilisable par les consommateurs externes.
    assert_eq!(vault.list_backups().len(), 1);

    fs::remove_file(path.with_file_name(&snapshot.name)).unwrap();
    fs::remove_file(&path).unwrap();
    fs::remove_dir(&parent).unwrap();
    fs::write(&parent, b"parent file").unwrap();

    match vault.try_list_backups() {
        Err(Error::Io(error)) => {
            assert_ne!(error.kind(), std::io::ErrorKind::NotFound);
        }
        Err(error) => panic!("erreur inattendue : {error:?}"),
        Ok(backups) => panic!("échec de read_dir converti en liste : {backups:?}"),
    }
    // Compatibilité historique : le wrapper déprécié masque toujours l'erreur.
    assert!(vault.list_backups().is_empty());
}

#[test]
fn create_list_and_restore_timestamped_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("coffre.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();

    // Un coffre neuf sans sauvegarde.
    assert!(vault.try_list_backups().unwrap().is_empty());

    let uuid = vault.add_entry("", title_draft("Version 1")).unwrap();
    vault.save().unwrap();

    // Créer deux instantanés successifs (noms uniques, voisins du coffre).
    let first = vault.create_backup().unwrap();
    let second = vault.create_backup().unwrap();
    assert_ne!(first.name, second.name);
    assert!(first.name.starts_with("coffre.kdbx."));
    assert!(first.name.ends_with(".bak"));
    assert!(path.with_file_name(&first.name).is_file());
    assert_eq!(first.size_bytes, fs::metadata(&path).unwrap().len());

    let listed = vault.try_list_backups().unwrap();
    assert_eq!(listed.len(), 2);
    assert!(listed.iter().any(|b| b.name == first.name));
    assert!(listed.iter().any(|b| b.name == second.name));
    // Tri du plus récent au plus ancien (les noms horodatés se comparent bien).
    assert!(listed[0].name >= listed[1].name);
    // Le .bak roulant n'apparaît pas dans les instantanés.
    assert!(listed.iter().all(|b| b.name != "coffre.kdbx.bak"));

    // Nouvelle version enregistrée puis restauration du premier instantané.
    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "Version 2".into(),
                ..Default::default()
            },
        )
        .unwrap();
    vault.save().unwrap();
    assert_eq!(titles(&vault), ["Version 2"]);

    vault.restore_backup_file(&first.name).unwrap();
    assert_eq!(titles(&vault), ["Version 1"]);
    assert!(!vault.is_dirty());
    // Le disque est bien remplacé et de nouveau ouvrable.
    let reopened = Vault::open(&path, pw("master-pw")).unwrap();
    assert_eq!(titles(&reopened), ["Version 1"]);
    // La restauration a créé un instantané de sécurité de l'état remplacé.
    let after = vault.try_list_backups().unwrap();
    assert_eq!(after.len(), 3, "instantané de sécurité attendu : {after:?}");
    let safety = after
        .iter()
        .find(|b| b.name != first.name && b.name != second.name)
        .unwrap();
    let safety_vault = Vault::open(path.with_file_name(&safety.name), pw("master-pw")).unwrap();
    assert_eq!(titles(&safety_vault), ["Version 2"]);
}

#[test]
fn create_backup_refuses_dirty_vault_or_bad_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("coffre.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    vault.add_entry("", title_draft("brouillon")).unwrap();
    let err = vault.create_backup().unwrap_err();
    assert!(matches!(err, Error::InvalidBackup(_)));
    assert!(vault.try_list_backups().unwrap().is_empty());

    vault.save().unwrap();
    let snap = vault.create_backup().unwrap();
    for bad in [
        "",
        "../coffre.kdbx.2026-01-01-000000.bak",
        "autre.kdbx.2026-01-01-000000.bak",
        "coffre.kdbx..bak",
        "coffre.kdbx.2026-13-01-000000.bak",
        "coffre.kdbx.2026-01-01-250000.bak",
        "coffre.kdbx.2026-01-01-000000.bak.tmp",
        "coffre.kdbx.bak",
    ] {
        assert!(
            matches!(vault.restore_backup_file(bad), Err(Error::InvalidBackup(_))),
            "restauration acceptée pour {bad:?}"
        );
        assert!(
            matches!(vault.delete_backup_file(bad), Err(Error::InvalidBackup(_))),
            "suppression acceptée pour {bad:?}"
        );
    }
    assert!(vault.delete_backup_file(&snap.name).is_ok());
    assert!(matches!(
        vault.delete_backup_file(&snap.name),
        Err(Error::InvalidBackup(_))
    ));
    assert!(vault.try_list_backups().unwrap().is_empty());
}

#[test]
fn restore_refuses_backup_from_old_factor_without_touching_vault() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("coffre.kdbx");
    let mut vault = Vault::create(&path, pw("ancien-pw")).unwrap();
    let uuid = vault
        .add_entry("", title_draft("Ancienne version"))
        .unwrap();
    vault.save().unwrap();
    let snap = vault.create_backup().unwrap();

    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "Version rekey".into(),
                ..Default::default()
            },
        )
        .unwrap();
    vault
        .rekey_with_options(
            Credentials::default().with_password(pw("nouveau-pw")),
            false,
        )
        .unwrap();
    // Instantané conservé (choix explicite), mais lié à l'ancien facteur.
    assert!(vault
        .try_list_backups()
        .unwrap()
        .iter()
        .any(|b| b.name == snap.name));
    let before = fs::read(&path).unwrap();

    let err = vault.restore_backup_file(&snap.name).unwrap_err();
    assert!(
        matches!(err, Error::WrongKey),
        "erreur inattendue : {err:?}"
    );
    assert_eq!(
        fs::read(&path).unwrap(),
        before,
        "coffre modifié malgré l'échec"
    );
    assert_eq!(titles(&vault), ["Version rekey"]);
}

#[test]
fn rekey_can_delete_all_timestamped_backups() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("coffre.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    vault.add_entry("", title_draft("Entrée")).unwrap();
    vault.save().unwrap();
    let a = vault.create_backup().unwrap();
    let b = vault.create_backup().unwrap();
    assert_eq!(vault.try_list_backups().unwrap().len(), 2);

    // Variante par défaut : suppression des instantanés et du .bak roulant.
    vault.save().unwrap(); // crée un .bak roulant
    assert!(path.with_file_name("coffre.kdbx.bak").exists());
    vault
        .rekey(Credentials::default().with_password(pw("nouveau-pw")))
        .unwrap();
    assert!(vault.try_list_backups().unwrap().is_empty());
    assert!(!path.with_file_name(&a.name).exists());
    assert!(!path.with_file_name(&b.name).exists());
    assert!(!path.with_file_name("coffre.kdbx.bak").exists());

    // Le coffre reste ouvrable avec le nouveau facteur.
    let reopened = Vault::open(&path, pw("nouveau-pw")).unwrap();
    assert_eq!(titles(&reopened), ["Entrée"]);
}

#[test]
fn restore_refuses_invalid_backup_and_keeps_vault() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("coffre.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    vault.add_entry("", title_draft("Original")).unwrap();
    vault.save().unwrap();
    let snap = vault.create_backup().unwrap();
    let backup_path = path.with_file_name(&snap.name);
    fs::write(&backup_path, b"fichier corrompu").unwrap();
    let before = fs::read(&path).unwrap();

    assert!(vault.restore_backup_file(&snap.name).is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(titles(&vault), ["Original"]);
    // Aucun instantané de sécurité créé pour une restauration avortée.
    assert_eq!(vault.try_list_backups().unwrap().len(), 1);
}

#[cfg(unix)]
#[test]
fn timestamped_backups_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("perm.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    vault.add_entry("", title_draft("Entrée")).unwrap();
    vault.save().unwrap();
    let snap = vault.create_backup().unwrap();
    let mode = fs::metadata(path.with_file_name(&snap.name))
        .unwrap()
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn rolling_backup_restore_also_creates_safety_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("roulant.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    let uuid = vault.add_entry("", title_draft("V1")).unwrap();
    vault.save().unwrap();
    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "V2".into(),
                ..Default::default()
            },
        )
        .unwrap();
    vault.save().unwrap(); // .bak roulant = V1
    assert_eq!(titles(&vault), ["V2"]);

    vault.restore_backup().unwrap();
    assert_eq!(titles(&vault), ["V1"]);
    let snapshots = vault.try_list_backups().unwrap();
    assert_eq!(snapshots.len(), 1);
    let safety = Vault::open(path.with_file_name(&snapshots[0].name), pw("master-pw")).unwrap();
    assert_eq!(titles(&safety), ["V2"]);
}

#[test]
fn snapshot_names_reject_invalid_unicode_and_calendar_dates_without_panicking() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("coffre.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    vault.add_entry("", title_draft("Entrée")).unwrap();
    vault.save().unwrap();

    let valid_leap_day = "coffre.kdbx.2024-02-29-000000.bak";
    fs::write(path.with_file_name(valid_leap_day), b"contenu factice").unwrap();
    let invalid_names = [
        // L'index 17 tombe au milieu du caractère UTF-8 « é ».
        "coffre.kdbx.2026-12-20-12000é.bak",
        "coffre.kdbx.2026-02-29-000000.bak",
        "coffre.kdbx.2026-04-31-000000.bak",
        "coffre.kdbx.2026-02-30-000000.bak",
    ];
    for name in invalid_names {
        fs::write(path.with_file_name(name), b"contenu factice").unwrap();
    }

    let listed = vault.try_list_backups().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, valid_leap_day);

    for name in invalid_names {
        assert!(
            matches!(
                vault.restore_backup_file(name),
                Err(Error::InvalidBackup(_))
            ),
            "restauration acceptée pour {name:?}"
        );
        assert!(
            matches!(vault.delete_backup_file(name), Err(Error::InvalidBackup(_))),
            "suppression acceptée pour {name:?}"
        );
    }
}
