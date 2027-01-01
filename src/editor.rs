use crate::config::{
    BindItem, ChordwayConfig, ModifierMode, ThemeConfig, WorkspaceProvider, WorkspacesConfig,
    config_path_for_name, default_config_dir, default_workspaces_filename, detect_wm, list_configs,
    list_styles, style_path_for_name,
};
use crate::css::generate_popup_css;
use gtk4::gdk;
use gtk4::glib;
use gtk4::prelude::*;
use gtk4::{
    Adjustment, Application, ApplicationWindow, Box as GtkBox, Button, CheckButton, ColorDialog,
    ColorDialogButton, CssProvider, DropDown, Entry, FlowBox, Frame, Grid, Label, Notebook,
    Orientation, ScrolledWindow, SelectionMode, SpinButton, StringList, Switch, ToggleButton,
    Window,
};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;

struct BindRowWidgets {
    container: Frame,
    key: Entry,
    label: Entry,
    alt_label: Entry,
    shift_label: Entry,
    command: Entry,
    alt_command: Entry,
    shift_command: Entry,
    show_key: CheckButton,
}

#[derive(Clone)]
struct ProviderPanel {
    enabled_switch: Switch,
    grid: Grid,
    numbered_switch: Switch,
    count_spin: SpinButton,
    special_switch: Switch,
    special_title_entry: Entry,
    default_special_title: &'static str,
}

impl ProviderPanel {
    fn reset_defaults(&self) {
        self.enabled_switch.set_active(false);
        self.grid.set_visible(false);
        self.numbered_switch.set_active(true);
        self.count_spin.set_value(9.0);
        self.special_switch.set_active(true);
        self.special_title_entry.set_text(self.default_special_title);
    }

    fn apply_config(&self, ws: &WorkspacesConfig) {
        self.enabled_switch.set_active(ws.enabled);
        self.grid.set_visible(ws.enabled);
        self.numbered_switch.set_active(ws.show_numbered);
        self.count_spin.set_value(ws.numbered_count as f64);
        self.special_switch.set_active(ws.show_special);
        self.special_title_entry.set_text(&ws.special_title);
    }

    fn to_config(&self, provider: WorkspaceProvider) -> WorkspacesConfig {
        let mut ws = WorkspacesConfig::for_provider(provider);
        ws.enabled = true;
        ws.show_numbered = self.numbered_switch.is_active();
        ws.numbered_count = self.count_spin.value() as u32;
        ws.show_special = self.special_switch.is_active();
        let st = self.special_title_entry.text().trim().to_string();
        if !st.is_empty() {
            ws.special_title = st;
        }
        ws
    }
}

struct EditorWidgets {
    config_dropdown: DropDown,
    dropdown_paths: Rc<RefCell<Vec<PathBuf>>>,
    suppress_dropdown: Rc<Cell<bool>>,
    path_entry: Entry,
    status_label: Label,
    wm_format_dropdown: DropDown,
    wm_snippet_entry: Entry,
    title_entry: Entry,
    desc_entry: Entry,
    alt_desc_entry: Entry,
    shift_desc_entry: Entry,
    columns_spin: SpinButton,

    bg_color: ColorDialogButton,
    alt_bg_color: ColorDialogButton,
    shift_bg_color: ColorDialogButton,
    text_color: ColorDialogButton,
    highlight_color: ColorDialogButton,
    btn_bg_color: ColorDialogButton,
    btn_text_color: ColorDialogButton,
    border_color: ColorDialogButton,
    win_border_color: ColorDialogButton,

    border_width_spin: SpinButton,
    win_border_width_spin: SpinButton,
    btn_radius_spin: SpinButton,
    win_radius_spin: SpinButton,
    btn_padding_spin: SpinButton,
    btn_spacing_spin: SpinButton,
    title_font_spin: SpinButton,
    desc_font_spin: SpinButton,
    header_bg_enabled_switch: Switch,
    header_bg_color: ColorDialogButton,
    header_radius_spin: SpinButton,
    header_opacity_spin: SpinButton,
    win_opacity_spin: SpinButton,
    bg_opacity_spin: SpinButton,
    font_dropdown: DropDown,
    font_families: Vec<String>,
    styles_dropdown: DropDown,
    style_paths: Rc<RefCell<Vec<PathBuf>>>,
    suppress_styles_dropdown: Rc<Cell<bool>>,

    providers: Vec<(WorkspaceProvider, ProviderPanel)>,

    binds_box: GtkBox,
    bind_rows: Rc<RefCell<Vec<BindRowWidgets>>>,
    preview: Rc<RefCell<Option<LivePreviewWidgets>>>,
}

struct LivePreviewWidgets {
    window: Window,
    css_provider: CssProvider,
    container: GtkBox,
    title_label: Label,
    subtitle_label: Label,
    grid_host: GtkBox,
    mode: Rc<Cell<ModifierMode>>,
}

pub fn run_editor(initial_path: Option<PathBuf>) -> glib::ExitCode {
    let app = Application::builder()
        .application_id("dev.chordway.editor")
        .build();

    app.connect_activate(move |app| {
        build_editor_window(app, initial_path.clone());
    });

    app.run_with_args::<&str>(&[])
}

fn build_editor_window(app: &Application, initial_path: Option<PathBuf>) {
    let window = ApplicationWindow::builder()
        .application(app)
        .title("ChordWay — Bind Generator")
        .default_width(950)
        .default_height(840)
        .resizable(false)
        .build();
    window.set_icon_name(Some("chordway"));
    window.add_css_class("chordway-editor");

    let detected_wm = detect_wm();
    let default_path = initial_path
        .clone()
        .unwrap_or_else(|| default_config_dir().join(default_workspaces_filename(detected_wm)));

    let initial_cfg = if default_path.exists() {
        ChordwayConfig::load_from_file(&default_path)
            .unwrap_or_else(|_| ChordwayConfig::preset_for_provider(detected_wm))
    } else {
        ChordwayConfig::preset_for_provider(detected_wm)
    };

    let root = GtkBox::new(Orientation::Vertical, 10);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    // Top bar: 2 compact rows (config switcher/actions + file path)
    let top_row1 = GtkBox::new(Orientation::Horizontal, 8);
    let config_dropdown = DropDown::from_strings(&[]);
    let new_btn = Button::with_label("+ New Bind");
    let save_btn = Button::with_label("Save Changes");
    let preview_btn = ToggleButton::with_label("Live Preview");
    let test_btn = Button::with_label("Test Config");

    top_row1.append(&Label::new(Some("Configs:")));
    top_row1.append(&config_dropdown);
    top_row1.append(&new_btn);
    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    top_row1.append(&spacer);
    top_row1.append(&save_btn);
    top_row1.append(&preview_btn);
    top_row1.append(&test_btn);
    root.append(&top_row1);

    let top_row2 = GtkBox::new(Orientation::Horizontal, 8);
    let path_entry = Entry::builder()
        .text(default_path.to_string_lossy().as_ref())
        .hexpand(true)
        .build();
    let load_btn = Button::with_label("Load");
    let presets_dropdown = DropDown::from_strings(&[
        "Presets",
        "Hyprland Preset",
        "MangoWM Preset",
        "Niri Preset",
    ]);

    top_row2.append(&Label::new(Some("Path:")));
    top_row2.append(&path_entry);
    top_row2.append(&load_btn);
    top_row2.append(&presets_dropdown);
    root.append(&top_row2);

    let status_label = Label::new(Some("Ready. Configs are saved with +x permissions."));
    status_label.set_halign(gtk4::Align::Start);
    root.append(&status_label);

    // Tabbed main content
    let notebook = Notebook::new();
    notebook.set_vexpand(true);
    notebook.set_hexpand(true);

    // Tab 1: General & Style
    let general_scrolled = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .build();
    let content = GtkBox::new(Orientation::Vertical, 14);
    content.set_margin_top(12);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);

    // 1. General & Descriptions (2-column grid)
    let general_grid = Grid::builder()
        .row_spacing(8)
        .column_spacing(18)
        .column_homogeneous(false)
        .build();
    general_grid.set_margin_top(8);
    general_grid.set_margin_bottom(8);
    general_grid.set_margin_start(10);
    general_grid.set_margin_end(10);

    let title_entry = Entry::new();
    title_entry.set_hexpand(true);
    let desc_entry = Entry::new();
    desc_entry.set_hexpand(true);
    let alt_desc_entry = Entry::new();
    alt_desc_entry.set_hexpand(true);
    let shift_desc_entry = Entry::new();
    shift_desc_entry.set_hexpand(true);
    let columns_spin = SpinButton::new(Some(&Adjustment::new(3.0, 1.0, 12.0, 1.0, 1.0, 0.0)), 1.0, 0);
    columns_spin.set_halign(gtk4::Align::Start);
    let title_font_spin =
        SpinButton::new(Some(&Adjustment::new(22.0, 8.0, 64.0, 1.0, 2.0, 0.0)), 1.0, 0);
    title_font_spin.set_halign(gtk4::Align::Start);
    let desc_font_spin =
        SpinButton::new(Some(&Adjustment::new(13.0, 8.0, 48.0, 1.0, 2.0, 0.0)), 1.0, 0);
    desc_font_spin.set_halign(gtk4::Align::Start);
    let header_bg_enabled_switch = Switch::new();
    header_bg_enabled_switch.set_halign(gtk4::Align::Start);
    let header_bg_color = make_color_btn();
    let header_radius_spin =
        SpinButton::new(Some(&Adjustment::new(10.0, 0.0, 32.0, 1.0, 1.0, 0.0)), 1.0, 0);
    header_radius_spin.set_halign(gtk4::Align::Start);
    let header_opacity_spin =
        SpinButton::new(Some(&Adjustment::new(0.5, 0.0, 1.0, 0.05, 0.1, 0.0)), 0.05, 2);
    header_opacity_spin.set_halign(gtk4::Align::Start);

    add_grid_row_col(&general_grid, 0, 0, "Window Title:", &title_entry);
    add_grid_row_col(&general_grid, 0, 2, "Grid Columns:", &columns_spin);
    add_grid_row_col(&general_grid, 1, 0, "Description:", &desc_entry);
    add_grid_row_col(&general_grid, 1, 2, "Alt Description:", &alt_desc_entry);
    add_grid_row_col(&general_grid, 2, 0, "Shift Description:", &shift_desc_entry);
    add_grid_row_col(&general_grid, 2, 2, "Title Font Size (px):", &title_font_spin);
    add_grid_row_col(&general_grid, 3, 0, "Description Font Size (px):", &desc_font_spin);
    add_grid_row_col(&general_grid, 3, 2, "Header Background:", &header_bg_enabled_switch);
    add_grid_row_col(&general_grid, 4, 0, "Header Bg Color:", &header_bg_color);
    add_grid_row_col(&general_grid, 4, 2, "Header Radius (px):", &header_radius_spin);
    add_grid_row_col(&general_grid, 5, 0, "Header Opacity:", &header_opacity_spin);

    let general_frame = make_bold_frame("Window & Descriptions");
    general_frame.set_child(Some(&general_grid));
    content.append(&general_frame);

    // 2. Colors & Styling (2-column grid: Colors on left, Borders & Corners on right)
    let style_grid = Grid::builder().row_spacing(8).column_spacing(18).build();
    style_grid.set_margin_top(8);
    style_grid.set_margin_bottom(8);
    style_grid.set_margin_start(10);
    style_grid.set_margin_end(10);

    let bg_color = make_color_btn();
    let alt_bg_color = make_color_btn();
    let shift_bg_color = make_color_btn();
    let text_color = make_color_btn();
    let highlight_color = make_color_btn();
    let btn_bg_color = make_color_btn();
    let btn_text_color = make_color_btn();
    let border_color = make_color_btn();
    let win_border_color = make_color_btn();

    let border_width_spin =
        SpinButton::new(Some(&Adjustment::new(2.0, 0.0, 12.0, 1.0, 1.0, 0.0)), 1.0, 0);
    border_width_spin.set_halign(gtk4::Align::Start);
    let win_border_width_spin =
        SpinButton::new(Some(&Adjustment::new(2.0, 0.0, 12.0, 1.0, 1.0, 0.0)), 1.0, 0);
    win_border_width_spin.set_halign(gtk4::Align::Start);
    let btn_radius_spin =
        SpinButton::new(Some(&Adjustment::new(10.0, 0.0, 32.0, 1.0, 1.0, 0.0)), 1.0, 0);
    btn_radius_spin.set_halign(gtk4::Align::Start);
    let win_radius_spin =
        SpinButton::new(Some(&Adjustment::new(14.0, 0.0, 32.0, 1.0, 1.0, 0.0)), 1.0, 0);
    win_radius_spin.set_halign(gtk4::Align::Start);
    let btn_padding_spin =
        SpinButton::new(Some(&Adjustment::new(8.0, 0.0, 40.0, 1.0, 2.0, 0.0)), 1.0, 0);
    btn_padding_spin.set_halign(gtk4::Align::Start);
    let btn_spacing_spin =
        SpinButton::new(Some(&Adjustment::new(10.0, 0.0, 40.0, 1.0, 2.0, 0.0)), 1.0, 0);
    btn_spacing_spin.set_halign(gtk4::Align::Start);
    let win_opacity_spin =
        SpinButton::new(Some(&Adjustment::new(1.0, 0.0, 1.0, 0.05, 0.1, 0.0)), 0.05, 2);
    win_opacity_spin.set_halign(gtk4::Align::Start);
    let bg_opacity_spin =
        SpinButton::new(Some(&Adjustment::new(1.0, 0.0, 1.0, 0.05, 0.1, 0.0)), 0.05, 2);
    bg_opacity_spin.set_halign(gtk4::Align::Start);

    let font_families = list_fonts();
    let font_refs: Vec<&str> = font_families.iter().map(String::as_str).collect();
    let font_dropdown = DropDown::from_strings(&font_refs);
    font_dropdown.set_expression(Some(&gtk4::PropertyExpression::new(
        gtk4::StringObject::static_type(),
        gtk4::Expression::NONE,
        "string",
    )));
    font_dropdown.set_enable_search(true);
    font_dropdown.set_halign(gtk4::Align::Start);
    configure_font_dropdown_preview(&font_dropdown);

    // Left column (cols 0-1): Colors
    add_grid_row_col(&style_grid, 0, 0, "Background (Normal):", &bg_color);
    add_grid_row_col(&style_grid, 1, 0, "Background (Alt):", &alt_bg_color);
    add_grid_row_col(&style_grid, 2, 0, "Background (Shift):", &shift_bg_color);
    add_grid_row_col(&style_grid, 3, 0, "Text Color:", &text_color);
    add_grid_row_col(&style_grid, 4, 0, "Button Background:", &btn_bg_color);
    add_grid_row_col(&style_grid, 5, 0, "Button Text Color:", &btn_text_color);
    add_grid_row_col(&style_grid, 6, 0, "Key Highlight Color:", &highlight_color);
    add_grid_row_col(&style_grid, 7, 0, "Font Family:", &font_dropdown);
    add_grid_row_col(&style_grid, 8, 0, "Background Opacity:", &bg_opacity_spin);

    // Right column (cols 2-3): Borders & Corners
    add_grid_row_col(
        &style_grid,
        0,
        2,
        "Button Border Width (px):",
        &border_width_spin,
    );
    add_grid_row_col(&style_grid, 1, 2, "Button Border Color:", &border_color);
    add_grid_row_col(&style_grid, 2, 2, "Button Radius (px):", &btn_radius_spin);
    add_grid_row_col(&style_grid, 3, 2, "Window Radius (px):", &win_radius_spin);
    add_grid_row_col(
        &style_grid,
        4,
        2,
        "Window Border Width (px):",
        &win_border_width_spin,
    );
    add_grid_row_col(&style_grid, 5, 2, "Window Border Color:", &win_border_color);
    add_grid_row_col(&style_grid, 6, 2, "Button Padding (px):", &btn_padding_spin);
    add_grid_row_col(&style_grid, 7, 2, "Button Spacing (px):", &btn_spacing_spin);
    add_grid_row_col(&style_grid, 8, 2, "Window Opacity:", &win_opacity_spin);

    let style_frame = Frame::new(None);
    style_frame.add_css_class("chordway-section");
    let style_header = GtkBox::new(Orientation::Horizontal, 8);
    let style_title = Label::new(Some("Colors & Button Styling"));
    style_title.add_css_class("chordway-section-heading");
    let save_style_btn = Button::with_label("Save Style");
    let styles_dropdown = DropDown::from_strings(&["Load Style..."]);
    style_header.append(&style_title);
    style_header.append(&save_style_btn);
    style_header.append(&styles_dropdown);
    style_frame.set_label_widget(Some(&style_header));
    style_frame.set_child(Some(&style_grid));
    content.append(&style_frame);

    general_scrolled.set_child(Some(&content));
    notebook.append_page(&general_scrolled, Some(&Label::new(Some("General & Style"))));

    // Tab 2: Workspaces Providers (Hyprland, MangoWM, Niri)
    let ws_scrolled = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .build();
    let ws_content = GtkBox::new(Orientation::Vertical, 14);
    ws_content.set_margin_top(12);
    ws_content.set_margin_bottom(12);
    ws_content.set_margin_start(12);
    ws_content.set_margin_end(12);

    let provider_specs = [
        (
            WorkspaceProvider::Hyprland,
            "Hyprland Workspaces Provider",
            "Show Special:",
            "Special Title:",
            "Special Workspaces",
        ),
        (
            WorkspaceProvider::MangoWm,
            "Mango Workspaces Provider",
            "Show Scratchpads:",
            "Scratchpads Title:",
            "Scratchpads",
        ),
        (
            WorkspaceProvider::Niri,
            "Niri Workspaces Provider",
            "Show Named:",
            "Named Title:",
            "Named Workspaces",
        ),
    ];

    let mut providers = Vec::with_capacity(provider_specs.len());
    let mut convert_buttons = Vec::with_capacity(provider_specs.len());
    for (provider, title, special_lbl, title_lbl, default_special_title) in provider_specs {
        let (frame, panel, convert_btn) =
            build_provider_section(title, special_lbl, title_lbl, default_special_title);
        ws_content.append(&frame);
        providers.push((provider, panel));
        convert_buttons.push((provider, convert_btn));
    }

    ws_scrolled.set_child(Some(&ws_content));
    notebook.append_page(&ws_scrolled, Some(&Label::new(Some("Workspaces"))));

    // Tab 3: Custom Binds
    let editor_css = CssProvider::new();
    editor_css.load_from_string(
        r#"
        window.chordway-editor {
            background-color: #16161a;
        }
        window.chordway-editor notebook > stack {
            background-color: #1c1c22;
        }
        frame.chordway-section {
            background-color: #262730;
            border: 1px solid #3f414d;
            border-radius: 10px;
            padding: 6px 10px;
        }
        frame.chordway-section > border {
            border: none;
        }
        .chordway-section-heading {
            font-size: 14px;
            font-weight: 800;
            color: #facc15;
            padding: 0 4px;
        }
        .chordway-binds-tab {
            background-color: #16161a;
            padding: 12px;
        }
        .chordway-binds-tab scrolledwindow,
        .chordway-binds-tab viewport {
            background-color: #16161a;
        }
        button.chordway-add-bind-btn,
        button.chordway-add-bind-btn label {
            color: #facc15;
            font-weight: bold;
        }
        "#,
    );
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &editor_css,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }

    let binds_tab = GtkBox::new(Orientation::Vertical, 8);
    binds_tab.add_css_class("chordway-binds-tab");

    let binds_btn_row = GtkBox::new(Orientation::Horizontal, 8);
    let add_bind_btn = Button::with_label("+ Add Bind");
    add_bind_btn.add_css_class("chordway-add-bind-btn");
    let dup_bind_btn = Button::with_label("Duplicate Bind");
    binds_btn_row.append(&add_bind_btn);
    binds_btn_row.append(&dup_bind_btn);
    binds_tab.append(&binds_btn_row);

    let binds_scrolled = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .build();
    let binds_box = GtkBox::new(Orientation::Vertical, 16);
    binds_box.set_margin_top(4);
    binds_box.set_margin_bottom(4);
    binds_box.set_margin_end(8);
    binds_scrolled.set_child(Some(&binds_box));
    binds_tab.append(&binds_scrolled);

    notebook.append_page(&binds_tab, Some(&Label::new(Some("Binds"))));

    // Tab 3: About
    let about_tab = build_about_tab();
    notebook.append_page(&about_tab, Some(&Label::new(Some("About"))));
    root.append(&notebook);

    // 5. WM Keybind Command Output with WM Format selector
    let wm_hint_label = Label::new(None);
    wm_hint_label.set_halign(gtk4::Align::Center);
    wm_hint_label.set_markup(
        "<span size=\"small\" foreground=\"#facc15\">remember to replace the word \"KEY\" with appropriate bind.</span>",
    );
    root.append(&wm_hint_label);

    let wm_bar = GtkBox::new(Orientation::Horizontal, 8);
    let wm_format_dropdown =
        DropDown::from_strings(&["Hyprlua", "Hyprland (.conf)", "Niri (.kdl)", "MangoWM"]);
    wm_format_dropdown.set_selected(match detected_wm {
        WorkspaceProvider::Hyprland => 0,
        WorkspaceProvider::Niri => 2,
        WorkspaceProvider::MangoWm => 3,
    });
    let wm_snippet_entry = Entry::builder().editable(false).hexpand(true).build();
    let copy_btn = Button::with_label("Copy Command");
    let close_btn = Button::with_label("Close");
    wm_bar.append(&Label::new(Some("WM Keybind:")));
    wm_bar.append(&wm_format_dropdown);
    wm_bar.append(&wm_snippet_entry);
    wm_bar.append(&copy_btn);
    wm_bar.append(&close_btn);
    root.append(&wm_bar);

    let widgets = Rc::new(EditorWidgets {
        config_dropdown,
        dropdown_paths: Rc::new(RefCell::new(Vec::new())),
        suppress_dropdown: Rc::new(Cell::new(false)),
        path_entry,
        status_label,
        wm_format_dropdown,
        wm_snippet_entry,
        title_entry,
        desc_entry,
        alt_desc_entry,
        shift_desc_entry,
        columns_spin,
        bg_color,
        alt_bg_color,
        shift_bg_color,
        text_color,
        highlight_color,
        btn_bg_color,
        btn_text_color,
        border_color,
        win_border_color,
        border_width_spin,
        win_border_width_spin,
        btn_radius_spin,
        win_radius_spin,
        btn_padding_spin,
        btn_spacing_spin,
        title_font_spin,
        desc_font_spin,
        header_bg_enabled_switch,
        header_bg_color,
        header_radius_spin,
        header_opacity_spin,
        win_opacity_spin,
        bg_opacity_spin,
        font_dropdown,
        font_families,
        styles_dropdown,
        style_paths: Rc::new(RefCell::new(Vec::new())),
        suppress_styles_dropdown: Rc::new(Cell::new(false)),
        providers,
        binds_box,
        bind_rows: Rc::new(RefCell::new(Vec::new())),
        preview: Rc::new(RefCell::new(None)),
    });

    populate_editor(&widgets, &initial_cfg);
    refresh_config_dropdown(&widgets, Some(&default_path));
    refresh_styles_dropdown(&widgets);
    update_wm_snippet(&widgets);
    wire_live_preview_signals(&widgets);

    // Wire Workspaces Provider toggles (mutually exclusive) & Convert buttons
    for (idx, (provider, panel)) in widgets.providers.iter().enumerate() {
        let w = widgets.clone();
        let grid = panel.grid.clone();
        panel.enabled_switch.connect_active_notify(move |sw| {
            let active = sw.is_active();
            grid.set_visible(active);
            if active {
                for (other_idx, (_, other_panel)) in w.providers.iter().enumerate() {
                    if other_idx != idx && other_panel.enabled_switch.is_active() {
                        other_panel.enabled_switch.set_active(false);
                    }
                }
            }
        });

        let w = widgets.clone();
        let nb = notebook.clone();
        let count_spin = panel.count_spin.clone();
        let numbered_switch = panel.numbered_switch.clone();
        let p = *provider;
        let (_, convert_btn) = &convert_buttons[idx];
        convert_btn.connect_clicked(move |_| {
            convert_numbered_to_binds(
                &w,
                &nb,
                count_spin.value() as u32,
                &numbered_switch,
                &WorkspacesConfig::for_provider(p),
            );
        });
    }

    // Wire WM Format DropDown
    {
        let w = widgets.clone();
        widgets.wm_format_dropdown.connect_selected_notify(move |_| {
            update_wm_snippet(&w);
        });
    }

    // Wire Config Switcher DropDown
    {
        let w = widgets.clone();
        widgets.config_dropdown.connect_selected_notify(move |dd| {
            if w.suppress_dropdown.get() {
                return;
            }
            let idx = dd.selected() as usize;
            let path_opt = w.dropdown_paths.borrow().get(idx).cloned();
            if let Some(path) = path_opt {
                w.path_entry.set_text(path.to_string_lossy().as_ref());
                match ChordwayConfig::load_from_file(&path) {
                    Ok(cfg) => {
                        populate_editor(&w, &cfg);
                        update_wm_snippet(&w);
                        w.status_label
                            .set_text(&format!("Loaded {}", path.display()));
                    }
                    Err(e) => w.status_label.set_text(&format!("Error: {e}")),
                }
            }
        });
    }

    // Wire + New Config
    {
        let w = widgets.clone();
        let parent_win = window.clone();
        new_btn.connect_clicked(move |_| {
            show_new_config_dialog(&parent_win, &w);
        });
    }

    // Wire Add Bind & Duplicate Bind
    {
        let w = widgets.clone();
        add_bind_btn.connect_clicked(move |_| {
            append_bind_row(&w, &BindItem::default());
        });
    }
    {
        let w = widgets.clone();
        dup_bind_btn.connect_clicked(move |_| {
            duplicate_last_bind(&w);
        });
    }

    // Wire Save
    {
        let w = widgets.clone();
        save_btn.connect_clicked(move |_| {
            let path = PathBuf::from(w.path_entry.text().as_str());
            let cfg = collect_config(&w);
            match cfg.save_executable(&path) {
                Ok(()) => {
                    refresh_config_dropdown(&w, Some(&path));
                    w.status_label
                        .set_text(&format!("Saved executable config to {}", path.display()));
                    update_wm_snippet(&w);
                }
                Err(e) => w.status_label.set_text(&format!("Error: {e}")),
            }
        });
    }

    // Wire Load
    {
        let w = widgets.clone();
        load_btn.connect_clicked(move |_| {
            let path = PathBuf::from(w.path_entry.text().as_str());
            match ChordwayConfig::load_from_file(&path) {
                Ok(cfg) => {
                    populate_editor(&w, &cfg);
                    update_wm_snippet(&w);
                    w.status_label
                        .set_text(&format!("Loaded {}", path.display()));
                }
                Err(e) => w.status_label.set_text(&format!("Error: {e}")),
            }
        });
    }

    // Wire Workspaces Presets dropdown
    {
        let w = widgets.clone();
        presets_dropdown.connect_selected_notify(move |dd| {
            let idx = dd.selected();
            if idx == 0 {
                return;
            }
            match idx {
                1 => {
                    populate_editor(&w, &ChordwayConfig::workspaces_preset());
                    w.status_label.set_text("Loaded Hyprland Workspaces preset.");
                }
                2 => {
                    populate_editor(&w, &ChordwayConfig::mangowm_workspaces_preset());
                    w.status_label.set_text("Loaded MangoWM Workspaces preset.");
                }
                3 => {
                    populate_editor(&w, &ChordwayConfig::niri_workspaces_preset());
                    w.status_label.set_text("Loaded Niri Workspaces preset.");
                }
                _ => {}
            }
            dd.set_selected(0);
        });
    }

    // Wire Save Style & Load Style
    {
        let w = widgets.clone();
        let parent_win = window.clone();
        save_style_btn.connect_clicked(move |_| {
            show_save_style_dialog(&parent_win, &w);
        });
    }
    {
        let w = widgets.clone();
        widgets.styles_dropdown.connect_selected_notify(move |dd| {
            if w.suppress_styles_dropdown.get() {
                return;
            }
            let idx = dd.selected() as usize;
            if idx == 0 {
                return;
            }
            let path_opt = w.style_paths.borrow().get(idx - 1).cloned();
            if let Some(path) = path_opt {
                match ThemeConfig::load_from_file(&path) {
                    Ok(theme) => {
                        apply_theme_to_editor(&w, &theme);
                        refresh_live_preview(&w);
                        let name = path
                            .file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        w.status_label
                            .set_text(&format!("Loaded style '{name}'."));
                    }
                    Err(e) => w.status_label.set_text(&format!("Error: {e}")),
                }
            }
            w.suppress_styles_dropdown.set(true);
            dd.set_selected(0);
            w.suppress_styles_dropdown.set(false);
        });
    }

    // Wire Live Preview toggle
    {
        let w = widgets.clone();
        let parent_win = window.clone();
        preview_btn.connect_toggled(move |btn| {
            if btn.is_active() {
                open_live_preview(&parent_win, &w, btn);
            } else {
                close_live_preview(&w);
            }
        });
    }

    // Wire Test Popup
    {
        let w = widgets.clone();
        test_btn.connect_clicked(move |_| {
            let path = PathBuf::from(w.path_entry.text().as_str());
            let cfg = collect_config(&w);
            if let Err(e) = cfg.save_executable(&path) {
                w.status_label.set_text(&format!("Error saving before test: {e}"));
                return;
            }
            update_wm_snippet(&w);
            let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("chordway"));
            let _ = Command::new(exe)
                .arg("open")
                .arg(&path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
        });
    }

    // Wire Copy Snippet
    {
        let w = widgets.clone();
        copy_btn.connect_clicked(move |_| {
            if let Some(display) = gdk::Display::default() {
                display
                    .clipboard()
                    .set_text(w.wm_snippet_entry.text().as_str());
                w.status_label.set_text("Copied WM keybind command to clipboard.");
            }
        });
    }

    // Wire Close button
    {
        let win = window.clone();
        close_btn.connect_clicked(move |_| {
            win.close();
        });
    }

    window.set_child(Some(&root));
    window.present();
}

fn list_fonts() -> Vec<String> {
    let mut families = BTreeSet::new();
    if let Ok(output) = Command::new("fc-list")
        .args([":", "family"])
        .output()
        && output.status.success()
    {
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            for part in line.split(',') {
                let name = part.trim();
                if !name.is_empty()
                    && name != "Adobe Blank"
                    && name != "Noto Color Emoji Compat Test"
                {
                    families.insert(name.to_string());
                }
            }
        }
    }
    let mut result = vec!["System Default".to_string()];
    result.extend(families);
    result
}

fn make_bold_frame(title: &str) -> Frame {
    let label = Label::new(Some(title));
    label.add_css_class("chordway-section-heading");
    let frame = Frame::new(None);
    frame.add_css_class("chordway-section");
    frame.set_label_widget(Some(&label));
    frame
}

fn add_grid_row(grid: &Grid, row: i32, label_text: &str, widget: &impl IsA<gtk4::Widget>) {
    add_grid_row_col(grid, row, 0, label_text, widget);
}

fn add_grid_row_col(
    grid: &Grid,
    row: i32,
    col: i32,
    label_text: &str,
    widget: &impl IsA<gtk4::Widget>,
) {
    let label = Label::new(Some(label_text));
    label.set_halign(gtk4::Align::Start);
    grid.attach(&label, col, row, 1, 1);
    grid.attach(widget, col + 1, row, 1, 1);
}

fn make_color_btn() -> ColorDialogButton {
    let dialog = ColorDialog::builder().with_alpha(false).build();
    let btn = ColorDialogButton::new(Some(dialog));
    btn.set_halign(gtk4::Align::Start);
    btn
}

fn set_color_btn(btn: &ColorDialogButton, hex: &str) {
    if let Ok(rgba) = gdk::RGBA::parse(hex) {
        btn.set_rgba(&rgba);
    }
}

fn get_color_hex(btn: &ColorDialogButton) -> String {
    let rgba = btn.rgba();
    format!(
        "#{:02x}{:02x}{:02x}",
        (rgba.red() * 255.0).round() as u8,
        (rgba.green() * 255.0).round() as u8,
        (rgba.blue() * 255.0).round() as u8
    )
}

fn populate_editor(w: &EditorWidgets, cfg: &ChordwayConfig) {
    w.title_entry.set_text(&cfg.title);
    w.desc_entry.set_text(&cfg.description);
    w.alt_desc_entry
        .set_text(cfg.alt_description.as_deref().unwrap_or(""));
    w.shift_desc_entry
        .set_text(cfg.shift_description.as_deref().unwrap_or(""));
    w.columns_spin.set_value(cfg.columns as f64);

    apply_theme_to_editor(w, &cfg.theme);

    // Reset all provider panels to defaults first, then activate whichever is configured
    for (_, panel) in &w.providers {
        panel.reset_defaults();
    }

    if let Some(ws) = &cfg.workspaces
        && let Some((_, panel)) = w.providers.iter().find(|(p, _)| *p == ws.provider)
    {
        panel.apply_config(ws);
    }

    // Rebuild bind rows
    while let Some(child) = w.binds_box.first_child() {
        w.binds_box.remove(&child);
    }
    w.bind_rows.borrow_mut().clear();

    for bind in &cfg.binds {
        append_bind_row(w, bind);
    }

    refresh_live_preview(w);
}

fn apply_theme_to_editor(w: &EditorWidgets, theme: &ThemeConfig) {
    set_color_btn(&w.bg_color, &theme.background);
    set_color_btn(&w.alt_bg_color, &theme.alt_background);
    set_color_btn(&w.shift_bg_color, &theme.shift_background);
    set_color_btn(&w.text_color, &theme.text_color);
    set_color_btn(&w.highlight_color, &theme.highlight_color);
    set_color_btn(&w.btn_bg_color, &theme.button_background);
    set_color_btn(&w.btn_text_color, &theme.button_text_color);
    set_color_btn(&w.border_color, &theme.border_color);
    set_color_btn(&w.win_border_color, &theme.window_border_color);

    w.border_width_spin.set_value(if theme.border_enabled {
        theme.border_width as f64
    } else {
        0.0
    });
    w.win_border_width_spin
        .set_value(theme.window_border_width as f64);
    w.btn_radius_spin.set_value(if theme.rounded {
        theme.border_radius as f64
    } else {
        0.0
    });
    w.win_radius_spin.set_value(if theme.rounded {
        theme.window_radius as f64
    } else {
        0.0
    });
    w.btn_padding_spin.set_value(theme.button_padding as f64);
    w.btn_spacing_spin.set_value(theme.button_spacing as f64);
    w.title_font_spin.set_value(theme.title_font_size as f64);
    w.desc_font_spin
        .set_value(theme.description_font_size as f64);
    w.header_bg_enabled_switch
        .set_active(theme.header_background_enabled);
    set_color_btn(&w.header_bg_color, &theme.header_background);
    w.header_radius_spin.set_value(theme.header_radius as f64);
    w.header_opacity_spin
        .set_value(theme.header_background_opacity);
    w.win_opacity_spin.set_value(theme.window_opacity);
    w.bg_opacity_spin.set_value(theme.background_opacity);
    let font_idx = theme
        .font_family
        .as_deref()
        .filter(|s| !s.is_empty())
        .and_then(|f| w.font_families.iter().position(|entry| entry == f))
        .unwrap_or(0);
    w.font_dropdown.set_selected(font_idx as u32);
}

fn duplicate_last_bind(w: &EditorWidgets) {
    let opt = |entry: &Entry| -> Option<String> {
        let s = entry.text().trim().to_string();
        if s.is_empty() { None } else { Some(s) }
    };

    let duplicated = {
        let rows = w.bind_rows.borrow();
        let Some(last) = rows.last() else {
            w.status_label.set_text("No bind to duplicate.");
            return;
        };
        BindItem {
            key: increment_key_number(last.key.text().trim()),
            label: last.label.text().trim().to_string(),
            alt_label: opt(&last.alt_label),
            shift_label: opt(&last.shift_label),
            command: last.command.text().trim().to_string(),
            alt_command: opt(&last.alt_command),
            shift_command: opt(&last.shift_command),
            show_key: last.show_key.is_active(),
            stay_open: false,
            highlight_key: false,
        }
    };

    append_bind_row(w, &duplicated);
    refresh_live_preview(w);
}

fn increment_key_number(key: &str) -> String {
    let digit_start = key
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_digit())
        .last()
        .map(|(idx, _)| idx);

    if let Some(start) = digit_start
        && let Ok(num) = key[start..].parse::<u64>()
    {
        return format!("{}{}", &key[..start], num + 1);
    }
    key.to_string()
}

fn append_bind_row(w: &EditorWidgets, item: &BindItem) {
    let card = Frame::new(None);
    let row_box = GtkBox::new(Orientation::Vertical, 6);
    row_box.set_margin_top(8);
    row_box.set_margin_bottom(8);
    row_box.set_margin_start(8);
    row_box.set_margin_end(8);

    let line1 = GtkBox::new(Orientation::Horizontal, 6);
    let key = Entry::builder()
        .placeholder_text("Key (e.g. 1)")
        .text(&item.key)
        .width_chars(6)
        .build();
    let label = Entry::builder()
        .placeholder_text("Label (e.g. Screenshot)")
        .text(&item.label)
        .hexpand(true)
        .build();
    let alt_label = Entry::builder()
        .placeholder_text("Alt Label (optional)")
        .text(item.alt_label.as_deref().unwrap_or(""))
        .hexpand(true)
        .build();
    let shift_label = Entry::builder()
        .placeholder_text("Shift Label (e.g. SS 5s Delay)")
        .text(item.shift_label.as_deref().unwrap_or(""))
        .hexpand(true)
        .build();
    let show_key = CheckButton::with_label("Show Key");
    show_key.set_active(item.show_key);
    let remove_btn = Button::with_label("Remove");

    line1.append(&key);
    line1.append(&label);
    line1.append(&alt_label);
    line1.append(&shift_label);
    line1.append(&show_key);
    line1.append(&remove_btn);

    let line2 = GtkBox::new(Orientation::Horizontal, 6);
    let command = Entry::builder()
        .placeholder_text("Command")
        .text(&item.command)
        .hexpand(true)
        .build();
    let alt_command = Entry::builder()
        .placeholder_text("Alt Command (optional)")
        .text(item.alt_command.as_deref().unwrap_or(""))
        .hexpand(true)
        .build();
    let shift_command = Entry::builder()
        .placeholder_text("Shift Command (optional)")
        .text(item.shift_command.as_deref().unwrap_or(""))
        .hexpand(true)
        .build();

    line2.append(&command);
    line2.append(&alt_command);
    line2.append(&shift_command);

    row_box.append(&line1);
    row_box.append(&line2);
    card.set_child(Some(&row_box));
    w.binds_box.append(&card);

    let bind_rows = w.bind_rows.clone();
    let binds_box = w.binds_box.clone();
    let card_clone = card.clone();
    remove_btn.connect_clicked(move |_| {
        binds_box.remove(&card_clone);
        bind_rows.borrow_mut().retain(|r| r.container != card_clone);
    });

    w.bind_rows.borrow_mut().push(BindRowWidgets {
        container: card,
        key,
        label,
        alt_label,
        shift_label,
        command,
        alt_command,
        shift_command,
        show_key,
    });
}

fn collect_config(w: &EditorWidgets) -> ChordwayConfig {
    let opt = |e: &Entry| -> Option<String> {
        let t = e.text().trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    };

    let binds = w
        .bind_rows
        .borrow()
        .iter()
        .map(|r| BindItem {
            key: r.key.text().trim().to_string(),
            label: r.label.text().trim().to_string(),
            alt_label: opt(&r.alt_label),
            shift_label: opt(&r.shift_label),
            command: r.command.text().trim().to_string(),
            alt_command: opt(&r.alt_command),
            shift_command: opt(&r.shift_command),
            show_key: r.show_key.is_active(),
            stay_open: false,
            highlight_key: false,
        })
        .collect();

    let workspaces = w
        .providers
        .iter()
        .find(|(_, panel)| panel.enabled_switch.is_active())
        .map(|(provider, panel)| panel.to_config(*provider));

    ChordwayConfig {
        title: w.title_entry.text().trim().to_string(),
        description: w.desc_entry.text().trim().to_string(),
        alt_description: opt(&w.alt_desc_entry),
        shift_description: opt(&w.shift_desc_entry),
        columns: w.columns_spin.value() as u32,
        theme: collect_theme(w),
        workspaces,
        binds,
    }
}

fn collect_theme(w: &EditorWidgets) -> ThemeConfig {
    ThemeConfig {
        background: get_color_hex(&w.bg_color),
        alt_background: get_color_hex(&w.alt_bg_color),
        shift_background: get_color_hex(&w.shift_bg_color),
        text_color: get_color_hex(&w.text_color),
        highlight_color: get_color_hex(&w.highlight_color),
        button_background: get_color_hex(&w.btn_bg_color),
        button_text_color: get_color_hex(&w.btn_text_color),
        border_enabled: w.border_width_spin.value() as u32 > 0,
        border_width: w.border_width_spin.value() as u32,
        border_color: get_color_hex(&w.border_color),
        window_border_width: w.win_border_width_spin.value() as u32,
        window_border_color: get_color_hex(&w.win_border_color),
        rounded: w.btn_radius_spin.value() as u32 > 0 || w.win_radius_spin.value() as u32 > 0,
        border_radius: w.btn_radius_spin.value() as u32,
        window_radius: w.win_radius_spin.value() as u32,
        button_padding: w.btn_padding_spin.value() as u32,
        button_spacing: w.btn_spacing_spin.value() as u32,
        title_font_size: w.title_font_spin.value() as u32,
        description_font_size: w.desc_font_spin.value() as u32,
        header_background_enabled: w.header_bg_enabled_switch.is_active(),
        header_background: get_color_hex(&w.header_bg_color),
        header_background_opacity: w.header_opacity_spin.value(),
        header_radius: w.header_radius_spin.value() as u32,
        window_opacity: w.win_opacity_spin.value(),
        background_opacity: w.bg_opacity_spin.value(),
        font_family: {
            let idx = w.font_dropdown.selected() as usize;
            if idx == 0 {
                None
            } else {
                w.font_families.get(idx).cloned()
            }
        },
    }
}

fn update_wm_snippet(w: &EditorWidgets) {
    let path = w.path_entry.text();
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "chordway".to_string());
    let snippet = format_wm_snippet(w.wm_format_dropdown.selected(), &exe, &path);
    w.wm_snippet_entry.set_text(&snippet);
}

fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn format_wm_snippet(format_idx: u32, exe: &str, path: &str) -> String {
    let quoted_path = shell_single_quote(path);
    match format_idx {
        1 => format!("bind = SUPER, KEY, exec, {exe} open {quoted_path}"),
        2 => format!("Mod+KEY {{ spawn \"{exe}\" \"open\" \"{path}\"; }}"),
        3 => format!("bind=SUPER,KEY,spawn,{exe} open {quoted_path}"),
        _ => format!("hl.bind(mod .. \" + KEY\", hl.dsp.exec_cmd(\"{exe} open {quoted_path}\"))"),
    }
}

fn refresh_config_dropdown(w: &EditorWidgets, select_path: Option<&Path>) {
    let paths = list_configs();
    let labels: Vec<String> = paths
        .iter()
        .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    let str_refs: Vec<&str> = labels.iter().map(String::as_str).collect();

    w.suppress_dropdown.set(true);
    let model = StringList::new(&str_refs);
    w.config_dropdown.set_model(Some(&model));

    if let Some(target) = select_path
        && let Some(pos) = paths.iter().position(|p| p == target)
    {
        w.config_dropdown.set_selected(pos as u32);
    }
    *w.dropdown_paths.borrow_mut() = paths;
    w.suppress_dropdown.set(false);
}

fn refresh_styles_dropdown(w: &EditorWidgets) {
    let paths = list_styles();
    let mut labels = vec!["Load Style...".to_string()];
    labels.extend(
        paths
            .iter()
            .filter_map(|p| p.file_stem().map(|n| n.to_string_lossy().into_owned())),
    );
    let str_refs: Vec<&str> = labels.iter().map(String::as_str).collect();

    w.suppress_styles_dropdown.set(true);
    let model = StringList::new(&str_refs);
    w.styles_dropdown.set_model(Some(&model));
    w.styles_dropdown.set_selected(0);
    *w.style_paths.borrow_mut() = paths;
    w.suppress_styles_dropdown.set(false);
}

fn show_save_style_dialog(parent: &ApplicationWindow, w: &Rc<EditorWidgets>) {
    let dialog = Window::builder()
        .title("Save Style Template")
        .transient_for(parent)
        .modal(true)
        .default_width(340)
        .resizable(false)
        .build();

    let vbox = GtkBox::new(Orientation::Vertical, 10);
    vbox.set_margin_top(14);
    vbox.set_margin_bottom(14);
    vbox.set_margin_start(14);
    vbox.set_margin_end(14);

    let name_entry = Entry::builder()
        .placeholder_text("e.g. dark-glass")
        .hexpand(true)
        .build();
    let form = Grid::builder().row_spacing(8).column_spacing(10).build();
    add_grid_row(&form, 0, "Style Name:", &name_entry);
    vbox.append(&form);

    let err_label = Label::new(None);
    err_label.set_halign(gtk4::Align::Start);
    vbox.append(&err_label);

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    btn_row.set_halign(gtk4::Align::End);
    let cancel_btn = Button::with_label("Cancel");
    let save_btn = Button::with_label("Save");
    btn_row.append(&cancel_btn);
    btn_row.append(&save_btn);
    vbox.append(&btn_row);

    {
        let dialog = dialog.clone();
        cancel_btn.connect_clicked(move |_| dialog.close());
    }

    {
        let dialog = dialog.clone();
        let w = w.clone();
        let name_entry = name_entry.clone();
        let err_label = err_label.clone();

        save_btn.connect_clicked(move |_| {
            let raw_name = name_entry.text().trim().to_string();
            if raw_name.is_empty() || raw_name.contains('/') {
                err_label.set_text("Enter a valid style name (no '/').");
                return;
            }
            let path = style_path_for_name(&raw_name);
            let theme = collect_theme(&w);
            if let Err(e) = theme.save_to_file(&path) {
                err_label.set_text(&format!("Error: {e}"));
                return;
            }
            refresh_styles_dropdown(&w);
            w.status_label
                .set_text(&format!("Saved style '{}'", raw_name.trim_end_matches(".toml")));
            dialog.close();
        });
    }

    dialog.set_child(Some(&vbox));
    dialog.present();
}

fn show_new_config_dialog(parent: &ApplicationWindow, w: &Rc<EditorWidgets>) {
    let dialog = Window::builder()
        .title("New ChordWay Config")
        .transient_for(parent)
        .modal(true)
        .default_width(380)
        .resizable(false)
        .build();

    let vbox = GtkBox::new(Orientation::Vertical, 10);
    vbox.set_margin_top(14);
    vbox.set_margin_bottom(14);
    vbox.set_margin_start(14);
    vbox.set_margin_end(14);

    let name_entry = Entry::builder()
        .placeholder_text("e.g. screenshots")
        .hexpand(true)
        .build();
    let template_dd = DropDown::from_strings(&[
        "Custom Binds",
        "Hyprland Workspaces",
        "MangoWM Workspaces",
        "Niri Workspaces",
    ]);

    let form = Grid::builder().row_spacing(8).column_spacing(10).build();
    add_grid_row(&form, 0, "Config Name:", &name_entry);
    add_grid_row(&form, 1, "Template:", &template_dd);
    vbox.append(&form);

    let err_label = Label::new(None);
    err_label.set_halign(gtk4::Align::Start);
    vbox.append(&err_label);

    let btn_row = GtkBox::new(Orientation::Horizontal, 8);
    btn_row.set_halign(gtk4::Align::End);
    let cancel_btn = Button::with_label("Cancel");
    let create_btn = Button::with_label("Create");
    btn_row.append(&cancel_btn);
    btn_row.append(&create_btn);
    vbox.append(&btn_row);

    {
        let dialog = dialog.clone();
        cancel_btn.connect_clicked(move |_| dialog.close());
    }

    {
        let dialog = dialog.clone();
        let w = w.clone();
        let name_entry = name_entry.clone();
        let template_dd = template_dd.clone();
        let err_label = err_label.clone();

        create_btn.connect_clicked(move |_| {
            let raw_name = name_entry.text().trim().to_string();
            if raw_name.is_empty() || raw_name.contains('/') {
                err_label.set_text("Enter a valid config name (no '/').");
                return;
            }
            let path = config_path_for_name(&raw_name);
            if path.exists() {
                err_label.set_text(&format!("{} already exists.", path.display()));
                return;
            }

            let preset = match template_dd.selected() {
                1 => ChordwayConfig::workspaces_preset(),
                2 => ChordwayConfig::mangowm_workspaces_preset(),
                3 => ChordwayConfig::niri_workspaces_preset(),
                _ => ChordwayConfig::blank_preset(raw_name.trim_end_matches(".toml")),
            };

            if let Err(e) = preset.save_executable(&path) {
                err_label.set_text(&format!("Error: {e}"));
                return;
            }

            w.path_entry.set_text(path.to_string_lossy().as_ref());
            populate_editor(&w, &preset);
            refresh_config_dropdown(&w, Some(&path));
            update_wm_snippet(&w);
            w.status_label
                .set_text(&format!("Created {}", path.display()));
            dialog.close();
        });
    }

    dialog.set_child(Some(&vbox));
    dialog.present();
}

/// Builds a collapsible workspaces provider section (Hyprland, MangoWM, or Niri) with consistent layout.
fn build_provider_section(
    title: &str,
    special_toggle_label: &str,
    special_title_label: &str,
    default_special_title: &'static str,
) -> (Frame, ProviderPanel, Button) {
    let grid = Grid::builder().row_spacing(6).column_spacing(16).build();
    grid.set_margin_top(8);
    grid.set_margin_bottom(8);
    grid.set_margin_start(10);
    grid.set_margin_end(10);

    let enabled_switch = Switch::new();
    enabled_switch.set_valign(gtk4::Align::Center);
    let numbered_switch = Switch::new();
    numbered_switch.set_halign(gtk4::Align::Start);
    let count_spin =
        SpinButton::new(Some(&Adjustment::new(9.0, 1.0, 20.0, 1.0, 1.0, 0.0)), 1.0, 0);
    count_spin.set_halign(gtk4::Align::Start);
    let special_switch = Switch::new();
    special_switch.set_halign(gtk4::Align::Start);
    let special_title_entry = Entry::new();
    special_title_entry.set_hexpand(true);
    let convert_btn = Button::with_label("Convert Numbered → Binds");
    convert_btn.set_halign(gtk4::Align::Start);

    add_grid_row_col(&grid, 0, 0, "Show Numbered:", &numbered_switch);
    add_grid_row_col(&grid, 0, 2, "Numbered Count:", &count_spin);
    add_grid_row_col(&grid, 1, 0, special_toggle_label, &special_switch);
    add_grid_row_col(&grid, 1, 2, special_title_label, &special_title_entry);
    grid.attach(&convert_btn, 0, 2, 2, 1);

    let header = GtkBox::new(Orientation::Horizontal, 8);
    let title_label = Label::new(Some(title));
    title_label.add_css_class("chordway-section-heading");
    header.append(&title_label);
    header.append(&enabled_switch);

    let frame = Frame::new(None);
    frame.add_css_class("chordway-section");
    frame.set_label_widget(Some(&header));
    frame.set_child(Some(&grid));

    let panel = ProviderPanel {
        enabled_switch,
        grid,
        numbered_switch,
        count_spin,
        special_switch,
        special_title_entry,
        default_special_title,
    };

    (frame, panel, convert_btn)
}

fn convert_numbered_to_binds(
    w: &EditorWidgets,
    nb: &Notebook,
    count: u32,
    numbered_switch: &Switch,
    defaults: &WorkspacesConfig,
) {
    numbered_switch.set_active(false);
    for id in 1..=count {
        let id_str = id.to_string();
        append_bind_row(
            w,
            &BindItem {
                key: id_str.clone(),
                label: format!("Workspace {id_str}"),
                alt_label: None,
                shift_label: None,
                command: defaults.normal_action.replace("{id}", &id_str),
                alt_command: Some(defaults.alt_action.replace("{id}", &id_str)),
                shift_command: Some(defaults.shift_action.replace("{id}", &id_str)),
                show_key: true,
                stay_open: false,
                highlight_key: false,
            },
        );
    }
    nb.set_current_page(Some(2));
    w.status_label
        .set_text("Generated workspace binds. Customize their names in the Binds tab!");
}

/// Renders each font item in the dropdown list with a live `AaBbCc 123` preview in that typeface.
fn configure_font_dropdown_preview(dropdown: &DropDown) {
    let button_factory = gtk4::SignalListItemFactory::new();
    button_factory.connect_setup(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let label = Label::new(None);
        label.set_xalign(0.0);
        label.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        item.set_child(Some(&label));
    });
    button_factory.connect_bind(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let Some(str_obj) = item.item().and_downcast::<gtk4::StringObject>() else {
            return;
        };
        let Some(label) = item.child().and_downcast::<Label>() else {
            return;
        };
        let font_name = str_obj.string();
        if font_name == "Default (System)" {
            label.set_text(&font_name);
        } else {
            let escaped = glib::markup_escape_text(&font_name);
            label.set_markup(&format!(
                "<span font_family=\"{escaped}\">{escaped}</span>"
            ));
        }
    });

    let list_factory = gtk4::SignalListItemFactory::new();
    list_factory.connect_setup(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let row = GtkBox::new(Orientation::Horizontal, 12);
        let name_label = Label::new(None);
        name_label.set_xalign(0.0);
        name_label.set_hexpand(true);
        let preview_label = Label::new(None);
        preview_label.set_xalign(1.0);
        row.append(&name_label);
        row.append(&preview_label);
        item.set_child(Some(&row));
    });
    list_factory.connect_bind(|_, obj| {
        let Some(item) = obj.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        let Some(str_obj) = item.item().and_downcast::<gtk4::StringObject>() else {
            return;
        };
        let Some(row) = item.child().and_downcast::<GtkBox>() else {
            return;
        };
        let Some(name_label) = row.first_child().and_downcast::<Label>() else {
            return;
        };
        let Some(preview_label) = row.last_child().and_downcast::<Label>() else {
            return;
        };
        let font_name = str_obj.string();
        name_label.set_text(&font_name);
        if font_name == "Default (System)" {
            preview_label.set_text("AaBbCc 123");
        } else {
            let escaped = glib::markup_escape_text(&font_name);
            preview_label.set_markup(&format!(
                "<span font_family=\"{escaped}\">AaBbCc 123</span>"
            ));
        }
    });

    dropdown.set_factory(Some(&button_factory));
    dropdown.set_list_factory(Some(&list_factory));
}

fn build_about_tab() -> ScrolledWindow {
    let scrolled = ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .build();
    let box_container = GtkBox::new(Orientation::Vertical, 8);
    box_container.set_margin_top(14);
    box_container.set_margin_bottom(14);
    box_container.set_margin_start(16);
    box_container.set_margin_end(16);

    let label = Label::new(None);
    label.set_xalign(0.0);
    label.set_yalign(0.0);
    label.set_wrap(true);
    label.set_selectable(true);
    label.set_markup(&markdown_to_pango(include_str!("../README.md")));

    box_container.append(&label);
    scrolled.set_child(Some(&box_container));
    scrolled
}

fn markdown_to_pango(md: &str) -> String {
    let mut out = Vec::new();
    let mut in_code = false;

    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            let esc = glib::markup_escape_text(line);
            out.push(format!("<tt>  {esc}</tt>"));
            continue;
        }
        if trimmed.starts_with("![") || trimmed.starts_with("|") {
            continue;
        } else if let Some(rest) = line.strip_prefix("### ") {
            out.push(format!(
                "\n<span size=\"large\" weight=\"bold\">{}</span>",
                inline_md_to_pango(rest)
            ));
        } else if let Some(rest) = line.strip_prefix("## ") {
            out.push(format!(
                "\n<span size=\"x-large\" weight=\"bold\">{}</span>",
                inline_md_to_pango(rest)
            ));
        } else if let Some(rest) = line.strip_prefix("# ") {
            out.push(format!(
                "<span size=\"xx-large\" weight=\"bold\">{}</span>",
                inline_md_to_pango(rest)
            ));
        } else if let Some(rest) = line.strip_prefix("- ") {
            out.push(format!("  • {}", inline_md_to_pango(rest)));
        } else if trimmed.is_empty() {
            out.push(String::new());
        } else {
            out.push(inline_md_to_pango(line));
        }
    }

    out.join("\n")
}

fn inline_md_to_pango(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;

    while !rest.is_empty() {
        let next_code = rest.find('`');
        let next_bold = rest.find("**");

        if let Some(c) = next_code
            && next_bold.is_none_or(|bi| c < bi)
        {
            out.push_str(&glib::markup_escape_text(&rest[..c]));
            let after = &rest[c + 1..];
            if let Some(end) = after.find('`') {
                out.push_str("<tt>");
                out.push_str(&glib::markup_escape_text(&after[..end]));
                out.push_str("</tt>");
                rest = &after[end + 1..];
            } else {
                out.push('`');
                rest = after;
            }
        } else if let Some(b) = next_bold {
            out.push_str(&glib::markup_escape_text(&rest[..b]));
            let after = &rest[b + 2..];
            if let Some(end) = after.find("**") {
                out.push_str("<b>");
                out.push_str(&glib::markup_escape_text(&after[..end]));
                out.push_str("</b>");
                rest = &after[end + 2..];
            } else {
                out.push_str("**");
                rest = after;
            }
        } else {
            out.push_str(&glib::markup_escape_text(rest));
            break;
        }
    }

    out
}

fn wire_live_preview_signals(w: &Rc<EditorWidgets>) {
    for color_btn in [
        &w.bg_color,
        &w.alt_bg_color,
        &w.shift_bg_color,
        &w.text_color,
        &w.highlight_color,
        &w.btn_bg_color,
        &w.btn_text_color,
        &w.border_color,
        &w.win_border_color,
        &w.header_bg_color,
    ] {
        let w = w.clone();
        color_btn.connect_rgba_notify(move |_| refresh_live_preview(&w));
    }

    for spin in [
        &w.columns_spin,
        &w.border_width_spin,
        &w.win_border_width_spin,
        &w.btn_radius_spin,
        &w.win_radius_spin,
        &w.btn_padding_spin,
        &w.btn_spacing_spin,
        &w.title_font_spin,
        &w.desc_font_spin,
        &w.header_radius_spin,
        &w.header_opacity_spin,
        &w.win_opacity_spin,
        &w.bg_opacity_spin,
    ] {
        let w = w.clone();
        spin.connect_value_changed(move |_| refresh_live_preview(&w));
    }

    {
        let w_cb = w.clone();
        w.header_bg_enabled_switch
            .connect_active_notify(move |_| refresh_live_preview(&w_cb));
    }

    for entry in [
        &w.title_entry,
        &w.desc_entry,
        &w.alt_desc_entry,
        &w.shift_desc_entry,
    ] {
        let w = w.clone();
        entry.connect_changed(move |_| refresh_live_preview(&w));
    }

    {
        let w_cb = w.clone();
        w.font_dropdown
            .connect_selected_notify(move |_| refresh_live_preview(&w_cb));
    }
}

fn open_live_preview(
    parent: &ApplicationWindow,
    w: &Rc<EditorWidgets>,
    toggle_btn: &ToggleButton,
) {
    {
        let existing = w.preview.borrow();
        if let Some(p) = existing.as_ref() {
            let win = p.window.clone();
            drop(existing);
            refresh_live_preview(w);
            win.set_visible(true);
            win.present();
            return;
        }
    }

    let win = Window::builder()
        .title("ChordWay — Live Preview")
        .transient_for(parent)
        .resizable(false)
        .build();
    win.add_css_class("chordway-window");

    let css_provider = CssProvider::new();
    if let Some(display) = gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css_provider,
            gtk4::STYLE_PROVIDER_PRIORITY_USER + 1,
        );
    }

    let root = GtkBox::new(Orientation::Vertical, 8);
    root.set_margin_top(8);
    root.set_margin_bottom(8);
    root.set_margin_start(8);
    root.set_margin_end(8);

    let mode = Rc::new(Cell::new(ModifierMode::Normal));
    let mode_bar = GtkBox::new(Orientation::Horizontal, 6);
    mode_bar.set_halign(gtk4::Align::Center);
    mode_bar.append(&Label::new(Some("Preview Mode:")));

    let normal_btn = ToggleButton::with_label("Normal");
    let alt_btn = ToggleButton::with_label("Alt");
    let shift_btn = ToggleButton::with_label("Shift");
    alt_btn.set_group(Some(&normal_btn));
    shift_btn.set_group(Some(&normal_btn));
    normal_btn.set_active(true);

    for (btn, target_mode) in [
        (&normal_btn, ModifierMode::Normal),
        (&alt_btn, ModifierMode::Alt),
        (&shift_btn, ModifierMode::Shift),
    ] {
        let w = w.clone();
        let mode = mode.clone();
        btn.connect_toggled(move |b| {
            if b.is_active() {
                mode.set(target_mode);
                refresh_live_preview(&w);
            }
        });
    }

    mode_bar.append(&normal_btn);
    mode_bar.append(&alt_btn);
    mode_bar.append(&shift_btn);
    root.append(&mode_bar);

    let container = GtkBox::new(Orientation::Vertical, 6);
    container.add_css_class("chordway-container");

    let header_box = GtkBox::new(Orientation::Vertical, 2);
    header_box.add_css_class("chordway-header");

    let title_label = Label::new(None);
    title_label.add_css_class("chordway-title");
    header_box.append(&title_label);

    let subtitle_label = Label::new(None);
    subtitle_label.add_css_class("chordway-subtitle");
    header_box.append(&subtitle_label);
    container.append(&header_box);

    let grid_host = GtkBox::new(Orientation::Vertical, 0);
    container.append(&grid_host);
    root.append(&container);

    win.set_child(Some(&root));

    {
        let toggle_btn = toggle_btn.clone();
        win.connect_close_request(move |win| {
            win.set_visible(false);
            if toggle_btn.is_active() {
                toggle_btn.set_active(false);
            }
            glib::Propagation::Stop
        });
    }

    *w.preview.borrow_mut() = Some(LivePreviewWidgets {
        window: win.clone(),
        css_provider,
        container,
        title_label,
        subtitle_label,
        grid_host,
        mode,
    });

    win.set_visible(true);
    refresh_live_preview(w);
    win.present();
}

fn close_live_preview(w: &EditorWidgets) {
    let preview_ref = w.preview.borrow();
    if let Some(p) = preview_ref.as_ref() {
        p.window.set_visible(false);
    }
}

fn refresh_live_preview(w: &EditorWidgets) {
    let preview_ref = w.preview.borrow();
    let Some(p) = preview_ref.as_ref() else {
        return;
    };
    if !p.window.is_visible() {
        return;
    }

    let cfg = collect_config(w);
    p.css_provider
        .load_from_string(&generate_popup_css(&cfg.theme));

    let mode = p.mode.get();
    p.container.remove_css_class("mode-alt");
    p.container.remove_css_class("mode-shift");
    match mode {
        ModifierMode::Normal => {}
        ModifierMode::Alt => p.container.add_css_class("mode-alt"),
        ModifierMode::Shift => p.container.add_css_class("mode-shift"),
    }

    p.title_label.set_text(&cfg.title);
    p.subtitle_label.set_text(cfg.description_for_mode(mode));

    while let Some(child) = p.grid_host.first_child() {
        p.grid_host.remove(&child);
    }

    let items: Vec<String> = if cfg.binds.is_empty() {
        (1..=6).map(|i| format!("{i}")).collect()
    } else {
        cfg.binds
            .iter()
            .take(12)
            .map(|b| {
                let lbl = b.label_for_mode(mode);
                if b.show_key && !b.key.is_empty() {
                    format!("{}: {}", b.key, lbl)
                } else {
                    lbl.to_string()
                }
            })
            .collect()
    };

    let cols = cfg.columns.max(1);
    let spacing = cfg.theme.button_spacing;
    let flow = FlowBox::builder()
        .selection_mode(SelectionMode::None)
        .homogeneous(true)
        .max_children_per_line(cols)
        .min_children_per_line(cols)
        .row_spacing(spacing)
        .column_spacing(spacing)
        .build();
    for text in items {
        let btn = Button::with_label(&text);
        btn.add_css_class("chordway-btn");
        btn.set_can_focus(false);
        flow.insert(&btn, -1);
    }
    p.grid_host.append(&flow);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readme_converts_to_valid_pango_markup() {
        let markup = markdown_to_pango(include_str!("../README.md"));
        assert!(gtk4::pango::parse_markup(&markup, '\0').is_ok());
    }

    #[test]
    fn wm_snippet_quotes_paths_with_spaces() {
        let path = "/home/mike/.config/chordway/Color Picker.toml";
        let hyprlua = format_wm_snippet(0, "chordway", path);
        assert_eq!(
            hyprlua,
            "hl.bind(mod .. \" + KEY\", hl.dsp.exec_cmd(\"chordway open '/home/mike/.config/chordway/Color Picker.toml'\"))"
        );
        let hyprconf = format_wm_snippet(1, "chordway", path);
        assert_eq!(
            hyprconf,
            "bind = SUPER, KEY, exec, chordway open '/home/mike/.config/chordway/Color Picker.toml'"
        );
        let mango = format_wm_snippet(3, "chordway", path);
        assert_eq!(
            mango,
            "bind=SUPER,KEY,spawn,chordway open '/home/mike/.config/chordway/Color Picker.toml'"
        );
    }

    #[test]
    fn duplicate_key_increments_trailing_number() {
        assert_eq!(increment_key_number("1"), "2");
        assert_eq!(increment_key_number("9"), "10");
        assert_eq!(increment_key_number("F1"), "F2");
        assert_eq!(increment_key_number("a"), "a");
        assert_eq!(increment_key_number(""), "");
    }
}
