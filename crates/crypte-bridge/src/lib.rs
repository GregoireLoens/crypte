//! # crypte-bridge
//!
//! Pont local entre l'application Crypte et l'extension navigateur
//! (Chrome / Firefox) : protocole JSON encadré, validation des origines,
//! appairage par jeton et hôte de messagerie natif.
//!
//! Aucune requête réseau : tout passe par une socket Unix locale
//! (`$XDG_RUNTIME_DIR/crypte/ipc.sock`, permissions `0600`) ou les tubes
//! standard de l'hôte natif lancé par le navigateur. Le mot de passe maître et
//! le contenu du coffre ne transitent jamais ici en dehors des réponses
//! explicites de l'application (identifiants demandés pour le site actif).

pub mod native_host;
pub mod origin;
pub mod pairing;
pub mod protocol;
pub mod socket;

pub use origin::{normalize_origin, url_matches_origin};
pub use pairing::{PairingInfo, PairingStore, PairingSummary};
pub use protocol::{
    read_frame, write_frame, ApiError, Request, Response, MAX_FRAME_BYTES, PROTOCOL_VERSION,
};
