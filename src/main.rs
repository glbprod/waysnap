mod diff;
mod fsops;
#[cfg(feature = "gui")]
mod gui;
mod keys;
mod labwc;
mod rcxml;

use clap::{Parser, Subcommand};
use rcxml::Merge;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "waysnap",
    about = "Window snapping keybindings for labwc (Wayland)",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Add the waysnap keybindings to ~/.config/labwc/rc.xml and reload labwc
    Install {
        /// Modifier: W=Super, A=Alt, C=Ctrl, S=Shift, or a combination such as C-A
        #[arg(long, default_value = "W")]
        modifier: String,
        /// Show the changes as a diff without writing anything
        #[arg(long)]
        dry_run: bool,
        /// Do not reload labwc after writing
        #[arg(long)]
        no_reload: bool,
    },
    /// Remove the waysnap block from rc.xml and reload labwc
    Uninstall {
        /// Put back rc.xml.waysnap.bak (your rc.xml from before waysnap) and delete it
        #[arg(long)]
        restore: bool,
        /// Show the changes as a diff without writing anything
        #[arg(long)]
        dry_run: bool,
        /// Do not reload labwc after writing
        #[arg(long)]
        no_reload: bool,
    },
    /// Print the XML block to add by hand (no file is modified)
    ShowConfig {
        /// Modifier: W=Super, A=Alt, C=Ctrl, S=Shift, or a combination such as C-A
        #[arg(long, default_value = "W")]
        modifier: String,
    },
    /// Show the installed shortcuts (window; run again or press Esc to close)
    Keys {
        /// Print the list in the terminal instead (works without GTK)
        #[arg(long)]
        text: bool,
    },
    /// Reload labwc's configuration (SIGHUP to $LABWC_PID)
    Reload,
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Keys { text } => return keys_command(text),
        Command::Install {
            modifier,
            dry_run,
            no_reload,
        } => install(&modifier, dry_run, no_reload),
        Command::Uninstall {
            restore,
            dry_run,
            no_reload,
        } => uninstall(restore, dry_run, no_reload),
        Command::ShowConfig { modifier } => rcxml::validate_modifier(&modifier).map(|()| {
            print!(
                "{}",
                rcxml::keybind_block(&rcxml::BlockOptions {
                    modifier,
                    include_default: false,
                    created_file: false,
                })
            )
        }),
        Command::Reload => labwc::reload().map(|()| eprintln!("waysnap: labwc reloaded")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("waysnap: {e}");
            ExitCode::FAILURE
        }
    }
}

fn io_err(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

fn print_diff(path: &Path, old: Option<&str>, new: Option<&str>) {
    let shown = path.display().to_string();
    let from = if old.is_some() {
        shown.as_str()
    } else {
        "/dev/null"
    };
    let to = if new.is_some() {
        shown.as_str()
    } else {
        "/dev/null"
    };
    let d = diff::unified(old.unwrap_or(""), new.unwrap_or(""), from, to);
    if d.is_empty() {
        println!("waysnap: no change to {shown}");
    } else {
        print!("{d}");
    }
}

fn reload_after_write(no_reload: bool) {
    if no_reload {
        return;
    }
    match labwc::reload() {
        Ok(()) => eprintln!("waysnap: labwc reloaded"),
        Err(e) => eprintln!("waysnap: warning: changes written but not applied yet: {e}"),
    }
}

fn install(modifier: &str, dry_run: bool, no_reload: bool) -> Result<(), String> {
    let rc = labwc::rc_xml_path()?;
    let current = fsops::read_optional(&rc).map_err(io_err(&rc))?;
    let merge = labwc::detect_merge();
    let system = labwc::system_rcs();
    let plan = rcxml::plan_install(current.as_deref(), merge, &system, modifier)?;

    if merge == Merge::Unknown {
        eprintln!(
            "waysnap: warning: labwc is not running here, assuming it reads only your rc.xml (no -m)"
        );
    }
    if plan.include_default {
        eprintln!("waysnap: adding <default /> so labwc keeps its own keybindings (Alt+Tab...)");
    }
    if plan.copied_from_system {
        eprintln!("waysnap: starting from a copy of the system rc.xml so its settings are kept");
    }

    if dry_run {
        print_diff(&rc, current.as_deref(), Some(&plan.content));
        return Ok(());
    }
    if current.as_deref() == Some(plan.content.as_str()) {
        eprintln!("waysnap: {} is already up to date", rc.display());
        return Ok(());
    }
    fsops::backup_once(&rc).map_err(io_err(&rc))?;
    fsops::write_atomic(&rc, &plan.content).map_err(io_err(&rc))?;
    eprintln!("waysnap: keybindings written to {}", rc.display());
    reload_after_write(no_reload);
    Ok(())
}

/// Résultat voulu pour rc.xml : `None` = fichier supprimé.
fn uninstall(restore: bool, dry_run: bool, no_reload: bool) -> Result<(), String> {
    let rc = labwc::rc_xml_path()?;
    let bak = fsops::backup_path(&rc);
    let current = fsops::read_optional(&rc).map_err(io_err(&rc))?;
    let backup = fsops::read_optional(&bak).map_err(io_err(&bak))?;
    let plan = rcxml::plan_uninstall(current.as_deref(), &labwc::system_rcs())?;

    let target: Option<String> = match (restore, &backup, plan) {
        (true, Some(b), _) => Some(b.clone()),
        (true, None, rcxml::UninstallPlan::Write(_)) => {
            return Err(format!(
                "no backup at {}: run `waysnap uninstall` without --restore",
                bak.display()
            ))
        }
        (_, _, rcxml::UninstallPlan::Nothing) => {
            eprintln!("waysnap: no waysnap block in {}", rc.display());
            return Ok(());
        }
        (_, _, rcxml::UninstallPlan::Write(c)) => Some(c),
        (_, _, rcxml::UninstallPlan::Delete) => None,
    };

    if dry_run {
        print_diff(&rc, current.as_deref(), target.as_deref());
        if restore && backup.is_some() {
            println!("waysnap: {} would be deleted", bak.display());
        }
        return Ok(());
    }

    match &target {
        Some(c) => fsops::write_atomic(&rc, c).map_err(io_err(&rc))?,
        None => {
            fs::remove_file(&rc).map_err(io_err(&rc))?;
            // Le dossier labwc/ n'est retiré que s'il est vide.
            if let Some(dir) = rc.parent() {
                let _ = fs::remove_dir(dir);
            }
        }
    }
    if restore && backup.is_some() {
        fs::remove_file(&bak).map_err(io_err(&bak))?;
        eprintln!("waysnap: {} restored from backup", rc.display());
    } else if target.is_none() {
        eprintln!(
            "waysnap: removed {} (it was created by waysnap)",
            rc.display()
        );
    } else {
        eprintln!("waysnap: waysnap block removed from {}", rc.display());
        if backup.is_some() {
            eprintln!(
                "waysnap: your original rc.xml is still in {}",
                bak.display()
            );
        }
    }
    reload_after_write(no_reload);
    Ok(())
}

fn keys_command(text: bool) -> ExitCode {
    let rc = match labwc::rc_xml_path() {
        Ok(p) => fsops::read_optional(&p).ok().flatten(),
        Err(_) => None,
    };
    let listing = keys::listing(rc.as_deref(), keys::lang());
    #[cfg(feature = "gui")]
    if !text {
        return gui::run(listing);
    }
    #[cfg(not(feature = "gui"))]
    let _ = text;
    print!("{}", keys::render_text(&listing));
    if listing.installed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
