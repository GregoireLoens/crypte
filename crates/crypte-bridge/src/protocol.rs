//! Protocole JSON encadré (4 octets de longueur + UTF-8), partagé entre la
//! socket locale et l'hôte de messagerie natif (format Chrome/Firefox).

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Version du protocole extension ↔ application.
pub const PROTOCOL_VERSION: u32 = 1;

/// Taille maximale d'un cadre (requête ou réponse) : les identifiants et
/// listes manipulés font quelques Ko ; on borne strictement pour éviter toute
/// allocation démesurée depuis une entrée malformée.
pub const MAX_FRAME_BYTES: usize = 256 * 1024;

/// Codes d'erreur stables du protocole.
pub mod codes {
    pub const BAD_REQUEST: &str = "bad_request";
    pub const NOT_PAIRED: &str = "not_paired";
    pub const LOCKED: &str = "locked";
    pub const DENIED: &str = "denied";
    pub const NOT_FOUND: &str = "not_found";
    pub const INVALID_ORIGIN: &str = "invalid_origin";
    pub const APP_UNAVAILABLE: &str = "app_unavailable";
    pub const UNKNOWN_METHOD: &str = "unknown_method";
    pub const INTERNAL: &str = "internal";
}

/// Requête entrante (extension → application).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    #[serde(default)]
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: Value,
    /// Jeton d'appairage (absent pour `pair/start`, `app/focus`, `app/open`).
    #[serde(default)]
    pub token: Option<String>,
    /// Identifiant de l'extension appelante (ex. ID Chrome ou add-on Firefox).
    #[serde(default)]
    pub extension_id: Option<String>,
}

/// Erreur applicative renvoyée à l'extension (jamais de secret dedans).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

impl ApiError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Réponse (application → extension).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Response {
    pub id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ApiError>,
}

impl Response {
    pub fn ok(id: u64, result: Value) -> Self {
        Self {
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: u64, code: &str, message: impl Into<String>) -> Self {
        Self {
            id,
            result: None,
            error: Some(ApiError::new(code, message)),
        }
    }

    pub fn is_ok(&self) -> bool {
        self.error.is_none()
    }
}

/// Lit un cadre : `None` si le flux est proprement fermé avant le préfixe.
pub fn read_frame<R: Read>(reader: &mut R, max: usize) -> io::Result<Option<Vec<u8>>> {
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_ne_bytes(len_buf) as usize;
    if len == 0 || len > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "taille de message refusée",
        ));
    }
    let mut data = vec![0u8; len];
    reader.read_exact(&mut data)?;
    Ok(Some(data))
}

/// Écrit un cadre (longueur native sur 4 octets, comme le native messaging).
pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> io::Result<()> {
    if payload.is_empty() || payload.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "taille de message refusée",
        ));
    }
    let len = (payload.len() as u32).to_ne_bytes();
    writer.write_all(&len)?;
    writer.write_all(payload)?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn frame_round_trip() {
        let mut buf = Vec::new();
        write_frame(&mut buf, b"{\"ok\":true}").unwrap();
        let mut cursor = Cursor::new(buf);
        let frame = read_frame(&mut cursor, MAX_FRAME_BYTES).unwrap().unwrap();
        assert_eq!(frame, b"{\"ok\":true}");
        assert!(read_frame(&mut cursor, MAX_FRAME_BYTES).unwrap().is_none());
    }

    #[test]
    fn frame_rejects_oversized_or_empty() {
        let mut huge = Vec::new();
        huge.extend_from_slice(&((MAX_FRAME_BYTES as u32) + 1).to_ne_bytes());
        let mut cursor = Cursor::new(huge);
        assert!(read_frame(&mut cursor, MAX_FRAME_BYTES).is_err());

        let mut zero = Cursor::new(0u32.to_ne_bytes().to_vec());
        assert!(read_frame(&mut zero, MAX_FRAME_BYTES).is_err());
        assert!(write_frame(&mut Vec::new(), b"").is_err());
    }

    #[test]
    fn response_serializes_error_without_result() {
        let response = Response::err(7, codes::LOCKED, "coffre verrouillé");
        let json = serde_json::to_string(&response).unwrap();
        assert!(json.contains("\"error\""));
        assert!(!json.contains("\"result\""));
        assert!(!response.is_ok());
    }
}
