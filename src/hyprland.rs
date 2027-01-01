use crate::config::{BindItem, WorkspaceProvider, WorkspacesConfig};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::process::Command;

#[derive(Debug, Deserialize)]
struct HyprWorkspace {
    id: Option<i32>,
    #[serde(rename = "type")]
    ws_type: Option<String>,
    name: String,
}

#[derive(Debug, Deserialize)]
struct MangoClient {
    id: Option<i64>,
    appid: Option<String>,
    title: Option<String>,
    #[serde(default)]
    is_scratchpad: bool,
    #[serde(default)]
    is_named_scratchpad: bool,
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
                .appid
                .as_deref()
                .filter(|s| !s.is_empty())
                .or_else(|| c.title.as_deref().filter(|s| !s.is_empty()))
                .unwrap_or(&id)
                .to_string();
            let key = assign_special_key(&label, used_keys);
            let replace_vars = |tmpl: &str| tmpl.replace("{id}", &id).replace("{name}", &label);
            Some(BindItem {
                key,
                label: label.clone(),
                alt_label: None,
                shift_label: None,
                command: replace_vars(&cfg.special_normal_action),
                alt_command: Some(replace_vars(&cfg.special_alt_action)),
                shift_command: Some(replace_vars(&cfg.special_shift_action)),
                show_key: false,
                stay_open: false,
                highlight_key: true,
            })
        })
        .collect()
}

/// Queries `hyprctl -j workspaces` and builds numbered + active special workspace binds.
pub fn fetch_hyprland_workspaces(cfg: &WorkspacesConfig) -> WorkspaceBinds {
    let mut numbered_ids: BTreeSet<i32> = (1..=cfg.numbered_count as i32).collect();
    let mut special_names: BTreeSet<String> = BTreeSet::new();

    if let Ok(output) = Command::new("hyprctl").args(["-j", "workspaces"]).output()
        && output.status.success()
        && let Ok(list) = serde_json::from_slice::<Vec<HyprWorkspace>>(&output.stdout)
    {
        for ws in list {
            let is_special =
                ws.ws_type.as_deref() == Some("special") || ws.name.starts_with("special:");
            if is_special {
                let raw = ws.name.strip_prefix("special:").unwrap_or(&ws.name);
                let clean = raw.strip_suffix(" silent").unwrap_or(raw);
                if !clean.is_empty() {
                    special_names.insert(clean.to_string());
                }
            } else if let Some(id) = ws.id
                && id > 0
            {
                numbered_ids.insert(id);
            }
        }
    }

    let numbered = build_numbered_binds(cfg, numbered_ids);

    let mut used_keys: BTreeSet<String> = numbered
        .iter()
        .map(|b| b.key.to_ascii_lowercase())
        .collect();
    let special = build_named_special_binds(cfg, special_names, &mut used_keys);

    WorkspaceBinds { numbered, special }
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
            {"id": 12, "appid": "foot", "title": "term", "is_scratchpad": true, "is_named_scratchpad": false},
            {"id": 15, "appid": "firefox", "title": "Browser", "is_scratchpad": false, "is_named_scratchpad": false},
            {"id": 19, "appid": "yazi", "title": "Files", "is_scratchpad": false, "is_named_scratchpad": true}
        ]"#;
        let clients = parse_mangowm_scratchpads(json);
        assert_eq!(clients.len(), 2);

        let cfg = WorkspacesConfig::mangowm();
        let mut used: BTreeSet<String> = (1..=9).map(|i| i.to_string()).collect();
        let binds = build_mangowm_scratchpad_binds(&cfg, &clients, &mut used);
        assert_eq!(binds.len(), 2);
        assert_eq!(binds[0].key, "f");
        assert_eq!(binds[0].label, "foot");
        assert_eq!(binds[0].command, "mmsg dispatch toggle_scratchpad client,12");
        assert_eq!(binds[1].key, "y");
        assert_eq!(binds[1].label, "yazi");
        assert_eq!(binds[1].command, "mmsg dispatch toggle_scratchpad client,19");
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
