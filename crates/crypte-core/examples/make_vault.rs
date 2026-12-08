//! Crée un coffre de test pour la vérification interop (pykeepass, KeePassXC).
//!
//! Usage : `cargo run -p crypte-core --example make_vault <fichier.kdbx> [mot_de_passe]`

use secrecy::SecretString;

use crypte_core::vault::{EntryDraft, Vault};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).cloned().unwrap_or_else(|| "test.kdbx".into());
    let password = args.get(2).cloned().unwrap_or_else(|| "correct-horse-battery-staple".into());

    let mut vault = Vault::create(&path, SecretString::new(password)).expect("création");
    vault
        .add_entry(
            "Internet",
            EntryDraft {
                title: "GitHub".into(),
                username: Some("gloens".into()),
                password: Some("gh-token-pw".into()),
                url: Some("https://github.com".into()),
                notes: Some("interop test".into()),
                ..Default::default()
            },
        )
        .expect("add");
    vault
        .add_entry(
            "",
            EntryDraft {
                title: "Racine".into(),
                ..Default::default()
            },
        )
        .expect("add");
    vault.save().expect("save");
    println!("coffre écrit : {path}");
}