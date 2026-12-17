//! Tests de sécurité de bout en bout du cœur :
//! confidentialité au repos, intégrité (anti-altération), récupération par
//! backup, permissions propriétaire, non-fuite dans les erreurs/Debug et
//! robustesse aux fichiers KDBX malformés.

use std::fs;
use std::path::Path;

use keepass::{Database, DatabaseKey};
use secrecy::SecretString;

use crypte_core::keyfile::{generate_keyfile, KeyFile};
use crypte_core::vault::{Credentials, EntryDraft, Vault};

const MASTER_PW: &str = "master-pw-tres-long-et-unique-42";
const ENTRY_TITLE: &str = "Titre-Confidentiel-Crypte";
const ENTRY_USER: &str = "utilisateur-confidentiel@example.invalid";
const ENTRY_PW: &str = "secret-entree-unique-crypte-9f3a";
const ENTRY_URL: &str = "https://intranet-confidentielle.example.invalid/login";
const ENTRY_NOTES: &str = "notes-tres-sensibles-crypte";
const KEYFILE_BYTES: &[u8] = b"CRYPTEKEYFILE-UNIQUE-0123456789X";

fn pw(s: &str) -> SecretString {
    SecretString::from(s.to_string())
}

fn draft(title: &str, password: &str) -> EntryDraft {
    EntryDraft {
        title: title.to_string(),
        username: Some(ENTRY_USER.to_string()),
        password: Some(password.to_string()),
        url: Some(ENTRY_URL.to_string()),
        notes: Some(ENTRY_NOTES.to_string()),
        ..Default::default()
    }
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

fn secret_needles() -> Vec<Vec<u8>> {
    let text = [
        MASTER_PW,
        ENTRY_TITLE,
        ENTRY_USER,
        ENTRY_PW,
        ENTRY_URL,
        ENTRY_NOTES,
    ];
    let mut needles: Vec<Vec<u8>> = text.iter().map(|s| s.as_bytes().to_vec()).collect();
    // Un coffre KDBX est en XML interne : on vérifie aussi l'encodage UTF-16LE
    // (même si en pratique tout le corps est chiffré).
    for s in text {
        needles.push(
            s.encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<u8>>(),
        );
    }
    needles.push(KEYFILE_BYTES.to_vec());
    needles
}

#[test]
fn vault_file_never_contains_plaintext_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("confidentiel.kdbx");
    let keyfile = KeyFile::from_bytes(KEYFILE_BYTES).unwrap();
    let creds = Credentials::default()
        .with_password(pw(MASTER_PW))
        .with_keyfile(keyfile);

    let mut vault = Vault::create_with(&path, creds).unwrap();
    vault
        .add_entry("Confidentiel", draft(ENTRY_TITLE, ENTRY_PW))
        .unwrap();
    vault.save().unwrap();

    let raw = fs::read(&path).unwrap();
    // C'est bien un KDBX (signature), et rien de sensible n'apparaît en clair.
    assert_eq!(&raw[..4], &[0x03, 0xd9, 0xa2, 0x9a]);
    for needle in secret_needles() {
        assert!(
            !contains_bytes(&raw, &needle),
            "donnée secrète trouvée en clair dans le .kdbx ({} octets) : {:?}",
            needle.len(),
            String::from_utf8_lossy(&needle)
        );
    }
    // Aucun fichier temporaire orphelin après la sauvegarde.
    assert!(!dir.path().join("confidentiel.kdbx.tmp").exists());
}

#[test]
fn tampering_with_vault_is_detected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("coffre.kdbx");
    {
        let mut vault = Vault::create(&path, pw(MASTER_PW)).unwrap();
        vault.add_entry("", draft("Entrée", ENTRY_PW)).unwrap();
        vault.save().unwrap();
    }
    let original = fs::read(&path).unwrap();
    let bad = dir.path().join("altere.kdbx");

    // 1. Corruption du dernier octet du flux chiffré.
    let mut data = original.clone();
    let last = data.len() - 1;
    data[last] ^= 0x01;
    fs::write(&bad, &data).unwrap();
    assert!(
        Vault::open(&bad, pw(MASTER_PW)).is_err(),
        "octet final altéré accepté"
    );

    // 2. Corruption d'un octet au milieu du corps chiffré.
    let mut data = original.clone();
    let middle = original.len() * 2 / 3;
    data[middle] ^= 0x80;
    fs::write(&bad, &data).unwrap();
    assert!(
        Vault::open(&bad, pw(MASTER_PW)).is_err(),
        "octet du corps altéré accepté"
    );

    // 3. Troncature du fichier.
    fs::write(&bad, &original[..original.len() / 2]).unwrap();
    assert!(
        Vault::open(&bad, pw(MASTER_PW)).is_err(),
        "fichier tronqué accepté"
    );

    // 4. En-tête magique altéré.
    let mut data = original.clone();
    data[0] ^= 0xff;
    fs::write(&bad, &data).unwrap();
    assert!(
        Vault::open(&bad, pw(MASTER_PW)).is_err(),
        "en-tête altéré accepté"
    );

    // 5. Fichier vide.
    fs::write(&bad, b"").unwrap();
    assert!(
        Vault::open(&bad, pw(MASTER_PW)).is_err(),
        "fichier vide accepté"
    );

    // Les tentatives d'ouverture ratées n'ont jamais modifié le coffre d'origine.
    assert_eq!(fs::read(&path).unwrap(), original);
}

#[test]
fn backup_recovers_previous_version_if_main_vault_is_corrupted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("backup.kdbx");
    let bak = dir.path().join("backup.kdbx.bak");

    let mut vault = Vault::create(&path, pw(MASTER_PW)).unwrap();
    vault.add_entry("", draft("Version 1", ENTRY_PW)).unwrap();
    vault.save().unwrap();
    vault.add_entry("", draft("Version 2", ENTRY_PW)).unwrap();
    vault.save().unwrap();

    // Le backup contient la version précédente (une seule entrée).
    let backup = Vault::open(&bak, pw(MASTER_PW)).unwrap();
    let titles: Vec<String> = backup.entries().into_iter().map(|e| e.title).collect();
    assert_eq!(titles, ["Version 1"]);

    // Corruption du coffre principal → le backup reste ouvrable.
    let mut raw = fs::read(&path).unwrap();
    let last = raw.len() - 1;
    raw[last] ^= 0xff;
    fs::write(&path, &raw).unwrap();
    assert!(Vault::open(&path, pw(MASTER_PW)).is_err());
    let recovered = Vault::open(&bak, pw(MASTER_PW)).unwrap();
    assert_eq!(recovered.entries().len(), 1);
    assert_eq!(recovered.entries()[0].title, "Version 1");
}

#[test]
fn errors_and_debug_output_never_leak_secrets() {
    // KeyFile : Debug ne montre ni les octets ni le contenu.
    let keyfile_debug = format!("{:?}", KeyFile::from_bytes(KEYFILE_BYTES).unwrap());
    assert!(!keyfile_debug.contains("CRYPTEKEYFILE"));
    assert!(!keyfile_debug.contains("67, 82, 89, 80")); // pas de dump d'octets

    // Credentials : Debug masque mot de passe et fichier clé.
    let creds = Credentials::default()
        .with_password(pw(MASTER_PW))
        .with_keyfile(KeyFile::from_bytes(KEYFILE_BYTES).unwrap());
    let creds_debug = format!("{creds:?}");
    assert!(!creds_debug.contains(MASTER_PW));
    assert!(!creds_debug.contains("CRYPTEKEYFILE"));

    // Erreur d'ouverture avec mauvais mot de passe : aucun secret dans le message.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("erreurs.kdbx");
    let mut vault = Vault::create(&path, pw(MASTER_PW)).unwrap();
    vault.add_entry("", draft(ENTRY_TITLE, ENTRY_PW)).unwrap();
    vault.save().unwrap();

    let wrong = "mauvais-mot-de-passe-secret-xyz";
    let err = match Vault::open(&path, pw(wrong)) {
        Ok(_) => panic!("un coffre a été ouvert avec un mauvais mot de passe"),
        Err(e) => e,
    };
    let rendered = format!("{err} | {err:?}");
    for secret in [wrong, MASTER_PW, ENTRY_PW, ENTRY_TITLE, ENTRY_NOTES] {
        assert!(
            !rendered.contains(secret),
            "secret fuité dans l'erreur : {secret}"
        );
    }

    // Même chose pour une erreur de fichier clé (contenu jamais inclus).
    let err = KeyFile::load(dir.path().join("absent.key")).unwrap_err();
    let rendered = format!("{err} | {err:?}");
    assert!(!rendered.contains("CRYPTEKEYFILE"));
    assert!(!rendered.contains(MASTER_PW));
}

#[test]
fn malformed_kdbx_files_are_rejected_without_panic() {
    let dir = tempfile::tempdir().unwrap();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("vide", vec![]),
        ("texte", b"ceci n'est pas un coffre".to_vec()),
        ("zeros", vec![0u8; 128]),
        ("magic_court", vec![0x03, 0xd9, 0xa2, 0x9a]),
        (
            "entete_tronque",
            vec![
                0x03, 0xd9, 0xa2, 0x9a, 0x67, 0xfb, 0x4b, 0xb5, 0x01, 0x00, 0x04, 0x00,
            ],
        ),
        ("sqlite", b"SQLite format 3\0".to_vec()),
    ];
    for (name, data) in cases {
        let path = dir.path().join(format!("{name}.kdbx"));
        fs::write(&path, data).unwrap();
        assert!(
            Vault::open(&path, pw(MASTER_PW)).is_err(),
            "fichier malformé accepté : {name}"
        );
    }

    // Dossier et chemin inexistant : erreur propre, pas de panique.
    assert!(Vault::open(dir.path(), pw(MASTER_PW)).is_err());
    assert!(Vault::open(dir.path().join("absent.kdbx"), pw(MASTER_PW)).is_err());
}

#[test]
fn mutated_kdbx_never_panics() {
    // Fixture à KDF faible (défaut crate : 50 × 1 MiB) : les mutations
    // aléatoires ne servent qu'à vérifier l'absence de panique, pas le KDF.
    let dir = tempfile::tempdir().unwrap();
    let fixture = dir.path().join("fixture.kdbx");
    {
        let db = Database::new();
        let mut file = fs::File::create(&fixture).unwrap();
        db.save(&mut file, DatabaseKey::new().with_password(MASTER_PW))
            .unwrap();
    }
    let original = fs::read(&fixture).unwrap();

    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };

    for i in 0..24 {
        let mut data = original.clone();
        // On mute le corps chiffré (jamais les paramètres KDF : une mutation
        // valide de l'en-tête exigerait de recalculer son SHA-256).
        for _ in 0..1 + (next() % 4) {
            let start = data.len() / 2;
            let pos = start + (next() as usize) % (data.len() - start);
            data[pos] ^= (next() as u8) | 1;
        }
        // Et parfois la signature/version (rejet immédiat, sans KDF).
        if i % 4 == 0 {
            let pos = (next() as usize) % 8;
            data[pos] ^= 0xff;
        }
        let path = dir.path().join(format!("mutation-{i}.kdbx"));
        fs::write(&path, &data).unwrap();
        // Ne doit jamais paniquer : rejet propre ou ouverture valide.
        if let Ok(vault) = Vault::open(&path, pw(MASTER_PW)) {
            let _ = vault.entries();
            let _ = vault.groups();
        }
    }
}

/// En-tête KDBX 4.x minimal avec un VariantDictionary KDF fourni.
fn kdbx4_header_with_kdf(vd: &[u8]) -> Vec<u8> {
    let mut data = vec![
        0x03, 0xd9, 0xa2, 0x9a, 0x67, 0xfb, 0x4b, 0xb5, 0x01, 0x00, 0x04, 0x00,
    ];
    data.push(11); // HEADER_KDF_PARAMS
    data.extend_from_slice(&(vd.len() as u32).to_le_bytes());
    data.extend_from_slice(vd);
    data.push(0); // HEADER_END
    data.extend_from_slice(&0u32.to_le_bytes());
    data
}

/// VariantDictionary KDBX (version 0x0100) à partir d'entrées brutes.
fn variant_dict(entries: &[(u8, &str, &[u8])]) -> Vec<u8> {
    let mut vd = vec![0x00, 0x01];
    for (ty, key, value) in entries {
        vd.push(*ty);
        vd.extend_from_slice(&(key.len() as u32).to_le_bytes());
        vd.extend_from_slice(key.as_bytes());
        vd.extend_from_slice(&(value.len() as u32).to_le_bytes());
        vd.extend_from_slice(value);
    }
    vd.push(0);
    vd
}

#[test]
fn malformed_variant_dictionary_is_rejected_without_panic() {
    let dir = tempfile::tempdir().unwrap();

    // Valeur scalaire trop courte (u64 attendu : 8 octets) : la crate keepass
    // paniquait sur ce cas ; le garde-fou doit le rejeter proprement.
    let malformed = variant_dict(&[(0x05, "M", &[])]);
    let path = dir.path().join("vd-court.kdbx");
    fs::write(&path, kdbx4_header_with_kdf(&malformed)).unwrap();
    let err = match Vault::open(&path, pw(MASTER_PW)) {
        Ok(_) => panic!("VariantDictionary malformé accepté"),
        Err(e) => e,
    };
    assert!(
        matches!(err, crypte_core::Error::InvalidHeader(_)),
        "{err:?}"
    );

    // VariantDictionary sans terminateur.
    let mut no_end = vec![0x00, 0x01];
    no_end.extend_from_slice(&[0x05, 1, 0, 0, 0, b'M', 8, 0, 0, 0]);
    no_end.extend_from_slice(&[1; 8]);
    let path = dir.path().join("vd-sans-fin.kdbx");
    fs::write(&path, kdbx4_header_with_kdf(&no_end)).unwrap();
    assert!(Vault::open(&path, pw(MASTER_PW)).is_err());

    // En-tête tronqué (longueur d'entrée démesurée).
    let mut truncated = vec![
        0x03, 0xd9, 0xa2, 0x9a, 0x67, 0xfb, 0x4b, 0xb5, 0x01, 0x00, 0x04, 0x00,
    ];
    truncated.push(11);
    truncated.extend_from_slice(&u32::MAX.to_le_bytes());
    truncated.extend_from_slice(&[0; 8]);
    let path = dir.path().join("entete-tronque.kdbx");
    fs::write(&path, truncated).unwrap();
    assert!(matches!(
        Vault::open(&path, pw(MASTER_PW)),
        Err(crypte_core::Error::InvalidHeader(_))
    ));

    // Entrée KDF en double : la première malformée doit être rejetée même si
    // la dernière est valide (la crate parse chaque doublon).
    let malformed = variant_dict(&[(0x05, "M", &[])]);
    let mut kdbx4 = vec![
        0x03, 0xd9, 0xa2, 0x9a, 0x67, 0xfb, 0x4b, 0xb5, 0x01, 0x00, 0x04, 0x00,
    ];
    kdbx4.push(11);
    kdbx4.extend_from_slice(&(malformed.len() as u32).to_le_bytes());
    kdbx4.extend_from_slice(&malformed);
    let valid = variant_dict(&[
        (0x42, "$UUID", &[0u8; 16]),
        (0x05, "R", &1u64.to_le_bytes()),
    ]);
    kdbx4.push(11);
    kdbx4.extend_from_slice(&(valid.len() as u32).to_le_bytes());
    kdbx4.extend_from_slice(&valid);
    kdbx4.push(0);
    kdbx4.extend_from_slice(&0u32.to_le_bytes());
    let path = dir.path().join("vd-doublon.kdbx");
    fs::write(&path, kdbx4).unwrap();
    let err = match Vault::open(&path, pw(MASTER_PW)) {
        Ok(_) => panic!("entrée KDF en double malformée acceptée"),
        Err(e) => e,
    };
    assert!(
        matches!(err, crypte_core::Error::InvalidHeader(_)),
        "{err:?}"
    );

    // KDBX 3.x : champ compression trop court (la crate lit un u32 sans bornes).
    let mut kdbx3 = vec![
        0x03, 0xd9, 0xa2, 0x9a, 0x67, 0xfb, 0x4b, 0xb5, 0x01, 0x00, 0x03, 0x00,
    ];
    kdbx3.extend_from_slice(&[3, 1, 0, 0]); // type 3, len 1, valeur [0]
    kdbx3.extend_from_slice(&[0, 0, 0]); // END
    let path = dir.path().join("kdbx3-compression.kdbx");
    fs::write(&path, kdbx3).unwrap();
    assert!(matches!(
        Vault::open(&path, pw(MASTER_PW)),
        Err(crypte_core::Error::InvalidHeader(_))
    ));
}

#[test]
fn excessive_kdf_parameters_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let argon2_uuid: [u8; 16] = [
        0xef, 0x63, 0x6d, 0xdf, 0x8c, 0x29, 0x44, 0x4b, 0x91, 0xf7, 0xa9, 0xa4, 0x03, 0xe3, 0x0a,
        0x0c,
    ];
    let aes_uuid: [u8; 16] = [
        0x7c, 0x02, 0xbb, 0x82, 0x79, 0xa7, 0x4a, 0xc0, 0x92, 0x7d, 0x11, 0x4a, 0x00, 0x64, 0x82,
        0x38,
    ];

    // Argon2 demandant 10 Gio de mémoire : refus avant toute allocation.
    let huge_memory = 10u64 * 1024 * 1024 * 1024;
    let vd = variant_dict(&[
        (0x42, "$UUID", &argon2_uuid),
        (0x05, "M", &huge_memory.to_le_bytes()),
        (0x05, "I", &3u64.to_le_bytes()),
        (0x04, "P", &4u32.to_le_bytes()),
    ]);
    let path = dir.path().join("kdf-memoire.kdbx");
    fs::write(&path, kdbx4_header_with_kdf(&vd)).unwrap();
    assert!(matches!(
        Vault::open(&path, pw(MASTER_PW)),
        Err(crypte_core::Error::InvalidKdf(_))
    ));

    // AES-KDF avec un nombre de tours absurde : refus avant le calcul CPU.
    let vd = variant_dict(&[
        (0x42, "$UUID", &aes_uuid),
        (0x05, "R", &u64::MAX.to_le_bytes()),
    ]);
    let path = dir.path().join("kdf-aes.kdbx");
    fs::write(&path, kdbx4_header_with_kdf(&vd)).unwrap();
    assert!(matches!(
        Vault::open(&path, pw(MASTER_PW)),
        Err(crypte_core::Error::InvalidKdf(_))
    ));
}

#[cfg(unix)]
#[test]
fn keyfile_is_written_with_owner_only_permissions() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("coffre.key");
    generate_keyfile(&path).unwrap();
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(
        mode, 0o600,
        "fichier clé lisible par le groupe/autres : {mode:o}"
    );
    assert_eq!(fs::read(&path).unwrap().len(), 32);

    // Un fichier préexistant aux permissions trop larges est resserré.
    let existing = dir.path().join("ancien.key");
    fs::write(&existing, b"x").unwrap();
    fs::set_permissions(&existing, fs::Permissions::from_mode(0o644)).unwrap();
    generate_keyfile(&existing).unwrap();
    let mode = fs::metadata(&existing).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

#[cfg(unix)]
#[test]
fn vault_and_backup_permissions_are_owner_only() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("perms.kdbx");
    let bak = dir.path().join("perms.kdbx.bak");
    let mut vault = Vault::create(&path, pw(MASTER_PW)).unwrap();
    vault.add_entry("", draft("Entrée", ENTRY_PW)).unwrap();
    vault.save().unwrap();
    vault.add_entry("", draft("Entrée 2", ENTRY_PW)).unwrap();
    vault.save().unwrap();

    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&path), 0o600);
    assert_eq!(mode(&bak), 0o600);
}
