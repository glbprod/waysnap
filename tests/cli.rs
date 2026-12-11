//! Tests de bout en bout sur le binaire, dans un XDG_CONFIG_HOME temporaire.
//! LABWC_PID est retiré : aucun test ne peut recharger la session réelle.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "waysnap-cli-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("home")).unwrap();
        fs::create_dir_all(root.join("sys")).unwrap();
        Sandbox { root }
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn rc(&self) -> PathBuf {
        self.home().join("labwc").join("rc.xml")
    }

    fn bak(&self) -> PathBuf {
        self.home().join("labwc").join("rc.xml.waysnap.bak")
    }

    fn system_rc(&self, content: &str) {
        let d = self.root.join("sys").join("labwc");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("rc.xml"), content).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        let out = Command::new(env!("CARGO_BIN_EXE_waysnap"))
            .args(args)
            .env("XDG_CONFIG_HOME", self.home())
            .env("XDG_CONFIG_DIRS", self.root.join("sys"))
            .env_remove("LABWC_PID")
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "waysnap {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out
    }

    fn run_fail(&self, args: &[&str]) -> Output {
        let out = Command::new(env!("CARGO_BIN_EXE_waysnap"))
            .args(args)
            .env("XDG_CONFIG_HOME", self.home())
            .env("XDG_CONFIG_DIRS", self.root.join("sys"))
            .env_remove("LABWC_PID")
            .output()
            .unwrap();
        assert!(!out.status.success(), "waysnap {args:?} should have failed");
        out
    }

    /// Tous les fichiers sous XDG_CONFIG_HOME (chemins relatifs, triés).
    fn files(&self) -> Vec<String> {
        fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
            for e in fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                out.push(p.strip_prefix(base).unwrap().display().to_string());
                if p.is_dir() {
                    walk(base, &p, out);
                }
            }
        }
        let mut v = Vec::new();
        walk(&self.home(), &self.home(), &mut v);
        v.sort();
        v
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

const USER_RC: &str = "<?xml version=\"1.0\"?>\n<openbox_config xmlns=\"http://openbox.org/3.4/rc\">\n  \
<keyboard>\n    <keybind key=\"A-x\"><action name=\"Close\"/></keybind>\n  </keyboard>\n</openbox_config>\n";

#[test]
fn dry_run_writes_nothing_and_shows_diff() {
    let s = Sandbox::new();
    let out = s.run(&["install", "--dry-run"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.starts_with("--- /dev/null\n+++ "));
    assert!(stdout.contains("+  <!-- waysnap:"));
    assert!(s.files().is_empty(), "dry-run created {:?}", s.files());
}

#[test]
fn install_on_empty_config_keeps_default_keybinds() {
    let s = Sandbox::new();
    s.run(&["install"]);
    let rc = fs::read_to_string(s.rc()).unwrap();
    assert!(rc.contains("<default />"));
    assert!(!s.bak().exists(), "nothing to back up");
}

#[test]
fn install_twice_gives_identical_file() {
    let s = Sandbox::new();
    s.run(&["install"]);
    let once = fs::read(s.rc()).unwrap();
    s.run(&["install"]);
    assert_eq!(once, fs::read(s.rc()).unwrap());

    let t = Sandbox::new();
    fs::create_dir_all(t.rc().parent().unwrap()).unwrap();
    fs::write(t.rc(), USER_RC).unwrap();
    t.run(&["install"]);
    let once = fs::read(t.rc()).unwrap();
    t.run(&["install"]);
    assert_eq!(once, fs::read(t.rc()).unwrap());
}

#[test]
fn install_backs_up_existing_file_without_default() {
    let s = Sandbox::new();
    fs::create_dir_all(s.rc().parent().unwrap()).unwrap();
    fs::write(s.rc(), USER_RC).unwrap();
    s.run(&["install", "--modifier", "C-A"]);
    assert_eq!(fs::read_to_string(s.bak()).unwrap(), USER_RC);
    let rc = fs::read_to_string(s.rc()).unwrap();
    assert!(rc.contains("key=\"C-A-Left\""));
    assert!(!rc.contains("<default />"), "user already has keybinds");
    assert!(rc.contains("<keybind key=\"A-x\">"), "user content kept");
}

#[test]
fn install_without_user_rc_copies_system_rc() {
    let s = Sandbox::new();
    s.system_rc("<labwc_config>\n  <theme><name>Sys</name></theme>\n</labwc_config>\n");
    s.run(&["install"]);
    let rc = fs::read_to_string(s.rc()).unwrap();
    assert!(rc.contains("<name>Sys</name>"));
}

#[test]
fn invalid_modifier_is_rejected_without_writing() {
    let s = Sandbox::new();
    s.run_fail(&["install", "--modifier", "Super"]);
    assert!(s.files().is_empty());
}

#[test]
fn malformed_rc_xml_is_left_untouched() {
    let s = Sandbox::new();
    fs::create_dir_all(s.rc().parent().unwrap()).unwrap();
    fs::write(s.rc(), "<labwc_config>\n").unwrap();
    s.run_fail(&["install"]);
    assert_eq!(fs::read_to_string(s.rc()).unwrap(), "<labwc_config>\n");
    assert!(!s.bak().exists());
}

#[test]
fn install_then_uninstall_on_empty_config_leaves_nothing() {
    let s = Sandbox::new();
    s.run(&["install"]);
    s.run(&["uninstall"]);
    assert!(s.files().is_empty(), "left behind: {:?}", s.files());
}

#[test]
fn install_then_uninstall_restores_user_file_and_keeps_backup() {
    let s = Sandbox::new();
    fs::create_dir_all(s.rc().parent().unwrap()).unwrap();
    fs::write(s.rc(), USER_RC).unwrap();
    s.run(&["install"]);
    s.run(&["uninstall"]);
    assert_eq!(fs::read_to_string(s.rc()).unwrap(), USER_RC);
    assert_eq!(
        s.files(),
        ["labwc", "labwc/rc.xml", "labwc/rc.xml.waysnap.bak"]
    );
}

#[test]
fn uninstall_restore_puts_backup_back_and_removes_it() {
    let s = Sandbox::new();
    fs::create_dir_all(s.rc().parent().unwrap()).unwrap();
    fs::write(s.rc(), USER_RC).unwrap();
    s.run(&["install"]);
    // Modification faite après l'installation : --restore revient à l'original.
    let edited = fs::read_to_string(s.rc()).unwrap().replace("A-x", "A-y");
    fs::write(s.rc(), edited).unwrap();
    s.run(&["uninstall", "--restore"]);
    assert_eq!(fs::read_to_string(s.rc()).unwrap(), USER_RC);
    assert_eq!(s.files(), ["labwc", "labwc/rc.xml"]);
}

#[test]
fn uninstall_restore_without_backup_on_created_file_deletes_it() {
    let s = Sandbox::new();
    s.run(&["install"]);
    s.run(&["uninstall", "--restore"]);
    assert!(s.files().is_empty(), "left behind: {:?}", s.files());
}

#[test]
fn uninstall_restore_without_backup_on_user_file_fails() {
    let s = Sandbox::new();
    fs::create_dir_all(s.rc().parent().unwrap()).unwrap();
    fs::write(s.rc(), USER_RC).unwrap();
    s.run(&["install"]);
    fs::remove_file(s.bak()).unwrap();
    let before = fs::read(s.rc()).unwrap();
    s.run_fail(&["uninstall", "--restore"]);
    assert_eq!(fs::read(s.rc()).unwrap(), before);
}

#[test]
fn uninstall_when_not_installed_changes_nothing() {
    let s = Sandbox::new();
    s.run(&["uninstall"]);
    assert!(s.files().is_empty());
    fs::create_dir_all(s.rc().parent().unwrap()).unwrap();
    fs::write(s.rc(), USER_RC).unwrap();
    s.run(&["uninstall"]);
    assert_eq!(fs::read_to_string(s.rc()).unwrap(), USER_RC);
    assert_eq!(s.files(), ["labwc", "labwc/rc.xml"]);
}

#[test]
fn uninstall_dry_run_writes_nothing() {
    let s = Sandbox::new();
    s.run(&["install"]);
    let before = fs::read(s.rc()).unwrap();
    let out = s.run(&["uninstall", "--dry-run"]);
    assert!(String::from_utf8_lossy(&out.stdout).contains("+++ /dev/null"));
    assert_eq!(fs::read(s.rc()).unwrap(), before);
}

#[test]
fn keys_text_lists_installed_shortcuts_in_both_languages() {
    let s = Sandbox::new();
    s.run(&["install", "--modifier", "A"]);
    let out = s.run(&["keys", "--text"]);
    let en = String::from_utf8_lossy(&out.stdout);
    assert!(en.contains("Alt + ←"), "{en}");
    assert!(en.contains("Alt + F1"));
    let fr = Command::new(env!("CARGO_BIN_EXE_waysnap"))
        .args(["keys", "--text"])
        .env("XDG_CONFIG_HOME", s.home())
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("LANG", "fr_FR.UTF-8")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&fr.stdout).contains("Moitié gauche"));
}

#[test]
fn keys_text_without_install_fails_with_hint() {
    let s = Sandbox::new();
    let out = Command::new(env!("CARGO_BIN_EXE_waysnap"))
        .args(["keys", "--text"])
        .env("XDG_CONFIG_HOME", s.home())
        .env("LC_ALL", "C")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("waysnap install"));
}

#[test]
fn columns_are_installed_listed_and_removed_without_touching_user_regions() {
    let s = Sandbox::new();
    let user = "<?xml version=\"1.0\"?>\n<labwc_config>\n  <regions>\n    \
<region name=\"mine\" x=\"50%\" y=\"50%\" width=\"50%\" height=\"50%\"/>\n  </regions>\n</labwc_config>\n";
    fs::create_dir_all(s.rc().parent().unwrap()).unwrap();
    fs::write(s.rc(), user).unwrap();
    s.run(&["install"]);
    let rc = fs::read_to_string(s.rc()).unwrap();
    assert_eq!(rc.matches("<region name=\"waysnap-col-").count(), 4);
    assert!(rc.contains("<region name=\"mine\""));
    let out = s.run(&["keys", "--text"]);
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text
        .lines()
        .find(|l| l.trim_start().starts_with("Super + 4 "))
        .unwrap();
    assert!(line.ends_with("Column 4 (right), a quarter wide"), "{line}");
    s.run(&["uninstall"]);
    assert_eq!(fs::read_to_string(s.rc()).unwrap(), user);
}
