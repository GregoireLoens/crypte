#!/usr/bin/env python3
"""Vérifie le round-trip : rouvre un .kdbx écrit par un backend Rust avec pykeepass
et contrôle que rien n'a été perdu ni corrompu."""
import sys

from pykeepass import PyKeePass

PASSWORD = "correct-horse-battery-staple"
EXPECTED_ORIGINALS = {"GitHub", "Email", "Assurance", "Banque"}


def main(path: str, backend: str) -> None:
    kp = PyKeePass(path, password=PASSWORD)
    errors = []

    def check(cond: bool, msg: str) -> None:
        status = "OK " if cond else "KO "
        print(f"  [{status}] {msg}")
        if not cond:
            errors.append(msg)

    titles = {e.title for e in kp.entries}
    print(f"version={kp.version} kdf={kp.kdf_algorithm} enc={kp.encryption_algorithm}")
    print(f"entrées: {sorted(titles)}")

    is_base = backend == "base"

    # 1. Toutes les entrées originales sont préservées
    check(EXPECTED_ORIGINALS <= titles, f"entrées originales préservées ({sorted(EXPECTED_ORIGINALS)})")

    if not is_base:
        # 2. La nouvelle entrée existe
        check(f"Added-by-{backend}" in titles, f"nouvelle entrée 'Added-by-{backend}' présente")

        # 3. Modification appliquée (notes de GitHub)
        gh = kp.find_entries(title="GitHub", first=True)
        check(gh is not None and gh.notes == f"modified-by-{backend}", "notes de GitHub modifiées")

        # 4. Mot de passe modifié
        mail = kp.find_entries(title="Email", first=True)
        check(mail is not None and mail.password == "new-mail-pw", "mot de passe d'Email modifié")

    # 5. Champs custom protégés intacts
    mail = kp.find_entries(title="Email", first=True)
    check(mail is not None and mail.get_custom_property("IMAP") == "imap.mail.example:993",
          "champ custom IMAP intact")
    check(mail is not None and mail.get_custom_property("API_TOKEN") == "tok_super_secret",
          "champ custom protégé API_TOKEN intact")
    check(mail is not None and mail.is_custom_property_protected("API_TOKEN"),
          "API_TOKEN toujours protégé")

    # 6. Pièce jointe intacte
    assu = kp.find_entries(title="Assurance", first=True)
    check(assu is not None, "entrée Assurance présente")
    if assu is not None:
        atts = {a.filename: bytes(kp.binaries[a.id]) for a in assu.attachments}
        check("contrat.pdf" in atts, "pièce jointe contrat.pdf présente")
        check(atts.get("contrat.pdf") == b"FAKE PDF CONTENT " * 100, "contenu de la pièce jointe intact")

    # 7. Historique intact
    banque = kp.find_entries(title="Banque", first=True)
    check(banque is not None and banque.password == "current_pw_v3", "mot de passe courant de Banque intact")
    if banque is not None:
        hist = list(banque.history)
        check(len(hist) == 2, f"historique de Banque conservé ({len(hist)} versions)")
        if len(hist) == 2:
            hPasswords = sorted(h.password for h in hist)
            check(hPasswords == ["old_pw_v1", "old_pw_v2"], f"versions historique intactes: {hPasswords}")

    # 8. Structure de groupes
    groups = {g.name for g in kp.groups}
    check({"Internet", "Perso", "Famille"} <= groups, f"groupes préservés: {sorted(groups)}")

    print(f"\n{'ÉCHEC' if errors else 'SUCCÈS'} [{backend}] : {len(errors)} erreur(s)")
    sys.exit(1 if errors else 0)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else "?")