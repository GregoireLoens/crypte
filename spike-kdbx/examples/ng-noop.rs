fn main() {
    use keepass_ng::db::Database;
    use keepass_ng::DatabaseKey;
    use std::fs::File;
    let password = "correct-horse-battery-staple";
    let mut source = File::open("fixtures/base.kdbx").unwrap();
    let mut db = Database::open(&mut source, DatabaseKey::new().with_password(password)).unwrap();
    db.config.version = keepass_ng::DatabaseVersion::KDB4(1);
    let mut file = File::create("/tmp/opencode/ng-noop.kdbx").unwrap();
    db.save(&mut file, DatabaseKey::new().with_password(password)).unwrap();
    println!("saved");
}
