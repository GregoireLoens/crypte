//! Tests d'intégration des fonctionnalités 1.0 : champs personnalisés, tags,
//! favoris, historique, pièces jointes, TOTP, rekey, backup, import/export,
//! audit et réglages de sécurité du coffre.

use std::fs;

use secrecy::SecretString;
use uuid::Uuid;

use crypte_core::audit::try_audit;
use crypte_core::transfer::{
    export_csv, export_json, import_csv, import_json, write_export_csv, write_export_json,
    write_private_file,
};
use crypte_core::vault::{Credentials, CustomField, EntryDraft, Vault};
use crypte_core::Error;

fn pw(s: &str) -> SecretString {
    SecretString::from(s.to_string())
}

fn full_draft() -> EntryDraft {
    EntryDraft {
        title: "GitHub".into(),
        username: Some("alice".into()),
        password: Some("s3cr3t-!".into()),
        url: Some("https://github.com".into()),
        notes: Some("notes".into()),
        tags: Some(vec!["dev".into(), "pro".into()]),
        custom_fields: Some(vec![
            CustomField {
                name: "Compte".into(),
                value: "perso".into(),
                protected: false,
            },
            CustomField {
                name: "PIN".into(),
                value: "1234".into(),
                protected: true,
            },
        ]),
        otp: None,
        favorite: Some(true),
    }
}

#[test]
fn custom_fields_tags_favorite_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("meta.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    let uuid = vault.add_entry("Internet", full_draft()).unwrap();

    let details = vault.entry(uuid).unwrap();
    assert_eq!(details.info.tags, ["dev", "pro"]);
    assert!(details.info.favorite);
    assert_eq!(
        details.custom_fields,
        [
            CustomField {
                name: "Compte".into(),
                value: "perso".into(),
                protected: false
            },
            CustomField {
                name: "PIN".into(),
                value: "1234".into(),
                protected: true
            }
        ]
    );
    assert!(vault.search("perso").iter().any(|e| e.uuid == uuid));
    assert!(vault.search("pro").iter().any(|e| e.uuid == uuid));

    // Mise à jour partielle : sans tags/custom/favorite, tout est conservé.
    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "GitHub".into(),
                notes: Some("modifié".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let details = vault.entry(uuid).unwrap();
    assert_eq!(details.info.tags, ["dev", "pro"]);
    assert!(details.info.favorite);
    assert_eq!(details.custom_fields.len(), 2);

    // Remplacement explicite + retrait du favori.
    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "GitHub".into(),
                tags: Some(vec!["perso".into()]),
                custom_fields: Some(vec![CustomField {
                    name: "Clé".into(),
                    value: "valeur".into(),
                    protected: false,
                }]),
                favorite: Some(false),
                ..Default::default()
            },
        )
        .unwrap();
    let details = vault.entry(uuid).unwrap();
    assert_eq!(details.info.tags, ["perso"]);
    assert!(!details.info.favorite);
    assert_eq!(details.custom_fields.len(), 1);
    assert_eq!(details.custom_fields[0].name, "Clé");

    // Persistance disque.
    vault.save().unwrap();
    let reopened = Vault::open(&path, pw("master-pw")).unwrap();
    let details = reopened.entry(uuid).unwrap();
    assert_eq!(details.info.tags, ["perso"]);
    assert_eq!(details.custom_fields[0].value, "valeur");
}

#[test]
fn rejects_reserved_or_duplicate_custom_fields_and_bad_totp() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("validation.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();

    for bad in [
        EntryDraft {
            title: "x".into(),
            custom_fields: Some(vec![CustomField {
                name: "Password".into(),
                value: "y".into(),
                protected: false,
            }]),
            ..Default::default()
        },
        EntryDraft {
            title: "x".into(),
            custom_fields: Some(vec![
                CustomField {
                    name: "A".into(),
                    value: "1".into(),
                    protected: false,
                },
                CustomField {
                    name: "a".into(),
                    value: "2".into(),
                    protected: false,
                },
            ]),
            ..Default::default()
        },
        EntryDraft {
            title: "x".into(),
            otp: Some("pas-une-uri".into()),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            vault.add_entry("", bad),
            Err(Error::InvalidEntry(_))
        ));
    }
    assert!(vault.entries().is_empty());
    assert!(vault.groups().is_empty());
}

#[test]
fn history_is_recorded_and_restorable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("historique.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    let uuid = vault.add_entry("", full_draft()).unwrap();

    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "GitHub v2".into(),
                password: Some("nouveau-pw".into()),
                ..Default::default()
            },
        )
        .unwrap();
    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "GitHub v3".into(),
                password: Some("encore-un-pw".into()),
                ..Default::default()
            },
        )
        .unwrap();

    let details = vault.entry(uuid).unwrap();
    assert_eq!(details.history.len(), 2);
    assert_eq!(details.history[0].title, "GitHub v2");
    assert_eq!(details.history[1].title, "GitHub");
    assert_eq!(details.history[1].tags, ["dev", "pro"]);

    // Restaure la version d'origine (index 1) : la version courante est
    // archivée et les champs/tags/favoris d'origine reviennent.
    vault.restore_history(uuid, 1).unwrap();
    let details = vault.entry(uuid).unwrap();
    assert_eq!(details.info.title, "GitHub");
    assert_eq!(details.password.as_deref(), Some("s3cr3t-!"));
    assert_eq!(details.info.tags, ["dev", "pro"]);
    assert!(details.info.favorite);
    assert_eq!(details.history.len(), 3);
    assert_eq!(details.history[0].title, "GitHub v3");

    // Persistance de l'historique.
    vault.save().unwrap();
    let reopened = Vault::open(&path, pw("master-pw")).unwrap();
    assert_eq!(reopened.entry(uuid).unwrap().history.len(), 3);

    assert!(vault.restore_history(uuid, 99).is_err());
}

#[test]
fn attachments_add_export_remove_and_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pj.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    let uuid = vault
        .add_entry(
            "",
            EntryDraft {
                title: "Document".into(),
                ..Default::default()
            },
        )
        .unwrap();

    let data = b"contenu-binaire-\x00-\xff".to_vec();
    vault
        .add_attachment(uuid, "contrat.bin", data.clone())
        .unwrap();
    let details = vault.entry(uuid).unwrap();
    assert_eq!(details.attachments.len(), 1);
    assert_eq!(details.attachments[0].name, "contrat.bin");
    assert_eq!(details.attachments[0].size, data.len());
    assert!(details.attachments[0].protected);
    assert_eq!(vault.attachment_data(uuid, "contrat.bin").unwrap(), data);

    // Nom déjà pris / invalide / vide refusés.
    assert!(vault.add_attachment(uuid, "contrat.bin", vec![1]).is_err());
    assert!(vault.add_attachment(uuid, "../evasion", vec![1]).is_err());
    assert!(vault.add_attachment(uuid, "vide", vec![]).is_err());
    assert!(vault.attachment_data(uuid, "absent").is_err());

    // Round-trip disque.
    vault.save().unwrap();
    let mut reopened = Vault::open(&path, pw("master-pw")).unwrap();
    assert_eq!(reopened.attachment_data(uuid, "contrat.bin").unwrap(), data);
    let details = reopened.entry(uuid).unwrap();
    assert_eq!(details.attachments.len(), 1);

    // Suppression (l'historique conserve la version antérieure).
    reopened.remove_attachment(uuid, "contrat.bin").unwrap();
    assert!(reopened.entry(uuid).unwrap().attachments.is_empty());
    assert!(reopened.attachment_data(uuid, "contrat.bin").is_err());
    assert!(reopened.remove_attachment(uuid, "contrat.bin").is_err());
}

#[test]
fn totp_validation_and_status() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("totp.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    let uri = "otpauth://totp/Crypte:alice?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&period=30&digits=8&issuer=Crypte";
    let uuid = vault
        .add_entry(
            "",
            EntryDraft {
                title: "TOTP".into(),
                otp: Some(uri.into()),
                ..Default::default()
            },
        )
        .unwrap();

    let details = vault.entry(uuid).unwrap();
    assert!(details.info.has_totp);
    assert_eq!(details.otp.as_deref(), Some(uri));

    let status = vault.totp(uuid).unwrap();
    assert_eq!(status.digits, 8);
    assert_eq!(status.period, 30);
    assert!((1..=30).contains(&status.valid_for));
    assert!(status.code.chars().all(|c| c.is_ascii_digit()));
    assert_eq!(status.code.len(), 8);
    assert_eq!(status.label, "Crypte:alice");
    assert_eq!(status.issuer.as_deref(), Some("Crypte"));

    // L'URI survit à la sauvegarde.
    vault.save().unwrap();
    let reopened = Vault::open(&path, pw("master-pw")).unwrap();
    assert!(reopened.totp(uuid).is_ok());

    // Effacement de l'OTP.
    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "TOTP".into(),
                otp: Some(String::new()),
                ..Default::default()
            },
        )
        .unwrap();
    assert!(!vault.entry(uuid).unwrap().info.has_totp);
    assert!(matches!(vault.totp(uuid), Err(Error::InvalidEntry(_))));
}

#[test]
fn rekey_switches_credentials_and_drops_old_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rekey.kdbx");
    let bak = dir.path().join("rekey.kdbx.bak");
    let mut vault = Vault::create(&path, pw("ancien-pw")).unwrap();
    let uuid = vault.add_entry("", full_draft()).unwrap();
    vault.save().unwrap();
    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "GitHub".into(),
                notes: Some("avant rekey".into()),
                ..Default::default()
            },
        )
        .unwrap();
    vault.save().unwrap();
    assert!(bak.exists());

    // Credentials vides refusés sans toucher au coffre.
    assert!(matches!(
        vault.rekey(Credentials::default()),
        Err(Error::InvalidCredentials(_))
    ));
    assert!(Vault::open(&path, pw("ancien-pw")).is_ok());

    let keyfile_path = dir.path().join("nouveau.key");
    crypte_core::keyfile::generate_keyfile(&keyfile_path).unwrap();
    let new_creds = Credentials::default()
        .with_password(pw("nouveau-pw"))
        .with_keyfile(crypte_core::keyfile::KeyFile::load(&keyfile_path).unwrap());
    vault.rekey(new_creds).unwrap();

    // L'ancien facteur n'ouvre plus le coffre ni son backup (supprimé).
    assert!(Vault::open(&path, pw("ancien-pw")).is_err());
    assert!(!bak.exists());
    assert!(!vault.is_dirty());

    let reopened = Vault::open_with(
        &path,
        Credentials::default()
            .with_password(pw("nouveau-pw"))
            .with_keyfile(crypte_core::keyfile::KeyFile::load(&keyfile_path).unwrap()),
    )
    .unwrap();
    let details = reopened.entry(uuid).unwrap();
    assert_eq!(details.info.title, "GitHub");
    assert_eq!(details.notes.as_deref(), Some("avant rekey"));
    assert_eq!(details.password.as_deref(), Some("s3cr3t-!"));

    // Le backup supprimé ne peut pas être restauré.
    assert!(matches!(vault.restore_backup(), Err(Error::NoBackup)));
}

#[test]
fn restore_backup_recovers_previous_version() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("restore.kdbx");
    let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
    assert!(matches!(vault.restore_backup(), Err(Error::NoBackup)));

    let uuid = vault
        .add_entry(
            "",
            EntryDraft {
                title: "Version 1".into(),
                ..Default::default()
            },
        )
        .unwrap();
    vault.save().unwrap();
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

    // Le backup contient « Version 1 ».
    assert_eq!(
        Vault::open(dir.path().join("restore.kdbx.bak"), pw("master-pw"))
            .unwrap()
            .entry(uuid)
            .unwrap()
            .info
            .title,
        "Version 1"
    );

    vault.restore_backup().unwrap();
    assert!(!vault.is_dirty());
    assert_eq!(vault.entry(uuid).unwrap().info.title, "Version 1");
    let reopened = Vault::open(&path, pw("master-pw")).unwrap();
    assert_eq!(reopened.entry(uuid).unwrap().info.title, "Version 1");
}

#[test]
fn import_export_json_and_csv_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let source_path = dir.path().join("source.kdbx");
    let mut source = Vault::create(&source_path, pw("master-pw")).unwrap();
    source.add_entry("Internet/GitHub", full_draft()).unwrap();
    source
        .add_entry(
            "Banque",
            EntryDraft {
                title: "Compte".into(),
                username: Some("bob".into()),
                password: Some("autre-pw".into()),
                tags: Some(vec!["argent".into()]),
                ..Default::default()
            },
        )
        .unwrap();

    let json = export_json(&source).unwrap();
    assert!(json.contains("\"title\": \"GitHub\""));
    let mut from_json = Vault::create(dir.path().join("json.kdbx"), pw("master-pw")).unwrap();
    let report = import_json(&mut from_json, &json).unwrap();
    assert_eq!(report.imported, 2);
    assert!(report.errors.is_empty());
    let github = from_json
        .entries()
        .into_iter()
        .find(|e| e.title == "GitHub")
        .expect("entrée GitHub importée");
    let details = from_json.entry(github.uuid).unwrap();
    assert_eq!(details.info.group, "Internet/GitHub");
    assert!(details.info.favorite);
    assert_eq!(details.info.tags, ["dev", "pro"]);
    assert_eq!(details.custom_fields.len(), 2);
    assert_eq!(details.password.as_deref(), Some("s3cr3t-!"));
    assert_eq!(details.notes.as_deref(), Some("notes"));

    // Réimport = doublons ignorés.
    let again = import_json(&mut from_json, &json).unwrap();
    assert_eq!(again.imported, 0);
    assert_eq!(again.skipped, 2);

    let csv = export_csv(&source).unwrap();
    assert!(csv.starts_with("Group,Title,Username,Password,URL,Notes,Tags,OTP"));
    let mut from_csv = Vault::create(dir.path().join("csv.kdbx"), pw("master-pw")).unwrap();
    let report = import_csv(&mut from_csv, &csv).unwrap();
    assert_eq!(report.imported, 2);
    let github = from_csv
        .entries()
        .into_iter()
        .find(|e| e.title == "GitHub")
        .unwrap();
    let details = from_csv.entry(github.uuid).unwrap();
    assert_eq!(details.info.group, "Internet/GitHub");
    assert_eq!(details.info.tags, ["dev", "pro"]);
    assert_eq!(details.password.as_deref(), Some("s3cr3t-!"));
    // Le CSV ne transporte pas les champs personnalisés/favori.
    assert!(details.custom_fields.is_empty());

    // CSV KeePassXC (alias de colonnes, BOM) + lignes invalides.
    let kpxc = "\u{feff}\"Group\",\"Title\",\"Username\",\"Password\",\"URL\",\"Notes\",\"TOTP\",\"Icon\"\n\"Internet\",\"KeePassXC\",\"carol\",\"pw\",\"https://example.invalid\",\"note\",\"\",\"0\"\n\"\",\"\",\"\",\"\",\"\",\"\",\"\",\"\"\n";
    let mut from_kpxc = Vault::create(dir.path().join("kpxc.kdbx"), pw("master-pw")).unwrap();
    let report = import_csv(&mut from_kpxc, kpxc).unwrap();
    assert_eq!(report.imported, 1);
    assert_eq!(report.errors.len(), 1);
    let imported = from_kpxc.entries().pop().unwrap();
    assert_eq!(imported.title, "KeePassXC");
    assert_eq!(imported.group, "Internet");
    assert_eq!(imported.username.as_deref(), Some("carol"));
}

#[test]
fn csv_roundtrip_preserves_secret_whitespace_and_special_tags() {
    let dir = tempfile::tempdir().unwrap();
    let password = "  secret avec espaces  ";
    let notes = "  première ligne\nseconde ligne  ";
    let tags = vec![
        "a;b".to_string(),
        "a,b".to_string(),
        "[\"littéral\"]".to_string(),
        "back\\slash".to_string(),
        "dev".to_string(),
    ];
    let mut source = Vault::create(dir.path().join("source.kdbx"), pw("master-pw")).unwrap();
    source
        .add_entry(
            "Internet",
            EntryDraft {
                title: "Espaces".into(),
                password: Some(password.into()),
                notes: Some(notes.into()),
                tags: Some(tags.clone()),
                ..Default::default()
            },
        )
        .unwrap();

    let csv = export_csv(&source).unwrap();
    let export_path = dir.path().join("export.csv");
    assert_eq!(write_export_csv(&source, &export_path).unwrap(), 1);
    assert_eq!(fs::read_to_string(&export_path).unwrap(), csv);

    let mut imported = Vault::create(dir.path().join("import.kdbx"), pw("master-pw")).unwrap();
    let report = import_csv(&mut imported, &csv).unwrap();
    assert_eq!(report.imported, 1);
    assert!(report.errors.is_empty());
    let info = imported.entries().pop().unwrap();
    let details = imported.entry(info.uuid).unwrap();
    assert_eq!(details.password.as_deref(), Some(password));
    assert_eq!(details.notes.as_deref(), Some(notes));
    assert_eq!(details.info.tags, tags);

    // Les anciens CSV et les deux séparateurs historiques restent acceptés,
    // sans rogner les secrets même lorsqu'ils sont entre guillemets.
    let legacy = concat!(
        "Group,Title,Username,Password,URL,Notes,Tags,OTP\n",
        "\"\",\"Ancien\",\"\",\"  secret  \",\"\",\"  notes  \",\"dev;pro,perso\",\"\"\n"
    );
    let mut from_legacy = Vault::create(dir.path().join("legacy.kdbx"), pw("master-pw")).unwrap();
    assert_eq!(import_csv(&mut from_legacy, legacy).unwrap().imported, 1);
    let info = from_legacy.entries().pop().unwrap();
    let details = from_legacy.entry(info.uuid).unwrap();
    assert_eq!(details.password.as_deref(), Some("  secret  "));
    assert_eq!(details.notes.as_deref(), Some("  notes  "));
    assert_eq!(details.info.tags, ["dev", "pro", "perso"]);
}

#[cfg(unix)]
#[test]
fn exports_and_private_files_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let mut vault = Vault::create(dir.path().join("v.kdbx"), pw("master-pw")).unwrap();
    vault.add_entry("", full_draft()).unwrap();
    let out = dir.path().join("export.json");
    let count = write_export_json(&vault, &out).unwrap();
    assert_eq!(count, 1);
    let mode = fs::metadata(&out).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert!(!dir.path().join("export.json.tmp").exists());

    let other = dir.path().join("pj.bin");
    write_private_file(&other, b"secret").unwrap();
    let mode = fs::metadata(&other).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[test]
fn audit_detects_weak_and_reused_passwords() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = Vault::create(dir.path().join("audit.kdbx"), pw("master-pw")).unwrap();
    vault
        .add_entry(
            "",
            EntryDraft {
                title: "Faible".into(),
                password: Some("password".into()),
                ..Default::default()
            },
        )
        .unwrap();
    for title in ["Réutilisé 1", "Réutilisé 2"] {
        vault
            .add_entry(
                "",
                EntryDraft {
                    title: title.into(),
                    password: Some("Même-Mot-De-Passe-Solide-42!".into()),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    vault
        .add_entry(
            "",
            EntryDraft {
                title: "Unique".into(),
                password: Some("Unique-Mot-De-Passe-Tres-Long-9876!".into()),
                ..Default::default()
            },
        )
        .unwrap();

    let report = try_audit(&vault).unwrap();
    assert_eq!(report.total_entries, 4);
    assert!(report.weak.iter().any(|e| e.title == "Faible"));
    assert_eq!(report.reused.len(), 1);
    assert_eq!(report.reused[0].count, 2);
    assert_eq!(report.without_totp, 4);
    // Aucun mot de passe n'est sérialisé dans le rapport.
    let json = serde_json::to_string(&report).unwrap();
    assert!(!json.contains("Même-Mot-De-Passe"));
    assert!(!json.contains("password"));
}

#[test]
fn rekey_conserve_le_contenu_et_refuse_les_erreurs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rekey-simple.kdbx");
    let mut vault = Vault::create(&path, pw("pw1")).unwrap();
    let uuid: Uuid = vault
        .add_entry(
            "",
            EntryDraft {
                title: "Test".into(),
                password: Some("x".into()),
                ..Default::default()
            },
        )
        .unwrap();
    vault
        .rekey(Credentials::default().with_password(pw("pw2")))
        .unwrap();
    assert!(Vault::open(&path, pw("pw1")).is_err());
    assert_eq!(
        Vault::open(&path, pw("pw2"))
            .unwrap()
            .entry(uuid)
            .unwrap()
            .info
            .title,
        "Test"
    );
}
