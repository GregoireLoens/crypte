// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Mode hôte de messagerie natif : lancé par Chrome/Firefox, il relaie
    // stdio ↔ socket locale sans initialiser l'interface graphique.
    if std::env::args().skip(1).any(|arg| arg == "--native-host") {
        if let Err(error) = crypte_bridge::native_host::run() {
            eprintln!("Crypte : hôte natif arrêté : {error}");
            std::process::exit(1);
        }
        return;
    }
    crypte_app_lib::run()
}
