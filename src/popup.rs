use crate::config::{BindItem, ModifierMode, ChordwayConfig};
use crate::css::generate_popup_css;
use crate::hyprland::fetch_workspaces;
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, EventControllerKey,
    FlowBox, Label, Orientation, SelectionMode, Separator,
};
use gtk4_layer_shell::{KeyboardMode, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::rc::Rc;

struct ButtonEntry {
    item: BindItem,
    label_widget: Label,
}

pub fn run_popup(config: ChordwayConfig) -> glib::ExitCode {
    let sock_path = popup_socket_path();
    if UnixStream::connect(&sock_path).is_ok() {
        return glib::ExitCode::SUCCESS;
    }
    let _ = std::fs::remove_file(&sock_path);
    let listener = Rc::new(RefCell::new(UnixListener::bind(&sock_path).ok()));

    let app = Application::builder()
        .application_id("dev.chordway.popup")
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();

    let listener_for_activate = listener.clone();
    app.connect_activate(move |app| {
        build_popup_window(app, &config, &listener_for_activate);
    });

    let code = app.run_with_args::<&str>(&[]);
    let _ = std::fs::remove_file(&sock_path);
    code
}

fn popup_socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    dir.join("chordway-popup.sock")
}

fn build_popup_window(
    app: &Application,
    config: &ChordwayConfig,
    listener: &Rc<RefCell<Option<UnixListener>>>,
) {
    let window = ApplicationWindow::builder()
        .application(app)
        .title(&config.title)
        .resizable(false)
        .decorated(false)
        .build();

    window.init_layer_shell();
    window.set_layer(Layer::Overlay);
    window.set_keyboard_mode(KeyboardMode::Exclusive);
    window.add_css_class("chordway-window");

    // Apply user theme CSS
    let provider = CssProvider::new();
    provider.load_from_string(&generate_popup_css(&config.theme));
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_USER + 1,
        );
    }

    let container = GtkBox::new(Orientation::Vertical, 6);
    container.add_css_class("chordway-container");

    let title_label = Label::new(Some(&config.title));
    title_label.add_css_class("chordway-title");
    container.append(&title_label);

    let subtitle_label = Label::new(Some(&config.description));
    subtitle_label.add_css_class("chordway-subtitle");
    container.append(&subtitle_label);

    let current_mode = Rc::new(Cell::new(ModifierMode::Normal));
    let button_entries: Rc<Vec<ButtonEntry>> = Rc::new({
        let mut entries = Vec::new();

        // Collect primary items: either Hyprland numbered workspaces or static binds (or both)
        let mut primary_items = Vec::new();
        let mut special_items = Vec::new();
        let mut special_title = String::from("Special Workspaces");

        if let Some(ws_cfg) = &config.workspaces
            && ws_cfg.enabled
        {
            let ws = fetch_workspaces(ws_cfg);
            primary_items.extend(ws.numbered);
            special_items.extend(ws.special);
            special_title = ws_cfg.special_title.clone();
        }
        primary_items.extend(config.binds.iter().cloned());

        if !primary_items.is_empty() {
            let flow = create_button_grid(
                &primary_items,
                config.columns.max(1),
                &config.theme.highlight_color,
                &current_mode,
                &window,
                &mut entries,
            );
            container.append(&flow);
        }

        if !special_items.is_empty() {
            let sep = Separator::new(Orientation::Horizontal);
            sep.add_css_class("chordway-separator");
            container.append(&sep);

            let sec_label = Label::new(Some(&special_title));
            sec_label.add_css_class("chordway-section-title");
            container.append(&sec_label);

            let flow = create_button_grid(
                &special_items,
                config.columns.max(1),
                &config.theme.highlight_color,
                &current_mode,
                &window,
                &mut entries,
            );
            container.append(&flow);
        }

        entries
    });

    if let Some(hint_text) = modifier_hint_text(&button_entries) {
        let hint_label = Label::new(Some(hint_text));
        hint_label.add_css_class("chordway-hint");
        container.append(&hint_label);
    }

    // Live modifier & key handling
    let key_controller = EventControllerKey::new();
    key_controller.set_propagation_phase(gtk4::PropagationPhase::Capture);

    {
        let container = container.clone();
        let subtitle_label = subtitle_label.clone();
        let config = config.clone();
        let current_mode = current_mode.clone();
        let button_entries = button_entries.clone();

        key_controller.connect_modifiers(move |_, state| {
            let next_mode = mode_from_modifiers(state);
            if next_mode != current_mode.get() {
                current_mode.set(next_mode);
                apply_mode_ui(
                    next_mode,
                    &container,
                    &subtitle_label,
                    &config,
                    &button_entries,
                );
            }
            glib::Propagation::Proceed
        });
    }

    {
        let container = container.clone();
        let subtitle_label = subtitle_label.clone();
        let config = config.clone();
        let current_mode = current_mode.clone();
        let button_entries = button_entries.clone();

        key_controller.connect_key_released(move |_, keyval, _, state| {
            let mut effective = state;
            if matches!(
                keyval,
                gdk::Key::Alt_L | gdk::Key::Alt_R | gdk::Key::Meta_L | gdk::Key::Meta_R
            ) {
                effective.remove(gdk::ModifierType::ALT_MASK);
            } else if matches!(keyval, gdk::Key::Shift_L | gdk::Key::Shift_R) {
                effective.remove(gdk::ModifierType::SHIFT_MASK);
            }

            let next_mode = mode_from_modifiers(effective);
            if next_mode != current_mode.get() {
                current_mode.set(next_mode);
                apply_mode_ui(
                    next_mode,
                    &container,
                    &subtitle_label,
                    &config,
                    &button_entries,
                );
            }
        });
    }

    {
        let window = window.clone();
        let container = container.clone();
        let subtitle_label = subtitle_label.clone();
        let config = config.clone();
        let current_mode = current_mode.clone();
        let button_entries = button_entries.clone();

        key_controller.connect_key_pressed(move |_, keyval, keycode, state| {
            if keyval == gdk::Key::Escape {
                window.close();
                return glib::Propagation::Stop;
            }

            let mut effective = state;
            if matches!(
                keyval,
                gdk::Key::Alt_L | gdk::Key::Alt_R | gdk::Key::Meta_L | gdk::Key::Meta_R
            ) {
                effective.insert(gdk::ModifierType::ALT_MASK);
            } else if matches!(keyval, gdk::Key::Shift_L | gdk::Key::Shift_R) {
                effective.insert(gdk::ModifierType::SHIFT_MASK);
            }

            let mode = mode_from_modifiers(effective);
            if mode != current_mode.get() {
                current_mode.set(mode);
                apply_mode_ui(
                    mode,
                    &container,
                    &subtitle_label,
                    &config,
                    &button_entries,
                );
            }

            if let Some(pressed) = normalize_key_name(keyval, keycode) {
                for entry in button_entries.iter() {
                    if !entry.item.key.is_empty() && entry.item.key.eq_ignore_ascii_case(&pressed) {
                        if let Some(cmd) = entry.item.command_for_mode(mode) {
                            spawn_command(cmd);
                        }
                        if !entry.item.stay_open {
                            window.close();
                        }
                        return glib::Propagation::Stop;
                    }
                }
            }

            glib::Propagation::Stop
        });
    }

    container.set_focusable(true);
    window.add_controller(key_controller);
    window.set_child(Some(&container));

    if let Some(listener) = listener.borrow_mut().take() {
        let weak_win = glib::SendWeakRef::from(window.downgrade());
        std::thread::spawn(move || {
            if listener.accept().is_ok() {
                glib::MainContext::default().invoke(move || {
                    if let Some(win) = weak_win.upgrade() {
                        win.close();
                    }
                });
            }
        });
    }

    window.present();
    container.grab_focus();
}

fn create_button_grid(
    items: &[BindItem],
    columns: u32,
    highlight_color: &str,
    current_mode: &Rc<Cell<ModifierMode>>,
    window: &ApplicationWindow,
    entries_out: &mut Vec<ButtonEntry>,
) -> FlowBox {
    let flow = FlowBox::builder()
        .selection_mode(SelectionMode::None)
        .homogeneous(true)
        .max_children_per_line(columns)
        .min_children_per_line(columns)
        .row_spacing(10)
        .column_spacing(12)
        .build();
    flow.set_can_focus(false);

    for item in items {
        let btn = Button::new();
        btn.add_css_class("chordway-btn");
        btn.set_can_focus(false);

        let label_widget = Label::new(None);
        set_button_label(&label_widget, item, ModifierMode::Normal, highlight_color);
        btn.set_child(Some(&label_widget));

        let item_clone = item.clone();
        let current_mode_clone = current_mode.clone();
        let window_clone = window.clone();
        btn.connect_clicked(move |_| {
            let mode = current_mode_clone.get();
            if let Some(cmd) = item_clone.command_for_mode(mode) {
                spawn_command(cmd);
            }
            if !item_clone.stay_open {
                window_clone.close();
            }
        });

        flow.insert(&btn, -1);
        entries_out.push(ButtonEntry {
            item: item.clone(),
            label_widget,
        });
    }

    flow
}

fn set_button_label(
    label_widget: &Label,
    item: &BindItem,
    mode: ModifierMode,
    highlight_color: &str,
) {
    let label = item.label_for_mode(mode);
    if item.show_key && !item.key.is_empty() {
        label_widget.set_text(&format!("{}: {}", item.key, label));
        return;
    }

    if item.highlight_key
        && let Some(key_ch) = item.key.chars().next()
        && let Some((byte_idx, matched_ch)) = label
            .char_indices()
            .find(|(_, c)| c.eq_ignore_ascii_case(&key_ch))
    {
        let before = glib::markup_escape_text(&label[..byte_idx]);
        let ch_end = byte_idx + matched_ch.len_utf8();
        let matched = glib::markup_escape_text(&label[byte_idx..ch_end]);
        let after = glib::markup_escape_text(&label[ch_end..]);
        let color = glib::markup_escape_text(highlight_color);
        label_widget.set_markup(&format!(
            "{before}<span foreground=\"{color}\">{matched}</span>{after}"
        ));
        return;
    }

    label_widget.set_text(label);
}

fn apply_mode_ui(
    mode: ModifierMode,
    container: &GtkBox,
    subtitle_label: &Label,
    config: &ChordwayConfig,
    entries: &[ButtonEntry],
) {
    container.remove_css_class("mode-alt");
    container.remove_css_class("mode-shift");
    match mode {
        ModifierMode::Normal => {}
        ModifierMode::Alt => container.add_css_class("mode-alt"),
        ModifierMode::Shift => container.add_css_class("mode-shift"),
    }

    subtitle_label.set_text(config.description_for_mode(mode));

    for entry in entries {
        set_button_label(
            &entry.label_widget,
            &entry.item,
            mode,
            &config.theme.highlight_color,
        );
    }
}

fn modifier_hint_text(entries: &[ButtonEntry]) -> Option<&'static str> {
    let has_alt = entries.iter().any(|e| {
        e.item
            .alt_command
            .as_deref()
            .is_some_and(|s| !s.is_empty())
            || e.item
                .alt_label
                .as_deref()
                .is_some_and(|s| !s.is_empty())
    });
    let has_shift = entries.iter().any(|e| {
        e.item
            .shift_command
            .as_deref()
            .is_some_and(|s| !s.is_empty())
            || e.item
                .shift_label
                .as_deref()
                .is_some_and(|s| !s.is_empty())
    });

    match (has_alt, has_shift) {
        (true, true) => Some("Press and hold Alt or Shift for more options"),
        (true, false) => Some("Press and hold Alt for more options"),
        (false, true) => Some("Press and hold Shift for more options"),
        (false, false) => None,
    }
}

fn mode_from_modifiers(state: gdk::ModifierType) -> ModifierMode {
    if state.contains(gdk::ModifierType::ALT_MASK) {
        ModifierMode::Alt
    } else if state.contains(gdk::ModifierType::SHIFT_MASK) {
        ModifierMode::Shift
    } else {
        ModifierMode::Normal
    }
}

/// Resolves the unshifted (level 0) key name from the hardware keycode so `Shift+1` still matches `"1"`.
fn normalize_key_name(keyval: gdk::Key, keycode: u32) -> Option<String> {
    if let Some(display) = gdk::Display::default()
        && let Some(keys) = display.map_keycode(keycode)
    {
        for (keymap_key, mapped_keyval) in keys {
            if keymap_key.level() == 0 && keymap_key.group() == 0 {
                return keyval_to_string(mapped_keyval);
            }
        }
    }
    keyval_to_string(keyval)
}

fn keyval_to_string(keyval: gdk::Key) -> Option<String> {
    if let Some(ch) = keyval.to_unicode()
        && !ch.is_control()
    {
        return Some(ch.to_ascii_lowercase().to_string());
    }
    keyval.name().map(|s| s.to_string())
}

fn spawn_command(cmd: &str) {
    let _ = Command::new("sh")
        .args(["-c", cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
