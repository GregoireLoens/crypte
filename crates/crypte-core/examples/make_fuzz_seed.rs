//! Génère un coffre KDBX 4.1 servant de graine au fuzzer (`scripts/fuzz.sh`).
//!
//! Le KDF est volontairement réduit à AES-KDF 1 round : la graine ne sort
//! jamais du dossier de fuzzing (ignoré par git), et seul le parseur KDBX
//! est testé — pas la robustesse du KDF.
//!
//! Usage : `cargo run -p crypte-core --example make_fuzz_seed -- <fichier.kdbx> [mot_de_passe]`

use std::fs::File;

use keepass::config::{DatabaseConfig, KdfConfig};
use keepass::db::fields;
use keepass::{Database, DatabaseKey};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).cloned().unwrap_or_else(|| "seed.kdbx".into());
    let password = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "correct-horse-battery-staple".into());

    let mut config = DatabaseConfig::default();
    config.kdf_config = KdfConfig::Aes { rounds: 1 };
    let mut db = Database::with_config(config);
    {
        let mut root = db.root_mut();
        let mut group = root.add_group();
        group.name = "Internet".into();
        let mut entry = group.add_entry();
        entry.set_unprotected(fields::TITLE, "Graine fuzzer");
        entry.set_unprotected(fields::USERNAME, "graine");
        entry.set_protected(fields::PASSWORD, "mot-de-passe-graine");
        entry.set_unprotected(fields::URL, "https://example.invalid");
        entry.set_unprotected(fields::NOTES, "graine de fuzzing");
    }

    let mut file = File::create(&path).expect("création de la graine");
    db.save(&mut file, DatabaseKey::new().with_password(&password))
        .expect("écriture KDBX de la graine");
    println!("graine de fuzzing écrite : {path}");
}
