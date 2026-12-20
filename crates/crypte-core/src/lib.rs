//! # crypte-core
//!
//! Cœur de **Crypte** : coffre KDBX local, CRUD d'entrées, générateur de
//! mots de passe. Aucune UI, aucun réseau — conçu pour être piloté par
//! l'app Tauri (ou toute autre interface).
//!
//! ```no_run
//! use secrecy::SecretString;
//! use crypte_core::vault::{Vault, EntryDraft};
//!
//! let mut vault = Vault::create("coffre.kdbx", SecretString::new("mot de passe".into()))?;
//! let uuid = vault.add_entry("Internet", EntryDraft {
//!     title: "GitHub".into(),
//!     username: Some("gloens".into()),
//!     ..Default::default()
//! })?;
//! vault.save()?;
//! # Ok::<(), crypte_core::error::Error>(())
//! ```

pub mod audit;
pub mod error;
pub mod generator;
mod kdbx_guard;
pub mod keyfile;
pub mod password;
pub mod transfer;
pub mod vault;

pub use error::{Error, Result};
pub use keyfile::KeyFile;
pub use vault::{Credentials, EntryDetails, EntryDraft, EntryInfo, GroupInfo, Vault};
