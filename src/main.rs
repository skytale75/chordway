mod config;
mod css;
mod editor;
mod hyprland;
mod popup;

use clap::{Parser, Subcommand};
use config::{
    ChordwayConfig, config_path_for_name, default_config_dir, ensure_config_dir,
    install_default_configs, list_configs, resolve_config_path,
};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "chordway", about = "Native Wayland keybind menu & generator")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Open a ChordWay menu from a config name or path
    Open {
        /// Config name (in ~/.config/chordway/) or path to a TOML config
        config: PathBuf,
    },
    /// Open the Bind Generator / Config Editor window
    Edit {
        /// Optional config name (in ~/.config/chordway/) or path
        config: Option<PathBuf>,
    },
    /// Create a new executable config in ~/.config/chordway/ and open it in the editor
    New {
        /// Name for the new config (e.g. screenshots)
        name: String,
        /// Use the Hyprland Workspaces preset instead of a custom binds template
        #[arg(long)]
        workspaces: bool,
        /// Use the MangoWM Workspaces preset instead of a custom binds template
        #[arg(long)]
        mangowm_workspaces: bool,
        /// Use the Niri Workspaces preset instead of a custom binds template
        #[arg(long)]
        niri_workspaces: bool,
    },
    /// Run background daemon so `chordway open` toggles the popup instantly
    Daemon,
    /// Initialize ~/.config/chordway/ with default workspace configs for Hyprland, MangoWM, and Niri
    Install,
    /// List available configs in ~/.config/chordway/
    List,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Open { config }) => {
            let path = resolve_config_path(&config);
            if popup::try_open_via_daemon(&path) {
                return ExitCode::SUCCESS;
            }
            ensure_config_dir();
            match ChordwayConfig::load_from_file(&path) {
                Ok(cfg) => {
                    let code = popup::run_popup(cfg);
                    ExitCode::from(code.value() as u8)
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(1)
                }
            }
        }
        Some(Commands::Daemon) => {
            ensure_config_dir();
            let code = popup::run_daemon();
            ExitCode::from(code.value() as u8)
        }
        Some(Commands::Edit { config }) => {
            ensure_config_dir();
            let resolved = config.map(|p| resolve_config_path(&p));
            let code = editor::run_editor(resolved);
            ExitCode::from(code.value() as u8)
        }
        Some(Commands::New {
            name,
            workspaces,
            mangowm_workspaces,
            niri_workspaces,
        }) => {
            ensure_config_dir();
            let path = config_path_for_name(&name);
            if path.exists() {
                eprintln!(
                    "Config {} already exists; opening in editor.",
                    path.display()
                );
            } else {
                let preset = if niri_workspaces {
                    ChordwayConfig::niri_workspaces_preset()
                } else if mangowm_workspaces {
                    ChordwayConfig::mangowm_workspaces_preset()
                } else if workspaces {
                    ChordwayConfig::workspaces_preset()
                } else {
                    let title = name.trim_end_matches(".toml");
                    ChordwayConfig::blank_preset(title)
                };
                if let Err(e) = preset.save_executable(&path) {
                    eprintln!("{e}");
                    return ExitCode::from(1);
                }
            }
            let code = editor::run_editor(Some(path));
            ExitCode::from(code.value() as u8)
        }
        Some(Commands::Install) => {
            let dir = default_config_dir();
            match install_default_configs(&dir) {
                Ok(results) => {
                    for (path, created) in results {
                        if created {
                            println!("Created {}", path.display());
                        } else {
                            println!("Kept existing {}", path.display());
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(1)
                }
            }
        }
        Some(Commands::List) => {
            ensure_config_dir();
            let configs = list_configs();
            if configs.is_empty() {
                println!("No configs found in ~/.config/chordway/");
            } else {
                for path in configs {
                    println!("{}", path.display());
                }
            }
            ExitCode::SUCCESS
        }
        None => {
            ensure_config_dir();
            let code = editor::run_editor(None);
            ExitCode::from(code.value() as u8)
        }
    }
}
