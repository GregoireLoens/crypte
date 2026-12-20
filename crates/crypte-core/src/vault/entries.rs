use keepass::db::{fields, GroupRef};
use uuid::Uuid;

use crate::error::{Error, Result};

use super::convert::{apply_draft, custom_fields_of, entry_info, join, validate_draft};
use super::model::{EntryDraft, EntryInfo, Vault};

impl Vault {
    /// Toutes les entrées du coffre, aplaties (ordre du disque).
    pub fn entries(&self) -> Vec<EntryInfo> {
        let mut out = Vec::new();
        Self::collect(&self.db.root(), "", None, &mut out);
        out
    }

    /// Recherche insensible à la casse sur titre, utilisateur, URL, notes
    /// et chemin du groupe parent.
    pub fn search(&self, query: &str) -> Vec<EntryInfo> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return self.entries();
        }
        let mut out = Vec::new();
        Self::collect(&self.db.root(), "", Some(&q), &mut out);
        out
    }

    /// Collecte les entrées aplaties ; `query = Some(q)` (déjà en minuscules)
    /// ne garde que celles dont titre, utilisateur, URL, notes, tags, champs
    /// personnalisés ou chemin du groupe contiennent `q`.
    fn collect(group: &GroupRef<'_>, prefix: &str, query: Option<&str>, out: &mut Vec<EntryInfo>) {
        // La racine (parent absent) a un chemin vide, quel que soit son nom interne.
        let path = if group.parent().is_none() {
            prefix.to_string()
        } else {
            join(prefix, &group.name)
        };
        for entry in group.entries() {
            let matches = match query {
                None => true,
                Some(q) => {
                    path.to_lowercase().contains(q)
                        || [
                            entry.get_title().unwrap_or(""),
                            entry.get_username().unwrap_or(""),
                            entry.get_url().unwrap_or(""),
                            entry.get(fields::NOTES).unwrap_or(""),
                        ]
                        .iter()
                        .any(|v| v.to_lowercase().contains(q))
                        || entry.tags.iter().any(|tag| tag.to_lowercase().contains(q))
                        || custom_fields_of(&entry).iter().any(|field| {
                            field.name.to_lowercase().contains(q)
                                || field.value.to_lowercase().contains(q)
                        })
                }
            };
            if matches {
                out.push(entry_info(&entry, &path));
            }
        }
        for sub in group.groups() {
            Self::collect(&sub, &path, query, out);
        }
    }

    /// Ajoute une entrée dans le groupe `group_path` (chaînes créées si
    /// absentes, `""` = racine). Retourne l'UUID de la nouvelle entrée.
    pub fn add_entry(&mut self, group_path: &str, draft: EntryDraft) -> Result<Uuid> {
        validate_draft(&draft)?;
        let gid = self.ensure_group(group_path)?;
        let mut group = self
            .db
            .group_mut(gid)
            .ok_or(Error::GroupNotFound(group_path.to_string()))?;
        let mut entry = group.add_entry();
        let uuid = entry.id().uuid();
        apply_draft(&mut entry, &draft);
        self.dirty = true;
        Ok(uuid)
    }

    /// Met à jour une entrée : les champs `Some` du draft écrasent, les `None`
    /// laissent la valeur existante intacte. L'état courant est archivé dans
    /// l'historique de l'entrée avant modification (comme KeePassXC).
    pub fn update_entry(&mut self, uuid: Uuid, draft: EntryDraft) -> Result<()> {
        validate_draft(&draft)?;
        let mut entry = self.entry_mut(uuid)?;
        let mut tracked = entry.track_changes();
        apply_draft(&mut tracked, &draft);
        tracked.edit(|_| {});
        self.dirty = true;
        Ok(())
    }

    /// Supprime une entrée par UUID.
    pub fn delete_entry(&mut self, uuid: Uuid) -> Result<()> {
        let entry = self.entry_mut(uuid)?;
        entry.remove();
        self.dirty = true;
        Ok(())
    }

    /// Déplace une entrée vers le groupe `target_path` (créé si absent,
    /// `""` = racine). Le déplacement est fait par la crate sur le nœud
    /// existant : historique, pièces jointes et champs custom sont conservés.
    pub fn move_entry(&mut self, uuid: Uuid, target_path: &str) -> Result<()> {
        let gid = self.entry_ref(uuid)?.parent().id();
        let target = self.ensure_group(target_path)?;
        if target == gid {
            return Ok(());
        }
        let mut entry = self.entry_mut(uuid)?;
        entry.move_to(target)?;
        self.dirty = true;
        Ok(())
    }
}
