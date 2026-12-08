//! Spike KDBX : compare trois crates Rust sur un même round-trip.
//!
//! Chaque backend : ouvre le fichier, liste les entrées, modifie deux entrées,
//! ajoute une entrée, sauvegarde. Le vérificateur Python contrôle le résultat.

use std::error::Error;

const PASSWORD: &str = "correct-horse-battery-staple";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        eprintln!("usage: kdbx-spike <keepass|keepassng|keepassxcr> <in.kdbx> <out.kdbx>");
        std::process::exit(2);
    }
    let backend: &str = &args[1];
    let inp = args[2].as_str();
    let out = args[3].as_str();

    let result = match backend {
        "keepass" => run_keepass(inp, out),
        "keepassng" => run_keepassng(inp, out),
        "keepassxcr" => run_keepassxcr(inp, out),
        other => {
            eprintln!("backend inconnu: {other}");
            std::process::exit(2);
        }
    };

    match result {
        Ok(()) => println!("OK [{backend}]"),
        Err(e) => {
            eprintln!("ERREUR [{backend}]: {e}");
            std::process::exit(1);
        }
    }
}

// ---------------------------------------------------------------------------
// Backend 1 : crate `keepass` (sseemayer)
// ---------------------------------------------------------------------------

fn walk_keepass(group: &keepass::db::GroupRef<'_>) {
    println!("  [groupe] {}", group.name);
    for entry in group.entries() {
        println!(
            "    [entrée] {} / user={}",
            entry.get_title().unwrap_or("?"),
            entry.get_username().unwrap_or("?")
        );
    }
    for sub in group.groups() {
        walk_keepass(&sub);
    }
}

fn run_keepass(inp: &str, out: &str) -> Result<(), Box<dyn Error>> {
    use keepass::{db::fields, Database, DatabaseKey};
    use std::fs::File;
    use std::io::Write;

    let mut source = File::open(inp)?;
    let mut db = Database::open(&mut source, DatabaseKey::new().with_password(PASSWORD))?;

    // 1. Lister
    walk_keepass(&db.root());

    // 2. Modifier GitHub (notes) et Email (mot de passe) — tous deux dans "Internet"
    {
        let mut root = db.root_mut();
        let mut internet = root
            .group_by_name_mut("Internet")
            .ok_or("groupe Internet introuvable")?;
        internet
            .entry_by_name_mut("GitHub")
            .ok_or("GitHub introuvable")?
            .set_unprotected(fields::NOTES, "modified-by-keepass");
        internet
            .entry_by_name_mut("Email")
            .ok_or("Email introuvable")?
            .set_protected(fields::PASSWORD, "new-mail-pw");
    }

    // 3. Ajouter une entrée à la racine
    {
        let mut root = db.root_mut();
        let mut entry = root.add_entry();
        entry.set_unprotected(fields::TITLE, "Added-by-keepass");
        entry.set_unprotected(fields::USERNAME, "tester");
        entry.set_protected(fields::PASSWORD, "added-pw");
        entry.set_protected("CUSTOM_FIELD", "custom-value");
    }

    // 4. Sauvegarder (le crate ne sauve que du KDBX 4.1 : on upgrade d'abord)
    db.upgrade()?;
    let mut file = File::create(out)?;
    db.save(&mut file, DatabaseKey::new().with_password(PASSWORD))?;
    file.flush()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Backend 2 : crate `keepass-ng` (fork de keepass, API arbre NodePtr)
// ---------------------------------------------------------------------------

fn walk_keepassng(node: &keepass_ng::db::NodePtr, depth: usize) {
    use keepass_ng::db::{with_node, Group};
    let title = node.borrow().get_title().unwrap_or("?").to_string();
    println!("{:indent$}[node] {title}", "", indent = depth * 2);
    let children: Vec<keepass_ng::db::NodePtr> =
        with_node::<Group, _, _>(node, |g| g.get_children()).unwrap_or_default();
    for child in children {
        walk_keepassng(&child, depth + 1);
    }
}

fn find_child_keepassng(group: &keepass_ng::db::NodePtr, title: &str) -> Option<keepass_ng::db::NodePtr> {
    use keepass_ng::db::{with_node, Group};
    let children = with_node::<Group, _, _>(group, |g| g.get_children())?;
    for child in children {
        if child.borrow().get_title() == Some(title) {
            return Some(child);
        }
    }
    None
}

fn run_keepassng(inp: &str, out: &str) -> Result<(), Box<dyn Error>> {
    use keepass_ng::db::{with_node_mut, Database, Entry, Node};
    use keepass_ng::DatabaseKey;
    use std::fs::File;
    use std::io::Write;

    let mut source = File::open(inp)?;
    let mut db = Database::open(&mut source, DatabaseKey::new().with_password(PASSWORD))?;

    // 1. Lister
    let root: keepass_ng::db::NodePtr = (&db.root).into();
    walk_keepassng(&root, 0);

    // 2. Modifier GitHub (notes) et Email (mot de passe)
    let internet = find_child_keepassng(&root, "Internet").ok_or("groupe Internet introuvable")?;
    let gh = find_child_keepassng(&internet, "GitHub").ok_or("GitHub introuvable")?;
    with_node_mut::<Entry, _, _>(&gh, |e| e.set_notes(Some("modified-by-keepassng")))
        .ok_or("GitHub n'est pas une entrée")?;
    let mail = find_child_keepassng(&internet, "Email").ok_or("Email introuvable")?;
    with_node_mut::<Entry, _, _>(&mail, |e| e.set_password(Some("new-mail-pw")))
        .ok_or("Email n'est pas une entrée")?;

    // 3. Ajouter une entrée à la racine
    {
        let root_uuid = root.borrow().get_uuid();
        let node = db.create_new_entry(root_uuid, 0)?;
        node.borrow_mut().set_title(Some("Added-by-keepassng"));
        node.borrow_mut().set_parent(Some(root_uuid));
        with_node_mut::<Entry, _, _>(&node, |e| {
            e.set_username(Some("tester"));
            e.set_password(Some("added-pw"));
            let _ = e.set_additional_attribute("CUSTOM_FIELD", Some("custom-value"));
        })
        .ok_or("création d'entrée échouée")?;
    }

    // 4. Sauvegarder (le crate ne sauve que du KDBX 4.1 : on passe la version avant)
    db.config.version = keepass_ng::DatabaseVersion::KDB4(1);
    let mut file = File::create(out)?;
    db.save(&mut file, DatabaseKey::new().with_password(PASSWORD))?;
    file.flush()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Backend 3 : crate `keepassxcr` (tynes)
// ---------------------------------------------------------------------------

fn walk_keepassxcr(group: &keepassxcr::model::Group) {
    println!("  [groupe] {}", group.name());
    for entry in group.entries() {
        println!("    [entrée] {} / user={}", entry.title(), entry.username());
    }
    for sub in group.groups() {
        walk_keepassxcr(sub);
    }
}

fn run_keepassxcr(inp: &str, out: &str) -> Result<(), Box<dyn Error>> {
    use keepassxcr::format::{Credentials, KdbxFile};
    use keepassxcr::model::Entry;
    use secrecy::SecretString;

    let creds = Credentials::password(PASSWORD);
    let mut file = KdbxFile::open(inp, &creds)?;

    println!("  version={:?}", file.version);

    // 1. Lister
    walk_keepassxcr(file.database.root());

    // 2. Modifier GitHub (notes) et Email (mot de passe)
    {
        let entry = file
            .database
            .entry_by_path_mut(&["Internet"], "GitHub")
            .ok_or("GitHub introuvable")?;
        entry.set_notes("modified-by-keepassxcr".to_string());
    }
    {
        let entry = file
            .database
            .entry_by_path_mut(&["Internet"], "Email")
            .ok_or("Email introuvable")?;
        entry.set_password(SecretString::new("new-mail-pw".to_string()));
    }

    // 3. Ajouter une entrée à la racine
    {
        let mut entry = Entry::new("Added-by-keepassxcr".to_string());
        entry.set_username("tester".to_string());
        entry.set_password(SecretString::new("added-pw".to_string()));
        entry.set_custom_field("CUSTOM_FIELD".to_string(), "custom-value".to_string(), true);
        file.database.root_mut().entries_mut().push(entry);
    }

    // 4. Sauvegarder
    file.save(out, &creds)?;
    Ok(())
}