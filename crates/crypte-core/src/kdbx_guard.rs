//! Validation défensive de l'en-tête KDBX avant de le confier à la crate
//! `keepass`.
//!
//! Constats :
//! - la crate `keepass` 0.18.x panique sur certaines entrées d'en-tête
//!   malformées (ex. valeur scalaire de VariantDictionary trop courte lue avec
//!   `LittleEndian::read_u64`, longueur de champ de compression < 4) ;
//! - un fichier hostile peut demander un KDF Argon2 avec des paramètres
//!   démesurés (mémoire en centaines de Gio, itérations énormes), provoquant
//!   un déni de service (OOM/CPU) au déverrouillage.
//!
//! Ce module relit donc l'en-tête (KDBX 3.x et 4.x) avec des accès bornés et
//! rejette proprement tout ce qui est malformé ou hors limites **avant**
//! `Database::parse`. Les limites sont larges pour ne pas gêner les coffres
//! légitimes, tout en protégeant la machine.

use crate::error::{Error, Result};

const KDBX_SIGNATURE: [u8; 4] = [0x03, 0xd9, 0xa2, 0x9a];
const KEEPASS_LATEST_ID: u32 = 0xb54b_fb67;

/// Taille maximale tolérée pour l'en-tête externe (hors préfixe de 12 octets).
const MAX_HEADER_BYTES: usize = 1024 * 1024; // 1 MiB

/// Limites KDF (très au-delà des réglages usuels : KeePass/KeePassXC
/// utilisent typiquement 64 MiB × 2-3 itérations pour Argon2 et ~600k-1M
/// tours pour AES-KDF).
const MAX_ARGON2_MEMORY: u64 = 1024 * 1024 * 1024; // 1 Gio
const MAX_ARGON2_ITERATIONS: u64 = 1_000;
const MAX_ARGON2_PARALLELISM: u32 = 256;
/// Travail total mémoire × itérations (octets × itérations).
const MAX_ARGON2_WORK: u64 = 16 * 1024 * 1024 * 1024; // 16 Gio
const MAX_AES_ROUNDS: u64 = 100_000_000;

const KDBX4_HEADER_KDF_PARAMS: u8 = 11;
const KDBX4_HEADER_PUBLIC_CUSTOM_DATA: u8 = 12;
const KDBX4_HEADER_OUTER_ENCRYPTION_ID: u8 = 2;
const KDBX4_HEADER_COMPRESSION_ID: u8 = 3;

const KDBX3_HEADER_OUTER_ENCRYPTION_ID: u8 = 2;
const KDBX3_HEADER_COMPRESSION_ID: u8 = 3;
const KDBX3_HEADER_TRANSFORM_ROUNDS: u8 = 6;
const KDBX3_HEADER_INNER_RANDOM_STREAM_ID: u8 = 10;

// Identifiants de KDF (UUID 16 octets) définis par le format KDBX.
const KDF_AES_KDBX3: [u8; 16] = [
    0xc9, 0xd9, 0xf3, 0x9a, 0x62, 0x8a, 0x44, 0x60, 0xbf, 0x74, 0x0d, 0x08, 0xc1, 0x8a, 0x4f, 0xea,
];
const KDF_AES_KDBX4: [u8; 16] = [
    0x7c, 0x02, 0xbb, 0x82, 0x79, 0xa7, 0x4a, 0xc0, 0x92, 0x7d, 0x11, 0x4a, 0x00, 0x64, 0x82, 0x38,
];
const KDF_ARGON2: [u8; 16] = [
    0xef, 0x63, 0x6d, 0xdf, 0x8c, 0x29, 0x44, 0x4b, 0x91, 0xf7, 0xa9, 0xa4, 0x03, 0xe3, 0x0a, 0x0c,
];
const KDF_ARGON2ID: [u8; 16] = [
    0x9e, 0x29, 0x8b, 0x19, 0x56, 0xdb, 0x47, 0x73, 0xb2, 0x3d, 0xfc, 0x3e, 0xc6, 0xf0, 0xa1, 0xe6,
];

fn invalid_header(reason: impl Into<String>) -> Error {
    Error::InvalidHeader(reason.into())
}

fn invalid_kdf(reason: impl Into<String>) -> Error {
    Error::InvalidKdf(reason.into())
}

/// Extrait un sous-slice borné (jamais de panique).
fn slice(data: &[u8], start: usize, len: usize) -> Result<&[u8]> {
    let end = start
        .checked_add(len)
        .ok_or_else(|| invalid_header("longueur dépassée"))?;
    data.get(start..end)
        .ok_or_else(|| invalid_header("en-tête KDBX tronqué"))
}

fn read_u16(data: &[u8], start: usize) -> Result<u16> {
    let bytes = slice(data, start, 2)?;
    let arr: [u8; 2] = bytes
        .try_into()
        .map_err(|_| invalid_header("lecture u16 impossible"))?;
    Ok(u16::from_le_bytes(arr))
}

fn read_u32(data: &[u8], start: usize) -> Result<u32> {
    let bytes = slice(data, start, 4)?;
    let arr: [u8; 4] = bytes
        .try_into()
        .map_err(|_| invalid_header("lecture u32 impossible"))?;
    Ok(u32::from_le_bytes(arr))
}

fn read_u64(data: &[u8], start: usize) -> Result<u64> {
    let bytes = slice(data, start, 8)?;
    let arr: [u8; 8] = bytes
        .try_into()
        .map_err(|_| invalid_header("lecture u64 impossible"))?;
    Ok(u64::from_le_bytes(arr))
}

/// Valide l'en-tête externe KDBX 3.x/4.x d'un fichier en mémoire.
pub(crate) fn validate_header(data: &[u8]) -> Result<()> {
    if data.len() < 12 {
        return Err(invalid_header("fichier trop court pour un KDBX"));
    }
    if slice(data, 0, 4)? != KDBX_SIGNATURE {
        return Err(invalid_header("signature KDBX invalide"));
    }
    let sig2 = read_u32(data, 4)?;
    if sig2 != KEEPASS_LATEST_ID {
        return Err(invalid_header(
            "format KeePass 1 / KDBX 2 non pris en charge",
        ));
    }
    let major = read_u16(data, 10)?;
    match major {
        3 => validate_kdbx3_header(data),
        4 => validate_kdbx4_header(data),
        other => Err(invalid_header(format!(
            "version majeure KDBX non prise en charge : {other}"
        ))),
    }
}

fn validate_kdbx3_header(data: &[u8]) -> Result<()> {
    let mut pos = 12usize;
    let mut transform_rounds: Option<u64> = None;

    loop {
        if pos.saturating_sub(12) > MAX_HEADER_BYTES {
            return Err(invalid_header("en-tête KDBX 3.x trop volumineux"));
        }
        let entry_type = *data
            .get(pos)
            .ok_or_else(|| invalid_header("en-tête KDBX 3.x tronqué"))?;
        let entry_len = read_u16(data, pos + 1)? as usize;
        let entry_start = pos + 3;
        let buf = slice(data, entry_start, entry_len)?;
        pos = entry_start + entry_len;

        if entry_type == 0 {
            break;
        }
        match entry_type {
            KDBX3_HEADER_OUTER_ENCRYPTION_ID => {} // comparaison de slice sûre côté crate
            KDBX3_HEADER_COMPRESSION_ID => {
                // La crate lit un u32 sans vérifier la longueur.
                if buf.len() < 4 {
                    return Err(invalid_header("champ de compression KDBX 3.x tronqué"));
                }
            }
            KDBX3_HEADER_TRANSFORM_ROUNDS => {
                if buf.len() < 8 {
                    return Err(invalid_header("TRANSFORMROUNDS KDBX 3.x tronqué"));
                }
                transform_rounds = Some(u64::from_le_bytes(
                    buf[..8]
                        .try_into()
                        .map_err(|_| invalid_header("TRANSFORMROUNDS illisible"))?,
                ));
            }
            KDBX3_HEADER_INNER_RANDOM_STREAM_ID if buf.len() < 4 => {
                return Err(invalid_header(
                    "identifiant de chiffrement interne KDBX 3.x tronqué",
                ));
            }
            _ => {}
        }
    }

    if let Some(rounds) = transform_rounds {
        if rounds == 0 || rounds > MAX_AES_ROUNDS {
            return Err(invalid_kdf(format!(
                "AES-KDF : {rounds} tours hors limites (max {MAX_AES_ROUNDS})"
            )));
        }
    }
    Ok(())
}

fn validate_kdbx4_header(data: &[u8]) -> Result<()> {
    let mut pos = 12usize;
    let mut kdf_seen = false;

    loop {
        if pos.saturating_sub(12) > MAX_HEADER_BYTES {
            return Err(invalid_header("en-tête KDBX 4.x trop volumineux"));
        }
        let entry_type = *data
            .get(pos)
            .ok_or_else(|| invalid_header("en-tête KDBX 4.x tronqué"))?;
        let entry_len = read_u32(data, pos + 1)? as usize;
        if entry_len > MAX_HEADER_BYTES {
            return Err(invalid_header("entrée d'en-tête KDBX démesurée"));
        }
        let entry_start = pos + 5;
        let buf = slice(data, entry_start, entry_len)?;
        pos = entry_start + entry_len;

        if entry_type == 0 {
            break;
        }
        match entry_type {
            KDBX4_HEADER_OUTER_ENCRYPTION_ID => {}
            KDBX4_HEADER_COMPRESSION_ID => {
                // La crate lit un u32 sans vérifier la longueur.
                if buf.len() < 4 {
                    return Err(invalid_header("champ de compression KDBX 4.x tronqué"));
                }
            }
            KDBX4_HEADER_KDF_PARAMS => {
                // Chaque entrée doit être valide : la crate parse tous les
                // doublons éventuels avant de ne retenir que le dernier.
                let fields = parse_variant_dictionary(buf)?;
                validate_kdf_limits(&fields)?;
                kdf_seen = true;
            }
            KDBX4_HEADER_PUBLIC_CUSTOM_DATA => {
                parse_variant_dictionary(buf)?;
            }
            _ => {}
        }
    }

    if !kdf_seen {
        return Err(invalid_header("paramètres KDF absents"));
    }
    Ok(())
}

#[derive(Default)]
struct KdfFields {
    uuid: Option<[u8; 16]>,
    memory: Option<u64>,
    iterations: Option<u64>,
    parallelism: Option<u32>,
    rounds: Option<u64>,
}

/// Parse un VariantDictionary KDBX en vérifiant chaque longueur (la crate
/// `keepass` 0.18.x panique si une valeur scalaire est plus courte que prévu).
fn parse_variant_dictionary(buf: &[u8]) -> Result<KdfFields> {
    if buf.len() < 2 {
        return Err(invalid_header("VariantDictionary tronqué"));
    }
    let version = read_u16(buf, 0)?;
    // Version majeure attendue : 0x0100 (même règle que la crate).
    if version & 0xff00 != 0x0100 {
        return Err(invalid_header(format!(
            "version de VariantDictionary invalide : 0x{version:04x}"
        )));
    }

    let mut fields = KdfFields::default();
    let mut pos = 2usize;

    loop {
        let value_type = *buf
            .get(pos)
            .ok_or_else(|| invalid_header("VariantDictionary sans terminateur"))?;
        pos += 1;
        if value_type == 0 {
            break;
        }

        let key_len = read_u32(buf, pos)? as usize;
        pos += 4;
        let key = slice(buf, pos, key_len)?;
        pos += key_len;

        let value_len = read_u32(buf, pos)? as usize;
        pos += 4;
        let value = slice(buf, pos, value_len)?;
        pos += value_len;

        // Contrôles de taille par type : les lectures de la crate supposent
        // la taille exacte et paniquent sinon.
        match value_type {
            0x04 => {
                if value.len() != 4 {
                    return Err(invalid_header("VariantDictionary : u32 de taille invalide"));
                }
            }
            0x05 | 0x0d => {
                if value.len() != 8 {
                    return Err(invalid_header(
                        "VariantDictionary : u64/i64 de taille invalide",
                    ));
                }
            }
            0x08 => {
                if value.len() != 1 {
                    return Err(invalid_header(
                        "VariantDictionary : booléen de taille invalide",
                    ));
                }
            }
            0x0c => {
                if value.len() != 4 {
                    return Err(invalid_header("VariantDictionary : i32 de taille invalide"));
                }
            }
            0x18 | 0x42 => {} // String / ByteArray : longueur libre (déjà bornée)
            _ => {
                return Err(invalid_header(format!(
                    "VariantDictionary : type de valeur inconnu 0x{value_type:02x}"
                )))
            }
        }

        // Seules les clés KDF nous intéressent ; le reste est déjà validé.
        let Ok(key) = std::str::from_utf8(key) else {
            continue;
        };
        match key {
            "$UUID" => {
                if value_type != 0x42 || value.len() != 16 {
                    return Err(invalid_header("UUID de KDF invalide"));
                }
                let uuid: [u8; 16] = value
                    .try_into()
                    .map_err(|_| invalid_header("UUID de KDF illisible"))?;
                fields.uuid = Some(uuid);
            }
            "M" if value_type == 0x05 => fields.memory = Some(read_u64(value, 0)?),
            "I" if value_type == 0x05 => fields.iterations = Some(read_u64(value, 0)?),
            "P" if value_type == 0x04 => fields.parallelism = Some(read_u32(value, 0)?),
            "R" if value_type == 0x05 => fields.rounds = Some(read_u64(value, 0)?),
            _ => {}
        }
    }

    Ok(fields)
}

fn validate_kdf_limits(fields: &KdfFields) -> Result<()> {
    let Some(uuid) = fields.uuid else {
        return Err(invalid_header("UUID de KDF absent"));
    };
    if uuid == KDF_ARGON2 || uuid == KDF_ARGON2ID {
        let memory = fields
            .memory
            .ok_or_else(|| invalid_header("paramètre KDF « M » absent"))?;
        let iterations = fields
            .iterations
            .ok_or_else(|| invalid_header("paramètre KDF « I » absent"))?;
        let parallelism = fields
            .parallelism
            .ok_or_else(|| invalid_header("paramètre KDF « P » absent"))?;

        let work = memory.saturating_mul(iterations);
        if memory == 0
            || memory > MAX_ARGON2_MEMORY
            || iterations == 0
            || iterations > MAX_ARGON2_ITERATIONS
            || parallelism == 0
            || parallelism > MAX_ARGON2_PARALLELISM
            || work > MAX_ARGON2_WORK
        {
            return Err(invalid_kdf(format!(
                "Argon2 hors limites (mémoire={memory} octets, itérations={iterations}, parallélisme={parallelism})"
            )));
        }
    } else if uuid == KDF_AES_KDBX3 || uuid == KDF_AES_KDBX4 {
        let rounds = fields
            .rounds
            .ok_or_else(|| invalid_header("paramètre KDF « R » absent"))?;
        if rounds == 0 || rounds > MAX_AES_ROUNDS {
            return Err(invalid_kdf(format!(
                "AES-KDF : {rounds} tours hors limites (max {MAX_AES_ROUNDS})"
            )));
        }
    }
    // UUID inconnu : laissé à la crate, qui renverra une erreur propre.
    Ok(())
}
