//! Import / export CSV et JSON du coffre.
//!
//! Les exports contiennent des secrets **en clair** (mot de passe, notes,
//! OTP, champs personnalisés) : ils sont réservés à une action explicite de
//! l'utilisateur et écrits atomiquement avec des permissions propriétaire
//! (`0600` sur Unix). Aucun export n'est déclenché automatiquement.

mod codec;
mod export;
mod import;
mod model;

pub use export::{
    export_csv, export_json, write_export_csv, write_export_json, write_private_file,
};
pub use import::{import_csv, import_json, read_import_csv, read_import_json};
pub use model::ImportReport;
