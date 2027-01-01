# ChordWay

A native Wayland keybind menu and bind generator inspired by Rofi and Neovim's `which-key`, with built-in workspace switchers for Hyprland, MangoWM, and Niri.

The advantages come from the fact this sets you up so you don't have to memorize a lot of key bindings. When you press printscreen, you typically take a screenshot of your desktop, then some combo allows you to takea regional based screenshot. Then if you have OCR set up to grab text that would have its own etc etc. Instead you can set this to 1 keybind, then select the option.

## Screenshots

### Menu Examples

| Workspaces | Hyprland Special Workspaces | Screenshots & OCR | Color Picker |
| :---: | :---: | :---: | :---: |
| ![Workspaces menu](assets/screenshots/workspaces.jpg) | ![Hyprland Special Workspaces menu](assets/screenshots/workspaces-special.jpg) | ![Screenshots menu](assets/screenshots/screenshots.jpg) | ![Color Picker menu](assets/screenshots/color-picker.png) |

### Bind Generator & Editor

![Editor General and Style](assets/screenshots/editor-1.png)

![Editor Binds Tab](assets/screenshots/editor-2.png)

## Installation

### Prerequisites

- Rust and Cargo
- GTK4 and `gtk4-layer-shell` development libraries

### Install

```bash
git clone https://github.com/<your-username>/chordway.git
cd chordway
./install.sh
```

`install.sh` builds the release binary, installs `chordway` to `~/.local/bin/chordway`, installs the desktop entry and icon, and runs `chordway install` to create `~/.config/chordway/` with default executable workspace configs:

- `~/.config/chordway/workspaces.toml` (Hyprland)
- `~/.config/chordway/MangoWorkspaces.toml` (MangoWM)
- `~/.config/chordway/NiriWorkspaces.toml` (Niri)

Existing files in `~/.config/chordway/` are preserved. Make sure `~/.local/bin` is in your `PATH`.

## Using Chordway

### Bind Generator & Editor

Launch the editor with:

```bash
chordway
```

When opened without arguments, ChordWay detects your running Wayland compositor (Hyprland, MangoWM, or Niri), loads its workspace config, and defaults the **WM Keybind** command generator at the bottom of the window to your compositor's syntax so you can copy and paste it into your WM config.

From the editor you can:

- Switch between configs in `~/.config/chordway/` or create new ones with **+ New Config**.
- Customize titles, descriptions, columns, colors, borders, rounded corners, opacity, and fonts.
- Enable a **Workspaces Provider** (Hyprland, MangoWM, or Niri) or add custom keybinds in the **Binds** tab.
- Save configs with executable permissions (`#!/usr/bin/env -S chordway open`) using **Save Executable** and preview them with **Test Popup**.

### Opening Menus

Open any config by name (from `~/.config/chordway/`) or path:

```bash
chordway open workspaces
chordway open MangoWorkspaces
chordway open NiriWorkspaces
```

Because saved configs are executable, you can also run them directly (for example, `~/.config/chordway/workspaces.toml`).

While a menu is open:

- Press a key to run its primary action.
- Hold **Alt** or **Shift** to preview the alternate description/theme and trigger the corresponding alt or shift command (for example, moving or silently moving the active window to a workspace).

### CLI Reference

- `chordway` / `chordway edit [config]` — Open the bind generator/editor
- `chordway open <config>` — Open a menu from `~/.config/chordway/` or a file path (toggles instantly when `chordway daemon` is running)
- `chordway daemon` — Keep ChordWay running in the background for instant popup toggling
- `chordway new <name> [--workspaces | --mangowm-workspaces | --niri-workspaces]` — Create a new executable config and open it in the editor
- `chordway list` — List `.toml` configs in `~/.config/chordway/`
- `chordway install` — Initialize `~/.config/chordway/` and seed missing default workspace configs
