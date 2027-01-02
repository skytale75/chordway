use crate::config::{BindItem, WorkspaceProvider, WorkspacesConfig};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

#[derive(Debug, Deserialize)]
struct HyprWorkspace {
    id: Option<i32>,
    #[serde(rename = "type")]
    ws_type: Option<String>,
    name: String,
    monitor: Option<String>,
}

#[derive(Debug, Deserialize)]
struct HyprWorkspaceRule {
    #[serde(rename = "workspaceString")]
    workspace_string: Option<String>,
    monitor: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MangoClient {
    id: Option<i64>,
    appid: Option<String>,
    title: Option<String>,
    #[serde(default)]
    is_scratchpad: bool,
    #[serde(rename = "is_namedscratchpad", alias = "is_named_scratchpad", default)]
    is_named_scratchpad: bool,
    #[serde(default)]
    is_minimized: bool,
}

#[derive(Debug, Deserialize)]
struct NiriWorkspace {
    idx: Option<i32>,
    name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WorkspaceBinds {
    pub numbered: Vec<BindItem>,
    pub special: Vec<BindItem>,
}

/// Builds workspace binds according to the configured workspace provider.
pub fn fetch_workspaces(cfg: &WorkspacesConfig) -> WorkspaceBinds {
    match cfg.provider {
        WorkspaceProvider::Hyprland => fetch_hyprland_workspaces(cfg),
        WorkspaceProvider::MangoWm => fetch_mangowm_workspaces(cfg),
        WorkspaceProvider::Niri => fetch_niri_workspaces(cfg),
    }
}

/// Queries `mmsg get all-clients` and builds numbered tag binds + active scratchpad binds.
pub fn fetch_mangowm_workspaces(cfg: &WorkspacesConfig) -> WorkspaceBinds {
    let numbered = build_numbered_binds(cfg, 1..=cfg.numbered_count as i32);
    let mut used_keys: BTreeSet<String> = numbered
        .iter()
        .map(|b| b.key.to_ascii_lowercase())
        .collect();

    let special = if cfg.show_special {
        let mut clients = Vec::new();
        if let Ok(output) = Command::new("mmsg").args(["get", "all-clients"]).output()
            && output.status.success()
        {
            clients = parse_mangowm_scratchpads(&output.stdout);
        }
        build_mangowm_scratchpad_binds(cfg, &clients, &mut used_keys)
    } else {
        Vec::new()
    };

    WorkspaceBinds { numbered, special }
}

fn parse_mangowm_scratchpads(raw: &[u8]) -> Vec<MangoClient> {
    if let Ok(list) = serde_json::from_slice::<Vec<MangoClient>>(raw) {
        return list
            .into_iter()
            .filter(|c| c.is_scratchpad || c.is_named_scratchpad)
            .collect();
    }
    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(raw)
        && let Some(arr) = val.get("clients").and_then(|v| v.as_array())
    {
        return arr
            .iter()
            .filter_map(|v| serde_json::from_value::<MangoClient>(v.clone()).ok())
            .filter(|c| c.is_scratchpad || c.is_named_scratchpad)
            .collect();
    }
    Vec::new()
}

fn build_mangowm_scratchpad_binds(
    cfg: &WorkspacesConfig,
    clients: &[MangoClient],
    used_keys: &mut BTreeSet<String>,
) -> Vec<BindItem> {
    clients
        .iter()
        .filter_map(|c| {
            let id = c.id?.to_string();
            let label = c
                .title
                .as_deref()
                .filter(|s| !s.is_empty())
                .or_else(|| c.appid.as_deref().filter(|s| !s.is_empty()))
                .unwrap_or(&id)
                .to_string();
            let key = assign_special_key(&label, used_keys);
            let replace_vars = |tmpl: &str| tmpl.replace("{id}", &id).replace("{name}", &label);
            let resolve_action = |tmpl: &str| {
                if tmpl.contains("toggle_scratchpad") {
                    if c.is_named_scratchpad {
                        format!("mmsg dispatch toggle_named_scratchpad,none,{label},none")
                    } else if c.is_minimized {
                        format!("mmsg dispatch restore_minimized client,{id}")
                    } else {
                        format!("mmsg dispatch minimized client,{id}")
                    }
                } else {
                    replace_vars(tmpl)
                }
            };
            Some(BindItem {
                key,
                label: label.clone(),
                alt_label: None,
                shift_label: None,
                command: resolve_action(&cfg.special_normal_action),
                alt_command: Some(resolve_action(&cfg.special_alt_action)),
                shift_command: Some(resolve_action(&cfg.special_shift_action)),
                show_key: false,
                stay_open: false,
                highlight_key: true,
            })
        })
        .collect()
}

/// Queries `hyprctl -j workspaces` and `hyprctl -j workspacerules` and builds numbered + active special workspace binds.
pub fn fetch_hyprland_workspaces(cfg: &WorkspacesConfig) -> WorkspaceBinds {
    let workspaces = Command::new("hyprctl")
        .args(["-j", "workspaces"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| serde_json::from_slice::<Vec<HyprWorkspace>>(&o.stdout).ok())
        .unwrap_or_default();

    let special_monitors = if cfg.show_special {
        Command::new("hyprctl")
            .args(["-j", "workspacerules"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| parse_hyprland_special_monitors(&o.stdout))
            .unwrap_or_default()
    } else {
        BTreeMap::new()
    };

    build_hyprland_workspace_binds(cfg, &workspaces, &special_monitors)
}

fn parse_hyprland_special_monitors(raw: &[u8]) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(rules) = serde_json::from_slice::<Vec<HyprWorkspaceRule>>(raw) else {
        return map;
    };
    for rule in rules {
        let Some(ws) = rule.workspace_string.as_deref() else {
            continue;
        };
        let Some(raw_name) = ws.strip_prefix("special:") else {
            continue;
        };
        let name = raw_name.trim();
        let Some(mon) = rule.monitor.as_deref().map(str::trim) else {
            continue;
        };
        if !name.is_empty() && !mon.is_empty() {
            map.insert(name.to_string(), mon.to_string());
        }
    }
    map
}

fn build_hyprland_workspace_binds(
    cfg: &WorkspacesConfig,
    workspaces: &[HyprWorkspace],
    special_monitors: &BTreeMap<String, String>,
) -> WorkspaceBinds {
    let mut numbered_ids: BTreeSet<i32> = (1..=cfg.numbered_count as i32).collect();
    let mut special_names: BTreeSet<String> = BTreeSet::new();
    let mut workspace_monitors: BTreeMap<String, String> = BTreeMap::new();

    for ws in workspaces {
        let is_special =
            ws.ws_type.as_deref() == Some("special") || ws.name.starts_with("special:");
        if is_special {
            let raw = ws.name.strip_prefix("special:").unwrap_or(&ws.name);
            let clean = raw.strip_suffix(" silent").unwrap_or(raw);
            if !clean.is_empty() {
                special_names.insert(clean.to_string());
                if let Some(mon) = ws.monitor.as_deref().map(str::trim)
                    && !mon.is_empty()
                {
                    workspace_monitors.insert(clean.to_string(), mon.to_string());
                }
            }
        } else if let Some(id) = ws.id
            && id > 0
        {
            numbered_ids.insert(id);
        }
    }

    let numbered = build_numbered_binds(cfg, numbered_ids);

    let mut used_keys: BTreeSet<String> = numbered
        .iter()
        .map(|b| b.key.to_ascii_lowercase())
        .collect();
    let mut special = build_named_special_binds(cfg, special_names, &mut used_keys);

    for item in &mut special {
        let monitor = special_monitors
            .get(&item.label)
            .or_else(|| workspace_monitors.get(&item.label));
        if let Some(monitor) = monitor {
            if cfg.special_normal_action.contains("{monitor}") {
                item.command = item.command.replace("{monitor}", monitor);
            } else {
                let focus_cmd = format_focus_monitor_cmd(&cfg.special_normal_action, monitor);
                item.command = format!("{focus_cmd} && {}", item.command);
            }
        } else if cfg.special_normal_action.contains("{monitor}") {
            item.command = item.command.replace("{monitor}", "");
        }
    }

    WorkspaceBinds { numbered, special }
}

fn format_focus_monitor_cmd(action: &str, monitor: &str) -> String {
    if action.contains("hl.dsp.") {
        let lua_escaped = monitor.replace('\\', "\\\\").replace('"', "\\\"");
        let dispatch_arg = format!("hl.dsp.focus({{ monitor = \"{lua_escaped}\" }})");
        format!("hyprctl dispatch {}", shell_single_quote(&dispatch_arg))
    } else {
        let quoted_mon = shell_single_quote(monitor);
        format!("hyprctl dispatch focusmonitor {quoted_mon}")
    }
}

fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Queries `niri msg -j workspaces` and builds numbered + named workspace binds.
pub fn fetch_niri_workspaces(cfg: &WorkspacesConfig) -> WorkspaceBinds {
    let mut workspaces = Vec::new();
    if let Ok(output) = Command::new("niri").args(["msg", "-j", "workspaces"]).output()
        && output.status.success()
    {
        workspaces = parse_niri_workspaces(&output.stdout);
    }
    build_niri_workspace_binds(cfg, &workspaces)
}

fn parse_niri_workspaces(raw: &[u8]) -> Vec<NiriWorkspace> {
    serde_json::from_slice::<Vec<NiriWorkspace>>(raw).unwrap_or_default()
}

fn build_niri_workspace_binds(
    cfg: &WorkspacesConfig,
    workspaces: &[NiriWorkspace],
) -> WorkspaceBinds {
    let mut numbered_ids: BTreeSet<i32> = (1..=cfg.numbered_count as i32).collect();
    let mut named_workspaces: BTreeSet<String> = BTreeSet::new();

    for ws in workspaces {
        if let Some(idx) = ws.idx
            && idx > 0
        {
            numbered_ids.insert(idx);
        }
        if let Some(name) = ws.name.as_deref().map(str::trim)
            && !name.is_empty()
        {
            named_workspaces.insert(name.to_string());
        }
    }

    let numbered = build_numbered_binds(cfg, numbered_ids);
    let mut used_keys: BTreeSet<String> = numbered
        .iter()
        .map(|b| b.key.to_ascii_lowercase())
        .collect();
    let special = build_named_special_binds(cfg, named_workspaces, &mut used_keys);

    WorkspaceBinds { numbered, special }
}

fn build_named_special_binds(
    cfg: &WorkspacesConfig,
    names: BTreeSet<String>,
    used_keys: &mut BTreeSet<String>,
) -> Vec<BindItem> {
    if !cfg.show_special {
        return Vec::new();
    }
    names
        .into_iter()
        .map(|name| {
            let key = assign_special_key(&name, used_keys);
            BindItem {
                key,
                label: name.clone(),
                alt_label: None,
                shift_label: None,
                command: cfg.special_normal_action.replace("{name}", &name),
                alt_command: Some(cfg.special_alt_action.replace("{name}", &name)),
                shift_command: Some(cfg.special_shift_action.replace("{name}", &name)),
                show_key: false,
                stay_open: false,
                highlight_key: true,
            }
        })
        .collect()
}

fn build_numbered_binds(
    cfg: &WorkspacesConfig,
    ids: impl IntoIterator<Item = i32>,
) -> Vec<BindItem> {
    if !cfg.show_numbered {
        return Vec::new();
    }
    ids.into_iter()
        .map(|id| {
            let id_str = id.to_string();
            BindItem {
                key: id_str.clone(),
                label: id_str.clone(),
                alt_label: None,
                shift_label: None,
                command: cfg.normal_action.replace("{id}", &id_str),
                alt_command: Some(cfg.alt_action.replace("{id}", &id_str)),
                shift_command: Some(cfg.shift_action.replace("{id}", &id_str)),
                show_key: false,
                stay_open: false,
                highlight_key: false,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_workspaces_mangowm_returns_numbered_only_without_live_mmsg() {
        let cfg = WorkspacesConfig::mangowm();
        let ws = fetch_workspaces(&cfg);

        assert_eq!(ws.numbered.len(), 9);
        assert!(ws.special.is_empty());
        assert_eq!(ws.numbered[0].key, "1");
        assert_eq!(ws.numbered[0].command, "mmsg dispatch view,1,0");
        assert_eq!(
            ws.numbered[0].alt_command.as_deref(),
            Some("mmsg dispatch tag,1,0")
        );
        assert_eq!(
            ws.numbered[0].shift_command.as_deref(),
            Some("mmsg dispatch tagsilent,1")
        );
    }

    #[test]
    fn mangowm_scratchpads_parse_and_bind() {
        let json = br#"[
            {"id": 12, "appid": "foot", "title": "term", "is_scratchpad": true, "is_namedscratchpad": false, "is_minimized": true},
            {"id": 15, "appid": "firefox", "title": "Browser", "is_scratchpad": false, "is_namedscratchpad": false, "is_minimized": false},
            {"id": 19, "appid": "yazi", "title": "Files", "is_scratchpad": true, "is_namedscratchpad": true, "is_minimized": true}
        ]"#;
        let clients = parse_mangowm_scratchpads(json);
        assert_eq!(clients.len(), 2);

        let cfg = WorkspacesConfig::mangowm();
        let mut used: BTreeSet<String> = (1..=9).map(|i| i.to_string()).collect();
        let binds = build_mangowm_scratchpad_binds(&cfg, &clients, &mut used);
        assert_eq!(binds.len(), 2);
        assert_eq!(binds[0].key, "t");
        assert_eq!(binds[0].label, "term");
        assert_eq!(
            binds[0].command,
            "mmsg dispatch restore_minimized client,12"
        );
        assert_eq!(binds[1].key, "f");
        assert_eq!(binds[1].label, "Files");
        assert_eq!(
            binds[1].command,
            "mmsg dispatch toggle_named_scratchpad,none,Files,none"
        );
    }

    #[test]
    fn niri_workspaces_parse_and_bind() {
        let json = br#"[
            {"id": 1, "idx": 1, "name": null, "output": "DP-1", "is_active": true, "is_focused": true},
            {"id": 2, "idx": 2, "name": "chat", "output": "DP-1", "is_active": false, "is_focused": false},
            {"id": 3, "idx": 10, "name": "music", "output": "DP-1", "is_active": false, "is_focused": false}
        ]"#;
        let parsed = parse_niri_workspaces(json);
        assert_eq!(parsed.len(), 3);

        let cfg = WorkspacesConfig::niri();
        let ws = build_niri_workspace_binds(&cfg, &parsed);
        assert_eq!(ws.numbered.len(), 10);
        assert_eq!(ws.numbered[0].key, "1");
        assert_eq!(ws.numbered[0].command, "niri msg action focus-workspace 1");
        assert_eq!(
            ws.numbered[0].alt_command.as_deref(),
            Some("niri msg action move-window-to-workspace 1")
        );
        assert_eq!(
            ws.numbered[0].shift_command.as_deref(),
            Some("niri msg action move-window-to-workspace --focus false 1")
        );

        assert_eq!(ws.special.len(), 2);
        assert_eq!(ws.special[0].key, "c");
        assert_eq!(ws.special[0].label, "chat");
        assert_eq!(
            ws.special[0].command,
            "niri msg action focus-workspace \"chat\""
        );
        assert_eq!(ws.special[1].key, "m");
        assert_eq!(ws.special[1].label, "music");
    }

    #[test]
    fn hyprland_special_workspaces_use_monitor_from_workspacerules() {
        let workspaces_json = br#"[
            {"id": 1, "name": "1"},
            {"id": -99, "type": "special", "name": "special:chat", "monitor": "DP-1"},
            {"id": -98, "type": "special", "name": "special:music", "monitor": "HDMI-A-1"},
            {"id": -97, "type": "special", "name": "special:notes"}
        ]"#;
        let rules_json = br#"[
            {"workspaceString": "1", "monitor": "DP-1"},
            {"workspaceString": "special:chat", "monitor": "DP-2", "persistent": true},
            {"workspaceString": "special:music", "persistent": true}
        ]"#;

        let workspaces: Vec<HyprWorkspace> = serde_json::from_slice(workspaces_json).unwrap();
        let special_monitors = parse_hyprland_special_monitors(rules_json);
        let cfg = WorkspacesConfig::default();
        let ws = build_hyprland_workspace_binds(&cfg, &workspaces, &special_monitors);

        assert_eq!(ws.special.len(), 3);
        assert_eq!(ws.special[0].label, "chat");
        assert_eq!(
            ws.special[0].command,
            "hyprctl dispatch 'hl.dsp.focus({ monitor = \"DP-2\" })' && hyprctl dispatch 'hl.dsp.workspace.toggle_special(\"chat\")'"
        );
        assert_eq!(ws.special[1].label, "music");
        assert_eq!(
            ws.special[1].command,
            "hyprctl dispatch 'hl.dsp.focus({ monitor = \"HDMI-A-1\" })' && hyprctl dispatch 'hl.dsp.workspace.toggle_special(\"music\")'"
        );
        assert_eq!(ws.special[2].label, "notes");
        assert_eq!(
            ws.special[2].command,
            "hyprctl dispatch 'hl.dsp.workspace.toggle_special(\"notes\")'"
        );

        let mut standard_cfg = WorkspacesConfig::default();
        standard_cfg.special_normal_action =
            "hyprctl dispatch togglespecialworkspace \"{name}\"".to_string();
        let standard_ws = build_hyprland_workspace_binds(&standard_cfg, &workspaces, &special_monitors);
        assert_eq!(
            standard_ws.special[0].command,
            "hyprctl dispatch focusmonitor 'DP-2' && hyprctl dispatch togglespecialworkspace \"chat\""
        );
    }
}

fn assign_special_key(name: &str, used: &mut BTreeSet<String>) -> String {
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            let lower = ch.to_ascii_lowercase().to_string();
            if used.insert(lower.clone()) {
                return lower;
            }
        }
    }
    String::new()
}
