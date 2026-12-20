//! Génère le KDBX synthétique du harnais E2E natif.
//!
//! Usage : `CRYPTE_E2E_MASTER_PASSWORD=… CRYPTE_E2E_ENTRY_PASSWORD=… \
//! CRYPTE_E2E_SECOND_ENTRY_PASSWORD=… cargo run -p crypte-core \
//! --example make_e2e_vault -- /chemin/absolu/e2e.kdbx`
//!
//! Les mots de passe sont lus dans l'environnement pour ne pas apparaître dans
//! les arguments du processus. Ils ne sont jamais journalisés. La cible doit
//! être nouvelle : cet exemple ne supprime jamais un coffre existant.

use std::path::PathBuf;

use secrecy::SecretString;

use crypte_core::vault::{EntryDraft, Vault};

fn password_from_env(name: &str) -> String {
    match std::env::var(name) {
        Ok(value) if !value.is_empty() => value,
        _ => panic!("variable {name} requise et non vide"),
    }
}

fn main() {
    let mut args = std::env::args_os();
    let program = args.next().unwrap_or_default();
    let Some(path) = args.next().map(PathBuf::from) else {
        eprintln!(
            "usage: {} <nouveau-fichier.kdbx>",
            PathBuf::from(program).display()
        );
        std::process::exit(2);
    };
    if args.next().is_some() {
        eprintln!("un seul chemin de sortie est accepté");
        std::process::exit(2);
    }

    let master = password_from_env("CRYPTE_E2E_MASTER_PASSWORD");
    let entry_password = password_from_env("CRYPTE_E2E_ENTRY_PASSWORD");
    let second_entry_password = password_from_env("CRYPTE_E2E_SECOND_ENTRY_PASSWORD");

    let mut vault = Vault::create(&path, SecretString::from(master)).expect("création du KDBX E2E");
    vault
        .add_entry(
            "Internet",
            EntryDraft {
                title: "Exemple E2E".into(),
                username: Some("e2e-alice".into()),
                password: Some(entry_password),
                url: Some("https://example.invalid".into()),
                notes: Some("Note principale E2E".into()),
                tags: Some(vec!["e2e".into()]),
                ..Default::default()
            },
        )
        .expect("première entrée E2E");
    vault
        .add_entry(
            "Travail",
            EntryDraft {
                title: "Second exemple E2E".into(),
                username: Some("e2e-bob".into()),
                password: Some(second_entry_password),
                url: Some("https://second.invalid".into()),
                notes: Some("Note secondaire E2E".into()),
                tags: Some(vec!["e2e".into()]),
                ..Default::default()
            },
        )
        .expect("seconde entrée E2E");
    vault.save().expect("sauvegarde du KDBX E2E");

    // Seul le chemin non secret est affiché.
    println!("KDBX E2E écrit : {}", path.display());
}
