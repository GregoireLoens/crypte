//! Mesures manuelles des opérations coûteuses du coffre.
//!
//! La fixture et les UUID sont construits avant toute zone mesurée. Ce binaire
//! ne fixe aucun seuil : il sert à comparer des builds sur une même machine.

use std::hint::black_box;
use std::time::Instant;

use crypte_core::audit::try_audit;
use crypte_core::transfer::{export_csv, export_json};
use crypte_core::vault::{EntryDraft, Vault};
use secrecy::SecretString;
use uuid::Uuid;

const ENTRY_COUNT: usize = 5_000;

fn fixture() -> (tempfile::TempDir, Vault, Vec<Uuid>) {
    let dir = tempfile::tempdir().expect("répertoire temporaire");
    let path = dir.path().join("bench.kdbx");
    let mut vault = Vault::create(path, SecretString::from("master-pw-benchmark".to_string()))
        .expect("création du coffre de benchmark");
    let mut ids = Vec::with_capacity(ENTRY_COUNT);

    for index in 0..ENTRY_COUNT {
        let group = format!("Groupe {:03}/Sous-groupe {}", index % 100, index % 7);
        let draft = EntryDraft {
            title: format!("Entrée {index}"),
            username: Some(format!("user{index}")),
            password: Some(format!("MotDePasse!{index}-{}", "x".repeat(index % 8))),
            url: Some(format!("https://site{index}.example")),
            notes: Some("note de benchmark".into()),
            tags: Some(vec![format!("tag{}", index % 12)]),
            ..Default::default()
        };
        ids.push(vault.add_entry(&group, draft).expect("ajout de la fixture"));
    }

    (dir, vault, ids)
}

fn measure<T>(label: &str, operation: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let value = operation();
    let elapsed = start.elapsed();
    black_box(&value);
    println!("{label}: {elapsed:?}");
    value
}

fn main() {
    let (_dir, vault, ids) = fixture();

    black_box(measure("groups", || vault.groups()));
    black_box(measure("audit", || try_audit(&vault).expect("audit")));
    black_box(measure("export JSON", || {
        export_json(&vault).expect("export JSON")
    }));
    black_box(measure("export CSV", || {
        export_csv(&vault).expect("export CSV")
    }));
    measure("5000 lookups", || {
        for &uuid in &ids {
            black_box(vault.entry(uuid).expect("entrée de la fixture"));
        }
    });
}
