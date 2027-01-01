mod config;
mod css;
mod editor;
mod hyprland;
mod popup;

use clap::{Parser, Subcommand};
use config::{
    ChordwayConfig, config_path_for_name, ensure_config_dir, list_configs, resolve_config_path,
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
    },
    /// List available configs in ~/.config/chordway/
    List,
}

fn main() -> ExitCode {
    ensure_config_dir();
    let cli = Cli::parse();

    match cli.command {
        Some(Commands::Open { config }) => {
            let path = resolve_config_path(&config);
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
        Some(Commands::Edit { config }) => {
            let resolved = config.map(|p| resolve_config_path(&p));
            let code = editor::run_editor(resolved);
            ExitCode::from(code.value() as u8)
        }
        Some(Commands::New {
            name,
            workspaces,
            mangowm_workspaces,
        }) => {
            let path = config_path_for_name(&name);
            if path.exists() {
                eprintln!(
                    "Config {} already exists; opening in editor.",
                    path.display()
                );
            } else {
                let preset = if mangowm_workspaces {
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
        Some(Commands::List) => {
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
            let code = editor::run_editor(None);
            ExitCode::from(code.value() as u8)
        }
    }
}
