//! Test de performance : coffre volumineux (5 000 entrées, 100+ dossiers).
//!
//! Il vérifie qu'un usage réaliste « power user » reste fluide et que les
//! seuils de temps restent très raisonnables, même en build de test (debug).

use std::time::Instant;

use crypte_core::vault::{EntryDraft, Vault};
use secrecy::SecretString;

#[test]
fn large_vault_5000_entries_roundtrip_and_search() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("large.kdbx");
    let password = || SecretString::from("master-pw-performance".to_string());

    let t_add = Instant::now();
    let mut vault = Vault::create(&path, password()).unwrap();
    for index in 0..5000usize {
        let group = format!("Groupe {:02}/Sous-dossier {}", index % 100, index % 7);
        let draft = EntryDraft {
            title: format!("Entrée {index}"),
            username: Some(format!("user{index}")),
            password: Some(format!("MotDePasse!{index}-{}", "x".repeat(index % 8))),
            url: Some(format!("https://site{index}.example")),
            notes: Some("note de performance".into()),
            tags: Some(vec![format!("tag{}", index % 12)]),
            ..Default::default()
        };
        vault.add_entry(&group, draft).unwrap();
    }
    let add_time = t_add.elapsed();

    let t_save = Instant::now();
    vault.save().unwrap();
    let save_time = t_save.elapsed();

    let t_open = Instant::now();
    let reopened = Vault::open(&path, password()).unwrap();
    let open_time = t_open.elapsed();

    assert_eq!(reopened.entries().len(), 5000);
    assert!(reopened.groups().len() >= 100);

    let t_search = Instant::now();
    let found = reopened.search("Entrée 4242");
    let search_time = t_search.elapsed();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "Entrée 4242");

    let t_search_tag = Instant::now();
    let tagged = reopened.search("tag7");
    let search_tag_time = t_search_tag.elapsed();
    assert!(!tagged.is_empty());

    eprintln!(
        "perf 5000 entrées : ajout={add_time:?} save={save_time:?} open={open_time:?} recherche={search_time:?} recherche_tag={search_tag_time:?}"
    );

    // Seuils très larges (build debug) : le but est de détecter une régression
    // grossière (O(n²) ou fuite), pas de mesurer précisément en CI.
    assert!(add_time.as_secs() < 60, "ajout trop lent : {add_time:?}");
    assert!(
        save_time.as_secs() < 30,
        "sauvegarde trop lente : {save_time:?}"
    );
    assert!(
        open_time.as_secs() < 30,
        "ouverture trop lente : {open_time:?}"
    );
    assert!(
        search_time.as_millis() < 5000,
        "recherche trop lente : {search_time:?}"
    );
    assert!(
        search_tag_time.as_millis() < 5000,
        "recherche par tag trop lente : {search_tag_time:?}"
    );
}
