//! Tests des accès directs par `EntryId` et des compteurs de groupes.

use crypte_core::vault::{EntryDraft, Vault};
use crypte_core::Error;
use secrecy::SecretString;
use uuid::Uuid;

fn pw() -> SecretString {
    SecretString::from("master-pw-lookup".to_string())
}

fn draft(title: &str) -> EntryDraft {
    EntryDraft {
        title: title.to_string(),
        username: Some("alice".into()),
        password: Some("secret-123".into()),
        ..Default::default()
    }
}

#[test]
fn lookup_handles_first_middle_last_and_absent_entries() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = Vault::create(dir.path().join("lookup.kdbx"), pw()).unwrap();
    let first = vault.add_entry("Archive", draft("Premier")).unwrap();
    let middle = vault.add_entry("Archive", draft("Milieu")).unwrap();
    let last = vault.add_entry("Archive", draft("Dernier")).unwrap();

    for (uuid, title) in [(first, "Premier"), (middle, "Milieu"), (last, "Dernier")] {
        assert_eq!(vault.entry(uuid).unwrap().info.title, title);
        vault
            .add_attachment(uuid, "preuve.bin", title.as_bytes().to_vec())
            .unwrap();
        assert_eq!(
            vault.attachment_data(uuid, "preuve.bin").unwrap(),
            title.as_bytes()
        );
        vault
            .update_entry(
                uuid,
                EntryDraft {
                    title: format!("{title} modifié"),
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(
            vault.entry(uuid).unwrap().info.title,
            format!("{title} modifié")
        );
        vault.remove_attachment(uuid, "preuve.bin").unwrap();
        assert!(vault.attachment_data(uuid, "preuve.bin").is_err());
    }

    let missing = Uuid::new_v4();
    assert!(matches!(
        vault.entry(missing),
        Err(Error::EntryNotFound(uuid)) if uuid == missing
    ));
    assert!(matches!(
        vault.update_entry(missing, draft("Absent")),
        Err(Error::EntryNotFound(uuid)) if uuid == missing
    ));
    assert!(matches!(
        vault.delete_entry(missing),
        Err(Error::EntryNotFound(uuid)) if uuid == missing
    ));
    assert!(matches!(
        vault.move_entry(missing, "Ne/Pas/Créer"),
        Err(Error::EntryNotFound(uuid)) if uuid == missing
    ));
    assert!(!vault.groups().iter().any(|group| group.path == "Ne"));
}

#[test]
fn lookup_remains_valid_after_move_and_restore() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("restore-lookup.kdbx");
    let mut vault = Vault::create(&path, pw()).unwrap();
    let first = vault.add_entry("Source", draft("Premier")).unwrap();
    let middle = vault.add_entry("Source", draft("Milieu")).unwrap();
    let last = vault.add_entry("Source", draft("Dernier")).unwrap();
    vault.save().unwrap();

    vault.move_entry(middle, "Cible/Archive").unwrap();
    assert_eq!(vault.entry(middle).unwrap().info.group, "Cible/Archive");
    vault.save().unwrap();

    // La sauvegarde suivante fait de l'état déplacé la copie roulante `.bak`.
    vault
        .update_entry(
            first,
            EntryDraft {
                title: "Version temporaire".into(),
                ..Default::default()
            },
        )
        .unwrap();
    vault.save().unwrap();
    vault.restore_backup().unwrap();

    assert_eq!(vault.entry(first).unwrap().info.title, "Premier");
    assert_eq!(vault.entry(middle).unwrap().info.group, "Cible/Archive");
    assert_eq!(vault.entry(last).unwrap().info.title, "Dernier");
    vault
        .update_entry(
            middle,
            EntryDraft {
                title: "Milieu après restauration".into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(
        vault.entry(middle).unwrap().info.title,
        "Milieu après restauration"
    );
}

#[test]
fn group_totals_keep_prefix_order_with_nested_and_empty_groups() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = Vault::create(dir.path().join("groups.kdbx"), pw()).unwrap();
    vault.add_entry("A/B/C", draft("C")).unwrap();
    vault.add_entry("A/B", draft("B")).unwrap();
    vault.add_entry("A/D", draft("D")).unwrap();
    vault.add_entry("A", draft("A")).unwrap();
    vault.create_group("A/Empty/Child").unwrap();

    let groups = vault.groups();
    let summary: Vec<(&str, usize, usize, usize)> = groups
        .iter()
        .map(|group| {
            (
                group.path.as_str(),
                group.depth,
                group.entries,
                group.total_entries,
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            ("A", 0, 1, 4),
            ("A/B", 1, 1, 2),
            ("A/B/C", 2, 1, 1),
            ("A/D", 1, 1, 1),
            ("A/Empty", 1, 0, 0),
            ("A/Empty/Child", 2, 0, 0),
        ]
    );
}
