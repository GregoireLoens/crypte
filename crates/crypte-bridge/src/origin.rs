//! Validation des origines navigateur et rapprochement avec les URL des
//! entrées du coffre.
//!
//! Règles : seuls `http` et `https` sont acceptés ; l'origine est normalisée
//! (minuscules, punycode, port par défaut retiré). Une entrée correspond si
//! son hôte est identique (à un `www.` près) ou si l'origine active est un
//! sous-domaine de l'hôte enregistré dans l'entrée.

use url::Url;

/// Normalise une origine `http(s)://hôte[:port]` (sans chemin, requête ni
/// identifiants). Retourne une chaîne canonique ou un message d'erreur.
pub fn normalize_origin(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("origine vide".into());
    }
    if trimmed.len() > 2048 {
        return Err("origine trop longue".into());
    }
    let url = Url::parse(trimmed).map_err(|_| "origine invalide".to_string())?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err("seuls les sites http et https sont pris en charge".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("origine avec identifiants refusée".into());
    }
    if url.host_str().is_none() {
        return Err("origine sans hôte".into());
    }
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        return Err("origine avec chemin, requête ou fragment refusée".into());
    }
    Ok(url.origin().ascii_serialization())
}

fn canonical_host(host: &str) -> String {
    host.trim_end_matches('.').to_ascii_lowercase()
}

/// Hôte d'une URL d'entrée (schéma http/https, ajout de `https://` si absent).
fn entry_host(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let candidate = if trimmed.contains("://") {
        trimmed.to_string()
    } else if let Some(rest) = trimmed.strip_prefix("//") {
        format!("https:{rest}")
    } else {
        format!("https://{trimmed}")
    };
    let url = Url::parse(&candidate).ok()?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return None;
    }
    let host = url.host_str()?;
    Some(canonical_host(host))
}

/// Vrai si l'URL enregistrée dans une entrée correspond à l'origine active.
///
/// L'origine doit avoir été validée par [`normalize_origin`] au préalable
/// (une origine invalide ne correspond à rien).
pub fn url_matches_origin(entry_url: &str, normalized_origin: &str) -> bool {
    let Ok(origin) = Url::parse(normalized_origin) else {
        return false;
    };
    if origin.scheme() != "http" && origin.scheme() != "https" {
        return false;
    }
    let Some(origin_host_raw) = origin.host_str() else {
        return false;
    };
    let origin_host = canonical_host(origin_host_raw);
    let Some(entry_host) = entry_host(entry_url) else {
        return false;
    };
    if origin_host == entry_host {
        return true;
    }
    let entry_base = entry_host.strip_prefix("www.").unwrap_or(&entry_host);
    let origin_base = origin_host.strip_prefix("www.").unwrap_or(&origin_host);
    if entry_base == origin_base {
        return true;
    }
    // Sous-domaine de l'hôte enregistré (ex. entrée `example.com` pour
    // `accounts.example.com`), uniquement pour un nom de domaine (pas une IP
    // ni un TLD isolé comme `com`).
    let host_is_domain = |host: &str| {
        host.contains('.') && !host.starts_with('[') && host.parse::<std::net::IpAddr>().is_err()
    };
    if host_is_domain(entry_base) && origin_base.ends_with(&format!(".{entry_base}")) {
        return true;
    }
    if host_is_domain(&entry_host) && origin_base.ends_with(&format!(".{entry_host}")) {
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_accepts_only_clean_http_origins() {
        assert_eq!(
            normalize_origin("https://GitHub.com").unwrap(),
            "https://github.com"
        );
        assert_eq!(
            normalize_origin("https://example.com/").unwrap(),
            "https://example.com"
        );
        assert_eq!(
            normalize_origin("http://localhost:3000").unwrap(),
            "http://localhost:3000"
        );
        assert_eq!(
            normalize_origin("https://example.com:443").unwrap(),
            "https://example.com"
        );
        // IDN → punycode.
        assert_eq!(
            normalize_origin("https://exemple.fr").unwrap(),
            "https://exemple.fr"
        );
        for bad in [
            "",
            "file:///etc/passwd",
            "ftp://example.com",
            "chrome://settings",
            "javascript:alert(1)",
            "https://user:pass@example.com",
            "https://example.com/path",
            "https://example.com/?q=1",
            "https://example.com/#x",
            "pas une url",
        ] {
            assert!(normalize_origin(bad).is_err(), "origine acceptée : {bad:?}");
        }
    }

    #[test]
    fn matches_hosts_subdomains_and_www() {
        let origin = normalize_origin("https://accounts.example.com").unwrap();
        assert!(url_matches_origin("https://example.com/login", &origin));
        assert!(url_matches_origin("example.com", &origin));
        assert!(url_matches_origin("http://www.example.com", &origin));
        assert!(url_matches_origin("https://accounts.example.com", &origin));

        let origin = normalize_origin("https://example.com").unwrap();
        assert!(url_matches_origin("https://www.example.com", &origin));
        assert!(url_matches_origin("https://example.com", &origin));
        // L'inverse (entrée précise sur un sous-domaine) ne matche pas le site racine.
        assert!(!url_matches_origin("https://accounts.example.com", &origin));
        assert!(!url_matches_origin("https://evil-example.com", &origin));
        assert!(!url_matches_origin("https://example.com.evil.net", &origin));
        // TLD isolé : jamais de correspondance par suffixe.
        let origin = normalize_origin("https://foo.com").unwrap();
        assert!(!url_matches_origin("https://com", &origin));
        // IP et localhost : pas de règle de sous-domaine.
        let origin = normalize_origin("http://127.0.0.1:8080").unwrap();
        assert!(url_matches_origin("http://127.0.0.1", &origin));
        assert!(!url_matches_origin("http://10.127.0.1", &origin));
        let origin = normalize_origin("http://localhost:5173").unwrap();
        assert!(url_matches_origin("http://localhost", &origin));
        assert!(!url_matches_origin("http://evil.localhost", &origin));
    }

    #[test]
    fn rejects_non_http_or_empty_entry_urls_and_invalid_origin() {
        let origin = normalize_origin("https://example.com").unwrap();
        for url in ["", "ftp://example.com", "ssh://example.com", "mailto:a@b.c"] {
            assert!(!url_matches_origin(url, &origin), "URL acceptée : {url:?}");
        }
        assert!(!url_matches_origin(
            "https://example.com",
            "pas une origine"
        ));
        assert!(!url_matches_origin("https://example.com", "file:///etc"));
    }
}
