//! Primitive interne d'écriture atomique de fichiers privés.
//!
//! Le temporaire est créé avec `create_new` dans le répertoire de la cible et
//! passe en `0600` avant que le writer ne reçoive le moindre octet sensible.
//! Une garde RAII ne nettoie que le temporaire dont elle a effectivement obtenu
//! la création ; elle le ferme puis le supprime sur erreur ou panique pendant
//! le déroulement de pile. Comme tout garde RAII, elle ne peut rien nettoyer
//! après un `abort` ou un crash brutal du processus.
//!
//! La publication est le point de commit. Les métadonnées sont lues avant ce
//! point et aucune erreur de nettoyage postérieur n'est transformée en échec de
//! l'opération. La suppression d'un temporaire après un repli par lien physique
//! et les erreurs rencontrées dans `Drop` restent donc *best-effort*. Le
//! répertoire parent n'est pas synchronisé : la durabilité du renommage après
//! un crash système n'est pas garantie par cette primitive.

use std::ffi::{OsStr, OsString};
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use uuid::Uuid;

const MAX_TEMP_ATTEMPTS: usize = 128;

/// Politique de publication de la cible.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WriteMode {
    /// Remplace atomiquement la cible, comme les anciens chemins de sauvegarde.
    Replace,
    /// Publie seulement si la cible n'existe pas, sans fenêtre de réservation.
    CreateNew,
}

/// Écrit `target` via un temporaire privé unique, puis le synchronise et le publie.
///
/// Le type d'erreur reste celui de l'appelant : ce module ne dépend ainsi ni de
/// `error.rs`, ni de `vault`, ni de `transfer`, ce qui évite tout cycle de modules.
pub(crate) fn write<E>(
    target: &Path,
    mode: WriteMode,
    writer: impl FnOnce(&mut File) -> Result<(), E>,
) -> Result<Metadata, E>
where
    E: From<io::Error>,
{
    let mut name = || {
        let mut token = OsString::from(std::process::id().to_string());
        token.push("-");
        token.push(Uuid::new_v4().simple().to_string());
        token
    };
    write_with_ops(target, mode, &SystemOps, &mut name, writer)
}

fn write_with_ops<E>(
    target: &Path,
    mode: WriteMode,
    ops: &dyn Ops,
    name: &mut dyn FnMut() -> OsString,
    writer: impl FnOnce(&mut File) -> Result<(), E>,
) -> Result<Metadata, E>
where
    E: From<io::Error>,
{
    let mut atomic = AtomicFile::create(target, mode, ops, name).map_err(E::from)?;
    // En cas d'erreur ou de panique, `atomic` est droppé pendant le déroulement
    // de pile.
    writer(atomic.file_mut())?;
    atomic.commit().map_err(E::from)
}

struct AtomicFile<'a> {
    ops: &'a dyn Ops,
    file: Option<File>,
    temp_path: PathBuf,
    target_path: PathBuf,
    mode: WriteMode,
    armed: bool,
}

impl<'a> AtomicFile<'a> {
    fn create(
        target: &Path,
        mode: WriteMode,
        ops: &'a dyn Ops,
        name: &mut dyn FnMut() -> OsString,
    ) -> io::Result<Self> {
        let mut last_collision = None;
        for _ in 0..MAX_TEMP_ATTEMPTS {
            let token = name();
            let temp_path = temporary_path(target, &token)?;
            match open_temp(&temp_path) {
                Ok(file) => {
                    // La garde est armée immédiatement après le seul `open` qui
                    // a réussi. Un chemin préexistant n'entre jamais dans un Drop.
                    let atomic = Self {
                        ops,
                        file: Some(file),
                        temp_path,
                        target_path: target.to_path_buf(),
                        mode,
                        armed: true,
                    };
                    // OpenOptions applique déjà 0600 à la création ; ce second
                    // réglage impose le mode exact malgré un umask restrictif.
                    ops.set_permissions(atomic.file())?;
                    return Ok(atomic);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    last_collision = Some(error);
                }
                Err(error) => return Err(error),
            }
        }
        Err(last_collision.unwrap_or_else(|| {
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "impossible de réserver un temporaire unique",
            )
        }))
    }

    fn file(&self) -> &File {
        self.file
            .as_ref()
            .expect("le fichier atomique est présent pendant la création")
    }

    fn file_mut(&mut self) -> &mut File {
        self.file
            .as_mut()
            .expect("le fichier atomique est présent pendant l'écriture")
    }

    fn commit(mut self) -> io::Result<Metadata> {
        let metadata = {
            let file = self
                .file
                .as_mut()
                .expect("le fichier atomique est présent avant le commit");
            self.ops.flush(file)?;
            self.ops.sync_all(file)?;
            // Notamment utile aux instantanés : les métadonnées sont obtenues
            // avant le renommage, sans lecture faillible après la publication.
            self.ops.metadata(file)?
        };
        // Fermer avant rename conserve le comportement des anciens chemins et
        // permet le nettoyage/renommage sur les plateformes qui l'exigent.
        drop(self.file.take());

        match self
            .ops
            .publish(&self.temp_path, &self.target_path, self.mode)?
        {
            Published::Renamed => {
                // Aucune opération faillible entre le rename réussi et le désarmement.
                self.armed = false;
            }
            Published::Linked => {
                // Le lien physique a publié la cible complète. Supprimer l'ancien
                // nom est du nettoyage post-commit : ne jamais retourner son erreur.
                match std::fs::remove_file(&self.temp_path) {
                    Ok(()) => self.armed = false,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        self.armed = false;
                    }
                    Err(_) => {
                        // La garde reste armée et Drop retente une dernière fois.
                    }
                }
            }
        }
        Ok(metadata)
    }
}

impl Drop for AtomicFile<'_> {
    fn drop(&mut self) {
        drop(self.file.take());
        if self.armed {
            // Drop ne peut pas remonter d'erreur sans masquer l'erreur d'origine
            // ou interrompre le déroulement de pile : le nettoyage est best-effort.
            let _ = std::fs::remove_file(&self.temp_path);
        }
    }
}

fn temporary_path(target: &Path, token: &OsStr) -> io::Result<PathBuf> {
    let file_name = target.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "la cible doit avoir un nom de fichier",
        )
    })?;
    let parent = target
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut name = OsString::from(".");
    name.push(file_name);
    name.push(".");
    name.push(token);
    name.push(".tmp");
    Ok(parent.join(name))
}

fn open_temp(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        // Appliqué par le noyau à la création, avant tout octet du writer.
        options.mode(0o600);
    }
    options.open(path)
}

#[cfg(unix)]
fn set_private(file: &File) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn set_private(_file: &File) -> io::Result<()> {
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Published {
    Renamed,
    Linked,
}

trait Ops {
    fn set_permissions(&self, file: &File) -> io::Result<()> {
        set_private(file)
    }

    fn flush(&self, file: &mut File) -> io::Result<()> {
        file.flush()
    }

    fn sync_all(&self, file: &File) -> io::Result<()> {
        file.sync_all()
    }

    fn metadata(&self, file: &File) -> io::Result<Metadata> {
        file.metadata()
    }

    fn publish(&self, from: &Path, to: &Path, mode: WriteMode) -> io::Result<Published> {
        publish(from, to, mode)
    }
}

struct SystemOps;

impl Ops for SystemOps {}

fn publish(from: &Path, to: &Path, mode: WriteMode) -> io::Result<Published> {
    match mode {
        WriteMode::Replace => {
            std::fs::rename(from, to)?;
            Ok(Published::Renamed)
        }
        WriteMode::CreateNew => publish_new(from, to),
    }
}

#[cfg(target_os = "linux")]
fn publish_new(from: &Path, to: &Path) -> io::Result<Published> {
    const EINVAL: i32 = 22;
    const ENOSYS: i32 = 38;
    const EOPNOTSUPP: i32 = 95;

    match rename_noreplace(from, to) {
        Ok(()) => Ok(Published::Renamed),
        Err(error)
            if matches!(
                error.raw_os_error(),
                Some(EINVAL) | Some(ENOSYS) | Some(EOPNOTSUPP)
            ) =>
        {
            // Noyau/filesystem sans RENAME_NOREPLACE : le lien physique est une
            // publication atomique sans écrasement dans le même répertoire.
            std::fs::hard_link(from, to)?;
            Ok(Published::Linked)
        }
        Err(error) => Err(error),
    }
}

#[cfg(not(target_os = "linux"))]
fn publish_new(from: &Path, to: &Path) -> io::Result<Published> {
    // `hard_link` échoue au lieu d'écraser si la cible existe déjà.
    std::fs::hard_link(from, to)?;
    Ok(Published::Linked)
}

#[cfg(target_os = "linux")]
fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int};
    use std::os::unix::ffi::OsStrExt;

    const AT_FDCWD: c_int = -100;
    const RENAME_NOREPLACE: u32 = 1;

    extern "C" {
        fn renameat2(
            olddirfd: c_int,
            oldpath: *const c_char,
            newdirfd: c_int,
            newpath: *const c_char,
            flags: u32,
        ) -> c_int;
    }

    let from = CString::new(from.as_os_str().as_bytes()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "chemin source contenant un octet nul",
        )
    })?;
    let to = CString::new(to.as_os_str().as_bytes()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "chemin cible contenant un octet nul",
        )
    })?;
    // SAFETY: les deux CString sont vivants pendant l'appel, leurs pointeurs sont
    // terminés par NUL, et AT_FDCWD/RENAME_NOREPLACE sont les valeurs Linux ABI.
    let result = unsafe {
        renameat2(
            AT_FDCWD,
            from.as_ptr(),
            AT_FDCWD,
            to.as_ptr(),
            RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::Barrier;
    use std::thread;

    use super::*;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Stage {
        Save,
        Permissions,
        Flush,
        SyncAll,
        Metadata,
        Rename,
    }

    struct FailOps(Stage);

    impl FailOps {
        fn check(&self, stage: Stage) -> io::Result<()> {
            if self.0 == stage {
                Err(io::Error::other(format!("échec injecté : {stage:?}")))
            } else {
                Ok(())
            }
        }
    }

    impl Ops for FailOps {
        fn set_permissions(&self, file: &File) -> io::Result<()> {
            self.check(Stage::Permissions)?;
            SystemOps.set_permissions(file)
        }

        fn flush(&self, file: &mut File) -> io::Result<()> {
            self.check(Stage::Flush)?;
            SystemOps.flush(file)
        }

        fn sync_all(&self, file: &File) -> io::Result<()> {
            self.check(Stage::SyncAll)?;
            SystemOps.sync_all(file)
        }

        fn metadata(&self, file: &File) -> io::Result<Metadata> {
            self.check(Stage::Metadata)?;
            SystemOps.metadata(file)
        }

        fn publish(&self, from: &Path, to: &Path, mode: WriteMode) -> io::Result<Published> {
            self.check(Stage::Rename)?;
            SystemOps.publish(from, to, mode)
        }
    }

    fn assert_no_temporaries(dir: &Path) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name();
            assert!(
                !name.to_string_lossy().contains(".tmp"),
                "temporaire résiduel : {}",
                entry.path().display()
            );
        }
    }

    #[test]
    fn preexisting_temp_is_preserved_when_retrying_with_a_unique_name() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("cible.bin");
        std::fs::write(&target, b"ancien").unwrap();
        let occupied = temporary_path(&target, OsStr::new("occupé")).unwrap();
        let fresh = temporary_path(&target, OsStr::new("neuf")).unwrap();
        std::fs::write(&occupied, b"ne pas toucher").unwrap();

        let mut names = VecDeque::from([OsString::from("occupé"), OsString::from("neuf")]);
        let mut name = || {
            names
                .pop_front()
                .unwrap_or_else(|| OsString::from("inutilisé"))
        };
        write_with_ops(
            &target,
            WriteMode::Replace,
            &SystemOps,
            &mut name,
            |file| -> io::Result<()> {
                file.write_all(b"nouveau")?;
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(std::fs::read(&target).unwrap(), b"nouveau");
        assert_eq!(std::fs::read(&occupied).unwrap(), b"ne pas toucher");
        assert!(!fresh.exists());
    }

    #[test]
    fn exhausted_temp_collisions_never_delete_the_preexisting_file() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("cible.bin");
        std::fs::write(&target, b"ancien").unwrap();
        let occupied = temporary_path(&target, OsStr::new("occupé")).unwrap();
        std::fs::write(&occupied, b"ne pas toucher").unwrap();

        let mut name = || OsString::from("occupé");
        let error = write_with_ops(
            &target,
            WriteMode::Replace,
            &SystemOps,
            &mut name,
            |file| -> io::Result<()> {
                file.write_all(b"nouveau")?;
                Ok(())
            },
        )
        .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&target).unwrap(), b"ancien");
        assert_eq!(std::fs::read(&occupied).unwrap(), b"ne pas toucher");
    }

    #[test]
    fn save_flush_sync_metadata_and_rename_failures_preserve_target_and_clean_temp() {
        for stage in [
            Stage::Save,
            Stage::Permissions,
            Stage::Flush,
            Stage::SyncAll,
            Stage::Metadata,
            Stage::Rename,
        ] {
            let dir = tempfile::tempdir().unwrap();
            let target = dir.path().join("cible.bin");
            std::fs::write(&target, b"original").unwrap();
            let temp = temporary_path(&target, OsStr::new("panne")).unwrap();
            let ops = FailOps(stage);
            let mut name = || OsString::from("panne");
            let mut writer_called = false;

            let result = write_with_ops(
                &target,
                WriteMode::Replace,
                &ops,
                &mut name,
                |file| -> io::Result<()> {
                    writer_called = true;
                    file.write_all(b"ecriture partielle")?;
                    if stage == Stage::Save {
                        Err(io::Error::other("échec injecté : Database::save"))
                    } else {
                        Ok(())
                    }
                },
            );

            assert!(result.is_err(), "étape {stage:?} devrait échouer");
            assert_eq!(writer_called, stage != Stage::Permissions);
            assert_eq!(
                std::fs::read(&target).unwrap(),
                b"original",
                "cible modifiée à l'étape {stage:?}"
            );
            assert!(!temp.exists(), "temporaire résiduel à l'étape {stage:?}");
            assert_no_temporaries(dir.path());
        }
    }

    #[test]
    fn panic_in_the_writer_cleans_the_owned_temp_and_preserves_target() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("cible.bin");
        std::fs::write(&target, b"original").unwrap();
        let temp = temporary_path(&target, OsStr::new("panique")).unwrap();
        let mut name = || OsString::from("panique");

        let result = catch_unwind(AssertUnwindSafe(|| {
            let _result: io::Result<Metadata> = write_with_ops(
                &target,
                WriteMode::Replace,
                &SystemOps,
                &mut name,
                |file| -> io::Result<()> {
                    file.write_all(b"partiel")?;
                    panic!("panique injectée");
                },
            );
        }));

        assert!(result.is_err());
        assert_eq!(std::fs::read(&target).unwrap(), b"original");
        assert!(!temp.exists());
        assert_no_temporaries(dir.path());
    }

    #[cfg(unix)]
    #[test]
    fn permissions_are_owner_only_before_the_first_sensitive_byte() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("cible.bin");
        std::fs::write(&target, b"original").unwrap();
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o644)).unwrap();
        let temp = temporary_path(&target, OsStr::new("permissions")).unwrap();
        let mut name = || OsString::from("permissions");
        let mut mode_in_writer = None;

        write_with_ops(
            &target,
            WriteMode::Replace,
            &SystemOps,
            &mut name,
            |file| -> io::Result<()> {
                // Ces deux lectures ont lieu avant write_all : elles vérifient le
                // descripteur et le chemin réellement visible dans le répertoire.
                mode_in_writer = Some(file.metadata()?.permissions().mode() & 0o777);
                assert_eq!(
                    std::fs::metadata(&temp)?.permissions().mode() & 0o777,
                    0o600
                );
                file.write_all(b"secret")?;
                Ok(())
            },
        )
        .unwrap();

        assert_eq!(mode_in_writer, Some(0o600));
        assert_eq!(
            std::fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(!temp.exists());
    }

    #[test]
    fn concurrent_replace_writers_leave_one_complete_payload_and_no_temp() {
        const WRITERS: usize = 8;
        const PAYLOAD_LEN: usize = 64 * 1024;

        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("cible.bin");
        std::fs::write(&target, b"original").unwrap();
        let barrier = Barrier::new(WRITERS);

        let results = thread::scope(|scope| {
            let mut handles = Vec::new();
            for index in 0..WRITERS {
                let target = &target;
                let barrier = &barrier;
                handles.push(scope.spawn(move || {
                    barrier.wait();
                    let payload = vec![index as u8 + 1; PAYLOAD_LEN];
                    write(target, WriteMode::Replace, |file| -> io::Result<()> {
                        file.write_all(&payload)?;
                        Ok(())
                    })
                    .map(|_| ())
                }));
            }
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect::<Vec<_>>()
        });

        assert!(results.into_iter().all(|result| result.is_ok()));
        let data = std::fs::read(&target).unwrap();
        assert_eq!(data.len(), PAYLOAD_LEN);
        assert!((1..=WRITERS as u8).any(|value| data.iter().all(|byte| *byte == value)));
        assert_no_temporaries(dir.path());
    }

    #[test]
    fn create_new_on_an_existing_target_preserves_it_and_cleans_temp() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("cible.bin");
        std::fs::write(&target, b"original").unwrap();
        let temp = temporary_path(&target, OsStr::new("creation")).unwrap();
        let mut name = || OsString::from("creation");

        let error = write_with_ops(
            &target,
            WriteMode::CreateNew,
            &SystemOps,
            &mut name,
            |file| -> io::Result<()> {
                file.write_all(b"nouveau")?;
                Ok(())
            },
        )
        .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&target).unwrap(), b"original");
        assert!(!temp.exists());
        assert_no_temporaries(dir.path());
    }

    #[test]
    fn concurrent_create_new_has_exactly_one_winner_and_no_temp() {
        const WRITERS: usize = 8;
        const PAYLOAD_LEN: usize = 32 * 1024;

        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("cible.bin");
        let barrier = Barrier::new(WRITERS);

        let results = thread::scope(|scope| {
            let mut handles = Vec::new();
            for index in 0..WRITERS {
                let target = &target;
                let barrier = &barrier;
                handles.push(scope.spawn(move || {
                    barrier.wait();
                    let payload = vec![index as u8 + 1; PAYLOAD_LEN];
                    write(target, WriteMode::CreateNew, |file| -> io::Result<()> {
                        file.write_all(&payload)?;
                        Ok(())
                    })
                    .map(|_| ())
                }));
            }
            handles
                .into_iter()
                .map(|handle| handle.join().unwrap())
                .collect::<Vec<_>>()
        });

        let winner = results
            .iter()
            .position(Result::is_ok)
            .expect("un writer doit publier la nouvelle cible");
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        for result in &results {
            if let Err(error) = result {
                assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
            }
        }
        let expected = vec![winner as u8 + 1; PAYLOAD_LEN];
        assert_eq!(std::fs::read(&target).unwrap(), expected);
        assert_no_temporaries(dir.path());
    }
}
