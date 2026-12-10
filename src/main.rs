mod diff;
mod fsops;
mod labwc;
mod rcxml;

use clap::{Parser, Subcommand};
use rcxml::Merge;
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
    /// Print the XML block to add by hand (no file is modified)
    ShowConfig {
        /// Modifier: W=Super, A=Alt, C=Ctrl, S=Shift, or a combination such as C-A
        #[arg(long, default_value = "W")]
        modifier: String,
    },
    /// Reload labwc's configuration (SIGHUP to $LABWC_PID)
    Reload,
}

fn main() -> ExitCode {
    let result = match Cli::parse().command {
        Command::Install {
            modifier,
            dry_run,
            no_reload,
        } => install(&modifier, dry_run, no_reload),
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
    let from = if old.is_some() { shown.as_str() } else { "/dev/null" };
    let to = if new.is_some() { shown.as_str() } else { "/dev/null" };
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
