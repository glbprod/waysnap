//! Opérations sur le disque : écriture atomique et sauvegarde.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Chemin de la sauvegarde du rc.xml d'origine.
pub fn backup_path(rc: &Path) -> PathBuf {
    rc.with_extension("xml.waysnap.bak")
}

/// Si `path` est un lien symbolique (gestionnaire de dotfiles, par exemple),
/// on écrit dans sa cible pour ne pas remplacer le lien par un fichier.
fn write_target(path: &Path) -> PathBuf {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => fs::canonicalize(path).unwrap_or(path.into()),
        _ => path.into(),
    }
}

/// Écrit `content` dans `path` de façon atomique : fichier temporaire dans le
/// même dossier, fsync, mêmes permissions que l'original, puis renommage.
/// En cas d'échec, `path` est intact.
pub fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    let target = write_target(path);
    let dir = target.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let name = target
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?;
    let tmp = dir.join(format!(
        ".{}.waysnap-tmp-{}",
        name.to_string_lossy(),
        std::process::id()
    ));
    let result = (|| {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(content.as_bytes())?;
        if let Ok(meta) = fs::metadata(&target) {
            f.set_permissions(meta.permissions())?;
        }
        f.sync_all()?;
        fs::rename(&tmp, &target)?;
        // Rend le renommage durable (best effort).
        if let Ok(d) = fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Sauvegarde l'original une seule fois : la sauvegarde contient toujours le
/// rc.xml d'avant waysnap.
pub fn backup_once(rc: &Path) -> io::Result<()> {
    let bak = backup_path(rc);
    if rc.exists() && !bak.exists() {
        write_atomic(&bak, &fs::read_to_string(rc)?)?;
    }
    Ok(())
}

/// Lit un fichier, `None` s'il n'existe pas.
pub fn read_optional(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
pub(crate) mod testdir {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Dossier temporaire unique, supprimé à la fin du test.
    pub struct TestDir(pub PathBuf);

    impl TestDir {
        pub fn new() -> Self {
            static N: AtomicUsize = AtomicUsize::new(0);
            let p = std::env::temp_dir().join(format!(
                "waysnap-test-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::SeqCst)
            ));
            let _ = std::fs::remove_dir_all(&p);
            std::fs::create_dir_all(&p).unwrap();
            TestDir(p)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testdir::TestDir;
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn atomic_write_creates_and_replaces_without_leftovers() {
        let d = TestDir::new();
        let p = d.0.join("sub").join("rc.xml");
        write_atomic(&p, "one").unwrap();
        write_atomic(&p, "two").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "two");
        let entries: Vec<_> = fs::read_dir(p.parent().unwrap()).unwrap().collect();
        assert_eq!(entries.len(), 1, "no temporary file left behind");
    }

    #[test]
    fn atomic_write_keeps_permissions() {
        let d = TestDir::new();
        let p = d.0.join("rc.xml");
        fs::write(&p, "x").unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).unwrap();
        write_atomic(&p, "y").unwrap();
        assert_eq!(
            fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn atomic_write_follows_symlink() {
        let d = TestDir::new();
        let real = d.0.join("dotfiles-rc.xml");
        let link = d.0.join("rc.xml");
        fs::write(&real, "old").unwrap();
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write_atomic(&link, "new").unwrap();
        assert!(fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(fs::read_to_string(&real).unwrap(), "new");
    }

    #[test]
    fn atomic_write_failure_leaves_original() {
        let d = TestDir::new();
        let p = d.0.join("rc.xml");
        fs::write(&p, "orig").unwrap();
        fs::set_permissions(&d.0, fs::Permissions::from_mode(0o500)).unwrap();
        let r = write_atomic(&p, "new");
        fs::set_permissions(&d.0, fs::Permissions::from_mode(0o700)).unwrap();
        // Root peut écrire malgré tout : le test ne vaut que pour un utilisateur.
        if r.is_err() {
            assert_eq!(fs::read_to_string(&p).unwrap(), "orig");
        }
    }

    #[test]
    fn backup_is_written_only_once() {
        let d = TestDir::new();
        let p = d.0.join("rc.xml");
        fs::write(&p, "original").unwrap();
        backup_once(&p).unwrap();
        fs::write(&p, "modified").unwrap();
        backup_once(&p).unwrap();
        assert_eq!(fs::read_to_string(backup_path(&p)).unwrap(), "original");
    }

    #[test]
    fn no_backup_for_missing_file() {
        let d = TestDir::new();
        let p = d.0.join("rc.xml");
        backup_once(&p).unwrap();
        assert!(!backup_path(&p).exists());
    }
}
