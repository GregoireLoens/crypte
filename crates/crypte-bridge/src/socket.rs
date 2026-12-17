//! Socket Unix locale de l'application (`$XDG_RUNTIME_DIR/crypte/ipc.sock`).
//!
//! Dossier `0700`, socket `0600` : seul l'utilisateur propriétaire peut s'y
//! connecter ; l'appairage par jeton authentifie en plus l'extension.

use std::path::PathBuf;
use std::time::Duration;

use crate::protocol::{read_frame, write_frame, Request, Response, MAX_FRAME_BYTES};

/// Nom de la socket dans `$XDG_RUNTIME_DIR/crypte/`.
pub const SOCKET_FILE: &str = "ipc.sock";
pub const SOCKET_DIR: &str = "crypte";

/// Dossier de la socket (vide si `XDG_RUNTIME_DIR` absent ou vide).
pub fn socket_dir() -> Option<PathBuf> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    if runtime.is_empty() {
        return None;
    }
    Some(PathBuf::from(runtime).join(SOCKET_DIR))
}

/// Chemin complet de la socket locale.
pub fn socket_path() -> Option<PathBuf> {
    Some(socket_dir()?.join(SOCKET_FILE))
}

/// Envoie une requête sur la socket et attend la réponse (timeout 180 s pour
/// laisser le temps à une confirmation d'appairage dans l'UI).
#[cfg(unix)]
pub fn request_once(path: &std::path::Path, request: &Request) -> Result<Response, String> {
    use std::io::Write;
    use std::os::unix::net::UnixStream;

    let mut stream =
        UnixStream::connect(path).map_err(|_| "application Crypte non disponible".to_string())?;
    let timeout = Duration::from_secs(180);
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    let payload = serde_json::to_vec(request).map_err(|e| e.to_string())?;
    write_frame(&mut stream, &payload).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;
    let response_bytes = read_frame(&mut stream, MAX_FRAME_BYTES)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "réponse vide de l'application".to_string())?;
    serde_json::from_slice::<Response>(&response_bytes).map_err(|e| e.to_string())
}
