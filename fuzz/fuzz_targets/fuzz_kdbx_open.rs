#![no_main]

use secrecy::SecretString;
use libfuzzer_sys::fuzz_target;

use crypte_core::keyfile::KeyFile;
use crypte_core::vault::Vault;

// Cible de fuzzing du chemin d'ouverture réel de Crypte (`Vault::open`) :
// validation d'en-tête + parseur KDBX + gestion d'erreurs. Aucune entrée ne
// doit provoquer de panique, de débordement ou de consommation mémoire
// incontrôlée.
fuzz_target!(|data: &[u8]| {
    let path = std::env::temp_dir().join(format!(
        "crypte-fuzz-{}.kdbx",
        std::process::id()
    ));
    if std::fs::write(&path, data).is_ok() {
        let password = SecretString::from("correct-horse-battery-staple".to_string());
        let _ = Vault::open(&path, password);
    }

    // Fichier clé : octets bruts, toute entrée non vide est acceptée et le
    // contenu ne doit jamais fuiter (Debug testé par cargo test).
    let _ = KeyFile::from_bytes(data);
});
