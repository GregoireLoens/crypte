//! Interopérabilité KDBX avec KeePassXC (`keepassxc-cli`), l'implémentation
//! de référence du format.
//!
//! Ces tests sont `#[ignore]` par défaut car ils nécessitent le binaire
//! `keepassxc-cli` (PATH ou variable `KEEPASSXC_CLI`). Lancer avec :
//!   `cargo test -p crypte-core --test interop -- --ignored --nocapture`
//! ou `make interop`.

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

use secrecy::SecretString;

use crypte_core::keyfile::{generate_keyfile, KeyFile};
use crypte_core::vault::{Credentials, CustomField, EntryDraft, Vault};

fn cli() -> String {
    std::env::var("KEEPASSXC_CLI").unwrap_or_else(|_| "keepassxc-cli".to_string())
}

struct CliOutput {
    success: bool,
    stdout: String,
    stderr: String,
}

fn keepassxc(args: &[&str], stdin: &str) -> CliOutput {
    let mut child = Command::new(cli())
        .args(args)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("impossible de lancer keepassxc-cli : {e}"));
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    CliOutput {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

#[track_caller]
fn ok(args: &[&str], stdin: &str) -> String {
    let out = keepassxc(args, stdin);
    assert!(
        out.success,
        "keepassxc-cli {:?} a échoué\nstdout:\n{}\nstderr:\n{}",
        args, out.stdout, out.stderr
    );
    out.stdout
}

fn pw(s: &str) -> SecretString {
    SecretString::from(s.to_string())
}

#[test]
#[ignore = "requiert keepassxc-cli"]
fn crypte_vault_is_readable_and_editable_with_keepassxc() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("crypte.kdbx");
    let db = path.to_str().unwrap();
    let master = "master-pw-interop";

    let uuid = {
        let mut vault = Vault::create(&path, pw(master)).unwrap();
        let uuid = vault
            .add_entry(
                "Internet",
                EntryDraft {
                    title: "GitHub".into(),
                    username: Some("gloens".into()),
                    password: Some("gh-secret-interop".into()),
                    url: Some("https://github.com".into()),
                    notes: Some("cree par crypte".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        vault.save().unwrap();
        uuid
    };

    // KeePassXC reconnaît le format et les paramètres KDF renforcés.
    let info = ok(&["db-info", "-q", db], &format!("{master}\n"));
    assert!(info.contains("AES 256-bit"), "db-info inattendu :\n{info}");
    assert!(info.contains("Argon2"), "KDF Argon2 absent :\n{info}");

    // Les champs de l'entrée sont intacts (dont le mot de passe protégé).
    let shown = ok(
        &[
            "show",
            "-q",
            "-s",
            "-a",
            "Title",
            "-a",
            "UserName",
            "-a",
            "Password",
            "-a",
            "URL",
            "-a",
            "Notes",
            db,
            "Internet/GitHub",
        ],
        &format!("{master}\n"),
    );
    assert_eq!(
        shown.lines().collect::<Vec<_>>(),
        [
            "GitHub",
            "gloens",
            "gh-secret-interop",
            "https://github.com",
            "cree par crypte"
        ]
    );

    // KeePassXC crée un groupe puis y ajoute une entrée.
    ok(&["mkdir", "-q", db, "Banque"], &format!("{master}\n"));
    ok(
        &[
            "add",
            "-q",
            db,
            "Banque/Compte XC",
            "-u",
            "alice",
            "-p",
            "--url",
            "https://banque.example",
            "--notes",
            "ajoute par keepassxc",
        ],
        &format!("{master}\nxc-entry-secret\nxc-entry-secret\n"),
    );

    // Crypte relit le coffre modifié par KeePassXC.
    let mut vault = Vault::open(&path, pw(master)).unwrap();
    let entries = vault.entries();
    assert_eq!(entries.len(), 2, "entrées : {entries:?}");
    let xc = entries
        .iter()
        .find(|e| e.title == "Compte XC")
        .expect("entrée ajoutée par KeePassXC absente");
    let details = vault.entry(xc.uuid).unwrap();
    assert_eq!(details.info.group, "Banque");
    assert_eq!(details.info.username.as_deref(), Some("alice"));
    assert_eq!(details.password.as_deref(), Some("xc-entry-secret"));
    assert_eq!(details.notes.as_deref(), Some("ajoute par keepassxc"));

    // Crypte modifie puis sauvegarde ; KeePassXC relit la modification.
    vault
        .update_entry(
            uuid,
            EntryDraft {
                title: "GitHub".into(),
                notes: Some("modifie par crypte".into()),
                ..Default::default()
            },
        )
        .unwrap();
    vault.save().unwrap();

    let shown = ok(
        &["show", "-q", "-s", "-a", "Notes", db, "Internet/GitHub"],
        &format!("{master}\n"),
    );
    assert_eq!(shown.trim(), "modifie par crypte");
}

#[test]
#[ignore = "requiert keepassxc-cli"]
fn keepassxc_vault_is_readable_and_writable_by_crypte() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("xc.kdbx");
    let db = path.to_str().unwrap();
    let master = "xc-master-pw-interop";

    // Coffre créé par KeePassXC (KDBX 4, KDF AES-KDF par défaut de la CLI).
    ok(
        &["db-create", "-q", "-p", db],
        &format!("{master}\n{master}\n"),
    );
    ok(
        &[
            "add",
            "-q",
            db,
            "Compte XC",
            "-u",
            "alice",
            "-p",
            "--url",
            "https://xc.example",
            "--notes",
            "cree par keepassxc",
        ],
        &format!("{master}\nxc-secret\nxc-secret\n"),
    );

    // Crypte lit le coffre KeePassXC.
    let mut vault = Vault::open(&path, pw(master)).unwrap();
    let entries = vault.entries();
    assert_eq!(entries.len(), 1);
    let details = vault.entry(entries[0].uuid).unwrap();
    assert_eq!(details.info.title, "Compte XC");
    assert_eq!(details.info.username.as_deref(), Some("alice"));
    assert_eq!(details.password.as_deref(), Some("xc-secret"));
    assert_eq!(details.notes.as_deref(), Some("cree par keepassxc"));

    // Crypte ajoute une entrée et sauvegarde (KDBX 4.1 + KDF renforcé).
    vault
        .add_entry(
            "Crypte/Dossier",
            EntryDraft {
                title: "Depuis Crypte".into(),
                username: Some("bob".into()),
                password: Some("pw-crypte-interop".into()),
                url: None,
                notes: None,
                ..Default::default()
            },
        )
        .unwrap();
    vault.save().unwrap();

    // KeePassXC relit le coffre réécrit par Crypte.
    let shown = ok(
        &[
            "show",
            "-q",
            "-s",
            "-a",
            "Title",
            "-a",
            "UserName",
            "-a",
            "Password",
            db,
            "Crypte/Dossier/Depuis Crypte",
        ],
        &format!("{master}\n"),
    );
    assert_eq!(
        shown.lines().collect::<Vec<_>>(),
        ["Depuis Crypte", "bob", "pw-crypte-interop"]
    );
}

#[test]
#[ignore = "requiert keepassxc-cli"]
fn keyfile_and_password_interop_with_keepassxc() {
    let dir = tempfile::tempdir().unwrap();
    let key_path = dir.path().join("coffre.key");
    generate_keyfile(&key_path).unwrap();
    let key = key_path.to_str().unwrap();
    let master = "master-pw-keyfile-interop";

    // 1. Coffre fichier clé seul créé par Crypte → ouvert par KeePassXC.
    let key_only_path = dir.path().join("cle-seule.kdbx");
    {
        let creds = Credentials::default().with_keyfile(KeyFile::load(&key_path).unwrap());
        let mut vault = Vault::create_with(&key_only_path, creds).unwrap();
        vault
            .add_entry(
                "",
                EntryDraft {
                    title: "Cle seule".into(),
                    password: Some("pw-cle-seule".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        vault.save().unwrap();
    }
    let shown = ok(
        &[
            "show",
            "-q",
            "-s",
            "--no-password",
            "-k",
            key,
            "-a",
            "Title",
            "-a",
            "Password",
            key_only_path.to_str().unwrap(),
            "Cle seule",
        ],
        "",
    );
    assert_eq!(
        shown.lines().collect::<Vec<_>>(),
        ["Cle seule", "pw-cle-seule"]
    );

    // 2. Coffre mot de passe + fichier clé créé par KeePassXC → ouvert par Crypte.
    let combo_path = dir.path().join("combo-xc.kdbx");
    let combo = combo_path.to_str().unwrap();
    ok(
        &["db-create", "-q", "-p", "--set-key-file", key, combo],
        &format!("{master}\n{master}\n"),
    );
    ok(
        &["add", "-q", "-k", key, combo, "Combo XC", "-u", "bob", "-p"],
        &format!("{master}\ncombo-secret\ncombo-secret\n"),
    );

    let creds = Credentials::default()
        .with_password(pw(master))
        .with_keyfile(KeyFile::load(&key_path).unwrap());
    let vault = Vault::open_with(&combo_path, creds).unwrap();
    let entries = vault.entries();
    assert_eq!(entries.len(), 1);
    let details = vault.entry(entries[0].uuid).unwrap();
    assert_eq!(details.info.title, "Combo XC");
    assert_eq!(details.info.username.as_deref(), Some("bob"));
    assert_eq!(details.password.as_deref(), Some("combo-secret"));
}

#[test]
#[ignore = "requiert keepassxc-cli"]
fn rich_entry_attachments_and_rekey_interop_with_keepassxc() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("riche.kdbx");
    let db = path.to_str().unwrap();
    let master = "master-pw-riche";
    let otp = "otpauth://totp/Crypte:alice?secret=GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ&period=30&digits=8&issuer=Crypte";

    let uuid = {
        let mut vault = Vault::create(&path, pw(master)).unwrap();
        let uuid = vault
            .add_entry(
                "Internet",
                EntryDraft {
                    title: "Riche".into(),
                    username: Some("alice".into()),
                    password: Some("pw-riche".into()),
                    url: Some("https://riche.example".into()),
                    notes: Some("note riche".into()),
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
                    otp: Some(otp.into()),
                    favorite: Some(true),
                },
            )
            .unwrap();
        vault
            .add_attachment(uuid, "piece.txt", b"contenu-piece-jointe".to_vec())
            .unwrap();
        vault.save().unwrap();
        uuid
    };

    // Champs personnalisés et TOTP visibles dans KeePassXC.
    let shown = ok(
        &["show", "-q", "-s", "--all", db, "Internet/Riche"],
        &format!("{master}\n"),
    );
    assert!(shown.contains("Compte"), "show --all :\n{shown}");
    assert!(shown.contains("perso"), "show --all :\n{shown}");
    assert!(shown.contains("PIN"), "show --all :\n{shown}");
    assert!(shown.contains("1234"), "show --all :\n{shown}");
    assert!(shown.contains("otpauth://"), "show --all :\n{shown}");

    // La pièce jointe est exportable par KeePassXC avec le bon contenu.
    let export = dir.path().join("piece-exportee.txt");
    ok(
        &[
            "attachment-export",
            "-q",
            db,
            "Internet/Riche",
            "piece.txt",
            export.to_str().unwrap(),
        ],
        &format!("{master}\n"),
    );
    assert_eq!(fs::read(&export).unwrap(), b"contenu-piece-jointe");

    // Rekey : KeePassXC n'ouvre plus avec l'ancien mot de passe, mais avec le nouveau.
    {
        let mut vault = Vault::open(&path, pw(master)).unwrap();
        vault
            .rekey(Credentials::default().with_password(pw("nouveau-master-pw")))
            .unwrap();
        assert!(vault.totp(uuid).is_ok());
    }
    let old = keepassxc(
        &["show", "-q", "-s", "-a", "Title", db, "Internet/Riche"],
        &format!("{master}\n"),
    );
    assert!(!old.success, "l'ancien mot de passe ouvre encore le coffre");
    let shown = ok(
        &["show", "-q", "-s", "--all", db, "Internet/Riche"],
        "nouveau-master-pw\n",
    );
    assert!(shown.contains("Compte"), "show après rekey :\n{shown}");
}
