//! Générateur de mots de passe (jeu de caractères configurable, échantillonnage
//! par rejet pour éviter les biais modulo).

use rand::Rng;
use secrecy::SecretString;

const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz"; // sans `l` (ambigu avec 1)
const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ"; // sans `I`, `O` (ambigus)
const DIGITS: &[u8] = b"23456789"; // sans 0, 1 (ambigus)
const SYMBOLS: &[u8] = b"!#$%&()*+,-.:;=?@[]^{}~";

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PasswordOptions {
    pub length: usize,
    pub lower: bool,
    pub upper: bool,
    pub digits: bool,
    pub symbols: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 20,
            lower: true,
            upper: true,
            digits: true,
            symbols: true,
        }
    }
}

impl PasswordOptions {
    fn alphabet(&self) -> Vec<u8> {
        let mut a = Vec::new();
        if self.lower {
            a.extend_from_slice(LOWER);
        }
        if self.upper {
            a.extend_from_slice(UPPER);
        }
        if self.digits {
            a.extend_from_slice(DIGITS);
        }
        if self.symbols {
            a.extend_from_slice(SYMBOLS);
        }
        a
    }
}

/// Génère un mot de passe aléatoire selon `options`.
///
/// Panique si aucun jeu de caractères n'est activé ou si `length == 0`.
pub fn generate_password(options: &PasswordOptions) -> SecretString {
    assert!(options.length > 0, "longueur doit être > 0");
    let alphabet = options.alphabet();
    assert!(!alphabet.is_empty(), "au moins un jeu de caractères doit être activé");

    let mut rng = rand::thread_rng();
    let mut out = Vec::with_capacity(options.length);
    // Borne pour l'échantillonnage par rejet : on n'accepte que les byte
    // strictement inférieurs à la plus grande multiple de `len` ≤ 256.
    let max: u16 = 256 - (256 % alphabet.len() as u16);

    while out.len() < options.length {
        let byte = rng.gen::<u8>();
        if u16::from(byte) < max {
            out.push(alphabet[(byte as usize) % alphabet.len()]);
        }
    }

    // Mélange final (Fisher-Yates) : l'ordre de génération n'implique pas
    // d'ordre dans le résultat, mais on évite tout biais structurel.
    for i in (1..out.len()).rev() {
        let j = rng.gen_range(0..=i);
        out.swap(i, j);
    }

    let s: String = out.iter().map(|&b| b as char).collect();
    SecretString::new(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::ExposeSecret;

    #[test]
    fn default_length() {
        let pw = generate_password(&PasswordOptions::default());
        assert_eq!(pw.expose_secret().len(), 20);
    }

    #[test]
    fn respects_charset() {
        let opts = PasswordOptions {
            length: 64,
            lower: true,
            upper: false,
            digits: false,
            symbols: false,
        };
        let pw = generate_password(&opts);
        assert!(pw.expose_secret().chars().all(|c| LOWER.contains(&(c as u8))));
    }

    #[test]
    fn ambiguous_chars_excluded() {
        let pw = generate_password(&PasswordOptions::default());
        assert!(!pw.expose_secret().contains(['l', 'I', 'O', '0', '1']));
    }

    #[test]
    fn only_digits() {
        let opts = PasswordOptions {
            length: 16,
            lower: false,
            upper: false,
            digits: true,
            symbols: false,
        };
        let pw = generate_password(&opts);
        assert!(pw.expose_secret().chars().all(|c| c.is_ascii_digit()));
    }
}