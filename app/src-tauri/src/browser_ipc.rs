//! Pont local avec l'extension navigateur (Chrome / Firefox).
//!
//! Serveur sur socket Unix (`$XDG_RUNTIME_DIR/crypte/ipc.sock`, `0600`) :
//! appairage explicite avec confirmation dans l'UI, authentification par jeton,
//! et opérations limitées au site actif (liste d'entrées correspondantes,
//! identifiant/mot de passe à la demande, génération, enregistrement).
//!
//! Aucun secret n'est journalisé. Toute réponse d'erreur est un code stable
//! sans contenu du coffre.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use crypte_bridge::protocol::codes;
use crypte_bridge::{
    normalize_origin, read_frame, url_matches_origin, write_frame, ApiError, PairingInfo, Request,
    Response, MAX_FRAME_BYTES, PROTOCOL_VERSION,
};
use crypte_core::generator::{generate_password, PasswordOptions};
use crypte_core::vault::{EntryDraft, Vault};

use crate::AppState;

/// Demande d'appairage affichée dans l'UI (aucun secret).
#[derive(Debug, Clone, Serialize)]
pub struct PairRequestPayload {
    pub request_id: String,
    pub extension_id: String,
    pub browser: String,
    pub label: String,
}

fn api_err(code: &str, message: impl Into<String>) -> ApiError {
    ApiError::new(code, message)
}

fn parse_uuid(value: &str) -> Result<Uuid, ApiError> {
    Uuid::parse_str(value).map_err(|_| api_err(codes::BAD_REQUEST, "identifiant d'entrée invalide"))
}

fn require_origin(params: &Value) -> Result<String, ApiError> {
    let raw = params
        .get("origin")
        .and_then(Value::as_str)
        .ok_or_else(|| api_err(codes::BAD_REQUEST, "origine manquante"))?;
    normalize_origin(raw).map_err(|e| api_err(codes::INVALID_ORIGIN, e))
}

fn vault_unlocked(state: &AppState) -> Result<(), ApiError> {
    let guard = state
        .vault
        .lock()
        .map_err(|_| api_err(codes::INTERNAL, "état du coffre indisponible"))?;
    if guard.is_some() {
        Ok(())
    } else {
        Err(api_err(
            codes::LOCKED,
            "coffre verrouillé — déverrouillez Crypte",
        ))
    }
}

/// Vérifie l'appairage de l'extension (identifiant + jeton, temps constant).
fn verify_auth(state: &AppState, req: &Request) -> Result<(), ApiError> {
    let extension_id = req
        .extension_id
        .as_deref()
        .ok_or_else(|| api_err(codes::NOT_PAIRED, "extension non appairée"))?;
    let token = req
        .token
        .as_deref()
        .ok_or_else(|| api_err(codes::NOT_PAIRED, "extension non appairée"))?;
    let bridge = state
        .bridge
        .lock()
        .map_err(|_| api_err(codes::INTERNAL, "état du pont indisponible"))?;
    if bridge.pairings.verify(extension_id, token) {
        Ok(())
    } else {
        Err(api_err(
            codes::NOT_PAIRED,
            "extension non appairée ou accès révoqué",
        ))
    }
}

/// Cœur testable du traitement d'une requête (hors focus fenêtre/UI réelle).
fn handle_request_core(
    state: &AppState,
    req: Request,
    approve: &mut dyn FnMut(&PairRequestPayload) -> Result<bool, ApiError>,
) -> Response {
    let id = req.id;
    let method = req.method.as_str();
    let result: Result<Value, ApiError> = match method {
        "pair/start" => handle_pair_start(state, &req, approve),
        "status" => {
            if let Err(err) = verify_auth(state, &req) {
                Err(err)
            } else {
                let locked = state.vault.lock().map(|g| g.is_none()).unwrap_or(true);
                Ok(json!({
                    "paired": true,
                    "locked": locked,
                    "protocol": PROTOCOL_VERSION,
                    "app_version": env!("CARGO_PKG_VERSION"),
                }))
            }
        }
        "entries/match" => with_vault(state, &req, |vault, params| {
            let origin = require_origin(params)?;
            Ok(match_entries(vault, &origin))
        }),
        "entries/credential" => with_vault(state, &req, |vault, params| {
            let origin = require_origin(params)?;
            let uuid = parse_uuid(
                params
                    .get("uuid")
                    .and_then(Value::as_str)
                    .ok_or_else(|| api_err(codes::BAD_REQUEST, "uuid manquant"))?,
            )?;
            let details = vault
                .entry(uuid)
                .map_err(|_| api_err(codes::NOT_FOUND, "entrée introuvable"))?;
            let matches = details
                .info
                .url
                .as_deref()
                .is_some_and(|url| url_matches_origin(url, &origin));
            if !matches {
                return Err(api_err(
                    codes::DENIED,
                    "cette entrée ne correspond pas au site actif",
                ));
            }
            Ok(json!({
                "uuid": details.info.uuid.to_string(),
                "title": details.info.title,
                "username": details.info.username,
                "password": details.password,
            }))
        }),
        "generate" => (|| -> Result<Value, ApiError> {
            verify_auth(state, &req)?;
            vault_unlocked(state)?;
            let options_value = req.params.get("options").cloned().unwrap_or(Value::Null);
            let options: PasswordOptions = if options_value.is_null() {
                PasswordOptions::default()
            } else {
                serde_json::from_value(options_value)
                    .map_err(|_| api_err(codes::BAD_REQUEST, "options de génération invalides"))?
            };
            let password = generate_password(&options)
                .map_err(|e| api_err(codes::BAD_REQUEST, e.to_string()))?;
            use secrecy::ExposeSecret;
            Ok(json!({ "password": password.expose_secret() }))
        })(),
        "entries/save" => with_vault(state, &req, save_entry),
        "app/focus" => Ok(json!({ "ok": true })),
        _ => Err(api_err(codes::UNKNOWN_METHOD, "méthode inconnue")),
    };
    match result {
        Ok(value) => Response::ok(id, value),
        Err(err) => Response {
            id,
            result: None,
            error: Some(err),
        },
    }
}

fn clean_pair_field(raw: &str, fallback: &str, max_chars: usize) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

fn handle_pair_start(
    state: &AppState,
    req: &Request,
    approve: &mut dyn FnMut(&PairRequestPayload) -> Result<bool, ApiError>,
) -> Result<Value, ApiError> {
    vault_unlocked(state)?;
    let extension_id = req
        .extension_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| api_err(codes::BAD_REQUEST, "identifiant d'extension manquant"))?;
    if extension_id.len() > 200
        || extension_id
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(api_err(
            codes::BAD_REQUEST,
            "identifiant d'extension invalide",
        ));
    }
    let browser = clean_pair_field(
        req.params
            .get("browser")
            .and_then(Value::as_str)
            .unwrap_or("Navigateur"),
        "Navigateur",
        80,
    );
    let label = clean_pair_field(
        req.params
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or("Crypte"),
        "Crypte",
        80,
    );
    let payload = PairRequestPayload {
        request_id: Uuid::new_v4().to_string(),
        extension_id: extension_id.to_string(),
        browser: browser.clone(),
        label: label.clone(),
    };
    let allowed = approve(&payload)?;
    if !allowed {
        return Err(api_err(codes::DENIED, "appairage refusé"));
    }
    // Le coffre a pu être verrouillé pendant la confirmation.
    vault_unlocked(state)?;
    let mut bridge = state
        .bridge
        .lock()
        .map_err(|_| api_err(codes::INTERNAL, "état du pont indisponible"))?;
    let (token, info) = bridge
        .pairings
        .add(extension_id, &browser, &label)
        .map_err(|(code, message)| api_err(&code, message))?;
    Ok(json!({
        "token": token,
        "pairing": info,
        "protocol": PROTOCOL_VERSION,
    }))
}

fn with_vault<T>(
    state: &AppState,
    req: &Request,
    f: impl FnOnce(&mut Vault, &Value) -> Result<T, ApiError>,
) -> Result<T, ApiError>
where
    T: Serialize,
{
    verify_auth(state, req)?;
    let mut guard = state
        .vault
        .lock()
        .map_err(|_| api_err(codes::INTERNAL, "état du coffre indisponible"))?;
    let vault = guard
        .as_mut()
        .ok_or_else(|| api_err(codes::LOCKED, "coffre verrouillé — déverrouillez Crypte"))?;
    f(vault, &req.params)
}

fn match_entries(vault: &Vault, origin: &str) -> Value {
    let mut entries = Vec::new();
    for entry in vault.entries() {
        if entries.len() >= 50 {
            break;
        }
        if entry
            .url
            .as_deref()
            .is_some_and(|url| url_matches_origin(url, origin))
        {
            entries.push(json!({
                "uuid": entry.uuid.to_string(),
                "title": entry.title,
                "username": entry.username,
                "url": entry.url,
                "has_totp": entry.has_totp,
                "favorite": entry.favorite,
            }));
        }
    }
    json!({ "entries": entries })
}

fn save_entry(vault: &mut Vault, params: &Value) -> Result<Value, ApiError> {
    let origin = require_origin(params)?;
    let password = params
        .get("password")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| api_err(codes::BAD_REQUEST, "mot de passe manquant"))?;
    let username = params
        .get("username")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let title_param = params
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let uuid_param = params
        .get("uuid")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());

    if let Some(uuid_raw) = uuid_param {
        let uuid = parse_uuid(uuid_raw)?;
        let details = vault
            .entry(uuid)
            .map_err(|_| api_err(codes::NOT_FOUND, "entrée introuvable"))?;
        let matches = details
            .info
            .url
            .as_deref()
            .is_some_and(|url| url_matches_origin(url, &origin));
        if !matches {
            return Err(api_err(
                codes::DENIED,
                "cette entrée ne correspond pas au site actif",
            ));
        }
        let draft = EntryDraft {
            title: String::new(), // conserve le titre existant
            username: Some(username.unwrap_or_default()),
            password: Some(password.to_string()),
            url: None,
            notes: None,
            tags: None,
            custom_fields: None,
            otp: None,
            favorite: None,
        };
        vault
            .update_entry(uuid, draft)
            .map_err(|e| api_err(codes::BAD_REQUEST, e.to_string()))?;
        vault
            .save()
            .map_err(|e| api_err(codes::INTERNAL, format!("enregistrement : {e}")))?;
        return Ok(json!({
            "uuid": uuid.to_string(),
            "title": details.info.title,
            "created": false,
        }));
    }

    let title = title_param.unwrap_or_else(|| {
        // Repli : nom d'hôte de l'origine (déjà validée http/https).
        origin
            .split("://")
            .nth(1)
            .unwrap_or(&origin)
            .split('/')
            .next()
            .unwrap_or("Connexion")
            .to_string()
    });
    let draft = EntryDraft {
        title: title.clone(),
        username,
        password: Some(password.to_string()),
        url: Some(origin),
        notes: None,
        tags: None,
        custom_fields: None,
        otp: None,
        favorite: None,
    };
    let uuid = vault
        .add_entry("", draft)
        .map_err(|e| api_err(codes::BAD_REQUEST, e.to_string()))?;
    vault
        .save()
        .map_err(|e| api_err(codes::INTERNAL, format!("enregistrement : {e}")))?;
    Ok(json!({
        "uuid": uuid.to_string(),
        "title": title,
        "created": true,
    }))
}

fn focus_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Demande la confirmation de l'utilisateur dans l'UI (bloquant le thread de
/// connexion, pas l'interface).
fn request_pairing_approval(
    app: &AppHandle,
    payload: &PairRequestPayload,
) -> Result<bool, ApiError> {
    let state = app.state::<AppState>();
    let (sender, receiver) = mpsc::channel::<bool>();
    {
        let mut bridge = state
            .bridge
            .lock()
            .map_err(|_| api_err(codes::INTERNAL, "état du pont indisponible"))?;
        if bridge.pending_pair.len() >= 4 {
            return Err(api_err(
                codes::DENIED,
                "trop de demandes d'appairage en attente",
            ));
        }
        bridge
            .pending_pair
            .insert(payload.request_id.clone(), sender);
    }
    focus_main_window(app);
    if app.emit("browser-pair-request", payload.clone()).is_err() {
        if let Ok(mut bridge) = state.bridge.lock() {
            bridge.pending_pair.remove(&payload.request_id);
        }
        return Err(api_err(codes::INTERNAL, "notification UI impossible"));
    }
    let allowed = receiver
        .recv_timeout(Duration::from_secs(120))
        .unwrap_or(false);
    if let Ok(mut bridge) = state.bridge.lock() {
        bridge.pending_pair.remove(&payload.request_id);
    }
    Ok(allowed)
}

/// Traite une requête complète avec l'UI réelle.
fn handle_request(app: &AppHandle, req: Request) -> Response {
    if req.method == "app/focus" {
        focus_main_window(app);
        return Response::ok(req.id, json!({ "ok": true }));
    }
    let state = app.state::<AppState>();
    let app_for_approve = app.clone();
    let mut approve =
        |payload: &PairRequestPayload| request_pairing_approval(&app_for_approve, payload);
    handle_request_core(&state, req, &mut approve)
}

#[cfg(unix)]
fn bind_private_listener(
    dir: &std::path::Path,
    path: &std::path::Path,
) -> Result<std::os::unix::net::UnixListener, String> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    // Dossier créé/possédé par l'utilisateur uniquement (0700).
    match std::fs::symlink_metadata(dir) {
        Ok(meta) if meta.file_type().is_dir() && !meta.file_type().is_symlink() => {}
        Ok(_) => {
            return Err("chemin de socket invalide (dossier attendu)".to_string());
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        Err(e) => return Err(e.to_string()),
    }
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
        .map_err(|e| e.to_string())?;

    if std::fs::symlink_metadata(path).is_ok() {
        // Socket déjà active (autre instance) : ne pas voler sa place.
        if UnixStream::connect(path).is_ok() {
            return Err("une autre instance de Crypte écoute déjà la socket".to_string());
        }
        std::fs::remove_file(path).map_err(|e| e.to_string())?;
    }

    let listener = UnixListener::bind(path).map_err(|e| e.to_string())?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| e.to_string())?;
    Ok(listener)
}

#[cfg(unix)]
fn spawn_server(app: AppHandle) -> Result<(), String> {
    let dir = crypte_bridge::socket::socket_dir()
        .ok_or_else(|| "XDG_RUNTIME_DIR absent : pont navigateur désactivé".to_string())?;
    let path = dir.join(crypte_bridge::socket::SOCKET_FILE);
    let listener = bind_private_listener(&dir, &path)?;

    std::thread::Builder::new()
        .name("crypte-browser-ipc".into())
        .spawn(move || {
            for incoming in listener.incoming() {
                match incoming {
                    Ok(stream) => {
                        let app = app.clone();
                        std::thread::spawn(move || {
                            handle_connection(app, stream);
                        });
                    }
                    Err(_) => break,
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(unix)]
fn handle_connection(app: AppHandle, stream: std::os::unix::net::UnixStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(180)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    loop {
        let mut reader = match stream.try_clone() {
            Ok(clone) => clone,
            Err(_) => return,
        };
        let frame = match read_frame(&mut reader, MAX_FRAME_BYTES) {
            Ok(Some(frame)) => frame,
            _ => return,
        };
        let response = match serde_json::from_slice::<Request>(&frame) {
            Ok(request) => {
                let id = request.id;
                let handled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handle_request(&app, request)
                }));
                handled.unwrap_or_else(|_| {
                    Response::err(id, codes::INTERNAL, "erreur interne du pont")
                })
            }
            Err(_) => Response::err(0, codes::BAD_REQUEST, "requête JSON invalide"),
        };
        let payload = match serde_json::to_vec(&response) {
            Ok(payload) => payload,
            Err(_) => return,
        };
        let mut writer = match stream.try_clone() {
            Ok(clone) => clone,
            Err(_) => return,
        };
        if write_frame(&mut writer, &payload).is_err() {
            return;
        }
        use std::io::Write;
        let _ = writer.flush();
    }
}

#[cfg(not(unix))]
fn spawn_server(_app: AppHandle) -> Result<(), String> {
    Err("pont navigateur indisponible sur cette plateforme".to_string())
}

/// Initialise le magasin d'appairage et démarre la socket locale.
pub fn init(app: &AppHandle) -> Result<(), String> {
    let config_dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("dossier de configuration indisponible : {e}"))?;
    let file: PathBuf = config_dir.join("browser-pairings.json");
    {
        let state = app.state::<AppState>();
        let mut bridge = state
            .bridge
            .lock()
            .map_err(|_| "état du pont indisponible".to_string())?;
        bridge.pairings = crypte_bridge::PairingStore::load(&file);
    }
    spawn_server(app.clone())
}

pub fn list_pairings(state: &AppState) -> Result<Vec<PairingInfo>, String> {
    let bridge = state
        .bridge
        .lock()
        .map_err(|_| "état du pont indisponible")?;
    Ok(bridge.pairings.list())
}

pub fn revoke_pairing(state: &AppState, extension_id: &str) -> Result<Vec<PairingInfo>, String> {
    let mut bridge = state
        .bridge
        .lock()
        .map_err(|_| "état du pont indisponible")?;
    bridge
        .pairings
        .revoke(extension_id)
        .map_err(|(_, message)| message)?;
    Ok(bridge.pairings.list())
}

pub fn respond_pairing(state: &AppState, request_id: &str, allow: bool) -> Result<(), String> {
    let mut bridge = state
        .bridge
        .lock()
        .map_err(|_| "état du pont indisponible")?;
    let sender = bridge
        .pending_pair
        .remove(request_id)
        .ok_or_else(|| "demande d'appairage expirée ou inconnue".to_string())?;
    let _ = sender.send(allow);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypte_bridge::PairingStore;
    use secrecy::SecretString;

    fn pw(s: &str) -> SecretString {
        SecretString::from(s.to_string())
    }

    fn test_state() -> (AppState, Uuid) {
        let state = AppState::default();
        let mut bridge = state.bridge.lock().unwrap();
        bridge.pairings = PairingStore::in_memory();
        drop(bridge);
        let dir = tempfile::tempdir().unwrap();
        // Garde le dossier vivant pour toute la durée du test.
        let path = dir.keep().join("coffre.kdbx");
        let mut vault = Vault::create(&path, pw("master-pw")).unwrap();
        let uuid = vault
            .add_entry(
                "Internet",
                EntryDraft {
                    title: "GitHub".into(),
                    username: Some("alice".into()),
                    password: Some("s3cr3t!".into()),
                    url: Some("https://github.com".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        vault.save().unwrap();
        *state.vault.lock().unwrap() = Some(vault);
        (state, uuid)
    }

    fn req(method: &str, params: Value) -> Request {
        Request {
            id: 1,
            method: method.into(),
            params,
            token: None,
            extension_id: None,
        }
    }

    fn approve_ok(_: &PairRequestPayload) -> Result<bool, ApiError> {
        Ok(true)
    }

    fn approve_no(_: &PairRequestPayload) -> Result<bool, ApiError> {
        Ok(false)
    }

    #[test]
    fn pair_start_requires_unlocked_and_explicit_approval() {
        let (state, _) = test_state();
        let mut start = req(
            "pair/start",
            json!({ "browser": "Firefox", "label": "Crypte" }),
        );
        start.extension_id = Some("crypte@crypte.dev".into());

        let response = handle_request_core(&state, start.clone(), &mut approve_no);
        assert_eq!(response.error.unwrap().code, codes::DENIED);

        let response = handle_request_core(&state, start.clone(), &mut approve_ok);
        let result = response.result.unwrap();
        let token = result["token"].as_str().unwrap().to_string();
        assert_eq!(token.len(), 64);
        assert!(state
            .bridge
            .lock()
            .unwrap()
            .pairings
            .verify("crypte@crypte.dev", &token));

        // Coffre verrouillé : pas d'appairage possible.
        *state.vault.lock().unwrap() = None;
        let response = handle_request_core(&state, start, &mut approve_ok);
        assert_eq!(response.error.unwrap().code, codes::LOCKED);
    }

    #[test]
    fn unpaired_or_revoked_tokens_cannot_access_vault() {
        let (state, uuid) = test_state();
        let mut status = req("status", Value::Null);
        status.extension_id = Some("ext".into());
        status.token = Some("0000".into());
        assert_eq!(
            handle_request_core(&state, status, &mut approve_ok)
                .error
                .unwrap()
                .code,
            codes::NOT_PAIRED
        );

        let token = {
            let mut bridge = state.bridge.lock().unwrap();
            bridge.pairings.add("ext", "Chrome", "Crypte").unwrap().0
        };
        let credential = |token: &str| Request {
            id: 2,
            method: "entries/credential".into(),
            params: json!({ "uuid": uuid.to_string(), "origin": "https://github.com" }),
            token: Some(token.into()),
            extension_id: Some("ext".into()),
        };
        let ok = handle_request_core(&state, credential(&token), &mut approve_ok);
        assert_eq!(ok.result.unwrap()["password"], "s3cr3t!");
        assert_eq!(
            handle_request_core(&state, credential("mauvais"), &mut approve_ok)
                .error
                .unwrap()
                .code,
            codes::NOT_PAIRED
        );
        state.bridge.lock().unwrap().pairings.revoke("ext").unwrap();
        assert_eq!(
            handle_request_core(&state, credential(&token), &mut approve_ok)
                .error
                .unwrap()
                .code,
            codes::NOT_PAIRED
        );
    }

    #[test]
    fn auth_is_required_for_every_vault_operation() {
        let (state, _) = test_state();
        for (method, params) in [
            ("status", Value::Null),
            ("entries/match", json!({ "origin": "https://github.com" })),
            (
                "entries/credential",
                json!({ "uuid": Uuid::nil().to_string(), "origin": "https://github.com" }),
            ),
            (
                "entries/save",
                json!({ "origin": "https://github.com", "password": "x" }),
            ),
            ("generate", json!({})),
        ] {
            let response = handle_request_core(&state, req(method, params), &mut approve_ok);
            assert_eq!(
                response.error.expect("erreur attendue").code,
                codes::NOT_PAIRED,
                "méthode accessible sans jeton : {method}"
            );
        }
    }

    #[test]
    fn matching_and_credentials_are_scoped_to_active_origin() {
        let (state, uuid) = test_state();
        let token = state
            .bridge
            .lock()
            .unwrap()
            .pairings
            .add("ext", "Chrome", "Crypte")
            .unwrap()
            .0;
        let authed = |method: &str, params: Value| Request {
            id: 9,
            method: method.into(),
            params,
            token: Some(token.clone()),
            extension_id: Some("ext".into()),
        };

        let matched = handle_request_core(
            &state,
            authed("entries/match", json!({ "origin": "https://github.com" })),
            &mut approve_ok,
        );
        let entries = matched.result.unwrap()["entries"]
            .as_array()
            .unwrap()
            .clone();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["username"], "alice");
        assert!(entries[0].get("password").is_none());

        // Origine différente : aucune entrée listée, identifiant refusé.
        let other = handle_request_core(
            &state,
            authed("entries/match", json!({ "origin": "https://evil.example" })),
            &mut approve_ok,
        );
        assert!(other.result.unwrap()["entries"]
            .as_array()
            .unwrap()
            .is_empty());
        let denied = handle_request_core(
            &state,
            authed(
                "entries/credential",
                json!({ "uuid": uuid.to_string(), "origin": "https://evil.example" }),
            ),
            &mut approve_ok,
        );
        assert_eq!(denied.error.unwrap().code, codes::DENIED);

        // Origine invalide (file://, javascript:) refusée.
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://github.com/x",
        ] {
            let response = handle_request_core(
                &state,
                authed("entries/match", json!({ "origin": bad })),
                &mut approve_ok,
            );
            assert_eq!(response.error.unwrap().code, codes::INVALID_ORIGIN);
        }
    }

    #[test]
    fn locked_vault_blocks_reads_writes_and_generation() {
        let (state, uuid) = test_state();
        let token = state
            .bridge
            .lock()
            .unwrap()
            .pairings
            .add("ext", "Chrome", "Crypte")
            .unwrap()
            .0;
        *state.vault.lock().unwrap() = None;
        let authed = |method: &str, params: Value| Request {
            id: 3,
            method: method.into(),
            params,
            token: Some(token.clone()),
            extension_id: Some("ext".into()),
        };
        let status = handle_request_core(&state, authed("status", Value::Null), &mut approve_ok);
        assert_eq!(status.result.unwrap()["locked"], true);
        for (method, params) in [
            ("entries/match", json!({ "origin": "https://github.com" })),
            (
                "entries/credential",
                json!({ "uuid": uuid.to_string(), "origin": "https://github.com" }),
            ),
            ("generate", json!({})),
            (
                "entries/save",
                json!({ "origin": "https://github.com", "password": "pw", "username": "bob" }),
            ),
        ] {
            let response = handle_request_core(&state, authed(method, params), &mut approve_ok);
            assert_eq!(
                response.error.expect("verrouillage attendu").code,
                codes::LOCKED,
                "méthode accessible coffre verrouillé : {method}"
            );
        }
    }

    #[test]
    fn save_creates_or_updates_entry_for_origin_and_saves_vault() {
        let (state, existing) = test_state();
        let token = state
            .bridge
            .lock()
            .unwrap()
            .pairings
            .add("ext", "Chrome", "Crypte")
            .unwrap()
            .0;
        let authed = |params: Value| Request {
            id: 5,
            method: "entries/save".into(),
            params,
            token: Some(token.clone()),
            extension_id: Some("ext".into()),
        };

        // Mise à jour de l'entrée existante.
        let updated = handle_request_core(
            &state,
            authed(json!({
                "uuid": existing.to_string(),
                "origin": "https://github.com",
                "username": "alice",
                "password": "nouveau-secret",
            })),
            &mut approve_ok,
        );
        let result = updated.result.unwrap();
        assert_eq!(result["created"], false);
        assert_eq!(result["uuid"], existing.to_string());

        // Création pour un autre site.
        let created = handle_request_core(
            &state,
            authed(json!({
                "origin": "https://gitlab.example",
                "title": "GitLab",
                "username": "bob",
                "password": "pw-gitlab",
            })),
            &mut approve_ok,
        );
        let result = created.result.unwrap();
        assert_eq!(result["created"], true);
        let new_uuid = Uuid::parse_str(result["uuid"].as_str().unwrap()).unwrap();

        {
            let guard = state.vault.lock().unwrap();
            let vault = guard.as_ref().unwrap();
            assert_eq!(
                vault.entry(existing).unwrap().password.as_deref(),
                Some("nouveau-secret")
            );
            let created_details = vault.entry(new_uuid).unwrap();
            assert_eq!(created_details.info.title, "GitLab");
            assert_eq!(
                created_details.info.url.as_deref(),
                Some("https://gitlab.example")
            );
            assert!(
                !vault.is_dirty(),
                "le coffre doit être enregistré après l'ajout navigateur"
            );
        }

        // Mise à jour d'une entrée avec une autre origine → refus.
        let denied = handle_request_core(
            &state,
            authed(json!({
                "uuid": existing.to_string(),
                "origin": "https://gitlab.example",
                "password": "x",
            })),
            &mut approve_ok,
        );
        assert_eq!(denied.error.unwrap().code, codes::DENIED);

        // Mot de passe vide refusé.
        let bad = handle_request_core(
            &state,
            authed(json!({ "origin": "https://gitlab.example", "password": "" })),
            &mut approve_ok,
        );
        assert_eq!(bad.error.unwrap().code, codes::BAD_REQUEST);
    }

    #[test]
    fn generate_uses_rust_generator_and_rejects_bad_options() {
        let (state, _) = test_state();
        let token = state
            .bridge
            .lock()
            .unwrap()
            .pairings
            .add("ext", "Chrome", "Crypte")
            .unwrap()
            .0;
        let authed = |params: Value| Request {
            id: 4,
            method: "generate".into(),
            params,
            token: Some(token.clone()),
            extension_id: Some("ext".into()),
        };
        let response = handle_request_core(&state, authed(json!({})), &mut approve_ok);
        assert_eq!(
            response.result.unwrap()["password"].as_str().unwrap().len(),
            20
        );
        let bad = handle_request_core(
            &state,
            authed(
                json!({ "options": { "length": 0, "lower": true, "upper": true, "digits": true, "symbols": true } }),
            ),
            &mut approve_ok,
        );
        assert_eq!(bad.error.unwrap().code, codes::BAD_REQUEST);
    }

    #[cfg(unix)]
    #[test]
    fn socket_dir_and_file_are_private_and_active_instance_is_protected() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let socket_dir = dir.path().join("crypte");
        let socket_path = socket_dir.join("ipc.sock");
        let listener = bind_private_listener(&socket_dir, &socket_path).unwrap();
        assert_eq!(
            std::fs::metadata(&socket_dir).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(
            std::fs::metadata(&socket_path)
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        // Une autre instance ne peut pas prendre la socket active.
        let err = bind_private_listener(&socket_dir, &socket_path).unwrap_err();
        assert!(err.contains("déjà"), "erreur inattendue : {err}");

        // Après arrêt (socket orpheline), le démarrage suivant la nettoie.
        drop(listener);
        let listener = bind_private_listener(&socket_dir, &socket_path).unwrap();
        drop(std::fs::remove_file(&socket_path));
        drop(listener);
    }

    #[test]
    fn pair_respond_routes_boolean_to_pending_request() {
        let state = AppState::default();
        let (sender, receiver) = mpsc::channel();
        state
            .bridge
            .lock()
            .unwrap()
            .pending_pair
            .insert("req-1".into(), sender);
        respond_pairing(&state, "req-1", true).unwrap();
        assert!(receiver.recv().unwrap());
        assert!(respond_pairing(&state, "req-1", true).is_err());
    }
}
