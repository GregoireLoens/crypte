use keepass::db::{GroupId, GroupRef};
use keepass::Database;

use crate::error::{Error, Result};

use super::convert::join;
use super::model::{GroupInfo, Vault};

impl Vault {
    /// Tous les groupes du coffre en ordre préfixe (parent avant enfants),
    /// profondeurs et compteurs inclus — y compris les groupes vides,
    /// pour reconstruire l'arborescence côté UI.
    pub fn groups(&self) -> Vec<GroupInfo> {
        let mut out = Vec::new();
        for sub in self.db.root().groups() {
            Self::collect_groups(&sub, "", 0, &mut out);
        }
        out
    }

    /// Réserve la place du parent pour conserver l'ordre préfixe, puis calcule
    /// son total au retour des enfants (agrégation post-ordre). Chaque nœud n'est
    /// ainsi parcouru qu'une fois, contrairement à un comptage récursif par groupe.
    fn collect_groups(
        group: &GroupRef<'_>,
        prefix: &str,
        depth: usize,
        out: &mut Vec<GroupInfo>,
    ) -> usize {
        let path = join(prefix, &group.name);
        let entries = group.entries().count();
        let index = out.len();
        out.push(GroupInfo {
            name: group.name.clone(),
            path: path.clone(),
            depth,
            entries,
            total_entries: 0,
        });

        let mut total_entries = entries;
        for sub in group.groups() {
            total_entries += Self::collect_groups(&sub, &path, depth + 1, out);
        }
        if let Some(info) = out.get_mut(index) {
            info.total_entries = total_entries;
        }
        total_entries
    }

    /// Chemin complet d'un groupe (racine = "").
    pub(super) fn group_path(&self, gid: GroupId) -> String {
        let mut parts: Vec<String> = Vec::new();
        let mut current = Some(gid);
        while let Some(id) = current {
            let g = match self.db.group(id) {
                Some(g) => g,
                None => break,
            };
            if g.parent().is_none() {
                break; // racine atteinte
            }
            parts.push(g.name.clone());
            current = g.parent().map(|p| p.id());
        }
        parts.reverse();
        parts.join("/")
    }

    /// Crée le groupe `path` (`A/B/C`, segments créés si absents).
    /// Le chemin doit être non vide (la racine n'est pas un groupe créable).
    pub fn create_group(&mut self, path: &str) -> Result<()> {
        if path.split('/').all(|s| s.trim().is_empty()) {
            return Err(Error::InvalidGroupOperation("chemin de groupe vide".into()));
        }
        self.ensure_group(path)?;
        self.dirty = true;
        Ok(())
    }

    /// Renomme le groupe `path` (dernier segment remplacé par `new_name`).
    /// Refuse la racine, un nom vide ou contenant `/`, et les collisions
    /// avec un dossier sibling (les chemins doivent rester non ambigus).
    pub fn rename_group(&mut self, path: &str, new_name: &str) -> Result<()> {
        let name = new_name.trim();
        if name.is_empty() || name.contains('/') {
            return Err(Error::InvalidGroupOperation(
                "nom de groupe vide ou contenant « / »".into(),
            ));
        }
        let gid = self
            .find_group(path)
            .filter(|id| *id != self.db.root().id())
            .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
        let parent_id = {
            let g = self
                .db
                .group(gid)
                .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
            g.parent().map(|p| p.id())
        }
        .ok_or_else(|| Error::InvalidGroupOperation("racine non renommable".into()))?;
        let parent = self
            .db
            .group(parent_id)
            .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
        let collision = parent.groups().any(|sibling| {
            sibling.id() != gid && sibling.name.to_lowercase() == name.to_lowercase()
        });
        if collision {
            return Err(Error::InvalidGroupOperation(format!(
                "un dossier « {name} » existe déjà ici"
            )));
        }
        let mut group = self
            .db
            .group_mut(gid)
            .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
        group.name = name.to_string();
        self.dirty = true;
        Ok(())
    }

    /// Supprime le groupe `path` et tout son contenu (sous-groupes et
    /// entrées incluses). La racine ne peut pas être supprimée.
    pub fn delete_group(&mut self, path: &str) -> Result<()> {
        let gid = self
            .find_group(path)
            .filter(|id| *id != self.db.root().id())
            .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
        let group = self
            .db
            .group_mut(gid)
            .ok_or_else(|| Error::GroupNotFound(path.to_string()))?;
        group.remove();
        self.dirty = true;
        Ok(())
    }

    /// Enfant de `parent` nommé `name` (comparaison insensible à la casse).
    fn child_group(db: &Database, parent: GroupId, name: &str) -> Option<GroupId> {
        db.group(parent)?
            .groups()
            .find(|g| g.name.to_lowercase() == name.trim().to_lowercase())
            .map(|g| g.id())
    }

    /// ID du groupe `path` (`A/B/C`, insensible à la casse), `""` = racine.
    fn find_group(&self, path: &str) -> Option<GroupId> {
        let mut current = self.db.root().id();
        for part in path.split('/').filter(|s| !s.trim().is_empty()) {
            current = Self::child_group(&self.db, current, part)?;
        }
        Some(current)
    }

    /// Retourne l'ID du groupe `path` (`A/B/C`, insensible à la casse),
    /// en créant les groupes manquants. `""` = racine.
    pub(super) fn ensure_group(&mut self, path: &str) -> Result<GroupId> {
        let mut current = self.db.root().id();
        for part in path.split('/').filter(|s| !s.trim().is_empty()) {
            let part = part.trim();
            let existing = Self::child_group(&self.db, current, part);
            current = match existing {
                Some(id) => id,
                None => {
                    let mut group = self
                        .db
                        .group_mut(current)
                        .ok_or(Error::GroupNotFound(current.to_string()))?;
                    let mut new = group.add_group();
                    new.name = part.to_string();
                    new.id()
                }
            };
        }
        Ok(current)
    }
}
