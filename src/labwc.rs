//! Interaction avec labwc : emplacement des fichiers, mode de fusion, rechargement.
//!
//! labwc n'expose pas d'IPC. On lit `$LABWC_PID` (posé par labwc pour ses
//! enfants), on vérifie que ce PID est bien labwc via /proc, on lit sa ligne de
//! commande pour savoir s'il fusionne les configurations (-m), et on lui envoie
//! SIGHUP pour recharger rc.xml (équivalent de `labwc -r`).

use crate::rcxml::Merge;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

/// `$XDG_CONFIG_HOME`, ou `$HOME/.config` (une valeur vide vaut absence).
fn config_home_from(xdg: Option<OsString>, home: Option<OsString>) -> Result<PathBuf, String> {
    match (
        xdg.filter(|v| !v.is_empty()),
        home.filter(|v| !v.is_empty()),
    ) {
        (Some(x), _) => Ok(PathBuf::from(x)),
        (None, Some(h)) => Ok(PathBuf::from(h).join(".config")),
        (None, None) => Err("neither $XDG_CONFIG_HOME nor $HOME is set".into()),
    }
}

/// Chemin du rc.xml de l'utilisateur.
pub fn rc_xml_path() -> Result<PathBuf, String> {
    config_home_from(env::var_os("XDG_CONFIG_HOME"), env::var_os("HOME"))
        .map(|d| d.join("labwc").join("rc.xml"))
}

/// rc.xml système, dans l'ordre de recherche de labwc.
fn system_rc_paths_from(xdg_dirs: Option<OsString>) -> Vec<PathBuf> {
    let dirs = xdg_dirs
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/etc/xdg".into());
    env::split_paths(&dirs)
        .filter(|d| !d.as_os_str().is_empty())
        .map(|d| d.join("labwc").join("rc.xml"))
        .collect()
}

/// Contenu des rc.xml système existants, dans l'ordre de recherche.
pub fn system_rcs() -> Vec<String> {
    system_rc_paths_from(env::var_os("XDG_CONFIG_DIRS"))
        .into_iter()
        .filter_map(|p| fs::read_to_string(p).ok())
        .collect()
}

/// PID de labwc, seulement si `$LABWC_PID` désigne bien un processus labwc.
pub fn labwc_pid() -> Option<i32> {
    let pid: i32 = env::var("LABWC_PID").ok()?.trim().parse().ok()?;
    if pid <= 0 {
        return None;
    }
    let comm = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    (comm.trim() == "labwc").then_some(pid)
}

/// labwc a-t-il été lancé avec -m / --merge-config ?
/// `args` : la ligne de commande sans argv[0].
fn has_merge_flag(args: &[String]) -> bool {
    // Options qui prennent une valeur (labwc --help).
    const WITH_VALUE: [char; 5] = ['c', 'C', 's', 'S', 't'];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--" {
            break;
        } else if a == "--merge-config" {
            return true;
        } else if a.starts_with("--") {
            if matches!(
                a.as_str(),
                "--config" | "--config-dir" | "--startup" | "--session" | "--title"
            ) {
                it.next();
            }
        } else if let Some(cluster) = a.strip_prefix('-') {
            for (i, c) in cluster.char_indices() {
                if c == 'm' {
                    return true;
                }
                if WITH_VALUE.contains(&c) {
                    if i + c.len_utf8() == cluster.len() {
                        it.next(); // valeur dans l'argument suivant
                    }
                    break;
                }
            }
        }
    }
    false
}

/// Mode de fusion de l'instance labwc en cours.
pub fn detect_merge() -> Merge {
    let Some(pid) = labwc_pid() else {
        return Merge::Unknown;
    };
    let Ok(raw) = fs::read(format!("/proc/{pid}/cmdline")) else {
        return Merge::Unknown;
    };
    let args: Vec<String> = raw
        .split(|b| *b == 0)
        .skip(1)
        .filter(|a| !a.is_empty())
        .map(|a| String::from_utf8_lossy(a).into_owned())
        .collect();
    if has_merge_flag(&args) {
        Merge::On
    } else {
        Merge::Off
    }
}

/// Envoie SIGHUP à labwc pour recharger sa configuration.
pub fn reload() -> Result<(), String> {
    let pid = labwc_pid()
        .ok_or("$LABWC_PID is unset or is not a running labwc: run `labwc -r` from your session")?;
    // SAFETY: kill(2) avec un PID vérifié (> 0, processus labwc) et SIGHUP.
    if unsafe { kill(pid, SIGHUP) } == 0 {
        Ok(())
    } else {
        Err(format!("kill({pid}, SIGHUP) failed"))
    }
}

const SIGHUP: i32 = 1;

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn merge_flag_detection() {
        assert!(has_merge_flag(&args(&["-m"])));
        assert!(has_merge_flag(&args(&["--merge-config"])));
        assert!(has_merge_flag(&args(&["-dm"])));
        assert!(has_merge_flag(&args(&["-s", "foo", "-m"])));
        assert!(!has_merge_flag(&args(&[])));
        assert!(!has_merge_flag(&args(&["-d"])));
        assert!(
            !has_merge_flag(&args(&["-s", "-m"])),
            "-m is the value of -s"
        );
        assert!(!has_merge_flag(&args(&["-C", "-m"])));
        assert!(!has_merge_flag(&args(&["-sm"])), "m is the value of -s");
        assert!(!has_merge_flag(&args(&["--startup", "-m"])));
        assert!(!has_merge_flag(&args(&["--", "-m"])));
    }

    #[test]
    fn config_home_resolution() {
        let p = config_home_from(Some("/x".into()), Some("/h".into())).unwrap();
        assert_eq!(p, PathBuf::from("/x"));
        let p = config_home_from(Some("".into()), Some("/h".into())).unwrap();
        assert_eq!(p, PathBuf::from("/h/.config"));
        assert!(config_home_from(None, None).is_err());
    }

    #[test]
    fn system_dirs_resolution() {
        assert_eq!(
            system_rc_paths_from(None),
            vec![PathBuf::from("/etc/xdg/labwc/rc.xml")]
        );
        assert_eq!(
            system_rc_paths_from(Some("/a::/b".into())),
            vec![
                PathBuf::from("/a/labwc/rc.xml"),
                PathBuf::from("/b/labwc/rc.xml")
            ]
        );
    }
}
