//! Vérification ponctuelle : relit un coffre et affiche ses paramètres KDF.
//! Usage : `cargo run -p crypte-core --example verify_kdf <fichier.kdbx> [mot_de_passe]`

use keepass::{Database, DatabaseKey};
use std::fs::File;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).cloned().unwrap_or_else(|| "test.kdbx".into());
    let password = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "correct-horse-battery-staple".into());

    let mut file = File::open(&path).expect("open file");
    let db =
        Database::open(&mut file, DatabaseKey::new().with_password(&password)).expect("open db");
    let cfg = &db.config;
    println!("fichier      : {path}");
    println!("version KDBX : {:?}", cfg.version);
    println!("kdf_config   : {:#?}", cfg.kdf_config);

    // Reproduit le test de faiblesse d'Argon2 de KeePass 2.55+.
    if let keepass::config::KdfConfig::Argon2 {
        iterations, memory, ..
    }
    | keepass::config::KdfConfig::Argon2id {
        iterations, memory, ..
    } = cfg.kdf_config
    {
        let product = iterations.saturating_mul(memory);
        let threshold = 2u64 * 64 * 1024 * 1024; // défaut KeePass : 2 × 64 MiB
        println!("itérations    : {iterations}");
        println!("mémoire (o)   : {memory} ({} MiB)", memory / 1024 / 1024);
        println!("produit       : {product}  (seuil KeePass : {threshold})");
        println!(
            "verdict       : {}",
            if product >= threshold {
                "OK — pas d'avertissement « weak »"
            } else {
                "FAIBLE — avertissement KeePass"
            }
        );
    }
}
