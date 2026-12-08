#!/usr/bin/env python3
"""Génère un .kdbx de test riche (groupes, champs protégés/custom, pièce jointe, historique).

Le fichier est créé avec pykeepass (indépendant des crates Rust testées),
ce qui permet un round-trip vérifié sans circularité.
"""
import sys
from pathlib import Path

from pykeepass import create_database

PASSWORD = "correct-horse-battery-staple"


def main(out: str) -> None:
    kp = create_database(out, password=PASSWORD)
    print(f"version={kp.version} kdf={kp.kdf_algorithm} enc={kp.encryption_algorithm}")

    root = kp.root_group

    # Groupes
    internet = kp.add_group(root, "Internet")
    perso = kp.add_group(root, "Perso")
    kp.add_group(perso, "Famille")

    # Entrée simple
    kp.add_entry(internet, "GitHub", "gloens", "ghp_secret_123",
                 url="https://github.com", notes="Compte perso GitHub")

    # Entrée avec champ custom protégé + non protégé
    e = kp.add_entry(internet, "Email", "gloens@mail.example", "mail_pw_456",
                     url="https://mail.example", notes="Webmail")
    e.set_custom_property("IMAP", "imap.mail.example:993")
    e.set_custom_property("API_TOKEN", "tok_super_secret", protect=True)

    # Entrée avec pièce jointe
    e2 = kp.add_entry(perso, "Assurance", "contract-42", "assu_pw_789",
                      notes="Contrat d'assurance")
    binary_id = kp.add_binary(data=b"FAKE PDF CONTENT " * 100)
    e2.add_attachment(binary_id, "contrat.pdf")

    # Entrée avec historique (2 anciennes versions du mot de passe)
    # save_history() capture l'état courant : on sauvegarde donc avant chaque changement.
    e3 = kp.add_entry(perso, "Banque", "gloens", "old_pw_v1", notes="Compte courant")
    e3.save_history()  # capture old_pw_v1
    e3.password = "old_pw_v2"
    e3.save_history()  # capture old_pw_v2
    e3.password = "current_pw_v3"

    kp.save()
    print(f"écrit: {out}")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "fixtures/base.kdbx")