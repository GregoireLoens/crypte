//! Hôte de messagerie natif lancé par Chrome/Firefox (`crypte --native-host`).
//!
//! Relais minimal, sans secret persistant ni journalisation :
//! - stdin/stdout du navigateur (native messaging : 4 octets de longueur + JSON)
//! - socket Unix locale de l'application Crypte
//!
//! Seule exception : la méthode `app/open` est traitée ici pour lancer
//! l'application (chemin fourni par le lanceur installé via `CRYPTE_APPIMAGE`)
//! ou la remettre au premier plan, sans exiger que Crypte tourne déjà.

use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use zeroize::Zeroize;

use crate::protocol::{codes, read_frame, write_frame, Request, Response, MAX_FRAME_BYTES};
use crate::socket::{request_once, socket_path};

/// Boucle principale de l'hôte natif (bloquante jusqu'à fermeture du navigateur).
pub fn run() -> Result<(), String> {
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    loop {
        let Some(mut raw) = read_frame(&mut stdin, MAX_FRAME_BYTES).map_err(|e| e.to_string())?
        else {
            return Ok(());
        };
        let request: Result<Request, _> = serde_json::from_slice(&raw);
        let request = match request {
            Ok(req) => req,
            Err(_) => {
                let response = Response::err(0, codes::BAD_REQUEST, "requête JSON invalide");
                write_response(&mut stdout, &response)?;
                raw.zeroize();
                continue;
            }
        };
        if request.method == "app/open" {
            let response = handle_open_app(request.id);
            write_response(&mut stdout, &response)?;
            raw.zeroize();
            continue;
        }
        let response_bytes = forward_to_app(&raw);
        match response_bytes {
            Ok(mut bytes) => {
                if write_frame(&mut stdout, &bytes).is_err() {
                    bytes.zeroize();
                    return Err("écriture stdout fermée".into());
                }
                bytes.zeroize();
            }
            Err(message) => {
                let response = Response::err(request.id, codes::APP_UNAVAILABLE, message);
                write_response(&mut stdout, &response)?;
            }
        }
        raw.zeroize();
    }
}

fn write_response<W: Write>(writer: &mut W, response: &Response) -> Result<(), String> {
    let mut payload = serde_json::to_vec(response).map_err(|e| e.to_string())?;
    let result = write_frame(writer, &payload).map_err(|e| e.to_string());
    payload.zeroize();
    result
}

/// Transmet le cadre brut à l'application et retourne sa réponse brute.
#[cfg(unix)]
fn forward_to_app(raw: &[u8]) -> Result<Vec<u8>, String> {
    let path = socket_path().ok_or_else(|| "socket locale indisponible".to_string())?;
    let mut stream = connect_socket(&path)?;
    write_frame(&mut stream, raw).map_err(|e| e.to_string())?;
    stream.flush().map_err(|e| e.to_string())?;
    let response = read_frame(&mut stream, MAX_FRAME_BYTES)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "réponse vide de l'application".to_string())?;
    Ok(response)
}

#[cfg(not(unix))]
fn forward_to_app(_raw: &[u8]) -> Result<Vec<u8>, String> {
    Err("socket locale non prise en charge sur cette plateforme".into())
}

#[cfg(unix)]
fn connect_socket(path: &Path) -> Result<std::os::unix::net::UnixStream, String> {
    let stream = std::os::unix::net::UnixStream::connect(path)
        .map_err(|_| "application Crypte non disponible".to_string())?;
    let timeout = Duration::from_secs(180);
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|e| e.to_string())?;
    Ok(stream)
}

/// `app/open` : remet Crypte au premier plan, ou lance l'application si elle
/// est absente, puis confirme que la socket répond.
fn handle_open_app(id: u64) -> Response {
    let Some(path) = socket_path() else {
        return Response::err(
            id,
            codes::APP_UNAVAILABLE,
            "socket locale indisponible (XDG_RUNTIME_DIR manquant)",
        );
    };
    if focus_existing(&path).is_ok() {
        return Response::ok(id, serde_json::json!({ "ok": true, "launched": false }));
    }
    #[cfg(unix)]
    {
        match launch_app() {
            Ok(()) => {}
            Err(message) => {
                return Response::err(
                    id,
                    codes::APP_UNAVAILABLE,
                    format!("impossible de lancer Crypte : {message}"),
                )
            }
        }
        // Laisse à l'application le temps d'ouvrir sa fenêtre et sa socket.
        for _ in 0..80 {
            if focus_existing(&path).is_ok() {
                return Response::ok(id, serde_json::json!({ "ok": true, "launched": true }));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Response::err(
            id,
            codes::APP_UNAVAILABLE,
            "Crypte n'a pas répondu après lancement",
        )
    }
    #[cfg(not(unix))]
    {
        Response::err(id, codes::APP_UNAVAILABLE, "plateforme non prise en charge")
    }
}

fn focus_existing(path: &Path) -> Result<(), String> {
    let request = Request {
        id: 1,
        method: "app/focus".into(),
        params: Value::Null,
        token: None,
        extension_id: None,
    };
    let response = request_once(path, &request)?;
    if response.is_ok() {
        Ok(())
    } else {
        Err("focus refusé".into())
    }
}

#[cfg(unix)]
fn launch_app() -> Result<(), String> {
    use std::process::{Command, Stdio};

    let appimage = std::env::var_os("CRYPTE_APPIMAGE")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| "lanceur Crypte introuvable (CRYPTE_APPIMAGE non défini)".to_string())?;
    // `APPIMAGE_EXTRACT_AND_RUN=1` fonctionne avec ou sans FUSE.
    Command::new(&appimage)
        .env("APPIMAGE_EXTRACT_AND_RUN", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
