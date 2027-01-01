use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const SHEBANG_LINE: &str = "#!/usr/bin/env -S chordway open";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierMode {
    Normal,
    Alt,
    Shift,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ChordwayConfig {
    pub title: String,
    pub description: String,
    pub alt_description: Option<String>,
    pub shift_description: Option<String>,
    pub columns: u32,
    pub theme: ThemeConfig,
    pub workspaces: Option<WorkspacesConfig>,
    pub binds: Vec<BindItem>,
}

impl Default for ChordwayConfig {
    fn default() -> Self {
        Self {
            title: "ChordWay".to_string(),
            description: "Select an action...".to_string(),
            alt_description: None,
            shift_description: None,
            columns: 3,
            theme: ThemeConfig::default(),
            workspaces: None,
            binds: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub background: String,
    pub alt_background: String,
    pub shift_background: String,
    pub text_color: String,
    pub highlight_color: String,
    pub button_background: String,
    pub button_text_color: String,
    pub border_enabled: bool,
    pub border_width: u32,
    pub border_color: String,
    pub window_border_width: u32,
    pub window_border_color: String,
    pub rounded: bool,
    pub border_radius: u32,
    pub window_radius: u32,
    pub button_padding: u32,
    pub button_spacing: u32,
    pub title_font_size: u32,
    pub description_font_size: u32,
    pub header_background_enabled: bool,
    pub header_background: String,
    pub header_background_opacity: f64,
    pub header_radius: u32,
    pub window_opacity: f64,
    pub background_opacity: f64,
    pub font_family: Option<String>,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            background: "#262b73".to_string(),
            alt_background: "#0d524c".to_string(),
            shift_background: "#5c2b18".to_string(),
            text_color: "#ffffff".to_string(),
            highlight_color: "#e01b24".to_string(),
            button_background: "#ffffff".to_string(),
            button_text_color: "#111111".to_string(),
            border_enabled: true,
            border_width: 2,
            border_color: "#000000".to_string(),
            window_border_width: 2,
            window_border_color: "#000000".to_string(),
            rounded: true,
            border_radius: 10,
            window_radius: 14,
            button_padding: 8,
            button_spacing: 10,
            title_font_size: 22,
            description_font_size: 13,
            header_background_enabled: false,
            header_background: "#000000".to_string(),
            header_background_opacity: 0.5,
            header_radius: 10,
            window_opacity: 1.0,
            background_opacity: 1.0,
            font_family: None,
        }
    }
}

impl ThemeConfig {
    /// Saves a style template as a TOML file.
    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
        }
        let body =
            toml::to_string_pretty(self).map_err(|e| format!("Failed to serialize style: {e}"))?;
        fs::write(path, body).map_err(|e| format!("Failed to write {}: {e}", path.display()))
    }

    /// Loads a style template from a TOML file.
    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        toml::from_str(&raw)
            .map_err(|e| format!("Failed to parse style TOML in {}: {e}", path.display()))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BindItem {
    pub key: String,
    pub label: String,
    pub alt_label: Option<String>,
    pub shift_label: Option<String>,
    pub command: String,
    pub alt_command: Option<String>,
    pub shift_command: Option<String>,
    pub show_key: bool,
    pub stay_open: bool,
    #[serde(default)]
    pub highlight_key: bool,
}

impl Default for BindItem {
    fn default() -> Self {
        Self {
            key: String::new(),
            label: String::new(),
            alt_label: None,
            shift_label: None,
            command: String::new(),
            alt_command: None,
            shift_command: None,
            show_key: true,
            stay_open: false,
            highlight_key: false,
        }
    }
}

impl BindItem {
    /// Returns the display label for the current modifier mode, falling back to `label`.
    pub fn label_for_mode(&self, mode: ModifierMode) -> &str {
        match mode {
            ModifierMode::Normal => &self.label,
            ModifierMode::Alt => self
                .alt_label
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&self.label),
            ModifierMode::Shift => self
                .shift_label
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&self.label),
        }
    }

    /// Returns the command for the current modifier mode, falling back to `command`.
    pub fn command_for_mode(&self, mode: ModifierMode) -> Option<&str> {
        let cmd = match mode {
            ModifierMode::Normal => Some(self.command.as_str()),
            ModifierMode::Alt => self
                .alt_command
                .as_deref()
                .filter(|s| !s.is_empty())
                .or(Some(self.command.as_str())),
            ModifierMode::Shift => self
                .shift_command
                .as_deref()
                .filter(|s| !s.is_empty())
                .or(Some(self.command.as_str())),
        };
        cmd.filter(|s| !s.is_empty())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WorkspaceProvider {
    #[default]
    Hyprland,
    #[serde(alias = "mango")]
    MangoWm,
    Niri,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspacesConfig {
    pub provider: WorkspaceProvider,
    pub enabled: bool,
    pub show_numbered: bool,
    pub numbered_count: u32,
    pub show_special: bool,
    pub special_title: String,
    pub normal_action: String,
    pub alt_action: String,
    pub shift_action: String,
    pub special_normal_action: String,
    pub special_alt_action: String,
    pub special_shift_action: String,
}

impl Default for WorkspacesConfig {
    fn default() -> Self {
        Self {
            provider: WorkspaceProvider::Hyprland,
            enabled: true,
            show_numbered: true,
            numbered_count: 9,
            show_special: true,
            special_title: "Special Workspaces".to_string(),
            normal_action: "hyprctl dispatch 'hl.dsp.focus({ workspace = {id} })'".to_string(),
            alt_action: "hyprctl dispatch 'hl.dsp.window.move({ workspace = {id} })'".to_string(),
            shift_action: "hyprctl dispatch 'hl.dsp.window.move({ workspace = {id}, follow = false })'"
                .to_string(),
            special_normal_action:
                "hyprctl dispatch 'hl.dsp.workspace.toggle_special(\"{name}\")'".to_string(),
            special_alt_action:
                "hyprctl dispatch 'hl.dsp.window.move({ workspace = \"special:{name}\" })'"
                    .to_string(),
            special_shift_action:
                "hyprctl dispatch 'hl.dsp.window.move({ workspace = \"special:{name}\", follow = false })'"
                    .to_string(),
        }
    }
}

impl WorkspacesConfig {
    /// Returns the default workspace provider config for MangoWM (tags 1..=N + scratchpads).
    pub fn mangowm() -> Self {
        Self {
            provider: WorkspaceProvider::MangoWm,
            enabled: true,
            show_numbered: true,
            numbered_count: 9,
            show_special: true,
            special_title: "Scratchpads".to_string(),
            normal_action: "mmsg dispatch view,{id},0".to_string(),
            alt_action: "mmsg dispatch tag,{id},0".to_string(),
            shift_action: "mmsg dispatch tagsilent,{id}".to_string(),
            special_normal_action: "mmsg dispatch toggle_scratchpad client,{id}".to_string(),
            special_alt_action: "mmsg dispatch toggle_scratchpad client,{id}".to_string(),
            special_shift_action: "mmsg dispatch minimized client,{id}".to_string(),
        }
    }

    /// Returns the default workspace provider config for Niri (numbered + named workspaces).
    pub fn niri() -> Self {
        Self {
            provider: WorkspaceProvider::Niri,
            enabled: true,
            show_numbered: true,
            numbered_count: 9,
            show_special: true,
            special_title: "Named Workspaces".to_string(),
            normal_action: "niri msg action focus-workspace {id}".to_string(),
            alt_action: "niri msg action move-window-to-workspace {id}".to_string(),
            shift_action: "niri msg action move-window-to-workspace --focus false {id}"
                .to_string(),
            special_normal_action: "niri msg action focus-workspace \"{name}\"".to_string(),
            special_alt_action: "niri msg action move-window-to-workspace \"{name}\"".to_string(),
            special_shift_action:
                "niri msg action move-window-to-workspace --focus false \"{name}\"".to_string(),
        }
    }

    /// Returns the default workspace config for the given provider.
    pub fn for_provider(provider: WorkspaceProvider) -> Self {
        match provider {
            WorkspaceProvider::Hyprland => Self::default(),
            WorkspaceProvider::MangoWm => Self::mangowm(),
            WorkspaceProvider::Niri => Self::niri(),
        }
    }
}

impl ChordwayConfig {
    pub fn description_for_mode(&self, mode: ModifierMode) -> &str {
        match mode {
            ModifierMode::Normal => &self.description,
            ModifierMode::Alt => self
                .alt_description
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&self.description),
            ModifierMode::Shift => self
                .shift_description
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&self.description),
        }
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        let toml_body = strip_shebang(&raw);
        toml::from_str(&toml_body)
            .map_err(|e| format!("Failed to parse TOML in {}: {e}", path.display()))
    }

    /// Saves config as an executable TOML file with a `#!/usr/bin/env -S chordway open` shebang.
    pub fn save_executable(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
        }
        let body = toml::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize config: {e}"))?;
        let content = format!("{SHEBANG_LINE}\n\n{body}");
        fs::write(path, content)
            .map_err(|e| format!("Failed to write {}: {e}", path.display()))?;

        let mut perms = fs::metadata(path)
            .map_err(|e| format!("Failed to stat {}: {e}", path.display()))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms)
            .map_err(|e| format!("Failed to chmod +x {}: {e}", path.display()))?;
        Ok(())
    }

    /// Returns a sensible default preset for Hyprland workspaces.
    pub fn workspaces_preset() -> Self {
        Self {
            title: "Workspaces".to_string(),
            description: "switch to...".to_string(),
            alt_description: Some("move active window to...".to_string()),
            shift_description: Some("move active window silently to...".to_string()),
            columns: 3,
            theme: ThemeConfig::default(),
            workspaces: Some(WorkspacesConfig::default()),
            binds: Vec::new(),
        }
    }

    /// Returns a sensible default preset for MangoWM workspaces.
    pub fn mangowm_workspaces_preset() -> Self {
        Self {
            title: "Workspaces".to_string(),
            description: "switch to...".to_string(),
            alt_description: Some("move active window to...".to_string()),
            shift_description: Some("move active window silently to...".to_string()),
            columns: 3,
            theme: ThemeConfig::default(),
            workspaces: Some(WorkspacesConfig::mangowm()),
            binds: Vec::new(),
        }
    }

    /// Returns a sensible default preset for Niri workspaces.
    pub fn niri_workspaces_preset() -> Self {
        Self {
            title: "Workspaces".to_string(),
            description: "switch to...".to_string(),
            alt_description: Some("move active window to...".to_string()),
            shift_description: Some("move active window silently to...".to_string()),
            columns: 3,
            theme: ThemeConfig::default(),
            workspaces: Some(WorkspacesConfig::niri()),
            binds: Vec::new(),
        }
    }

    /// Returns the default workspaces preset for the given provider.
    pub fn preset_for_provider(provider: WorkspaceProvider) -> Self {
        match provider {
            WorkspaceProvider::Hyprland => Self::workspaces_preset(),
            WorkspaceProvider::MangoWm => Self::mangowm_workspaces_preset(),
            WorkspaceProvider::Niri => Self::niri_workspaces_preset(),
        }
    }

    /// Returns a starter preset for a new custom binds menu.
    pub fn blank_preset(title: &str) -> Self {
        Self {
            title: title.to_string(),
            description: "select an action...".to_string(),
            alt_description: None,
            shift_description: None,
            columns: 3,
            theme: ThemeConfig::default(),
            workspaces: None,
            binds: vec![BindItem {
                key: "1".to_string(),
                label: "Example Action".to_string(),
                alt_label: None,
                shift_label: None,
                command: "notify-send 'ChordWay' 'Action 1'".to_string(),
                alt_command: None,
                shift_command: None,
                show_key: true,
                stay_open: false,
                highlight_key: false,
            }],
        }
    }
}

fn strip_shebang(raw: &str) -> &str {
    if let Some(rest) = raw.strip_prefix("#!") {
        if let Some(newline_idx) = rest.find('\n') {
            return &rest[newline_idx + 1..];
        }
        return "";
    }
    raw
}

pub fn default_config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from(".config"))
        .join("chordway")
}

/// Detects the active Wayland compositor from environment variables.
/// Falls back to `WorkspaceProvider::Hyprland` if none is recognized.
pub fn detect_wm() -> WorkspaceProvider {
    if std::env::var_os("NIRI_SOCKET").is_some() {
        return WorkspaceProvider::Niri;
    }
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        return WorkspaceProvider::Hyprland;
    }
    for var in ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP", "DESKTOP_SESSION"] {
        if let Ok(val) = std::env::var(var) {
            let lower = val.to_ascii_lowercase();
            if lower.contains("niri") {
                return WorkspaceProvider::Niri;
            }
            if lower.contains("mango") {
                return WorkspaceProvider::MangoWm;
            }
            if lower.contains("hyprland") {
                return WorkspaceProvider::Hyprland;
            }
        }
    }
    WorkspaceProvider::Hyprland
}

/// Returns the default workspace config filename for a given compositor.
pub fn default_workspaces_filename(provider: WorkspaceProvider) -> &'static str {
    match provider {
        WorkspaceProvider::Hyprland => "workspaces.toml",
        WorkspaceProvider::MangoWm => "MangoWorkspaces.toml",
        WorkspaceProvider::Niri => "NiriWorkspaces.toml",
    }
}

/// Creates `~/.config/chordway/` and populates missing default workspace configs
/// for Hyprland, MangoWM, and Niri without overwriting existing files.
pub fn install_default_configs(dir: &Path) -> Result<Vec<(PathBuf, bool)>, String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("Failed to create directory {}: {e}", dir.display()))?;

    let seeds = [
        (WorkspaceProvider::Hyprland, "workspaces.toml"),
        (WorkspaceProvider::MangoWm, "MangoWorkspaces.toml"),
        (WorkspaceProvider::Niri, "NiriWorkspaces.toml"),
    ];

    let mut results = Vec::with_capacity(seeds.len());
    for (provider, filename) in seeds {
        let path = dir.join(filename);
        if path.exists() {
            results.push((path, false));
        } else {
            ChordwayConfig::preset_for_provider(provider).save_executable(&path)?;
            results.push((path, true));
        }
    }
    Ok(results)
}

/// Ensures `~/.config/chordway/` exists and seeds missing default workspace configs.
pub fn ensure_config_dir() -> PathBuf {
    let dir = default_config_dir();
    let _ = install_default_configs(&dir);
    dir
}

/// Resolves a config argument: literal existing path (or path with `/`) is kept;
/// otherwise `<name>` or `<name>.toml` is looked up in `~/.config/chordway/`.
pub fn resolve_config_path(input: &Path) -> PathBuf {
    if input.exists() || input.to_string_lossy().contains('/') {
        return input.to_path_buf();
    }
    config_path_for_name(&input.to_string_lossy())
}

/// Maps a config name (e.g. `"screenshots"` or `"screenshots.toml"`) to `~/.config/chordway/screenshots.toml`.
pub fn config_path_for_name(name: &str) -> PathBuf {
    toml_path_in_dir(&default_config_dir(), name)
}

/// Lists all `.toml` config files in `~/.config/chordway/`, sorted by filename.
pub fn list_configs() -> Vec<PathBuf> {
    list_toml_in_dir(&default_config_dir())
}

/// Returns `~/.config/chordway/styles/`.
pub fn default_styles_dir() -> PathBuf {
    default_config_dir().join("styles")
}

/// Maps a style name (e.g. `"dark-glass"` or `"dark-glass.toml"`) to `~/.config/chordway/styles/dark-glass.toml`.
pub fn style_path_for_name(name: &str) -> PathBuf {
    toml_path_in_dir(&default_styles_dir(), name)
}

/// Lists all `.toml` style files in `~/.config/chordway/styles/`, sorted by filename.
pub fn list_styles() -> Vec<PathBuf> {
    list_toml_in_dir(&default_styles_dir())
}

fn toml_path_in_dir(dir: &Path, name: &str) -> PathBuf {
    let trimmed = name.trim();
    let file_name = if trimmed.ends_with(".toml") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.toml")
    };
    dir.join(file_name)
}

fn list_toml_in_dir(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|entry| entry.path()))
        .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("toml"))
        .collect();
    paths.sort();
    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mangowm_preset_matches_hyprland_without_special() {
        let hypr = ChordwayConfig::workspaces_preset();
        let mango = ChordwayConfig::mangowm_workspaces_preset();

        assert_eq!(mango.title, hypr.title);
        assert_eq!(mango.description, hypr.description);
        assert_eq!(mango.alt_description, hypr.alt_description);
        assert_eq!(mango.shift_description, hypr.shift_description);
        assert_eq!(mango.columns, hypr.columns);
        assert!(mango.binds.is_empty());

        let ws = mango.workspaces.expect("mangowm preset should have workspaces");
        assert_eq!(ws.provider, WorkspaceProvider::MangoWm);
        assert!(ws.enabled);
        assert!(ws.show_numbered);
        assert_eq!(ws.numbered_count, 9);
        assert!(ws.show_special);
        assert_eq!(ws.special_title, "Scratchpads");
        assert_eq!(ws.normal_action, "mmsg dispatch view,{id},0");
        assert_eq!(ws.alt_action, "mmsg dispatch tag,{id},0");
        assert_eq!(ws.shift_action, "mmsg dispatch tagsilent,{id}");
        assert_eq!(
            ws.special_normal_action,
            "mmsg dispatch toggle_scratchpad client,{id}"
        );
    }

    #[test]
    fn example_mangowm_workspaces_toml_parses() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/MangoWorkspaces.toml");
        let cfg = ChordwayConfig::load_from_file(&path).expect("examples/MangoWorkspaces.toml should parse");
        let ws = cfg.workspaces.expect("workspaces section should exist");
        assert_eq!(ws.provider, WorkspaceProvider::MangoWm);
        assert!(ws.show_special);
        assert_eq!(ws.special_title, "Scratchpads");
        assert_eq!(ws.numbered_count, 9);
    }

    #[test]
    fn niri_preset_has_expected_commands() {
        let niri = ChordwayConfig::niri_workspaces_preset();
        let ws = niri.workspaces.expect("niri preset should have workspaces");
        assert_eq!(ws.provider, WorkspaceProvider::Niri);
        assert!(ws.enabled);
        assert!(ws.show_numbered);
        assert_eq!(ws.numbered_count, 9);
        assert!(ws.show_special);
        assert_eq!(ws.special_title, "Named Workspaces");
        assert_eq!(ws.normal_action, "niri msg action focus-workspace {id}");
        assert_eq!(
            ws.alt_action,
            "niri msg action move-window-to-workspace {id}"
        );
        assert_eq!(
            ws.shift_action,
            "niri msg action move-window-to-workspace --focus false {id}"
        );
    }

    #[test]
    fn install_default_configs_seeds_all_three_without_overwriting() {
        let tmp = std::env::temp_dir().join(format!(
            "chordway_install_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);

        let first = install_default_configs(&tmp).expect("first install should succeed");
        assert_eq!(first.len(), 3);
        assert!(first.iter().all(|(_, created)| *created));
        assert!(tmp.join("workspaces.toml").exists());
        assert!(tmp.join("MangoWorkspaces.toml").exists());
        assert!(tmp.join("NiriWorkspaces.toml").exists());

        // Existing file should not be overwritten on second run
        fs::write(tmp.join("workspaces.toml"), "custom = true\n").unwrap();
        let second = install_default_configs(&tmp).expect("second install should succeed");
        assert!(second.iter().all(|(_, created)| !*created));
        assert_eq!(
            fs::read_to_string(tmp.join("workspaces.toml")).unwrap(),
            "custom = true\n"
        );

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn theme_style_roundtrip_preserves_attributes() {
        let tmp = std::env::temp_dir().join(format!(
            "chordway_style_test_{}.toml",
            std::process::id()
        ));
        let mut theme = ThemeConfig::default();
        theme.background = "#123456".to_string();
        theme.button_padding = 14;
        theme.button_spacing = 16;
        theme.title_font_size = 28;
        theme.description_font_size = 15;
        theme.header_background_enabled = true;
        theme.header_background = "#abcdef".to_string();
        theme.header_background_opacity = 0.75;
        theme.header_radius = 12;
        theme.font_family = Some("Inter".to_string());

        theme.save_to_file(&tmp).expect("save style should succeed");
        let loaded = ThemeConfig::load_from_file(&tmp).expect("load style should succeed");
        let _ = fs::remove_file(&tmp);

        assert_eq!(loaded.background, "#123456");
        assert_eq!(loaded.button_padding, 14);
        assert_eq!(loaded.button_spacing, 16);
        assert_eq!(loaded.title_font_size, 28);
        assert_eq!(loaded.description_font_size, 15);
        assert!(loaded.header_background_enabled);
        assert_eq!(loaded.header_background, "#abcdef");
        assert!((loaded.header_background_opacity - 0.75).abs() < 1e-6);
        assert_eq!(loaded.header_radius, 12);
        assert_eq!(loaded.font_family.as_deref(), Some("Inter"));
    }
}
